// SPDX-License-Identifier: GPL-3.0-only
//! Content integrity integration tests for QBT data & i18n assets:
//! - 22 Card Carnival puzzles (`assets/data/puzzles.v1.json` + `assets/i18n/puzzles.{en,zh-CN}.json`)
//!   including bounded memoized DFS solvability verification (`verify_puzzle_solvable`)
//! - 33 World Tour challengers + Shadowblood Queen Boss (`assets/data/challengers.v1.json`)
//! - 100% `QBC1-` deck share code & `QBP1-` puzzle share code round-trip consistency.

use qbt_core::{
    COLS, CardCatalog, CardId, CustomBoardTile, CustomPuzzleSpec, DECK_CODE_LEN, DECK_CODE_PREFIX,
    PUZZLE_CODE_PREFIX, Phase, Player, Position, PositionTile, PuzzleDefinition, PuzzleMove,
    PuzzleSession, PuzzleStatus, ROWS, Rarity, RulesVersion, create_position_with_catalog,
    decode_deck_code_with_catalog, decode_puzzle_code_with_catalog, encode_deck_code_with_catalog,
    encode_puzzle_code_with_catalog, validate_deck, verify_puzzle_solvable,
};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Bounded DFS node cap covering deep 7-card replacement puzzles (e.g. `cc-curse-of-the-gi`).
const PUZZLE_SOLVER_BUDGET: usize = 200_000;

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
    let catalog = CardCatalog::from_json_str(&cards_json)
        .expect("assets/data/cards.v1.json must parse cleanly");
    catalog
        .validate_full_166()
        .expect("assets/data/cards.v1.json must contain all 145 numbered cards + 21 tokens");
    catalog
}

// ---------------------------------------------------------------------------
// Wire schemas for content integrity verification
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct PuzzlesFileMeta {
    schema_version: u32,
    rules_version: String,
    puzzle_count: usize,
    puzzles: Vec<PuzzleRowMeta>,
}

#[derive(Debug, Deserialize)]
struct PuzzleRowMeta {
    id: String,
    initial_rows: [[i64; 2]; ROWS],
}

#[derive(Debug, Deserialize)]
struct PuzzleI18nFile {
    schema_version: u32,
    locale: String,
    ui: HashMap<String, String>,
    categories: HashMap<String, String>,
    puzzles: HashMap<String, PuzzleI18nEntry>,
}

#[derive(Debug, Deserialize)]
struct PuzzleI18nEntry {
    title: String,
    hint: String,
}

#[derive(Debug, Deserialize)]
struct ChallengersFile {
    schema_version: u32,
    rules_version: String,
    challenger_count: usize,
    boss_count: usize,
    strategies: Vec<String>,
    regions: Vec<RegionEntry>,
    challengers: Vec<ChallengerEntry>,
    bosses: Vec<BossEntry>,
}

#[derive(Debug, Deserialize)]
struct RegionEntry {
    id: String,
    name_en: String,
    name_zh: String,
}

#[derive(Debug, Deserialize)]
struct ChallengerEntry {
    npc_id: String,
    name_en: String,
    name_zh: String,
    region: String,
    tier: String,
    strategy: String,
    difficulty_default: String,
    reward_card_id: CardId,
    tactic_en: String,
    tactic_zh: String,
    deck: Vec<CardId>,
}

#[derive(Debug, Deserialize)]
struct SparseBoardTile {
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
    tile_bonus: Option<i16>,
}

#[derive(Debug, Deserialize)]
struct BossEntry {
    npc_id: String,
    name_en: String,
    name_zh: String,
    region: String,
    tier: String,
    strategy: String,
    difficulty_default: String,
    reward_card_id: CardId,
    rule_summary_en: String,
    rule_summary_zh: String,
    tactic_en: String,
    tactic_zh: String,
    deck: Vec<CardId>,
    opening_phase: String,
    opening_board: Vec<SparseBoardTile>,
}

