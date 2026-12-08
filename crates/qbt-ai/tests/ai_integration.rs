// SPDX-License-Identifier: GPL-3.0-only
//! Integration tests for `qbt-ai` covering Easy / Normal / Hard, hidden-information
//! invariance, node budget enforcement, Hard 2-ply counterplay avoidance, death-generated
//! token & turn-draw reply hypotheses, rule-resolution rejection, and 166-card self-play.

use qbt_ai::{
    BotAction, BotDifficulty, BotOptions, MAX_BOT_NODES, MIN_BOT_NODES, RESPONSE_POOL,
    decide_with_catalog, public_seed_from_view,
};
use qbt_core::{
    CardCatalog, CardId, EngineError, EventType, Game, Mulberry32, Phase, Player, Position,
    PositionTile, Rarity, RulesVersion, create_game_with_catalog, create_position_with_catalog,
    legal_moves_with_catalog, mulligan, observe_game, outcome_with_catalog, pass_with_catalog,
    play_with_catalog, score_breakdown_with_catalog,
};
use std::sync::OnceLock;

const CARDS_V1_JSON: &str = include_str!("../../../assets/data/cards.v1.json");
const ALL_DIFFICULTIES: [BotDifficulty; 3] = [
    BotDifficulty::Easy,
    BotDifficulty::Normal,
    BotDifficulty::Hard,
];

fn full_catalog() -> &'static CardCatalog {
    static CATALOG: OnceLock<CardCatalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let cat = CardCatalog::from_json_str(CARDS_V1_JSON)
            .expect("assets/data/cards.v1.json must parse cleanly");
        cat.validate_full_166()
            .expect("catalog must contain all 145 numbered + 21 token cards");
        cat
    })
}

fn apply_action(
    game: &mut Game,
    player: Player,
    action: BotAction,
    catalog: &CardCatalog,
) -> Result<(), EngineError> {
    match action {
        BotAction::Pass => pass_with_catalog(game, player, catalog),
        BotAction::Play(m) => play_with_catalog(game, player, m.hand_index, m.row, m.col, catalog),
    }
}

fn mirror_col(player: Player, col: usize) -> usize {
    match player {
        Player::P1 => col,
        Player::P2 => 4 - col,
    }
}

#[test]
fn response_pool_cards_all_exist_in_full_166_catalog() {
    let catalog = full_catalog();
    assert_eq!(RESPONSE_POOL, [1, 7, 8, 13, 20, 26, 39, 51]);
    for id in RESPONSE_POOL {
        assert!(
            catalog.contains(id),
            "RESPONSE_POOL card #{id} must exist in full catalog"
        );
    }
}

#[test]
fn both_players_identify_entry_damage_and_mirrored_winning_lane() {
    let catalog = full_catalog();
    for player in [Player::P1, Player::P2] {
        let enemy = player.opponent();
        let mut hands = [Vec::new(), Vec::new()];
        hands[player.index()] = vec![20, 7];
        let pos = Position {
            turn: Some(player),
            hands,
            board: Some(vec![
                PositionTile::pawn(0, mirror_col(player, 0), player, 1),
                PositionTile::card(0, mirror_col(player, 1), enemy, 7),
            ]),
            ..Default::default()
        };
        let game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog).unwrap();
        let view = observe_game(&game, player);

        for difficulty in [BotDifficulty::Normal, BotDifficulty::Hard] {
            let decision = decide_with_catalog(
                &view,
                catalog,
                BotOptions::new(difficulty).with_seed(7).with_explain(true),
            );
            assert_eq!(
                decision.action,
                BotAction::Play(qbt_core::Move {
                    hand_index: 0,
                    row: 0,
                    col: mirror_col(player, 0),
                }),
                "player {player:?} on {difficulty:?} should play #20 to destroy enemy #7"
            );
            assert!(decision.candidates.is_some());

            let mut after = game.clone();
            apply_action(&mut after, player, decision.action, catalog).unwrap();
            assert_eq!(
                outcome_with_catalog(&after, catalog).scores[player.index()],
                3
            );
            assert!(
                after
                    .events
                    .iter()
                    .any(|e| e.kind == EventType::CardDestroyed)
            );
        }
    }
}

