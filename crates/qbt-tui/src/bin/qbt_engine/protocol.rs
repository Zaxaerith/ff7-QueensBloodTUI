// SPDX-License-Identifier: GPL-3.0-only
//! Lightweight UCI-inspired line protocol (`QBI` v1 — Queen's Blood Interface) over stdin/stdout.
//!
//! Explicitly separates:
//! - **Fair AI decision/analysis** (`go ...`): ALWAYS runs strictly through `&BotView` (zero
//!   access to opponent hidden hand, deck order, or match seed).
//! - **Complete-info puzzle solving** (`go solve [maxstates N]`): ONLY runs on complete-info
//!   fixed-hand-solo puzzles loaded via `position qbp1|official|puzzle`.

use crate::qbt_engine::engine::{
    AnalyzeParams, EngineCliError, format_action_notation, format_move_notation,
    format_puzzle_move_notation, load_puzzle_definition, parse_action_notation, parse_difficulty,
    parse_player, parse_search_mode, parse_strategy, player_str, public_game_from_bot_view,
    run_analyze_on_view, validate_bot_view,
};
use qbt_ai::{BotAction, BotDifficulty, BotStrategy, SearchMode};
use qbt_core::{
    BotView, CardCatalog, DEFAULT_PUZZLE_SOLVER_MAX_STATES, Game, Phase, Player, Position,
    PuzzleDefinition, RulesVersion, WorkshopSolveReport, WorkshopSolveStatus,
    create_position_with_catalog, legal_moves_with_catalog, observe_game, pass_with_catalog,
    play_with_catalog, verify_puzzle_solvable,
};
use std::io::{BufRead, Write};

pub const QBI_PROTOCOL_VERSION: &str = "qbi-1";
pub const MAX_SOLVER_STATES_OPTION: usize = 200_000;

#[derive(Debug, Clone)]
enum LoadedContext {
    /// Strict observable-only view (fair AI `go` and `legalmoves` only; `go solve` forbidden).
    ObservableOnly { source: String, view: BotView },
    /// Complete-info fixed-hand-solo puzzle (supports both `go solve` and fair-AI `go` via `BotView`).
    CompleteInfoPuzzle {
        source: String,
        definition: Box<PuzzleDefinition>,
        view: BotView,
    },
}

impl LoadedContext {
    fn source(&self) -> &str {
        match self {
            Self::ObservableOnly { source, .. } | Self::CompleteInfoPuzzle { source, .. } => source,
        }
    }

    fn bot_view(&self) -> &BotView {
        match self {
            Self::ObservableOnly { view, .. } | Self::CompleteInfoPuzzle { view, .. } => view,
        }
    }
}

#[derive(Debug, Clone)]
pub struct QbiOptions {
    pub difficulty: BotDifficulty,
    pub search_mode: SearchMode,
    pub strategy: BotStrategy,
    pub max_nodes: Option<usize>,
    pub multipv: usize,
    pub solver_max_states: usize,
}

impl Default for QbiOptions {
    fn default() -> Self {
        Self {
            difficulty: BotDifficulty::Normal,
            search_mode: SearchMode::Heuristic,
            strategy: BotStrategy::Neutral,
            max_nodes: None,
            multipv: 5,
            solver_max_states: DEFAULT_PUZZLE_SOLVER_MAX_STATES,
        }
    }
}

/// Result of handling a single QBI line command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QbiResponse {
    pub lines: Vec<String>,
    pub should_quit: bool,
}

impl QbiResponse {
    fn lines(lines: Vec<String>) -> Self {
        Self {
            lines,
            should_quit: false,
        }
    }

    fn single(line: impl Into<String>) -> Self {
        Self {
            lines: vec![line.into()],
            should_quit: false,
        }
    }

    fn quit() -> Self {
        Self {
            lines: Vec::new(),
            should_quit: true,
        }
    }
}

pub struct QbiSession<'a> {
    catalog: &'a CardCatalog,
    options: QbiOptions,
    context: Option<LoadedContext>,
}

impl<'a> QbiSession<'a> {
    pub fn new(catalog: &'a CardCatalog) -> Self {
        Self {
            catalog,
            options: QbiOptions::default(),
            context: None,
        }
    }

