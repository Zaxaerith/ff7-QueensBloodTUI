// SPDX-License-Identifier: GPL-3.0-only
//! Shinra-8 Cruise Tournament catalog (`tournament.v1.json`) and deterministic 5+1 round
//! elimination state machine (`TournamentSession`) aligned with
//! `FF7QueensBloodClassic/src/tournament-session.ts`.

use crate::bot_view::{BotView, observe_game};
use crate::card::CardId;
use crate::catalog::{CardCatalog, NUMBERED_CARD_MAX, NUMBERED_CARD_MIN};
use crate::challengers::{ChallengerDifficulty, pick_4_locale};
use crate::engine::{
    EngineError, Game, Move, Phase, Player, RulesVersion, legal_moves_with_catalog,
    outcome_with_catalog, validate_deck,
};
use crate::i18n::Locale;
use crate::replay::{RecordedGame, Replay, replay_recorded_with_catalog, state_check};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;
use thiserror::Error;

pub const TOURNAMENT_SCHEMA_VERSION: u32 = 1;
pub const SHINRA_8_TOURNAMENT_ID: &str = "shinra-8-championship";
pub const TOURNAMENT_MAIN_ROUNDS: usize = 5;
pub const TOURNAMENT_TOTAL_ROUNDS: usize = 6;
pub const TOURNAMENT_RETRIES_PER_ROUND: usize = 1;

const EMBEDDED_TOURNAMENT_JSON: &str = include_str!("../../../assets/data/tournament.v1.json");