#[test]
fn all_difficulties_return_executable_decisions_for_complex_mechanics() {
    let catalog = full_catalog();
    for player in [Player::P1, Player::P2] {
        let enemy = player.opponent();
        let mut hands = [Vec::new(), Vec::new()];
        hands[player.index()] = vec![51, 59, 26, 10, 1010, 27];
        hands[enemy.index()] = vec![7];
        let pos = Position {
            turn: Some(player),
            hands,
            decks: Some([vec![7], vec![8]]),
            board: Some(vec![
                PositionTile::card(1, mirror_col(player, 1), player, 41),
                PositionTile::card(2, mirror_col(player, 0), player, 13),
                PositionTile::card(0, mirror_col(player, 1), enemy, 7),
                PositionTile::pawn(1, mirror_col(player, 0), player, 3),
            ]),
            ..Default::default()
        };
        let game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog).unwrap();
        let view = observe_game(&game, player);

        for difficulty in ALL_DIFFICULTIES {
            let decision = decide_with_catalog(
                &view,
                catalog,
                BotOptions::new(difficulty)
                    .with_seed(42)
                    .with_max_nodes(120),
            );
            assert_eq!(decision.difficulty, difficulty);
            assert!(decision.stats.nodes <= 120);
            assert!(decision.candidates.is_none());

            let mut after = game.clone();
            apply_action(&mut after, player, decision.action, catalog)
                .expect("AI action must always be executable");
            if let BotAction::Play(m) = decision.action {
                assert!(legal_moves_with_catalog(&game, player, catalog).contains(&m));
            }
        }
    }
}

#[test]
fn hidden_information_invariance_across_all_difficulties() {
    let catalog = full_catalog();
    let pos = Position {
        hands: [vec![20, 7], vec![145, 51]],
        decks: Some([vec![13, 7], vec![1, 8]]),
        board: Some(vec![
            PositionTile::pawn(1, 0, Player::P1, 3),
            PositionTile::pawn(1, 4, Player::P2, 3),
        ]),
        ..Default::default()
    };
    let game_a = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog).unwrap();
    let mut game_b = game_a.clone();
    // Mutate every hidden piece of state: opponent hand IDs, both decks, match RNG seed, events.
    game_b.hands[1] = vec![39, 26];
    game_b.decks = [vec![145, 107], vec![96, 88]];
    game_b.seed = 987_654;
    game_b.events.clear();

    let view_a = observe_game(&game_a, Player::P1);
    let view_b = observe_game(&game_b, Player::P1);
    assert_eq!(view_a, view_b);
    assert_eq!(
        public_seed_from_view(&view_a),
        public_seed_from_view(&view_b)
    );

    for difficulty in ALL_DIFFICULTIES {
        let opts = BotOptions::new(difficulty).with_seed(5).with_explain(true);
        let dec_a = decide_with_catalog(&view_a, catalog, opts);
        let dec_b = decide_with_catalog(&view_b, catalog, opts);
        assert_eq!(
            dec_a, dec_b,
            "{difficulty:?} decision must be identical when public state is identical"
        );
    }
}

#[test]
fn all_difficulties_close_winning_match_with_consecutive_pass_including_bonuses() {
    let catalog = full_catalog();
    // Card #53 has a lane bonus when winning its row.
    let pos = Position {
        passes: Some(1),
        hands: [vec![7], vec![8]],
        board: Some(vec![
            PositionTile::card(0, 0, Player::P1, 53),
            PositionTile::card(0, 4, Player::P2, 7),
            PositionTile::pawn(1, 0, Player::P1, 3),
        ]),
        ..Default::default()
    };
    let game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog).unwrap();
    let view = observe_game(&game, Player::P1);

    for difficulty in ALL_DIFFICULTIES {
        for max_nodes in [1, 64, 256] {
            let decision = decide_with_catalog(
                &view,
                catalog,
                BotOptions::new(difficulty)
                    .with_seed(11)
                    .with_max_nodes(max_nodes),
            );
            assert_eq!(
                decision.action,
                BotAction::Pass,
                "{difficulty:?} (max_nodes={max_nodes}) must close win with PASS"
            );
            assert_eq!(decision.reason, "连续 PASS 可以锁定胜局");
            assert!(!decision.stats.exhausted);
        }
    }
}

