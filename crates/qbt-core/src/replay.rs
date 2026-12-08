// SPDX-License-Identifier: GPL-3.0-only
//! Replay v1/v2 recording, FF7QueensBloodClassic JSON wire interop, deterministic replay
//! execution, FNV-1a `state_check`, structural `checked_replay`, and `ReplayTimeline`.

use crate::card::CardId;
use crate::catalog::CardCatalog;
use crate::engine::{
    COLS, Command, EngineError, Game, Phase, Player, Position, PositionTile, ROWS, RuleEvent,
    RulesVersion, TURN_DRAW_RULES_VERSION, create_game_with_catalog, create_position_with_catalog,
    mulligan, normalize_position, pass_with_catalog, play_with_catalog,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const MAX_REPLAY_BYTES: usize = 240_000;
pub const MAX_REPLAY_COMMANDS: usize = 1024;
pub const MAX_REPLAY_CARD_LIST: usize = 256;

/// Serializable deterministic match replay (v1: standard 15-card match; v2: sparse `Position`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replay {
    pub version: u8,
    pub rules_version: RulesVersion,
    pub seed: u32,
    pub decks: [Vec<CardId>; 2],
    pub first_player: Player,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
    pub commands: Vec<Command>,
}

impl Replay {
    /// Create an empty v1 replay header for a standard 15-card match.
    pub fn v1(
        decks: [&[CardId]; 2],
        seed: u32,
        first_player: Player,
        rules_version: RulesVersion,
    ) -> Self {
        Self {
            version: 1,
            rules_version,
            seed,
            decks: [decks[0].to_vec(), decks[1].to_vec()],
            first_player,
            position: None,
            commands: Vec::new(),
        }
    }

    /// Create an empty v2 replay header for a sparse `Position` fixture.
    pub fn v2(position: &Position, rules_version: RulesVersion) -> Self {
        let normalized = normalize_position(position);
        let seed = normalized.seed.unwrap_or(1);
        let first_player = normalized.turn.unwrap_or(Player::P1);
        Self {
            version: 2,
            rules_version,
            seed,
            decks: [Vec::new(), Vec::new()],
            first_player,
            position: Some(normalized),
            commands: Vec::new(),
        }
    }

    /// Parse an FF7QueensBloodClassic JSON replay (`version: 1 | 2`, camelCase keys,
    /// `0`/`1` player integers, omitted `rulesVersion` = `LegacyM3V1`).
    pub fn from_classic_json_str(json: &str) -> Result<Self, EngineError> {
        if json.len() > MAX_REPLAY_BYTES {
            return Err(EngineError::InvalidReplay(
                "replay payload exceeds maximum byte limit".into(),
            ));
        }
        let wire: ClassicReplayWire = serde_json::from_str(json)
            .map_err(|e| EngineError::InvalidReplay(format!("invalid classic replay JSON: {e}")))?;
        wire.into_replay()
    }

    /// Serialize into exact FF7QueensBloodClassic JSON wire format.
    pub fn to_classic_json_string(&self) -> Result<String, EngineError> {
        let wire = ClassicReplayWire::from_replay(self)?;
        serde_json::to_string(&wire)
            .map_err(|e| EngineError::InvalidReplay(format!("failed to serialize replay: {e}")))
    }
}

/// A live `Game` paired with its in-lockstep `Replay` recorder (atomic on command errors).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordedGame {
    game: Game,
    replay: Replay,
}

impl RecordedGame {
    pub fn create_game_with_catalog(
        decks: [&[CardId]; 2],
        seed: u32,
        first_player: Player,
        rules: RulesVersion,
        catalog: &CardCatalog,
    ) -> Result<Self, EngineError> {
        let game = create_game_with_catalog(decks, seed, first_player, rules, catalog)?;
        let replay = Replay::v1(decks, seed, first_player, rules);
        Ok(Self { game, replay })
    }

    pub fn create_game(
        decks: [&[CardId]; 2],
        seed: u32,
        first_player: Player,
        rules: RulesVersion,
    ) -> Result<Self, EngineError> {
        Self::create_game_with_catalog(decks, seed, first_player, rules, CardCatalog::embedded())
    }

    pub fn create_position_with_catalog(
        input: &Position,
        rules: RulesVersion,
        catalog: &CardCatalog,
    ) -> Result<Self, EngineError> {
        let game = create_position_with_catalog(input, rules, catalog)?;
        let replay = Replay::v2(input, rules);
        Ok(Self { game, replay })
    }

