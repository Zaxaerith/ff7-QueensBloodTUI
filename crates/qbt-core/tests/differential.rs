// SPDX-License-Identifier: GPL-3.0-only
//! Cross-language differential integration tests comparing `qbt-core` against the
//! frozen FF7QueensBloodClassic (v1.8.0) golden corpora with zero Node.js dependency.

use qbt_core::{
    COLS, CardCatalog, CardId, EngineError, EventStage, EventType, Game, InstanceId, Move, Outcome,
    Phase, PlacedCard, Player, Position, PositionTile, ROWS, Replay, RuleEvent, RulesVersion,
    checked_replay, create_game_with_catalog, create_position_with_catalog,
    legal_moves_with_catalog, mulligan, outcome_with_catalog, pass_with_catalog, play_with_catalog,
    replay_match_with_catalog, validate_deck,
};
use serde::Deserialize;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crates/qbt-core must reside two levels below workspace root")
        .to_path_buf()
}

fn read_workspace_file(rel: &str) -> String {
    let path = workspace_root().join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()))
}

fn load_full_catalog() -> CardCatalog {
    let cards_json = read_workspace_file("assets/data/cards.v1.json");
    let en_json = read_workspace_file("assets/i18n/cards.en.json");
    let zh_json = read_workspace_file("assets/i18n/cards.zh-CN.json");

    let mut catalog = CardCatalog::from_json_str(&cards_json)
        .expect("assets/data/cards.v1.json must parse cleanly");
    catalog
        .apply_en_names_json(&en_json)
        .expect("assets/i18n/cards.en.json must apply cleanly");
    catalog
        .apply_zh_names_json(&zh_json)
        .expect("assets/i18n/cards.zh-CN.json must apply cleanly");
    catalog
        .validate_full_166()
        .expect("catalog must contain all 145 numbered cards + 21 tokens");
    catalog
}

