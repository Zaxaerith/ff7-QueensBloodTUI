// SPDX-License-Identifier: GPL-3.0-only
//! Gold Saucer multi-round Survival gauntlet state machine (`SurvivalSession`) aligned with
//! `FF7QueensBloodClassic/src/survival-session.ts`: shared 15-card deck, carried-over hands,
//! per-round `draw_at_start` & `no_turn_draw`, bonus-draw treasure lanes, cumulative score,
//! Bronze/Silver/Gold medal grading, and serializable resume checkpoints.

use crate::bot_view::{BotView, observe_game};
use crate::card::{CardId, Placement};
use crate::catalog::CardCatalog;
use crate::challengers::pick_4_locale;
use crate::engine::{
    COLS, EngineError, Game, Move, Phase, Player, Position, PositionTile, ROWS, RulesVersion,
    create_game_with_catalog, legal_moves_with_catalog, outcome_with_catalog, validate_deck,
};
use crate::gold_saucer::{
    GoldSaucerCatalog, SurvivalChallengeDef, SurvivalRoundSpec, SurvivalTargets,
};
use crate::i18n::Locale;
use crate::replay::{RecordedGame, Replay, replay_recorded_with_catalog, state_check};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const SURVIVAL_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SurvivalError {
    #[error("unknown survival challenge id '{0}'")]
    UnknownChallenge(String),
    #[error("unsupported survival schema_version {0} (expected {SURVIVAL_SCHEMA_VERSION})")]
    UnsupportedSchemaVersion(u32),
    #[error("current survival round is already finished")]
    RoundAlreadySettled,
    #[error("cannot advance before the current round finishes")]
    RoundNotSettled,
    #[error("survival challenge has already reached the final round")]
    AlreadyFinalRound,
    #[error("corrupted or invalid saved survival state: {0}")]
    InvalidSavedState(String),
    #[error(transparent)]
    Engine(#[from] EngineError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SurvivalMedal {
    Bronze,
    Silver,
    Gold,
}

impl SurvivalMedal {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bronze => "bronze",
            Self::Silver => "silver",
            Self::Gold => "gold",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SurvivalStatus {
    InProgress,
    ClearedBronze,
    ClearedSilver,
    ClearedGold,
    Failed,
}

impl SurvivalStatus {
    pub const fn medal(self) -> Option<SurvivalMedal> {
        match self {
            Self::ClearedBronze => Some(SurvivalMedal::Bronze),
            Self::ClearedSilver => Some(SurvivalMedal::Silver),
            Self::ClearedGold => Some(SurvivalMedal::Gold),
            Self::InProgress | Self::Failed => None,
        }
    }

    pub const fn is_finished(self) -> bool {
        !matches!(self, Self::InProgress)
    }
}

/// Evaluate cumulative Survival score against Bronze/Silver/Gold thresholds.
pub const fn evaluate_survival_status(score: i64, targets: SurvivalTargets) -> SurvivalStatus {
    if score >= targets.gold {
        SurvivalStatus::ClearedGold
    } else if score >= targets.silver {
        SurvivalStatus::ClearedSilver
    } else if score >= targets.bronze {
        SurvivalStatus::ClearedBronze
    } else {
        SurvivalStatus::Failed
    }
}

/// Deterministic per-round seed matching `FF7QueensBloodClassic/src/survival-session.ts`.
pub const fn survival_round_seed(base_seed: u32, round: usize) -> u32 {
    base_seed ^ (round as u32).wrapping_mul(0x9E37_79B1)
}

/// Completed round statistics inside a Survival gauntlet run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurvivalRoundRecord {
    pub round: usize,
    pub opponent_name_en: String,
    pub opponent_name_zh: String,
    #[serde(default)]
    pub opponent_name_zh_tw: String,
    #[serde(default)]
    pub opponent_name_ja: String,
    pub player_score: i64,
    pub opponent_score: i64,
    pub winner: Option<Player>,
    pub carried_hand_count: usize,
    pub remaining_deck_count: usize,
    pub bonus_draw_earned: bool,
}

impl SurvivalRoundRecord {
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

/// Read-only view snapshot of an active or completed `SurvivalSession`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurvivalSnapshot {
    pub challenge_id: String,
    pub challenge_name_en: String,
    pub challenge_name_zh: String,
    #[serde(default)]
    pub challenge_name_zh_tw: String,
    #[serde(default)]
    pub challenge_name_ja: String,
    pub reward_card_id: CardId,
    pub seed: u32,
    pub current_round: usize,
    pub total_rounds: usize,
    pub round_spec: SurvivalRoundSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_round_spec: Option<SurvivalRoundSpec>,
    pub round_settled: bool,
    pub can_advance: bool,
    pub status: SurvivalStatus,
    pub targets: SurvivalTargets,
    pub cumulative_player_score: i64,
    pub cumulative_opponent_score: i64,
    pub round_scores: Vec<SurvivalRoundRecord>,
    pub carried_player_hand: Vec<CardId>,
    pub remaining_player_deck: Vec<CardId>,
    pub game: Game,
}

impl SurvivalSnapshot {
    pub fn challenge_name(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.challenge_name_zh,
            &self.challenge_name_zh_tw,
            &self.challenge_name_en,
            &self.challenge_name_ja,
        )
    }
}