#[test]
fn hard_avoids_dangerous_public_counterplay_that_normal_ignores() {
    let catalog = full_catalog();
    let pos = Position {
        hands: [vec![11], vec![5]],
        board: Some(vec![
            PositionTile::pawn(0, 1, Player::P1, 2),
            PositionTile::pawn(1, 0, Player::P1, 2),
            PositionTile::pawn(0, 2, Player::P2, 2),
            PositionTile::card(0, 4, Player::P2, 20),
        ]),
        ..Default::default()
    };
    let game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog).unwrap();
    let view = observe_game(&game, Player::P1);

    let normal = decide_with_catalog(
        &view,
        catalog,
        BotOptions::new(BotDifficulty::Normal).with_seed(5),
    );
    let hard = decide_with_catalog(
        &view,
        catalog,
        BotOptions::new(BotDifficulty::Hard)
            .with_seed(5)
            .with_explain(true),
    );

    match normal.action {
        BotAction::Play(m) => assert_eq!(m.row, 0, "Normal should greedily take row 0"),
        BotAction::Pass => panic!("Normal should play a card"),
    }
    match hard.action {
        BotAction::Play(m) => {
            assert_eq!(
                m.row, 1,
                "Hard should avoid row 0 counterplay and play row 1"
            )
        }
        BotAction::Pass => panic!("Hard should play row 1"),
    }
    assert_eq!(hard.stats.depth, 2);
    let candidates = hard
        .candidates
        .expect("explain=true must return candidates");
    assert!(candidates.iter().any(|c| c.replies > 0));
}

#[test]
fn hard_includes_death_generated_opposing_token_response_when_enemy_hand_empty() {
    let catalog = full_catalog();
    let pos = Position {
        hands: [vec![20], vec![]],
        board: Some(vec![
            PositionTile::pawn(0, 0, Player::P1, 1),
            PositionTile::card(0, 1, Player::P2, 40),
            PositionTile::pawn(1, 4, Player::P2, 1),
        ]),
        ..Default::default()
    };
    let game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog).unwrap();
    let view = observe_game(&game, Player::P1);
    assert_eq!(view.enemy_hand_count, 0);

    let decision = decide_with_catalog(
        &view,
        catalog,
        BotOptions::new(BotDifficulty::Hard)
            .with_seed(7)
            .with_explain(true),
    );
    let candidates = decision.candidates.expect("explain=true");
    let attack = candidates
        .iter()
        .find(|c| matches!(c.action, BotAction::Play(_)))
        .expect("attack candidate must exist");
    assert!(
        attack.replies > 1,
        "Hard must evaluate enemy's death-generated token replies, got {}",
        attack.replies
    );
}

#[test]
fn hard_models_turn_draw_into_empty_opposing_hand_via_public_pool_only() {
    let catalog = full_catalog();
    let pos = Position {
        hands: [vec![7], vec![]],
        decks: Some([vec![], vec![145]]),
        board: Some(vec![
            PositionTile::pawn(1, 0, Player::P1, 1),
            PositionTile::pawn(1, 4, Player::P2, 1),
        ]),
        ..Default::default()
    };
    let game_a = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog).unwrap();
    let mut game_b = game_a.clone();
    game_b.decks[1] = vec![51];

    let opts = BotOptions::new(BotDifficulty::Hard)
        .with_seed(66)
        .with_explain(true);
    let dec_a = decide_with_catalog(&observe_game(&game_a, Player::P1), catalog, opts);
    let dec_b = decide_with_catalog(&observe_game(&game_b, Player::P1), catalog, opts);

    assert_eq!(dec_a, dec_b);
    let candidates = dec_a.candidates.expect("explain=true");
    let play_cand = candidates
        .iter()
        .find(|c| matches!(c.action, BotAction::Play(_)))
        .expect("play candidate must exist");
    assert!(
        play_cand.replies > 1,
        "Hard must model enemy turn-draw replies from RESPONSE_POOL"
    );
}

#[test]
fn large_branching_factor_strictly_obeys_node_budget_and_is_deterministic() {
    let catalog = full_catalog();
    let all_numbered: Vec<CardId> = catalog.playable_ids().to_vec();
    let mut board = Vec::with_capacity(15);
    for r in 0..3 {
        for c in 0..5 {
            board.push(PositionTile::pawn(r, c, Player::P1, 3));
        }
    }
    let pos = Position {
        hands: [all_numbered, vec![7]],
        board: Some(board),
        ..Default::default()
    };
    let game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog).unwrap();
    let view = observe_game(&game, Player::P1);

    for difficulty in ALL_DIFFICULTIES {
        for raw_budget in [0, 1, 7, 31, 64, 256, 512, 1024] {
            let expected_max = raw_budget.clamp(MIN_BOT_NODES, MAX_BOT_NODES);
            let opts = BotOptions::new(difficulty)
                .with_seed(701)
                .with_max_nodes(raw_budget);
            let decision = decide_with_catalog(&view, catalog, opts);
            assert_eq!(decision.stats.max_nodes, expected_max);
            assert!(
                decision.stats.nodes <= expected_max,
                "{difficulty:?} exceeded budget: {} > {expected_max}",
                decision.stats.nodes
            );

            let repeat = decide_with_catalog(&view, catalog, opts);
            assert_eq!(decision, repeat, "search must be deterministic");

            let mut after = game.clone();
            apply_action(&mut after, Player::P1, decision.action, catalog)
                .expect("budget-truncated action must still be legal");
        }
    }
}

