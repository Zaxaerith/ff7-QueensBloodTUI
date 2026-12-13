// SPDX-License-Identifier: GPL-3.0-only
//! FF7QueensBloodClassic-interoperable `QBP1-` custom Card Carnival puzzle share codes
//! (binary v1 payload + RFC 4648 Base32Hex without padding + FNV-1a 2-char Base36 checksum).

use crate::card::CardId;
use crate::catalog::CardCatalog;
use crate::engine::{COLS, Player, Position, PositionTile, ROWS, RulesVersion};
use crate::puzzle::{
    PuzzleActionMode, PuzzleCategory, PuzzleDefinition, PuzzleError, PuzzleSolvabilityResult,
    PuzzleWinCondition, verify_puzzle_solvable,
};
use crate::replay::fnv1a_32;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use thiserror::Error;

pub const PUZZLE_CODE_PREFIX: &str = "QBP1-";
pub const PUZZLE_BINARY_VERSION: u8 = 1;
pub const DEFAULT_CUSTOM_PUZZLE_TITLE: &str = "Custom Puzzle";
pub const MAX_PUZZLE_TITLE_CHARS: usize = 28;
pub const MAX_PUZZLE_TITLE_BYTES: usize = 255;
pub const MIN_PUZZLE_HAND_SIZE: usize = 1;
pub const MAX_PUZZLE_HAND_SIZE: usize = 7;
pub const MAX_PUZZLE_BOARD_TILES: usize = ROWS * COLS;

const CHECKSUM_MOD: u32 = 36 * 36;
const BASE32_HEX_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHIJKLMNOPQRSTUV";

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PuzzleCodeError {
    #[error("Empty puzzle code")]
    Empty,
    #[error("Invalid prefix: expected QBP1-")]
    InvalidPrefix,
    #[error("Invalid puzzle code format")]
    InvalidFormat,
    #[error("Puzzle code checksum mismatch")]
    ChecksumMismatch,
    #[error("Corrupted puzzle code payload: {0}")]
    CorruptedPayload(String),
    #[error("Unsupported puzzle code version {0}")]
    UnsupportedVersion(u8),
    #[error("Invalid puzzle specification: {0}")]
    InvalidSpec(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomBoardTile {
    pub row: usize,
    pub col: usize,
    pub owner: Player,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pawns: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "cardId")]
    pub card_id: Option<CardId>,
}

impl CustomBoardTile {
    pub const fn pawn(row: usize, col: usize, owner: Player, pawns: u8) -> Self {
        Self {
            row,
            col,
            owner,
            pawns: Some(pawns),
            card_id: None,
        }
    }