fn puzzle_to_custom_spec(def: &PuzzleDefinition) -> CustomPuzzleSpec {
    let title = def.english_title.clone().unwrap_or_else(|| def.id.clone());
    let hand = def.initial.hands[0].clone();
    let board = def
        .initial
        .board
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|t| {
            let owner = t.owner.expect("puzzle board tile must have an owner");
            if let Some(card_id) = t.card_id {
                CustomBoardTile::card(t.row, t.col, owner, card_id)
            } else {
                CustomBoardTile::pawn(
                    t.row,
                    t.col,
                    owner,
                    t.pawns.expect("puzzle pawn tile must have pawns"),
                )
            }
        })
        .collect();
    CustomPuzzleSpec { title, hand, board }
}

fn assert_deck_qbc1_roundtrip(label: &str, deck: &[CardId], catalog: &CardCatalog) {
    let code = encode_deck_code_with_catalog(deck, catalog)
        .unwrap_or_else(|e| panic!("{label}: encode_deck_code_with_catalog failed: {e}"));
    assert!(
        code.starts_with(DECK_CODE_PREFIX),
        "{label}: code '{code}' missing prefix '{DECK_CODE_PREFIX}'"
    );
    assert_eq!(
        code.len(),
        DECK_CODE_LEN,
        "{label}: code '{code}' has unexpected length"
    );

    let decoded = decode_deck_code_with_catalog(&code, catalog)
        .unwrap_or_else(|e| panic!("{label}: decode_deck_code_with_catalog failed: {e}"));
    let mut expected_sorted = deck.to_vec();
    expected_sorted.sort_unstable();
    assert_eq!(
        decoded, expected_sorted,
        "{label}: QBC1 decoded cards mismatch"
    );

    // Case & whitespace tolerance
    let spaced_lower = format!("  {}  ", code.to_lowercase());
    let decoded_tolerant = decode_deck_code_with_catalog(&spaced_lower, catalog)
        .unwrap_or_else(|e| panic!("{label}: tolerant QBC1 decode failed: {e}"));
    assert_eq!(decoded_tolerant, expected_sorted);

    // Canonical re-encode stability
    let reencoded = encode_deck_code_with_catalog(&decoded, catalog)
        .unwrap_or_else(|e| panic!("{label}: re-encode failed: {e}"));
    assert_eq!(reencoded, code, "{label}: QBC1 re-encode is not idempotent");
}

// ---------------------------------------------------------------------------
// Integration Tests
// ---------------------------------------------------------------------------

