// SPDX-License-Identifier: GPL-3.0-only
//! Standalone lightweight CLI engine tool (`qbt-engine`) & minimal QBI stdin/stdout protocol.
//!
//! Subcommands:
//! - `solve <INPUT>`       Complete-info DFS puzzle solver (QBP1-, official cc-*, or JSON file)
//! - `analyze <INPUT>`     Fair BotView Multi-PV candidate analyzer (`--demo`, BotView/Position/Replay/QBP1-)
//! - `legal-moves <INPUT>` Enumerate legal placements from strictly observable position state
//! - `qbi`                 Enter interactive UCI-like stdin/stdout line protocol mode

mod qbt_engine;

use qbt_core::CardCatalog;
use qbt_engine::engine::{
    AnalyzeParams, EXIT_INVALID_INPUT, EXIT_OK, EngineCliError, ErrorOutput, format_analyze_human,
    format_legal_moves_human, format_solve_human, parse_difficulty, parse_player,
    parse_search_mode, parse_strategy, run_analyze, run_legal_moves, run_solve,
};
use qbt_engine::protocol::QbiSession;
use std::env;
use std::io;
use std::process;

fn print_version() {
    println!(
        "qbt-engine {} (Queen's Blood TUI lightweight CLI & QBI engine)\n\
         License GPL-3.0-only <https://gnu.org/licenses/gpl-3.0.html>.",
        env!("CARGO_PKG_VERSION")
    );
}

fn print_help() {
    println!(
        "qbt-engine {} - Lightweight Queen's Blood CLI solver, fair analyzer, and QBI protocol\n\n\
         USAGE:\n\
         \tqbt-engine solve <QBP1- | OFFICIAL_ID | FILE | -> [--max-states N] [--json]\n\
         \tqbt-engine analyze <FILE | QBP1- | OFFICIAL_ID | -> | --demo [OPTIONS]\n\
         \tqbt-engine legal-moves <FILE | QBP1- | OFFICIAL_ID | -> | --demo [--player p1|p2] [--json]\n\
         \tqbt-engine qbi\n\n\
         ANALYZE OPTIONS:\n\
         \t--demo                  Use built-in 8-card demo showcase position\n\
         \t--player <p1|p2>        Active observer side (omitted = side to move)\n\
         \t--difficulty <D>        easy | normal | hard (default: normal)\n\
         \t--mode <M>              heuristic | mcts (default: heuristic)\n\
         \t--strategy <ID>         neutral | queen | <npc_id> (default: neutral)\n\
         \t--top <N>               Number of Multi-PV candidates 1..=20 (default: 5)\n\
         \t--max-nodes <N>         Search node budget 1..=512\n\
         \t--seed <U32>            Explicit deterministic seed override\n\
         \t--json                  Output structured JSON\n\n\
         EXIT CODES:\n\
         \t0  Success / puzzle solved\n\
         \t2  Invalid CLI usage or malformed input\n\
         \t3  Puzzle proved unsolvable\n\
         \t4  Puzzle solver search budget exhausted\n\n\
         FAIRNESS:\n\
         \t`analyze` and QBI `go` ALWAYS operate strictly on `BotView` (no hidden enemy hand access).\n\
         \t`solve` and QBI `go solve` are complete-information fixed-hand-solo puzzle solvers.",
        env!("CARGO_PKG_VERSION")
    );
}

fn emit_error(err: &EngineCliError, json: bool) -> i32 {
    if json {
        let payload = ErrorOutput {
            status: "invalid_input",
            error: err.to_string(),
        };
        if let Ok(text) = serde_json::to_string_pretty(&payload) {
            println!("{text}");
        } else {
            eprintln!("{err}");
        }
    } else {
        eprintln!("Error: {err}");
    }
    EXIT_INVALID_INPUT
}

fn cmd_solve(args: &[String], catalog: &CardCatalog) -> i32 {
    let mut input: Option<String> = None;
    let mut max_states: Option<usize> = None;
    let mut json = false;

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--json" {
            json = true;
            i += 1;
        } else if arg == "--max-states" {
            let Some(val) = args.get(i + 1) else {
                return emit_error(
                    &EngineCliError::InvalidInput("missing value after --max-states".into()),
                    json,
                );
            };
            match val.parse::<usize>() {
                Ok(n) => max_states = Some(n),
                Err(_) => {
                    return emit_error(
                        &EngineCliError::InvalidInput(format!("invalid --max-states '{val}'")),
                        json,
                    );
                }
            }
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--max-states=") {
            match val.parse::<usize>() {
                Ok(n) => max_states = Some(n),
                Err(_) => {
                    return emit_error(
                        &EngineCliError::InvalidInput(format!("invalid --max-states '{val}'")),
                        json,
                    );
                }
            }
            i += 1;
        } else if arg == "-h" || arg == "--help" {
            print_help();
            return EXIT_OK;
        } else if arg.starts_with("--") {
            return emit_error(
                &EngineCliError::InvalidInput(format!("unknown solve option '{arg}'")),
                json,
            );
        } else if input.is_none() {
            input = Some(arg.clone());
            i += 1;
        } else {
            return emit_error(
                &EngineCliError::InvalidInput(format!("unexpected extra argument '{arg}'")),
                json,
            );
        }
    }

    let Some(target) = input else {
        return emit_error(
            &EngineCliError::InvalidInput(
                "missing puzzle input (provide QBP1- code, official id, or JSON file)".into(),
            ),
            json,
        );
    };

    match run_solve(&target, max_states, catalog) {
        Ok((out, code)) => {
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&out).expect("serialize SolveOutput")
                );
            } else {
                print!("{}", format_solve_human(&out));
            }
            code
        }
        Err(err) => emit_error(&err, json),
    }
}