static EMBEDDED_TOURNAMENT_CATALOG: OnceLock<TournamentCatalog> = OnceLock::new();

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum TournamentError {
    #[error("failed to parse tournament JSON: {0}")]
    Json(String),
    #[error("unsupported tournament schema_version {0} (expected {TOURNAMENT_SCHEMA_VERSION})")]
    UnsupportedSchemaVersion(u32),
    #[error("invalid tournament catalog: {0}")]
    InvalidCatalog(String),
    #[error("invalid deck for round {round} ('{opponent_id}'): {reason}")]
    InvalidDeck {
        round: usize,
        opponent_id: String,
        reason: String,
    },
    #[error("mulligan is already complete")]
    MulliganComplete,
    #[error("current tournament match is already finished")]
    RoundAlreadySettled,
    #[error("retry is not available for the current tournament round")]
    RetryUnavailable,
    #[error("cannot concede unless awaiting retry after a non-win")]
    ConcedeUnavailable,
    #[error("must win the current tournament round before advancing")]
    AdvanceUnavailable,
    #[error("win the Final (Round 5) to unlock the Red XIII bonus exhibition")]
    ExhibitionUnavailable,
    #[error("corrupted or invalid saved tournament: {0}")]
    InvalidSavedState(String),
    #[error(transparent)]
    Engine(#[from] EngineError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TournamentStage {
    #[serde(rename = "round-1")]
    Round1,
    #[serde(rename = "round-2")]
    Round2,
    #[serde(rename = "round-3")]
    Round3,
    Semifinal,
    Final,
    Exhibition,
}

impl TournamentStage {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Round1 => "round-1",
            Self::Round2 => "round-2",
            Self::Round3 => "round-3",
            Self::Semifinal => "semifinal",
            Self::Final => "final",
            Self::Exhibition => "exhibition",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TournamentStatus {
    InProgress,
    Champion,
    ExhibitionCleared,
    Eliminated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BracketNodeStatus {
    Pending,
    Active,
    Won,
    Lost,
    Locked,
}

/// Static specification of one round in the Shinra-8 Cruise Tournament.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentRoundSpec {
    pub round: usize,
    pub stage: TournamentStage,
    pub stage_en: String,
    pub stage_zh: String,
    #[serde(default)]
    pub stage_zh_tw: String,
    #[serde(default)]
    pub stage_ja: String,
    pub is_exhibition: bool,
    pub opponent_id: String,
    pub opponent_name_en: String,
    pub opponent_name_zh: String,
    #[serde(default)]
    pub opponent_name_zh_tw: String,
    #[serde(default)]
    pub opponent_name_ja: String,
    pub opponent_strategy: String,
    pub difficulty: ChallengerDifficulty,
    pub opponent_deck: Vec<CardId>,
}

impl TournamentRoundSpec {
    pub fn stage_name(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.stage_zh,
            &self.stage_zh_tw,
            &self.stage_en,
            &self.stage_ja,
        )
    }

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

/// Runtime-immutable Shinra-8 Cruise Tournament definition loaded from `tournament.v1.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TournamentCatalog {
    schema_version: u32,
    source_project: String,
    source_version: String,
    rules_version: String,
    id: String,
    name_en: String,
    name_zh: String,
    name_zh_tw: String,
    name_ja: String,
    main_rounds: usize,
    total_rounds: usize,
    retries_per_round: usize,
    championship_reward_cards: Vec<CardId>,
    rounds: Vec<TournamentRoundSpec>,
}

#[derive(Deserialize)]
struct RawTournamentCatalog {
    schema_version: u32,
    #[serde(default)]
    source_project: Option<String>,
    #[serde(default)]
    source_version: Option<String>,
    #[serde(default)]
    rules_version: Option<String>,
    id: String,
    name_en: String,
    name_zh: String,
    #[serde(default)]
    name_zh_tw: String,
    #[serde(default)]
    name_ja: String,
    main_rounds: usize,
    total_rounds: usize,
    retries_per_round: usize,
    #[serde(default)]
    championship_reward_cards: Vec<CardId>,
    rounds: Vec<TournamentRoundSpec>,
}

impl TournamentCatalog {
    /// Compile-time embedded Shinra-8 Cruise Tournament catalog (5 main rounds + 1 exhibition).
    pub fn embedded() -> &'static Self {
        EMBEDDED_TOURNAMENT_CATALOG.get_or_init(|| {
            let catalog = Self::from_json_str(EMBEDDED_TOURNAMENT_JSON)
                .expect("embedded assets/data/tournament.v1.json must be valid");
            assert_eq!(
                catalog.main_rounds(),
                TOURNAMENT_MAIN_ROUNDS,
                "embedded tournament must have {TOURNAMENT_MAIN_ROUNDS} main rounds"
            );
            assert_eq!(
                catalog.total_rounds(),
                TOURNAMENT_TOTAL_ROUNDS,
                "embedded tournament must have {TOURNAMENT_TOTAL_ROUNDS} total rounds"
            );
            catalog
        })
    }

    /// Parse and validate a `tournament.v1.json` document.
    pub fn from_json_str(json: &str) -> Result<Self, TournamentError> {
        let raw: RawTournamentCatalog =
            serde_json::from_str(json).map_err(|e| TournamentError::Json(e.to_string()))?;
        if raw.schema_version != TOURNAMENT_SCHEMA_VERSION {
            return Err(TournamentError::UnsupportedSchemaVersion(
                raw.schema_version,
            ));
        }
        if raw.rounds.len() != raw.total_rounds
            || raw.main_rounds == 0
            || raw.main_rounds > raw.total_rounds
        {
            return Err(TournamentError::InvalidCatalog(format!(
                "invalid round counts: main_rounds={}, total_rounds={}, rounds.len()={}",
                raw.main_rounds,
                raw.total_rounds,
                raw.rounds.len()
            )));
        }
        for (idx, round) in raw.rounds.iter().enumerate() {
            if round.round != idx + 1 {
                return Err(TournamentError::InvalidCatalog(format!(
                    "round index mismatch: expected {}, found {}",
                    idx + 1,
                    round.round
                )));
            }
            if round.opponent_id.trim().is_empty() {
                return Err(TournamentError::InvalidCatalog(format!(
                    "round {} opponent_id must not be empty",
                    round.round
                )));
            }
        }
        Ok(Self {
            schema_version: raw.schema_version,
            source_project: raw
                .source_project
                .unwrap_or_else(|| "FF7QueensBloodClassic".into()),
            source_version: raw.source_version.unwrap_or_default(),
            rules_version: raw
                .rules_version
                .unwrap_or_else(|| "qb-classic-turn-draw-v1".into()),
            id: raw.id,
            name_en: raw.name_en,
            name_zh: raw.name_zh,
            name_zh_tw: raw.name_zh_tw,
            name_ja: raw.name_ja,
            main_rounds: raw.main_rounds,
            total_rounds: raw.total_rounds,
            retries_per_round: raw.retries_per_round,
            championship_reward_cards: raw.championship_reward_cards,
            rounds: raw.rounds,
        })
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub fn source_project(&self) -> &str {
        &self.source_project
    }

    pub fn source_version(&self) -> &str {
        &self.source_version
    }

    pub fn rules_version(&self) -> &str {
        &self.rules_version
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.name_zh,
            &self.name_zh_tw,
            &self.name_en,
            &self.name_ja,
        )
    }

    pub fn main_rounds(&self) -> usize {
        self.main_rounds
    }

    pub fn total_rounds(&self) -> usize {
        self.total_rounds
    }

    pub fn retries_per_round(&self) -> usize {
        self.retries_per_round
    }

    pub fn championship_reward_cards(&self) -> &[CardId] {
        &self.championship_reward_cards
    }

    pub fn rounds(&self) -> &[TournamentRoundSpec] {
        &self.rounds
    }

    pub fn round(&self, round_number: usize) -> Option<&TournamentRoundSpec> {
        round_number
            .checked_sub(1)
            .and_then(|idx| self.rounds.get(idx))
    }

    /// Validate that every tournament opponent deck passes 15-card Queen's Blood legality rules
    /// and contains only numbered cards (`1..=145`).
    pub fn validate_decks(&self, card_catalog: &CardCatalog) -> Result<(), TournamentError> {
        for r in &self.rounds {
            validate_deck(&r.opponent_deck, card_catalog).map_err(|err| {
                TournamentError::InvalidDeck {
                    round: r.round,
                    opponent_id: r.opponent_id.clone(),
                    reason: err.to_string(),
                }
            })?;
            for &card_id in &r.opponent_deck {
                if !(NUMBERED_CARD_MIN..=NUMBERED_CARD_MAX).contains(&card_id) {
                    return Err(TournamentError::InvalidDeck {
                        round: r.round,
                        opponent_id: r.opponent_id.clone(),
                        reason: format!("card #{card_id} is outside numbered card range 1..=145"),
                    });
                }
            }
        }
        Ok(())
    }
}

