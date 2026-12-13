// SPDX-License-Identifier: GPL-3.0-only
//! Input loaders, fair `BotView` projection, puzzle solver wrapper, Multi-PV analyzer,
//! and human/JSON output formatters for `qbt-engine`.

use qbt_ai::{
    BotAction, BotDifficulty, BotOptions, BotStats, BotStrategy, CandidateMoveEval, SearchMode,
    TopMovesAnalysis, analyze_top_moves, decide_with_catalog, public_seed_from_view,
};
use qbt_core::{
    BotView, COLS, CardCatalog, CardId, CustomPuzzleSpec, DEFAULT_PUZZLE_SOLVER_MAX_STATES, Game,
    Move, PUZZLE_CODE_PREFIX, Phase, Player, Position, PuzzleCatalog, PuzzleDefinition,
    PuzzleWinningMove, ROWS, Replay, RulesVersion, WorkshopDraft, WorkshopSolveReport,
    WorkshopSolveStatus, create_position_with_catalog, decode_puzzle_code_with_catalog,
    legal_moves_with_catalog, observe_game, replay_match_with_catalog,
    spec_to_puzzle_definition_with_catalog, verify_puzzle_solvable,
};
use serde::Serialize;
use std::fs;
use std::io::{self, Read};
use std::path::Path;

pub const EXIT_OK: i32 = 0;
pub const EXIT_INVALID_INPUT: i32 = 2;
pub const EXIT_UNSOLVABLE: i32 = 3;
pub const EXIT_BUDGET_EXHAUSTED: i32 = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineCliError {
    InvalidInput(String),
    Io(String),
}

