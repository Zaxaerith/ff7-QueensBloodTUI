// SPDX-License-Identifier: GPL-3.0-only
//! Pure rule-layer editable custom puzzle model (`WorkshopDraft`), readiness validation
//! separating unfinished drafts from launchable/solvable/shareable puzzles, DFS solvability
//! wrapper, and lossless `QBP1-` import/export integration for Puzzle Workshop.

use crate::card::{Ability, CardId};
use crate::catalog::CardCatalog;
use crate::engine::{
    COLS, EngineError, Game, MAX_SAFE_POWER, Phase, Player, Position, PositionTile, ROWS,
    RulesVersion, ScoreBreakdown, create_position_with_catalog, legal_moves_with_catalog,
    score_breakdown_with_catalog,
};
use crate::i18n::Locale;
use crate::puzzle::{
    DEFAULT_PUZZLE_SOLVER_MAX_STATES, PuzzleActionMode, PuzzleCatalog, PuzzleCategory,
    PuzzleDefinition, PuzzleError, PuzzleSession, PuzzleSolvabilityResult, PuzzleWinCondition,
    PuzzleWinningMove, validate_puzzle_definition, verify_puzzle_solvable,
};
use crate::puzzle_code::{
    CustomPuzzleSpec, DEFAULT_CUSTOM_PUZZLE_TITLE, MAX_PUZZLE_HAND_SIZE, MAX_PUZZLE_TITLE_BYTES,
    MAX_PUZZLE_TITLE_CHARS, MIN_PUZZLE_HAND_SIZE, PuzzleCodeError, decode_puzzle_code_with_catalog,
    encode_puzzle_code_with_catalog, puzzle_definition_to_custom_spec_with_catalog,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const WORKSHOP_SCHEMA_VERSION: u32 = 1;
pub const MIN_WORKSHOP_TILE_BONUS: i16 = -99;
pub const MAX_WORKSHOP_TILE_BONUS: i16 = 99;
pub const MAX_WORKSHOP_HAND_SIZE: usize = 15;
pub const WORKSHOP_CUSTOM_PUZZLE_ID: &str = "cc-workshop";

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum WorkshopError {
    #[error("board coordinates ({row}, {col}) out of 3x5 bounds")]
    OutOfBounds { row: usize, col: usize },
    #[error("invalid pawn rank {0} (expected 1..=3)")]
    InvalidPawnRank(u8),
    #[error(
        "invalid tile_bonus {0} (expected {MIN_WORKSHOP_TILE_BONUS}..={MAX_WORKSHOP_TILE_BONUS})"
    )]
    InvalidTileBonus(i16),
    #[error("unknown card ID #{0}")]
    UnknownCard(CardId),
    #[error("tile ({row}, {col}) does not contain a placed card")]
    NoCardAtTile { row: usize, col: usize },
    #[error("hand index {index} out of bounds for {player:?} (len {len})")]
    HandIndexOutOfBounds {
        player: Player,
        index: usize,
        len: usize,
    },
    #[error("hand size exceeds workshop limit ({MAX_WORKSHOP_HAND_SIZE})")]
    HandLimitExceeded,
    #[error("permanent power delta {0} exceeds supported range")]
    InvalidPermanentDelta(i64),
    #[error("card #{card_id} has no threshold ability at index {ability_index}")]
    InvalidThresholdIndex {
        card_id: CardId,
        ability_index: usize,
    },
    #[error("invalid phase {phase:?} with pass count {passes}")]
    InvalidPhasePasses { phase: Phase, passes: u8 },
    #[error("official puzzle '{0}' not found")]
    OfficialPuzzleNotFound(String),
    #[error("draft is not a valid playable puzzle: {0}")]
    DraftNotPlayablePuzzle(String),
    #[error(transparent)]
    Engine(#[from] EngineError),
    #[error(transparent)]
    Puzzle(#[from] PuzzleError),
    #[error(transparent)]
    PuzzleCode(#[from] PuzzleCodeError),
}

/// Editable single cell inside a 3x5 Puzzle Workshop board.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkshopTile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<Player>,
    #[serde(default)]
    pub pawns: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_id: Option<CardId>,
    #[serde(default)]
    pub permanent_delta: i64,
    #[serde(default)]
    pub enhanced_once: bool,
    #[serde(default)]
    pub enfeebled_once: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub thresholds: Vec<usize>,
    #[serde(default)]
    pub tile_bonus: i16,
}

impl WorkshopTile {
    /// Returns `true` when the cell has no owner, pawns, card, or terrain bonus.
    pub fn is_completely_empty(&self) -> bool {
        self.owner.is_none()
            && self.pawns == 0
            && self.card_id.is_none()
            && self.tile_bonus == 0
            && self.permanent_delta == 0
            && !self.enhanced_once
            && !self.enfeebled_once
            && self.thresholds.is_empty()
    }

    /// Returns `true` when the cell carries no card-state overrides or terrain bonus beyond
    /// what `QBP1-` v1 encodes.
    pub fn is_qbp1_compatible(&self) -> bool {
        self.tile_bonus == 0
            && self.permanent_delta == 0
            && !self.enhanced_once
            && !self.enfeebled_once
            && self.thresholds.is_empty()
    }

    fn clear_occupant(&mut self) {
        self.owner = None;
        self.pawns = 0;
        self.card_id = None;
        self.permanent_delta = 0;
        self.enhanced_once = false;
        self.enfeebled_once = false;
        self.thresholds.clear();
    }
}

/// Readiness tier distinguishing incomplete editing drafts from launchable, solvable,
/// and `QBP1-`-shareable puzzles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorkshopReadiness {
    /// Draft has invalid or incomplete state and cannot start a rules-valid engine position.
    DraftIncomplete,
    /// Draft builds a valid `Game` position (e.g., 2-sided sandbox or empty P1 hand),
    /// but does not satisfy `FixedHandSolo` Card Carnival puzzle invariants.
    PlayablePositionOnly,
    /// Draft is a valid `FixedHandSolo` puzzle ready to play and DFS-solve,
    /// but uses advanced features (`tile_bonus`, power overrides, >7 hand, etc.) outside `QBP1-` v1.
    PlayablePuzzle,
    /// Draft is a valid `FixedHandSolo` puzzle that can play, DFS-solve, AND export to `QBP1-`.
    ShareablePuzzle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorkshopIssueSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorkshopIssueCode {
    EmptyTitle,
    TitleTooLong,
    UnknownCard,
    InvalidTileState,
    InvalidTileBonus,
    InvalidPermanentDelta,
    InvalidThreshold,
    InvalidPhasePasses,
    EngineStabilizationFailed,
    EmptyPlayerHand,
    HandTooLargeForQbp1,
    OpponentHandNotEmpty,
    DecksNotEmpty,
    DiscardNotEmptyForQbp1,
    NonP1Turn,
    NonPlayingPhase,
    NonZeroPasses,
    BoardFullNoReplaceTarget,
    NoLegalOpeningMove,
    Qbp1UnsupportedFeature,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkshopIssue {
    pub severity: WorkshopIssueSeverity,
    pub code: WorkshopIssueCode,
    pub message: String,
}

/// Structured validation result for a `WorkshopDraft`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkshopValidationReport {
    pub readiness: WorkshopReadiness,
    pub can_start_position: bool,
    pub can_start_puzzle: bool,
    pub can_solve: bool,
    pub can_export_qbp1: bool,
    pub p1_legal_move_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_scores: Option<[i64; 2]>,
    pub issues: Vec<WorkshopIssue>,
    pub qbp1_blockers: Vec<String>,
}

/// Explicit outcome classification for reusing `verify_puzzle_solvable`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorkshopSolveStatus {
    /// Verified winning move line found.
    Solved,
    /// Exhausted the reachable search space without finding a winning line.
    Unsolvable,
    /// Reached `max_states` budget before proving solvable or unsolvable.
    BudgetExhausted,
}