/// Completed round outcome stored in a tournament run's history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentRoundResult {
    pub round: usize,
    pub stage: TournamentStage,
    pub opponent_id: String,
    pub opponent_name_en: String,
    pub opponent_name_zh: String,
    #[serde(default)]
    pub opponent_name_zh_tw: String,
    #[serde(default)]
    pub opponent_name_ja: String,
    pub player_score: i64,
    pub opponent_score: i64,
    pub winner: Option<Player>,
    pub retries_used: usize,
}

impl TournamentRoundResult {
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

/// Single node in the 6-round Shinra-8 bracket display tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BracketEntry {
    pub round: usize,
    pub stage: TournamentStage,
    pub stage_en: String,
    pub stage_zh: String,
    #[serde(default)]
    pub stage_zh_tw: String,
    #[serde(default)]
    pub stage_ja: String,
    pub is_exhibition: bool,
    pub opponent_id: String,
    pub opponent_name_en: String,
    pub opponent_name_zh: String,
    #[serde(default)]
    pub opponent_name_zh_tw: String,
    #[serde(default)]
    pub opponent_name_ja: String,
    pub status: BracketNodeStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_score: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent_score: Option<i64>,
}

impl BracketEntry {
    pub fn stage_name(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.stage_zh,
            &self.stage_zh_tw,
            &self.stage_en,
            &self.stage_ja,
        )
    }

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

/// Read-only view snapshot of an active or finished `TournamentSession`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentSnapshot {
    pub seed: u32,
    pub current_round: usize,
    pub main_rounds: usize,
    pub total_rounds: usize,
    pub status: TournamentStatus,
    pub round_spec: TournamentRoundSpec,
    pub round_settled: bool,
    pub round_won: Option<bool>,
    pub retries_remaining: usize,
    pub attempt: usize,
    pub can_retry: bool,
    pub can_advance: bool,
    pub can_start_exhibition: bool,
    pub wins: usize,
    pub championship_won: bool,
    pub exhibition_cleared: bool,
    pub results: Vec<TournamentRoundResult>,
    pub bracket: Vec<BracketEntry>,
    pub game: Game,
}