impl std::fmt::Display for EngineCliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "invalid input: {msg}"),
            Self::Io(msg) => write!(f, "I/O error: {msg}"),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ErrorOutput {
    pub status: &'static str,
    pub error: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SolveMoveJson {
    pub step: usize,
    pub hand_index: usize,
    pub card_id: CardId,
    pub card_name: String,
    pub row: usize,
    pub col: usize,
    pub notation: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SolveOutput {
    pub mode: &'static str,
    pub source: String,
    pub status: &'static str,
    pub solvable: bool,
    pub budget_exhausted: bool,
    pub max_states: usize,
    pub explored_states: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub final_scores: Option<[i64; 2]>,
    pub moves: Vec<SolveMoveJson>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LegalMoveJson {
    pub hand_index: usize,
    pub card_id: CardId,
    pub card_name: String,
    pub row: usize,
    pub col: usize,
    pub notation: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LegalMovesOutput {
    pub mode: &'static str,
    pub source: String,
    pub player: &'static str,
    pub can_pass: bool,
    pub count: usize,
    pub moves: Vec<LegalMoveJson>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnalyzeCandidateJson {
    pub rank: usize,
    pub action: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hand_index: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_id: Option<CardId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub col: Option<usize>,
    pub score: f64,
    pub score_cp: i32,
    pub own_score_delta: i64,
    pub opp_score_delta: i64,
    pub row_deltas: [i64; ROWS],
    pub tags: Vec<&'static str>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnalyzeOutput {
    pub mode: &'static str,
    pub source: String,
    pub status: &'static str,
    pub player: &'static str,
    pub difficulty: &'static str,
    pub search_mode: &'static str,
    pub strategy: &'static str,
    pub seed: u32,
    pub best_action: String,
    pub best_score: f64,
    pub total_evaluated: usize,
    pub budget_reached: bool,
    pub stats: BotStats,
    pub candidates: Vec<AnalyzeCandidateJson>,
}

/// Format an engine action as compact, unambiguous coordinate notation:
/// `h<hand_index>@r<row>,c<col>` (zero-based indices matching core engine APIs) or `pass`.
pub fn format_action_notation(action: BotAction) -> String {
    match action {
        BotAction::Pass => "pass".into(),
        BotAction::Play(mv) => format!("h{}@r{},c{}", mv.hand_index, mv.row, mv.col),
    }
}

pub fn format_move_notation(mv: Move) -> String {
    format!("h{}@r{},c{}", mv.hand_index, mv.row, mv.col)
}

pub fn format_puzzle_move_notation(mv: PuzzleWinningMove) -> String {
    format!("h{}@r{},c{}", mv.hand_index, mv.row, mv.col)
}

pub fn parse_action_notation(token: &str) -> Result<BotAction, EngineCliError> {
    let norm = token.trim().to_ascii_lowercase();
    if norm == "pass" {
        return Ok(BotAction::Pass);
    }
    let Some((h_part, rc_part)) = norm.split_once('@') else {
        return Err(EngineCliError::InvalidInput(format!(
            "invalid move notation '{token}' (expected 'pass' or 'h<idx>@r<row>,c<col>')"
        )));
    };
    let Some(h_str) = h_part.strip_prefix('h') else {
        return Err(EngineCliError::InvalidInput(format!(
            "invalid hand index in move '{token}'"
        )));
    };
    let hand_index: usize = h_str.parse().map_err(|_| {
        EngineCliError::InvalidInput(format!("invalid hand index '{h_str}' in move '{token}'"))
    })?;
    let Some((r_part, c_part)) = rc_part.split_once(',') else {
        return Err(EngineCliError::InvalidInput(format!(
            "invalid coordinate in move '{token}' (expected r<row>,c<col>)"
        )));
    };
    let Some(r_str) = r_part.strip_prefix('r') else {
        return Err(EngineCliError::InvalidInput(format!(
            "missing 'r' prefix in move '{token}'"
        )));
    };
    let Some(c_str) = c_part.strip_prefix('c') else {
        return Err(EngineCliError::InvalidInput(format!(
            "missing 'c' prefix in move '{token}'"
        )));
    };
    let row: usize = r_str
        .parse()
        .map_err(|_| EngineCliError::InvalidInput(format!("invalid row '{r_str}'")))?;
    let col: usize = c_str
        .parse()
        .map_err(|_| EngineCliError::InvalidInput(format!("invalid col '{c_str}'")))?;
    if row >= ROWS || col >= COLS {
        return Err(EngineCliError::InvalidInput(format!(
            "coordinates ({row},{col}) out of 3x5 bounds"
        )));
    }
    Ok(BotAction::Play(Move {
        hand_index,
        row,
        col,
    }))
}

pub fn parse_player(raw: &str) -> Result<Player, EngineCliError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "p1" | "0" | "1" | "player1" => Ok(Player::P1),
        "p2" | "2" | "ai" | "player2" => Ok(Player::P2),
        other => Err(EngineCliError::InvalidInput(format!(
            "unsupported player '{other}' (expected p1 | p2)"
        ))),
    }
}

pub const fn player_str(p: Player) -> &'static str {
    match p {
        Player::P1 => "p1",
        Player::P2 => "p2",
    }
}

pub fn parse_difficulty(raw: &str) -> Result<BotDifficulty, EngineCliError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "easy" => Ok(BotDifficulty::Easy),
        "normal" => Ok(BotDifficulty::Normal),
        "hard" => Ok(BotDifficulty::Hard),
        other => Err(EngineCliError::InvalidInput(format!(
            "unsupported difficulty '{other}' (expected easy | normal | hard)"
        ))),
    }
}

pub const fn difficulty_str(d: BotDifficulty) -> &'static str {
    match d {
        BotDifficulty::Easy => "easy",
        BotDifficulty::Normal => "normal",
        BotDifficulty::Hard => "hard",
    }
}

pub fn parse_search_mode(raw: &str) -> Result<SearchMode, EngineCliError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "heuristic" | "beam" | "default" => Ok(SearchMode::Heuristic),
        "mcts" | "is-mcts" | "ismcts" => Ok(SearchMode::IsMcts),
        other => Err(EngineCliError::InvalidInput(format!(
            "unsupported search mode '{other}' (expected heuristic | mcts)"
        ))),
    }
}

pub const fn search_mode_str(m: SearchMode) -> &'static str {
    match m {
        SearchMode::Heuristic => "heuristic",
        SearchMode::IsMcts => "is-mcts",
    }
}

pub fn parse_strategy(raw: &str) -> Result<BotStrategy, EngineCliError> {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("neutral") {
        return Ok(BotStrategy::Neutral);
    }
    if trimmed.eq_ignore_ascii_case("queen") || trimmed.eq_ignore_ascii_case("shadowblood-queen") {
        return Ok(BotStrategy::Queen);
    }
    BotStrategy::parse_strict(trimmed).ok_or_else(|| {
        EngineCliError::InvalidInput(format!(
            "unknown bot strategy '{trimmed}' (use 'neutral', 'queen', or a valid npc_id)"
        ))
    })
}

