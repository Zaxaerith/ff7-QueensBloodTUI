// SPDX-License-Identifier: GPL-3.0-only
//! Wave 8 cross-data integrity integration tests for v2 Rebirth modes & Career progression:
//! - `assets/data/gold_saucer.v1.json`: 6 special challenges + 3 survival gauntlets (12 rounds)
//! - `assets/data/tournament.v1.json`: Shinra-8 5+1 round championship bracket
//! - `assets/data/career.v1.json`: 12 Blood Hunter ranks, deadlock-free 9-region + Boss ladder,
//!   starter deck/sideboard legality, and full 145/145 numbered card (230/230 copies) zero-dead-card
//!   collection closure
//! - `assets/data/banter.v1.json`: bilingual (`zh-CN` / `en`) coverage across all 33 World Tour
//!   challengers, Shadowblood Queen Boss, and all Shinra-8 tournament opponents.
//!
//! Intentionally depends only on `serde` / `serde_json` and pre-existing `qbt_core` public APIs
//! (`CardCatalog::embedded()`, `ChallengerCatalog::embedded()`, `PuzzleCatalog::embedded()`,
//! `validate_deck`, `create_position_with_catalog`) to avoid compile-time coupling with parallel
//! Wave 8 engine development.

use qbt_core::{
    COLS, CardCatalog, CardId, ChallengerCatalog, FULL_NUMBERED_COUNT, NUMBERED_CARD_MAX,
    NUMBERED_CARD_MIN, Phase, Player, Position, PositionTile, PuzzleCatalog, ROWS, Rarity,
    RulesVersion, SHADOWBLOOD_QUEEN_CARD_ID, SHADOWBLOOD_QUEEN_COL, SHADOWBLOOD_QUEEN_ID,
    SHADOWBLOOD_QUEEN_ROW, TURN_DRAW_RULES_VERSION, create_position_with_catalog, validate_deck,
};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap, HashSet};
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

fn max_copies_for_rarity(rarity: Rarity) -> usize {
    match rarity {
        Rarity::Standard => 2,
        Rarity::Legendary => 1,
        Rarity::Token => 0,
    }
}

fn assert_numbered_non_token(label: &str, card_id: CardId, cards: &CardCatalog) {
    assert!(
        (NUMBERED_CARD_MIN..=NUMBERED_CARD_MAX).contains(&card_id),
        "{label}: card #{card_id} outside numbered range #{NUMBERED_CARD_MIN}..=#{NUMBERED_CARD_MAX}"
    );
    let def = cards
        .get(card_id)
        .unwrap_or_else(|| panic!("{label}: card #{card_id} missing from CardCatalog::embedded()"));
    assert_ne!(
        def.rarity,
        Rarity::Token,
        "{label}: card #{card_id} must not be a Token"
    );
}

fn assert_non_empty_bilingual(label: &str, en: &str, zh: &str) {
    assert!(!en.trim().is_empty(), "{label}: English text is empty");
    assert!(!zh.trim().is_empty(), "{label}: Chinese text is empty");
    assert!(
        !en.contains('⟦') && !zh.contains('⟦'),
        "{label}: unresolved placeholder marker in bilingual text"
    );
}

// ---------------------------------------------------------------------------
// Wire schemas for Wave 7 JSON datasets
// ---------------------------------------------------------------------------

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
struct GoldSaucerFile {
    schema_version: u32,
    rules_version: String,
    challenge_count: usize,
    survival_count: usize,
    challenges: Vec<GoldSaucerChallenge>,
    survival: Vec<SurvivalGauntlet>,
}

#[derive(Debug, Deserialize)]
struct GoldSaucerChallenge {
    id: String,
    name_en: String,
    name_zh: String,
    summary_en: String,
    summary_zh: String,
    gimmick: String,
    reward_card_id: CardId,
    opponent_name_en: String,
    opponent_name_zh: String,
    opponent_strategy: String,
    default_difficulty: String,
    opponent_deck: Vec<CardId>,
    opening_board: Vec<SparseBoardTile>,
    bonus_player_hand: Vec<CardId>,
    no_turn_draw: bool,
}

#[derive(Debug, Deserialize)]
struct SurvivalTargets {
    bronze: i64,
    silver: i64,
    gold: i64,
}

#[derive(Debug, Deserialize)]
struct SurvivalRound {
    round: usize,
    opponent_name_en: String,
    opponent_name_zh: String,
    opponent_strategy: String,
    difficulty: String,
    opponent_deck: Vec<CardId>,
    draw_at_start: usize,
    no_turn_draw: bool,
    bonus_draw_row: Option<usize>,
    boss_id: Option<String>,
    opening_board: Option<Vec<SparseBoardTile>>,
}