fn cmd_legal_moves(args: &[String], catalog: &CardCatalog) -> i32 {
    let mut input: Option<String> = None;
    let mut player = None;
    let mut json = false;

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--json" {
            json = true;
            i += 1;
        } else if arg == "--demo" {
            input = Some("demo".into());
            i += 1;
        } else if arg == "--player" {
            let Some(val) = args.get(i + 1) else {
                return emit_error(
                    &EngineCliError::InvalidInput("missing value after --player".into()),
                    json,
                );
            };
            match parse_player(val) {
                Ok(p) => player = Some(p),
                Err(err) => return emit_error(&err, json),
            }
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--player=") {
            match parse_player(val) {
                Ok(p) => player = Some(p),
                Err(err) => return emit_error(&err, json),
            }
            i += 1;
        } else if arg == "-h" || arg == "--help" {
            print_help();
            return EXIT_OK;
        } else if arg.starts_with("--") {
            return emit_error(
                &EngineCliError::InvalidInput(format!("unknown legal-moves option '{arg}'")),
                json,
            );
        } else if input.is_none() {
            input = Some(arg.clone());
            i += 1;
        } else {
            return emit_error(
                &EngineCliError::InvalidInput(format!("unexpected extra argument '{arg}'")),
                json,
            );
        }
    }

    let Some(target) = input else {
        return emit_error(
            &EngineCliError::InvalidInput(
                "missing position input (use --demo, QBP1- code, official id, or JSON file)".into(),
            ),
            json,
        );
    };

    match run_legal_moves(&target, player, catalog) {
        Ok(out) => {
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&out).expect("serialize LegalMovesOutput")
                );
            } else {
                print!("{}", format_legal_moves_human(&out));
            }
            EXIT_OK
        }
        Err(err) => emit_error(&err, json),
    }
}