pub fn read_text_source(path_or_dash: &str) -> Result<String, EngineCliError> {
    if path_or_dash == "-" {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| EngineCliError::Io(format!("failed reading stdin: {e}")))?;
        Ok(buf)
    } else {
        fs::read_to_string(path_or_dash)
            .map_err(|e| EngineCliError::Io(format!("failed reading '{path_or_dash}': {e}")))
    }
}

/// Validate a `BotView` deserialized from external JSON to reject out-of-range fields early.
pub fn validate_bot_view(view: &BotView, catalog: &CardCatalog) -> Result<(), EngineCliError> {
    if view.passes > 2 {
        return Err(EngineCliError::InvalidInput(format!(
            "BotView passes {} exceeds 2",
            view.passes
        )));
    }
    for &id in &view.own_hand {
        if !catalog.contains(id) {
            return Err(EngineCliError::InvalidInput(format!(
                "BotView own_hand contains unknown card #{id}"
            )));
        }
    }
    for pile in &view.discard {
        for &id in pile {
            if !catalog.contains(id) {
                return Err(EngineCliError::InvalidInput(format!(
                    "BotView discard contains unknown card #{id}"
                )));
            }
        }
    }
    for (r, row) in view.board.iter().enumerate() {
        for (c, tile) in row.iter().enumerate() {
            if tile.pawns > 3 {
                return Err(EngineCliError::InvalidInput(format!(
                    "BotView tile ({r},{c}) has invalid pawn rank {}",
                    tile.pawns
                )));
            }
            if tile.tile_bonus.abs() > 99 {
                return Err(EngineCliError::InvalidInput(format!(
                    "BotView tile ({r},{c}) has out-of-range tile_bonus {}",
                    tile.tile_bonus
                )));
            }
            if let Some(ref card) = tile.card {
                if !catalog.contains(card.id) {
                    return Err(EngineCliError::InvalidInput(format!(
                        "BotView board ({r},{c}) has unknown card #{}",
                        card.id
                    )));
                }
                if tile.pawns != 0 {
                    return Err(EngineCliError::InvalidInput(format!(
                        "BotView tile ({r},{c}) has both card and pawns"
                    )));
                }
            } else if tile.owner.is_none() != (tile.pawns == 0) {
                return Err(EngineCliError::InvalidInput(format!(
                    "BotView empty tile ({r},{c}) owner/pawns mismatch"
                )));
            }
        }
    }
    Ok(())
}

/// Build a public-only `Game` facade from `&BotView` for legal-move enumeration (zero hidden state).
pub fn public_game_from_bot_view(view: &BotView) -> Game {
    let mut hands = [Vec::new(), Vec::new()];
    hands[view.player.index()] = view.own_hand.clone();
    Game {
        rules_version: view.rules_version,
        board: view.board.clone(),
        hands,
        decks: [Vec::new(), Vec::new()],
        discard: view.discard.clone(),
        mulligan_done: [true, true],
        phase: if view.passes >= 2 {
            Phase::Finished
        } else {
            Phase::Playing
        },
        turn: view.player,
        passes: view.passes,
        history: Vec::new(),
        events: Vec::new(),
        next_instance_id: view.next_instance_id,
        seed: 1,
        no_turn_draw: view.no_turn_draw,
    }
}