    pub fn run_stdio<R: BufRead, W: Write>(
        &mut self,
        reader: R,
        mut writer: W,
    ) -> std::io::Result<()> {
        for line_res in reader.lines() {
            let line = line_res?;
            let resp = self.handle_line(&line);
            for out in &resp.lines {
                writeln!(writer, "{out}")?;
            }
            writer.flush()?;
            if resp.should_quit {
                break;
            }
        }
        Ok(())
    }

    pub fn handle_line(&mut self, raw: &str) -> QbiResponse {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return QbiResponse::lines(Vec::new());
        }

        let (cmd, rest) = split_first_word(trimmed);
        match cmd.to_ascii_lowercase().as_str() {
            "qbi" => QbiResponse::lines(vec![
                format!("id name qbt-engine {}", env!("CARGO_PKG_VERSION")),
                "id author Zaxaerith".into(),
                format!("id protocol {QBI_PROTOCOL_VERSION}"),
                "option name Difficulty type combo default normal var easy var normal var hard"
                    .into(),
                "option name SearchMode type combo default heuristic var heuristic var is-mcts"
                    .into(),
                "option name Strategy type string default neutral".into(),
                "option name MaxNodes type spin default 256 min 1 max 512".into(),
                "option name MultiPV type spin default 5 min 1 max 20".into(),
                format!(
                    "option name SolverMaxStates type spin default {} min 0 max {}",
                    DEFAULT_PUZZLE_SOLVER_MAX_STATES, MAX_SOLVER_STATES_OPTION
                ),
                "qbiok".into(),
            ]),
            "isready" => QbiResponse::single("readyok"),
            "setoption" => self.handle_setoption(rest),
            "position" => self.handle_position(rest),
            "legalmoves" | "legal-moves" => self.handle_legal_moves(),
            "go" => self.handle_go(rest),
            "stop" => QbiResponse::single("info string search idle"),
            "quit" | "exit" => QbiResponse::quit(),
            other => QbiResponse::single(format!("error unknown_command {other}")),
        }
    }

    fn handle_setoption(&mut self, rest: &str) -> QbiResponse {
        let tokens: Vec<&str> = rest.split_whitespace().collect();
        let Some(name_pos) = tokens.iter().position(|t| t.eq_ignore_ascii_case("name")) else {
            return QbiResponse::single(
                "error invalid_input expected 'setoption name <NAME> value <VALUE>'",
            );
        };
        let Some(val_pos) = tokens.iter().position(|t| t.eq_ignore_ascii_case("value")) else {
            return QbiResponse::single(
                "error invalid_input expected 'setoption name <NAME> value <VALUE>'",
            );
        };
        if val_pos <= name_pos + 1 || val_pos + 1 >= tokens.len() {
            return QbiResponse::single(
                "error invalid_input missing option name or value in setoption",
            );
        }
        let name = tokens[name_pos + 1..val_pos].join(" ");
        let value = tokens[val_pos + 1..].join(" ");

        match name.to_ascii_lowercase().as_str() {
            "difficulty" => match parse_difficulty(&value) {
                Ok(d) => {
                    self.options.difficulty = d;
                    QbiResponse::single(format!("info string option Difficulty set to {value}"))
                }
                Err(e) => QbiResponse::single(format!("error invalid_input {e}")),
            },
            "searchmode" | "search_mode" | "mode" => match parse_search_mode(&value) {
                Ok(m) => {
                    self.options.search_mode = m;
                    QbiResponse::single(format!("info string option SearchMode set to {value}"))
                }
                Err(e) => QbiResponse::single(format!("error invalid_input {e}")),
            },
            "strategy" => match parse_strategy(&value) {
                Ok(s) => {
                    self.options.strategy = s;
                    QbiResponse::single(format!(
                        "info string option Strategy set to {}",
                        s.as_str()
                    ))
                }
                Err(e) => QbiResponse::single(format!("error invalid_input {e}")),
            },
            "maxnodes" | "max_nodes" | "nodes" => match value.parse::<usize>() {
                Ok(n) if (1..=512).contains(&n) => {
                    self.options.max_nodes = Some(n);
                    QbiResponse::single(format!("info string option MaxNodes set to {n}"))
                }
                _ => QbiResponse::single(
                    "error invalid_input MaxNodes must be an integer in 1..=512",
                ),
            },
            "multipv" | "multi_pv" => match value.parse::<usize>() {
                Ok(n) if (1..=20).contains(&n) => {
                    self.options.multipv = n;
                    QbiResponse::single(format!("info string option MultiPV set to {n}"))
                }
                _ => {
                    QbiResponse::single("error invalid_input MultiPV must be an integer in 1..=20")
                }
            },
            "solvermaxstates" | "solver_max_states" | "maxstates" => match value.parse::<usize>() {
                Ok(n) if n <= MAX_SOLVER_STATES_OPTION => {
                    self.options.solver_max_states = n;
                    QbiResponse::single(format!("info string option SolverMaxStates set to {n}"))
                }
                _ => QbiResponse::single(format!(
                    "error invalid_input SolverMaxStates must be an integer in 0..={MAX_SOLVER_STATES_OPTION}"
                )),
            },
            other => QbiResponse::single(format!("error invalid_input unknown option '{other}'")),
        }
    }

    fn handle_position(&mut self, rest: &str) -> QbiResponse {
        let (kind, payload) = split_first_word(rest);
        match kind.to_ascii_lowercase().as_str() {
            "clear" => {
                self.context = None;
                QbiResponse::single("info string position cleared")
            }
            "demo" => {
                let mut game = Game::demo_showcase();
                let (player_override, moves_list) = match parse_player_and_moves(payload) {
                    Ok(v) => v,
                    Err(e) => return QbiResponse::single(format!("error invalid_input {e}")),
                };
                if let Err(e) = apply_moves_to_game(&mut game, &moves_list, self.catalog) {
                    return QbiResponse::single(format!("error invalid_input {e}"));
                }
                let actor = player_override.unwrap_or(game.turn);
                let view = observe_game(&game, actor);
                self.context = Some(LoadedContext::ObservableOnly {
                    source: "demo-showcase".into(),
                    view,
                });
                QbiResponse::single(format!(
                    "info string position loaded mode=fair-ai-botview source=demo-showcase player={}",
                    player_str(actor)
                ))
            }
            "botview" => {
                let json = payload.trim();
                if json.is_empty() {
                    return QbiResponse::single(
                        "error invalid_input expected JSON payload after 'position botview'",
                    );
                }
                match serde_json::from_str::<BotView>(json) {
                    Ok(view) => {
                        if let Err(e) = validate_bot_view(&view, self.catalog) {
                            return QbiResponse::single(format!("error invalid_input {e}"));
                        }
                        let p = player_str(view.player);
                        self.context = Some(LoadedContext::ObservableOnly {
                            source: "qbi-botview".into(),
                            view,
                        });
                        QbiResponse::single(format!(
                            "info string position loaded mode=fair-ai-botview source=qbi-botview player={p}"
                        ))
                    }
                    Err(e) => QbiResponse::single(format!(
                        "error invalid_input invalid BotView JSON: {e}"
                    )),
                }
            }
            "json" => {
                let (json_str, tail) = split_json_prefix(payload);
                if json_str.is_empty() {
                    return QbiResponse::single(
                        "error invalid_input expected Position JSON object after 'position json'",
                    );
                }
                let pos: Position = match serde_json::from_str(json_str) {
                    Ok(p) => p,
                    Err(e) => {
                        return QbiResponse::single(format!(
                            "error invalid_input invalid Position JSON: {e}"
                        ));
                    }
                };
                let mut game = match create_position_with_catalog(
                    &pos,
                    RulesVersion::TurnDrawV1,
                    self.catalog,
                ) {
                    Ok(g) => g,
                    Err(e) => return QbiResponse::single(format!("error invalid_input {e}")),
                };
                let (player_override, moves_list) = match parse_player_and_moves(tail) {
                    Ok(v) => v,
                    Err(e) => return QbiResponse::single(format!("error invalid_input {e}")),
                };
                if let Err(e) = apply_moves_to_game(&mut game, &moves_list, self.catalog) {
                    return QbiResponse::single(format!("error invalid_input {e}"));
                }
                let actor = player_override.unwrap_or(game.turn);
                let view = observe_game(&game, actor);
                self.context = Some(LoadedContext::ObservableOnly {
                    source: "qbi-position".into(),
                    view,
                });
                QbiResponse::single(format!(
                    "info string position loaded mode=fair-ai-botview source=qbi-position player={}",
                    player_str(actor)
                ))
            }
            "qbp1" | "official" | "puzzle" => {
                let arg = payload.trim();
                if arg.is_empty() {
                    return QbiResponse::single(format!(
                        "error invalid_input missing payload after 'position {kind}'"
                    ));
                }
                match load_puzzle_definition(arg, self.catalog) {
                    Ok((source, def)) => {
                        let game = match create_position_with_catalog(
                            &def.initial,
                            def.rules_version,
                            self.catalog,
                        ) {
                            Ok(g) => g,
                            Err(e) => {
                                return QbiResponse::single(format!("error invalid_input {e}"));
                            }
                        };
                        let view = observe_game(&game, Player::P1);
                        self.context = Some(LoadedContext::CompleteInfoPuzzle {
                            source: source.clone(),
                            definition: Box::new(def),
                            view,
                        });
                        QbiResponse::single(format!(
                            "info string position loaded mode=complete-info-puzzle source={source} player=p1"
                        ))
                    }
                    Err(e) => QbiResponse::single(format!("error invalid_input {e}")),
                }
            }
            other => QbiResponse::single(format!(
                "error invalid_input unknown position source '{other}' (expected demo | botview | json | qbp1 | official | puzzle | clear)"
            )),
        }
    }

    fn handle_legal_moves(&self) -> QbiResponse {
        let Some(ref ctx) = self.context else {
            return QbiResponse::single(
                "error no_position load a position first with 'position ...'",
            );
        };
        let view = ctx.bot_view();
        let game = public_game_from_bot_view(view);
        let moves = legal_moves_with_catalog(&game, view.player, self.catalog);
        let mut out = Vec::with_capacity(moves.len() + 2);
        for mv in &moves {
            let cid = view.own_hand[mv.hand_index];
            let name = self
                .catalog
                .get(cid)
                .map(|c| c.name.as_str())
                .unwrap_or("Unknown");
            out.push(format!(
                "legalmove {} card {} name {}",
                format_move_notation(*mv),
                cid,
                name
            ));
        }
        if game.phase == Phase::Playing {
            out.push("legalmove pass".into());
        }
        out.push(format!(
            "legalmovesok player {} count {}",
            player_str(view.player),
            moves.len()
        ));
        QbiResponse::lines(out)
    }

    fn handle_go(&self, rest: &str) -> QbiResponse {
        let Some(ref ctx) = self.context else {
            return QbiResponse::single(
                "error no_position load a position first with 'position ...'",
            );
        };

        let tokens: Vec<&str> = rest.split_whitespace().collect();
        if tokens
            .first()
            .is_some_and(|t| t.eq_ignore_ascii_case("solve"))
        {
            return self.handle_go_solve(ctx, &tokens[1..]);
        }

        let mut params = AnalyzeParams {
            player: Some(ctx.bot_view().player),
            difficulty: self.options.difficulty,
            search_mode: self.options.search_mode,
            strategy: self.options.strategy,
            max_nodes: self.options.max_nodes,
            seed: None,
            top_n: self.options.multipv,
        };

        let mut i = 0;
        while i < tokens.len() {
            match tokens[i].to_ascii_lowercase().as_str() {
                "analyze" => {
                    i += 1;
                }
                "nodes" | "maxnodes" => {
                    let Some(val) = tokens.get(i + 1) else {
                        return QbiResponse::single(
                            "error invalid_input missing value after nodes",
                        );
                    };
                    match val.parse::<usize>() {
                        Ok(n) if n >= 1 => params.max_nodes = Some(n),
                        _ => {
                            return QbiResponse::single(
                                "error invalid_input nodes must be a positive integer",
                            );
                        }
                    }
                    i += 2;
                }
                "multipv" => {
                    let Some(val) = tokens.get(i + 1) else {
                        return QbiResponse::single(
                            "error invalid_input missing value after multipv",
                        );
                    };
                    match val.parse::<usize>() {
                        Ok(n) if (1..=20).contains(&n) => params.top_n = n,
                        _ => {
                            return QbiResponse::single(
                                "error invalid_input multipv must be in 1..=20",
                            );
                        }
                    }
                    i += 2;
                }
                "difficulty" => {
                    let Some(val) = tokens.get(i + 1) else {
                        return QbiResponse::single(
                            "error invalid_input missing value after difficulty",
                        );
                    };
                    match parse_difficulty(val) {
                        Ok(d) => params.difficulty = d,
                        Err(e) => return QbiResponse::single(format!("error invalid_input {e}")),
                    }
                    i += 2;
                }
                "mode" => {
                    let Some(val) = tokens.get(i + 1) else {
                        return QbiResponse::single("error invalid_input missing value after mode");
                    };
                    match parse_search_mode(val) {
                        Ok(m) => params.search_mode = m,
                        Err(e) => return QbiResponse::single(format!("error invalid_input {e}")),
                    }
                    i += 2;
                }
                "strategy" => {
                    let Some(val) = tokens.get(i + 1) else {
                        return QbiResponse::single(
                            "error invalid_input missing value after strategy",
                        );
                    };
                    match parse_strategy(val) {
                        Ok(s) => params.strategy = s,
                        Err(e) => return QbiResponse::single(format!("error invalid_input {e}")),
                    }
                    i += 2;
                }
                "seed" => {
                    let Some(val) = tokens.get(i + 1) else {
                        return QbiResponse::single("error invalid_input missing value after seed");
                    };
                    match val.parse::<u32>() {
                        Ok(s) => params.seed = Some(s),
                        Err(_) => {
                            return QbiResponse::single(
                                "error invalid_input seed must be a u32 integer",
                            );
                        }
                    }
                    i += 2;
                }
                other => {
                    return QbiResponse::single(format!(
                        "error invalid_input unknown go parameter '{other}'"
                    ));
                }
            }
        }

        let report = run_analyze_on_view(
            ctx.source().to_string(),
            ctx.bot_view(),
            &params,
            self.catalog,
        );
        let mut lines = Vec::with_capacity(report.candidates.len() + 2);
        lines.push(format!(
            "info mode {} player {} difficulty {} search {} strategy {} nodes {} maxnodes {} budget_reached {}",
            report.mode,
            report.player,
            report.difficulty,
            report.search_mode,
            report.strategy,
            report.stats.nodes,
            report.stats.max_nodes,
            report.budget_reached
        ));
        for cand in &report.candidates {
            let cid_part = cand
                .card_id
                .map(|id| format!(" card {id}"))
                .unwrap_or_default();
            let tags_part = if cand.tags.is_empty() {
                String::new()
            } else {
                format!(" tags {}", cand.tags.join(","))
            };
            lines.push(format!(
                "info pv {} score cp {} delta {:+}/{:+} move {}{}{}",
                cand.rank,
                cand.score_cp,
                cand.own_score_delta,
                cand.opp_score_delta,
                cand.action,
                cid_part,
                tags_part
            ));
        }
        let best_cp = report
            .candidates
            .first()
            .map(|c| c.score_cp)
            .unwrap_or((report.best_score * 100.0).round() as i32);
        lines.push(format!(
            "bestmove {} score cp {best_cp}",
            report.best_action
        ));
        QbiResponse::lines(lines)
    }

    fn handle_go_solve(&self, ctx: &LoadedContext, args: &[&str]) -> QbiResponse {
        let LoadedContext::CompleteInfoPuzzle { definition, .. } = ctx else {
            return QbiResponse::single(
                "error mode_mismatch complete-info puzzle required for 'go solve' (use 'position qbp1|official|puzzle' or run fair AI via 'go')",
            );
        };

        let mut max_states = self.options.solver_max_states;
        let mut i = 0;
        while i < args.len() {
            match args[i].to_ascii_lowercase().as_str() {
                "maxstates" | "max_states" | "states" => {
                    let Some(val) = args.get(i + 1) else {
                        return QbiResponse::single(
                            "error invalid_input missing value after maxstates",
                        );
                    };
                    match val.parse::<usize>() {
                        Ok(n) if n <= MAX_SOLVER_STATES_OPTION => max_states = n,
                        _ => {
                            return QbiResponse::single(format!(
                                "error invalid_input maxstates must be in 0..={MAX_SOLVER_STATES_OPTION}"
                            ));
                        }
                    }
                    i += 2;
                }
                other => {
                    return QbiResponse::single(format!(
                        "error invalid_input unknown 'go solve' parameter '{other}'"
                    ));
                }
            }
        }

        let raw = match verify_puzzle_solvable(definition, self.catalog, max_states) {
            Ok(r) => r,
            Err(e) => return QbiResponse::single(format!("error invalid_input {e}")),
        };
        let report = WorkshopSolveReport::from_solvability(raw, max_states);

        let status = match report.status {
            WorkshopSolveStatus::Solved => "solved",
            WorkshopSolveStatus::Unsolvable => "unsolvable",
            WorkshopSolveStatus::BudgetExhausted => "budget_exhausted",
        };
        let scores_part = report
            .final_scores
            .map(|[a, b]| format!(" final_scores {a} {b}"))
            .unwrap_or_default();
        let info = format!(
            "info mode complete-info-puzzle-solve status {status} explored {} maxstates {}{scores_part}",
            report.explored_states, report.max_states
        );
        let sol = match report.status {
            WorkshopSolveStatus::Solved => {
                let moves: Vec<String> = report
                    .winning_moves
                    .unwrap_or_default()
                    .into_iter()
                    .map(format_puzzle_move_notation)
                    .collect();
                if moves.is_empty() {
                    "solution empty".into()
                } else {
                    format!("solution {}", moves.join(" "))
                }
            }
            WorkshopSolveStatus::Unsolvable => "solution none reason unsolvable".into(),
            WorkshopSolveStatus::BudgetExhausted => "solution none reason budget_exhausted".into(),
        };
        QbiResponse::lines(vec![info, sol])
    }
}