    pub const fn card(row: usize, col: usize, owner: Player, card_id: CardId) -> Self {
        Self {
            row,
            col,
            owner,
            pawns: None,
            card_id: Some(card_id),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomPuzzleSpec {
    pub title: String,
    pub hand: Vec<CardId>,
    pub board: Vec<CustomBoardTile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedPuzzle {
    pub spec: CustomPuzzleSpec,
    pub puzzle: PuzzleDefinition,
}

fn to_base36_digit(d: u8) -> char {
    match d {
        0..=9 => (b'0' + d) as char,
        10..=35 => (b'A' + (d - 10)) as char,
        _ => unreachable!("base36 digit must be 0..36"),
    }
}

fn puzzle_code_checksum(body: &str) -> [char; 2] {
    let rem = (fnv1a_32(body.as_bytes()) % CHECKSUM_MOD) as u16;
    [
        to_base36_digit((rem / 36) as u8),
        to_base36_digit((rem % 36) as u8),
    ]
}

fn encode_base32_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity((bytes.len() * 8).div_ceil(5));
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for &byte in bytes {
        buffer = (buffer << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            let idx = ((buffer >> bits) & 0x1f) as usize;
            out.push(BASE32_HEX_ALPHABET[idx] as char);
        }
        buffer &= (1_u32 << bits) - 1;
    }
    if bits > 0 {
        let idx = ((buffer << (5 - bits)) & 0x1f) as usize;
        out.push(BASE32_HEX_ALPHABET[idx] as char);
    }
    out
}

fn from_base32_hex_byte(b: u8) -> Option<u32> {
    match b {
        b'0'..=b'9' => Some(u32::from(b - b'0')),
        b'A'..=b'V' => Some(u32::from(b - b'A' + 10)),
        _ => None,
    }
}

fn decode_base32_hex(encoded: &str) -> Option<Vec<u8>> {
    let rem = encoded.len() % 8;
    if matches!(rem, 1 | 3 | 6) {
        return None;
    }
    let mut bytes = Vec::with_capacity((encoded.len() * 5) / 8);
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for &b in encoded.as_bytes() {
        let val = from_base32_hex_byte(b)?;
        buffer = (buffer << 5) | val;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            bytes.push(((buffer >> bits) & 0xff) as u8);
            buffer &= (1_u32 << bits) - 1;
        }
    }
    // Any leftover padding bits must be zero.
    if bits > 0 && buffer != 0 {
        return None;
    }
    Some(bytes)
}

fn validate_and_normalize_spec(
    spec: &CustomPuzzleSpec,
    catalog: &CardCatalog,
) -> Result<CustomPuzzleSpec, PuzzleCodeError> {
    let trimmed = spec.title.trim();
    let title = if trimmed.is_empty() {
        DEFAULT_CUSTOM_PUZZLE_TITLE.to_string()
    } else {
        trimmed.to_string()
    };
    if title.chars().count() > MAX_PUZZLE_TITLE_CHARS {
        return Err(PuzzleCodeError::InvalidSpec(format!(
            "Puzzle title exceeds {MAX_PUZZLE_TITLE_CHARS} characters"
        )));
    }
    if title.len() > MAX_PUZZLE_TITLE_BYTES {
        return Err(PuzzleCodeError::InvalidSpec(
            "Puzzle title UTF-8 length exceeds binary limit".into(),
        ));
    }

    if spec.hand.len() < MIN_PUZZLE_HAND_SIZE || spec.hand.len() > MAX_PUZZLE_HAND_SIZE {
        return Err(PuzzleCodeError::InvalidSpec(format!(
            "Puzzle hand must contain {MIN_PUZZLE_HAND_SIZE}..{MAX_PUZZLE_HAND_SIZE} cards"
        )));
    }
    for &id in &spec.hand {
        if id == 0 || !catalog.contains(id) {
            return Err(PuzzleCodeError::InvalidSpec(format!(
                "Invalid hand card ID #{id}"
            )));
        }
    }

    if spec.board.len() > MAX_PUZZLE_BOARD_TILES {
        return Err(PuzzleCodeError::InvalidSpec(format!(
            "Puzzle board must contain 0..{MAX_PUZZLE_BOARD_TILES} tiles"
        )));
    }

    let mut seen_coords: HashSet<usize> = HashSet::with_capacity(spec.board.len());
    let mut board = Vec::with_capacity(spec.board.len());
    let mut card_tiles = 0usize;
    let mut allied_cards = 0usize;

    for tile in &spec.board {
        if tile.row >= ROWS || tile.col >= COLS {
            return Err(PuzzleCodeError::InvalidSpec(format!(
                "Board coordinates out of bounds ({},{})",
                tile.row, tile.col
            )));
        }
        let pos = tile.row * COLS + tile.col;
        if !seen_coords.insert(pos) {
            return Err(PuzzleCodeError::InvalidSpec(format!(
                "Duplicate board coordinate ({},{})",
                tile.row, tile.col
            )));
        }
        if tile.pawns.is_some() == tile.card_id.is_some() {
            return Err(PuzzleCodeError::InvalidSpec(format!(
                "Tile ({},{}) must specify either pawns or cardId",
                tile.row, tile.col
            )));
        }
        if let Some(pawns) = tile.pawns {
            if !(1..=3).contains(&pawns) {
                return Err(PuzzleCodeError::InvalidSpec(format!(
                    "Invalid pawn rank {pawns} at ({},{})",
                    tile.row, tile.col
                )));
            }
            board.push(CustomBoardTile::pawn(tile.row, tile.col, tile.owner, pawns));
        } else if let Some(card_id) = tile.card_id {
            if card_id == 0 || !catalog.contains(card_id) {
                return Err(PuzzleCodeError::InvalidSpec(format!(
                    "Invalid board card ID #{card_id} at ({},{})",
                    tile.row, tile.col
                )));
            }
            card_tiles += 1;
            if tile.owner == Player::P1 {
                allied_cards += 1;
            }
            board.push(CustomBoardTile::card(
                tile.row, tile.col, tile.owner, card_id,
            ));
        }
    }

    // Must leave at least one non-card cell or an allied replacement target.
    if card_tiles >= MAX_PUZZLE_BOARD_TILES && allied_cards == 0 {
        return Err(PuzzleCodeError::InvalidSpec(
            "Board must have at least one empty cell or allied replace target".into(),
        ));
    }

    board.sort_by_key(|t| t.row * COLS + t.col);
    Ok(CustomPuzzleSpec {
        title,
        hand: spec.hand.clone(),
        board,
    })
}

fn normalized_spec_to_definition(spec: &CustomPuzzleSpec) -> PuzzleDefinition {
    let position_board: Vec<PositionTile> = spec
        .board
        .iter()
        .map(|tile| {
            if let Some(card_id) = tile.card_id {
                PositionTile::card(tile.row, tile.col, tile.owner, card_id)
            } else {
                PositionTile::pawn(
                    tile.row,
                    tile.col,
                    tile.owner,
                    tile.pawns.expect("validated pawn tile"),
                )
            }
        })
        .collect();

    PuzzleDefinition {
        id: "cc-custom".into(),
        revision: 1,
        chapter: 12,
        category: PuzzleCategory::SkillDrill,
        english_title: Some(spec.title.clone()),
        title_en: None,
        title_zh: None,
        title_zh_tw: None,
        title_ja: None,
        hint_en: None,
        hint_zh: None,
        hint_zh_tw: None,
        hint_ja: None,
        original_reward_card_id: None,
        title_key: Some("puzzle.cc-custom.title".into()),
        rules_version: RulesVersion::TurnDrawV1,
        action_mode: PuzzleActionMode::FixedHandSolo,
        win_condition: PuzzleWinCondition::ScoreWin,
        initial: Position {
            seed: Some(1),
            phase: None,
            turn: None,
            passes: None,
            board: Some(position_board),
            hands: [spec.hand.clone(), Vec::new()],
            decks: None,
            discard: None,
            no_turn_draw: None,
        },
    }
}

/// Convert a validated `CustomPuzzleSpec` into a `PuzzleDefinition` ready for `PuzzleSession`.
pub fn spec_to_puzzle_definition_with_catalog(
    spec: &CustomPuzzleSpec,
    catalog: &CardCatalog,
) -> Result<PuzzleDefinition, PuzzleCodeError> {
    let normalized = validate_and_normalize_spec(spec, catalog)?;
    Ok(normalized_spec_to_definition(&normalized))
}

/// Convert a `CustomPuzzleSpec` into a `PuzzleDefinition` using the embedded 166-card catalog.
pub fn spec_to_puzzle_definition(
    spec: &CustomPuzzleSpec,
) -> Result<PuzzleDefinition, PuzzleCodeError> {
    spec_to_puzzle_definition_with_catalog(spec, CardCatalog::embedded())
}

/// Encode a `CustomPuzzleSpec` into a compact, case-insensitive `QBP1-...-XX` share code
/// (100% bit-for-bit interoperable with `FF7QueensBloodClassic/src/puzzle-code.ts`).
pub fn encode_puzzle_code_with_catalog(
    spec: &CustomPuzzleSpec,
    catalog: &CardCatalog,
) -> Result<String, PuzzleCodeError> {
    let normalized = validate_and_normalize_spec(spec, catalog)?;
    let title_bytes = normalized.title.as_bytes();

    let mut bytes = Vec::with_capacity(
        4 + title_bytes.len() + normalized.hand.len() * 2 + normalized.board.len() * 3,
    );
    bytes.push(PUZZLE_BINARY_VERSION);
    bytes.push(title_bytes.len() as u8);
    bytes.extend_from_slice(title_bytes);
    bytes.push(normalized.hand.len() as u8);
    for &id in &normalized.hand {
        bytes.push((id >> 8) as u8);
        bytes.push((id & 0xff) as u8);
    }
    bytes.push(normalized.board.len() as u8);
    for tile in &normalized.board {
        let pos = (tile.row * COLS + tile.col) as u8;
        let owner_bit = ((tile.owner as u8) & 1) << 4;
        if let Some(card_id) = tile.card_id {
            bytes.push(pos | owner_bit | 0x20);
            bytes.push((card_id >> 8) as u8);
            bytes.push((card_id & 0xff) as u8);
        } else {
            let pawns = tile.pawns.expect("validated pawn tile");
            bytes.push(pos | owner_bit | ((pawns & 0x03) << 6));
        }
    }

    let payload = encode_base32_hex(&bytes);
    let body = format!("{PUZZLE_CODE_PREFIX}{payload}");
    let [c0, c1] = puzzle_code_checksum(&body);
    Ok(format!("{body}-{c0}{c1}"))
}

/// Encode a `CustomPuzzleSpec` into a `QBP1-` share code using the embedded 166-card catalog.
pub fn encode_puzzle_code(spec: &CustomPuzzleSpec) -> Result<String, PuzzleCodeError> {
    encode_puzzle_code_with_catalog(spec, CardCatalog::embedded())
}

/// Decode and strictly validate a `QBP1-` puzzle share code (case & whitespace tolerant).
pub fn decode_puzzle_code_with_catalog(
    raw: &str,
    catalog: &CardCatalog,
) -> Result<DecodedPuzzle, PuzzleCodeError> {
    let normalized: String = raw
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if normalized.is_empty() {
        return Err(PuzzleCodeError::Empty);
    }
    let Some(rest) = normalized.strip_prefix(PUZZLE_CODE_PREFIX) else {
        return Err(PuzzleCodeError::InvalidPrefix);
    };
    let Some((payload, checksum)) = rest.split_once('-') else {
        return Err(PuzzleCodeError::InvalidFormat);
    };
    if payload.is_empty()
        || checksum.len() != 2
        || !payload
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'A'..=b'V').contains(&b))
        || !checksum
            .bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
    {
        return Err(PuzzleCodeError::InvalidFormat);
    }

