// SPDX-License-Identifier: GPL-3.0-only
//! Mako Draft Arena (`draft.rs`) — pure deterministic 15-round 3-choice deck-drafting and
//! 5-win / 2-loss progressive gauntlet state machine (`DraftSession`) with full serde resume.

use crate::bot_view::{BotView, observe_game};
use crate::card::{CardId, Placement, Rarity};
use crate::catalog::{CardCatalog, NUMBERED_CARD_MAX, NUMBERED_CARD_MIN};
use crate::challengers::{
    ChallengerCatalog, ChallengerDef, ChallengerDifficulty, ChallengerTier, pick_4_locale,
};
use crate::engine::{
    DECK_SIZE, EngineError, Game, Move, Phase, Player, RulesVersion, legal_moves_with_catalog,
    outcome_with_catalog, validate_deck,
};
use crate::i18n::Locale;
use crate::replay::RecordedGame;
use crate::rng::Mulberry32;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const DRAFT_SCHEMA_VERSION: u32 = 1;
pub const DRAFT_DECK_SIZE: usize = DECK_SIZE;
pub const DRAFT_CHOICES_PER_PICK: usize = 3;
pub const DRAFT_TARGET_WINS: usize = 5;
pub const DRAFT_MAX_LOSSES: usize = 2;

const DRAFT_PICK_SEED_SALT: u32 = 0x51A0_D4AF;
const DRAFT_OPP_SEED_SALT: u32 = 0x7E1C_B055;
const DRAFT_MATCH_SEED_SALT: u32 = 0x9E37_79B1;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DraftError {
    #[error("card catalog does not contain enough eligible cards to form 3 draft choices")]
    InsufficientCardPool,
    #[error("challenger catalog has no opponents available for draft run")]
    EmptyChallengerCatalog,
    #[error("draft is not currently in the drafting phase")]
    NotDrafting,
    #[error("invalid draft choice index {0} (expected 0..{DRAFT_CHOICES_PER_PICK})")]
    InvalidChoiceIndex(usize),
    #[error("draft is not currently in an active battle")]
    NotBattling,
    #[error("mulligan is already complete")]
    MulliganComplete,
    #[error("current draft match is already settled")]
    MatchAlreadySettled,
    #[error("cannot start next match before settling the current match")]
    MatchNotSettled,
    #[error("draft run is already finished")]
    RunFinished,
    #[error(transparent)]
    Engine(#[from] EngineError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DraftPhase {
    Drafting,
    Battling,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DraftStatus {
    Drafting,
    InRun,
    Cleared,
    Eliminated,
}

impl DraftStatus {
    pub const fn is_finished(self) -> bool {
        matches!(self, Self::Cleared | Self::Eliminated)
    }
}

/// Progressive challenger pairing for one match inside a Mako Draft run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftOpponentSpec {
    pub match_index: usize,
    pub npc_id: String,
    pub name_en: String,
    pub name_zh: String,
    #[serde(default)]
    pub name_zh_tw: String,
    #[serde(default)]
    pub name_ja: String,
    pub strategy: String,
    pub difficulty: ChallengerDifficulty,
    pub opponent_deck: Vec<CardId>,
}

impl DraftOpponentSpec {
    pub fn name(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.name_zh,
            &self.name_zh_tw,
            &self.name_en,
            &self.name_ja,
        )
    }
}

/// Completed match summary stored inside a Mako Draft run's history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftMatchRecord {
    pub match_index: usize,
    pub opponent_npc_id: String,
    pub opponent_name_en: String,
    pub opponent_name_zh: String,
    #[serde(default)]
    pub opponent_name_zh_tw: String,
    #[serde(default)]
    pub opponent_name_ja: String,
    pub difficulty: ChallengerDifficulty,
    pub player_score: i64,
    pub opponent_score: i64,
    pub winner: Option<Player>,
}

impl DraftMatchRecord {
    pub fn opponent_name(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.opponent_name_zh,
            &self.opponent_name_zh_tw,
            &self.opponent_name_en,
            &self.opponent_name_ja,
        )
    }
}

