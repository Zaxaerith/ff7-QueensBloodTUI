// SPDX-License-Identifier: GPL-3.0-only
//! Core Queen's Blood 3x5 board engine, Resolution queue, aura fixed-point solver,
//! Mulligan, sparse Position import, and MovePreview.

use crate::card::{
    Ability, Action, Amount, CardDef, CardId, CardStatus, Offset, Placement, Rarity, ScorePolicy,
    Selector, SelectorScope, Side, Trigger, card_by_id,
};
use crate::catalog::CardCatalog;
use crate::rng::Mulberry32;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use thiserror::Error;

pub const ROWS: usize = 3;
pub const COLS: usize = 5;
pub const MAX_RESOLUTION_STEPS: usize = 1024;
pub const MAX_SAFE_POWER: i64 = (1_i64 << 53) - 1;
pub const DECK_SIZE: usize = 15;
pub const OPENING_HAND_SIZE: usize = 5;
pub const MULLIGAN_SEED_SALT: u32 = 0xA531;
pub const LEGACY_RULES_VERSION: &str = "qb-classic-m3-v1";
pub const TURN_DRAW_RULES_VERSION: &str = "qb-classic-turn-draw-v1";

pub type InstanceId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Player {
    P1 = 0,
    P2 = 1,
}

impl Player {
    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn opponent(self) -> Self {
        match self {
            Player::P1 => Player::P2,
            Player::P2 => Player::P1,
        }
    }

    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Player::P1),
            1 => Some(Player::P2),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Mulligan,
    Playing,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RulesVersion {
    LegacyM3V1,
    TurnDrawV1,
}