    let body = format!("{PUZZLE_CODE_PREFIX}{payload}");
    let [e0, e1] = puzzle_code_checksum(&body);
    let cbytes = checksum.as_bytes();
    if cbytes[0] != e0 as u8 || cbytes[1] != e1 as u8 {
        return Err(PuzzleCodeError::ChecksumMismatch);
    }

    let bytes = decode_base32_hex(payload)
        .ok_or_else(|| PuzzleCodeError::CorruptedPayload("invalid Base32Hex encoding".into()))?;
    if bytes.len() < 4 {
        return Err(PuzzleCodeError::CorruptedPayload(
            "payload shorter than header".into(),
        ));
    }

    let mut cursor = 0usize;
    let version = bytes[cursor];
    cursor += 1;
    if version != PUZZLE_BINARY_VERSION {
        return Err(PuzzleCodeError::UnsupportedVersion(version));
    }

    let title_len = bytes[cursor] as usize;
    cursor += 1;
    if title_len < 1 || cursor + title_len >= bytes.len() {
        return Err(PuzzleCodeError::CorruptedPayload(
            "truncated puzzle title payload".into(),
        ));
    }
    let title = std::str::from_utf8(&bytes[cursor..cursor + title_len])
        .map_err(|_| PuzzleCodeError::CorruptedPayload("invalid UTF-8 puzzle title".into()))?
        .to_string();
    cursor += title_len;

