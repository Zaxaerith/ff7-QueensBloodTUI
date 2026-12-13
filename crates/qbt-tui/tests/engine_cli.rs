// SPDX-License-Identifier: GPL-3.0-only
//! End-to-end CLI and QBI stdin/stdout protocol integration tests for `qbt-engine`.

use qbt_core::{
    CustomBoardTile, CustomPuzzleSpec, Game, Player, encode_puzzle_code, export_position,
    observe_game,
};
use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};

fn engine_bin() -> &'static str {
    env!("CARGO_BIN_EXE_qbt-engine")
}

fn run_cli(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(engine_bin())
        .args(args)
        .output()
        .expect("spawn qbt-engine");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn run_qbi_script(script: &str) -> (i32, Vec<String>) {
    let mut child = Command::new(engine_bin())
        .arg("qbi")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn qbt-engine qbi");

    child
        .stdin
        .as_mut()
        .expect("open stdin")
        .write_all(script.as_bytes())
        .expect("write QBI commands");

    let out = child.wait_with_output().expect("wait for qbt-engine qbi");
    let lines = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect();
    (out.status.code().unwrap_or(-1), lines)
}

#[test]
fn cli_solve_distinguishes_solved_unsolvable_budget_exhausted_and_invalid_input() {
    // 1. Solved official puzzle (JSON output)
    let (code, stdout, _) = run_cli(&["solve", "cc-three-card-stud", "--json"]);
    assert_eq!(code, 0);
    let v: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v["mode"], "complete-info-puzzle-solve");
    assert_eq!(v["status"], "solved");
    assert_eq!(v["solvable"], true);
    assert_eq!(v["budget_exhausted"], false);
    assert!(!v["moves"].as_array().unwrap().is_empty());

    // 2. Budget exhausted (--max-states 1)
    let (code_b, stdout_b, _) =
        run_cli(&["solve", "cc-three-card-stud", "--max-states", "1", "--json"]);
    assert_eq!(code_b, 4);
    let vb: Value = serde_json::from_str(&stdout_b).unwrap();
    assert_eq!(vb["status"], "budget_exhausted");
    assert_eq!(vb["solvable"], false);
    assert_eq!(vb["budget_exhausted"], true);

    // 3. Proved unsolvable QBP1- code
    let impossible = CustomPuzzleSpec {
        title: "Impossible".into(),
        hand: vec![1],
        board: vec![
            CustomBoardTile::pawn(0, 0, Player::P1, 1),
            CustomBoardTile::card(0, 4, Player::P2, 114),
        ],
    };
    let qbp1 = encode_puzzle_code(&impossible).unwrap();
    let (code_u, stdout_u, _) = run_cli(&["solve", &qbp1, "--json"]);
    assert_eq!(code_u, 3);
    let vu: Value = serde_json::from_str(&stdout_u).unwrap();
    assert_eq!(vu["status"], "unsolvable");
    assert_eq!(vu["solvable"], false);
    assert_eq!(vu["budget_exhausted"], false);

    // 4. Invalid input -> exit 2
    let (code_err, stdout_err, _) = run_cli(&["solve", "QBP1-CORRUPT-00", "--json"]);
    assert_eq!(code_err, 2);
    let verr: Value = serde_json::from_str(&stdout_err).unwrap();
    assert_eq!(verr["status"], "invalid_input");
}

#[test]
fn cli_legal_moves_and_fair_botview_analyze_exclude_hidden_enemy_hand() {
    // 1. legal-moves on --demo (human & json)
    let (code_h, stdout_h, _) = run_cli(&["legal-moves", "--demo"]);
    assert_eq!(code_h, 0);
    assert!(stdout_h.contains("pass"));

    let (code_j, stdout_j, _) = run_cli(&["legal-moves", "--demo", "--json"]);
    assert_eq!(code_j, 0);
    let vj: Value = serde_json::from_str(&stdout_j).unwrap();
    assert_eq!(vj["mode"], "observable-legal-moves");
    assert_eq!(vj["player"], "p1");
    assert!(vj["count"].as_u64().unwrap() > 0);

    // 2. analyze --demo with Heuristic and IS-MCTS
    let (code_a, stdout_a, _) = run_cli(&[
        "analyze", "--demo", "--top", "5", "--mode", "mcts", "--json",
    ]);
    assert_eq!(code_a, 0);
    let va: Value = serde_json::from_str(&stdout_a).unwrap();
    assert_eq!(va["mode"], "fair-ai-botview");
    assert_eq!(va["search_mode"], "is-mcts");
    let cands = va["candidates"].as_array().unwrap();
    assert!(!cands.is_empty() && cands.len() <= 5);

    // 3. Strict BotView fairness isolation: changing P2's hidden hand produces identical P1 analysis
    let mut game_a = Game::demo_showcase();
    let mut game_b = game_a.clone();
    game_a.hands[1] = vec![1, 1, 1, 1, 1];
    game_b.hands[1] = vec![143, 96, 86, 41, 35];
    let pos_a = serde_json::to_string(&export_position(&game_a)).unwrap();
    let pos_b = serde_json::to_string(&export_position(&game_b)).unwrap();

    let (ca, out_a, _) = run_cli(&["analyze", &pos_a, "--player", "p1", "--top", "5", "--json"]);
    let (cb, out_b, _) = run_cli(&["analyze", &pos_b, "--player", "p1", "--top", "5", "--json"]);
    assert_eq!(ca, 0);
    assert_eq!(cb, 0);
    let ja: Value = serde_json::from_str(&out_a).unwrap();
    let jb: Value = serde_json::from_str(&out_b).unwrap();
    assert_eq!(ja["seed"], jb["seed"]);
    assert_eq!(ja["best_action"], jb["best_action"]);
    assert_eq!(ja["candidates"], jb["candidates"]);
}

#[test]
fn qbi_protocol_handshake_fair_ai_and_complete_info_puzzle_separation() {
    let view = observe_game(&Game::demo_showcase(), Player::P1);
    let view_json = serde_json::to_string(&view).unwrap();

    let script = format!(
        "qbi\n\
         isready\n\
         setoption name Difficulty value normal\n\
         setoption name MultiPV value 3\n\
         position botview {view_json}\n\
         legalmoves\n\
         go solve\n\
         go nodes 64\n\
         position official cc-three-card-stud\n\
         go solve maxstates 1\n\
         go solve maxstates 4000\n\
         quit\n"
    );

    let (code, lines) = run_qbi_script(&script);
    assert_eq!(code, 0);
    assert!(lines.iter().any(|l| l == "qbiok"));
    assert!(lines.iter().any(|l| l == "readyok"));
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("legalmovesok player p1"))
    );
    // Attempting `go solve` on a fair BotView position MUST return mode_mismatch error
    assert!(
        lines.iter().any(|l| l.starts_with("error mode_mismatch")),
        "QBI must separate fair BotView AI from complete-info puzzle solving: {lines:?}"
    );
    assert!(
        lines.iter().any(|l| l.starts_with("bestmove ")),
        "QBI `go` should emit bestmove: {lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l == "solution none reason budget_exhausted"),
        "QBI `go solve maxstates 1` should report budget_exhausted: {lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("solution h") || l == "solution empty"),
        "QBI `go solve maxstates 4000` should solve cc-three-card-stud: {lines:?}"
    );
}