/// Compact, integrity-checked resume checkpoint for `TournamentSession`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedTournament {
    pub schema_version: u32,
    pub seed: u32,
    pub player_deck: Vec<CardId>,
    pub current_round: usize,
    pub attempt: usize,
    pub retries_remaining: usize,
    pub round_settled: bool,
    pub round_won: Option<bool>,
    pub status: TournamentStatus,
    pub wins: usize,
    pub championship_won: bool,
    pub exhibition_cleared: bool,
    pub results: Vec<TournamentRoundResult>,
    pub replay: Replay,
    pub state_check: String,
}

/// Deterministic round match seed matching `FF7QueensBloodClassic/src/tournament-session.ts`.
pub const fn tournament_match_seed(base_seed: u32, round: usize, attempt: usize) -> u32 {
    base_seed
        ^ (round as u32).wrapping_mul(0x9E37_79B1)
        ^ (attempt as u32).wrapping_mul(0x85EB_CA6B)
}

/// Pure deterministic 5+1 round Shinra-8 Cruise Tournament state machine.
/// Supports direct `Serialize`/`Deserialize` as well as integrity-checked `SavedTournament`
/// checkpoints via `to_saved()` / `from_saved()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentSession {
    seed: u32,
    player_deck: Vec<CardId>,
    current_round: usize,
    attempt: usize,
    retries_remaining: usize,
    round_settled: bool,
    round_won: Option<bool>,
    status: TournamentStatus,
    wins: usize,
    championship_won: bool,
    exhibition_cleared: bool,
    results: Vec<TournamentRoundResult>,
    recorded: RecordedGame,
}

impl TournamentSession {
    /// Start a new Shinra-8 Cruise Tournament using the embedded catalogs.
    pub fn start(player_deck: &[CardId], seed: u32) -> Result<Self, TournamentError> {
        Self::start_with_catalog(player_deck, seed, CardCatalog::embedded())
    }

    /// Start a new Shinra-8 Cruise Tournament using an explicit `CardCatalog`.
    pub fn start_with_catalog(
        player_deck: &[CardId],
        seed: u32,
        card_catalog: &CardCatalog,
    ) -> Result<Self, TournamentError> {
        let tour = TournamentCatalog::embedded();
        let round1 = tour
            .round(1)
            .ok_or_else(|| TournamentError::InvalidCatalog("missing round 1".into()))?;
        let recorded = RecordedGame::create_game_with_catalog(
            [player_deck, &round1.opponent_deck],
            tournament_match_seed(seed, 1, 0),
            Player::P1,
            RulesVersion::TurnDrawV1,
            card_catalog,
        )?;
        Ok(Self {
            seed,
            player_deck: player_deck.to_vec(),
            current_round: 1,
            attempt: 0,
            retries_remaining: tour.retries_per_round(),
            round_settled: false,
            round_won: None,
            status: TournamentStatus::InProgress,
            wins: 0,
            championship_won: false,
            exhibition_cleared: false,
            results: Vec::new(),
            recorded,
        })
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

    pub fn status(&self) -> TournamentStatus {
        self.status
    }

    pub fn round_spec(&self) -> &'static TournamentRoundSpec {
        TournamentCatalog::embedded()
            .round(self.current_round)
            .expect("tournament current_round must stay within 1..=total_rounds")
    }

    /// Commit P1's mulligan indices and auto-confirm P2's mulligan (keeping opening hand).
    pub fn mulligan(
        &mut self,
        player_indices: &[usize],
    ) -> Result<TournamentSnapshot, TournamentError> {
        if self.recorded.game().phase != Phase::Mulligan {
            return Err(TournamentError::MulliganComplete);
        }
        self.recorded.mulligan(Player::P1, player_indices)?;
        if !self.recorded.game().mulligan_done[Player::P2.index()] {
            self.recorded.mulligan(Player::P2, &[])?;
        }
        Ok(self.snapshot())
    }