/// Compact, integrity-checked resume checkpoint for `SurvivalSession`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedSurvival {
    pub schema_version: u32,
    pub challenge_id: String,
    pub seed: u32,
    pub player_deck: Vec<CardId>,
    pub current_round: usize,
    pub round_settled: bool,
    pub cumulative_player_score: i64,
    pub cumulative_opponent_score: i64,
    pub round_scores: Vec<SurvivalRoundRecord>,
    pub remaining_player_deck: Vec<CardId>,
    pub carried_player_hand: Vec<CardId>,
    pub status: SurvivalStatus,
    pub replay: Replay,
    pub state_check: String,
}

fn standard_opening_tiles() -> Vec<PositionTile> {
    let mut tiles = Vec::with_capacity(ROWS * 2);
    for row in 0..ROWS {
        tiles.push(PositionTile {
            row,
            col: 0,
            owner: Some(Player::P1),
            pawns: Some(1),
            card_id: None,
            permanent_delta: None,
            enhanced_once: None,
            enfeebled_once: None,
            thresholds: None,
            tile_bonus: None,
        });
    }
    for row in 0..ROWS {
        tiles.push(PositionTile {
            row,
            col: COLS - 1,
            owner: Some(Player::P2),
            pawns: Some(1),
            card_id: None,
            permanent_delta: None,
            enhanced_once: None,
            enfeebled_once: None,
            thresholds: None,
            tile_bonus: None,
        });
    }
    tiles
}

fn retain_playable_hand(hand: &[CardId], catalog: &CardCatalog) -> Vec<CardId> {
    hand.iter()
        .copied()
        .filter(|&id| {
            catalog
                .get(id)
                .is_some_and(|card| card.cost > 0 || card.placement == Placement::Replace)
        })
        .collect()
}

fn create_round_recorded_game(
    spec: &SurvivalRoundSpec,
    base_seed: u32,
    player_hand: &[CardId],
    player_deck: &[CardId],
    catalog: &CardCatalog,
) -> Result<RecordedGame, EngineError> {
    let r_seed = survival_round_seed(base_seed, spec.round);
    let opp_dealt = create_game_with_catalog(
        [&spec.opponent_deck, &spec.opponent_deck],
        r_seed,
        Player::P1,
        RulesVersion::TurnDrawV1,
        catalog,
    )?;
    let [_, opp_hand] = opp_dealt.hands;
    let [_, opp_deck] = opp_dealt.decks;
    let board = spec
        .opening_board
        .clone()
        .unwrap_or_else(standard_opening_tiles);
    let position = Position {
        seed: Some(r_seed),
        phase: Some(Phase::Playing),
        turn: Some(Player::P1),
        passes: Some(0),
        board: Some(board),
        hands: [player_hand.to_vec(), opp_hand],
        decks: Some([player_deck.to_vec(), opp_deck]),
        discard: Some([Vec::new(), Vec::new()]),
        no_turn_draw: if spec.no_turn_draw { Some(true) } else { None },
    };
    RecordedGame::create_position_with_catalog(&position, RulesVersion::TurnDrawV1, catalog)
}

/// Pure deterministic multi-round Gold Saucer Survival state machine.
/// Supports direct `Serialize`/`Deserialize` as well as integrity-checked `SavedSurvival`
/// checkpoints via `to_saved()` / `from_saved()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurvivalSession {
    challenge_id: String,
    seed: u32,
    player_deck: Vec<CardId>,
    current_round: usize,
    round_settled: bool,
    cumulative_player_score: i64,
    cumulative_opponent_score: i64,
    round_scores: Vec<SurvivalRoundRecord>,
    remaining_player_deck: Vec<CardId>,
    carried_player_hand: Vec<CardId>,
    status: SurvivalStatus,
    recorded: RecordedGame,
}