    if cursor >= bytes.len() {
        return Err(PuzzleCodeError::CorruptedPayload(
            "truncated puzzle hand payload".into(),
        ));
    }
    let hand_len = bytes[cursor] as usize;
    cursor += 1;
    if !(MIN_PUZZLE_HAND_SIZE..=MAX_PUZZLE_HAND_SIZE).contains(&hand_len)
        || cursor + hand_len * 2 >= bytes.len()
    {
        return Err(PuzzleCodeError::CorruptedPayload(
            "invalid or truncated puzzle hand length".into(),
        ));
    }
    let mut hand = Vec::with_capacity(hand_len);
    for _ in 0..hand_len {
        let id = u16::from_be_bytes([bytes[cursor], bytes[cursor + 1]]);
        cursor += 2;
        hand.push(id);
    }

    let board_len = bytes[cursor] as usize;
    cursor += 1;
    if board_len > MAX_PUZZLE_BOARD_TILES {
        return Err(PuzzleCodeError::CorruptedPayload(format!(
            "board tile count {board_len} exceeds {MAX_PUZZLE_BOARD_TILES}"
        )));
    }
    let mut board = Vec::with_capacity(board_len);
    for _ in 0..board_len {
        if cursor >= bytes.len() {
            return Err(PuzzleCodeError::CorruptedPayload(
                "truncated board tile payload".into(),
            ));
        }
        let meta = bytes[cursor];
        cursor += 1;
        let pos = (meta & 0x0f) as usize;
        let owner = Player::from_u8((meta >> 4) & 1).expect("1-bit player index is always valid");
        let is_card = ((meta >> 5) & 1) == 1;
        let rank = (meta >> 6) & 0x03;
        if pos >= MAX_PUZZLE_BOARD_TILES {
            return Err(PuzzleCodeError::CorruptedPayload(format!(
                "invalid encoded tile position {pos}"
            )));
        }
        let row = pos / COLS;
        let col = pos % COLS;
        if is_card {
            if rank != 0 || cursor + 2 > bytes.len() {
                return Err(PuzzleCodeError::CorruptedPayload(
                    "truncated or malformed card tile payload".into(),
                ));
            }
            let card_id = u16::from_be_bytes([bytes[cursor], bytes[cursor + 1]]);
            cursor += 2;
            board.push(CustomBoardTile::card(row, col, owner, card_id));
        } else {
            if !(1..=3).contains(&rank) {
                return Err(PuzzleCodeError::CorruptedPayload(format!(
                    "invalid encoded pawn rank {rank}"
                )));
            }
            board.push(CustomBoardTile::pawn(row, col, owner, rank));
        }
    }