/// Immutable UI-facing view snapshot of a `DraftSession`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftSnapshot {
    pub seed: u32,
    pub phase: DraftPhase,
    pub status: DraftStatus,
    pub pick_round: usize,
    pub total_picks: usize,
    pub current_choices: Vec<CardId>,
    pub drafted_deck: Vec<CardId>,
    pub wins: usize,
    pub losses: usize,
    pub target_wins: usize,
    pub max_losses: usize,
    pub best_score: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_opponent: Option<DraftOpponentSpec>,
    pub match_settled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_match_won: Option<bool>,
    pub can_start_next_match: bool,
    pub history: Vec<DraftMatchRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game: Option<Game>,
}

/// Deterministic match seed for draft run match `match_index` (`1..`).
pub const fn draft_match_seed(base_seed: u32, match_index: usize) -> u32 {
    let s = base_seed ^ (match_index as u32).wrapping_mul(DRAFT_MATCH_SEED_SALT);
    if s == 0 { 1 } else { s }
}

const fn draft_pick_seed(base_seed: u32, pick_round: usize) -> u32 {
    let s = base_seed ^ (pick_round as u32).wrapping_mul(0x85EB_CA6B) ^ DRAFT_PICK_SEED_SALT;
    if s == 0 { 1 } else { s }
}

const fn draft_opponent_seed(base_seed: u32, match_index: usize) -> u32 {
    let s = base_seed ^ (match_index as u32).wrapping_mul(0xC2B2_AE35) ^ DRAFT_OPP_SEED_SALT;
    if s == 0 { 1 } else { s }
}

#[derive(Clone, Copy)]
enum DraftBucket {
    Rank1,
    Rank2,
    Rank3,
    Replace,
    Legendary,
}

/// Curve-aware 3-slot bucket template for each of the 15 draft rounds (`1..=15`).
/// Guarantees strong early Rank-1 openings, mid-game Rank-2/Replacement tools, and
/// late-draft Legendary / Rank-3 finishers.
const fn pick_buckets_for_round(pick_round: usize) -> [DraftBucket; DRAFT_CHOICES_PER_PICK] {
    match pick_round {
        1 | 2 => [DraftBucket::Rank1, DraftBucket::Rank1, DraftBucket::Rank1],
        3..=5 => [DraftBucket::Rank1, DraftBucket::Rank1, DraftBucket::Rank2],
        6..=8 => [DraftBucket::Rank1, DraftBucket::Rank2, DraftBucket::Rank2],
        9 | 10 => [DraftBucket::Rank2, DraftBucket::Rank2, DraftBucket::Replace],
        11..=13 => [DraftBucket::Rank2, DraftBucket::Rank3, DraftBucket::Replace],
        14 => [
            DraftBucket::Rank3,
            DraftBucket::Replace,
            DraftBucket::Legendary,
        ],
        _ => [
            DraftBucket::Legendary,
            DraftBucket::Legendary,
            DraftBucket::Rank3,
        ],
    }
}

fn card_matches_bucket(card_id: CardId, bucket: DraftBucket, card_catalog: &CardCatalog) -> bool {
    let Some(card) = card_catalog.get(card_id) else {
        return false;
    };
    if card.rarity == Rarity::Token {
        return false;
    }
    match bucket {
        DraftBucket::Rank1 => card.placement == Placement::Normal && card.cost == 1,
        DraftBucket::Rank2 => card.placement == Placement::Normal && card.cost == 2,
        DraftBucket::Rank3 => card.placement == Placement::Normal && card.cost >= 3,
        DraftBucket::Replace => card.placement == Placement::Replace,
        DraftBucket::Legendary => card.rarity == Rarity::Legendary,
    }
}