impl SurvivalSession {
    /// Start a new Survival gauntlet (`survival-boot-camp`, `survival-extreme`, or
    /// `survival-nightmare`) using the embedded catalogs.
    pub fn start(
        challenge_id: &str,
        player_deck: &[CardId],
        seed: u32,
    ) -> Result<Self, SurvivalError> {
        Self::start_with_catalog(challenge_id, player_deck, seed, CardCatalog::embedded())
    }

    /// Start a new Survival gauntlet using an explicit `CardCatalog`.
    pub fn start_with_catalog(
        challenge_id: &str,
        player_deck: &[CardId],
        seed: u32,
        card_catalog: &CardCatalog,
    ) -> Result<Self, SurvivalError> {
        let challenge = GoldSaucerCatalog::embedded()
            .survival(challenge_id)
            .ok_or_else(|| SurvivalError::UnknownChallenge(challenge_id.to_string()))?;
        let round1 = challenge
            .round(1)
            .ok_or_else(|| SurvivalError::UnknownChallenge(challenge_id.to_string()))?;

        // Validate player 15-card deck and deterministically shuffle the shared deck.
        let dealt = create_game_with_catalog(
            [player_deck, &round1.opponent_deck],
            survival_round_seed(seed, 1),
            Player::P1,
            RulesVersion::TurnDrawV1,
            card_catalog,
        )?;
        let [mut shuffled, _] = dealt.hands;
        let [remaining_shuf, _] = dealt.decks;
        shuffled.extend(remaining_shuf);

        let draw_count = round1.draw_at_start.min(shuffled.len());
        let opening_hand = shuffled[..draw_count].to_vec();
        let remaining_deck = shuffled[draw_count..].to_vec();

        let recorded =
            create_round_recorded_game(round1, seed, &opening_hand, &remaining_deck, card_catalog)?;

        Ok(Self {
            challenge_id: challenge.id.clone(),
            seed,
            player_deck: player_deck.to_vec(),
            current_round: 1,
            round_settled: false,
            cumulative_player_score: 0,
            cumulative_opponent_score: 0,
            round_scores: Vec::new(),
            remaining_player_deck: remaining_deck,
            carried_player_hand: opening_hand,
            status: SurvivalStatus::InProgress,
            recorded,
        })
    }