    /// Commit a specific player's mulligan indices (for UIs driving P1 & P2 separately).
    pub fn mulligan_player(
        &mut self,
        player: Player,
        indices: &[usize],
    ) -> Result<TournamentSnapshot, TournamentError> {
        if self.recorded.game().phase != Phase::Mulligan {
            return Err(TournamentError::MulliganComplete);
        }
        self.recorded.mulligan(player, indices)?;
        Ok(self.snapshot())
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
    ) -> Result<TournamentSnapshot, TournamentError> {
        self.play_with_catalog(hand_index, row, col, CardCatalog::embedded())
    }

    pub fn play_with_catalog(
        &mut self,
        hand_index: usize,
        row: usize,
        col: usize,
        card_catalog: &CardCatalog,
    ) -> Result<TournamentSnapshot, TournamentError> {
        if self.round_settled {
            return Err(TournamentError::RoundAlreadySettled);
        }
        let turn = self.recorded.game().turn;
        self.recorded
            .play_with_catalog(turn, hand_index, row, col, card_catalog)?;
        self.sync_match_completion(card_catalog);
        Ok(self.snapshot())
    }

    /// Pass the turn for the currently active turn player (`self.game().turn`).
    pub fn pass(&mut self) -> Result<TournamentSnapshot, TournamentError> {
        self.pass_with_catalog(CardCatalog::embedded())
    }

    pub fn pass_with_catalog(
        &mut self,
        card_catalog: &CardCatalog,
    ) -> Result<TournamentSnapshot, TournamentError> {
        if self.round_settled {
            return Err(TournamentError::RoundAlreadySettled);
        }
        let turn = self.recorded.game().turn;
        self.recorded.pass_with_catalog(turn, card_catalog)?;
        self.sync_match_completion(card_catalog);
        Ok(self.snapshot())
    }

    /// Strict hidden-information observation view for the AI opponent (`Player::P2`).
    pub fn bot_view(&self) -> BotView {
        observe_game(self.recorded.game(), Player::P2)
    }

    fn sync_match_completion(&mut self, card_catalog: &CardCatalog) {
        if self.round_settled || self.recorded.game().phase != Phase::Finished {
            return;
        }
        let tour = TournamentCatalog::embedded();
        let spec = self.round_spec();
        let result = outcome_with_catalog(self.recorded.game(), card_catalog);
        let won = result.winner == Some(Player::P1);
        self.round_settled = true;
        self.round_won = Some(won);

        if won {
            self.wins += 1;
            self.results.push(TournamentRoundResult {
                round: spec.round,
                stage: spec.stage,
                opponent_id: spec.opponent_id.clone(),
                opponent_name_en: spec.opponent_name_en.clone(),
                opponent_name_zh: spec.opponent_name_zh.clone(),
                opponent_name_zh_tw: spec.opponent_name_zh_tw.clone(),
                opponent_name_ja: spec.opponent_name_ja.clone(),
                player_score: result.scores[0],
                opponent_score: result.scores[1],
                winner: result.winner,
                retries_used: self.attempt,
            });
            if spec.round == tour.main_rounds() {
                self.championship_won = true;
                self.status = TournamentStatus::Champion;
            } else if spec.is_exhibition {
                self.exhibition_cleared = true;
                self.status = TournamentStatus::ExhibitionCleared;
            }
            return;
        }

        // Loss or draw: allow 1 retry if remaining, otherwise settle tournament outcome.
        if self.retries_remaining == 0 {
            self.record_defeat(spec, result.scores, result.winner);
        }
    }

    fn record_defeat(
        &mut self,
        spec: &TournamentRoundSpec,
        scores: [i64; 2],
        winner: Option<Player>,
    ) {
        self.results.push(TournamentRoundResult {
            round: spec.round,
            stage: spec.stage,
            opponent_id: spec.opponent_id.clone(),
            opponent_name_en: spec.opponent_name_en.clone(),
            opponent_name_zh: spec.opponent_name_zh.clone(),
            opponent_name_zh_tw: spec.opponent_name_zh_tw.clone(),
            opponent_name_ja: spec.opponent_name_ja.clone(),
            player_score: scores[0],
            opponent_score: scores[1],
            winner,
            retries_used: self.attempt,
        });
        self.status = if spec.is_exhibition {
            TournamentStatus::Champion
        } else {
            TournamentStatus::Eliminated
        };
    }