#[derive(Debug, Deserialize)]
struct SurvivalGauntlet {
    id: String,
    name_en: String,
    name_zh: String,
    summary_en: String,
    summary_zh: String,
    reward_card_id: CardId,
    targets: SurvivalTargets,
    rounds: Vec<SurvivalRound>,
}

#[derive(Debug, Deserialize)]
struct TournamentFile {
    schema_version: u32,
    rules_version: String,
    id: String,
    name_en: String,
    name_zh: String,
    main_rounds: usize,
    total_rounds: usize,
    retries_per_round: usize,
    championship_reward_cards: Vec<CardId>,
    rounds: Vec<TournamentRound>,
}

#[derive(Debug, Deserialize)]
struct TournamentRound {
    round: usize,
    stage: String,
    stage_en: String,
    stage_zh: String,
    is_exhibition: bool,
    opponent_id: String,
    opponent_name_en: String,
    opponent_name_zh: String,
    opponent_strategy: String,
    difficulty: String,
    opponent_deck: Vec<CardId>,
}

#[derive(Debug, Deserialize)]
struct CareerFile {
    schema_version: u32,
    rules_version: String,
    total_numbered_cards: usize,
    total_max_copies: usize,
    free_play_unlocks_all: bool,
    blood_ranks: Vec<BloodRankEntry>,
    region_progression: Vec<RegionProgressionStep>,
    starter_deck: Vec<CardId>,
    starter_sideboard: Vec<CardId>,
    unlock_grants: Vec<CareerUnlockGrant>,
}

#[derive(Debug, Deserialize)]
struct BloodRankEntry {
    rank: u32,
    key: String,
    title_en: String,
    title_zh: String,
    min_points: usize,
}

#[derive(Debug, Deserialize)]
struct RegionProgressionStep {
    id: String,
    order: usize,
    name_en: String,
    name_zh: String,
    min_rank: u32,
    min_defeated: usize,
    is_boss: bool,
    challenger_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct CareerUnlockGrant {
    kind: String,
    target_id: String,
    reward_card_id: Option<CardId>,
    booster_cards: Vec<CardId>,
    cards: Vec<CardId>,
}

#[derive(Debug, Deserialize)]
struct BanterFile {
    schema_version: u32,
    entry_count: usize,
    entries: HashMap<String, HashMap<String, BanterLines>>,
}

#[derive(Debug, Deserialize)]
struct BanterLines {
    intro: String,
    player_win: String,
    player_loss: String,
}

fn build_and_verify_opening_board(
    label: &str,
    tiles: &[SparseBoardTile],
    player_hand: Vec<CardId>,
    no_turn_draw: bool,
    cards: &CardCatalog,
) -> qbt_core::Game {
    assert!(
        !tiles.is_empty(),
        "{label}: opening_board must not be empty"
    );
    let mut occupied = HashSet::with_capacity(tiles.len());
    let mut position_tiles = Vec::with_capacity(tiles.len());

    for t in tiles {
        assert!(
            t.row < ROWS && t.col < COLS,
            "{label}: tile ({},{}) out of bounds",
            t.row,
            t.col
        );
        assert!(
            occupied.insert((t.row, t.col)),
            "{label}: duplicate tile at ({},{})",
            t.row,
            t.col
        );
        if let Some(cid) = t.card_id {
            assert!(
                cards.contains(cid),
                "{label}: board card #{cid} missing from 166-card catalog"
            );
        }
        position_tiles.push(PositionTile {
            row: t.row,
            col: t.col,
            owner: t.owner.map(|o| {
                Player::from_u8(o).unwrap_or_else(|| {
                    panic!("{label}: invalid tile owner {o} at ({},{})", t.row, t.col)
                })
            }),
            pawns: t.pawns,
            card_id: t.card_id,
            permanent_delta: t.permanent_delta,
            enhanced_once: None,
            enfeebled_once: None,
            thresholds: None,
            tile_bonus: t.tile_bonus,
        });
    }

    let pos = Position {
        seed: Some(1),
        phase: Some(Phase::Playing),
        turn: Some(Player::P1),
        passes: Some(0),
        board: Some(position_tiles),
        hands: [player_hand, Vec::new()],
        decks: Some([Vec::new(), Vec::new()]),
        discard: Some([Vec::new(), Vec::new()]),
        no_turn_draw: Some(no_turn_draw),
    };
    let game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, cards)
        .unwrap_or_else(|e| panic!("{label}: create_position_with_catalog failed: {e}"));