    pub fn challenge(&self) -> &'static SurvivalChallengeDef {
        GoldSaucerCatalog::embedded()
            .survival(&self.challenge_id)
            .expect("active survival session must reference a valid embedded challenge")
    }

    pub fn challenge_id(&self) -> &str {
        &self.challenge_id
    }

    pub fn seed(&self) -> u32 {
        self.seed
    }

    pub fn player_deck(&self) -> &[CardId] {
        &self.player_deck
    }

    pub fn game(&self) -> &Game {
        self.recorded.game()
    }

    pub fn recorded_game(&self) -> &RecordedGame {
        &self.recorded
    }

    pub fn current_round(&self) -> usize {
        self.current_round
    }

    pub fn total_rounds(&self) -> usize {
        self.challenge().rounds.len()
    }

    pub fn status(&self) -> SurvivalStatus {
        self.status
    }

    pub fn round_spec(&self) -> &'static SurvivalRoundSpec {
        self.challenge()
            .round(self.current_round)
            .expect("survival current_round must stay within 1..=total_rounds")
    }

    pub fn moves(&self) -> Vec<Move> {
        self.moves_with_catalog(CardCatalog::embedded())
    }

    pub fn moves_with_catalog(&self, card_catalog: &CardCatalog) -> Vec<Move> {
        legal_moves_with_catalog(
            self.recorded.game(),
            self.recorded.game().turn,
            card_catalog,
        )
    }

    /// Play a card for the currently active turn player (`self.game().turn`).
    pub fn play(
        &mut self,
        hand_index: usize,
        row: usize,
        col: usize,
    ) -> Result<SurvivalSnapshot, SurvivalError> {
        self.play_with_catalog(hand_index, row, col, CardCatalog::embedded())
    }

    pub fn play_with_catalog(
        &mut self,
        hand_index: usize,
        row: usize,
        col: usize,
        card_catalog: &CardCatalog,
    ) -> Result<SurvivalSnapshot, SurvivalError> {
        if self.status != SurvivalStatus::InProgress || self.round_settled {
            return Err(SurvivalError::RoundAlreadySettled);
        }
        let turn = self.recorded.game().turn;
        self.recorded
            .play_with_catalog(turn, hand_index, row, col, card_catalog)?;
        self.sync_round_completion(card_catalog);
        Ok(self.snapshot_with_catalog(card_catalog))
    }

    /// Pass the turn for the currently active turn player (`self.game().turn`).
    pub fn pass(&mut self) -> Result<SurvivalSnapshot, SurvivalError> {
        self.pass_with_catalog(CardCatalog::embedded())
    }

    pub fn pass_with_catalog(
        &mut self,
        card_catalog: &CardCatalog,
    ) -> Result<SurvivalSnapshot, SurvivalError> {
        if self.status != SurvivalStatus::InProgress || self.round_settled {
            return Err(SurvivalError::RoundAlreadySettled);
        }
        let turn = self.recorded.game().turn;
        self.recorded.pass_with_catalog(turn, card_catalog)?;
        self.sync_round_completion(card_catalog);
        Ok(self.snapshot_with_catalog(card_catalog))
    }

    /// Strict hidden-information observation view for the AI opponent (`Player::P2`).
    pub fn bot_view(&self) -> BotView {
        observe_game(self.recorded.game(), Player::P2)
    }

    fn sync_round_completion(&mut self, card_catalog: &CardCatalog) {
        if self.round_settled || self.recorded.game().phase != Phase::Finished {
            return;
        }
        let challenge = self.challenge();
        let spec = self.round_spec();
        let result = outcome_with_catalog(self.recorded.game(), card_catalog);
        let carried = retain_playable_hand(&self.recorded.game().hands[0], card_catalog);
        let remaining = self.recorded.game().decks[0].clone();
        let bonus_draw_earned = spec
            .bonus_draw_row
            .is_some_and(|row| result.rows[row][0] > result.rows[row][1]);

        self.cumulative_player_score += result.scores[0];
        self.cumulative_opponent_score += result.scores[1];
        self.carried_player_hand = carried;
        self.remaining_player_deck = remaining;
        self.round_scores.push(SurvivalRoundRecord {
            round: self.current_round,
            opponent_name_en: spec.opponent_name_en.clone(),
            opponent_name_zh: spec.opponent_name_zh.clone(),
            opponent_name_zh_tw: spec.opponent_name_zh_tw.clone(),
            opponent_name_ja: spec.opponent_name_ja.clone(),
            player_score: result.scores[0],
            opponent_score: result.scores[1],
            winner: result.winner,
            carried_hand_count: self.carried_player_hand.len(),
            remaining_deck_count: self.remaining_player_deck.len(),
            bonus_draw_earned,
        });
        self.round_settled = true;

        if self.current_round >= challenge.rounds.len() {
            self.status = evaluate_survival_status(self.cumulative_player_score, challenge.targets);
        }
    }

    /// Advance to the next Survival round, carrying over unplayed cards and drawing
    /// `next_round.draw_at_start + (1 if previous round's bonus_draw_row was won else 0)`
    /// cards from the remaining shared player deck.
    pub fn advance_round(&mut self) -> Result<SurvivalSnapshot, SurvivalError> {
        self.advance_round_with_catalog(CardCatalog::embedded())
    }

    pub fn advance_round_with_catalog(
        &mut self,
        card_catalog: &CardCatalog,
    ) -> Result<SurvivalSnapshot, SurvivalError> {
        if !self.round_settled {
            return Err(SurvivalError::RoundNotSettled);
        }
        let challenge = self.challenge();
        if self.current_round >= challenge.rounds.len() {
            return Err(SurvivalError::AlreadyFinalRound);
        }
        let bonus_draw = usize::from(
            self.round_scores
                .last()
                .is_some_and(|rec| rec.bonus_draw_earned),
        );
        let next_round = self.current_round + 1;
        let next_spec = challenge
            .round(next_round)
            .expect("next_round must exist within challenge rounds");
        let draw_count =
            (next_spec.draw_at_start + bonus_draw).min(self.remaining_player_deck.len());
        let drawn = &self.remaining_player_deck[..draw_count];
        let next_deck = self.remaining_player_deck[draw_count..].to_vec();
        let mut next_hand = self.carried_player_hand.clone();
        next_hand.extend_from_slice(drawn);

        let recorded =
            create_round_recorded_game(next_spec, self.seed, &next_hand, &next_deck, card_catalog)?;

        self.current_round = next_round;
        self.round_settled = false;
        self.remaining_player_deck = next_deck;
        self.carried_player_hand = next_hand;
        self.recorded = recorded;
        Ok(self.snapshot_with_catalog(card_catalog))
    }

    pub fn snapshot(&self) -> SurvivalSnapshot {
        self.snapshot_with_catalog(CardCatalog::embedded())
    }

    pub fn snapshot_with_catalog(&self, card_catalog: &CardCatalog) -> SurvivalSnapshot {
        let challenge = self.challenge();
        let spec = self.round_spec().clone();
        let next_round_spec = challenge.round(self.current_round + 1).cloned();
        let live_hand = if self.round_settled {
            self.carried_player_hand.clone()
        } else {
            retain_playable_hand(&self.recorded.game().hands[0], card_catalog)
        };
        let live_deck = if self.round_settled {
            self.remaining_player_deck.clone()
        } else {
            self.recorded.game().decks[0].clone()
        };
        SurvivalSnapshot {
            challenge_id: challenge.id.clone(),
            challenge_name_en: challenge.name_en.clone(),
            challenge_name_zh: challenge.name_zh.clone(),
            challenge_name_zh_tw: challenge.name_zh_tw.clone(),
            challenge_name_ja: challenge.name_ja.clone(),
            reward_card_id: challenge.reward_card_id,
            seed: self.seed,
            current_round: self.current_round,
            total_rounds: challenge.rounds.len(),
            round_spec: spec,
            next_round_spec,
            round_settled: self.round_settled,
            can_advance: self.round_settled && self.current_round < challenge.rounds.len(),
            status: self.status,
            targets: challenge.targets,
            cumulative_player_score: self.cumulative_player_score,
            cumulative_opponent_score: self.cumulative_opponent_score,
            round_scores: self.round_scores.clone(),
            carried_player_hand: live_hand,
            remaining_player_deck: live_deck,
            game: self.recorded.game().clone(),
        }
    }

    /// Export a compact, integrity-checked resume checkpoint (`SavedSurvival`).
    pub fn to_saved(&self) -> SavedSurvival {
        SavedSurvival {
            schema_version: SURVIVAL_SCHEMA_VERSION,
            challenge_id: self.challenge_id.clone(),
            seed: self.seed,
            player_deck: self.player_deck.clone(),
            current_round: self.current_round,
            round_settled: self.round_settled,
            cumulative_player_score: self.cumulative_player_score,
            cumulative_opponent_score: self.cumulative_opponent_score,
            round_scores: self.round_scores.clone(),
            remaining_player_deck: self.remaining_player_deck.clone(),
            carried_player_hand: self.carried_player_hand.clone(),
            status: self.status,
            replay: self.recorded.export_replay(),
            state_check: state_check(self.recorded.game()),
        }
    }

    /// Restore a `SurvivalSession` from a `SavedSurvival`, replaying and verifying
    /// `state_check` deterministically against the embedded card catalog.
    pub fn from_saved(saved: &SavedSurvival) -> Result<Self, SurvivalError> {
        Self::from_saved_with_catalog(saved, CardCatalog::embedded())
    }

    pub fn from_saved_with_catalog(
        saved: &SavedSurvival,
        card_catalog: &CardCatalog,
    ) -> Result<Self, SurvivalError> {
        if saved.schema_version != SURVIVAL_SCHEMA_VERSION {
            return Err(SurvivalError::UnsupportedSchemaVersion(
                saved.schema_version,
            ));
        }
        let challenge = GoldSaucerCatalog::embedded()
            .survival(&saved.challenge_id)
            .ok_or_else(|| SurvivalError::UnknownChallenge(saved.challenge_id.clone()))?;
        if saved.current_round == 0 || saved.current_round > challenge.rounds.len() {
            return Err(SurvivalError::InvalidSavedState(format!(
                "current_round {} out of bounds 1..={}",
                saved.current_round,
                challenge.rounds.len()
            )));
        }
        validate_deck(&saved.player_deck, card_catalog)
            .map_err(|e| SurvivalError::InvalidSavedState(e.to_string()))?;

        let recorded = replay_recorded_with_catalog(&saved.replay, card_catalog)
            .map_err(|e| SurvivalError::InvalidSavedState(e.to_string()))?;
        let actual_check = state_check(recorded.game());
        if actual_check != saved.state_check {
            return Err(SurvivalError::InvalidSavedState(format!(
                "state_check mismatch: expected '{}', got '{actual_check}'",
                saved.state_check
            )));
        }
        if saved.round_settled && recorded.game().phase != Phase::Finished {
            return Err(SurvivalError::InvalidSavedState(
                "round_settled is true but replayed game is not finished".into(),
            ));
        }

        Ok(Self {
            challenge_id: saved.challenge_id.clone(),
            seed: saved.seed,
            player_deck: saved.player_deck.clone(),
            current_round: saved.current_round,
            round_settled: saved.round_settled,
            cumulative_player_score: saved.cumulative_player_score,
            cumulative_opponent_score: saved.cumulative_opponent_score,
            round_scores: saved.round_scores.clone(),
            remaining_player_deck: saved.remaining_player_deck.clone(),
            carried_player_hand: saved.carried_player_hand.clone(),
            status: saved.status,
            recorded,
        })
    }
}