// ---------------------------------------------------------------------------
// Golden JSON wire structs matching FF7QueensBloodClassic / qb-cli.mjs output
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoldenCard {
    id: CardId,
    instance_id: InstanceId,
    owner: u8,
    permanent_delta: i64,
    power: i64,
    #[serde(default)]
    status_power: Option<i64>,
    #[serde(default)]
    dynamic_delta: Option<i64>,
    enhanced_once: bool,
    enfeebled_once: bool,
    #[serde(default)]
    thresholds: Vec<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoldenTile {
    owner: Option<u8>,
    pawns: u8,
    card: Option<GoldenCard>,
    #[serde(default)]
    tile_bonus: i16,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoldenEvent {
    seq: usize,
    stage: String,
    #[serde(rename = "type")]
    event_type: String,
    #[serde(default)]
    player: Option<u8>,
    #[serde(default)]
    card_id: Option<CardId>,
    #[serde(default)]
    instance_id: Option<InstanceId>,
    #[serde(default)]
    row: Option<usize>,
    #[serde(default)]
    col: Option<usize>,
    #[serde(default)]
    amount: Option<i64>,
    #[serde(default)]
    power: Option<i64>,
    #[serde(default)]
    reason: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoldenState {
    #[serde(default)]
    rules_version: Option<String>,
    board: Vec<Vec<GoldenTile>>,
    hands: [Vec<CardId>; 2],
    decks: [Vec<CardId>; 2],
    discard: [Vec<CardId>; 2],
    mulligan_done: [bool; 2],
    phase: String,
    turn: u8,
    passes: u8,
    events: Vec<GoldenEvent>,
    next_instance_id: InstanceId,
}

#[derive(Debug, Deserialize)]
struct GoldenOutcome {
    rows: [[i64; 2]; ROWS],
    bonuses: [[i64; 2]; ROWS],
    scores: [i64; 2],
    winner: Option<u8>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoldenPositionTile {
    row: usize,
    col: usize,
    owner: Option<u8>,
    #[serde(default)]
    pawns: Option<u8>,
    #[serde(default)]
    card_id: Option<CardId>,
    #[serde(default)]
    permanent_delta: Option<i64>,
    #[serde(default)]
    enhanced_once: Option<bool>,
    #[serde(default)]
    enfeebled_once: Option<bool>,
    #[serde(default)]
    thresholds: Option<Vec<usize>>,
    #[serde(default)]
    tile_bonus: Option<i16>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoldenPosition {
    #[serde(default)]
    seed: Option<u32>,
    #[serde(default)]
    phase: Option<String>,
    #[serde(default)]
    turn: Option<u8>,
    #[serde(default)]
    passes: Option<u8>,
    #[serde(default)]
    board: Option<Vec<GoldenPositionTile>>,
    hands: [Vec<CardId>; 2],
    #[serde(default)]
    decks: Option<[Vec<CardId>; 2]>,
    #[serde(default)]
    discard: Option<[Vec<CardId>; 2]>,
    #[serde(default)]
    no_turn_draw: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoldenLegalOp {
    op: String,
    #[serde(default)]
    hand_index: Option<usize>,
    #[serde(default)]
    row: Option<usize>,
    #[serde(default)]
    col: Option<usize>,
}

// --- Legacy Fixtures Corpus ---

#[derive(Debug, Deserialize)]
struct LegacyCorpus {
    case_count: usize,
    cases: Vec<LegacyCase>,
}

#[derive(Debug, Deserialize)]
struct LegacyCase {
    id: String,
    kind: String,
    input: LegacyInput,
    expected: LegacyExpected,
}

#[derive(Debug, Deserialize)]
struct LegacyInput {
    #[serde(default)]
    replay: Option<Value>,
    #[serde(default)]
    operations: Option<Vec<Value>>,
}

#[derive(Debug, Deserialize)]
struct LegacyExpected {
    #[serde(default)]
    legal_moves: Option<Vec<GoldenLegalOp>>,
    final_phase: String,
    event_count: usize,
    outcome: GoldenOutcome,
    #[serde(default)]
    replay: Option<Value>,
    state: GoldenState,
}

// --- Rule Probes Corpus ---

#[derive(Debug, Deserialize)]
struct ProbesCorpus {
    probe_count: usize,
    probes: Vec<ProbeCase>,
}

#[derive(Debug, Deserialize)]
struct ProbeCase {
    id: String,
    expect_error: bool,
    #[serde(default)]
    operations: Vec<Value>,
    #[serde(default)]
    setup_operations: Vec<Value>,
    #[serde(default)]
    failing_operation: Option<Value>,
    expected: Value,
}

#[derive(Debug, Deserialize)]
struct ProbeExpectedOk {
    #[serde(default)]
    legal_moves_after_setup: Option<Vec<GoldenLegalOp>>,
    final_phase: String,
    event_count: usize,
    outcome: GoldenOutcome,
    replay: Value,
    state: GoldenState,
}

#[derive(Debug, Deserialize)]
struct ProbeExpectedErr {
    expected_error_substring: String,
    state_unchanged: bool,
    state_before_and_after: GoldenState,
}

// --- Deterministic Matches Corpus ---

#[derive(Debug, Deserialize)]
struct MatchesCorpus {
    match_count: usize,
    matches: Vec<MatchCase>,
}

#[derive(Debug, Deserialize)]
struct MatchOpening {
    hands: [Vec<CardId>; 2],
    decks: [Vec<CardId>; 2],
}

#[derive(Debug, Deserialize)]
struct StepCheckpoint {
    command_index: usize,
    phase: String,
    turn: u8,
    passes: u8,
    event_cursor: usize,
    hands_len: [usize; 2],
    decks_len: [usize; 2],
    rows: [[i64; 2]; ROWS],
    scores: [i64; 2],
    board_summary: Vec<Vec<Value>>,
}

#[derive(Debug, Deserialize)]
struct MatchCase {
    id: String,
    decks: [Vec<CardId>; 2],
    seed: u32,
    first_player: u8,
    rules_version: String,
    initial_opening: MatchOpening,
    post_mulligan: MatchOpening,
    commands: Vec<Value>,
    step_checkpoints: Vec<StepCheckpoint>,
    final_outcome: GoldenOutcome,
    replay: Value,
    final_state: GoldenState,
}

// ---------------------------------------------------------------------------
// Conversion & strict comparison helpers
// ---------------------------------------------------------------------------

fn parse_player(v: u8) -> Player {
    Player::from_u8(v).unwrap_or_else(|| panic!("invalid player index {v}"))
}

fn parse_phase(s: &str) -> Phase {
    match s {
        "mulligan" => Phase::Mulligan,
        "playing" => Phase::Playing,
        "finished" => Phase::Finished,
        other => panic!("unknown phase '{other}'"),
    }
}

fn parse_rules_version(tag: Option<&str>) -> RulesVersion {
    RulesVersion::from_replay_tag(tag).unwrap_or_else(|e| panic!("invalid rulesVersion: {e}"))
}

fn parse_stage(s: &str) -> EventStage {
    match s {
        "setup" => EventStage::Setup,
        "replacement" => EventStage::Replacement,
        "placement" => EventStage::Placement,
        "ability" => EventStage::Ability,
        "stabilization" => EventStage::Stabilization,
        "influence" => EventStage::Influence,
        "draw" => EventStage::Draw,
        "turn" => EventStage::Turn,
        "scoring" => EventStage::Scoring,
        other => panic!("unknown event stage '{other}'"),
    }
}

fn parse_event_type(s: &str) -> EventType {
    match s {
        "MatchStarted" => EventType::MatchStarted,
        "MulliganCommitted" => EventType::MulliganCommitted,
        "CardPlayed" => EventType::CardPlayed,
        "CardSpawned" => EventType::CardSpawned,
        "CardEnhanced" => EventType::CardEnhanced,
        "CardEnfeebled" => EventType::CardEnfeebled,
        "ThresholdReached" => EventType::ThresholdReached,
        "PowerChanged" => EventType::PowerChanged,
        "DerivedPowerChanged" => EventType::DerivedPowerChanged,
        "CardDestroyed" => EventType::CardDestroyed,
        "CardReplaced" => EventType::CardReplaced,
        "CardAddedToHand" => EventType::CardAddedToHand,
        "PawnsClaimed" => EventType::PawnsClaimed,
        "TurnPassed" => EventType::TurnPassed,
        "TurnEnded" => EventType::TurnEnded,
        "MatchEnded" => EventType::MatchEnded,
        other => panic!("unknown event type '{other}'"),
    }
}

fn convert_position(raw: GoldenPosition) -> Position {
    Position {
        seed: raw.seed,
        phase: raw.phase.as_deref().map(parse_phase),
        turn: raw.turn.map(parse_player),
        passes: raw.passes,
        board: raw.board.map(|tiles| {
            tiles
                .into_iter()
                .map(|t| PositionTile {
                    row: t.row,
                    col: t.col,
                    owner: t.owner.map(parse_player),
                    pawns: t.pawns,
                    card_id: t.card_id,
                    permanent_delta: t.permanent_delta,
                    enhanced_once: t.enhanced_once,
                    enfeebled_once: t.enfeebled_once,
                    thresholds: t.thresholds,
                    tile_bonus: t.tile_bonus,
                })
                .collect()
        }),
        hands: raw.hands,
        decks: raw.decks,
        discard: raw.discard,
        no_turn_draw: raw.no_turn_draw,
    }
}

fn apply_operation(
    game: &mut Option<Game>,
    op: &Value,
    catalog: &CardCatalog,
) -> Result<Option<Vec<Move>>, EngineError> {
    let op_name = op
        .get("op")
        .and_then(Value::as_str)
        .expect("operation must have string 'op'");

    match op_name {
        "create" => {
            let decks: [Vec<CardId>; 2] = match op.get("decks") {
                Some(decks_val) => {
                    serde_json::from_value(decks_val.clone()).expect("valid decks array")
                }
                None => {
                    let starter = catalog.presets()[0].cards.clone();
                    [starter.clone(), starter]
                }
            };
            let seed = op.get("seed").and_then(Value::as_u64).unwrap_or(1) as u32;
            let first =
                parse_player(op.get("firstPlayer").and_then(Value::as_u64).unwrap_or(0) as u8);
            let created = create_game_with_catalog(
                [&decks[0], &decks[1]],
                seed,
                first,
                RulesVersion::TurnDrawV1,
                catalog,
            )?;
            *game = Some(created);
            Ok(None)
        }
        "importPosition" => {
            let pos_val = op
                .get("position")
                .expect("importPosition requires position");
            let raw: GoldenPosition =
                serde_json::from_value(pos_val.clone()).expect("valid position JSON");
            let pos = convert_position(raw);
            let created = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog)?;
            *game = Some(created);
            Ok(None)
        }
        "mulligan" => {
            let g = game.as_mut().expect("game must exist before mulligan");
            let player = parse_player(
                op.get("player")
                    .and_then(Value::as_u64)
                    .expect("mulligan requires player") as u8,
            );
            let indices: Vec<usize> = serde_json::from_value(
                op.get("indices")
                    .expect("mulligan requires indices")
                    .clone(),
            )
            .expect("valid indices");
            mulligan(g, player, &indices)?;
            Ok(None)
        }
        "play" => {
            let g = game.as_mut().expect("game must exist before play");
            let player = match op.get("player").and_then(Value::as_u64) {
                Some(p) => parse_player(p as u8),
                None => g.turn,
            };
            let hand_index = op
                .get("handIndex")
                .and_then(Value::as_u64)
                .expect("play requires handIndex") as usize;
            let row = op
                .get("row")
                .and_then(Value::as_u64)
                .expect("play requires row") as usize;
            let col = op
                .get("col")
                .and_then(Value::as_u64)
                .expect("play requires col") as usize;
            play_with_catalog(g, player, hand_index, row, col, catalog)?;
            Ok(None)
        }
        "pass" => {
            let g = game.as_mut().expect("game must exist before pass");
            let player = match op.get("player").and_then(Value::as_u64) {
                Some(p) => parse_player(p as u8),
                None => g.turn,
            };
            pass_with_catalog(g, player, catalog)?;
            Ok(None)
        }
        "legal" => {
            let g = game.as_ref().expect("game must exist before legal");
            let player = match op.get("player").and_then(Value::as_u64) {
                Some(p) => parse_player(p as u8),
                None => g.turn,
            };
            Ok(Some(legal_moves_with_catalog(g, player, catalog)))
        }
        "score" | "replay" | "state" => Ok(None),
        other => panic!("unsupported operation in corpus: '{other}'"),
    }
}

fn compare_outcome(ctx: &str, actual: &Outcome, expected: &GoldenOutcome) -> Result<(), String> {
    let exp_winner = expected.winner.map(parse_player);
    if actual.rows != expected.rows
        || actual.bonuses != expected.bonuses
        || actual.scores != expected.scores
        || actual.winner != exp_winner
    {
        return Err(format!(
            "{ctx}: outcome mismatch\n  actual:   rows={:?} bonuses={:?} scores={:?} winner={:?}\n  expected: rows={:?} bonuses={:?} scores={:?} winner={:?}",
            actual.rows,
            actual.bonuses,
            actual.scores,
            actual.winner,
            expected.rows,
            expected.bonuses,
            expected.scores,
            exp_winner,
        ));
    }
    Ok(())
}

fn compare_card(
    ctx: &str,
    r: usize,
    c: usize,
    actual: &PlacedCard,
    expected: &GoldenCard,
) -> Result<(), String> {
    let exp_owner = parse_player(expected.owner);
    let exp_status_power = expected.status_power.unwrap_or(expected.power);
    let exp_dynamic_delta = expected.dynamic_delta.unwrap_or(0);

    if actual.id != expected.id
        || actual.instance_id != expected.instance_id
        || actual.owner != exp_owner
        || actual.permanent_delta != expected.permanent_delta
        || actual.power != expected.power
        || actual.status_power != exp_status_power
        || actual.dynamic_delta != exp_dynamic_delta
        || actual.enhanced_once != expected.enhanced_once
        || actual.enfeebled_once != expected.enfeebled_once
        || actual.thresholds != expected.thresholds
    {
        return Err(format!(
            "{ctx}: card mismatch at ({r},{c})\n  actual:   {actual:?}\n  expected: id={} inst={} owner={exp_owner:?} perm={} power={} status_power={exp_status_power} dyn={exp_dynamic_delta} enh={} enf={} thr={:?}",
            expected.id,
            expected.instance_id,
            expected.permanent_delta,
            expected.power,
            expected.enhanced_once,
            expected.enfeebled_once,
            expected.thresholds,
        ));
    }
    Ok(())
}

fn compare_event(
    ctx: &str,
    idx: usize,
    actual: &RuleEvent,
    expected: &GoldenEvent,
) -> Result<(), String> {
    let exp_stage = parse_stage(&expected.stage);
    let exp_kind = parse_event_type(&expected.event_type);
    let exp_player = expected.player.map(parse_player);

    if actual.seq != expected.seq
        || actual.stage != exp_stage
        || actual.kind != exp_kind
        || actual.player != exp_player
        || actual.card_id != expected.card_id
        || actual.instance_id != expected.instance_id
        || actual.row != expected.row
        || actual.col != expected.col
        || actual.amount != expected.amount
        || actual.power != expected.power
        || actual.reason != expected.reason
    {
        return Err(format!(
            "{ctx}: event[{idx}] mismatch\n  actual:   {actual:?}\n  expected: seq={} stage={exp_stage:?} kind={exp_kind:?} player={exp_player:?} card_id={:?} inst={:?} pos=({:?},{:?}) amount={:?} power={:?} reason={:?}",
            expected.seq,
            expected.card_id,
            expected.instance_id,
            expected.row,
            expected.col,
            expected.amount,
            expected.power,
            expected.reason,
        ));
    }
    Ok(())
}

fn compare_game_state(
    ctx: &str,
    actual: &Game,
    expected: &GoldenState,
    expected_outcome: Option<&GoldenOutcome>,
    catalog: &CardCatalog,
) -> Result<(), String> {
    let exp_rules = parse_rules_version(expected.rules_version.as_deref());
    if actual.rules_version != exp_rules {
        return Err(format!(
            "{ctx}: rules_version mismatch: actual={:?}, expected={exp_rules:?}",
            actual.rules_version
        ));
    }

    let exp_phase = parse_phase(&expected.phase);
    if actual.phase != exp_phase {
        return Err(format!(
            "{ctx}: phase mismatch: actual={:?}, expected={exp_phase:?}",
            actual.phase
        ));
    }

    let exp_turn = parse_player(expected.turn);
    if actual.turn != exp_turn {
        return Err(format!(
            "{ctx}: turn mismatch: actual={:?}, expected={exp_turn:?}",
            actual.turn
        ));
    }

    if actual.passes != expected.passes {
        return Err(format!(
            "{ctx}: passes mismatch: actual={}, expected={}",
            actual.passes, expected.passes
        ));
    }

    if actual.mulligan_done != expected.mulligan_done {
        return Err(format!(
            "{ctx}: mulligan_done mismatch: actual={:?}, expected={:?}",
            actual.mulligan_done, expected.mulligan_done
        ));
    }

    if actual.next_instance_id != expected.next_instance_id {
        return Err(format!(
            "{ctx}: next_instance_id mismatch: actual={}, expected={}",
            actual.next_instance_id, expected.next_instance_id
        ));
    }

    if actual.hands != expected.hands {
        return Err(format!(
            "{ctx}: hands mismatch\n  actual:   {:?}\n  expected: {:?}",
            actual.hands, expected.hands
        ));
    }

    if actual.decks != expected.decks {
        return Err(format!(
            "{ctx}: decks mismatch\n  actual:   {:?}\n  expected: {:?}",
            actual.decks, expected.decks
        ));
    }

    if actual.discard != expected.discard {
        return Err(format!(
            "{ctx}: discard mismatch\n  actual:   {:?}\n  expected: {:?}",
            actual.discard, expected.discard
        ));
    }

    if expected.board.len() != ROWS {
        return Err(format!(
            "{ctx}: expected board has {} rows",
            expected.board.len()
        ));
    }
    for (r, exp_row) in expected.board.iter().enumerate() {
        if exp_row.len() != COLS {
            return Err(format!(
                "{ctx}: expected row {r} has {} cols",
                exp_row.len()
            ));
        }
        for (c, exp_tile) in exp_row.iter().enumerate() {
            let act_tile = &actual.board[r][c];
            let exp_owner = exp_tile.owner.map(parse_player);
            if act_tile.owner != exp_owner
                || act_tile.pawns != exp_tile.pawns
                || act_tile.tile_bonus != exp_tile.tile_bonus
            {
                return Err(format!(
                    "{ctx}: tile({r},{c}) mismatch\n  actual:   owner={:?} pawns={} tile_bonus={}\n  expected: owner={exp_owner:?} pawns={} tile_bonus={}",
                    act_tile.owner,
                    act_tile.pawns,
                    act_tile.tile_bonus,
                    exp_tile.pawns,
                    exp_tile.tile_bonus
                ));
            }
            match (&act_tile.card, &exp_tile.card) {
                (None, None) => {}
                (Some(a), Some(e)) => compare_card(ctx, r, c, a, e)?,
                (a, e) => {
                    return Err(format!(
                        "{ctx}: tile({r},{c}) card presence mismatch: actual={a:?}, expected={e:?}"
                    ));
                }
            }
        }
    }

    if let Some(exp_out) = expected_outcome {
        let act_out = outcome_with_catalog(actual, catalog);
        compare_outcome(ctx, &act_out, exp_out)?;
    }

    if actual.events.len() != expected.events.len() {
        return Err(format!(
            "{ctx}: event count mismatch: actual={}, expected={}\n  actual events:   {:?}\n  expected events: {:?}",
            actual.events.len(),
            expected.events.len(),
            actual
                .events
                .iter()
                .map(|e| format!("{}:{:?}:{:?}", e.seq, e.stage, e.kind))
                .collect::<Vec<_>>(),
            expected
                .events
                .iter()
                .map(|e| format!("{}:{}:{}", e.seq, e.stage, e.event_type))
                .collect::<Vec<_>>(),
        ));
    }

    for (idx, (act_ev, exp_ev)) in actual.events.iter().zip(&expected.events).enumerate() {
        compare_event(ctx, idx, act_ev, exp_ev)?;
    }

    Ok(())
}

fn compare_legal_moves(
    ctx: &str,
    actual: &[Move],
    expected_ops: &[GoldenLegalOp],
) -> Result<(), String> {
    let expected_plays: Vec<Move> = expected_ops
        .iter()
        .filter(|o| o.op == "play")
        .map(|o| Move {
            hand_index: o.hand_index.expect("play legal op needs handIndex"),
            row: o.row.expect("play legal op needs row"),
            col: o.col.expect("play legal op needs col"),
        })
        .collect();
    if actual != expected_plays.as_slice() {
        return Err(format!(
            "{ctx}: legal moves mismatch\n  actual:   {actual:?}\n  expected: {expected_plays:?}"
        ));
    }
    Ok(())
}

fn compare_board_summary(
    ctx: &str,
    game: &Game,
    expected_summary: &[Vec<Value>],
) -> Result<(), String> {
    for (r, exp_row) in expected_summary.iter().enumerate() {
        for (c, exp_cell) in exp_row.iter().enumerate() {
            let tile = &game.board[r][c];
            let actual_cell = if let Some(ref card) = tile.card {
                serde_json::json!([card.owner as u8, card.id, card.instance_id, card.power])
            } else if tile.pawns > 0 {
                serde_json::json!([
                    tile.owner.expect("pawn tile has owner") as u8,
                    "p",
                    tile.pawns
                ])
            } else {
                Value::Null
            };
            if &actual_cell != exp_cell {
                return Err(format!(
                    "{ctx}: board_summary({r},{c}) mismatch: actual={actual_cell}, expected={exp_cell}"
                ));
            }
        }
    }
    Ok(())
}

fn assert_error_matches_expected(
    ctx: &str,
    err: &EngineError,
    expected_substring: &str,
) -> Result<(), String> {
    let matched = match expected_substring {
        "UNSTABLE_AURA" => matches!(err, EngineError::UnstableAura),
        "Bad card indices" => matches!(err, EngineError::BadMulliganIndices),
        "Illegal move" => matches!(err, EngineError::IllegalMove),
        "Not your turn" => matches!(err, EngineError::NotYourTurn),
        "integer range" => matches!(err, EngineError::PowerOverflow),
        other => err
            .to_string()
            .to_lowercase()
            .contains(&other.to_lowercase()),
    };
    if !matched {
        return Err(format!(
            "{ctx}: error mismatch: actual={err:?} ('{err}'), expected substring '{expected_substring}'"
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Integration Test Suite
// ---------------------------------------------------------------------------

#[test]
fn catalog_loads_full_166_cards_i18n_and_presets() {
    let catalog = load_full_catalog();
    assert_eq!(catalog.playable_ids().len(), 145);
    assert_eq!(catalog.token_ids().len(), 21);
    assert_eq!(catalog.len(), 166);
    assert_eq!(catalog.presets().len(), 8);

    for preset in catalog.presets() {
        validate_deck(&preset.cards, &catalog)
            .unwrap_or_else(|e| panic!("preset '{}' invalid: {e}", preset.id));
    }

    for card in catalog.all_cards() {
        assert!(
            !card.name.trim().is_empty(),
            "empty en name for #{}",
            card.id
        );
        assert!(
            !card.name_zh.trim().is_empty(),
            "empty zh-CN name for #{}",
            card.id
        );
    }
}

#[test]
fn differential_fixtures_legacy() {
    let catalog = load_full_catalog();
    let raw = read_workspace_file("tests/differential/fixtures_legacy.json");
    let corpus: LegacyCorpus =
        serde_json::from_str(&raw).expect("fixtures_legacy.json must parse cleanly");
    assert_eq!(corpus.case_count, corpus.cases.len());
    assert!(
        corpus.cases.len() >= 10,
        "expected >= 10 legacy fixture cases"
    );

    let mut failures = Vec::new();

    for case in &corpus.cases {
        let ctx = format!("legacy::{}", case.id);
        let result: Result<(), String> = (|| {
            let game = match case.kind.as_str() {
                "replay" => {
                    let replay_val = case
                        .input
                        .replay
                        .as_ref()
                        .ok_or_else(|| format!("{ctx}: missing replay input"))?;
                    let replay_str = serde_json::to_string(replay_val).unwrap();
                    let replay = Replay::from_classic_json_str(&replay_str)
                        .map_err(|e| format!("{ctx}: Replay::from_classic_json_str failed: {e}"))?;
                    let _ = checked_replay(&replay, &catalog)
                        .map_err(|e| format!("{ctx}: checked_replay failed: {e}"))?;
                    replay_match_with_catalog(&replay, &catalog)
                        .map_err(|e| format!("{ctx}: replay_match_with_catalog failed: {e}"))?
                }
                "position_ops" => {
                    let ops = case
                        .input
                        .operations
                        .as_ref()
                        .ok_or_else(|| format!("{ctx}: missing operations input"))?;
                    let mut state: Option<Game> = None;
                    let mut recorded_legal: Option<Vec<Move>> = None;
                    for (idx, op) in ops.iter().enumerate() {
                        match apply_operation(&mut state, op, &catalog) {
                            Ok(Some(moves)) => recorded_legal = Some(moves),
                            Ok(None) => {}
                            Err(e) => {
                                return Err(format!("{ctx}: op[{idx}] failed unexpectedly: {e}"));
                            }
                        }
                    }
                    if let Some(ref exp_legal) = case.expected.legal_moves {
                        let act_legal = recorded_legal
                            .as_deref()
                            .ok_or_else(|| format!("{ctx}: expected legal op result"))?;
                        compare_legal_moves(&ctx, act_legal, exp_legal)?;
                    }
                    let final_game = state.ok_or_else(|| format!("{ctx}: no game created"))?;
                    if let Some(ref exp_replay_val) = case.expected.replay {
                        let replay_str = serde_json::to_string(exp_replay_val).unwrap();
                        let replay = Replay::from_classic_json_str(&replay_str)
                            .map_err(|e| format!("{ctx}: expected replay parse failed: {e}"))?;
                        let replayed = replay_match_with_catalog(&replay, &catalog)
                            .map_err(|e| format!("{ctx}: expected replay execution failed: {e}"))?;
                        compare_game_state(
                            &format!("{ctx}[replay_roundtrip]"),
                            &replayed,
                            &case.expected.state,
                            Some(&case.expected.outcome),
                            &catalog,
                        )?;
                    }
                    final_game
                }
                other => return Err(format!("{ctx}: unknown kind '{other}'")),
            };

            if game.phase != parse_phase(&case.expected.final_phase) {
                return Err(format!(
                    "{ctx}: final_phase mismatch: actual={:?}, expected={}",
                    game.phase, case.expected.final_phase
                ));
            }
            if game.events.len() != case.expected.event_count {
                return Err(format!(
                    "{ctx}: event_count mismatch: actual={}, expected={}",
                    game.events.len(),
                    case.expected.event_count
                ));
            }
            compare_game_state(
                &ctx,
                &game,
                &case.expected.state,
                Some(&case.expected.outcome),
                &catalog,
            )
        })();

        if let Err(msg) = result {
            failures.push(msg);
        }
    }

    assert!(
        failures.is_empty(),
        "Legacy fixture differential failures ({}/{}):\n\n{}",
        failures.len(),
        corpus.cases.len(),
        failures.join("\n\n")
    );
}

#[test]
fn differential_probes_rules() {
    let catalog = load_full_catalog();
    let raw = read_workspace_file("tests/differential/probes_rules.json");
    let corpus: ProbesCorpus =
        serde_json::from_str(&raw).expect("probes_rules.json must parse cleanly");
    assert_eq!(corpus.probe_count, corpus.probes.len());
    assert!(
        corpus.probes.len() >= 30,
        "expected >= 30 rule boundary probes"
    );

    let mut failures = Vec::new();

    for probe in &corpus.probes {
        let ctx = format!("probe::{}", probe.id);
        let result: Result<(), String> = if !probe.expect_error {
            (|| {
                let expected: ProbeExpectedOk = serde_json::from_value(probe.expected.clone())
                    .map_err(|e| format!("{ctx}: failed to deserialize expected ok: {e}"))?;
                let mut state: Option<Game> = None;
                let mut legal_after_setup: Option<Vec<Move>> = None;

                for (idx, op) in probe.operations.iter().enumerate() {
                    apply_operation(&mut state, op, &catalog)
                        .map_err(|e| format!("{ctx}: op[{idx}] failed unexpectedly: {e}"))?;
                    if idx == 0 && expected.legal_moves_after_setup.is_some() {
                        let g = state.as_ref().expect("setup created game");
                        legal_after_setup = Some(legal_moves_with_catalog(g, g.turn, &catalog));
                    }
                }

                if let Some(ref exp_legal) = expected.legal_moves_after_setup {
                    let act_legal = legal_after_setup
                        .as_deref()
                        .ok_or_else(|| format!("{ctx}: missing legal_after_setup"))?;
                    compare_legal_moves(&ctx, act_legal, exp_legal)?;
                }

                let game = state.ok_or_else(|| format!("{ctx}: no game created"))?;
                if game.phase != parse_phase(&expected.final_phase) {
                    return Err(format!(
                        "{ctx}: final_phase mismatch: actual={:?}, expected={}",
                        game.phase, expected.final_phase
                    ));
                }
                if game.events.len() != expected.event_count {
                    return Err(format!(
                        "{ctx}: event_count mismatch: actual={}, expected={}",
                        game.events.len(),
                        expected.event_count
                    ));
                }
                compare_game_state(
                    &ctx,
                    &game,
                    &expected.state,
                    Some(&expected.outcome),
                    &catalog,
                )?;

                // Verify replay round-trip parity
                let replay_str = serde_json::to_string(&expected.replay).unwrap();
                let replay = Replay::from_classic_json_str(&replay_str)
                    .map_err(|e| format!("{ctx}: replay parse failed: {e}"))?;
                let replayed = replay_match_with_catalog(&replay, &catalog)
                    .map_err(|e| format!("{ctx}: replay_match_with_catalog failed: {e}"))?;
                compare_game_state(
                    &format!("{ctx}[replay]"),
                    &replayed,
                    &expected.state,
                    Some(&expected.outcome),
                    &catalog,
                )
            })()
        } else {
            (|| {
                let expected: ProbeExpectedErr = serde_json::from_value(probe.expected.clone())
                    .map_err(|e| format!("{ctx}: failed to deserialize expected err: {e}"))?;
                let mut state: Option<Game> = None;
                for (idx, op) in probe.setup_operations.iter().enumerate() {
                    apply_operation(&mut state, op, &catalog)
                        .map_err(|e| format!("{ctx}: setup op[{idx}] failed: {e}"))?;
                }
                let before = state
                    .clone()
                    .ok_or_else(|| format!("{ctx}: setup created no game"))?;
                compare_game_state(
                    &format!("{ctx}[before]"),
                    &before,
                    &expected.state_before_and_after,
                    None,
                    &catalog,
                )?;

                let fail_op = probe
                    .failing_operation
                    .as_ref()
                    .ok_or_else(|| format!("{ctx}: missing failing_operation"))?;
                match apply_operation(&mut state, fail_op, &catalog) {
                    Ok(_) => {
                        return Err(format!("{ctx}: failing_operation unexpectedly succeeded"));
                    }
                    Err(err) => {
                        assert_error_matches_expected(
                            &ctx,
                            &err,
                            &expected.expected_error_substring,
                        )?;
                    }
                }

                if expected.state_unchanged {
                    let after = state.as_ref().ok_or_else(|| format!("{ctx}: state lost"))?;
                    if after != &before {
                        return Err(format!("{ctx}: state was mutated by failed operation!"));
                    }
                }
                Ok(())
            })()
        };

        if let Err(msg) = result {
            failures.push(msg);
        }
    }

    assert!(
        failures.is_empty(),
        "Rule probe differential failures ({}/{}):\n\n{}",
        failures.len(),
        corpus.probes.len(),
        failures.join("\n\n")
    );
}

#[test]
fn differential_matches_deterministic() {
    let catalog = load_full_catalog();
    let raw = read_workspace_file("tests/differential/matches_deterministic.json");
    let corpus: MatchesCorpus =
        serde_json::from_str(&raw).expect("matches_deterministic.json must parse cleanly");
    assert_eq!(corpus.match_count, corpus.matches.len());
    assert!(
        corpus.matches.len() >= 16,
        "expected >= 16 full deterministic matches"
    );

    let mut failures = Vec::new();

    for m in &corpus.matches {
        let ctx = format!("match::{}", m.id);
        let result: Result<(), String> = (|| {
            let rules = parse_rules_version(Some(&m.rules_version));
            let first = parse_player(m.first_player);
            let mut game = create_game_with_catalog(
                [&m.decks[0], &m.decks[1]],
                m.seed,
                first,
                rules,
                &catalog,
            )
            .map_err(|e| format!("{ctx}: create_game_with_catalog failed: {e}"))?;

            // 1. Verify opening Mulberry32 shuffle hands & decks
            if game.hands != m.initial_opening.hands || game.decks != m.initial_opening.decks {
                return Err(format!(
                    "{ctx}: initial opening shuffle mismatch\n  actual hands:   {:?}\n  expected hands: {:?}\n  actual decks:   {:?}\n  expected decks: {:?}",
                    game.hands, m.initial_opening.hands, game.decks, m.initial_opening.decks
                ));
            }

            let mut checkpoint_iter = m.step_checkpoints.iter().peekable();
            let mut mulligan_count = 0usize;

            for (cmd_idx, cmd_val) in m.commands.iter().enumerate() {
                let cmd_type = cmd_val
                    .get("type")
                    .and_then(Value::as_str)
                    .ok_or_else(|| format!("{ctx}: cmd[{cmd_idx}] missing type"))?;
                let player = parse_player(
                    cmd_val
                        .get("player")
                        .and_then(Value::as_u64)
                        .ok_or_else(|| format!("{ctx}: cmd[{cmd_idx}] missing player"))?
                        as u8,
                );

                match cmd_type {
                    "mulligan" => {
                        let indices: Vec<usize> = serde_json::from_value(
                            cmd_val
                                .get("indices")
                                .ok_or_else(|| format!("{ctx}: cmd[{cmd_idx}] missing indices"))?
                                .clone(),
                        )
                        .map_err(|e| format!("{ctx}: invalid mulligan indices: {e}"))?;
                        mulligan(&mut game, player, &indices)
                            .map_err(|e| format!("{ctx}: cmd[{cmd_idx}] mulligan failed: {e}"))?;
                        mulligan_count += 1;
                        if mulligan_count == 2
                            && (game.hands != m.post_mulligan.hands
                                || game.decks != m.post_mulligan.decks)
                        {
                            return Err(format!(
                                "{ctx}: post-mulligan mismatch\n  actual hands:   {:?}\n  expected hands: {:?}\n  actual decks:   {:?}\n  expected decks: {:?}",
                                game.hands,
                                m.post_mulligan.hands,
                                game.decks,
                                m.post_mulligan.decks
                            ));
                        }
                    }
                    "play" => {
                        let hand_index = cmd_val
                            .get("handIndex")
                            .and_then(Value::as_u64)
                            .ok_or_else(|| format!("{ctx}: cmd[{cmd_idx}] missing handIndex"))?
                            as usize;
                        let row = cmd_val
                            .get("row")
                            .and_then(Value::as_u64)
                            .ok_or_else(|| format!("{ctx}: cmd[{cmd_idx}] missing row"))?
                            as usize;
                        let col = cmd_val
                            .get("col")
                            .and_then(Value::as_u64)
                            .ok_or_else(|| format!("{ctx}: cmd[{cmd_idx}] missing col"))?
                            as usize;
                        play_with_catalog(&mut game, player, hand_index, row, col, &catalog)
                            .map_err(|e| {
                                format!(
                                    "{ctx}: cmd[{cmd_idx}] play(p={player:?}, h={hand_index}, r={row}, c={col}) failed: {e}"
                                )
                            })?;
                    }
                    "pass" => {
                        pass_with_catalog(&mut game, player, &catalog)
                            .map_err(|e| format!("{ctx}: cmd[{cmd_idx}] pass failed: {e}"))?;
                    }
                    other => return Err(format!("{ctx}: unknown command type '{other}'")),
                }

                // Check intermediate step checkpoint if matching command_index
                if let Some(cp) = checkpoint_iter.peek()
                    && cp.command_index == cmd_idx
                {
                    let cp = checkpoint_iter.next().unwrap();
                    let cp_ctx = format!("{ctx}[cmd={cmd_idx}]");
                    if game.phase != parse_phase(&cp.phase)
                        || game.turn != parse_player(cp.turn)
                        || game.passes != cp.passes
                        || game.events.len() != cp.event_cursor
                        || [game.hands[0].len(), game.hands[1].len()] != cp.hands_len
                        || [game.decks[0].len(), game.decks[1].len()] != cp.decks_len
                    {
                        return Err(format!(
                            "{cp_ctx}: checkpoint metadata mismatch\n  actual:   phase={:?} turn={:?} passes={} events={} hands_len={:?} decks_len={:?}\n  expected: phase={} turn={} passes={} events={} hands_len={:?} decks_len={:?}",
                            game.phase,
                            game.turn,
                            game.passes,
                            game.events.len(),
                            [game.hands[0].len(), game.hands[1].len()],
                            [game.decks[0].len(), game.decks[1].len()],
                            cp.phase,
                            cp.turn,
                            cp.passes,
                            cp.event_cursor,
                            cp.hands_len,
                            cp.decks_len,
                        ));
                    }
                    let out = outcome_with_catalog(&game, &catalog);
                    if out.rows != cp.rows || out.scores != cp.scores {
                        return Err(format!(
                            "{cp_ctx}: checkpoint score mismatch: actual rows={:?} scores={:?}, expected rows={:?} scores={:?}",
                            out.rows, out.scores, cp.rows, cp.scores
                        ));
                    }
                    compare_board_summary(&cp_ctx, &game, &cp.board_summary)?;
                }
            }

            if checkpoint_iter.next().is_some() {
                return Err(format!("{ctx}: unconsumed step checkpoints remaining"));
            }

            // 2. Assert full terminal state, events, and outcome
            compare_game_state(
                &ctx,
                &game,
                &m.final_state,
                Some(&m.final_outcome),
                &catalog,
            )?;

            // 3. Verify Replay v1 round-trip through replay_match_with_catalog
            let replay_str = serde_json::to_string(&m.replay).unwrap();
            let replay = Replay::from_classic_json_str(&replay_str)
                .map_err(|e| format!("{ctx}: Replay::from_classic_json_str failed: {e}"))?;
            let _ = checked_replay(&replay, &catalog)
                .map_err(|e| format!("{ctx}: checked_replay failed: {e}"))?;
            let replayed = replay_match_with_catalog(&replay, &catalog)
                .map_err(|e| format!("{ctx}: replay_match_with_catalog failed: {e}"))?;
            compare_game_state(
                &format!("{ctx}[replay]"),
                &replayed,
                &m.final_state,
                Some(&m.final_outcome),
                &catalog,
            )
        })();

        if let Err(msg) = result {
            failures.push(msg);
        }
    }

    assert!(
        failures.is_empty(),
        "Deterministic match differential failures ({}/{}):\n\n{}",
        failures.len(),
        corpus.matches.len(),
        failures.join("\n\n")
    );
}