/// Load a complete-information `PuzzleDefinition` from:
/// - a `QBP1-` share code
/// - an official Card Carnival puzzle ID (`cc-...`)
/// - a JSON string or file containing `PuzzleDefinition`, `WorkshopDraft`, or `CustomPuzzleSpec`.
pub fn load_puzzle_definition(
    input: &str,
    catalog: &CardCatalog,
) -> Result<(String, PuzzleDefinition), EngineCliError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(EngineCliError::InvalidInput(
            "empty puzzle input (expected QBP1- code, official cc-* id, or JSON file)".into(),
        ));
    }
    if trimmed.to_ascii_uppercase().starts_with(PUZZLE_CODE_PREFIX) {
        let decoded = decode_puzzle_code_with_catalog(trimmed, catalog)
            .map_err(|e| EngineCliError::InvalidInput(e.to_string()))?;
        return Ok((decoded.spec.title, decoded.puzzle));
    }
    if let Some(def) = PuzzleCatalog::embedded().get(trimmed) {
        return Ok((def.id.clone(), def.clone()));
    }

    let (label, content) = if trimmed.starts_with('{') {
        ("inline-json".to_string(), trimmed.to_string())
    } else if trimmed == "-" || Path::new(trimmed).exists() {
        let raw = read_text_source(trimmed)?;
        (trimmed.to_string(), raw)
    } else {
        return Err(EngineCliError::InvalidInput(format!(
            "unrecognized puzzle input '{trimmed}' (not a QBP1- code, official id, or existing file)"
        )));
    };

    let body = content.trim();
    if body.to_ascii_uppercase().starts_with(PUZZLE_CODE_PREFIX) {
        let decoded = decode_puzzle_code_with_catalog(body, catalog)
            .map_err(|e| EngineCliError::InvalidInput(e.to_string()))?;
        return Ok((decoded.spec.title, decoded.puzzle));
    }

    if let Ok(def) = PuzzleDefinition::from_json_str(body) {
        let title = def.english_title.clone().unwrap_or_else(|| def.id.clone());
        return Ok((title, def));
    }
    if let Ok(draft) = serde_json::from_str::<WorkshopDraft>(body) {
        let validated = draft
            .validate_puzzle_with_catalog(catalog)
            .map_err(|e| EngineCliError::InvalidInput(e.to_string()))?;
        return Ok((draft.title, validated.definition().clone()));
    }
    if let Ok(spec) = serde_json::from_str::<CustomPuzzleSpec>(body) {
        let def = spec_to_puzzle_definition_with_catalog(&spec, catalog)
            .map_err(|e| EngineCliError::InvalidInput(e.to_string()))?;
        return Ok((spec.title, def));
    }

    Err(EngineCliError::InvalidInput(format!(
        "failed to parse '{label}' as PuzzleDefinition, WorkshopDraft, CustomPuzzleSpec, or QBP1- code"
    )))
}