fn generate_pick_choices(
    base_seed: u32,
    pick_round: usize,
    drafted_deck: &[CardId],
    card_catalog: &CardCatalog,
) -> Result<Vec<CardId>, DraftError> {
    let mut owned: BTreeMap<CardId, u8> = BTreeMap::new();
    for &id in drafted_deck {
        *owned.entry(id).or_insert(0) += 1;
    }

    // Only consider numbered cards that have NOT yet reached their legal copy cap.
    let mut eligible = Vec::new();
    for id in NUMBERED_CARD_MIN..=NUMBERED_CARD_MAX {
        let Some(card) = card_catalog.get(id) else {
            continue;
        };
        let cap = match card.rarity {
            Rarity::Legendary => 1u8,
            Rarity::Standard => 2u8,
            Rarity::Token => 0u8,
        };
        if cap == 0 {
            continue;
        }
        let cur = owned.get(&id).copied().unwrap_or(0);
        if cur < cap {
            eligible.push(id);
        }
    }

    if eligible.len() < DRAFT_CHOICES_PER_PICK {
        return Err(DraftError::InsufficientCardPool);
    }

    let mut rng = Mulberry32::new(draft_pick_seed(base_seed, pick_round));
    let buckets = pick_buckets_for_round(pick_round);
    let mut chosen = Vec::with_capacity(DRAFT_CHOICES_PER_PICK);

    for bucket in buckets {
        let mut pool: Vec<CardId> = eligible
            .iter()
            .copied()
            .filter(|id| !chosen.contains(id) && card_matches_bucket(*id, bucket, card_catalog))
            .collect();
        if pool.is_empty() {
            // Graceful fallback to any remaining eligible card not already offered this round.
            pool = eligible
                .iter()
                .copied()
                .filter(|id| !chosen.contains(id))
                .collect();
        }
        if pool.is_empty() {
            return Err(DraftError::InsufficientCardPool);
        }
        let pick_idx = (rng.next_u32() as usize) % pool.len();
        chosen.push(pool[pick_idx]);
    }

    Ok(chosen)
}

fn select_progressive_opponent(
    base_seed: u32,
    match_index: usize,
    wins: usize,
    faced_ids: &BTreeSet<String>,
    challenger_catalog: &ChallengerCatalog,
) -> Result<DraftOpponentSpec, DraftError> {
    let all = challenger_catalog.challengers();
    if all.is_empty() {
        return Err(DraftError::EmptyChallengerCatalog);
    }

    let (preferred_tiers, difficulty): (&[ChallengerTier], ChallengerDifficulty) = match wins {
        0 => (&[ChallengerTier::Beginner], ChallengerDifficulty::Easy),
        1 => (
            &[ChallengerTier::Beginner, ChallengerTier::Intermediate],
            ChallengerDifficulty::Normal,
        ),
        2 => (
            &[ChallengerTier::Intermediate],
            ChallengerDifficulty::Normal,
        ),
        3 => (
            &[ChallengerTier::Intermediate, ChallengerTier::Advanced],
            ChallengerDifficulty::Hard,
        ),
        _ => (&[ChallengerTier::Advanced], ChallengerDifficulty::Hard),
    };

    let mut pool: Vec<&ChallengerDef> = all
        .iter()
        .filter(|npc| !faced_ids.contains(&npc.npc_id) && preferred_tiers.contains(&npc.tier))
        .collect();
    if pool.is_empty() {
        pool = all
            .iter()
            .filter(|npc| !faced_ids.contains(&npc.npc_id))
            .collect();
    }
    if pool.is_empty() {
        pool = all.iter().collect();
    }

    let mut rng = Mulberry32::new(draft_opponent_seed(base_seed, match_index));
    let npc = pool[(rng.next_u32() as usize) % pool.len()];

    Ok(DraftOpponentSpec {
        match_index,
        npc_id: npc.npc_id.clone(),
        name_en: npc.name_en.clone(),
        name_zh: npc.name_zh.clone(),
        name_zh_tw: npc.name_zh_tw.clone(),
        name_ja: npc.name_ja.clone(),
        strategy: npc.strategy.clone(),
        difficulty,
        opponent_deck: npc.deck.clone(),
    })
}

/// Pure deterministic Mako Draft Arena session (15-round 3-choice draft + 5-win / 2-loss run).
/// Implements `Serialize + Deserialize` directly for lossless UI checkpoint save/resume.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftSession {
    seed: u32,
    phase: DraftPhase,
    status: DraftStatus,
    pick_round: usize,
    current_choices: Vec<CardId>,
    drafted_deck: Vec<CardId>,
    wins: usize,
    losses: usize,
    best_score: i64,
    match_index: usize,
    match_settled: bool,
    last_match_won: Option<bool>,
    current_opponent: Option<DraftOpponentSpec>,
    faced_opponents: Vec<String>,
    history: Vec<DraftMatchRecord>,
    recorded: Option<RecordedGame>,
}

impl DraftSession {
    /// Start a new deterministic Mako Draft Arena run from `seed` using embedded catalogs.
    pub fn start(seed: u32) -> Result<Self, DraftError> {
        Self::start_with_catalog(seed, CardCatalog::embedded())
    }