    // Confirm tile bonuses and pre-placed cards survived position construction intact
    for t in tiles {
        let cell = &game.board[t.row][t.col];
        let expected_bonus = t.tile_bonus.unwrap_or(0);
        assert_eq!(
            cell.tile_bonus, expected_bonus,
            "{label}: tile ({},{}) tile_bonus mismatch",
            t.row, t.col
        );
        if let Some(cid) = t.card_id {
            let placed = cell.card.as_ref().unwrap_or_else(|| {
                panic!("{label}: expected card #{cid} at ({},{})", t.row, t.col)
            });
            assert_eq!(
                placed.id, cid,
                "{label}: card id mismatch at ({},{})",
                t.row, t.col
            );
            let expected_owner =
                Player::from_u8(t.owner.expect("card tile must have owner")).expect("valid owner");
            assert_eq!(
                placed.owner, expected_owner,
                "{label}: card owner mismatch at ({},{})",
                t.row, t.col
            );
        }
    }

    game
}

// ---------------------------------------------------------------------------
// Integration Tests
// ---------------------------------------------------------------------------

#[test]
fn gold_saucer_v1_challenges_and_survival_integrity() {
    let cards = CardCatalog::embedded();
    let challengers = ChallengerCatalog::embedded();
    let raw = read_workspace_file("assets/data/gold_saucer.v1.json");
    let doc: GoldSaucerFile =
        serde_json::from_str(&raw).expect("assets/data/gold_saucer.v1.json must parse");

    assert_eq!(doc.schema_version, 1);
    assert_eq!(doc.rules_version, TURN_DRAW_RULES_VERSION);
    assert_eq!(doc.challenge_count, 6);
    assert_eq!(doc.challenges.len(), 6);
    assert_eq!(doc.survival_count, 3);
    assert_eq!(doc.survival.len(), 3);

    let valid_strategies: HashSet<&str> = challengers
        .strategies()
        .iter()
        .map(String::as_str)
        .collect();
    let valid_difficulties: HashSet<&str> = ["easy", "normal", "hard"].into_iter().collect();
    let valid_gimmicks: HashSet<&str> = ["terrain", "formation", "support-hand"]
        .into_iter()
        .collect();

    // 1. Validate all 6 special-rule Gold Saucer challenges
    let expected_challenge_ids: HashSet<&str> = [
        "gs-high-ground",
        "gs-outflanked",
        "gs-mais-here",
        "gs-luxury-real-estate",
        "gs-behind-enemy-lines",
        "gs-chadley-callous",
    ]
    .into_iter()
    .collect();
    let mut seen_challenge_ids = HashSet::with_capacity(doc.challenges.len());

    for ch in &doc.challenges {
        let label = format!("gold_saucer:{}", ch.id);
        assert!(
            seen_challenge_ids.insert(ch.id.as_str()),
            "duplicate Gold Saucer challenge id '{}'",
            ch.id
        );
        assert_non_empty_bilingual(&format!("{label}.name"), &ch.name_en, &ch.name_zh);
        assert_non_empty_bilingual(&format!("{label}.summary"), &ch.summary_en, &ch.summary_zh);
        assert_non_empty_bilingual(
            &format!("{label}.opponent_name"),
            &ch.opponent_name_en,
            &ch.opponent_name_zh,
        );
        assert!(
            valid_gimmicks.contains(ch.gimmick.as_str()),
            "{label}: invalid gimmick '{}'",
            ch.gimmick
        );
        assert!(
            valid_strategies.contains(ch.opponent_strategy.as_str()),
            "{label}: unknown strategy '{}'",
            ch.opponent_strategy
        );
        assert!(
            valid_difficulties.contains(ch.default_difficulty.as_str()),
            "{label}: invalid difficulty '{}'",
            ch.default_difficulty
        );
        assert_numbered_non_token(&format!("{label}.reward"), ch.reward_card_id, cards);
        validate_deck(&ch.opponent_deck, cards)
            .unwrap_or_else(|e| panic!("{label}: opponent_deck invalid: {e}"));

        for &bonus_cid in &ch.bonus_player_hand {
            assert!(
                cards.contains(bonus_cid),
                "{label}: bonus_player_hand card #{bonus_cid} missing from 166-card catalog"
            );
        }

        let game = build_and_verify_opening_board(
            &label,
            &ch.opening_board,
            ch.bonus_player_hand.clone(),
            ch.no_turn_draw,
            cards,
        );
        assert_eq!(game.hands[0], ch.bonus_player_hand);
        assert_eq!(game.no_turn_draw, ch.no_turn_draw);

        if ch.id == "gs-high-ground" {
            for (r, row_tiles) in game.board.iter().enumerate() {
                assert_eq!(
                    row_tiles[2].tile_bonus, 2,
                    "gs-high-ground center column ({r},2) must have +2 tile_bonus"
                );
                assert_eq!(
                    row_tiles[2].owner, None,
                    "gs-high-ground center column ({r},2) must start neutral"
                );
            }
        }
    }
    assert_eq!(seen_challenge_ids, expected_challenge_ids);

    // 2. Validate all 3 survival gauntlets (3 + 4 + 5 = 12 rounds total)
    let expected_survival_rounds: HashMap<&str, usize> = [
        ("survival-boot-camp", 3),
        ("survival-extreme", 4),
        ("survival-nightmare", 5),
    ]
    .into_iter()
    .collect();
    let mut seen_survival_ids = HashSet::with_capacity(doc.survival.len());
    let mut total_rounds = 0usize;

    for surv in &doc.survival {
        let label = format!("survival:{}", surv.id);
        assert!(
            seen_survival_ids.insert(surv.id.as_str()),
            "duplicate survival id '{}'",
            surv.id
        );
        assert_non_empty_bilingual(&format!("{label}.name"), &surv.name_en, &surv.name_zh);
        assert_non_empty_bilingual(
            &format!("{label}.summary"),
            &surv.summary_en,
            &surv.summary_zh,
        );
        assert_numbered_non_token(&format!("{label}.reward"), surv.reward_card_id, cards);
        assert!(
            0 < surv.targets.bronze
                && surv.targets.bronze < surv.targets.silver
                && surv.targets.silver < surv.targets.gold,
            "{label}: targets must satisfy 0 < bronze < silver < gold (got {:?})",
            surv.targets
        );

        let expected_len = *expected_survival_rounds
            .get(surv.id.as_str())
            .unwrap_or_else(|| panic!("unexpected survival gauntlet id '{}'", surv.id));
        assert_eq!(
            surv.rounds.len(),
            expected_len,
            "{label}: expected {expected_len} rounds"
        );
        total_rounds += surv.rounds.len();

        for (idx, r) in surv.rounds.iter().enumerate() {
            let rlabel = format!("{label}:r{}", idx + 1);
            assert_eq!(r.round, idx + 1, "{rlabel}: non-sequential round index");
            assert_non_empty_bilingual(
                &format!("{rlabel}.opponent_name"),
                &r.opponent_name_en,
                &r.opponent_name_zh,
            );
            assert!(
                valid_strategies.contains(r.opponent_strategy.as_str()),
                "{rlabel}: unknown strategy '{}'",
                r.opponent_strategy
            );
            assert!(
                valid_difficulties.contains(r.difficulty.as_str()),
                "{rlabel}: invalid difficulty '{}'",
                r.difficulty
            );
            assert!(
                r.draw_at_start <= 5,
                "{rlabel}: unexpected draw_at_start {}",
                r.draw_at_start
            );
            if let Some(row) = r.bonus_draw_row {
                assert!(row < ROWS, "{rlabel}: bonus_draw_row {row} out of bounds");
            }
            validate_deck(&r.opponent_deck, cards)
                .unwrap_or_else(|e| panic!("{rlabel}: opponent_deck invalid: {e}"));

            if let Some(ref boss_id) = r.boss_id {
                assert!(
                    challengers.boss(boss_id).is_some(),
                    "{rlabel}: unknown boss_id '{boss_id}'"
                );
                assert!(
                    r.opening_board.is_some(),
                    "{rlabel}: boss round must specify opening_board"
                );
            }
            if let Some(ref board) = r.opening_board {
                let game = build_and_verify_opening_board(
                    &rlabel,
                    board,
                    Vec::new(),
                    r.no_turn_draw,
                    cards,
                );
                if surv.id == "survival-nightmare" && r.round == 5 {
                    assert_eq!(r.boss_id.as_deref(), Some(SHADOWBLOOD_QUEEN_ID));
                    assert_eq!(r.opponent_strategy, "queen");
                    let queen = game.board[SHADOWBLOOD_QUEEN_ROW][SHADOWBLOOD_QUEEN_COL]
                        .card
                        .as_ref()
                        .expect("Nightmare R5 must place Shadowblood Queen at B5 (1,4)");
                    assert_eq!(queen.id, SHADOWBLOOD_QUEEN_CARD_ID);
                    assert_eq!(queen.owner, Player::P2);
                }
            }
        }
    }

    assert_eq!(
        seen_survival_ids,
        expected_survival_rounds.keys().copied().collect()
    );
    assert_eq!(
        total_rounds, 12,
        "expected 12 total survival rounds across 3 gauntlets"
    );
}