/// Load strictly observable `BotView` from:
/// - `"demo"` -> `observe_game(&Game::demo_showcase(), player)`
/// - `QBP1-` share code -> stabilized puzzle game projected to `BotView`
/// - official puzzle ID (`cc-...`) -> stabilized puzzle game projected to `BotView`
/// - JSON string or file containing `BotView`, `Position`, `PuzzleDefinition`, `WorkshopDraft`, or `Replay`.
///
/// Always returns a `BotView` (hidden enemy hand & deck order are NEVER leaked to AI).
pub fn load_observable_bot_view(
    input: &str,
    player_override: Option<Player>,
    catalog: &CardCatalog,
) -> Result<(String, BotView), EngineCliError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(EngineCliError::InvalidInput(
            "empty position input (expected --demo, QBP1-, official id, or JSON file)".into(),
        ));
    }
    if trimmed.eq_ignore_ascii_case("demo") {
        let game = Game::demo_showcase();
        let actor = player_override.unwrap_or(game.turn);
        return Ok(("demo-showcase".into(), observe_game(&game, actor)));
    }
    if trimmed.to_ascii_uppercase().starts_with(PUZZLE_CODE_PREFIX) {
        let decoded = decode_puzzle_code_with_catalog(trimmed, catalog)
            .map_err(|e| EngineCliError::InvalidInput(e.to_string()))?;
        let game = create_position_with_catalog(
            &decoded.puzzle.initial,
            decoded.puzzle.rules_version,
            catalog,
        )
        .map_err(|e| EngineCliError::InvalidInput(e.to_string()))?;
        let actor = player_override.unwrap_or(game.turn);
        return Ok((decoded.spec.title, observe_game(&game, actor)));
    }
    if let Some(def) = PuzzleCatalog::embedded().get(trimmed) {
        let game = create_position_with_catalog(&def.initial, def.rules_version, catalog)
            .map_err(|e| EngineCliError::InvalidInput(e.to_string()))?;
        let actor = player_override.unwrap_or(game.turn);
        return Ok((def.id.clone(), observe_game(&game, actor)));
    }

    let (label, content) = if trimmed.starts_with('{') {
        ("inline-json".to_string(), trimmed.to_string())
    } else if trimmed == "-" || Path::new(trimmed).exists() {
        let raw = read_text_source(trimmed)?;
        (trimmed.to_string(), raw)
    } else {
        return Err(EngineCliError::InvalidInput(format!(
            "unrecognized position input '{trimmed}' (not demo, QBP1-, official id, or file)"
        )));
    };
    let body = content.trim();
    if body.to_ascii_uppercase().starts_with(PUZZLE_CODE_PREFIX) {
        let decoded = decode_puzzle_code_with_catalog(body, catalog)
            .map_err(|e| EngineCliError::InvalidInput(e.to_string()))?;
        let game = create_position_with_catalog(
            &decoded.puzzle.initial,
            decoded.puzzle.rules_version,
            catalog,
        )
        .map_err(|e| EngineCliError::InvalidInput(e.to_string()))?;
        let actor = player_override.unwrap_or(game.turn);
        return Ok((decoded.spec.title, observe_game(&game, actor)));
    }

    // 1. Direct BotView JSON (strictest fair-AI payload)
    if let Ok(view) = serde_json::from_str::<BotView>(body) {
        validate_bot_view(&view, catalog)?;
        if let Some(req) = player_override
            && req != view.player
        {
            return Err(EngineCliError::InvalidInput(format!(
                "BotView is fixed to observer {:?}; cannot switch to {:?} without hidden hand",
                view.player, req
            )));
        }
        return Ok((label, view));
    }

    // 2. Replay JSON (Rust serde or FF7QBC classic JSON wire) -> replay to final state, then observe
    if let Ok(replay) =
        serde_json::from_str::<Replay>(body).or_else(|_| Replay::from_classic_json_str(body))
    {
        let game = replay_match_with_catalog(&replay, catalog)
            .map_err(|e| EngineCliError::InvalidInput(e.to_string()))?;
        let actor = player_override.unwrap_or(game.turn);
        return Ok((label, observe_game(&game, actor)));
    }

    // 3. PuzzleDefinition JSON -> stabilize then observe
    if let Ok(def) = PuzzleDefinition::from_json_str(body) {
        let game = create_position_with_catalog(&def.initial, def.rules_version, catalog)
            .map_err(|e| EngineCliError::InvalidInput(e.to_string()))?;
        let actor = player_override.unwrap_or(game.turn);
        return Ok((def.id, observe_game(&game, actor)));
    }

    // 4. WorkshopDraft JSON -> stabilize then observe
    if let Ok(draft) = serde_json::from_str::<WorkshopDraft>(body) {
        let game = draft
            .preview_game_with_catalog(catalog)
            .map_err(|e| EngineCliError::InvalidInput(e.to_string()))?;
        let actor = player_override.unwrap_or(game.turn);
        return Ok((draft.title, observe_game(&game, actor)));
    }

    // 5. Sparse Position JSON -> stabilize then observe
    if let Ok(pos) = serde_json::from_str::<Position>(body) {
        let game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog)
            .map_err(|e| EngineCliError::InvalidInput(e.to_string()))?;
        let actor = player_override.unwrap_or(game.turn);
        return Ok((label, observe_game(&game, actor)));
    }

    Err(EngineCliError::InvalidInput(format!(
        "failed to parse '{label}' as BotView, Position, Replay, PuzzleDefinition, or WorkshopDraft JSON"
    )))
}