    /// Start a new Mako Draft Arena run using an explicit `CardCatalog`.
    pub fn start_with_catalog(seed: u32, card_catalog: &CardCatalog) -> Result<Self, DraftError> {
        let choices = generate_pick_choices(seed, 1, &[], card_catalog)?;
        Ok(Self {
            seed,
            phase: DraftPhase::Drafting,
            status: DraftStatus::Drafting,
            pick_round: 1,
            current_choices: choices,
            drafted_deck: Vec::with_capacity(DRAFT_DECK_SIZE),
            wins: 0,
            losses: 0,
            best_score: 0,
            match_index: 0,
            match_settled: false,
            last_match_won: None,
            current_opponent: None,
            faced_opponents: Vec::new(),
            history: Vec::new(),
            recorded: None,
        })
    }

    pub fn seed(&self) -> u32 {
        self.seed
    }

    pub fn phase(&self) -> DraftPhase {
        self.phase
    }

    pub fn status(&self) -> DraftStatus {
        self.status
    }

    pub fn drafted_deck(&self) -> &[CardId] {
        &self.drafted_deck
    }

    pub fn current_choices(&self) -> &[CardId] {
        &self.current_choices
    }

    pub fn current_opponent(&self) -> Option<&DraftOpponentSpec> {
        self.current_opponent.as_ref()
    }

    pub fn game(&self) -> Option<&Game> {
        self.recorded.as_ref().map(RecordedGame::game)
    }

    pub fn recorded_game(&self) -> Option<&RecordedGame> {
        self.recorded.as_ref()
    }

    /// Pick one of the 3 offered cards (`choice_idx` in `0..3`) during the Drafting phase.
    /// Automatically validates the 15-card deck and begins Match 1 upon the 15th pick.
    pub fn pick(&mut self, choice_idx: usize) -> Result<DraftSnapshot, DraftError> {
        self.pick_with_catalog(
            choice_idx,
            CardCatalog::embedded(),
            ChallengerCatalog::embedded(),
        )
    }

    pub fn pick_with_catalog(
        &mut self,
        choice_idx: usize,
        card_catalog: &CardCatalog,
        challenger_catalog: &ChallengerCatalog,
    ) -> Result<DraftSnapshot, DraftError> {
        if self.phase != DraftPhase::Drafting {
            return Err(DraftError::NotDrafting);
        }
        let Some(&chosen_id) = self.current_choices.get(choice_idx) else {
            return Err(DraftError::InvalidChoiceIndex(choice_idx));
        };

        self.drafted_deck.push(chosen_id);

        if self.drafted_deck.len() < DRAFT_DECK_SIZE {
            let next_round = self.pick_round + 1;
            let next_choices =
                generate_pick_choices(self.seed, next_round, &self.drafted_deck, card_catalog)?;
            self.pick_round = next_round;
            self.current_choices = next_choices;
            return Ok(self.snapshot());
        }

        // 15th pick complete: validate legality and enter the 5-win / 2-loss gauntlet.
        validate_deck(&self.drafted_deck, card_catalog)?;
        self.current_choices.clear();
        self.phase = DraftPhase::Battling;
        self.status = DraftStatus::InRun;
        self.begin_match(1, card_catalog, challenger_catalog)?;
        Ok(self.snapshot())
    }

    fn begin_match(
        &mut self,
        match_index: usize,
        card_catalog: &CardCatalog,
        challenger_catalog: &ChallengerCatalog,
    ) -> Result<(), DraftError> {
        let faced: BTreeSet<String> = self.faced_opponents.iter().cloned().collect();
        let opp = select_progressive_opponent(
            self.seed,
            match_index,
            self.wins,
            &faced,
            challenger_catalog,
        )?;
        let recorded = RecordedGame::create_game_with_catalog(
            [&self.drafted_deck, &opp.opponent_deck],
            draft_match_seed(self.seed, match_index),
            Player::P1,
            RulesVersion::TurnDrawV1,
            card_catalog,
        )?;
        self.faced_opponents.push(opp.npc_id.clone());
        self.match_index = match_index;
        self.match_settled = false;
        self.last_match_won = None;
        self.current_opponent = Some(opp);
        self.recorded = Some(recorded);
        Ok(())
    }