fn cmd_analyze(args: &[String], catalog: &CardCatalog) -> i32 {
    let mut input: Option<String> = None;
    let mut params = AnalyzeParams::default();
    let mut json = false;

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--json" {
            json = true;
            i += 1;
        } else if arg == "--demo" {
            input = Some("demo".into());
            i += 1;
        } else if arg == "--player" {
            let Some(val) = args.get(i + 1) else {
                return emit_error(
                    &EngineCliError::InvalidInput("missing value after --player".into()),
                    json,
                );
            };
            match parse_player(val) {
                Ok(p) => params.player = Some(p),
                Err(err) => return emit_error(&err, json),
            }
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--player=") {
            match parse_player(val) {
                Ok(p) => params.player = Some(p),
                Err(err) => return emit_error(&err, json),
            }
            i += 1;
        } else if arg == "--difficulty" {
            let Some(val) = args.get(i + 1) else {
                return emit_error(
                    &EngineCliError::InvalidInput("missing value after --difficulty".into()),
                    json,
                );
            };
            match parse_difficulty(val) {
                Ok(d) => params.difficulty = d,
                Err(err) => return emit_error(&err, json),
            }
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--difficulty=") {
            match parse_difficulty(val) {
                Ok(d) => params.difficulty = d,
                Err(err) => return emit_error(&err, json),
            }
            i += 1;
        } else if arg == "--mode" {
            let Some(val) = args.get(i + 1) else {
                return emit_error(
                    &EngineCliError::InvalidInput("missing value after --mode".into()),
                    json,
                );
            };
            match parse_search_mode(val) {
                Ok(m) => params.search_mode = m,
                Err(err) => return emit_error(&err, json),
            }
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--mode=") {
            match parse_search_mode(val) {
                Ok(m) => params.search_mode = m,
                Err(err) => return emit_error(&err, json),
            }
            i += 1;
        } else if arg == "--strategy" {
            let Some(val) = args.get(i + 1) else {
                return emit_error(
                    &EngineCliError::InvalidInput("missing value after --strategy".into()),
                    json,
                );
            };
            match parse_strategy(val) {
                Ok(s) => params.strategy = s,
                Err(err) => return emit_error(&err, json),
            }
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--strategy=") {
            match parse_strategy(val) {
                Ok(s) => params.strategy = s,
                Err(err) => return emit_error(&err, json),
            }
            i += 1;
        } else if arg == "--top" {
            let Some(val) = args.get(i + 1) else {
                return emit_error(
                    &EngineCliError::InvalidInput("missing value after --top".into()),
                    json,
                );
            };
            match val.parse::<usize>() {
                Ok(n) if (1..=20).contains(&n) => params.top_n = n,
                _ => {
                    return emit_error(
                        &EngineCliError::InvalidInput(format!("invalid --top '{val}' (1..=20)")),
                        json,
                    );
                }
            }
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--top=") {
            match val.parse::<usize>() {
                Ok(n) if (1..=20).contains(&n) => params.top_n = n,
                _ => {
                    return emit_error(
                        &EngineCliError::InvalidInput(format!("invalid --top '{val}' (1..=20)")),
                        json,
                    );
                }
            }
            i += 1;
        } else if arg == "--max-nodes" {
            let Some(val) = args.get(i + 1) else {
                return emit_error(
                    &EngineCliError::InvalidInput("missing value after --max-nodes".into()),
                    json,
                );
            };
            match val.parse::<usize>() {
                Ok(n) if n >= 1 => params.max_nodes = Some(n),
                _ => {
                    return emit_error(
                        &EngineCliError::InvalidInput(format!("invalid --max-nodes '{val}'")),
                        json,
                    );
                }
            }
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--max-nodes=") {
            match val.parse::<usize>() {
                Ok(n) if n >= 1 => params.max_nodes = Some(n),
                _ => {
                    return emit_error(
                        &EngineCliError::InvalidInput(format!("invalid --max-nodes '{val}'")),
                        json,
                    );
                }
            }
            i += 1;
        } else if arg == "--seed" {
            let Some(val) = args.get(i + 1) else {
                return emit_error(
                    &EngineCliError::InvalidInput("missing value after --seed".into()),
                    json,
                );
            };
            match val.parse::<u32>() {
                Ok(s) => params.seed = Some(s),
                Err(_) => {
                    return emit_error(
                        &EngineCliError::InvalidInput(format!("invalid --seed '{val}'")),
                        json,
                    );
                }
            }
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--seed=") {
            match val.parse::<u32>() {
                Ok(s) => params.seed = Some(s),
                Err(_) => {
                    return emit_error(
                        &EngineCliError::InvalidInput(format!("invalid --seed '{val}'")),
                        json,
                    );
                }
            }
            i += 1;
        } else if arg == "-h" || arg == "--help" {
            print_help();
            return EXIT_OK;
        } else if arg.starts_with("--") {
            return emit_error(
                &EngineCliError::InvalidInput(format!("unknown analyze option '{arg}'")),
                json,
            );
        } else if input.is_none() {
            input = Some(arg.clone());
            i += 1;
        } else {
            return emit_error(
                &EngineCliError::InvalidInput(format!("unexpected extra argument '{arg}'")),
                json,
            );
        }
    }

    let Some(target) = input else {
        return emit_error(
            &EngineCliError::InvalidInput(
                "missing position input (use --demo, BotView/Position/Replay JSON, or QBP1-)"
                    .into(),
            ),
            json,
        );
    };

    match run_analyze(&target, &params, catalog) {
        Ok(out) => {
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&out).expect("serialize AnalyzeOutput")
                );
            } else {
                print!("{}", format_analyze_human(&out));
            }
            EXIT_OK
        }
        Err(err) => emit_error(&err, json),
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        print_help();
        process::exit(EXIT_INVALID_INPUT);
    }

    let catalog = CardCatalog::embedded();
    let code = match args[0].as_str() {
        "-h" | "--help" | "help" => {
            print_help();
            EXIT_OK
        }
        "-V" | "--version" => {
            print_version();
            EXIT_OK
        }
        "solve" => cmd_solve(&args[1..], catalog),
        "analyze" => cmd_analyze(&args[1..], catalog),
        "legal-moves" | "legalmoves" => cmd_legal_moves(&args[1..], catalog),
        "qbi" => {
            let stdin = io::stdin();
            let stdout = io::stdout();
            let mut session = QbiSession::new(catalog);
            if let Err(err) = session.run_stdio(stdin.lock(), stdout.lock()) {
                eprintln!("QBI I/O error: {err}");
                EXIT_INVALID_INPUT
            } else {
                EXIT_OK
            }
        }
        other => emit_error(
            &EngineCliError::InvalidInput(format!(
                "unknown subcommand '{other}' (expected solve | analyze | legal-moves | qbi)"
            )),
            args.iter().any(|a| a == "--json"),
        ),
    };

    if code != EXIT_OK {
        process::exit(code);
    }
}