pub fn run_solve(
    input: &str,
    max_states: Option<usize>,
    catalog: &CardCatalog,
) -> Result<(SolveOutput, i32), EngineCliError> {
    let budget = max_states.unwrap_or(DEFAULT_PUZZLE_SOLVER_MAX_STATES);
    let (source, def) = load_puzzle_definition(input, catalog)?;
    let raw = verify_puzzle_solvable(&def, catalog, budget)
        .map_err(|e| EngineCliError::InvalidInput(e.to_string()))?;
    let report = WorkshopSolveReport::from_solvability(raw, budget);

    let (status_str, exit_code) = match report.status {
        WorkshopSolveStatus::Solved => ("solved", EXIT_OK),
        WorkshopSolveStatus::Unsolvable => ("unsolvable", EXIT_UNSOLVABLE),
        WorkshopSolveStatus::BudgetExhausted => ("budget_exhausted", EXIT_BUDGET_EXHAUSTED),
    };

    let moves = report
        .winning_moves
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .map(|(idx, mv)| {
            let card_name = catalog
                .get(mv.card_id)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| format!("#{}", mv.card_id));
            SolveMoveJson {
                step: idx + 1,
                hand_index: mv.hand_index,
                card_id: mv.card_id,
                card_name,
                row: mv.row,
                col: mv.col,
                notation: format_puzzle_move_notation(mv),
            }
        })
        .collect();

    Ok((
        SolveOutput {
            mode: "complete-info-puzzle-solve",
            source,
            status: status_str,
            solvable: report.solvable,
            budget_exhausted: report.budget_exhausted,
            max_states: report.max_states,
            explored_states: report.explored_states,
            final_scores: report.final_scores,
            moves,
        },
        exit_code,
    ))
}

pub fn run_legal_moves(
    input: &str,
    player_override: Option<Player>,
    catalog: &CardCatalog,
) -> Result<LegalMovesOutput, EngineCliError> {
    let (source, view) = load_observable_bot_view(input, player_override, catalog)?;
    let game = public_game_from_bot_view(&view);
    let moves = legal_moves_with_catalog(&game, view.player, catalog);
    let can_pass = game.phase == Phase::Playing;
    let items: Vec<LegalMoveJson> = moves
        .into_iter()
        .map(|mv| {
            let card_id = view.own_hand[mv.hand_index];
            let card_name = catalog
                .get(card_id)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| format!("#{card_id}"));
            LegalMoveJson {
                hand_index: mv.hand_index,
                card_id,
                card_name,
                row: mv.row,
                col: mv.col,
                notation: format_move_notation(mv),
            }
        })
        .collect();

    Ok(LegalMovesOutput {
        mode: "observable-legal-moves",
        source,
        player: player_str(view.player),
        can_pass,
        count: items.len(),
        moves: items,
    })
}

pub struct AnalyzeParams {
    pub player: Option<Player>,
    pub difficulty: BotDifficulty,
    pub search_mode: SearchMode,
    pub strategy: BotStrategy,
    pub max_nodes: Option<usize>,
    pub seed: Option<u32>,
    pub top_n: usize,
}

impl Default for AnalyzeParams {
    fn default() -> Self {
        Self {
            player: None,
            difficulty: BotDifficulty::Normal,
            search_mode: SearchMode::Heuristic,
            strategy: BotStrategy::Neutral,
            max_nodes: None,
            seed: None,
            top_n: 5,
        }
    }
}

pub fn run_analyze_on_view(
    source: String,
    view: &BotView,
    params: &AnalyzeParams,
    catalog: &CardCatalog,
) -> AnalyzeOutput {
    let seed = params.seed.unwrap_or_else(|| public_seed_from_view(view));
    let mut opts = BotOptions::new(params.difficulty)
        .with_seed(seed)
        .with_strategy(params.strategy)
        .with_search_mode(params.search_mode);
    if let Some(nodes) = params.max_nodes {
        opts = opts.with_max_nodes(nodes);
    }

    let top_n = params.top_n.clamp(1, 20);
    let top: TopMovesAnalysis = analyze_top_moves(view, catalog, opts, top_n);
    let decision = decide_with_catalog(view, catalog, opts);

    let best_action = top
        .candidates
        .first()
        .map(|c| format_action_notation(c.action))
        .unwrap_or_else(|| format_action_notation(decision.action));
    let best_score = top
        .candidates
        .first()
        .map(|c| c.score)
        .unwrap_or(decision.score);

    let candidates: Vec<AnalyzeCandidateJson> = top
        .candidates
        .iter()
        .enumerate()
        .map(|(idx, cand)| candidate_to_json(idx + 1, cand, catalog))
        .collect();

    let status = if top.stats.budget_reached {
        "budget_reached"
    } else {
        "ok"
    };

    AnalyzeOutput {
        mode: "fair-ai-botview",
        source,
        status,
        player: player_str(view.player),
        difficulty: difficulty_str(params.difficulty),
        search_mode: search_mode_str(params.search_mode),
        strategy: params.strategy.as_str(),
        seed,
        best_action,
        best_score,
        total_evaluated: top.total_evaluated,
        budget_reached: top.stats.budget_reached,
        stats: top.stats,
        candidates,
    }
}