    /// Build a fresh `RecordedGame` for the current active draft match (useful when an external
    /// UI drives the tabletop match independently).
    pub fn create_current_match_recorded_game(&self) -> Result<RecordedGame, DraftError> {
        self.create_current_match_recorded_game_with_catalog(CardCatalog::embedded())
    }

    pub fn create_current_match_recorded_game_with_catalog(
        &self,
        card_catalog: &CardCatalog,
    ) -> Result<RecordedGame, DraftError> {
        let opp = self
            .current_opponent
            .as_ref()
            .ok_or(DraftError::NotBattling)?;
        Ok(RecordedGame::create_game_with_catalog(
            [&self.drafted_deck, &opp.opponent_deck],
            draft_match_seed(self.seed, opp.match_index),
            Player::P1,
            RulesVersion::TurnDrawV1,
            card_catalog,
        )?)
    }

    /// Commit P1's mulligan indices and auto-confirm P2's mulligan (`&[]`).
    pub fn mulligan(&mut self, player_indices: &[usize]) -> Result<DraftSnapshot, DraftError> {
        let rec = self.recorded.as_mut().ok_or(DraftError::NotBattling)?;
        if rec.game().phase != Phase::Mulligan {
            return Err(DraftError::MulliganComplete);
        }
        rec.mulligan(Player::P1, player_indices)?;
        if !rec.game().mulligan_done[Player::P2.index()] {
            rec.mulligan(Player::P2, &[])?;
        }
        Ok(self.snapshot())
    }

    /// Commit a specific player's mulligan indices.
    pub fn mulligan_player(
        &mut self,
        player: Player,
        indices: &[usize],
    ) -> Result<DraftSnapshot, DraftError> {
        let rec = self.recorded.as_mut().ok_or(DraftError::NotBattling)?;
        if rec.game().phase != Phase::Mulligan {
            return Err(DraftError::MulliganComplete);
        }
        rec.mulligan(player, indices)?;
        Ok(self.snapshot())
    }

    pub fn moves(&self) -> Vec<Move> {
        self.moves_with_catalog(CardCatalog::embedded())
    }

    pub fn moves_with_catalog(&self, card_catalog: &CardCatalog) -> Vec<Move> {
        let Some(rec) = self.recorded.as_ref() else {
            return Vec::new();
        };
        legal_moves_with_catalog(rec.game(), rec.game().turn, card_catalog)
    }

    /// Play a card for the currently active turn player inside the current draft match.
    pub fn play(
        &mut self,
        hand_index: usize,
        row: usize,
        col: usize,
    ) -> Result<DraftSnapshot, DraftError> {
        self.play_with_catalog(hand_index, row, col, CardCatalog::embedded())
    }

    pub fn play_with_catalog(
        &mut self,
        hand_index: usize,
        row: usize,
        col: usize,
        card_catalog: &CardCatalog,
    ) -> Result<DraftSnapshot, DraftError> {
        if self.phase != DraftPhase::Battling {
            return Err(DraftError::NotBattling);
        }
        if self.match_settled {
            return Err(DraftError::MatchAlreadySettled);
        }
        let rec = self.recorded.as_mut().ok_or(DraftError::NotBattling)?;
        let turn = rec.game().turn;
        rec.play_with_catalog(turn, hand_index, row, col, card_catalog)?;
        self.sync_match_completion(card_catalog);
        Ok(self.snapshot())
    }

    /// Pass the turn for the currently active turn player inside the current draft match.
    pub fn pass(&mut self) -> Result<DraftSnapshot, DraftError> {
        self.pass_with_catalog(CardCatalog::embedded())
    }

    pub fn pass_with_catalog(
        &mut self,
        card_catalog: &CardCatalog,
    ) -> Result<DraftSnapshot, DraftError> {
        if self.phase != DraftPhase::Battling {
            return Err(DraftError::NotBattling);
        }
        if self.match_settled {
            return Err(DraftError::MatchAlreadySettled);
        }
        let rec = self.recorded.as_mut().ok_or(DraftError::NotBattling)?;
        let turn = rec.game().turn;
        rec.pass_with_catalog(turn, card_catalog)?;
        self.sync_match_completion(card_catalog);
        Ok(self.snapshot())
    }

    /// Strict hidden-information AI observation view for `Player::P2`.
    pub fn bot_view(&self) -> Option<BotView> {
        self.recorded
            .as_ref()
            .map(|rec| observe_game(rec.game(), Player::P2))
    }