    /// Consume the round's retry charge and restart the current match with a fresh attempt seed.
    pub fn retry_round(&mut self) -> Result<TournamentSnapshot, TournamentError> {
        self.retry_round_with_catalog(CardCatalog::embedded())
    }

    pub fn retry_round_with_catalog(
        &mut self,
        card_catalog: &CardCatalog,
    ) -> Result<TournamentSnapshot, TournamentError> {
        if !self.round_settled
            || self.round_won != Some(false)
            || self.retries_remaining == 0
            || self.status != TournamentStatus::InProgress
        {
            return Err(TournamentError::RetryUnavailable);
        }
        let spec = self.round_spec();
        let next_attempt = self.attempt + 1;
        let recorded = RecordedGame::create_game_with_catalog(
            [&self.player_deck, &spec.opponent_deck],
            tournament_match_seed(self.seed, spec.round, next_attempt),
            Player::P1,
            RulesVersion::TurnDrawV1,
            card_catalog,
        )?;
        self.retries_remaining -= 1;
        self.attempt = next_attempt;
        self.round_settled = false;
        self.round_won = None;
        self.recorded = recorded;
        Ok(self.snapshot())
    }

    /// Decline the remaining retry after a non-win and finalize elimination (or keep Champion
    /// status if conceding the optional Round 6 exhibition).
    pub fn concede(&mut self) -> Result<TournamentSnapshot, TournamentError> {
        self.concede_with_catalog(CardCatalog::embedded())
    }

    pub fn concede_with_catalog(
        &mut self,
        card_catalog: &CardCatalog,
    ) -> Result<TournamentSnapshot, TournamentError> {
        if !self.round_settled
            || self.round_won != Some(false)
            || self.status != TournamentStatus::InProgress
        {
            return Err(TournamentError::ConcedeUnavailable);
        }
        let spec = self.round_spec();
        let result = outcome_with_catalog(self.recorded.game(), card_catalog);
        self.retries_remaining = 0;
        self.record_defeat(spec, result.scores, result.winner);
        Ok(self.snapshot())
    }

    /// Advance to the next main bracket round (Rounds 1..4 -> 2..5).
    pub fn advance_round(&mut self) -> Result<TournamentSnapshot, TournamentError> {
        self.advance_round_with_catalog(CardCatalog::embedded())
    }

    pub fn advance_round_with_catalog(
        &mut self,
        card_catalog: &CardCatalog,
    ) -> Result<TournamentSnapshot, TournamentError> {
        let tour = TournamentCatalog::embedded();
        if !self.round_settled
            || self.round_won != Some(true)
            || self.current_round >= tour.main_rounds()
        {
            return Err(TournamentError::AdvanceUnavailable);
        }
        self.begin_round(self.current_round + 1, card_catalog)
    }

    /// Unlock and start the Round 6 Bonus Exhibition against Red XIII · Overfang after winning
    /// the Final (Round 5).
    pub fn start_exhibition(&mut self) -> Result<TournamentSnapshot, TournamentError> {
        self.start_exhibition_with_catalog(CardCatalog::embedded())
    }

    pub fn start_exhibition_with_catalog(
        &mut self,
        card_catalog: &CardCatalog,
    ) -> Result<TournamentSnapshot, TournamentError> {
        let tour = TournamentCatalog::embedded();
        if !self.championship_won
            || self.current_round != tour.main_rounds()
            || !self.round_settled
            || self.round_won != Some(true)
        {
            return Err(TournamentError::ExhibitionUnavailable);
        }
        self.begin_round(tour.total_rounds(), card_catalog)
    }

    fn begin_round(
        &mut self,
        round: usize,
        card_catalog: &CardCatalog,
    ) -> Result<TournamentSnapshot, TournamentError> {
        let tour = TournamentCatalog::embedded();
        let spec = tour
            .round(round)
            .ok_or_else(|| TournamentError::InvalidCatalog(format!("missing round {round}")))?;
        let recorded = RecordedGame::create_game_with_catalog(
            [&self.player_deck, &spec.opponent_deck],
            tournament_match_seed(self.seed, spec.round, 0),
            Player::P1,
            RulesVersion::TurnDrawV1,
            card_catalog,
        )?;
        self.current_round = round;
        self.attempt = 0;
        self.retries_remaining = tour.retries_per_round();
        self.round_settled = false;
        self.round_won = None;
        self.status = TournamentStatus::InProgress;
        self.recorded = recorded;
        Ok(self.snapshot())
    }