#[test]
fn empty_hand_and_no_legal_moves_pass_cleanly() {
    let catalog = full_catalog();
    let pos = Position {
        passes: Some(1),
        hands: [vec![], vec![]],
        board: Some(vec![]),
        ..Default::default()
    };
    let game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog).unwrap();
    let view = observe_game(&game, Player::P1);

    for difficulty in ALL_DIFFICULTIES {
        let decision = decide_with_catalog(&view, catalog, BotOptions::new(difficulty));
        assert_eq!(decision.action, BotAction::Pass);
        assert_eq!(decision.reason, "当前手牌无合法出牌，PASS");
        assert!(!decision.stats.exhausted);

        let mut after = game.clone();
        apply_action(&mut after, Player::P1, decision.action, catalog).unwrap();
        assert_eq!(after.phase, Phase::Finished);
    }
}

#[test]
fn unstable_aura_rejection_reports_resolution_failure_and_exhaustion() {
    let catalog = full_catalog();
    let pos = Position {
        turn: Some(Player::P2),
        hands: [vec![], vec![66]],
        board: Some(vec![
            PositionTile::card(0, 2, Player::P1, 66).with_permanent_delta(-1),
            PositionTile::card(2, 2, Player::P2, 13),
            PositionTile::pawn(1, 2, Player::P2, 2),
        ]),
        ..Default::default()
    };
    let game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog).unwrap();

    // Confirm engine itself rejects the unstable aura move atomically.
    let mut probe = game.clone();
    assert_eq!(
        play_with_catalog(&mut probe, Player::P2, 0, 1, 2, catalog),
        Err(EngineError::UnstableAura)
    );
    assert_eq!(probe, game);

    let view = observe_game(&game, Player::P2);
    for difficulty in ALL_DIFFICULTIES {
        let decision =
            decide_with_catalog(&view, catalog, BotOptions::new(difficulty).with_seed(1));
        assert_eq!(decision.action, BotAction::Pass);
        assert_eq!(decision.stats.rejected, 1);
        assert_eq!(decision.stats.resolution_failures, 1);
        assert!(decision.stats.exhausted);
    }
}

#[test]
fn easy_is_deterministic_per_seed_and_varies_across_seeds() {
    let catalog = full_catalog();
    let pos = Position {
        hands: [vec![1, 7, 8, 13, 20], vec![1]],
        board: Some(vec![
            PositionTile::pawn(0, 0, Player::P1, 2),
            PositionTile::pawn(1, 0, Player::P1, 2),
            PositionTile::pawn(2, 0, Player::P1, 2),
        ]),
        ..Default::default()
    };
    let game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog).unwrap();
    let view = observe_game(&game, Player::P1);

    let d1 = decide_with_catalog(
        &view,
        catalog,
        BotOptions::new(BotDifficulty::Easy).with_seed(10),
    );
    let d1_again = decide_with_catalog(
        &view,
        catalog,
        BotOptions::new(BotDifficulty::Easy).with_seed(10),
    );
    assert_eq!(d1, d1_again);
    assert_eq!(d1.stats.nodes, 1);
    assert_eq!(d1.stats.depth, 1);

    let mut distinct = std::collections::HashSet::new();
    for seed in 1..=20 {
        let d = decide_with_catalog(
            &view,
            catalog,
            BotOptions::new(BotDifficulty::Easy).with_seed(seed),
        );
        if let BotAction::Play(m) = d.action {
            distinct.insert((m.hand_index, m.row, m.col));
        }
    }
    assert!(
        distinct.len() > 1,
        "Easy should choose varied legal actions across different seeds"
    );
}