/// Actual DFS solver report returned to TUI Workshop and CLI callers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkshopSolveReport {
    pub status: WorkshopSolveStatus,
    pub solvable: bool,
    pub budget_exhausted: bool,
    pub max_states: usize,
    pub explored_states: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub winning_moves: Option<Vec<PuzzleWinningMove>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_scores: Option<[i64; 2]>,
}

impl WorkshopSolveReport {
    pub fn from_solvability(result: PuzzleSolvabilityResult, max_states: usize) -> Self {
        let status = if result.solvable {
            WorkshopSolveStatus::Solved
        } else if result.budget_exhausted {
            WorkshopSolveStatus::BudgetExhausted
        } else {
            WorkshopSolveStatus::Unsolvable
        };
        Self {
            status,
            solvable: result.solvable,
            budget_exhausted: result.budget_exhausted,
            max_states,
            explored_states: result.explored_states,
            winning_moves: result.winning_moves,
            final_scores: result.final_scores,
        }
    }
}

/// Validated, immutable puzzle snapshot derived from a `WorkshopDraft`.
/// Guarantees `PuzzleSession::new_with_catalog` and `verify_puzzle_solvable` can run cleanly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedWorkshopPuzzle {
    definition: PuzzleDefinition,
    preview_game: Game,
    custom_spec: Option<CustomPuzzleSpec>,
    qbp1_blockers: Vec<String>,
}

impl ValidatedWorkshopPuzzle {
    pub fn definition(&self) -> &PuzzleDefinition {
        &self.definition
    }

    pub fn preview_game(&self) -> &Game {
        &self.preview_game
    }

    pub fn score_breakdown(&self, catalog: &CardCatalog) -> ScoreBreakdown {
        score_breakdown_with_catalog(&self.preview_game, catalog)
    }

    pub fn can_export_qbp1(&self) -> bool {
        self.custom_spec.is_some()
    }

    pub fn qbp1_blockers(&self) -> &[String] {
        &self.qbp1_blockers
    }

    pub fn custom_spec(&self) -> Option<&CustomPuzzleSpec> {
        self.custom_spec.as_ref()
    }

    pub fn start_session(&self) -> Result<PuzzleSession, PuzzleError> {
        self.start_session_with_catalog(CardCatalog::embedded())
    }

    pub fn start_session_with_catalog(
        &self,
        catalog: &CardCatalog,
    ) -> Result<PuzzleSession, PuzzleError> {
        PuzzleSession::new_with_catalog(&self.definition, catalog)
    }

    pub fn solve(&self, max_states: usize) -> Result<WorkshopSolveReport, PuzzleError> {
        self.solve_with_catalog(CardCatalog::embedded(), max_states)
    }

    pub fn solve_with_catalog(
        &self,
        catalog: &CardCatalog,
        max_states: usize,
    ) -> Result<WorkshopSolveReport, PuzzleError> {
        let raw = verify_puzzle_solvable(&self.definition, catalog, max_states)?;
        Ok(WorkshopSolveReport::from_solvability(raw, max_states))
    }

    pub fn export_qbp1_code(&self) -> Result<String, PuzzleCodeError> {
        self.export_qbp1_code_with_catalog(CardCatalog::embedded())
    }

    pub fn export_qbp1_code_with_catalog(
        &self,
        catalog: &CardCatalog,
    ) -> Result<String, PuzzleCodeError> {
        let Some(ref spec) = self.custom_spec else {
            let reason = self
                .qbp1_blockers
                .first()
                .cloned()
                .unwrap_or_else(|| "Puzzle uses features outside QBP1- v1".into());
            return Err(PuzzleCodeError::InvalidSpec(reason));
        };
        encode_puzzle_code_with_catalog(spec, catalog)
    }
}

fn default_workshop_schema_version() -> u32 {
    WORKSHOP_SCHEMA_VERSION
}

fn default_workshop_rules_version() -> RulesVersion {
    RulesVersion::TurnDrawV1
}

fn default_workshop_seed() -> u32 {
    1
}

fn default_workshop_phase() -> Phase {
    Phase::Playing
}

fn default_workshop_turn() -> Player {
    Player::P1
}

/// Freely editable Puzzle Workshop draft (serializable for local draft persistence).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkshopDraft {
    #[serde(default = "default_workshop_schema_version")]
    pub schema_version: u32,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_puzzle_id: Option<String>,
    #[serde(default = "default_workshop_rules_version")]
    pub rules_version: RulesVersion,
    #[serde(default)]
    pub no_turn_draw: bool,
    #[serde(default = "default_workshop_seed")]
    pub seed: u32,
    #[serde(default = "default_workshop_phase")]
    pub phase: Phase,
    #[serde(default = "default_workshop_turn")]
    pub turn: Player,
    #[serde(default)]
    pub passes: u8,
    pub board: [[WorkshopTile; COLS]; ROWS],
    pub hands: [Vec<CardId>; 2],
    #[serde(default)]
    pub decks: [Vec<CardId>; 2],
    #[serde(default)]
    pub discard: [Vec<CardId>; 2],
}

impl Default for WorkshopDraft {
    fn default() -> Self {
        Self::new(DEFAULT_CUSTOM_PUZZLE_TITLE)
    }
}