    pub fn create_position(input: &Position, rules: RulesVersion) -> Result<Self, EngineError> {
        Self::create_position_with_catalog(input, rules, CardCatalog::embedded())
    }

    pub fn mulligan(&mut self, player: Player, indices: &[usize]) -> Result<(), EngineError> {
        mulligan(&mut self.game, player, indices)?;
        self.replay.commands.push(Command::Mulligan {
            player,
            indices: indices.to_vec(),
        });
        Ok(())
    }

    pub fn play_with_catalog(
        &mut self,
        player: Player,
        hand_index: usize,
        row: usize,
        col: usize,
        catalog: &CardCatalog,
    ) -> Result<(), EngineError> {
        play_with_catalog(&mut self.game, player, hand_index, row, col, catalog)?;
        self.replay.commands.push(Command::Play {
            player,
            hand_index,
            row,
            col,
        });
        Ok(())
    }

    pub fn play(
        &mut self,
        player: Player,
        hand_index: usize,
        row: usize,
        col: usize,
    ) -> Result<(), EngineError> {
        self.play_with_catalog(player, hand_index, row, col, CardCatalog::embedded())
    }

    pub fn pass_with_catalog(
        &mut self,
        player: Player,
        catalog: &CardCatalog,
    ) -> Result<(), EngineError> {
        pass_with_catalog(&mut self.game, player, catalog)?;
        self.replay.commands.push(Command::Pass { player });
        Ok(())
    }

    pub fn pass(&mut self, player: Player) -> Result<(), EngineError> {
        self.pass_with_catalog(player, CardCatalog::embedded())
    }