#[test]
fn tournament_v1_shinra8_bracket_integrity() {
    let cards = CardCatalog::embedded();
    let challengers = ChallengerCatalog::embedded();
    let raw = read_workspace_file("assets/data/tournament.v1.json");
    let doc: TournamentFile =
        serde_json::from_str(&raw).expect("assets/data/tournament.v1.json must parse");

    assert_eq!(doc.schema_version, 1);
    assert_eq!(doc.rules_version, TURN_DRAW_RULES_VERSION);
    assert_eq!(doc.id, "shinra-8-championship");
    assert_non_empty_bilingual("tournament.name", &doc.name_en, &doc.name_zh);
    assert_eq!(doc.main_rounds, 5);
    assert_eq!(doc.total_rounds, 6);
    assert_eq!(doc.retries_per_round, 1);
    assert_eq!(doc.rounds.len(), 6);

    assert!(
        !doc.championship_reward_cards.is_empty(),
        "tournament must grant championship reward cards"
    );
    let mut reward_set = HashSet::with_capacity(doc.championship_reward_cards.len());
    for &cid in &doc.championship_reward_cards {
        assert!(
            reward_set.insert(cid),
            "duplicate tournament championship reward card #{cid}"
        );
        assert_numbered_non_token("tournament.championship_reward", cid, cards);
    }

    let valid_strategies: HashSet<&str> = challengers
        .strategies()
        .iter()
        .map(String::as_str)
        .collect();
    let valid_difficulties: HashSet<&str> = ["easy", "normal", "hard"].into_iter().collect();
    let expected_stages = [
        "round-1",
        "round-2",
        "round-3",
        "semifinal",
        "final",
        "exhibition",
    ];
    let mut seen_opponents = HashSet::with_capacity(doc.rounds.len());

    for (idx, r) in doc.rounds.iter().enumerate() {
        let label = format!("tournament:r{}", idx + 1);
        assert_eq!(r.round, idx + 1, "{label}: unexpected round number");
        assert_eq!(
            r.stage, expected_stages[idx],
            "{label}: unexpected stage '{}'",
            r.stage
        );
        assert_eq!(r.is_exhibition, idx == 5, "{label}: is_exhibition mismatch");
        assert!(
            !r.opponent_id.trim().is_empty() && seen_opponents.insert(r.opponent_id.as_str()),
            "{label}: empty or duplicate opponent_id '{}'",
            r.opponent_id
        );
        assert_non_empty_bilingual(&format!("{label}.stage"), &r.stage_en, &r.stage_zh);
        assert_non_empty_bilingual(
            &format!("{label}.opponent_name"),
            &r.opponent_name_en,
            &r.opponent_name_zh,
        );
        assert!(
            valid_strategies.contains(r.opponent_strategy.as_str()),
            "{label}: unknown strategy '{}'",
            r.opponent_strategy
        );
        assert!(
            valid_difficulties.contains(r.difficulty.as_str()),
            "{label}: invalid difficulty '{}'",
            r.difficulty
        );
        validate_deck(&r.opponent_deck, cards)
            .unwrap_or_else(|e| panic!("{label}: opponent_deck invalid: {e}"));
    }
}