    /// Produce an immutable snapshot with bracket tree status flags for UI rendering.
    pub fn snapshot(&self) -> TournamentSnapshot {
        let tour = TournamentCatalog::embedded();
        let spec = self.round_spec().clone();
        let result_by_round: BTreeMap<usize, &TournamentRoundResult> =
            self.results.iter().map(|r| (r.round, r)).collect();

        let bracket = tour
            .rounds()
            .iter()
            .map(|r| {
                if let Some(rec) = result_by_round.get(&r.round) {
                    BracketEntry {
                        round: r.round,
                        stage: r.stage,
                        stage_en: r.stage_en.clone(),
                        stage_zh: r.stage_zh.clone(),
                        stage_zh_tw: r.stage_zh_tw.clone(),
                        stage_ja: r.stage_ja.clone(),
                        is_exhibition: r.is_exhibition,
                        opponent_id: r.opponent_id.clone(),
                        opponent_name_en: r.opponent_name_en.clone(),
                        opponent_name_zh: r.opponent_name_zh.clone(),
                        opponent_name_zh_tw: r.opponent_name_zh_tw.clone(),
                        opponent_name_ja: r.opponent_name_ja.clone(),
                        status: if rec.winner == Some(Player::P1) {
                            BracketNodeStatus::Won
                        } else {
                            BracketNodeStatus::Lost
                        },
                        player_score: Some(rec.player_score),
                        opponent_score: Some(rec.opponent_score),
                    }
                } else if r.round == self.current_round {
                    BracketEntry {
                        round: r.round,
                        stage: r.stage,
                        stage_en: r.stage_en.clone(),
                        stage_zh: r.stage_zh.clone(),
                        stage_zh_tw: r.stage_zh_tw.clone(),
                        stage_ja: r.stage_ja.clone(),
                        is_exhibition: r.is_exhibition,
                        opponent_id: r.opponent_id.clone(),
                        opponent_name_en: r.opponent_name_en.clone(),
                        opponent_name_zh: r.opponent_name_zh.clone(),
                        opponent_name_zh_tw: r.opponent_name_zh_tw.clone(),
                        opponent_name_ja: r.opponent_name_ja.clone(),
                        status: BracketNodeStatus::Active,
                        player_score: None,
                        opponent_score: None,
                    }
                } else if r.is_exhibition && !self.championship_won {
                    BracketEntry {
                        round: r.round,
                        stage: r.stage,
                        stage_en: r.stage_en.clone(),
                        stage_zh: r.stage_zh.clone(),
                        stage_zh_tw: r.stage_zh_tw.clone(),
                        stage_ja: r.stage_ja.clone(),
                        is_exhibition: r.is_exhibition,
                        opponent_id: r.opponent_id.clone(),
                        opponent_name_en: r.opponent_name_en.clone(),
                        opponent_name_zh: r.opponent_name_zh.clone(),
                        opponent_name_zh_tw: r.opponent_name_zh_tw.clone(),
                        opponent_name_ja: r.opponent_name_ja.clone(),
                        status: BracketNodeStatus::Locked,
                        player_score: None,
                        opponent_score: None,
                    }
                } else {
                    BracketEntry {
                        round: r.round,
                        stage: r.stage,
                        stage_en: r.stage_en.clone(),
                        stage_zh: r.stage_zh.clone(),
                        stage_zh_tw: r.stage_zh_tw.clone(),
                        stage_ja: r.stage_ja.clone(),
                        is_exhibition: r.is_exhibition,
                        opponent_id: r.opponent_id.clone(),
                        opponent_name_en: r.opponent_name_en.clone(),
                        opponent_name_zh: r.opponent_name_zh.clone(),
                        opponent_name_zh_tw: r.opponent_name_zh_tw.clone(),
                        opponent_name_ja: r.opponent_name_ja.clone(),
                        status: BracketNodeStatus::Pending,
                        player_score: None,
                        opponent_score: None,
                    }
                }
            })
            .collect();

        let can_retry = self.round_settled
            && self.round_won == Some(false)
            && self.retries_remaining > 0
            && self.status == TournamentStatus::InProgress;
        let can_advance = self.round_settled
            && self.round_won == Some(true)
            && self.current_round < tour.main_rounds();
        let can_start_exhibition = self.championship_won
            && self.current_round == tour.main_rounds()
            && self.round_settled
            && self.round_won == Some(true);

        TournamentSnapshot {
            seed: self.seed,
            current_round: self.current_round,
            main_rounds: tour.main_rounds(),
            total_rounds: tour.total_rounds(),
            status: self.status,
            round_spec: spec,
            round_settled: self.round_settled,
            round_won: self.round_won,
            retries_remaining: self.retries_remaining,
            attempt: self.attempt,
            can_retry,
            can_advance,
            can_start_exhibition,
            wins: self.wins,
            championship_won: self.championship_won,
            exhibition_cleared: self.exhibition_cleared,
            results: self.results.clone(),
            bracket,
            game: self.recorded.game().clone(),
        }
    }