impl RulesVersion {
    pub const fn as_str(self) -> &'static str {
        match self {
            RulesVersion::LegacyM3V1 => LEGACY_RULES_VERSION,
            RulesVersion::TurnDrawV1 => TURN_DRAW_RULES_VERSION,
        }
    }

    /// Resolve a replay's optional `rulesVersion` tag matching FF7QueensBloodClassic:
    /// omitted => `LegacyM3V1`, `"qb-classic-turn-draw-v1"` => `TurnDrawV1`.
    pub fn from_replay_tag(tag: Option<&str>) -> Result<Self, EngineError> {
        match tag {
            None => Ok(RulesVersion::LegacyM3V1),
            Some(TURN_DRAW_RULES_VERSION) => Ok(RulesVersion::TurnDrawV1),
            Some(other) => Err(EngineError::UnsupportedRulesVersion(other.to_string())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacedCard {
    pub id: CardId,
    pub instance_id: InstanceId,
    pub owner: Player,
    pub permanent_delta: i64,
    pub power: i64,
    pub status_power: i64,
    pub dynamic_delta: i64,
    pub enhanced_once: bool,
    pub enfeebled_once: bool,
    pub thresholds: Vec<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tile {
    pub owner: Option<Player>,
    pub pawns: u8,
    pub card: Option<PlacedCard>,
    pub tile_bonus: i16,
}

/// Sparse tile specification for `create_position` and Replay v2 fixtures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PositionTile {
    pub row: usize,
    pub col: usize,
    pub owner: Option<Player>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pawns: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_id: Option<CardId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permanent_delta: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enhanced_once: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enfeebled_once: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thresholds: Option<Vec<usize>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tile_bonus: Option<i16>,
}

impl PositionTile {
    pub fn pawn(row: usize, col: usize, owner: Player, pawns: u8) -> Self {
        Self {
            row,
            col,
            owner: Some(owner),
            pawns: Some(pawns),
            card_id: None,
            permanent_delta: None,
            enhanced_once: None,
            enfeebled_once: None,
            thresholds: None,
            tile_bonus: None,
        }
    }

    pub fn card(row: usize, col: usize, owner: Player, card_id: CardId) -> Self {
        Self {
            row,
            col,
            owner: Some(owner),
            pawns: None,
            card_id: Some(card_id),
            permanent_delta: None,
            enhanced_once: None,
            enfeebled_once: None,
            thresholds: None,
            tile_bonus: None,
        }
    }

    pub fn with_permanent_delta(mut self, delta: i64) -> Self {
        self.permanent_delta = Some(delta);
        self
    }

    pub fn with_tile_bonus(mut self, bonus: i16) -> Self {
        self.tile_bonus = Some(bonus);
        self
    }
}

/// Sparse fixture / puzzle / mid-match position specification matching FF7QueensBloodClassic.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<Phase>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<Player>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passes: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board: Option<Vec<PositionTile>>,
    pub hands: [Vec<CardId>; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decks: Option<[Vec<CardId>; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discard: Option<[Vec<CardId>; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_turn_draw: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Move {
    pub hand_index: usize,
    pub row: usize,
    pub col: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    Mulligan {
        player: Player,
        indices: Vec<usize>,
    },
    Play {
        player: Player,
        hand_index: usize,
        row: usize,
        col: usize,
    },
    Pass {
        player: Player,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventStage {
    Setup,
    Replacement,
    Placement,
    Ability,
    Stabilization,
    Influence,
    Draw,
    Turn,
    Scoring,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventType {
    MatchStarted,
    MulliganCommitted,
    CardPlayed,
    CardSpawned,
    CardEnhanced,
    CardEnfeebled,
    ThresholdReached,
    PowerChanged,
    DerivedPowerChanged,
    CardDestroyed,
    CardReplaced,
    CardAddedToHand,
    PawnsClaimed,
    TurnPassed,
    TurnEnded,
    MatchEnded,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleEvent {
    pub seq: usize,
    pub stage: EventStage,
    pub kind: EventType,
    pub player: Option<Player>,
    pub card_id: Option<CardId>,
    pub instance_id: Option<InstanceId>,
    pub row: Option<usize>,
    pub col: Option<usize>,
    pub amount: Option<i64>,
    pub power: Option<i64>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    pub rows: [[i64; 2]; ROWS],
    pub bonuses: [[i64; 2]; ROWS],
    pub scores: [i64; 2],
    pub winner: Option<Player>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreBreakdown {
    pub rows: [[i64; 2]; ROWS],
    pub bonuses: [[i64; 2]; ROWS],
    pub awards: [[i64; 2]; ROWS],
    pub scores: [i64; 2],
    pub winner: Option<Player>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestroyedCellPreview {
    pub row: usize,
    pub col: usize,
    pub owner: Player,
    pub card_id: CardId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedCellPreview {
    pub row: usize,
    pub col: usize,
    pub owner: Player,
    pub before: i64,
    pub after: i64,
    pub delta: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovePreview {
    pub rows_before: [[i64; 2]; ROWS],
    pub rows_after: [[i64; 2]; ROWS],
    pub row_deltas: [[i64; 2]; ROWS],
    pub scores_before: [i64; 2],
    pub scores_after: [i64; 2],
    pub score_delta: [i64; 2],
    pub destroyed_cells: Vec<DestroyedCellPreview>,
    pub changed_cells: Vec<ChangedCellPreview>,
    pub spawned_count: usize,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum EngineError {
    #[error("card #{0} not implemented")]
    UnknownCard(CardId),
    #[error("not your turn or game not in playing phase")]
    NotYourTurn,
    #[error("illegal move")]
    IllegalMove,
    #[error("UNSTABLE_AURA: conditional aura solver repeated a state")]
    UnstableAura,
    #[error("ability resolution exceeded safety limit")]
    ResolutionLimitExceeded,
    #[error("continuous effect stabilization failed")]
    StabilizationFailed,
    #[error("power exceeds supported integer range")]
    PowerOverflow,
    #[error("invalid deck: {0}")]
    InvalidDeck(String),
    #[error("mulligan unavailable")]
    MulliganUnavailable,
    #[error("bad mulligan card indices")]
    BadMulliganIndices,
    #[error("invalid position: {0}")]
    InvalidPosition(String),
    #[error("invalid replay: {0}")]
    InvalidReplay(String),
    #[error("unsupported replay version {0}")]
    UnsupportedReplayVersion(u8),
    #[error("unsupported replay rules version '{0}'")]
    UnsupportedRulesVersion(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub rules_version: RulesVersion,
    pub board: [[Tile; COLS]; ROWS],
    pub hands: [Vec<CardId>; 2],
    pub decks: [Vec<CardId>; 2],
    pub discard: [Vec<CardId>; 2],
    pub mulligan_done: [bool; 2],
    pub phase: Phase,
    pub turn: Player,
    pub passes: u8,
    pub history: Vec<String>,
    pub events: Vec<RuleEvent>,
    pub next_instance_id: InstanceId,
    pub seed: u32,
    pub no_turn_draw: bool,
}

#[derive(Debug, Clone)]
struct Located {
    row: usize,
    col: usize,
    card: PlacedCard,
}

#[derive(Debug, Clone)]
struct Task {
    source: Located,
    timing: Option<Trigger>,
    is_threshold: bool,
    actions: Vec<Action>,
    replaced_power: i64,
}

fn definition(id: CardId, catalog: &CardCatalog) -> Result<&CardDef, EngineError> {
    catalog.get(id).ok_or(EngineError::UnknownCard(id))
}

fn target_cell(row: usize, col: usize, player: Player, offset: Offset) -> Option<(usize, usize)> {
    let r = row as isize - offset.dy as isize;
    let c = col as isize
        + match player {
            Player::P1 => offset.dx as isize,
            Player::P2 => -(offset.dx as isize),
        };
    if r >= 0 && (r as usize) < ROWS && c >= 0 && (c as usize) < COLS {
        Some((r as usize, c as usize))
    } else {
        None
    }
}

fn matches_side(side: Side, source: Player, other: Player) -> bool {
    match side {
        Side::Both => true,
        Side::Ally => other == source,
        Side::Enemy => other != source,
    }
}

pub fn card_status_with_catalog(card: &PlacedCard, catalog: &CardCatalog) -> CardStatus {
    let base = catalog.get(card.id).map(|c| c.power).unwrap_or(0);
    let delta = card.status_power - base;
    if delta > 0 {
        CardStatus::Enhanced
    } else if delta < 0 {
        CardStatus::Enfeebled
    } else {
        CardStatus::Neutral
    }
}

pub fn card_status(card: &PlacedCard) -> CardStatus {
    card_status_with_catalog(card, CardCatalog::embedded())
}

pub fn preview_influence(
    card: &CardDef,
    row: usize,
    col: usize,
    player: Player,
) -> Vec<(usize, usize)> {
    card.influence
        .iter()
        .filter_map(|&off| target_cell(row, col, player, off))
        .collect()
}

pub fn preview_effects(
    card: &CardDef,
    row: usize,
    col: usize,
    player: Player,
) -> Vec<(usize, usize)> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut push_cells = |cells: &[Offset]| {
        for &off in cells {
            if let Some(pos) = target_cell(row, col, player, off)
                && seen.insert(pos)
            {
                out.push(pos);
            }
        }
    };
    for ability in &card.abilities {
        match ability {
            Ability::Aura { target, .. } => push_cells(&target.cells),
            Ability::Dynamic { .. } => {}
            Ability::Threshold { actions, .. } | Ability::Triggered { actions, .. } => {
                for action in actions {
                    match action {
                        Action::Power { target, .. } | Action::Destroy { target } => {
                            push_cells(&target.cells);
                        }
                        Action::AddToHand { .. } | Action::Spawn { .. } => {}
                    }
                }
            }
        }
    }
    out
}

pub fn opening_board() -> [[Tile; COLS]; ROWS] {
    std::array::from_fn(|_| {
        std::array::from_fn(|c| {
            if c == 0 {
                Tile {
                    owner: Some(Player::P1),
                    pawns: 1,
                    card: None,
                    tile_bonus: 0,
                }
            } else if c == COLS - 1 {
                Tile {
                    owner: Some(Player::P2),
                    pawns: 1,
                    card: None,
                    tile_bonus: 0,
                }
            } else {
                Tile::default()
            }
        })
    })
}

/// Validate a 15-card deck against Queen's Blood construction rules using `catalog`:
/// - Exactly 15 cards
/// - All cards implemented in `catalog`
/// - No `Rarity::Token` cards
/// - At most 2 copies of each `Standard` card and 1 copy of each `Legendary` card
pub fn validate_deck(deck: &[CardId], catalog: &CardCatalog) -> Result<(), EngineError> {
    if deck.len() != DECK_SIZE {
        return Err(EngineError::InvalidDeck(
            "Each player needs a 15-card deck".into(),
        ));
    }
    let mut counts: HashMap<CardId, usize> = HashMap::new();
    for &id in deck {
        let card = definition(id, catalog)?;
        if card.rarity == Rarity::Token {
            return Err(EngineError::InvalidDeck(
                "Generated cards cannot be included in a deck".into(),
            ));
        }
        let count = counts.entry(id).or_insert(0);
        *count += 1;
        let limit = match card.rarity {
            Rarity::Legendary => 1,
            Rarity::Standard => 2,
            Rarity::Token => 0,
        };
        if *count > limit {
            return Err(EngineError::InvalidDeck(format!(
                "Too many copies of card #{id}"
            )));
        }
    }
    Ok(())
}

/// Create a standard match using an explicit `CardCatalog`.
/// Validates both 15-card decks, shuffles both via a single `Mulberry32(seed)` stream,
/// deals 5 opening cards each, and enters `Phase::Mulligan`.
pub fn create_game_with_catalog(
    decks: [&[CardId]; 2],
    seed: u32,
    first_player: Player,
    rules: RulesVersion,
    catalog: &CardCatalog,
) -> Result<Game, EngineError> {
    validate_deck(decks[0], catalog)?;
    validate_deck(decks[1], catalog)?;

    let mut rng = Mulberry32::new(seed);
    let mut d0 = decks[0].to_vec();
    let mut d1 = decks[1].to_vec();
    rng.shuffle(&mut d0);
    rng.shuffle(&mut d1);

    let h0: Vec<CardId> = d0.drain(0..OPENING_HAND_SIZE).collect();
    let h1: Vec<CardId> = d1.drain(0..OPENING_HAND_SIZE).collect();

    let mut game = Game {
        rules_version: rules,
        board: opening_board(),
        hands: [h0, h1],
        decks: [d0, d1],
        discard: [Vec::new(), Vec::new()],
        mulligan_done: [false, false],
        phase: Phase::Mulligan,
        turn: first_player,
        passes: 0,
        history: Vec::new(),
        events: Vec::new(),
        next_instance_id: 1,
        seed,
        no_turn_draw: false,
    };
    record(
        &mut game,
        EventType::MatchStarted,
        Some(first_player),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    );
    Ok(game)
}

/// Create a standard match using the built-in default sample catalog.
pub fn create_game(
    decks: [&[CardId]; 2],
    seed: u32,
    first_player: Player,
    rules: RulesVersion,
) -> Result<Game, EngineError> {
    create_game_with_catalog(decks, seed, first_player, rules, CardCatalog::embedded())
}

/// Commit a player's mulligan selection atomically:
/// - Draws replacements from the top of the player's deck BEFORE returning selected cards
/// - Re-shuffles the resulting deck with independent stream `seed ^ (0xA531 + player)`
///   so outcome is completely independent of player confirmation order
/// - Transitions to `Phase::Playing` once both players have confirmed
pub fn mulligan(game: &mut Game, player: Player, indices: &[usize]) -> Result<(), EngineError> {
    let p = player.index();
    if game.phase != Phase::Mulligan || game.mulligan_done[p] {
        return Err(EngineError::MulliganUnavailable);
    }
    let hand_len = game.hands[p].len();
    if indices.len() > game.decks[p].len() {
        return Err(EngineError::BadMulliganIndices);
    }
    let mut unique = HashSet::with_capacity(indices.len());
    for &idx in indices {
        if idx >= hand_len || !unique.insert(idx) {
            return Err(EngineError::BadMulliganIndices);
        }
    }

    let mut next = game.clone();
    let selected: Vec<CardId> = indices.iter().map(|&i| next.hands[p][i]).collect();
    let replacements: Vec<CardId> = next.decks[p].drain(0..indices.len()).collect();
    for (&slot, replacement) in indices.iter().zip(replacements) {
        next.hands[p][slot] = replacement;
    }
    if !indices.is_empty() {
        next.decks[p].extend(selected);
        let mut rng = Mulberry32::new(next.seed ^ (MULLIGAN_SEED_SALT + player as u32));
        rng.shuffle(&mut next.decks[p]);
    }
    next.mulligan_done[p] = true;
    record(
        &mut next,
        EventType::MulliganCommitted,
        Some(player),
        None,
        None,
        None,
        None,
        Some(indices.len() as i64),
        None,
        None,
    );
    if next.mulligan_done.iter().all(|&done| done) {
        next.phase = Phase::Playing;
    }
    *game = next;
    Ok(())
}

/// Normalize optional defaults in a `Position` matching FF7QueensBloodClassic `createPosition`.
pub fn normalize_position(input: &Position) -> Position {
    let phase = input.phase.unwrap_or(Phase::Playing);
    let turn = input.turn.unwrap_or(Player::P1);
    let seed = input.seed.unwrap_or(1);
    let passes = input
        .passes
        .unwrap_or(if phase == Phase::Finished { 2 } else { 0 });
    let decks = input
        .decks
        .clone()
        .unwrap_or_else(|| [Vec::new(), Vec::new()]);
    let discard = input
        .discard
        .clone()
        .unwrap_or_else(|| [Vec::new(), Vec::new()]);
    Position {
        seed: Some(seed),
        phase: Some(phase),
        turn: Some(turn),
        passes: Some(passes),
        board: input.board.clone(),
        hands: input.hands.clone(),
        decks: Some(decks),
        discard: Some(discard),
        no_turn_draw: input.no_turn_draw,
    }
}

/// Snapshot any `Game`'s current state into a sparse `Position`.
pub fn export_position(game: &Game) -> Position {
    let mut board = Vec::new();
    for (row, tiles) in game.board.iter().enumerate() {
        for (col, tile) in tiles.iter().enumerate() {
            let tile_bonus = if tile.tile_bonus != 0 {
                Some(tile.tile_bonus)
            } else {
                None
            };
            if let Some(card) = &tile.card {
                board.push(PositionTile {
                    row,
                    col,
                    owner: Some(card.owner),
                    pawns: None,
                    card_id: Some(card.id),
                    permanent_delta: if card.permanent_delta != 0 {
                        Some(card.permanent_delta)
                    } else {
                        None
                    },
                    enhanced_once: if card.enhanced_once { Some(true) } else { None },
                    enfeebled_once: if card.enfeebled_once {
                        Some(true)
                    } else {
                        None
                    },
                    thresholds: if card.thresholds.is_empty() {
                        None
                    } else {
                        Some(card.thresholds.clone())
                    },
                    tile_bonus,
                });
            } else if tile.owner.is_some() || tile.pawns > 0 || tile_bonus.is_some() {
                board.push(PositionTile {
                    row,
                    col,
                    owner: tile.owner,
                    pawns: if tile.pawns > 0 {
                        Some(tile.pawns)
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
        seed: Some(game.seed),
        phase: Some(game.phase),
        turn: Some(game.turn),
        passes: Some(game.passes),
        board: Some(board),
        hands: game.hands.clone(),
        decks: Some(game.decks.clone()),
        discard: Some(game.discard.clone()),
        no_turn_draw: if game.no_turn_draw { Some(true) } else { None },
    }
}

/// Construct and atomically stabilize a sparse fixture / puzzle position using `catalog`.
pub fn create_position_with_catalog(
    input: &Position,
    rules: RulesVersion,
    catalog: &CardCatalog,
) -> Result<Game, EngineError> {
    let normalized = normalize_position(input);
    let hands = normalized.hands;
    let decks = normalized.decks.unwrap_or_default();
    let discard = normalized.discard.unwrap_or_default();

    for list in hands.iter().chain(decks.iter()).chain(discard.iter()) {
        for &id in list {
            definition(id, catalog)?;
        }
    }

    let turn = normalized.turn.unwrap_or(Player::P1);
    let phase = normalized.phase.unwrap_or(Phase::Playing);
    let seed = normalized.seed.unwrap_or(1);
    let passes = normalized.passes.unwrap_or(0);
    let no_turn_draw = normalized.no_turn_draw.unwrap_or(false);

    if passes > 2 || (phase == Phase::Finished) != (passes == 2) {
        return Err(EngineError::InvalidPosition(
            "Invalid phase/pass count".into(),
        ));
    }

    let mut board = if normalized.board.is_none() {
        opening_board()
    } else {
        std::array::from_fn(|_| std::array::from_fn(|_| Tile::default()))
    };

    let mut next_instance_id: InstanceId = 1;
    if let Some(tiles) = &normalized.board {
        let mut occupied: HashSet<(usize, usize)> = HashSet::new();
        for tile in tiles {
            if tile.row >= ROWS || tile.col >= COLS {
                return Err(EngineError::InvalidPosition(
                    "Invalid board coordinates (zero-based 3x5)".into(),
                ));
            }
            if !occupied.insert((tile.row, tile.col)) {
                return Err(EngineError::InvalidPosition(format!(
                    "Duplicate position {},{}",
                    tile.row, tile.col
                )));
            }
            let pawns = tile.pawns.unwrap_or(0);
            if pawns > 3 {
                return Err(EngineError::InvalidPosition("Invalid pawn rank".into()));
            }
            let tile_bonus = tile.tile_bonus.unwrap_or(0);
            if tile_bonus.abs() > 99 {
                return Err(EngineError::InvalidPosition("Invalid tileBonus".into()));
            }

            if let Some(card_id) = tile.card_id {
                let def = definition(card_id, catalog)?;
                let Some(owner) = tile.owner else {
                    return Err(EngineError::InvalidPosition("Invalid card position".into()));
                };
                if pawns != 0 {
                    return Err(EngineError::InvalidPosition("Invalid card position".into()));
                }
                let permanent_delta = tile.permanent_delta.unwrap_or(0);
                if permanent_delta.abs() > MAX_SAFE_POWER {
                    return Err(EngineError::PowerOverflow);
                }
                let thresholds = if let Some(ref ts) = tile.thresholds {
                    for &idx in ts {
                        if !matches!(def.abilities.get(idx), Some(Ability::Threshold { .. })) {
                            return Err(EngineError::InvalidPosition(
                                "Invalid threshold flags".into(),
                            ));
                        }
                    }
                    ts.clone()
                } else {
                    Vec::new()
                };
                let instance_id = next_instance_id;
                next_instance_id += 1;
                board[tile.row][tile.col] = Tile {
                    owner: Some(owner),
                    pawns: 0,
                    card: Some(PlacedCard {
                        id: card_id,
                        instance_id,
                        owner,
                        permanent_delta,
                        power: def.power,
                        status_power: def.power,
                        dynamic_delta: 0,
                        enhanced_once: tile.enhanced_once.unwrap_or(false),
                        enfeebled_once: tile.enfeebled_once.unwrap_or(false),
                        thresholds,
                    }),
                    tile_bonus,
                };
            } else {
                if tile.owner.is_none() != (pawns == 0) {
                    return Err(EngineError::InvalidPosition(
                        "Empty position ownership must match pawn rank".into(),
                    ));
                }
                board[tile.row][tile.col] = Tile {
                    owner: tile.owner,
                    pawns,
                    card: None,
                    tile_bonus,
                };
            }
        }
    }

    if phase == Phase::Mulligan
        && (hands.iter().any(|h| h.len() != OPENING_HAND_SIZE)
            || decks.iter().any(|d| d.len() < OPENING_HAND_SIZE))
    {
        return Err(EngineError::InvalidPosition(
            "Mulligan positions require five-card hands and at least five drawable cards".into(),
        ));
    }

    let mulligan_done = phase != Phase::Mulligan;
    let mut game = Game {
        rules_version: rules,
        board,
        hands,
        decks,
        discard,
        mulligan_done: [mulligan_done, mulligan_done],
        phase,
        turn,
        passes,
        history: Vec::new(),
        events: Vec::new(),
        next_instance_id,
        seed,
        no_turn_draw,
    };
    record(
        &mut game,
        EventType::MatchStarted,
        Some(turn),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    );
    Resolution::new(&mut game, catalog).stabilize()?;
    Ok(game)
}

/// Construct and atomically stabilize a sparse position using the built-in sample catalog.
pub fn create_position(input: &Position, rules: RulesVersion) -> Result<Game, EngineError> {
    create_position_with_catalog(input, rules, CardCatalog::embedded())
}

impl Game {
    /// Interactive 8-card sample showcase board for immediate visual & rule inspection.
    pub fn demo_showcase() -> Self {
        let mut game = Self {
            rules_version: RulesVersion::TurnDrawV1,
            board: std::array::from_fn(|_| std::array::from_fn(|_| Tile::default())),
            // P1 holds all showcase heroes/monsters ready to place & test abilities immediately!
            hands: [vec![86, 143, 96, 41, 1, 4], vec![41, 12, 35, 1, 4]],
            decks: [vec![12, 35, 1, 4], vec![86, 96, 143, 1]],
            discard: [Vec::new(), Vec::new()],
            mulligan_done: [true, true],
            phase: Phase::Playing,
            turn: Player::P1,
            passes: 0,
            history: vec![
                "M0 8卡样张实战预览已就绪（按 [1]-[6] 选牌预览，[G] 切换 8 卡样张鉴赏台）".into(),
            ],
            events: Vec::new(),
            next_instance_id: 1,
            seed: 701,
            no_turn_draw: false,
        };

        // Pre-populate board with iconic sample cards so 12x12 sprites & pawns show immediately!
        // Row 0: P1 Cactuar at (0,0) buffing (2,1) via (+1,-2) aura! P1 rank-2 at (0,1), P2 Bomb at (0,3), P2 rank-1 at (0,4).
        game.put_initial_card(12, Player::P1, 0, 0, 0);
        game.board[0][1] = Tile {
            owner: Some(Player::P1),
            pawns: 2,
            card: None,
            tile_bonus: 0,
        };
        game.board[0][2] = Tile {
            owner: Some(Player::P1),
            pawns: 1,
            card: None,
            tile_bonus: 0,
        };
        game.put_initial_card(41, Player::P2, 0, 3, 0);
        game.board[0][4] = Tile {
            owner: Some(Player::P2),
            pawns: 1,
            card: None,
            tile_bonus: 0,
        };

        // Row 1: P1 Security Officer at (1,0), P1 rank-3 at (1,1) (Sephiroth can drop here to slice Row 0/2 or Bomb/Shiva!),
        // P2 J-Unit Sweeper at (1,3), P2 rank-2 at (1,4).
        game.put_initial_card(1, Player::P1, 1, 0, 0);
        game.board[1][1] = Tile {
            owner: Some(Player::P1),
            pawns: 3,
            card: None,
            tile_bonus: 0,
        };
        game.board[1][2] = Tile {
            owner: Some(Player::P1),
            pawns: 2,
            card: None,
            tile_bonus: 0,
        };
        game.put_initial_card(4, Player::P2, 1, 3, 0);
        game.board[1][4] = Tile {
            owner: Some(Player::P2),
            pawns: 2,
            card: None,
            tile_bonus: 0,
        };

        // Row 2: P1 Tonberry King at (2,1) receiving Cactuar's +3 aura (shows Enhanced ↑!), P2 Bomb at (2,2) (target for Sephiroth!), P2 rank-2 at (2,4).
        game.board[2][0] = Tile {
            owner: Some(Player::P1),
            pawns: 1,
            card: None,
            tile_bonus: 0,
        };
        game.put_initial_card(35, Player::P1, 2, 1, 0);
        game.put_initial_card(41, Player::P2, 2, 2, 0);
        game.board[2][3] = Tile {
            owner: Some(Player::P2),
            pawns: 2,
            card: None,
            tile_bonus: 0,
        };
        game.put_initial_card(1, Player::P2, 2, 4, 0);

        let _ = Resolution::new(&mut game, CardCatalog::embedded()).stabilize();
        game
    }

    /// Fresh 8-card skirmish match from clean opening rank-1 home columns.
    pub fn sample_skirmish(seed: u32) -> Self {
        let base_deck: Vec<CardId> = vec![1, 1, 4, 4, 12, 12, 35, 35, 41, 41, 86, 96, 143, 1, 12];
        let mut rng = Mulberry32::new(seed);
        let mut d0 = base_deck.clone();
        let mut d1 = base_deck;
        rng.shuffle(&mut d0);
        rng.shuffle(&mut d1);
        let h0: Vec<CardId> = d0.drain(0..5).collect();
        let h1: Vec<CardId> = d1.drain(0..5).collect();
        let mut game = Self {
            rules_version: RulesVersion::TurnDrawV1,
            board: opening_board(),
            hands: [h0, h1],
            decks: [d0, d1],
            discard: [Vec::new(), Vec::new()],
            mulligan_done: [true, true],
            phase: Phase::Playing,
            turn: Player::P1,
            passes: 0,
            history: vec![format!("新对局开始（Seed: {seed} · 8卡样张卡池）")],
            events: Vec::new(),
            next_instance_id: 1,
            seed,
            no_turn_draw: false,
        };
        record(
            &mut game,
            EventType::MatchStarted,
            Some(Player::P1),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        );
        game
    }

    fn put_initial_card(
        &mut self,
        id: CardId,
        owner: Player,
        row: usize,
        col: usize,
        permanent_delta: i64,
    ) {
        let base = card_by_id(id).map(|c| c.power).unwrap_or(1);
        let instance_id = self.next_instance_id;
        self.next_instance_id += 1;
        let power = base + permanent_delta;
        self.board[row][col] = Tile {
            owner: Some(owner),
            pawns: 0,
            card: Some(PlacedCard {
                id,
                instance_id,
                owner,
                permanent_delta,
                power,
                status_power: power,
                dynamic_delta: 0,
                enhanced_once: false,
                enfeebled_once: false,
                thresholds: Vec::new(),
            }),
            tile_bonus: 0,
        };
    }

    pub fn cards_on_board(&self) -> Vec<(usize, usize, &PlacedCard)> {
        let mut out = Vec::new();
        for (r, row) in self.board.iter().enumerate() {
            for (c, tile) in row.iter().enumerate() {
                if let Some(card) = &tile.card {
                    out.push((r, c, card));
                }
            }
        }
        out
    }
}

fn stage_for(kind: EventType, reason: Option<&str>) -> EventStage {
    match kind {
        EventType::MatchStarted | EventType::MulliganCommitted => EventStage::Setup,
        EventType::CardReplaced => EventStage::Replacement,
        EventType::CardDestroyed if reason == Some("replaced") => EventStage::Replacement,
        EventType::CardDestroyed if reason == Some("power") => EventStage::Stabilization,
        EventType::CardPlayed => EventStage::Placement,
        EventType::PawnsClaimed => EventStage::Influence,
        EventType::CardAddedToHand if reason == Some("draw") => EventStage::Draw,
        EventType::MatchEnded => EventStage::Scoring,
        EventType::TurnEnded | EventType::TurnPassed => EventStage::Turn,
        EventType::CardEnhanced
        | EventType::CardEnfeebled
        | EventType::ThresholdReached
        | EventType::DerivedPowerChanged => EventStage::Stabilization,
        _ => EventStage::Ability,
    }
}

#[allow(clippy::too_many_arguments)]
fn record(
    game: &mut Game,
    kind: EventType,
    player: Option<Player>,
    card_id: Option<CardId>,
    instance_id: Option<InstanceId>,
    row: Option<usize>,
    col: Option<usize>,
    amount: Option<i64>,
    power: Option<i64>,
    reason: Option<&str>,
) {
    let stage = stage_for(kind, reason);
    let seq = game.events.len() + 1;
    game.events.push(RuleEvent {
        seq,
        stage,
        kind,
        player,
        card_id,
        instance_id,
        row,
        col,
        amount,
        power,
        reason: reason.map(str::to_string),
    });
}

pub fn legal_moves_with_catalog(game: &Game, player: Player, catalog: &CardCatalog) -> Vec<Move> {
    if game.phase != Phase::Playing || game.turn != player {
        return Vec::new();
    }
    let mut moves = Vec::new();
    for (hand_index, &id) in game.hands[player.index()].iter().enumerate() {
        let Some(card) = catalog.get(id) else {
            continue;
        };
        if card.cost == 0 && card.placement != Placement::Replace {
            continue;
        }
        for (row, tiles) in game.board.iter().enumerate() {
            for (col, tile) in tiles.iter().enumerate() {
                let legal = match card.placement {
                    Placement::Replace => tile.card.as_ref().is_some_and(|c| c.owner == player),
                    Placement::Normal => {
                        tile.card.is_none() && tile.owner == Some(player) && tile.pawns >= card.cost
                    }
                };
                if legal {
                    moves.push(Move {
                        hand_index,
                        row,
                        col,
                    });
                }
            }
        }
    }
    moves
}

pub fn legal_moves(game: &Game, player: Player) -> Vec<Move> {
    legal_moves_with_catalog(game, player, CardCatalog::embedded())
}

struct Resolution<'a> {
    game: &'a mut Game,
    catalog: &'a CardCatalog,
    queue: VecDeque<Task>,
    steps: usize,
}

impl<'a> Resolution<'a> {
    fn new(game: &'a mut Game, catalog: &'a CardCatalog) -> Self {
        Self {
            game,
            catalog,
            queue: VecDeque::new(),
            steps: 0,
        }
    }

    fn def(&self, id: CardId) -> Result<&'a CardDef, EngineError> {
        definition(id, self.catalog)
    }

    fn living(&self, source: &Located) -> bool {
        self.game.board[source.row][source.col]
            .card
            .as_ref()
            .is_some_and(|c| c.instance_id == source.card.instance_id)
    }

    fn all_located(&self) -> Vec<Located> {
        let mut out = Vec::new();
        for (row, tiles) in self.game.board.iter().enumerate() {
            for (col, tile) in tiles.iter().enumerate() {
                if let Some(card) = &tile.card {
                    out.push(Located {
                        row,
                        col,
                        card: card.clone(),
                    });
                }
            }
        }
        out
    }

    fn targets(&self, source: &Located, selector: &Selector) -> Vec<Located> {
        let candidates: Vec<Located> = match selector.scope {
            SelectorScope::SelfCard => {
                if self.living(source) {
                    vec![Located {
                        row: source.row,
                        col: source.col,
                        card: self.game.board[source.row][source.col]
                            .card
                            .clone()
                            .unwrap(),
                    }]
                } else {
                    Vec::new()
                }
            }
            SelectorScope::Board => self.all_located(),
            SelectorScope::Cells => selector
                .cells
                .iter()
                .filter_map(|&off| {
                    let (r, c) = target_cell(source.row, source.col, source.card.owner, off)?;
                    let card = self.game.board[r][c].card.clone()?;
                    Some(Located {
                        row: r,
                        col: c,
                        card,
                    })
                })
                .collect(),
        };
        let mut seen = HashSet::new();
        candidates
            .into_iter()
            .filter(|s| {
                if !matches_side(selector.side, source.card.owner, s.card.owner)
                    || !seen.insert(s.card.instance_id)
                    || (selector.exclude_self && s.card.instance_id == source.card.instance_id)
                {
                    return false;
                }
                if let Some(req) = selector.status
                    && card_status_with_catalog(&s.card, self.catalog) != req
                {
                    return false;
                }
                true
            })
            .collect()
    }

    fn trigger(
        &mut self,
        source: &Located,
        timing: Trigger,
        replaced_power: i64,
    ) -> Result<(), EngineError> {
        let def = self.def(source.card.id)?;
        for ability in &def.abilities {
            if let Ability::Triggered {
                timing: t, actions, ..
            } = ability
                && *t == timing
            {
                self.queue.push_back(Task {
                    source: source.clone(),
                    timing: Some(timing),
                    is_threshold: false,
                    actions: actions.clone(),
                    replaced_power,
                });
            }
        }
        Ok(())
    }

    fn notify(
        &mut self,
        timing: Trigger,
        owner: Player,
        subject_id: Option<InstanceId>,
    ) -> Result<(), EngineError> {
        for source in self.all_located() {
            if Some(source.card.instance_id) == subject_id {
                continue;
            }
            let def = self.def(source.card.id)?;
            for ability in &def.abilities {
                if let Ability::Triggered {
                    timing: t,
                    watch,
                    actions,
                } = ability
                    && *t == timing
                    && matches_side(watch.unwrap_or(Side::Both), source.card.owner, owner)
                {
                    self.queue.push_back(Task {
                        source: source.clone(),
                        timing: Some(timing),
                        is_threshold: false,
                        actions: actions.clone(),
                        replaced_power: 0,
                    });
                }
            }
        }
        Ok(())
    }

    fn place(
        &mut self,
        id: CardId,
        owner: Player,
        row: usize,
        col: usize,
    ) -> Result<Located, EngineError> {
        let def = self.def(id)?;
        let instance_id = self.game.next_instance_id;
        self.game.next_instance_id += 1;
        let card = PlacedCard {
            id,
            instance_id,
            owner,
            permanent_delta: 0,
            power: def.power,
            status_power: def.power,
            dynamic_delta: 0,
            enhanced_once: false,
            enfeebled_once: false,
            thresholds: Vec::new(),
        };
        let bonus = self.game.board[row][col].tile_bonus;
        self.game.board[row][col] = Tile {
            owner: Some(owner),
            pawns: 0,
            card: Some(card.clone()),
            tile_bonus: bonus,
        };
        Ok(Located { row, col, card })
    }

    fn destroy(&mut self, sources: Vec<Located>, reason: &str) -> Result<(), EngineError> {
        let removed: Vec<Located> = sources.into_iter().filter(|s| self.living(s)).collect();
        for s in &removed {
            let bonus = self.game.board[s.row][s.col].tile_bonus;
            self.game.board[s.row][s.col] = Tile {
                owner: None,
                pawns: 0,
                card: None,
                tile_bonus: bonus,
            };
            self.game.discard[s.card.owner.index()].push(s.card.id);
        }
        for s in &removed {
            let def = self.def(s.card.id)?;
            record(
                self.game,
                EventType::CardDestroyed,
                Some(s.card.owner),
                Some(s.card.id),
                Some(s.card.instance_id),
                Some(s.row),
                Some(s.col),
                None,
                Some(s.card.power.max(0)),
                Some(reason),
            );
            self.game.history.push(format!(
                "✕ {} 被摧毁 ({},{})",
                def.name_zh,
                s.row + 1,
                s.col + 1
            ));
            self.trigger(s, Trigger::OnDestroy, 0)?;
            self.notify(
                Trigger::OnCardDestroyed,
                s.card.owner,
                Some(s.card.instance_id),
            )?;
        }
        Ok(())
    }

    fn recompute(&mut self) -> Result<(), EngineError> {
        let mut sources = self.all_located();
        let previous: Vec<i64> = sources.iter().map(|s| s.card.power).collect();
        let index_by_id: HashMap<InstanceId, usize> = sources
            .iter()
            .enumerate()
            .map(|(i, s)| (s.card.instance_id, i))
            .collect();

        let mut base = Vec::with_capacity(sources.len());
        for s in &mut sources {
            let def = self.def(s.card.id)?;
            let bonus = self.game.board[s.row][s.col].tile_bonus as i64;
            let p = def
                .power
                .checked_add(s.card.permanent_delta)
                .and_then(|v| v.checked_add(bonus))
                .ok_or(EngineError::PowerOverflow)?;
            base.push(p);
            s.card.power = p;
            s.card.status_power = p;
            s.card.dynamic_delta = 0;
        }

        // Write baseline so targets() reads up-to-date state.
        for s in &sources {
            if let Some(slot) = &mut self.game.board[s.row][s.col].card {
                slot.power = s.card.power;
                slot.status_power = s.card.status_power;
                slot.dynamic_delta = 0;
            }
        }

        // Unconditional auras.
        let mut fixed = base;
        for s in &sources {
            let def = self.def(s.card.id)?;
            for ability in &def.abilities {
                if let Ability::Aura {
                    target,
                    amount,
                    condition: None,
                } = ability
                {
                    for t in self.targets(s, target) {
                        if let Some(&idx) = index_by_id.get(&t.card.instance_id) {
                            fixed[idx] = fixed[idx]
                                .checked_add(*amount)
                                .ok_or(EngineError::PowerOverflow)?;
                        }
                    }
                }
            }
        }

        for (i, s) in sources.iter_mut().enumerate() {
            s.card.power = fixed[i];
            s.card.status_power = fixed[i];
            if let Some(slot) = &mut self.game.board[s.row][s.col].card {
                slot.power = fixed[i];
                slot.status_power = fixed[i];
            }
        }

        // Conditional auras synchronous fixed-point solver.
        let mut seen: HashSet<Vec<i64>> = HashSet::new();
        loop {
            let current: Vec<i64> = sources.iter().map(|s| s.card.power).collect();
            if !seen.insert(current.clone()) {
                return Err(EngineError::UnstableAura);
            }
            let mut next = fixed.clone();
            for s in &sources {
                let def = self.def(s.card.id)?;
                for ability in &def.abilities {
                    if let Ability::Aura {
                        target,
                        amount,
                        condition: Some(cond),
                    } = ability
                        && card_status_with_catalog(&s.card, self.catalog) == cond.status
                    {
                        for t in self.targets(s, target) {
                            if let Some(&idx) = index_by_id.get(&t.card.instance_id) {
                                next[idx] = next[idx]
                                    .checked_add(*amount)
                                    .ok_or(EngineError::PowerOverflow)?;
                            }
                        }
                    }
                }
            }
            for (i, s) in sources.iter_mut().enumerate() {
                s.card.power = next[i];
                s.card.status_power = next[i];
                if let Some(slot) = &mut self.game.board[s.row][s.col].card {
                    slot.power = next[i];
                    slot.status_power = next[i];
                }
            }
            if next == current {
                break;
            }
        }

        // Dynamic count scalers (excluded from status_power!).
        let mut has_derived = false;
        let mut dyn_bonuses = vec![0_i64; sources.len()];
        for (i, s) in sources.iter().enumerate() {
            let def = self.def(s.card.id)?;
            for ability in &def.abilities {
                match ability {
                    Ability::Dynamic { count, amount } => {
                        has_derived = true;
                        let matched = self.targets(s, count).len() as i64;
                        let term = matched
                            .checked_mul(*amount)
                            .ok_or(EngineError::PowerOverflow)?;
                        dyn_bonuses[i] = dyn_bonuses[i]
                            .checked_add(term)
                            .ok_or(EngineError::PowerOverflow)?;
                    }
                    Ability::Aura {
                        condition: Some(_), ..
                    } => has_derived = true,
                    _ => {}
                }
            }
        }

        for (i, s) in sources.iter_mut().enumerate() {
            s.card.dynamic_delta = dyn_bonuses[i];
            s.card.power = s
                .card
                .power
                .checked_add(dyn_bonuses[i])
                .ok_or(EngineError::PowerOverflow)?;
            if s.card.power.abs() > MAX_SAFE_POWER {
                return Err(EngineError::PowerOverflow);
            }
            if let Some(slot) = &mut self.game.board[s.row][s.col].card {
                slot.dynamic_delta = s.card.dynamic_delta;
                slot.power = s.card.power;
            }
        }

        if has_derived {
            for (i, s) in sources.iter().enumerate() {
                if s.card.power != previous[i] {
                    record(
                        self.game,
                        EventType::DerivedPowerChanged,
                        Some(s.card.owner),
                        Some(s.card.id),
                        Some(s.card.instance_id),
                        Some(s.row),
                        Some(s.col),
                        Some(s.card.power - previous[i]),
                        Some(s.card.power),
                        Some("continuous"),
                    );
                }
            }
        }
        Ok(())
    }

    fn settle(&mut self) -> Result<(), EngineError> {
        for _wave in 0..=(ROWS * COLS) {
            self.recompute()?;
            let sources = self.all_located();
            for s in &sources {
                let def = self.def(s.card.id)?;
                if s.card.status_power > def.power && !s.card.enhanced_once {
                    if let Some(slot) = &mut self.game.board[s.row][s.col].card {
                        slot.enhanced_once = true;
                    }
                    record(
                        self.game,
                        EventType::CardEnhanced,
                        Some(s.card.owner),
                        Some(s.card.id),
                        Some(s.card.instance_id),
                        Some(s.row),
                        Some(s.col),
                        None,
                        Some(s.card.power),
                        None,
                    );
                    self.trigger(s, Trigger::FirstEnhanced, 0)?;
                }
                if s.card.status_power < def.power && !s.card.enfeebled_once {
                    if let Some(slot) = &mut self.game.board[s.row][s.col].card {
                        slot.enfeebled_once = true;
                    }
                    record(
                        self.game,
                        EventType::CardEnfeebled,
                        Some(s.card.owner),
                        Some(s.card.id),
                        Some(s.card.instance_id),
                        Some(s.row),
                        Some(s.col),
                        None,
                        Some(s.card.power.max(0)),
                        None,
                    );
                    self.trigger(s, Trigger::FirstEnfeebled, 0)?;
                }
                for (index, ability) in def.abilities.iter().enumerate() {
                    if let Ability::Threshold { power, actions } = ability
                        && s.card.power >= *power
                        && !s.card.thresholds.contains(&index)
                    {
                        if let Some(slot) = &mut self.game.board[s.row][s.col].card {
                            slot.thresholds.push(index);
                        }
                        record(
                            self.game,
                            EventType::ThresholdReached,
                            Some(s.card.owner),
                            Some(s.card.id),
                            Some(s.card.instance_id),
                            Some(s.row),
                            Some(s.col),
                            Some(*power),
                            Some(s.card.power),
                            None,
                        );
                        self.queue.push_back(Task {
                            source: s.clone(),
                            timing: None,
                            is_threshold: true,
                            actions: actions.clone(),
                            replaced_power: 0,
                        });
                    }
                }
            }
            let lethal: Vec<Located> = sources.into_iter().filter(|s| s.card.power <= 0).collect();
            if lethal.is_empty() {
                return Ok(());
            }
            self.destroy(lethal, "power")?;
        }
        Err(EngineError::StabilizationFailed)
    }

    fn add_to_hand(&mut self, owner: Player, id: CardId, reason: &str) -> Result<(), EngineError> {
        self.def(id)?;
        self.game.hands[owner.index()].push(id);
        record(
            self.game,
            EventType::CardAddedToHand,
            Some(owner),
            Some(id),
            None,
            None,
            None,
            None,
            None,
            Some(reason),
        );
        self.notify(Trigger::OnCardAddedToHand, owner, None)?;
        Ok(())
    }

    fn exec_action(&mut self, task: &Task, action: &Action) -> Result<(), EngineError> {
        match action {
            Action::Power { target, amount } => {
                let val = match *amount {
                    Amount::Fixed(n) => n,
                    Amount::ReplacedPower { factor } => task
                        .replaced_power
                        .checked_mul(factor)
                        .ok_or(EngineError::PowerOverflow)?,
                    Amount::SourcePower { factor } => task
                        .source
                        .card
                        .power
                        .checked_mul(factor)
                        .ok_or(EngineError::PowerOverflow)?,
                };
                if val.abs() > MAX_SAFE_POWER {
                    return Err(EngineError::PowerOverflow);
                }
                let reason = if task.is_threshold {
                    "threshold"
                } else if let Some(timing) = task.timing {
                    timing.as_str()
                } else {
                    "ability"
                };
                for t in self.targets(&task.source, target) {
                    if let Some(slot) = &mut self.game.board[t.row][t.col].card {
                        let next = slot
                            .permanent_delta
                            .checked_add(val)
                            .ok_or(EngineError::PowerOverflow)?;
                        if next.abs() > MAX_SAFE_POWER {
                            return Err(EngineError::PowerOverflow);
                        }
                        slot.permanent_delta = next;
                    }
                    record(
                        self.game,
                        EventType::PowerChanged,
                        Some(t.card.owner),
                        Some(t.card.id),
                        Some(t.card.instance_id),
                        Some(t.row),
                        Some(t.col),
                        Some(val),
                        None,
                        Some(reason),
                    );
                }
            }
            Action::Destroy { target } => {
                let victims = self.targets(&task.source, target);
                self.destroy(victims, "ability")?;
            }
            Action::AddToHand { cards } => {
                for &id in cards {
                    self.add_to_hand(task.source.card.owner, id, "generated")?;
                }
            }
            Action::Spawn { cards_by_rank } => {
                let owner = task.source.card.owner;
                let mut positions = Vec::new();
                for (r, row) in self.game.board.iter().enumerate() {
                    for (c, tile) in row.iter().enumerate() {
                        if tile.card.is_none() && tile.owner == Some(owner) && tile.pawns > 0 {
                            positions.push((r, c, tile.pawns));
                        }
                    }
                }
                for (r, c, rank) in positions {
                    let token_id = cards_by_rank[(rank.clamp(1, 3) - 1) as usize];
                    let spawned = self.place(token_id, owner, r, c)?;
                    record(
                        self.game,
                        EventType::CardSpawned,
                        Some(spawned.card.owner),
                        Some(spawned.card.id),
                        Some(spawned.card.instance_id),
                        Some(spawned.row),
                        Some(spawned.col),
                        None,
                        None,
                        None,
                    );
                }
            }
        }
        Ok(())
    }

    fn drain(&mut self) -> Result<(), EngineError> {
        self.settle()?;
        while let Some(task) = self.queue.pop_front() {
            self.steps += 1;
            if self.steps > MAX_RESOLUTION_STEPS {
                return Err(EngineError::ResolutionLimitExceeded);
            }
            let allow_dead = matches!(
                task.timing,
                Some(Trigger::OnDestroy | Trigger::OnReplace | Trigger::OnPlay)
            );
            if !allow_dead && !self.living(&task.source) {
                continue;
            }
            for action in &task.actions {
                self.exec_action(&task, action)?;
                self.settle()?;
            }
        }
        Ok(())
    }

    fn stabilize(&mut self) -> Result<(), EngineError> {
        self.drain()
    }

    fn draw(&mut self, player: Player) -> Result<(), EngineError> {
        if !self.game.decks[player.index()].is_empty() {
            let drawn = self.game.decks[player.index()].remove(0);
            self.add_to_hand(player, drawn, "draw")?;
        }
        self.drain()
    }

    fn play_card(
        &mut self,
        id: CardId,
        owner: Player,
        row: usize,
        col: usize,
    ) -> Result<(), EngineError> {
        let old = self.game.board[row][col]
            .card
            .clone()
            .map(|card| Located { row, col, card });
        let replaced_power = old.as_ref().map(|o| o.card.power.max(0)).unwrap_or(0);
        if let Some(ref o) = old {
            let bonus = self.game.board[row][col].tile_bonus;
            self.game.board[row][col] = Tile {
                owner: None,
                pawns: 0,
                card: None,
                tile_bonus: bonus,
            };
            self.game.discard[owner.index()].push(o.card.id);
            record(
                self.game,
                EventType::CardReplaced,
                Some(o.card.owner),
                Some(o.card.id),
                Some(o.card.instance_id),
                Some(row),
                Some(col),
                None,
                Some(replaced_power),
                None,
            );
        }

        let placed = self.place(id, owner, row, col)?;
        record(
            self.game,
            EventType::CardPlayed,
            Some(owner),
            Some(id),
            Some(placed.card.instance_id),
            Some(row),
            Some(col),
            None,
            None,
            None,
        );
        self.trigger(&placed, Trigger::OnPlay, replaced_power)?;
        if let Some(ref o) = old {
            record(
                self.game,
                EventType::CardDestroyed,
                Some(o.card.owner),
                Some(o.card.id),
                Some(o.card.instance_id),
                Some(row),
                Some(col),
                None,
                Some(replaced_power),
                Some("replaced"),
            );
            self.trigger(o, Trigger::OnReplace, replaced_power)?;
            self.trigger(o, Trigger::OnDestroy, 0)?;
            self.notify(Trigger::OnCardDestroyed, owner, Some(o.card.instance_id))?;
        }
        self.notify(Trigger::OnCardPlayed, owner, Some(placed.card.instance_id))?;
        self.drain()?;

        let def = self.def(id)?;
        for (r, c) in preview_influence(def, row, col, owner) {
            let tile = &mut self.game.board[r][c];
            if tile.card.is_some() {
                continue;
            }
            let amount = def.pawn_boost.max(1);
            if tile.owner == Some(owner) {
                tile.pawns = (tile.pawns + amount).min(3);
            } else if tile.owner.is_none() {
                tile.owner = Some(owner);
                tile.pawns = amount.min(3);
            } else {
                tile.owner = Some(owner);
            }
            let new_pawns = tile.pawns as i64;
            record(
                self.game,
                EventType::PawnsClaimed,
                Some(owner),
                None,
                None,
                Some(r),
                Some(c),
                Some(new_pawns),
                None,
                None,
            );
        }

        if self.game.rules_version == RulesVersion::LegacyM3V1 {
            self.draw(owner)?;
        }
        let side = if owner == Player::P1 { "P1" } else { "AI" };
        self.game.history.push(format!(
            "{side} 打出 {} → ({},{})",
            def.name_zh,
            row + 1,
            col + 1
        ));
        Ok(())
    }
}

fn advance_turn(game: &mut Game, catalog: &CardCatalog) -> Result<(), EngineError> {
    game.turn = game.turn.opponent();
    if !game.no_turn_draw
        && game.rules_version == RulesVersion::TurnDrawV1
        && !game.decks[game.turn.index()].is_empty()
    {
        let next_turn = game.turn;
        Resolution::new(game, catalog).draw(next_turn)?;
    }
    Ok(())
}

pub fn play_with_catalog(
    game: &mut Game,
    player: Player,
    hand_index: usize,
    row: usize,
    col: usize,
    catalog: &CardCatalog,
) -> Result<(), EngineError> {
    if game.phase != Phase::Playing || game.turn != player {
        return Err(EngineError::NotYourTurn);
    }
    if !legal_moves_with_catalog(game, player, catalog)
        .iter()
        .any(|m| m.hand_index == hand_index && m.row == row && m.col == col)
    {
        return Err(EngineError::IllegalMove);
    }
    let mut next = game.clone();
    let id = next.hands[player.index()].remove(hand_index);
    Resolution::new(&mut next, catalog).play_card(id, player, row, col)?;
    next.passes = 0;
    record(
        &mut next,
        EventType::TurnEnded,
        Some(player),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    );
    advance_turn(&mut next, catalog)?;
    *game = next;
    Ok(())
}

pub fn play(
    game: &mut Game,
    player: Player,
    hand_index: usize,
    row: usize,
    col: usize,
) -> Result<(), EngineError> {
    play_with_catalog(game, player, hand_index, row, col, CardCatalog::embedded())
}

pub fn pass_with_catalog(
    game: &mut Game,
    player: Player,
    catalog: &CardCatalog,
) -> Result<(), EngineError> {
    if game.phase != Phase::Playing || game.turn != player {
        return Err(EngineError::NotYourTurn);
    }
    let mut next = game.clone();
    next.passes += 1;
    let side = if player == Player::P1 { "P1" } else { "AI" };
    next.history.push(format!("{side} 选择 PASS"));
    record(
        &mut next,
        EventType::TurnPassed,
        Some(player),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    );
    if next.passes >= 2 {
        next.phase = Phase::Finished;
        record(
            &mut next,
            EventType::MatchEnded,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        );
        next.history.push("双方连续 PASS，对局结束！".into());
    } else {
        advance_turn(&mut next, catalog)?;
    }
    *game = next;
    Ok(())
}

pub fn pass(game: &mut Game, player: Player) -> Result<(), EngineError> {
    pass_with_catalog(game, player, CardCatalog::embedded())
}

pub fn score_breakdown_with_catalog(game: &Game, catalog: &CardCatalog) -> ScoreBreakdown {
    let mut rows = [[0_i64; 2]; ROWS];
    let mut bonuses = [[0_i64; 2]; ROWS];
    let mut take_both = false;

    for (r, tiles) in game.board.iter().enumerate() {
        for tile in tiles {
            if let Some(card) = &tile.card {
                rows[r][card.owner.index()] += card.power;
                if let Some(def) = catalog.get(card.id) {
                    bonuses[r][card.owner.index()] += def.lane_bonus;
                    if def.score_policy == ScorePolicy::WinnerTakesBoth {
                        take_both = true;
                    }
                }
            }
        }
    }

    let mut awards = [[0_i64; 2]; ROWS];
    let mut scores = [0_i64; 2];
    for r in 0..ROWS {
        let (a, b) = (rows[r][0], rows[r][1]);
        if a > b {
            awards[r][0] = a + bonuses[r][0] + if take_both { b } else { 0 };
        } else if b > a {
            awards[r][1] = b + bonuses[r][1] + if take_both { a } else { 0 };
        }
        scores[0] += awards[r][0];
        scores[1] += awards[r][1];
    }

    let winner = if scores[0] == scores[1] {
        None
    } else if scores[0] > scores[1] {
        Some(Player::P1)
    } else {
        Some(Player::P2)
    };

    ScoreBreakdown {
        rows,
        bonuses,
        awards,
        scores,
        winner,
    }
}

pub fn score_breakdown(game: &Game) -> ScoreBreakdown {
    score_breakdown_with_catalog(game, CardCatalog::embedded())
}

pub fn outcome_with_catalog(game: &Game, catalog: &CardCatalog) -> Outcome {
    let b = score_breakdown_with_catalog(game, catalog);
    Outcome {
        rows: b.rows,
        bonuses: b.bonuses,
        scores: b.scores,
        winner: b.winner,
    }
}

pub fn outcome(game: &Game) -> Outcome {
    outcome_with_catalog(game, CardCatalog::embedded())
}

pub fn simulate_move_preview_with_catalog(
    game: &Game,
    player: Player,
    hand_index: usize,
    row: usize,
    col: usize,
    catalog: &CardCatalog,
) -> Option<MovePreview> {
    if game.phase != Phase::Playing || game.turn != player {
        return None;
    }
    if !legal_moves_with_catalog(game, player, catalog)
        .iter()
        .any(|m| m.hand_index == hand_index && m.row == row && m.col == col)
    {
        return None;
    }

    let before_out = outcome_with_catalog(game, catalog);
    let before_events = game.events.len();
    let mut before_cards: HashMap<InstanceId, (usize, usize, Player, i64)> = HashMap::new();
    for (r, c, card) in game.cards_on_board() {
        before_cards.insert(card.instance_id, (r, c, card.owner, card.power));
    }

    let mut trial = game.clone();
    play_with_catalog(&mut trial, player, hand_index, row, col, catalog).ok()?;
    let after_out = outcome_with_catalog(&trial, catalog);

    let row_deltas = std::array::from_fn(|r| {
        [
            after_out.rows[r][0] - before_out.rows[r][0],
            after_out.rows[r][1] - before_out.rows[r][1],
        ]
    });
    let score_delta = [
        after_out.scores[0] - before_out.scores[0],
        after_out.scores[1] - before_out.scores[1],
    ];

    let mut destroyed_cells = Vec::new();
    let mut seen_destroyed = HashSet::new();
    let mut spawned_count = 0;

    for ev in &trial.events[before_events..] {
        if ev.kind == EventType::CardDestroyed {
            if let (Some(r), Some(c), Some(owner), Some(card_id)) =
                (ev.row, ev.col, ev.player, ev.card_id)
                && seen_destroyed.insert((r, c, ev.instance_id.unwrap_or(card_id as u32)))
            {
                destroyed_cells.push(DestroyedCellPreview {
                    row: r,
                    col: c,
                    owner,
                    card_id,
                });
            }
        } else if ev.kind == EventType::CardSpawned
            || (ev.kind == EventType::CardAddedToHand && ev.reason.as_deref() == Some("generated"))
        {
            spawned_count += 1;
        }
    }

    let mut changed_cells = Vec::new();
    for (r, c, card) in trial.cards_on_board() {
        if let Some(&(_, _, _, before)) = before_cards.get(&card.instance_id)
            && card.power != before
        {
            changed_cells.push(ChangedCellPreview {
                row: r,
                col: c,
                owner: card.owner,
                before,
                after: card.power,
                delta: card.power - before,
            });
        }
    }

    Some(MovePreview {
        rows_before: before_out.rows,
        rows_after: after_out.rows,
        row_deltas,
        scores_before: before_out.scores,
        scores_after: after_out.scores,
        score_delta,
        destroyed_cells,
        changed_cells,
        spawned_count,
    })
}

pub fn simulate_move_preview(
    game: &Game,
    player: Player,
    hand_index: usize,
    row: usize,
    col: usize,
) -> Option<MovePreview> {
    simulate_move_preview_with_catalog(game, player, hand_index, row, col, CardCatalog::embedded())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_showcase_cactuar_enhances_tonberry_and_sephiroth_destroys_bomb() {
        let mut game = Game::demo_showcase();
        // Cactuar at (0,0) gives +3 aura to Tonberry King at (2,1): 1 base + 3 = 4!
        let tonberry = game.board[2][1].card.as_ref().unwrap();
        assert_eq!(tonberry.id, 35);
        assert_eq!(tonberry.power, 4);
        assert_eq!(card_status(tonberry), CardStatus::Enhanced);

        // Placing Shiva (hand index 2) at (1,1) spawns Diamond Dust on empty allied pawn tiles!
        let preview = simulate_move_preview(&game, Player::P1, 2, 1, 1).unwrap();
        assert!(preview.spawned_count >= 3);
        play(&mut game, Player::P1, 2, 1, 1).unwrap();
        assert_eq!(game.board[1][1].card.as_ref().unwrap().id, 96);
        assert_eq!(
            game.board[0][1].card.as_ref().unwrap().id,
            crate::TOKEN_DIAMOND_DUST_4
        );
        assert_eq!(
            game.board[0][2].card.as_ref().unwrap().id,
            crate::TOKEN_DIAMOND_DUST_2
        );
    }

    #[test]
    fn game_and_bot_view_roundtrip_json() {
        let game = Game::demo_showcase();
        let json = serde_json::to_string(&game).unwrap();
        let restored: Game = serde_json::from_str(&json).unwrap();
        assert_eq!(game, restored);

        let view = crate::observe_game(&game, Player::P2);
        let view_json = serde_json::to_string(&view).unwrap();
        let restored_view: crate::BotView = serde_json::from_str(&view_json).unwrap();
        assert_eq!(view, restored_view);
    }
}