    if cursor != bytes.len() {
        return Err(PuzzleCodeError::CorruptedPayload(
            "unexpected trailing bytes in puzzle payload".into(),
        ));
    }

    let spec = validate_and_normalize_spec(&CustomPuzzleSpec { title, hand, board }, catalog)?;
    let puzzle = normalized_spec_to_definition(&spec);
    Ok(DecodedPuzzle { spec, puzzle })
}

/// Decode and validate a `QBP1-` share code using the embedded 166-card catalog.
pub fn decode_puzzle_code(raw: &str) -> Result<DecodedPuzzle, PuzzleCodeError> {
    decode_puzzle_code_with_catalog(raw, CardCatalog::embedded())
}

/// Convert a `PuzzleDefinition` into a lossless `CustomPuzzleSpec` if representable in the
/// `QBP1-` v1 binary protocol (single P1 hand of 1..=7 cards, empty opponent hand/decks/discard,
/// `TurnDrawV1`, `Phase::Playing`, `turn == P1`, `passes == 0`, and no `tile_bonus` or custom
/// card power/status overrides).
pub fn puzzle_definition_to_custom_spec_with_catalog(
    def: &PuzzleDefinition,
    title_override: Option<&str>,
    catalog: &CardCatalog,
) -> Result<CustomPuzzleSpec, PuzzleCodeError> {
    if def.rules_version != RulesVersion::TurnDrawV1 {
        return Err(PuzzleCodeError::InvalidSpec(
            "QBP1- v1 only supports TurnDrawV1 rules".into(),
        ));
    }
    if def.action_mode != PuzzleActionMode::FixedHandSolo
        || def.win_condition != PuzzleWinCondition::ScoreWin
    {
        return Err(PuzzleCodeError::InvalidSpec(
            "QBP1- v1 only supports fixed-hand-solo score-win puzzles".into(),
        ));
    }
    if def.initial.phase.unwrap_or(crate::engine::Phase::Playing) != crate::engine::Phase::Playing {
        return Err(PuzzleCodeError::InvalidSpec(
            "QBP1- v1 requires initial phase Playing".into(),
        ));
    }
    if def.initial.turn.unwrap_or(Player::P1) != Player::P1 {
        return Err(PuzzleCodeError::InvalidSpec(
            "QBP1- v1 requires P1 to act first".into(),
        ));
    }
    if def.initial.passes.unwrap_or(0) != 0 {
        return Err(PuzzleCodeError::InvalidSpec(
            "QBP1- v1 requires initial passes == 0".into(),
        ));
    }
    if !def.initial.hands[1].is_empty() {
        return Err(PuzzleCodeError::InvalidSpec(
            "QBP1- v1 does not encode opponent hand cards".into(),
        ));
    }
    if let Some(ref decks) = def.initial.decks
        && (!decks[0].is_empty() || !decks[1].is_empty())
    {
        return Err(PuzzleCodeError::InvalidSpec(
            "QBP1- v1 requires empty decks".into(),
        ));
    }
    if let Some(ref discard) = def.initial.discard
        && (!discard[0].is_empty() || !discard[1].is_empty())
    {
        return Err(PuzzleCodeError::InvalidSpec(
            "QBP1- v1 does not encode discard piles".into(),
        ));
    }

    let raw_title = title_override
        .or(def.english_title.as_deref())
        .or(def.title_en.as_deref())
        .unwrap_or(&def.id);
    let title: String = raw_title
        .trim()
        .chars()
        .take(MAX_PUZZLE_TITLE_CHARS)
        .collect();

    let mut board = Vec::new();
    if let Some(ref tiles) = def.initial.board {
        for tile in tiles {
            if tile.tile_bonus.unwrap_or(0) != 0 {
                return Err(PuzzleCodeError::InvalidSpec(format!(
                    "QBP1- v1 does not encode tile_bonus at ({},{})",
                    tile.row, tile.col
                )));
            }
            if tile.permanent_delta.unwrap_or(0) != 0
                || tile.enhanced_once.unwrap_or(false)
                || tile.enfeebled_once.unwrap_or(false)
                || tile.thresholds.as_ref().is_some_and(|ts| !ts.is_empty())
            {
                return Err(PuzzleCodeError::InvalidSpec(format!(
                    "QBP1- v1 does not encode custom card power/status overrides at ({},{})",
                    tile.row, tile.col
                )));
            }
            if let Some(card_id) = tile.card_id {
                let Some(owner) = tile.owner else {
                    return Err(PuzzleCodeError::InvalidSpec(format!(
                        "Card tile ({},{}) is missing owner",
                        tile.row, tile.col
                    )));
                };
                board.push(CustomBoardTile::card(tile.row, tile.col, owner, card_id));
            } else if let Some(pawns) = tile.pawns
                && pawns > 0
            {
                let Some(owner) = tile.owner else {
                    return Err(PuzzleCodeError::InvalidSpec(format!(
                        "Pawn tile ({},{}) is missing owner",
                        tile.row, tile.col
                    )));
                };
                board.push(CustomBoardTile::pawn(tile.row, tile.col, owner, pawns));
            }
        }
    }

    validate_and_normalize_spec(
        &CustomPuzzleSpec {
            title,
            hand: def.initial.hands[0].clone(),
            board,
        },
        catalog,
    )
}

/// Convert a `PuzzleDefinition` into a lossless `CustomPuzzleSpec` using the embedded catalog.
pub fn puzzle_definition_to_custom_spec(
    def: &PuzzleDefinition,
    title_override: Option<&str>,
) -> Result<CustomPuzzleSpec, PuzzleCodeError> {
    puzzle_definition_to_custom_spec_with_catalog(def, title_override, CardCatalog::embedded())
}

/// Convenience wrapper to verify solvability of a `CustomPuzzleSpec` directly.
pub fn verify_custom_puzzle_solvable(
    spec: &CustomPuzzleSpec,
    catalog: &CardCatalog,
    max_states: usize,
) -> Result<PuzzleSolvabilityResult, PuzzleError> {
    let def = spec_to_puzzle_definition_with_catalog(spec, catalog)
        .map_err(|e| PuzzleError::InvalidFixedHandPosition(e.to_string()))?;
    verify_puzzle_solvable(&def, catalog, max_states)
}