#[test]
fn career_v1_ranks_deadlock_free_ladder_and_145_zero_dead_cards() {
    let cards = CardCatalog::embedded();
    let challengers = ChallengerCatalog::embedded();
    let puzzles = PuzzleCatalog::embedded();

    let career: CareerFile =
        serde_json::from_str(&read_workspace_file("assets/data/career.v1.json"))
            .expect("assets/data/career.v1.json must parse");
    let gs: GoldSaucerFile =
        serde_json::from_str(&read_workspace_file("assets/data/gold_saucer.v1.json"))
            .expect("assets/data/gold_saucer.v1.json must parse");
    let tournament: TournamentFile =
        serde_json::from_str(&read_workspace_file("assets/data/tournament.v1.json"))
            .expect("assets/data/tournament.v1.json must parse");

    assert_eq!(career.schema_version, 1);
    assert_eq!(career.rules_version, TURN_DRAW_RULES_VERSION);
    assert_eq!(career.total_numbered_cards, FULL_NUMBERED_COUNT);
    assert_eq!(career.total_max_copies, 230);
    assert!(career.free_play_unlocks_all);

    // 1. Starter deck & sideboard legality
    validate_deck(&career.starter_deck, cards)
        .expect("career starter_deck must pass validate_deck");
    assert_eq!(
        career.starter_sideboard.len(),
        6,
        "career starter_sideboard must contain 6 starter reserve cards"
    );
    let mut seen_sideboard = HashSet::with_capacity(career.starter_sideboard.len());
    for &cid in &career.starter_sideboard {
        assert!(
            seen_sideboard.insert(cid),
            "duplicate card #{cid} in starter_sideboard"
        );
        assert_numbered_non_token("career.starter_sideboard", cid, cards);
        assert_eq!(
            cards.get(cid).expect("valid card").rarity,
            Rarity::Standard,
            "starter_sideboard card #{cid} must be Standard rarity"
        );
    }

    // 2. 12 Blood Hunter ranks with strictly increasing point thresholds
    assert_eq!(career.blood_ranks.len(), 12);
    let mut seen_rank_keys = HashSet::with_capacity(12);
    let mut prev_points: Option<usize> = None;
    for (idx, rk) in career.blood_ranks.iter().enumerate() {
        let expected_rank = (idx + 1) as u32;
        assert_eq!(
            rk.rank, expected_rank,
            "blood_ranks must be numbered 1..=12"
        );
        assert!(
            !rk.key.trim().is_empty() && seen_rank_keys.insert(rk.key.as_str()),
            "empty or duplicate blood rank key '{}'",
            rk.key
        );
        assert_non_empty_bilingual(
            &format!("blood_rank:{expected_rank}"),
            &rk.title_en,
            &rk.title_zh,
        );
        if let Some(prev) = prev_points {
            assert!(
                rk.min_points > prev,
                "blood rank {} min_points ({}) must be strictly greater than rank {} ({prev})",
                rk.rank,
                rk.min_points,
                rk.rank - 1
            );
        } else {
            assert_eq!(rk.min_points, 0, "rank 1 must start at 0 points");
        }
        prev_points = Some(rk.min_points);
    }

    let rank_for_points = |pts: usize| -> u32 {
        let mut cur = 1u32;
        for rk in &career.blood_ranks {
            if pts >= rk.min_points {
                cur = rk.rank;
            }
        }
        cur
    };

    // 3. 9-region + Boss progressive unlock chain: acyclic, complete, and zero-deadlock
    assert_eq!(career.region_progression.len(), 10);
    let embedded_region_ids: HashSet<&str> = challengers
        .regions()
        .iter()
        .map(|r| r.id.as_str())
        .collect();
    let embedded_challenger_ids: HashSet<&str> = challengers
        .challengers()
        .iter()
        .map(|c| c.npc_id.as_str())
        .collect();

    let mut seen_region_ids = HashSet::with_capacity(10);
    let mut seen_ladder_npcs = HashSet::with_capacity(34);
    let mut standard_region_ids = HashSet::with_capacity(9);
    let mut boss_steps = 0usize;
    let mut prev_min_rank = 0u32;
    let mut prev_min_defeated = 0usize;

    for (idx, step) in career.region_progression.iter().enumerate() {
        assert_eq!(
            step.order,
            idx + 1,
            "region_progression order must be 1..=10"
        );
        assert!(
            seen_region_ids.insert(step.id.as_str()),
            "duplicate region_progression id '{}'",
            step.id
        );
        assert_non_empty_bilingual(&format!("region:{}", step.id), &step.name_en, &step.name_zh);
        assert!(
            step.min_rank >= prev_min_rank && step.min_defeated >= prev_min_defeated,
            "region '{}' unlock requirements regressed (possible cycle)",
            step.id
        );
        prev_min_rank = step.min_rank;
        prev_min_defeated = step.min_defeated;
        assert!(
            !step.challenger_ids.is_empty(),
            "region '{}' must contain at least one challenger",
            step.id
        );

        if step.is_boss {
            boss_steps += 1;
            assert_eq!(step.id, "boss");
            assert_eq!(step.challenger_ids, vec![SHADOWBLOOD_QUEEN_ID]);
            assert!(challengers.boss(SHADOWBLOOD_QUEEN_ID).is_some());
            assert!(seen_ladder_npcs.insert(SHADOWBLOOD_QUEEN_ID));
        } else {
            assert!(
                embedded_region_ids.contains(step.id.as_str()),
                "unknown region '{}' in career.v1.json",
                step.id
            );
            standard_region_ids.insert(step.id.as_str());
            for npc_id in &step.challenger_ids {
                let npc = challengers.challenger(npc_id).unwrap_or_else(|| {
                    panic!("unknown challenger '{npc_id}' in region '{}'", step.id)
                });
                assert_eq!(
                    npc.region, step.id,
                    "challenger '{npc_id}' belongs to region '{}', not '{}'",
                    npc.region, step.id
                );
                assert!(
                    seen_ladder_npcs.insert(npc_id.as_str()),
                    "duplicate challenger '{npc_id}' in region_progression"
                );
            }
        }
    }
    assert_eq!(boss_steps, 1);
    assert_eq!(standard_region_ids, embedded_region_ids);
    let mut expected_all_npcs = embedded_challenger_ids.clone();
    expected_all_npcs.insert(SHADOWBLOOD_QUEEN_ID);
    assert_eq!(seen_ladder_npcs, expected_all_npcs);

    // Fixed-point reachability simulation from 0 defeats / Rank 1 (proves zero deadlock)
    let mut unlocked_regions: HashSet<&str> = HashSet::new();
    let mut defeated_npcs: HashSet<&str> = HashSet::new();
    loop {
        let cur_defeated = defeated_npcs.len();
        let cur_rank = rank_for_points(cur_defeated);
        let mut progressed = false;

        for step in &career.region_progression {
            if unlocked_regions.contains(step.id.as_str()) {
                continue;
            }
            if cur_rank >= step.min_rank && cur_defeated >= step.min_defeated {
                unlocked_regions.insert(step.id.as_str());
                for npc_id in &step.challenger_ids {
                    defeated_npcs.insert(npc_id.as_str());
                }
                progressed = true;
            }
        }
        if !progressed {
            break;
        }
    }
    assert_eq!(
        unlocked_regions.len(),
        career.region_progression.len(),
        "career region progression deadlocked! unlocked={unlocked_regions:?}"
    );
    assert_eq!(defeated_npcs, expected_all_npcs);
    assert_eq!(
        rank_for_points(defeated_npcs.len()),
        12,
        "Blood Grandmaster (Rank 12) must be reachable via World Tour progression"
    );

    // 4. Simulate full Career collection closure: 145/145 numbered cards, 230/230 max copies, 0 dead cards
    let mut owned: BTreeMap<CardId, usize> = (NUMBERED_CARD_MIN..=NUMBERED_CARD_MAX)
        .map(|cid| (cid, 0usize))
        .collect();
    let mut grant_sources: BTreeMap<CardId, Vec<String>> = (NUMBERED_CARD_MIN..=NUMBERED_CARD_MAX)
        .map(|cid| (cid, Vec::new()))
        .collect();

    // Initial state: starter_deck + starter_sideboard
    for &cid in &career.starter_deck {
        let cap = max_copies_for_rarity(cards.get(cid).expect("valid starter card").rarity);
        let entry = owned.get_mut(&cid).expect("numbered card");
        *entry = (*entry + 1).min(cap);
    }
    for &cid in &career.starter_sideboard {
        let cap = max_copies_for_rarity(cards.get(cid).expect("valid sideboard card").rarity);
        owned.insert(cid, cap);
    }
    for (&cid, &count) in &owned {
        if count > 0 {
            grant_sources
                .get_mut(&cid)
                .expect("numbered")
                .push("starter".into());
        }
    }

    // Starter deck must be immediately playable at 0 wins, while Boss reward #145 starts locked
    let mut starter_needed: HashMap<CardId, usize> = HashMap::new();
    for &cid in &career.starter_deck {
        *starter_needed.entry(cid).or_insert(0) += 1;
    }
    for (cid, need) in starter_needed {
        assert!(
            owned[&cid] >= need,
            "starter_deck card #{cid} needs {need} copies, but initial collection only has {}",
            owned[&cid]
        );
    }
    assert_eq!(
        owned[&SHADOWBLOOD_QUEEN_CARD_ID], 0,
        "#145 Shadowblood Queen must be locked at Career start"
    );

    // Cross-validate and apply all 66 unlock grants
    let gs_challenge_ids: HashSet<&str> = gs.challenges.iter().map(|c| c.id.as_str()).collect();
    let gs_survival_ids: HashSet<&str> = gs.survival.iter().map(|s| s.id.as_str()).collect();
    let mut seen_grants: HashSet<(&str, &str)> = HashSet::with_capacity(career.unlock_grants.len());
    let mut kind_counts: HashMap<&str, usize> = HashMap::new();

    for grant in &career.unlock_grants {
        let label = format!("grant:{}:{}", grant.kind, grant.target_id);
        assert!(
            seen_grants.insert((grant.kind.as_str(), grant.target_id.as_str())),
            "duplicate unlock grant {label}"
        );
        *kind_counts.entry(grant.kind.as_str()).or_insert(0) += 1;

        match grant.kind.as_str() {
            "challenger" => assert!(
                challengers.challenger(&grant.target_id).is_some(),
                "{label}: unknown challenger target_id"
            ),
            "boss" => assert!(
                challengers.boss(&grant.target_id).is_some(),
                "{label}: unknown boss target_id"
            ),
            "tournament" => assert_eq!(
                grant.target_id, tournament.id,
                "{label}: unknown tournament target_id"
            ),
            "carnival" => assert!(
                puzzles.get(&grant.target_id).is_some(),
                "{label}: unknown Card Carnival puzzle target_id"
            ),
            "gold_saucer" => assert!(
                gs_challenge_ids.contains(grant.target_id.as_str()),
                "{label}: unknown Gold Saucer challenge target_id"
            ),
            "survival" => assert!(
                gs_survival_ids.contains(grant.target_id.as_str()),
                "{label}: unknown Gold Saucer survival target_id"
            ),
            other => panic!("unknown unlock_grants kind '{other}'"),
        }

        assert!(
            !grant.cards.is_empty(),
            "{label}: cards list must not be empty"
        );
        if let Some(rid) = grant.reward_card_id {
            assert_numbered_non_token(&format!("{label}.reward_card_id"), rid, cards);
            assert!(
                grant.cards.contains(&rid),
                "{label}: reward_card_id #{rid} missing from cards list"
            );
        }
        for &bcid in &grant.booster_cards {
            assert_numbered_non_token(&format!("{label}.booster_cards"), bcid, cards);
            assert!(
                grant.cards.contains(&bcid),
                "{label}: booster card #{bcid} missing from cards list"
            );
        }

        for &cid in &grant.cards {
            assert_numbered_non_token(&label, cid, cards);
            let cap = max_copies_for_rarity(cards.get(cid).expect("valid card").rarity);
            owned.insert(cid, cap);
            grant_sources
                .get_mut(&cid)
                .expect("numbered")
                .push(label.clone());
        }
    }

    assert_eq!(kind_counts.get("challenger"), Some(&33));
    assert_eq!(kind_counts.get("boss"), Some(&1));
    assert_eq!(kind_counts.get("tournament"), Some(&1));
    assert_eq!(kind_counts.get("carnival"), Some(&22));
    assert_eq!(kind_counts.get("gold_saucer"), Some(&6));
    assert_eq!(kind_counts.get("survival"), Some(&3));
    assert_eq!(career.unlock_grants.len(), 66);

    let mut missing_or_undercapped = Vec::new();
    let mut unsourced = Vec::new();
    let mut expected_total_copies = 0usize;
    let mut actual_total_copies = 0usize;

    for cid in NUMBERED_CARD_MIN..=NUMBERED_CARD_MAX {
        let def = cards.get(cid).expect("145 numbered cards must exist");
        let cap = max_copies_for_rarity(def.rarity);
        expected_total_copies += cap;
        let got = owned[&cid];
        actual_total_copies += got;
        if got != cap {
            missing_or_undercapped.push((cid, got, cap));
        }
        if grant_sources[&cid].is_empty() {
            unsourced.push(cid);
        }
    }

    assert!(
        missing_or_undercapped.is_empty(),
        "Career has dead or under-capped cards (id, owned, cap): {missing_or_undercapped:?}"
    );
    assert!(
        unsourced.is_empty(),
        "Career has cards with zero unlock sources: {unsourced:?}"
    );
    assert_eq!(expected_total_copies, 230);
    assert_eq!(actual_total_copies, 230);
}