#[test]
fn puzzles_v1_catalog_i18n_and_all_22_solvable() {
    let catalog = load_full_catalog();
    let puzzles_raw = read_workspace_file("assets/data/puzzles.v1.json");
    let en_raw = read_workspace_file("assets/i18n/puzzles.en.json");
    let zh_raw = read_workspace_file("assets/i18n/puzzles.zh-CN.json");

    let meta: PuzzlesFileMeta =
        serde_json::from_str(&puzzles_raw).expect("puzzles.v1.json metadata must parse");
    assert_eq!(meta.schema_version, 1);
    assert_eq!(meta.rules_version, "qb-classic-turn-draw-v1");
    assert_eq!(meta.puzzle_count, 22);
    assert_eq!(meta.puzzles.len(), 22);

    let defs = PuzzleDefinition::catalog_from_json_str(&puzzles_raw)
        .expect("PuzzleDefinition::catalog_from_json_str must accept assets/data/puzzles.v1.json");
    assert_eq!(defs.len(), 22);

    let expected_rows_by_id: HashMap<&str, [[i64; 2]; ROWS]> = meta
        .puzzles
        .iter()
        .map(|p| (p.id.as_str(), p.initial_rows))
        .collect();

    // Validate EN & ZH-CN i18n files
    let en_i18n: PuzzleI18nFile =
        serde_json::from_str(&en_raw).expect("puzzles.en.json must parse");
    let zh_i18n: PuzzleI18nFile =
        serde_json::from_str(&zh_raw).expect("puzzles.zh-CN.json must parse");
    let expected_categories: HashSet<&str> = ["easy", "advanced", "collection", "skill-drill"]
        .into_iter()
        .collect();
    for (expected_locale, doc) in [("en", &en_i18n), ("zh-CN", &zh_i18n)] {
        assert_eq!(doc.schema_version, 1);
        assert_eq!(doc.locale, expected_locale);
        assert!(
            !doc.ui.is_empty(),
            "{expected_locale}: ui map must not be empty"
        );
        for (k, v) in &doc.ui {
            assert!(!v.trim().is_empty(), "{expected_locale}: empty ui.{k}");
        }
        let cat_keys: HashSet<&str> = doc.categories.keys().map(String::as_str).collect();
        assert_eq!(
            cat_keys, expected_categories,
            "{expected_locale}: category keys mismatch"
        );
        for (k, v) in &doc.categories {
            assert!(
                !v.trim().is_empty(),
                "{expected_locale}: empty category.{k}"
            );
        }
        assert_eq!(
            doc.puzzles.len(),
            22,
            "{expected_locale}: expected 22 puzzle translations"
        );
    }

    let mut seen_ids = HashSet::with_capacity(defs.len());
    let mut chapter_counts: HashMap<u8, usize> = HashMap::new();
    let mut solver_failures = Vec::new();

    for def in &defs {
        assert!(
            seen_ids.insert(def.id.as_str()),
            "duplicate puzzle id '{}'",
            def.id
        );
        assert!(
            def.chapter == 6 || def.chapter == 12,
            "puzzle '{}' has unexpected chapter {}",
            def.id,
            def.chapter
        );
        *chapter_counts.entry(def.chapter).or_insert(0) += 1;
        assert_eq!(def.rules_version, RulesVersion::TurnDrawV1);

        if let Some(reward_id) = def.original_reward_card_id {
            let reward_card = catalog
                .get(reward_id)
                .unwrap_or_else(|| panic!("puzzle '{}' reward #{reward_id} missing", def.id));
            assert_ne!(
                reward_card.rarity,
                Rarity::Token,
                "puzzle '{}' reward #{reward_id} must not be a token",
                def.id
            );
        }

        // Validate hand cards & sparse board tiles against the 166-card catalog
        assert!(
            !def.initial.hands[0].is_empty() && def.initial.hands[1].is_empty(),
            "puzzle '{}' must have non-empty P1 hand and empty P2 hand",
            def.id
        );
        for &cid in &def.initial.hands[0] {
            let card = catalog
                .get(cid)
                .unwrap_or_else(|| panic!("puzzle '{}' hand card #{cid} missing", def.id));
            assert_ne!(
                card.rarity,
                Rarity::Token,
                "puzzle '{}' hand contains token #{cid}",
                def.id
            );
        }

        let board_tiles = def
            .initial
            .board
            .as_deref()
            .expect("puzzle must define explicit initial board");
        let mut occupied_coords = HashSet::new();
        for tile in board_tiles {
            assert!(
                tile.row < ROWS && tile.col < COLS,
                "puzzle '{}' tile ({},{}) out of bounds",
                def.id,
                tile.row,
                tile.col
            );
            assert!(
                occupied_coords.insert((tile.row, tile.col)),
                "puzzle '{}' has duplicate tile ({},{})",
                def.id,
                tile.row,
                tile.col
            );
            if let Some(cid) = tile.card_id {
                assert!(
                    catalog.contains(cid),
                    "puzzle '{}' board card #{cid} missing from 166-card catalog",
                    def.id
                );
            } else {
                let pawns = tile
                    .pawns
                    .unwrap_or_else(|| panic!("puzzle '{}' empty tile missing pawns", def.id));
                assert!(
                    (1..=3).contains(&pawns),
                    "puzzle '{}' invalid pawn rank {pawns}",
                    def.id
                );
            }
        }

        // Validate EN & ZH-CN translations for this puzzle
        for (locale, doc) in [("en", &en_i18n), ("zh-CN", &zh_i18n)] {
            let entry = doc
                .puzzles
                .get(&def.id)
                .unwrap_or_else(|| panic!("{locale}: missing translation for '{}'", def.id));
            assert!(
                !entry.title.trim().is_empty(),
                "{locale}: empty title for '{}'",
                def.id
            );
            assert!(
                !entry.hint.trim().is_empty(),
                "{locale}: empty hint for '{}'",
                def.id
            );
            assert!(
                !entry.hint.contains('⟦') && !entry.title.starts_with("puzzle."),
                "{locale}: unresolved placeholder in '{}'",
                def.id
            );
        }

        // Verify opening rows & no-free-win invariant via PuzzleSession
        let mut opening_session = PuzzleSession::new_with_catalog(def, &catalog)
            .unwrap_or_else(|e| panic!("puzzle '{}' failed to start PuzzleSession: {e}", def.id));
        let snap = opening_session.snapshot();
        assert_eq!(
            snap.score.rows,
            expected_rows_by_id[def.id.as_str()],
            "puzzle '{}' initial row powers mismatch",
            def.id
        );
        let immediate = opening_session
            .finish()
            .unwrap_or_else(|e| panic!("puzzle '{}' immediate finish failed: {e}", def.id));
        assert_eq!(
            immediate.result.as_ref().map(|r| r.status),
            Some(PuzzleStatus::Failed),
            "puzzle '{}' must not be a free win without playing cards",
            def.id
        );

        // Verify solvability via bounded memoized DFS solver
        match verify_puzzle_solvable(def, &catalog, PUZZLE_SOLVER_BUDGET) {
            Ok(res) if res.solvable => {
                let winning_moves = res
                    .winning_moves
                    .as_ref()
                    .expect("solvable result must include winning_moves");
                let final_scores = res
                    .final_scores
                    .expect("solvable result must include final_scores");
                assert!(
                    final_scores[0] > final_scores[1],
                    "puzzle '{}' winning_moves did not beat opponent: {final_scores:?}",
                    def.id
                );

                // Replay the solver's winning moves through a fresh PuzzleSession to double-verify
                let mut replay_session =
                    PuzzleSession::new_with_catalog(def, &catalog).expect("fresh puzzle session");
                for &mv in winning_moves {
                    replay_session
                        .play(PuzzleMove::from(mv))
                        .unwrap_or_else(|e| {
                            panic!(
                                "puzzle '{}' winning move {mv:?} failed on replay: {e}",
                                def.id
                            )
                        });
                }
                let finished = replay_session
                    .finish()
                    .unwrap_or_else(|e| panic!("puzzle '{}' replay finish failed: {e}", def.id));
                let result = finished.result.expect("finished puzzle must have result");
                assert_eq!(
                    result.status,
                    PuzzleStatus::Passed,
                    "puzzle '{}' winning sequence did not pass on replay",
                    def.id
                );
                assert_eq!(result.score.scores, final_scores);
            }
            Ok(res) => {
                solver_failures.push(format!(
                    "{}: unsolvable within {} states (explored={})",
                    def.id, PUZZLE_SOLVER_BUDGET, res.explored_states
                ));
            }
            Err(e) => {
                solver_failures.push(format!("{}: solver error: {e}", def.id));
            }
        }
    }

    assert_eq!(
        chapter_counts.get(&6),
        Some(&7),
        "expected 7 Chapter 6 puzzles"
    );
    assert_eq!(
        chapter_counts.get(&12),
        Some(&15),
        "expected 15 Chapter 12 puzzles"
    );
    assert!(
        solver_failures.is_empty(),
        "Unsolved Card Carnival puzzles ({}/22):\n{}",
        solver_failures.len(),
        solver_failures.join("\n")
    );
}