fn build_random_valid_deck(catalog: &CardCatalog, rng: &mut Mulberry32) -> Vec<CardId> {
    let mut pool = Vec::new();
    for card in catalog.playable_cards() {
        let max_copies = match card.rarity {
            Rarity::Legendary => 1,
            Rarity::Standard => 2,
            Rarity::Token => 0,
        };
        for _ in 0..max_copies {
            pool.push(card.id);
        }
    }
    rng.shuffle(&mut pool);
    pool.truncate(15);
    pool
}

#[test]
fn full_166_card_random_and_preset_matches_complete_without_panic() {
    let catalog = full_catalog();
    let mut rng = Mulberry32::new(2026_0201);

    // 1. Official preset matches covering all three difficulties & both first players.
    let presets = catalog.presets();
    assert!(!presets.is_empty(), "official presets must exist");
    let matchups = [
        (
            BotDifficulty::Easy,
            BotDifficulty::Normal,
            Player::P1,
            RulesVersion::TurnDrawV1,
        ),
        (
            BotDifficulty::Normal,
            BotDifficulty::Hard,
            Player::P2,
            RulesVersion::TurnDrawV1,
        ),
        (
            BotDifficulty::Hard,
            BotDifficulty::Easy,
            Player::P1,
            RulesVersion::LegacyM3V1,
        ),
    ];

    for (idx, (p1_diff, p2_diff, first_player, rules)) in matchups.into_iter().enumerate() {
        let deck_a = &presets[idx % presets.len()].cards;
        let deck_b = &presets[(idx + 1) % presets.len()].cards;
        let mut game = create_game_with_catalog(
            [deck_a.as_slice(), deck_b.as_slice()],
            701 + idx as u32,
            first_player,
            rules,
            catalog,
        )
        .unwrap();
        mulligan(&mut game, Player::P1, &[]).unwrap();
        mulligan(&mut game, Player::P2, &[]).unwrap();

        let mut turns = 0;
        while game.phase == Phase::Playing && turns < 120 {
            let current = game.turn;
            let diff = if current == Player::P1 {
                p1_diff
            } else {
                p2_diff
            };
            let view = observe_game(&game, current);
            let decision = decide_with_catalog(
                &view,
                catalog,
                BotOptions::for_view(&view, diff).with_max_nodes(64),
            );
            assert!(decision.stats.nodes <= 64);
            apply_action(&mut game, current, decision.action, catalog)
                .expect("AI decision in preset match must be legal");
            turns += 1;
        }
        assert_eq!(
            game.phase,
            Phase::Finished,
            "preset match #{idx} must finish"
        );
        let out = outcome_with_catalog(&game, catalog);
        let bd = score_breakdown_with_catalog(&game, catalog);
        let p1_sum: i64 = bd.awards.iter().map(|r| r[0]).sum();
        let p2_sum: i64 = bd.awards.iter().map(|r| r[1]).sum();
        assert_eq!([p1_sum, p2_sum], out.scores);
    }

    // 2. Randomized 15-card decks drawn across the full 145-card playable pool (spawning tokens too).
    for match_idx in 0..8 {
        let deck_p1 = build_random_valid_deck(catalog, &mut rng);
        let deck_p2 = build_random_valid_deck(catalog, &mut rng);
        let first = if match_idx % 2 == 0 {
            Player::P1
        } else {
            Player::P2
        };
        let mut game = create_game_with_catalog(
            [deck_p1.as_slice(), deck_p2.as_slice()],
            10_000 + match_idx as u32,
            first,
            RulesVersion::TurnDrawV1,
            catalog,
        )
        .unwrap();
        mulligan(&mut game, Player::P1, &[]).unwrap();
        mulligan(&mut game, Player::P2, &[]).unwrap();

        let mut turns = 0;
        while game.phase == Phase::Playing && turns < 140 {
            let current = game.turn;
            let diff = ALL_DIFFICULTIES[(match_idx + turns) % ALL_DIFFICULTIES.len()];
            let view = observe_game(&game, current);
            let decision =
                decide_with_catalog(&view, catalog, BotOptions::new(diff).with_max_nodes(48));
            assert!(decision.stats.nodes <= 48);
            apply_action(&mut game, current, decision.action, catalog)
                .expect("AI decision in random 166-card match must be executable");
            turns += 1;
        }
        assert_eq!(
            game.phase,
            Phase::Finished,
            "random 166-card match #{match_idx} must finish within 140 turns"
        );
    }
}