impl WorkshopDraft {
    /// Create a fresh empty 3x5 editable draft.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            schema_version: WORKSHOP_SCHEMA_VERSION,
            title: title.into(),
            notes: String::new(),
            source_puzzle_id: None,
            rules_version: RulesVersion::TurnDrawV1,
            no_turn_draw: false,
            seed: 1,
            phase: Phase::Playing,
            turn: Player::P1,
            passes: 0,
            board: std::array::from_fn(|_| std::array::from_fn(|_| WorkshopTile::default())),
            hands: [Vec::new(), Vec::new()],
            decks: [Vec::new(), Vec::new()],
            discard: [Vec::new(), Vec::new()],
        }
    }

    /// Create a draft pre-populated with standard left/right rank-1 opening pawns.
    pub fn with_standard_opening(title: impl Into<String>) -> Self {
        let mut draft = Self::new(title);
        for row in &mut draft.board {
            row[0].owner = Some(Player::P1);
            row[0].pawns = 1;
            row[COLS - 1].owner = Some(Player::P2);
            row[COLS - 1].pawns = 1;
        }
        draft
    }

    /// Load an arbitrary sparse engine `Position` into an editable `WorkshopDraft`.
    pub fn from_position(
        title: impl Into<String>,
        pos: &Position,
        rules_version: RulesVersion,
    ) -> Result<Self, WorkshopError> {
        let mut draft = Self::new(title);
        draft.rules_version = rules_version;
        draft.no_turn_draw = pos.no_turn_draw.unwrap_or(false);
        draft.seed = pos.seed.unwrap_or(1);
        draft.phase = pos.phase.unwrap_or(Phase::Playing);
        draft.turn = pos.turn.unwrap_or(Player::P1);
        draft.passes = pos
            .passes
            .unwrap_or(if draft.phase == Phase::Finished { 2 } else { 0 });
        draft.hands = pos.hands.clone();
        if let Some(ref decks) = pos.decks {
            draft.decks = decks.clone();
        }
        if let Some(ref discard) = pos.discard {
            draft.discard = discard.clone();
        }

        if let Some(ref tiles) = pos.board {
            for tile in tiles {
                if tile.row >= ROWS || tile.col >= COLS {
                    return Err(WorkshopError::OutOfBounds {
                        row: tile.row,
                        col: tile.col,
                    });
                }
                let cell = &mut draft.board[tile.row][tile.col];
                cell.owner = tile.owner;
                cell.pawns = tile.pawns.unwrap_or(0);
                cell.card_id = tile.card_id;
                cell.permanent_delta = tile.permanent_delta.unwrap_or(0);
                cell.enhanced_once = tile.enhanced_once.unwrap_or(false);
                cell.enfeebled_once = tile.enfeebled_once.unwrap_or(false);
                cell.thresholds = tile.thresholds.clone().unwrap_or_default();
                cell.tile_bonus = tile.tile_bonus.unwrap_or(0);
            }
        } else {
            for row in &mut draft.board {
                row[0].owner = Some(Player::P1);
                row[0].pawns = 1;
                row[COLS - 1].owner = Some(Player::P2);
                row[COLS - 1].pawns = 1;
            }
        }

        Ok(draft)
    }

    /// Clone any `PuzzleDefinition` (including an official 22-stage puzzle) into an independent
    /// editable draft without touching official catalog data.
    pub fn from_puzzle_definition(
        def: &PuzzleDefinition,
        title_override: Option<&str>,
    ) -> Result<Self, WorkshopError> {
        let title = title_override
            .or(def.english_title.as_deref())
            .or(def.title_en.as_deref())
            .unwrap_or(&def.id);
        let mut draft = Self::from_position(title, &def.initial, def.rules_version)?;
        draft.source_puzzle_id = Some(def.id.clone());
        if let Some(ref hint) = def.hint_en {
            draft.notes = hint.clone();
        }
        Ok(draft)
    }

    /// Copy one of the 22 official Card Carnival puzzles into an independent editable draft.
    pub fn from_official_puzzle_with_catalogs(
        puzzle_id: &str,
        locale: Locale,
        puzzle_catalog: &PuzzleCatalog,
    ) -> Result<Self, WorkshopError> {
        let Some(def) = puzzle_catalog.get(puzzle_id) else {
            return Err(WorkshopError::OfficialPuzzleNotFound(puzzle_id.to_string()));
        };
        let localized_title = puzzle_catalog.title(puzzle_id, locale);
        let mut draft = Self::from_puzzle_definition(def, Some(localized_title))?;
        if let Some(hint) = puzzle_catalog.hint(puzzle_id, locale) {
            draft.notes = hint.to_string();
        }
        Ok(draft)
    }

    /// Copy an official Card Carnival puzzle using the embedded 22-stage catalog.
    pub fn from_official_puzzle(puzzle_id: &str, locale: Locale) -> Result<Self, WorkshopError> {
        Self::from_official_puzzle_with_catalogs(puzzle_id, locale, PuzzleCatalog::embedded())
    }

    /// Load a `CustomPuzzleSpec` into an editable `WorkshopDraft`.
    pub fn from_custom_spec(spec: &CustomPuzzleSpec) -> Result<Self, WorkshopError> {
        let mut draft = Self::new(spec.title.clone());
        draft.hands[0] = spec.hand.clone();
        for tile in &spec.board {
            if tile.row >= ROWS || tile.col >= COLS {
                return Err(WorkshopError::OutOfBounds {
                    row: tile.row,
                    col: tile.col,
                });
            }
            let cell = &mut draft.board[tile.row][tile.col];
            cell.clear_occupant();
            cell.owner = Some(tile.owner);
            if let Some(card_id) = tile.card_id {
                cell.card_id = Some(card_id);
            } else if let Some(pawns) = tile.pawns {
                cell.pawns = pawns;
            }
        }
        Ok(draft)
    }

    /// Import an existing `QBP1-` share code into an editable `WorkshopDraft`.
    pub fn from_qbp1_code_with_catalog(
        raw: &str,
        catalog: &CardCatalog,
    ) -> Result<Self, WorkshopError> {
        let decoded = decode_puzzle_code_with_catalog(raw, catalog)?;
        Self::from_custom_spec(&decoded.spec)
    }

    /// Import a `QBP1-` share code using the embedded 166-card catalog.
    pub fn from_qbp1_code(raw: &str) -> Result<Self, WorkshopError> {
        Self::from_qbp1_code_with_catalog(raw, CardCatalog::embedded())
    }

    fn check_coords(row: usize, col: usize) -> Result<(), WorkshopError> {
        if row >= ROWS || col >= COLS {
            return Err(WorkshopError::OutOfBounds { row, col });
        }
        Ok(())
    }

    pub fn tile(&self, row: usize, col: usize) -> Result<&WorkshopTile, WorkshopError> {
        Self::check_coords(row, col)?;
        Ok(&self.board[row][col])
    }

    /// Clear cell ownership, pawns, and card while preserving terrain `tile_bonus`.
    pub fn clear_tile(&mut self, row: usize, col: usize) -> Result<(), WorkshopError> {
        Self::check_coords(row, col)?;
        self.board[row][col].clear_occupant();
        Ok(())
    }

    /// Clear everything on a cell, including terrain `tile_bonus`.
    pub fn clear_tile_all(&mut self, row: usize, col: usize) -> Result<(), WorkshopError> {
        Self::check_coords(row, col)?;
        self.board[row][col] = WorkshopTile::default();
        Ok(())
    }

    /// Clear the entire 3x5 board (cards, pawns, owners, and terrain bonuses).
    pub fn clear_board(&mut self) {
        self.board = std::array::from_fn(|_| std::array::from_fn(|_| WorkshopTile::default()));
    }

    /// Set cell ownership while keeping tile invariants coherent:
    /// - `None`: clears card and pawns (keeps `tile_bonus`).
    /// - `Some(player)`: flips owner of an existing card/pawns, or places a rank-1 pawn if empty.
    pub fn set_owner(
        &mut self,
        row: usize,
        col: usize,
        owner: Option<Player>,
    ) -> Result<(), WorkshopError> {
        Self::check_coords(row, col)?;
        let cell = &mut self.board[row][col];
        match owner {
            None => cell.clear_occupant(),
            Some(p) => {
                cell.owner = Some(p);
                if cell.card_id.is_none() && cell.pawns == 0 {
                    cell.pawns = 1;
                }
            }
        }
        Ok(())
    }

    /// Set pawn rank (`0` clears empty tile occupancy; `1..=3` replaces any card with pawns,
    /// retaining existing owner or defaulting to `Player::P1`).
    pub fn set_pawns(&mut self, row: usize, col: usize, pawns: u8) -> Result<(), WorkshopError> {
        Self::check_coords(row, col)?;
        if pawns > 3 {
            return Err(WorkshopError::InvalidPawnRank(pawns));
        }
        let cell = &mut self.board[row][col];
        if pawns == 0 {
            cell.clear_occupant();
        } else {
            let owner = cell.owner.unwrap_or(Player::P1);
            cell.clear_occupant();
            cell.owner = Some(owner);
            cell.pawns = pawns;
        }
        Ok(())
    }

    /// Explicitly set an owned pawn rank (`1..=3`), replacing any card and preserving `tile_bonus`.
    pub fn set_pawn(
        &mut self,
        row: usize,
        col: usize,
        owner: Player,
        pawns: u8,
    ) -> Result<(), WorkshopError> {
        Self::check_coords(row, col)?;
        if !(1..=3).contains(&pawns) {
            return Err(WorkshopError::InvalidPawnRank(pawns));
        }
        let cell = &mut self.board[row][col];
        cell.clear_occupant();
        cell.owner = Some(owner);
        cell.pawns = pawns;
        Ok(())
    }

    /// Place a catalog-verified card on `(row, col)` for `owner`, clearing pawns and resetting
    /// per-card delta/status overrides while preserving `tile_bonus`.
    pub fn place_card_with_catalog(
        &mut self,
        row: usize,
        col: usize,
        owner: Player,
        card_id: CardId,
        catalog: &CardCatalog,
    ) -> Result<(), WorkshopError> {
        Self::check_coords(row, col)?;
        if !catalog.contains(card_id) {
            return Err(WorkshopError::UnknownCard(card_id));
        }
        let cell = &mut self.board[row][col];
        cell.clear_occupant();
        cell.owner = Some(owner);
        cell.card_id = Some(card_id);
        Ok(())
    }

    /// Place a card using the embedded 166-card catalog.
    pub fn place_card(
        &mut self,
        row: usize,
        col: usize,
        owner: Player,
        card_id: CardId,
    ) -> Result<(), WorkshopError> {
        self.place_card_with_catalog(row, col, owner, card_id, CardCatalog::embedded())
    }

    /// Remove any placed card on `(row, col)` while preserving `tile_bonus`.
    pub fn remove_card(&mut self, row: usize, col: usize) -> Result<(), WorkshopError> {
        Self::check_coords(row, col)?;
        let cell = &mut self.board[row][col];
        if cell.card_id.is_some() {
            cell.clear_occupant();
        }
        Ok(())
    }

    /// Configure legal power & status overrides on an existing placed card at `(row, col)`.
    #[allow(clippy::too_many_arguments)]
    pub fn set_card_power_state_with_catalog(
        &mut self,
        row: usize,
        col: usize,
        permanent_delta: i64,
        enhanced_once: bool,
        enfeebled_once: bool,
        mut thresholds: Vec<usize>,
        catalog: &CardCatalog,
    ) -> Result<(), WorkshopError> {
        Self::check_coords(row, col)?;
        let Some(card_id) = self.board[row][col].card_id else {
            return Err(WorkshopError::NoCardAtTile { row, col });
        };
        let Some(def) = catalog.get(card_id) else {
            return Err(WorkshopError::UnknownCard(card_id));
        };
        if permanent_delta.abs() > MAX_SAFE_POWER {
            return Err(WorkshopError::InvalidPermanentDelta(permanent_delta));
        }
        thresholds.sort_unstable();
        thresholds.dedup();
        for &ability_index in &thresholds {
            if !matches!(
                def.abilities.get(ability_index),
                Some(Ability::Threshold { .. })
            ) {
                return Err(WorkshopError::InvalidThresholdIndex {
                    card_id,
                    ability_index,
                });
            }
        }
        let cell = &mut self.board[row][col];
        cell.permanent_delta = permanent_delta;
        cell.enhanced_once = enhanced_once;
        cell.enfeebled_once = enfeebled_once;
        cell.thresholds = thresholds;
        Ok(())
    }

    /// Configure legal power & status overrides using the embedded catalog.
    pub fn set_card_power_state(
        &mut self,
        row: usize,
        col: usize,
        permanent_delta: i64,
        enhanced_once: bool,
        enfeebled_once: bool,
        thresholds: Vec<usize>,
    ) -> Result<(), WorkshopError> {
        self.set_card_power_state_with_catalog(
            row,
            col,
            permanent_delta,
            enhanced_once,
            enfeebled_once,
            thresholds,
            CardCatalog::embedded(),
        )
    }

    /// Increment/decrement `permanent_delta` on an existing board card, returning the new delta.
    pub fn adjust_card_permanent_delta(
        &mut self,
        row: usize,
        col: usize,
        step: i64,
    ) -> Result<i64, WorkshopError> {
        Self::check_coords(row, col)?;
        let cell = &mut self.board[row][col];
        if cell.card_id.is_none() {
            return Err(WorkshopError::NoCardAtTile { row, col });
        }
        let next = cell.permanent_delta.saturating_add(step);
        if next.abs() > MAX_SAFE_POWER {
            return Err(WorkshopError::InvalidPermanentDelta(next));
        }
        cell.permanent_delta = next;
        Ok(next)
    }

    /// Set terrain `tile_bonus` (`-99..=99`) on `(row, col)`.
    pub fn set_tile_bonus(
        &mut self,
        row: usize,
        col: usize,
        tile_bonus: i16,
    ) -> Result<(), WorkshopError> {
        Self::check_coords(row, col)?;
        if !(MIN_WORKSHOP_TILE_BONUS..=MAX_WORKSHOP_TILE_BONUS).contains(&tile_bonus) {
            return Err(WorkshopError::InvalidTileBonus(tile_bonus));
        }
        self.board[row][col].tile_bonus = tile_bonus;
        Ok(())
    }

    pub fn hand(&self, player: Player) -> &[CardId] {
        &self.hands[player.index()]
    }

    pub fn add_hand_card_with_catalog(
        &mut self,
        player: Player,
        card_id: CardId,
        catalog: &CardCatalog,
    ) -> Result<(), WorkshopError> {
        if !catalog.contains(card_id) {
            return Err(WorkshopError::UnknownCard(card_id));
        }
        let hand = &mut self.hands[player.index()];
        if hand.len() >= MAX_WORKSHOP_HAND_SIZE {
            return Err(WorkshopError::HandLimitExceeded);
        }
        hand.push(card_id);
        Ok(())
    }

    pub fn add_hand_card(&mut self, player: Player, card_id: CardId) -> Result<(), WorkshopError> {
        self.add_hand_card_with_catalog(player, card_id, CardCatalog::embedded())
    }

    pub fn remove_hand_card(
        &mut self,
        player: Player,
        index: usize,
    ) -> Result<CardId, WorkshopError> {
        let hand = &mut self.hands[player.index()];
        if index >= hand.len() {
            return Err(WorkshopError::HandIndexOutOfBounds {
                player,
                index,
                len: hand.len(),
            });
        }
        Ok(hand.remove(index))
    }

    pub fn set_hand_with_catalog(
        &mut self,
        player: Player,
        cards: Vec<CardId>,
        catalog: &CardCatalog,
    ) -> Result<(), WorkshopError> {
        if cards.len() > MAX_WORKSHOP_HAND_SIZE {
            return Err(WorkshopError::HandLimitExceeded);
        }
        for &id in &cards {
            if !catalog.contains(id) {
                return Err(WorkshopError::UnknownCard(id));
            }
        }
        self.hands[player.index()] = cards;
        Ok(())
    }

    pub fn set_hand(&mut self, player: Player, cards: Vec<CardId>) -> Result<(), WorkshopError> {
        self.set_hand_with_catalog(player, cards, CardCatalog::embedded())
    }

    pub fn clear_hand(&mut self, player: Player) {
        self.hands[player.index()].clear();
    }

    pub fn set_deck_with_catalog(
        &mut self,
        player: Player,
        cards: Vec<CardId>,
        catalog: &CardCatalog,
    ) -> Result<(), WorkshopError> {
        for &id in &cards {
            if !catalog.contains(id) {
                return Err(WorkshopError::UnknownCard(id));
            }
        }
        self.decks[player.index()] = cards;
        Ok(())
    }

    pub fn set_discard_with_catalog(
        &mut self,
        player: Player,
        cards: Vec<CardId>,
        catalog: &CardCatalog,
    ) -> Result<(), WorkshopError> {
        for &id in &cards {
            if !catalog.contains(id) {
                return Err(WorkshopError::UnknownCard(id));
            }
        }
        self.discard[player.index()] = cards;
        Ok(())
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn set_notes(&mut self, notes: impl Into<String>) {
        self.notes = notes.into();
    }

    pub fn set_no_turn_draw(&mut self, no_turn_draw: bool) {
        self.no_turn_draw = no_turn_draw;
    }

    pub fn set_rules_version(&mut self, rules_version: RulesVersion) {
        self.rules_version = rules_version;
    }

    pub fn set_turn(&mut self, turn: Player) {
        self.turn = turn;
    }

    pub fn set_seed(&mut self, seed: u32) {
        self.seed = seed;
    }

    pub fn set_phase_and_passes(&mut self, phase: Phase, passes: u8) -> Result<(), WorkshopError> {
        if passes > 2 || (phase == Phase::Finished) != (passes == 2) {
            return Err(WorkshopError::InvalidPhasePasses { phase, passes });
        }
        self.phase = phase;
        self.passes = passes;
        Ok(())
    }

    /// Convert the draft into a sparse engine `Position`.
    pub fn to_position(&self) -> Position {
        let mut tiles = Vec::new();
        for (row, tiles_row) in self.board.iter().enumerate() {
            for (col, cell) in tiles_row.iter().enumerate() {
                if cell.is_completely_empty() {
                    continue;
                }
                let tile_bonus = if cell.tile_bonus != 0 {
                    Some(cell.tile_bonus)
                } else {
                    None
                };
                if let Some(card_id) = cell.card_id {
                    tiles.push(PositionTile {
                        row,
                        col,
                        owner: cell.owner,
                        pawns: if cell.pawns > 0 {
                            Some(cell.pawns)
                        } else {
                            None
                        },
                        card_id: Some(card_id),
                        permanent_delta: if cell.permanent_delta != 0 {
                            Some(cell.permanent_delta)
                        } else {
                            None
                        },
                        enhanced_once: if cell.enhanced_once { Some(true) } else { None },
                        enfeebled_once: if cell.enfeebled_once {
                            Some(true)
                        } else {
                            None
                        },
                        thresholds: if cell.thresholds.is_empty() {
                            None
                        } else {
                            Some(cell.thresholds.clone())
                        },
                        tile_bonus,
                    });
                } else {
                    tiles.push(PositionTile {
                        row,
                        col,
                        owner: cell.owner,
                        pawns: if cell.pawns > 0 {
                            Some(cell.pawns)
                        } else {
                            None
                        },
                        card_id: None,
                        permanent_delta: None,
                        enhanced_once: None,
                        enfeebled_once: None,
                        thresholds: None,
                        tile_bonus,
                    });
                }
            }
        }

        Position {
            seed: Some(self.seed),
            phase: Some(self.phase),
            turn: Some(self.turn),
            passes: Some(self.passes),
            board: Some(tiles),
            hands: self.hands.clone(),
            decks: Some(self.decks.clone()),
            discard: Some(self.discard.clone()),
            no_turn_draw: if self.no_turn_draw { Some(true) } else { None },
        }
    }

    /// Build a `PuzzleDefinition` from this draft (does not validate invariants).
    pub fn to_puzzle_definition(&self) -> PuzzleDefinition {
        let trimmed = self.title.trim();
        let effective_title = if trimmed.is_empty() {
            DEFAULT_CUSTOM_PUZZLE_TITLE.to_string()
        } else {
            trimmed.to_string()
        };
        let hint = if self.notes.trim().is_empty() {
            None
        } else {
            Some(self.notes.trim().to_string())
        };
        PuzzleDefinition {
            id: WORKSHOP_CUSTOM_PUZZLE_ID.into(),
            revision: 1,
            chapter: 12,
            category: PuzzleCategory::SkillDrill,
            english_title: Some(effective_title.clone()),
            title_en: Some(effective_title),
            title_zh: None,
            title_zh_tw: None,
            title_ja: None,
            hint_en: hint,
            hint_zh: None,
            hint_zh_tw: None,
            hint_ja: None,
            original_reward_card_id: None,
            title_key: Some(format!("puzzle.{WORKSHOP_CUSTOM_PUZZLE_ID}.title")),
            rules_version: self.rules_version,
            action_mode: PuzzleActionMode::FixedHandSolo,
            win_condition: PuzzleWinCondition::ScoreWin,
            initial: self.to_position(),
        }
    }

    /// Build and stabilize a live preview `Game` (including continuous aura power computation)
    /// without mutating this draft.
    pub fn preview_game_with_catalog(&self, catalog: &CardCatalog) -> Result<Game, WorkshopError> {
        let pos = self.to_position();
        Ok(create_position_with_catalog(
            &pos,
            self.rules_version,
            catalog,
        )?)
    }

    /// Build and stabilize a live preview `Game` using the embedded 166-card catalog.
    pub fn preview_game(&self) -> Result<Game, WorkshopError> {
        self.preview_game_with_catalog(CardCatalog::embedded())
    }

    /// Evaluate draft readiness, rule errors, warnings, legal opening move count,
    /// initial stabilized scores, and `QBP1-` shareability blockers.
    pub fn validate_with_catalog(&self, catalog: &CardCatalog) -> WorkshopValidationReport {
        let mut issues = Vec::new();
        let mut qbp1_blockers = Vec::new();
        let mut has_position_error = false;
        let mut has_puzzle_blocker = false;

        let trimmed_title = self.title.trim();
        if trimmed_title.is_empty() {
            issues.push(WorkshopIssue {
                severity: WorkshopIssueSeverity::Warning,
                code: WorkshopIssueCode::EmptyTitle,
                message: format!(
                    "Empty title will default to '{DEFAULT_CUSTOM_PUZZLE_TITLE}' when exported"
                ),
            });
        } else if trimmed_title.chars().count() > MAX_PUZZLE_TITLE_CHARS
            || trimmed_title.len() > MAX_PUZZLE_TITLE_BYTES
        {
            let msg = format!(
                "Title exceeds QBP1- limit ({MAX_PUZZLE_TITLE_CHARS} chars / {MAX_PUZZLE_TITLE_BYTES} UTF-8 bytes)"
            );
            issues.push(WorkshopIssue {
                severity: WorkshopIssueSeverity::Warning,
                code: WorkshopIssueCode::TitleTooLong,
                message: msg.clone(),
            });
            qbp1_blockers.push(msg);
        }

        if self.passes > 2 || (self.phase == Phase::Finished) != (self.passes == 2) {
            has_position_error = true;
            issues.push(WorkshopIssue {
                severity: WorkshopIssueSeverity::Error,
                code: WorkshopIssueCode::InvalidPhasePasses,
                message: format!(
                    "Invalid phase {:?} with pass count {}",
                    self.phase, self.passes
                ),
            });
        }

        for (label, list) in [
            ("P1 hand", &self.hands[0]),
            ("P2 hand", &self.hands[1]),
            ("P1 deck", &self.decks[0]),
            ("P2 deck", &self.decks[1]),
            ("P1 discard", &self.discard[0]),
            ("P2 discard", &self.discard[1]),
        ] {
            for &id in list {
                if !catalog.contains(id) {
                    has_position_error = true;
                    issues.push(WorkshopIssue {
                        severity: WorkshopIssueSeverity::Error,
                        code: WorkshopIssueCode::UnknownCard,
                        message: format!("{label} contains unknown card ID #{id}"),
                    });
                }
            }
        }

        let mut card_tiles = 0usize;
        let mut allied_cards = 0usize;
        for (row, tiles_row) in self.board.iter().enumerate() {
            for (col, cell) in tiles_row.iter().enumerate() {
                if !(MIN_WORKSHOP_TILE_BONUS..=MAX_WORKSHOP_TILE_BONUS).contains(&cell.tile_bonus) {
                    has_position_error = true;
                    issues.push(WorkshopIssue {
                        severity: WorkshopIssueSeverity::Error,
                        code: WorkshopIssueCode::InvalidTileBonus,
                        message: format!(
                            "Tile ({row},{col}) has out-of-range tile_bonus {}",
                            cell.tile_bonus
                        ),
                    });
                }
                if cell.tile_bonus != 0 {
                    qbp1_blockers.push(format!(
                        "Tile ({row},{col}) uses terrain tile_bonus {} (not in QBP1- v1)",
                        cell.tile_bonus
                    ));
                }

                if let Some(card_id) = cell.card_id {
                    card_tiles += 1;
                    if cell.owner == Some(Player::P1) {
                        allied_cards += 1;
                    }
                    if cell.owner.is_none() || cell.pawns != 0 {
                        has_position_error = true;
                        issues.push(WorkshopIssue {
                            severity: WorkshopIssueSeverity::Error,
                            code: WorkshopIssueCode::InvalidTileState,
                            message: format!(
                                "Card tile ({row},{col}) requires an owner and 0 pawns"
                            ),
                        });
                    }
                    if cell.permanent_delta.abs() > MAX_SAFE_POWER {
                        has_position_error = true;
                        issues.push(WorkshopIssue {
                            severity: WorkshopIssueSeverity::Error,
                            code: WorkshopIssueCode::InvalidPermanentDelta,
                            message: format!(
                                "Card tile ({row},{col}) permanent_delta {} overflows",
                                cell.permanent_delta
                            ),
                        });
                    }
                    if let Some(def) = catalog.get(card_id) {
                        for &idx in &cell.thresholds {
                            if !matches!(def.abilities.get(idx), Some(Ability::Threshold { .. })) {
                                has_position_error = true;
                                issues.push(WorkshopIssue {
                                    severity: WorkshopIssueSeverity::Error,
                                    code: WorkshopIssueCode::InvalidThreshold,
                                    message: format!(
                                        "Card #{card_id} at ({row},{col}) has invalid threshold index {idx}"
                                    ),
                                });
                            }
                        }
                    } else {
                        has_position_error = true;
                        issues.push(WorkshopIssue {
                            severity: WorkshopIssueSeverity::Error,
                            code: WorkshopIssueCode::UnknownCard,
                            message: format!(
                                "Board tile ({row},{col}) uses unknown card #{card_id}"
                            ),
                        });
                    }
                    if cell.permanent_delta != 0
                        || cell.enhanced_once
                        || cell.enfeebled_once
                        || !cell.thresholds.is_empty()
                    {
                        qbp1_blockers.push(format!(
                            "Card at ({row},{col}) uses custom power/status overrides (not in QBP1- v1)"
                        ));
                    }
                } else {
                    if cell.pawns > 3 || cell.owner.is_none() != (cell.pawns == 0) {
                        has_position_error = true;
                        issues.push(WorkshopIssue {
                            severity: WorkshopIssueSeverity::Error,
                            code: WorkshopIssueCode::InvalidTileState,
                            message: format!(
                                "Empty tile ({row},{col}) must pair owner with pawn rank 1..=3"
                            ),
                        });
                    }
                    if cell.permanent_delta != 0
                        || cell.enhanced_once
                        || cell.enfeebled_once
                        || !cell.thresholds.is_empty()
                    {
                        has_position_error = true;
                        issues.push(WorkshopIssue {
                            severity: WorkshopIssueSeverity::Error,
                            code: WorkshopIssueCode::InvalidTileState,
                            message: format!(
                                "Empty tile ({row},{col}) cannot hold card power/status flags"
                            ),
                        });
                    }
                }
            }
        }

        // Fixed-hand-solo puzzle checks
        if self.hands[0].len() < MIN_PUZZLE_HAND_SIZE {
            has_puzzle_blocker = true;
            let msg = "P1 fixed hand must contain at least 1 card to start/solve a puzzle".into();
            issues.push(WorkshopIssue {
                severity: WorkshopIssueSeverity::Error,
                code: WorkshopIssueCode::EmptyPlayerHand,
                message: msg,
            });
            qbp1_blockers.push("P1 hand is empty".into());
        } else if self.hands[0].len() > MAX_PUZZLE_HAND_SIZE {
            let msg = format!(
                "P1 hand has {} cards (QBP1- v1 supports at most {MAX_PUZZLE_HAND_SIZE})",
                self.hands[0].len()
            );
            issues.push(WorkshopIssue {
                severity: WorkshopIssueSeverity::Warning,
                code: WorkshopIssueCode::HandTooLargeForQbp1,
                message: msg.clone(),
            });
            qbp1_blockers.push(msg);
        }

        if !self.hands[1].is_empty() {
            has_puzzle_blocker = true;
            let msg = "Fixed-hand solo puzzles require an empty P2 hand".to_string();
            issues.push(WorkshopIssue {
                severity: WorkshopIssueSeverity::Warning,
                code: WorkshopIssueCode::OpponentHandNotEmpty,
                message: msg.clone(),
            });
            qbp1_blockers.push(msg);
        }
        if !self.decks[0].is_empty() || !self.decks[1].is_empty() {
            has_puzzle_blocker = true;
            let msg = "Fixed-hand solo puzzles require empty P1/P2 decks".to_string();
            issues.push(WorkshopIssue {
                severity: WorkshopIssueSeverity::Warning,
                code: WorkshopIssueCode::DecksNotEmpty,
                message: msg.clone(),
            });
            qbp1_blockers.push(msg);
        }
        if !self.discard[0].is_empty() || !self.discard[1].is_empty() {
            let msg = "Discard piles are not encoded in QBP1- v1".to_string();
            issues.push(WorkshopIssue {
                severity: WorkshopIssueSeverity::Warning,
                code: WorkshopIssueCode::DiscardNotEmptyForQbp1,
                message: msg.clone(),
            });
            qbp1_blockers.push(msg);
        }
        if self.turn != Player::P1 {
            has_puzzle_blocker = true;
            let msg = "Fixed-hand solo puzzles require P1 to move first".to_string();
            issues.push(WorkshopIssue {
                severity: WorkshopIssueSeverity::Warning,
                code: WorkshopIssueCode::NonP1Turn,
                message: msg.clone(),
            });
            qbp1_blockers.push(msg);
        }
        if self.phase != Phase::Playing {
            has_puzzle_blocker = true;
            let msg = "Fixed-hand solo puzzles require initial phase Playing".to_string();
            issues.push(WorkshopIssue {
                severity: WorkshopIssueSeverity::Warning,
                code: WorkshopIssueCode::NonPlayingPhase,
                message: msg.clone(),
            });
            qbp1_blockers.push(msg);
        }
        if self.passes != 0 {
            has_puzzle_blocker = true;
            let msg = "Fixed-hand solo puzzles require initial passes == 0".to_string();
            issues.push(WorkshopIssue {
                severity: WorkshopIssueSeverity::Warning,
                code: WorkshopIssueCode::NonZeroPasses,
                message: msg.clone(),
            });
            qbp1_blockers.push(msg);
        }
        if self.rules_version != RulesVersion::TurnDrawV1 {
            let msg = "QBP1- v1 only encodes TurnDrawV1 rules".to_string();
            issues.push(WorkshopIssue {
                severity: WorkshopIssueSeverity::Warning,
                code: WorkshopIssueCode::Qbp1UnsupportedFeature,
                message: msg.clone(),
            });
            qbp1_blockers.push(msg);
        }
        if card_tiles >= ROWS * COLS && allied_cards == 0 {
            has_puzzle_blocker = true;
            let msg =
                "Board is full with no allied replacement target available for P1".to_string();
            issues.push(WorkshopIssue {
                severity: WorkshopIssueSeverity::Error,
                code: WorkshopIssueCode::BoardFullNoReplaceTarget,
                message: msg.clone(),
            });
            qbp1_blockers.push(msg);
        }

        // Probe actual engine stabilization & legal move availability
        let mut can_start_position = false;
        let mut p1_legal_move_count = 0usize;
        let mut initial_scores = None;

        if !has_position_error {
            match self.preview_game_with_catalog(catalog) {
                Ok(game) => {
                    can_start_position = true;
                    let scores = score_breakdown_with_catalog(&game, catalog);
                    initial_scores = Some(scores.scores);
                    p1_legal_move_count =
                        legal_moves_with_catalog(&game, Player::P1, catalog).len();
                    if !has_puzzle_blocker && p1_legal_move_count == 0 {
                        issues.push(WorkshopIssue {
                            severity: WorkshopIssueSeverity::Warning,
                            code: WorkshopIssueCode::NoLegalOpeningMove,
                            message: "P1 currently has 0 legal opening moves on this board".into(),
                        });
                    }
                }
                Err(err) => {
                    issues.push(WorkshopIssue {
                        severity: WorkshopIssueSeverity::Error,
                        code: WorkshopIssueCode::EngineStabilizationFailed,
                        message: err.to_string(),
                    });
                }
            }
        }

        let def = self.to_puzzle_definition();
        let can_start_puzzle =
            can_start_position && !has_puzzle_blocker && validate_puzzle_definition(&def).is_ok();
        let can_solve = can_start_puzzle;

        let can_export_qbp1 = can_start_puzzle
            && qbp1_blockers.is_empty()
            && puzzle_definition_to_custom_spec_with_catalog(&def, Some(&self.title), catalog)
                .is_ok();

        let readiness = if !can_start_position {
            WorkshopReadiness::DraftIncomplete
        } else if !can_start_puzzle {
            WorkshopReadiness::PlayablePositionOnly
        } else if can_export_qbp1 {
            WorkshopReadiness::ShareablePuzzle
        } else {
            WorkshopReadiness::PlayablePuzzle
        };

        WorkshopValidationReport {
            readiness,
            can_start_position,
            can_start_puzzle,
            can_solve,
            can_export_qbp1,
            p1_legal_move_count,
            initial_scores,
            issues,
            qbp1_blockers,
        }
    }

    /// Validate draft readiness using the embedded 166-card catalog.
    pub fn validate(&self) -> WorkshopValidationReport {
        self.validate_with_catalog(CardCatalog::embedded())
    }

    /// Promote a draft into a validated playable/solvable puzzle snapshot.
    pub fn validate_puzzle_with_catalog(
        &self,
        catalog: &CardCatalog,
    ) -> Result<ValidatedWorkshopPuzzle, WorkshopError> {
        let report = self.validate_with_catalog(catalog);
        if !report.can_start_puzzle {
            let reason = report
                .issues
                .iter()
                .find(|i| i.severity == WorkshopIssueSeverity::Error)
                .or_else(|| report.issues.first())
                .map(|i| i.message.clone())
                .unwrap_or_else(|| "draft does not satisfy fixed-hand solo puzzle rules".into());
            return Err(WorkshopError::DraftNotPlayablePuzzle(reason));
        }

        let definition = self.to_puzzle_definition();
        validate_puzzle_definition(&definition)?;
        let preview_game = self.preview_game_with_catalog(catalog)?;
        let custom_spec = if report.qbp1_blockers.is_empty() {
            puzzle_definition_to_custom_spec_with_catalog(&definition, Some(&self.title), catalog)
                .ok()
        } else {
            None
        };

        Ok(ValidatedWorkshopPuzzle {
            definition,
            preview_game,
            custom_spec,
            qbp1_blockers: report.qbp1_blockers,
        })
    }

    /// Promote a draft into a validated puzzle snapshot using the embedded catalog.
    pub fn validate_puzzle(&self) -> Result<ValidatedWorkshopPuzzle, WorkshopError> {
        self.validate_puzzle_with_catalog(CardCatalog::embedded())
    }

    /// Validate and run the existing bounded DFS solver (`verify_puzzle_solvable`) directly on
    /// this draft, returning solved/unsolvable/budget-exhausted status and winning moves.
    pub fn solve_with_catalog(
        &self,
        catalog: &CardCatalog,
        max_states: usize,
    ) -> Result<WorkshopSolveReport, WorkshopError> {
        let validated = self.validate_puzzle_with_catalog(catalog)?;
        Ok(validated.solve_with_catalog(catalog, max_states)?)
    }

    /// Validate and solve using the embedded catalog and `max_states` budget.
    pub fn solve(&self, max_states: usize) -> Result<WorkshopSolveReport, WorkshopError> {
        self.solve_with_catalog(CardCatalog::embedded(), max_states)
    }

    /// Validate and solve using `DEFAULT_PUZZLE_SOLVER_MAX_STATES` and the embedded catalog.
    pub fn solve_default(&self) -> Result<WorkshopSolveReport, WorkshopError> {
        self.solve(DEFAULT_PUZZLE_SOLVER_MAX_STATES)
    }

    /// Convert to a `QBP1-` compatible `CustomPuzzleSpec` (fails cleanly if draft uses advanced
    /// features not representable in `QBP1-` v1).
    pub fn to_custom_spec_with_catalog(
        &self,
        catalog: &CardCatalog,
    ) -> Result<CustomPuzzleSpec, PuzzleCodeError> {
        let def = self.to_puzzle_definition();
        puzzle_definition_to_custom_spec_with_catalog(&def, Some(&self.title), catalog)
    }

    pub fn to_custom_spec(&self) -> Result<CustomPuzzleSpec, PuzzleCodeError> {
        self.to_custom_spec_with_catalog(CardCatalog::embedded())
    }

    /// Export this draft using the existing `QBP1-` share-code protocol.
    pub fn export_qbp1_code_with_catalog(
        &self,
        catalog: &CardCatalog,
    ) -> Result<String, WorkshopError> {
        let validated = self.validate_puzzle_with_catalog(catalog)?;
        Ok(validated.export_qbp1_code_with_catalog(catalog)?)
    }

    /// Export this draft as a `QBP1-` share code using the embedded catalog.
    pub fn export_qbp1_code(&self) -> Result<String, WorkshopError> {
        self.export_qbp1_code_with_catalog(CardCatalog::embedded())
    }
}