#[test]
fn challengers_v1_all_33_and_boss_decks_and_strategies() {
    let catalog = load_full_catalog();
    let raw = read_workspace_file("assets/data/challengers.v1.json");
    let doc: ChallengersFile =
        serde_json::from_str(&raw).expect("assets/data/challengers.v1.json must parse");

    assert_eq!(doc.schema_version, 1);
    assert_eq!(doc.rules_version, "qb-classic-turn-draw-v1");
    assert_eq!(doc.challenger_count, 33);
    assert_eq!(doc.challengers.len(), 33);
    assert_eq!(doc.boss_count, 1);
    assert_eq!(doc.bosses.len(), 1);
    assert_eq!(doc.regions.len(), 9);
    assert_eq!(doc.strategies.len(), 35);

    let strategy_set: HashSet<&str> = doc.strategies.iter().map(String::as_str).collect();
    assert_eq!(
        strategy_set.len(),
        35,
        "duplicate strategy in strategies list"
    );
    assert!(
        strategy_set.contains("neutral"),
        "strategies must include 'neutral'"
    );
    assert!(
        strategy_set.contains("queen"),
        "strategies must include 'queen'"
    );

    let region_set: HashSet<&str> = doc.regions.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(region_set.len(), 9, "duplicate region ID");
    for r in &doc.regions {
        assert!(!r.name_en.trim().is_empty() && !r.name_zh.trim().is_empty());
    }

    let valid_difficulties: HashSet<&str> = ["easy", "normal", "hard"].into_iter().collect();
    let valid_tiers: HashSet<&str> = ["beginner", "intermediate", "advanced"]
        .into_iter()
        .collect();
    let mut seen_npc_ids = HashSet::with_capacity(34);
    let mut covered_strategies = HashSet::new();

    for c in &doc.challengers {
        assert!(
            !c.npc_id.trim().is_empty() && seen_npc_ids.insert(c.npc_id.as_str()),
            "empty or duplicate challenger npc_id '{}'",
            c.npc_id
        );
        assert!(!c.name_en.trim().is_empty() && !c.name_zh.trim().is_empty());
        assert!(!c.tactic_en.trim().is_empty() && !c.tactic_zh.trim().is_empty());
        assert!(
            !c.tactic_en.contains('⟦') && !c.tactic_zh.contains('⟦'),
            "challenger '{}' has unresolved tactic placeholder",
            c.npc_id
        );
        assert!(
            region_set.contains(c.region.as_str()),
            "challenger '{}' has unknown region '{}'",
            c.npc_id,
            c.region
        );
        assert!(
            valid_tiers.contains(c.tier.as_str()),
            "challenger '{}' has invalid tier '{}'",
            c.npc_id,
            c.tier
        );
        assert!(
            !c.strategy.trim().is_empty() && strategy_set.contains(c.strategy.as_str()),
            "challenger '{}' has invalid strategy '{}'",
            c.npc_id,
            c.strategy
        );
        covered_strategies.insert(c.strategy.as_str());
        assert!(
            valid_difficulties.contains(c.difficulty_default.as_str()),
            "challenger '{}' has invalid difficulty_default '{}'",
            c.npc_id,
            c.difficulty_default
        );

        let reward = catalog.get(c.reward_card_id).unwrap_or_else(|| {
            panic!(
                "challenger '{}' reward #{} missing",
                c.npc_id, c.reward_card_id
            )
        });
        assert_ne!(reward.rarity, Rarity::Token);

        // Strict 15-card deck legality check via qbt_core::validate_deck
        validate_deck(&c.deck, &catalog)
            .unwrap_or_else(|e| panic!("challenger '{}' deck invalid: {e}", c.npc_id));
    }

    // Validate Boss Shadowblood Queen
    let boss = &doc.bosses[0];
    assert_eq!(boss.npc_id, "shadowblood-queen");
    assert!(seen_npc_ids.insert(boss.npc_id.as_str()));
    assert_eq!(boss.tier, "boss");
    assert_eq!(boss.region, "boss");
    assert_eq!(boss.strategy, "queen");
    assert!(strategy_set.contains(boss.strategy.as_str()));
    covered_strategies.insert(boss.strategy.as_str());
    assert_eq!(boss.difficulty_default, "hard");
    assert_eq!(boss.reward_card_id, 145);
    assert_eq!(boss.opening_phase, "mulligan");
    assert!(!boss.name_en.trim().is_empty() && !boss.name_zh.trim().is_empty());
    assert!(!boss.rule_summary_en.trim().is_empty() && !boss.rule_summary_zh.trim().is_empty());
    assert!(!boss.tactic_en.trim().is_empty() && !boss.tactic_zh.trim().is_empty());

    validate_deck(&boss.deck, &catalog)
        .unwrap_or_else(|e| panic!("boss '{}' deck invalid: {e}", boss.npc_id));

    // Verify all 34 non-neutral strategies (33 challengers + queen) are covered
    assert!(covered_strategies.contains("queen"));
    assert_eq!(covered_strategies.len(), 34);

    // Verify Boss opening_board constructs a valid engine Position with #145 at (1, 4) for P2
    let opening_tiles: Vec<PositionTile> = boss
        .opening_board
        .iter()
        .map(|t| PositionTile {
            row: t.row,
            col: t.col,
            owner: t.owner.map(|o| Player::from_u8(o).expect("valid owner")),
            pawns: t.pawns,
            card_id: t.card_id,
            permanent_delta: t.permanent_delta,
            enhanced_once: None,
            enfeebled_once: None,
            thresholds: None,
            tile_bonus: t.tile_bonus,
        })
        .collect();
    let boss_pos = Position {
        seed: Some(1),
        phase: Some(Phase::Playing),
        turn: Some(Player::P1),
        passes: Some(0),
        board: Some(opening_tiles),
        hands: [Vec::new(), Vec::new()],
        decks: Some([Vec::new(), Vec::new()]),
        discard: Some([Vec::new(), Vec::new()]),
        no_turn_draw: None,
    };
    let boss_game = create_position_with_catalog(&boss_pos, RulesVersion::TurnDrawV1, &catalog)
        .expect("Boss opening_board must construct a valid Game position");
    let queen_card = boss_game.board[1][4]
        .card
        .as_ref()
        .expect("Boss opening_board must place Shadowblood Queen at B5 (1,4)");
    assert_eq!(queen_card.id, 145);
    assert_eq!(queen_card.owner, Player::P2);
}