pub fn run_analyze(
    input: &str,
    params: &AnalyzeParams,
    catalog: &CardCatalog,
) -> Result<AnalyzeOutput, EngineCliError> {
    let (source, view) = load_observable_bot_view(input, params.player, catalog)?;
    Ok(run_analyze_on_view(source, &view, params, catalog))
}

fn candidate_to_json(
    rank: usize,
    cand: &CandidateMoveEval,
    catalog: &CardCatalog,
) -> AnalyzeCandidateJson {
    let (hand_index, row, col) = match cand.action {
        BotAction::Play(mv) => (Some(mv.hand_index), Some(mv.row), Some(mv.col)),
        BotAction::Pass => (None, None, None),
    };
    let card_name = cand
        .card_id
        .and_then(|id| catalog.get(id))
        .map(|c| c.name.clone());
    AnalyzeCandidateJson {
        rank,
        action: format_action_notation(cand.action),
        hand_index,
        card_id: cand.card_id,
        card_name,
        row,
        col,
        score: cand.score,
        score_cp: cand.score_cp,
        own_score_delta: cand.own_score_delta,
        opp_score_delta: cand.opp_score_delta,
        row_deltas: cand.row_deltas,
        tags: cand.tags.iter().map(|t| t.as_str()).collect(),
        reason: cand.reason.clone(),
    }
}

pub fn format_solve_human(out: &SolveOutput) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        "Mode: {} | Source: {}\nStatus: {} (explored {}/{} states)\n",
        out.mode, out.source, out.status, out.explored_states, out.max_states
    ));
    if let Some([p1, p2]) = out.final_scores {
        s.push_str(&format!("Final Score: P1 {p1} vs P2 {p2}\n"));
    }
    if out.moves.is_empty() {
        if out.solvable {
            s.push_str("Solution: (0 moves — P1 already leads)\n");
        } else if out.budget_exhausted {
            s.push_str("Solution: none (search budget exhausted; try increasing --max-states)\n");
        } else {
            s.push_str("Solution: none (proved unsolvable within full reachable space)\n");
        }
    } else {
        s.push_str("Solution:\n");
        for mv in &out.moves {
            s.push_str(&format!(
                "  {}. {}  #{} {}\n",
                mv.step, mv.notation, mv.card_id, mv.card_name
            ));
        }
    }
    s
}

pub fn format_legal_moves_human(out: &LegalMovesOutput) -> String {
    let mut s = format!(
        "Mode: {} | Source: {} | Player: {} | Moves: {} (pass: {})\n",
        out.mode,
        out.source,
        out.player,
        out.count,
        if out.can_pass { "yes" } else { "no" }
    );
    for mv in &out.moves {
        s.push_str(&format!(
            "  {}  #{} {}\n",
            mv.notation, mv.card_id, mv.card_name
        ));
    }
    if out.can_pass {
        s.push_str("  pass\n");
    }
    s
}

pub fn format_analyze_human(out: &AnalyzeOutput) -> String {
    let mut s = format!(
        "Mode: {} | Source: {} | Player: {} | Engine: {}/{} (strategy: {})\n",
        out.mode, out.source, out.player, out.difficulty, out.search_mode, out.strategy
    );
    s.push_str(&format!(
        "Status: {} | Best: {} ({:+.2}) | Nodes: {}/{} | Candidates: {}\n",
        out.status,
        out.best_action,
        out.best_score,
        out.stats.nodes,
        out.stats.max_nodes,
        out.total_evaluated
    ));
    for cand in &out.candidates {
        let name = cand.card_name.as_deref().unwrap_or("PASS");
        let tags = if cand.tags.is_empty() {
            String::new()
        } else {
            format!(" [{}]", cand.tags.join(","))
        };
        s.push_str(&format!(
            "  #{:<2} {:<11} {:+.2} (cp {:+})  delta {:+}/{:+}  {}{}\n",
            cand.rank,
            cand.action,
            cand.score,
            cand.score_cp,
            cand.own_score_delta,
            cand.opp_score_delta,
            name,
            tags
        ));
    }
    s
}