    /// Export a compact, integrity-checked resume checkpoint (`SavedTournament`).
    pub fn to_saved(&self) -> SavedTournament {
        SavedTournament {
            schema_version: TOURNAMENT_SCHEMA_VERSION,
            seed: self.seed,
            player_deck: self.player_deck.clone(),
            current_round: self.current_round,
            attempt: self.attempt,
            retries_remaining: self.retries_remaining,
            round_settled: self.round_settled,
            round_won: self.round_won,
            status: self.status,
            wins: self.wins,
            championship_won: self.championship_won,
            exhibition_cleared: self.exhibition_cleared,
            results: self.results.clone(),
            replay: self.recorded.export_replay(),
            state_check: state_check(self.recorded.game()),
        }
    }

    /// Restore a `TournamentSession` from a `SavedTournament`, replaying and verifying
    /// `state_check` deterministically against the embedded card catalog.
    pub fn from_saved(saved: &SavedTournament) -> Result<Self, TournamentError> {
        Self::from_saved_with_catalog(saved, CardCatalog::embedded())
    }

    pub fn from_saved_with_catalog(
        saved: &SavedTournament,
        card_catalog: &CardCatalog,
    ) -> Result<Self, TournamentError> {
        if saved.schema_version != TOURNAMENT_SCHEMA_VERSION {
            return Err(TournamentError::UnsupportedSchemaVersion(
                saved.schema_version,
            ));
        }
        let tour = TournamentCatalog::embedded();
        if saved.current_round == 0 || saved.current_round > tour.total_rounds() {
            return Err(TournamentError::InvalidSavedState(format!(
                "current_round {} out of bounds 1..={}",
                saved.current_round,
                tour.total_rounds()
            )));
        }
        validate_deck(&saved.player_deck, card_catalog)
            .map_err(|e| TournamentError::InvalidSavedState(e.to_string()))?;

        let recorded = replay_recorded_with_catalog(&saved.replay, card_catalog)
            .map_err(|e| TournamentError::InvalidSavedState(e.to_string()))?;
        let actual_check = state_check(recorded.game());
        if actual_check != saved.state_check {
            return Err(TournamentError::InvalidSavedState(format!(
                "state_check mismatch: expected '{}', got '{actual_check}'",
                saved.state_check
            )));
        }
        if saved.round_settled && recorded.game().phase != Phase::Finished {
            return Err(TournamentError::InvalidSavedState(
                "round_settled is true but replayed game is not finished".into(),
            ));
        }

        Ok(Self {
            seed: saved.seed,
            player_deck: saved.player_deck.clone(),
            current_round: saved.current_round,
            attempt: saved.attempt,
            retries_remaining: saved.retries_remaining,
            round_settled: saved.round_settled,
            round_won: saved.round_won,
            status: saved.status,
            wins: saved.wins,
            championship_won: saved.championship_won,
            exhibition_cleared: saved.exhibition_cleared,
            results: saved.results.clone(),
            recorded,
        })
    }
}