#[test]
fn banter_v1_covers_all_challengers_boss_and_tournament_opponents() {
    let challengers = ChallengerCatalog::embedded();
    let tournament: TournamentFile =
        serde_json::from_str(&read_workspace_file("assets/data/tournament.v1.json"))
            .expect("assets/data/tournament.v1.json must parse");
    let banter: BanterFile =
        serde_json::from_str(&read_workspace_file("assets/data/banter.v1.json"))
            .expect("assets/data/banter.v1.json must parse");

    assert_eq!(banter.schema_version, 1);
    assert_eq!(banter.entry_count, banter.entries.len());

    let mut required_ids: HashSet<&str> = HashSet::new();
    for npc in challengers.challengers() {
        required_ids.insert(npc.npc_id.as_str());
    }
    for boss in challengers.bosses() {
        required_ids.insert(boss.npc_id.as_str());
    }
    for round in &tournament.rounds {
        required_ids.insert(round.opponent_id.as_str());
    }

    let mut missing: Vec<&str> = required_ids
        .iter()
        .copied()
        .filter(|id| !banter.entries.contains_key(*id))
        .collect();
    missing.sort_unstable();
    assert!(
        missing.is_empty(),
        "assets/data/banter.v1.json is missing required opponent entries: {missing:?}"
    );

    // Every entry must provide complete non-empty bilingual (zh-CN + en) dialogue lines
    for (opp_id, locales) in &banter.entries {
        let zh = locales
            .get("zh-CN")
            .unwrap_or_else(|| panic!("banter['{opp_id}'] missing 'zh-CN' locale"));
        let en = locales
            .get("en")
            .unwrap_or_else(|| panic!("banter['{opp_id}'] missing 'en' locale"));

        assert_non_empty_bilingual(&format!("banter[{opp_id}].intro"), &en.intro, &zh.intro);
        assert_non_empty_bilingual(
            &format!("banter[{opp_id}].player_win"),
            &en.player_win,
            &zh.player_win,
        );
        assert_non_empty_bilingual(
            &format!("banter[{opp_id}].player_loss"),
            &en.player_loss,
            &zh.player_loss,
        );
    }
}