#[test]
fn qbc1_deck_codes_roundtrip_presets_challengers_and_boss() {
    let catalog = load_full_catalog();

    // 1. All 8 official presets
    assert_eq!(catalog.presets().len(), 8);
    for preset in catalog.presets() {
        assert_deck_qbc1_roundtrip(&format!("preset:{}", preset.id), &preset.cards, &catalog);
    }

    // 2. All 33 World Tour challengers + Boss Shadowblood Queen
    let raw = read_workspace_file("assets/data/challengers.v1.json");
    let doc: ChallengersFile = serde_json::from_str(&raw).expect("challengers.v1.json must parse");
    for c in &doc.challengers {
        assert_deck_qbc1_roundtrip(&format!("challenger:{}", c.npc_id), &c.deck, &catalog);
    }
    for b in &doc.bosses {
        assert_deck_qbc1_roundtrip(&format!("boss:{}", b.npc_id), &b.deck, &catalog);
    }
}

#[test]
fn qbp1_puzzle_codes_roundtrip_all_22_puzzles() {
    let catalog = load_full_catalog();
    let puzzles_raw = read_workspace_file("assets/data/puzzles.v1.json");
    let defs =
        PuzzleDefinition::catalog_from_json_str(&puzzles_raw).expect("puzzles.v1.json must parse");
    assert_eq!(defs.len(), 22);

    for def in &defs {
        let mut expected_spec = puzzle_to_custom_spec(def);
        expected_spec.board.sort_by_key(|t| t.row * COLS + t.col);

        let code = encode_puzzle_code_with_catalog(&expected_spec, &catalog)
            .unwrap_or_else(|e| panic!("puzzle '{}' QBP1 encode failed: {e}", def.id));
        assert!(
            code.starts_with(PUZZLE_CODE_PREFIX),
            "puzzle '{}' code '{code}' missing prefix '{PUZZLE_CODE_PREFIX}'",
            def.id
        );

        let decoded = decode_puzzle_code_with_catalog(&code, &catalog)
            .unwrap_or_else(|e| panic!("puzzle '{}' QBP1 decode failed: {e}", def.id));
        assert_eq!(
            decoded.spec, expected_spec,
            "puzzle '{}' QBP1 decoded spec mismatch",
            def.id
        );

        // Case & whitespace tolerant decoding
        let tolerant = format!("  {} \n ", code.to_lowercase());
        let decoded_tolerant = decode_puzzle_code_with_catalog(&tolerant, &catalog)
            .unwrap_or_else(|e| panic!("puzzle '{}' tolerant QBP1 decode failed: {e}", def.id));
        assert_eq!(decoded_tolerant.spec, expected_spec);

        // Canonical re-encode stability
        let reencoded = encode_puzzle_code_with_catalog(&decoded.spec, &catalog)
            .unwrap_or_else(|e| panic!("puzzle '{}' QBP1 re-encode failed: {e}", def.id));
        assert_eq!(
            reencoded, code,
            "puzzle '{}' QBP1 re-encode is not idempotent",
            def.id
        );

        // Verify decoded PuzzleDefinition initializes identical board (modulo instance_id
        // assignment order from canonical tile sorting) & identical score as original.
        let orig_session =
            PuzzleSession::new_with_catalog(def, &catalog).expect("original puzzle session");
        let dec_session = PuzzleSession::new_with_catalog(&decoded.puzzle, &catalog)
            .expect("decoded puzzle session");
        let orig_snap = orig_session.snapshot();
        let dec_snap = dec_session.snapshot();
        assert_eq!(
            dec_snap.hand, orig_snap.hand,
            "puzzle '{}' hand mismatch",
            def.id
        );
        for r in 0..ROWS {
            for c in 0..COLS {
                let a = &dec_snap.board[r][c];
                let b = &orig_snap.board[r][c];
                assert_eq!(
                    a.owner, b.owner,
                    "puzzle '{}' tile({r},{c}) owner mismatch",
                    def.id
                );
                assert_eq!(
                    a.pawns, b.pawns,
                    "puzzle '{}' tile({r},{c}) pawns mismatch",
                    def.id
                );
                assert_eq!(
                    a.tile_bonus, b.tile_bonus,
                    "puzzle '{}' tile({r},{c}) tile_bonus mismatch",
                    def.id
                );
                match (&a.card, &b.card) {
                    (None, None) => {}
                    (Some(ca), Some(cb)) => {
                        assert_eq!(
                            ca.id, cb.id,
                            "puzzle '{}' card id mismatch at ({r},{c})",
                            def.id
                        );
                        assert_eq!(ca.owner, cb.owner);
                        assert_eq!(ca.permanent_delta, cb.permanent_delta);
                        assert_eq!(ca.power, cb.power);
                        assert_eq!(ca.status_power, cb.status_power);
                        assert_eq!(ca.dynamic_delta, cb.dynamic_delta);
                        assert_eq!(ca.enhanced_once, cb.enhanced_once);
                        assert_eq!(ca.enfeebled_once, cb.enfeebled_once);
                        assert_eq!(ca.thresholds, cb.thresholds);
                    }
                    _ => panic!("puzzle '{}' card presence mismatch at ({r},{c})", def.id),
                }
            }
        }
        assert_eq!(
            dec_snap.score, orig_snap.score,
            "puzzle '{}' score mismatch",
            def.id
        );
    }
}