    fn sync_match_completion(&mut self, card_catalog: &CardCatalog) {
        if self.match_settled {
            return;
        }
        let Some(rec) = self.recorded.as_ref() else {
            return;
        };
        if rec.game().phase != Phase::Finished {
            return;
        }
        let result = outcome_with_catalog(rec.game(), card_catalog);
        self.settle_match(result.scores[0], result.scores[1], result.winner);
    }

    /// Settle the current draft match with an externally computed result (useful when a UI
    /// executes the tabletop match outside `DraftSession::play`/`pass`).
    pub fn record_external_match_result(
        &mut self,
        player_score: i64,
        opponent_score: i64,
        winner: Option<Player>,
    ) -> Result<DraftSnapshot, DraftError> {
        if self.phase != DraftPhase::Battling {
            return Err(DraftError::NotBattling);
        }
        if self.match_settled {
            return Err(DraftError::MatchAlreadySettled);
        }
        self.settle_match(player_score, opponent_score, winner);
        Ok(self.snapshot())
    }

    fn settle_match(&mut self, player_score: i64, opponent_score: i64, winner: Option<Player>) {
        let Some(opp) = self.current_opponent.as_ref() else {
            return;
        };
        let won = winner == Some(Player::P1);
        self.match_settled = true;
        self.last_match_won = Some(won);
        self.best_score = self.best_score.max(player_score.max(0));
        if won {
            self.wins += 1;
        } else {
            self.losses += 1;
        }
        self.history.push(DraftMatchRecord {
            match_index: opp.match_index,
            opponent_npc_id: opp.npc_id.clone(),
            opponent_name_en: opp.name_en.clone(),
            opponent_name_zh: opp.name_zh.clone(),
            opponent_name_zh_tw: opp.name_zh_tw.clone(),
            opponent_name_ja: opp.name_ja.clone(),
            difficulty: opp.difficulty,
            player_score,
            opponent_score,
            winner,
        });

        if self.wins >= DRAFT_TARGET_WINS {
            self.status = DraftStatus::Cleared;
            self.phase = DraftPhase::Finished;
        } else if self.losses >= DRAFT_MAX_LOSSES {
            self.status = DraftStatus::Eliminated;
            self.phase = DraftPhase::Finished;
        }
    }

    /// Advance to the next progressive opponent after settling the current match.
    pub fn start_next_match(&mut self) -> Result<DraftSnapshot, DraftError> {
        self.start_next_match_with_catalog(CardCatalog::embedded(), ChallengerCatalog::embedded())
    }

    pub fn start_next_match_with_catalog(
        &mut self,
        card_catalog: &CardCatalog,
        challenger_catalog: &ChallengerCatalog,
    ) -> Result<DraftSnapshot, DraftError> {
        if self.status.is_finished() || self.phase == DraftPhase::Finished {
            return Err(DraftError::RunFinished);
        }
        if self.phase != DraftPhase::Battling {
            return Err(DraftError::NotBattling);
        }
        if !self.match_settled {
            return Err(DraftError::MatchNotSettled);
        }
        let next_index = self.match_index + 1;
        self.begin_match(next_index, card_catalog, challenger_catalog)?;
        Ok(self.snapshot())
    }

    /// Produce an immutable snapshot for UI rendering and persistence.
    pub fn snapshot(&self) -> DraftSnapshot {
        let can_start_next_match = self.phase == DraftPhase::Battling
            && self.status == DraftStatus::InRun
            && self.match_settled;
        DraftSnapshot {
            seed: self.seed,
            phase: self.phase,
            status: self.status,
            pick_round: self.pick_round,
            total_picks: DRAFT_DECK_SIZE,
            current_choices: self.current_choices.clone(),
            drafted_deck: self.drafted_deck.clone(),
            wins: self.wins,
            losses: self.losses,
            target_wins: DRAFT_TARGET_WINS,
            max_losses: DRAFT_MAX_LOSSES,
            best_score: self.best_score,
            current_opponent: self.current_opponent.clone(),
            match_settled: self.match_settled,
            last_match_won: self.last_match_won,
            can_start_next_match,
            history: self.history.clone(),
            game: self.recorded.as_ref().map(|r| r.game().clone()),
        }
    }
}