    pub fn export_replay(&self) -> Replay {
        self.replay.clone()
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    pub fn replay(&self) -> &Replay {
        &self.replay
    }

    pub fn into_game(self) -> Game {
        self.game
    }
}

/// Export a cloned `Replay` from a `RecordedGame`.
pub fn export_replay(recorded: &RecordedGame) -> Replay {
    recorded.export_replay()
}

/// Validate structural & size bounds on a `Replay` (matching `match-archive.ts::checkedReplay`).
/// Rule legality remains enforced by `replay_match_with_catalog`.
pub fn checked_replay(replay: &Replay, catalog: &CardCatalog) -> Result<Replay, EngineError> {
    if replay.version != 1 && replay.version != 2 {
        return Err(EngineError::UnsupportedReplayVersion(replay.version));
    }
    if replay.commands.len() > MAX_REPLAY_COMMANDS {
        return Err(EngineError::InvalidReplay(format!(
            "command count {} exceeds limit {MAX_REPLAY_COMMANDS}",
            replay.commands.len()
        )));
    }
    let serialized_len = serde_json::to_string(replay)
        .map_err(|e| EngineError::InvalidReplay(e.to_string()))?
        .len();
    if serialized_len > MAX_REPLAY_BYTES {
        return Err(EngineError::InvalidReplay(format!(
            "replay size {serialized_len} exceeds limit {MAX_REPLAY_BYTES}"
        )));
    }

    check_card_pair(&replay.decks, catalog, "decks")?;

    for cmd in &replay.commands {
        match cmd {
            Command::Pass { .. } => {}
            Command::Play {
                hand_index,
                row,
                col,
                ..
            } => {
                if *hand_index > 255 || *row >= ROWS || *col >= COLS {
                    return Err(EngineError::InvalidReplay(
                        "play command coordinates or hand_index out of bounds".into(),
                    ));
                }
            }
            Command::Mulligan { indices, .. } => {
                if indices.len() > 5 {
                    return Err(EngineError::InvalidReplay(
                        "mulligan command has too many indices".into(),
                    ));
                }
                let mut seen = HashSet::with_capacity(indices.len());
                for &idx in indices {
                    if idx >= 5 || !seen.insert(idx) {
                        return Err(EngineError::InvalidReplay(
                            "mulligan command has duplicate or out-of-range index".into(),
                        ));
                    }
                }
            }
        }
    }

    if replay.version == 1 {
        if replay.position.is_some() {
            return Err(EngineError::InvalidReplay(
                "v1 replay must not contain a position payload".into(),
            ));
        }
        return Ok(replay.clone());
    }

    let Some(ref pos) = replay.position else {
        return Err(EngineError::InvalidReplay(
            "v2 replay requires a position payload".into(),
        ));
    };
    check_card_pair(&pos.hands, catalog, "position.hands")?;
    if let Some(ref decks) = pos.decks {
        check_card_pair(decks, catalog, "position.decks")?;
    }
    if let Some(ref discard) = pos.discard {
        check_card_pair(discard, catalog, "position.discard")?;
    }
    if let Some(ref board) = pos.board
        && board.len() > ROWS * COLS
    {
        return Err(EngineError::InvalidReplay(
            "position.board exceeds 15 tiles".into(),
        ));
    }
    if pos.seed.unwrap_or(1) != replay.seed || pos.turn.unwrap_or(Player::P1) != replay.first_player
    {
        return Err(EngineError::InvalidReplay(
            "v2 replay header seed/first_player does not match position".into(),
        ));
    }

    Ok(replay.clone())
}

fn check_card_pair(
    pair: &[Vec<CardId>; 2],
    catalog: &CardCatalog,
    label: &str,
) -> Result<(), EngineError> {
    for list in pair {
        if list.len() > MAX_REPLAY_CARD_LIST {
            return Err(EngineError::InvalidReplay(format!(
                "{label} length exceeds limit {MAX_REPLAY_CARD_LIST}"
            )));
        }
        for &id in list {
            if !catalog.contains(id) {
                return Err(EngineError::UnknownCard(id));
            }
        }
    }
    Ok(())
}

/// Deterministically replay a v1 or v2 `Replay` from start to end using `catalog`.
pub fn replay_match_with_catalog(
    replay: &Replay,
    catalog: &CardCatalog,
) -> Result<Game, EngineError> {
    let mut game = match replay.version {
        1 => create_game_with_catalog(
            [&replay.decks[0], &replay.decks[1]],
            replay.seed,
            replay.first_player,
            replay.rules_version,
            catalog,
        )?,
        2 => {
            let Some(ref pos) = replay.position else {
                return Err(EngineError::InvalidReplay(
                    "v2 replay missing position".into(),
                ));
            };
            create_position_with_catalog(pos, replay.rules_version, catalog)?
        }
        other => return Err(EngineError::UnsupportedReplayVersion(other)),
    };

    for cmd in &replay.commands {
        apply_command(&mut game, cmd, catalog)?;
    }
    Ok(game)
}

/// Deterministically replay a v1 or v2 `Replay` using the built-in sample catalog.
pub fn replay_match(replay: &Replay) -> Result<Game, EngineError> {
    replay_match_with_catalog(replay, CardCatalog::embedded())
}

/// Deterministically replay a `Replay` into a `RecordedGame` preserving its replay transcript.
pub fn replay_recorded_with_catalog(
    replay: &Replay,
    catalog: &CardCatalog,
) -> Result<RecordedGame, EngineError> {
    let game = replay_match_with_catalog(replay, catalog)?;
    Ok(RecordedGame {
        game,
        replay: replay.clone(),
    })
}

pub fn replay_recorded(replay: &Replay) -> Result<RecordedGame, EngineError> {
    replay_recorded_with_catalog(replay, CardCatalog::embedded())
}

fn apply_command(game: &mut Game, cmd: &Command, catalog: &CardCatalog) -> Result<(), EngineError> {
    match cmd {
        Command::Mulligan { player, indices } => mulligan(game, *player, indices),
        Command::Play {
            player,
            hand_index,
            row,
            col,
        } => play_with_catalog(game, *player, *hand_index, *row, *col, catalog),
        Command::Pass { player } => pass_with_catalog(game, *player, catalog),
    }
}

/// Compute 32-bit FNV-1a hash (same offset basis & prime as FF7QueensBloodClassic).
pub fn fnv1a_32(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 2_166_136_261;
    for &b in bytes {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(16_777_619);
    }
    hash
}

/// Deterministic 8-hex-digit FNV-1a state checksum over all rule-relevant `Game` state
/// (`board`, `hands`, `decks`, `discard`, `mulligan_done`, `phase`, `turn`, `passes`,
/// `next_instance_id`, `events`) — deliberately excluding localized `history` logs.
pub fn state_check(game: &Game) -> String {
    let payload = serde_json::to_string(&(
        &game.board,
        &game.hands,
        &game.decks,
        &game.discard,
        &game.mulligan_done,
        &game.phase,
        &game.turn,
        &game.passes,
        &game.next_instance_id,
        &game.events,
    ))
    .expect("Game state fields are always JSON-serializable");
    format!("{:08x}", fnv1a_32(payload.as_bytes()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineFrame {
    pub game: Game,
    pub command: Option<Command>,
    pub events: Vec<RuleEvent>,
}

/// Step-by-step replay scrubber reconstructing exact frames and per-command event slices.
pub struct ReplayTimeline<'a> {
    replay: Replay,
    catalog: &'a CardCatalog,
}

impl<'a> ReplayTimeline<'a> {
    /// Construct a timeline for a **completed** match (matching `match-archive.ts::ReplayTimeline`).
    pub fn new(replay: Replay, catalog: &'a CardCatalog) -> Result<Self, EngineError> {
        let checked = checked_replay(&replay, catalog)?;
        let finished = replay_match_with_catalog(&checked, catalog)?;
        if finished.phase != Phase::Finished {
            return Err(EngineError::InvalidReplay(
                "ReplayTimeline requires a finished match".into(),
            ));
        }
        Ok(Self {
            replay: checked,
            catalog,
        })
    }

    /// Construct a timeline for any valid replay (including unfinished/in-progress matches).
    pub fn from_any_phase(replay: Replay, catalog: &'a CardCatalog) -> Result<Self, EngineError> {
        let checked = checked_replay(&replay, catalog)?;
        let _ = replay_match_with_catalog(&checked, catalog)?;
        Ok(Self {
            replay: checked,
            catalog,
        })
    }

    pub fn len(&self) -> usize {
        self.replay.commands.len()
    }

    pub fn is_empty(&self) -> bool {
        self.replay.commands.is_empty()
    }

    pub fn replay(&self) -> &Replay {
        &self.replay
    }

    /// Reconstruct exact state at `step` (`0..=self.len()`), returning only the events emitted
    /// by `step`'s command (or initial setup events for `step == 0`).
    pub fn at(&self, step: usize) -> Result<TimelineFrame, EngineError> {
        if step > self.replay.commands.len() {
            return Err(EngineError::InvalidReplay(format!(
                "timeline step {step} out of range 0..={}",
                self.replay.commands.len()
            )));
        }

        let prefix = Replay {
            commands: if step == 0 {
                Vec::new()
            } else {
                self.replay.commands[..step - 1].to_vec()
            },
            ..self.replay.clone()
        };
        let mut game = replay_match_with_catalog(&prefix, self.catalog)?;
        if step == 0 {
            let events = game.events.clone();
            return Ok(TimelineFrame {
                game,
                command: None,
                events,
            });
        }
        let cursor = game.events.len();
        let command = self.replay.commands[step - 1].clone();
        apply_command(&mut game, &command, self.catalog)?;
        let events = game.events[cursor..].to_vec();
        Ok(TimelineFrame {
            game,
            command: Some(command),
            events,
        })
    }
}

// ---------------------------------------------------------------------------
// FF7QueensBloodClassic JSON wire format adapter
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClassicReplayWire {
    version: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rules_version: Option<String>,
    seed: u32,
    decks: [Vec<CardId>; 2],
    first_player: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    position: Option<ClassicPositionWire>,
    commands: Vec<ClassicCommandWire>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClassicPositionWire {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    seed: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    phase: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    turn: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    passes: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    board: Option<Vec<ClassicPositionTileWire>>,
    hands: [Vec<CardId>; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    decks: Option<[Vec<CardId>; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    discard: Option<[Vec<CardId>; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    no_turn_draw: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClassicPositionTileWire {
    row: usize,
    col: usize,
    owner: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pawns: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    card_id: Option<CardId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    permanent_delta: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    enhanced_once: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    enfeebled_once: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    thresholds: Option<Vec<usize>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tile_bonus: Option<i16>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ClassicCommandWire {
    #[serde(rename = "mulligan")]
    Mulligan { player: u8, indices: Vec<usize> },
    #[serde(rename = "play", rename_all = "camelCase")]
    Play {
        player: u8,
        hand_index: usize,
        row: usize,
        col: usize,
    },
    #[serde(rename = "pass")]
    Pass { player: u8 },
}

fn wire_player(v: u8) -> Result<Player, EngineError> {
    Player::from_u8(v)
        .ok_or_else(|| EngineError::InvalidReplay(format!("invalid player index {v}")))
}

fn wire_phase(s: &str) -> Result<Phase, EngineError> {
    match s {
        "mulligan" => Ok(Phase::Mulligan),
        "playing" => Ok(Phase::Playing),
        "finished" => Ok(Phase::Finished),
        other => Err(EngineError::InvalidReplay(format!(
            "invalid phase '{other}'"
        ))),
    }
}

fn phase_to_wire(p: Phase) -> String {
    match p {
        Phase::Mulligan => "mulligan".into(),
        Phase::Playing => "playing".into(),
        Phase::Finished => "finished".into(),
    }
}

impl ClassicReplayWire {
    fn into_replay(self) -> Result<Replay, EngineError> {
        if self.version != 1 && self.version != 2 {
            return Err(EngineError::UnsupportedReplayVersion(self.version));
        }
        let rules_version = RulesVersion::from_replay_tag(self.rules_version.as_deref())?;
        let first_player = wire_player(self.first_player)?;
        let position = match self.position {
            Some(p) => Some(Position {
                seed: p.seed,
                phase: match p.phase {
                    Some(s) => Some(wire_phase(&s)?),
                    None => None,
                },
                turn: match p.turn {
                    Some(t) => Some(wire_player(t)?),
                    None => None,
                },
                passes: p.passes,
                board: match p.board {
                    Some(tiles) => {
                        let mut out = Vec::with_capacity(tiles.len());
                        for t in tiles {
                            out.push(PositionTile {
                                row: t.row,
                                col: t.col,
                                owner: match t.owner {
                                    Some(o) => Some(wire_player(o)?),
                                    None => None,
                                },
                                pawns: t.pawns,
                                card_id: t.card_id,
                                permanent_delta: t.permanent_delta,
                                enhanced_once: t.enhanced_once,
                                enfeebled_once: t.enfeebled_once,
                                thresholds: t.thresholds,
                                tile_bonus: t.tile_bonus,
                            });
                        }
                        Some(out)
                    }
                    None => None,
                },
                hands: p.hands,
                decks: p.decks,
                discard: p.discard,
                no_turn_draw: p.no_turn_draw,
            }),
            None => None,
        };

        let mut commands = Vec::with_capacity(self.commands.len());
        for c in self.commands {
            commands.push(match c {
                ClassicCommandWire::Mulligan { player, indices } => Command::Mulligan {
                    player: wire_player(player)?,
                    indices,
                },
                ClassicCommandWire::Play {
                    player,
                    hand_index,
                    row,
                    col,
                } => Command::Play {
                    player: wire_player(player)?,
                    hand_index,
                    row,
                    col,
                },
                ClassicCommandWire::Pass { player } => Command::Pass {
                    player: wire_player(player)?,
                },
            });
        }

        Ok(Replay {
            version: self.version,
            rules_version,
            seed: self.seed,
            decks: self.decks,
            first_player,
            position,
            commands,
        })
    }

    fn from_replay(replay: &Replay) -> Result<Self, EngineError> {
        if replay.version != 1 && replay.version != 2 {
            return Err(EngineError::UnsupportedReplayVersion(replay.version));
        }
        let rules_version = match replay.rules_version {
            RulesVersion::LegacyM3V1 => None,
            RulesVersion::TurnDrawV1 => Some(TURN_DRAW_RULES_VERSION.to_string()),
        };
        let position = replay.position.as_ref().map(|p| ClassicPositionWire {
            seed: p.seed,
            phase: p.phase.map(phase_to_wire),
            turn: p.turn.map(|t| t as u8),
            passes: p.passes,
            board: p.board.as_ref().map(|tiles| {
                tiles
                    .iter()
                    .map(|t| ClassicPositionTileWire {
                        row: t.row,
                        col: t.col,
                        owner: t.owner.map(|o| o as u8),
                        pawns: t.pawns,
                        card_id: t.card_id,
                        permanent_delta: t.permanent_delta,
                        enhanced_once: t.enhanced_once,
                        enfeebled_once: t.enfeebled_once,
                        thresholds: t.thresholds.clone(),
                        tile_bonus: t.tile_bonus,
                    })
                    .collect()
            }),
            hands: p.hands.clone(),
            decks: p.decks.clone(),
            discard: p.discard.clone(),
            no_turn_draw: p.no_turn_draw,
        });
        let commands = replay
            .commands
            .iter()
            .map(|c| match c {
                Command::Mulligan { player, indices } => ClassicCommandWire::Mulligan {
                    player: *player as u8,
                    indices: indices.clone(),
                },
                Command::Play {
                    player,
                    hand_index,
                    row,
                    col,
                } => ClassicCommandWire::Play {
                    player: *player as u8,
                    hand_index: *hand_index,
                    row: *row,
                    col: *col,
                },
                Command::Pass { player } => ClassicCommandWire::Pass {
                    player: *player as u8,
                },
            })
            .collect();

        Ok(Self {
            version: replay.version,
            rules_version,
            seed: replay.seed,
            decks: replay.decks.clone(),
            first_player: replay.first_player as u8,
            position,
            commands,
        })
    }
}