fn split_first_word(s: &str) -> (&str, &str) {
    let trimmed = s.trim();
    match trimmed.find(char::is_whitespace) {
        Some(idx) => (&trimmed[..idx], trimmed[idx..].trim_start()),
        None => (trimmed, ""),
    }
}

/// Extract a balanced leading `{ ... }` JSON object prefix and return `(json_slice, remaining_tail)`.
fn split_json_prefix(input: &str) -> (&str, &str) {
    let s = input.trim_start();
    if !s.starts_with('{') {
        return ("", s);
    }
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (idx, ch) in s.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    let end = idx + ch.len_utf8();
                    return (&s[..end], s[end..].trim_start());
                }
            }
            _ => {}
        }
    }
    (s, "")
}

fn parse_player_and_moves(rest: &str) -> Result<(Option<Player>, Vec<BotAction>), EngineCliError> {
    let tokens: Vec<&str> = rest.split_whitespace().collect();
    let mut player_override = None;
    let mut moves = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i].to_ascii_lowercase().as_str() {
            "player" => {
                let Some(val) = tokens.get(i + 1) else {
                    return Err(EngineCliError::InvalidInput(
                        "missing value after 'player'".into(),
                    ));
                };
                player_override = Some(parse_player(val)?);
                i += 2;
            }
            "moves" => {
                for tok in &tokens[i + 1..] {
                    moves.push(parse_action_notation(tok)?);
                }
                break;
            }
            other => {
                return Err(EngineCliError::InvalidInput(format!(
                    "unexpected token '{other}' in position command"
                )));
            }
        }
    }
    Ok((player_override, moves))
}

fn apply_moves_to_game(
    game: &mut Game,
    moves: &[BotAction],
    catalog: &CardCatalog,
) -> Result<(), EngineCliError> {
    for &act in moves {
        let turn = game.turn;
        match act {
            BotAction::Pass => pass_with_catalog(game, turn, catalog)
                .map_err(|e| EngineCliError::InvalidInput(format!("illegal pass: {e}")))?,
            BotAction::Play(mv) => {
                play_with_catalog(game, turn, mv.hand_index, mv.row, mv.col, catalog).map_err(
                    |e| {
                        EngineCliError::InvalidInput(format!(
                            "illegal move {}: {e}",
                            format_action_notation(act)
                        ))
                    },
                )?
            }
        }
    }
    Ok(())
}
