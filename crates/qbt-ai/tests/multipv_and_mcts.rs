// SPDX-License-Identifier: GPL-3.0-only
//! Wave 12 (`W12-C1`) integration tests covering:
//! - `analyze_top_moves` (Multi-PV monotonic sorting, legality, PASS comparison, tactical tags,
//!   expected reply preview, and strict `BotView` hidden-information invariance);
//! - Determinized `IS-MCTS` (`SearchMode::IsMcts`: determinism, hidden-information invariance,
//!   strict `max_nodes` budget control, tactical sanity, rule rejection handling, and full
//!   166-card self-play with zero panics).

use qbt_ai::{
    BotAction, BotDifficulty, BotOptions, BotStrategy, MAX_BOT_NODES, MIN_BOT_NODES, SearchMode,
    TacticalTag, analyze_top_moves, decide_with_catalog,
};
use qbt_core::{
    CardCatalog, CardId, Game, Move, Mulberry32, Phase, Player, Position, PositionTile, Rarity,
    RulesVersion, create_game_with_catalog, create_position_with_catalog, legal_moves_with_catalog,
    mulligan, observe_game, outcome_with_catalog, pass_with_catalog, play_with_catalog,
    score_breakdown_with_catalog,
};

fn catalog() -> &'static CardCatalog {
    CardCatalog::embedded()
}

fn apply_action(game: &mut Game, player: Player, action: BotAction) {
    match action {
        BotAction::Pass => pass_with_catalog(game, player, catalog()).unwrap(),
        BotAction::Play(m) => {
            play_with_catalog(game, player, m.hand_index, m.row, m.col, catalog()).unwrap()
        }
    }
}

fn build_random_valid_deck(rng: &mut Mulberry32) -> Vec<CardId> {
    let mut pool = Vec::new();
    for card in catalog().playable_cards() {
        let copies = match card.rarity {
            Rarity::Legendary => 1,
            Rarity::Standard => 2,
            Rarity::Token => 0,
        };
        for _ in 0..copies {
            pool.push(card.id);
        }
    }
    rng.shuffle(&mut pool);
    pool.truncate(15);
    pool
}

#[test]
fn multipv_candidates_are_monotonically_sorted_legal_and_include_pass_comparison() {
    let pos = Position {
        hands: [vec![20, 7, 1, 13, 26], vec![1, 7]],
        board: Some(vec![
            PositionTile::pawn(0, 0, Player::P1, 2),
            PositionTile::pawn(1, 0, Player::P1, 2),
            PositionTile::pawn(2, 0, Player::P1, 1),
            PositionTile::card(0, 1, Player::P2, 7),
            PositionTile::pawn(1, 4, Player::P2, 2),
        ]),
        ..Default::default()
    };
    let game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog()).unwrap();
    let view = observe_game(&game, Player::P1);
    let legal = legal_moves_with_catalog(&game, Player::P1, catalog());

    let configs = [
        BotOptions::new(BotDifficulty::Normal)
            .with_seed(77)
            .with_search_mode(SearchMode::Heuristic),
        BotOptions::new(BotDifficulty::Hard)
            .with_seed(77)
            .with_max_nodes(180)
            .with_search_mode(SearchMode::Heuristic),
        BotOptions::new(BotDifficulty::Hard)
            .with_seed(77)
            .with_max_nodes(180)
            .with_search_mode(SearchMode::IsMcts),
    ];

    for opts in configs {
        let top = analyze_top_moves(&view, catalog(), opts, 5);
        assert_eq!(top.player, Player::P1);
        assert_eq!(top.top_n, 5);
        assert!(top.candidates.len() <= 5);
        assert!(!top.candidates.is_empty());
        assert!(top.total_evaluated >= top.candidates.len());
        assert!(top.stats.nodes <= top.stats.max_nodes);

        // PASS comparison entry is always present.
        let pass_eval = top.pass_eval.as_ref().expect("pass_eval must be present");
        assert_eq!(pass_eval.action, BotAction::Pass);
        assert!(pass_eval.tags.contains(&TacticalTag::Pass));

        // Strict monotonic non-increasing order by both `score` and `score_cp`.
        for window in top.candidates.windows(2) {
            assert!(
                window[0].score >= window[1].score,
                "scores not monotonically descending: {} < {}",
                window[0].score,
                window[1].score
            );
            assert!(
                window[0].score_cp >= window[1].score_cp,
                "score_cp not monotonically descending: {} < {}",
                window[0].score_cp,
                window[1].score_cp
            );
        }

        // Every candidate must be legal and executable.
        for cand in &top.candidates {
            if let BotAction::Play(m) = cand.action {
                assert!(legal.contains(&m), "illegal Multi-PV move {m:?}");
                assert_eq!(cand.card_id, Some(view.own_hand[m.hand_index]));
            }
            let mut trial = game.clone();
            apply_action(&mut trial, Player::P1, cand.action);
        }

        // On Hard / IS-MCTS, top non-terminal move should carry an expected reply preview.
        if opts.difficulty == BotDifficulty::Hard || opts.search_mode == SearchMode::IsMcts {
            assert!(
                top.candidates.iter().any(|c| c.expected_reply.is_some()),
                "expected at least one candidate with expected_reply preview for {:?}",
                opts.search_mode
            );
        }
    }

    // `top_n = 0` cleanly returns empty candidates while preserving `pass_eval`.
    let zero_top = analyze_top_moves(
        &view,
        catalog(),
        BotOptions::new(BotDifficulty::Normal).with_seed(77),
        0,
    );
    assert!(zero_top.candidates.is_empty());
    assert!(zero_top.pass_eval.is_some());
}

#[test]
fn multipv_tactical_tags_capture_destroy_laneflip_enhancement_and_winlock() {
    // 1. Entry damage (#20 destroying enemy #7) -> Destroy + LaneFlip + positive own delta.
    let destroy_pos = Position {
        hands: [vec![20, 1], vec![]],
        board: Some(vec![
            PositionTile::pawn(0, 0, Player::P1, 1),
            PositionTile::card(0, 1, Player::P2, 7),
        ]),
        ..Default::default()
    };
    let destroy_game =
        create_position_with_catalog(&destroy_pos, RulesVersion::TurnDrawV1, catalog()).unwrap();
    let destroy_top = analyze_top_moves(
        &observe_game(&destroy_game, Player::P1),
        catalog(),
        BotOptions::new(BotDifficulty::Normal).with_seed(7),
        5,
    );
    let best = &destroy_top.candidates[0];
    assert_eq!(
        best.action,
        BotAction::Play(Move {
            hand_index: 0,
            row: 0,
            col: 0,
        })
    );
    assert!(best.tags.contains(&TacticalTag::Destroy));
    assert!(best.tags.contains(&TacticalTag::LaneFlip));
    assert!(best.own_score_delta > 0);
    assert!(best.opp_score_delta < 0);

    // 2. Enhancement move (#31 buffing adjacent ally #48) -> Enhancement tag.
    let enh_pos = Position {
        hands: [vec![31], vec![]],
        board: Some(vec![
            PositionTile::card(2, 0, Player::P1, 48),
            PositionTile::pawn(1, 0, Player::P1, 2),
        ]),
        ..Default::default()
    };
    let enh_game =
        create_position_with_catalog(&enh_pos, RulesVersion::TurnDrawV1, catalog()).unwrap();
    let enh_top = analyze_top_moves(
        &observe_game(&enh_game, Player::P1),
        catalog(),
        BotOptions::new(BotDifficulty::Normal).with_seed(7),
        5,
    );
    let play_cand = enh_top
        .candidates
        .iter()
        .find(|c| matches!(c.action, BotAction::Play(_)))
        .expect("enhancement play candidate");
    assert!(play_cand.tags.contains(&TacticalTag::Enhancement));

    // 3. Consecutive PASS locking win -> PASS ranks #1 with Pass + WinLock.
    let win_pos = Position {
        passes: Some(1),
        hands: [vec![1], vec![1]],
        board: Some(vec![
            PositionTile::card(0, 0, Player::P1, 53),
            PositionTile::card(0, 4, Player::P2, 7),
            PositionTile::pawn(1, 0, Player::P1, 1),
        ]),
        ..Default::default()
    };
    let win_game =
        create_position_with_catalog(&win_pos, RulesVersion::TurnDrawV1, catalog()).unwrap();
    let win_top = analyze_top_moves(
        &observe_game(&win_game, Player::P1),
        catalog(),
        BotOptions::new(BotDifficulty::Normal).with_seed(7),
        5,
    );
    assert_eq!(win_top.candidates[0].action, BotAction::Pass);
    assert!(win_top.candidates[0].tags.contains(&TacticalTag::Pass));
    assert!(win_top.candidates[0].tags.contains(&TacticalTag::WinLock));
}

#[test]
fn multipv_and_is_mcts_are_strictly_invariant_to_hidden_information_and_deterministic() {
    let pos = Position {
        hands: [vec![20, 7, 13, 1], vec![145, 51, 96]],
        decks: Some([vec![13, 7, 1], vec![1, 8, 26]]),
        board: Some(vec![
            PositionTile::pawn(0, 0, Player::P1, 2),
            PositionTile::pawn(1, 0, Player::P1, 2),
            PositionTile::card(0, 1, Player::P2, 7),
            PositionTile::pawn(1, 4, Player::P2, 2),
            PositionTile::pawn(2, 4, Player::P2, 1),
        ]),
        ..Default::default()
    };
    let game_a = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog()).unwrap();
    let mut game_b = game_a.clone();
    // Tamper with every hidden field: opponent hand IDs, both decks, match RNG seed, events.
    game_b.hands[1] = vec![39, 26, 86];
    game_b.decks = [vec![145, 107, 95], vec![96, 88, 72]];
    game_b.seed = 42_424_242;
    game_b.events.clear();

    let view_a = observe_game(&game_a, Player::P1);
    let view_b = observe_game(&game_b, Player::P1);
    assert_eq!(view_a, view_b);

    for mode in [SearchMode::Heuristic, SearchMode::IsMcts] {
        for strategy in [BotStrategy::Neutral, BotStrategy::Nene, BotStrategy::Queen] {
            let opts = BotOptions::new(BotDifficulty::Hard)
                .with_seed(2026)
                .with_max_nodes(160)
                .with_explain(true)
                .with_strategy(strategy)
                .with_search_mode(mode);

            let d_a = decide_with_catalog(&view_a, catalog(), opts);
            let d_b = decide_with_catalog(&view_b, catalog(), opts);
            let d_repeat = decide_with_catalog(&view_a, catalog(), opts);
            assert_eq!(d_a, d_b, "{mode:?}/{strategy:?} leaked hidden info");
            assert_eq!(d_a, d_repeat, "{mode:?}/{strategy:?} was not deterministic");

            let top_a = analyze_top_moves(&view_a, catalog(), opts, 5);
            let top_b = analyze_top_moves(&view_b, catalog(), opts, 5);
            let top_repeat = analyze_top_moves(&view_a, catalog(), opts, 5);
            assert_eq!(top_a, top_b, "Multi-PV {mode:?} leaked hidden info");
            assert_eq!(top_a, top_repeat, "Multi-PV {mode:?} was not deterministic");
        }
    }
}

#[test]
fn is_mcts_strictly_obeys_node_budget_under_large_branching_factor() {
    let all_numbered: Vec<CardId> = catalog().playable_ids().to_vec();
    let mut board = Vec::with_capacity(15);
    for r in 0..3 {
        for c in 0..5 {
            board.push(PositionTile::pawn(r, c, Player::P1, 3));
        }
    }
    let pos = Position {
        hands: [all_numbered, vec![7, 20]],
        decks: Some([vec![1], vec![1]]),
        board: Some(board),
        ..Default::default()
    };
    let game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog()).unwrap();
    let view = observe_game(&game, Player::P1);

    for raw_budget in [0, 1, 7, 31, 64, 128, 256, 512, 999] {
        let expected_max = raw_budget.clamp(MIN_BOT_NODES, MAX_BOT_NODES);
        let opts = BotOptions::new(BotDifficulty::Hard)
            .with_seed(9001)
            .with_max_nodes(raw_budget)
            .with_search_mode(SearchMode::IsMcts);
        let dec = decide_with_catalog(&view, catalog(), opts);
        assert_eq!(dec.stats.max_nodes, expected_max);
        assert!(
            dec.stats.nodes <= expected_max,
            "IS-MCTS exceeded budget: {} > {expected_max}",
            dec.stats.nodes
        );
        // Repeat for determinism.
        assert_eq!(dec, decide_with_catalog(&view, catalog(), opts));

        let mut trial = game.clone();
        apply_action(&mut trial, Player::P1, dec.action);
    }
}

#[test]
fn is_mcts_finds_tactical_wins_closes_pass_and_handles_unstable_aura() {
    // 1. Entry damage for both P1 and P2.
    for player in [Player::P1, Player::P2] {
        let enemy = player.opponent();
        let col = |c: usize| if player == Player::P1 { c } else { 4 - c };
        let mut hands = [Vec::new(), Vec::new()];
        hands[player.index()] = vec![20, 7];
        let pos = Position {
            turn: Some(player),
            hands,
            board: Some(vec![
                PositionTile::pawn(0, col(0), player, 1),
                PositionTile::card(0, col(1), enemy, 7),
            ]),
            ..Default::default()
        };
        let game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog()).unwrap();
        let dec = decide_with_catalog(
            &observe_game(&game, player),
            catalog(),
            BotOptions::new(BotDifficulty::Hard)
                .with_seed(19)
                .with_max_nodes(96)
                .with_search_mode(SearchMode::IsMcts),
        );
        assert_eq!(
            dec.action,
            BotAction::Play(Move {
                hand_index: 0,
                row: 0,
                col: col(0),
            })
        );
    }

    // 2. Consecutive PASS locks win immediately.
    let win_pos = Position {
        passes: Some(1),
        hands: [vec![7], vec![8]],
        board: Some(vec![
            PositionTile::card(0, 0, Player::P1, 53),
            PositionTile::card(0, 4, Player::P2, 7),
            PositionTile::pawn(1, 0, Player::P1, 3),
        ]),
        ..Default::default()
    };
    let win_game =
        create_position_with_catalog(&win_pos, RulesVersion::TurnDrawV1, catalog()).unwrap();
    let win_dec = decide_with_catalog(
        &observe_game(&win_game, Player::P1),
        catalog(),
        BotOptions::new(BotDifficulty::Hard)
            .with_seed(5)
            .with_search_mode(SearchMode::IsMcts),
    );
    assert_eq!(win_dec.action, BotAction::Pass);
    assert_eq!(win_dec.reason, "连续 PASS 可以锁定胜局");

    // 3. Unstable aura is caught cleanly without panicking and reports exhaustion.
    let unstable_pos = Position {
        turn: Some(Player::P2),
        hands: [vec![], vec![66]],
        board: Some(vec![
            PositionTile::card(0, 2, Player::P1, 66).with_permanent_delta(-1),
            PositionTile::card(2, 2, Player::P2, 13),
            PositionTile::pawn(1, 2, Player::P2, 2),
        ]),
        ..Default::default()
    };
    let unstable_game =
        create_position_with_catalog(&unstable_pos, RulesVersion::TurnDrawV1, catalog()).unwrap();
    let unstable_dec = decide_with_catalog(
        &observe_game(&unstable_game, Player::P2),
        catalog(),
        BotOptions::new(BotDifficulty::Hard)
            .with_seed(1)
            .with_max_nodes(64)
            .with_search_mode(SearchMode::IsMcts),
    );
    assert_eq!(unstable_dec.action, BotAction::Pass);
    assert!(unstable_dec.stats.rejected >= 1);
    assert!(unstable_dec.stats.resolution_failures >= 1);
    assert!(unstable_dec.stats.exhausted);
}

#[test]
fn is_mcts_completes_full_166_card_preset_and_random_matches_without_panic() {
    let presets = catalog().presets();
    assert!(!presets.is_empty());

    // 1. Official preset matches: IS-MCTS vs Hard Heuristic, IS-MCTS vs IS-MCTS (with strategies).
    let matchups = [
        (
            SearchMode::IsMcts,
            BotStrategy::Neutral,
            SearchMode::Heuristic,
            BotStrategy::Neutral,
            Player::P1,
            RulesVersion::TurnDrawV1,
        ),
        (
            SearchMode::IsMcts,
            BotStrategy::Queen,
            SearchMode::IsMcts,
            BotStrategy::Zogan,
            Player::P2,
            RulesVersion::TurnDrawV1,
        ),
        (
            SearchMode::Heuristic,
            BotStrategy::Nene,
            SearchMode::IsMcts,
            BotStrategy::Isabelle,
            Player::P1,
            RulesVersion::LegacyM3V1,
        ),
    ];

    for (idx, (m1, s1, m2, s2, first, rules)) in matchups.into_iter().enumerate() {
        let deck_a = &presets[idx % presets.len()].cards;
        let deck_b = &presets[(idx + 2) % presets.len()].cards;
        let mut game = create_game_with_catalog(
            [deck_a.as_slice(), deck_b.as_slice()],
            12_000 + idx as u32,
            first,
            rules,
            catalog(),
        )
        .unwrap();
        mulligan(&mut game, Player::P1, &[]).unwrap();
        mulligan(&mut game, Player::P2, &[]).unwrap();

        let mut turns = 0;
        while game.phase == Phase::Playing && turns < 120 {
            let current = game.turn;
            let (mode, strategy) = if current == Player::P1 {
                (m1, s1)
            } else {
                (m2, s2)
            };
            let view = observe_game(&game, current);
            let opts = BotOptions::for_view(&view, BotDifficulty::Hard)
                .with_max_nodes(64)
                .with_strategy(strategy)
                .with_search_mode(mode);
            let dec = decide_with_catalog(&view, catalog(), opts);
            assert!(dec.stats.nodes <= 64);
            apply_action(&mut game, current, dec.action);
            turns += 1;
        }
        assert_eq!(game.phase, Phase::Finished, "preset match #{idx} must end");
        let out = outcome_with_catalog(&game, catalog());
        let bd = score_breakdown_with_catalog(&game, catalog());
        let p1_sum: i64 = bd.awards.iter().map(|r| r[0]).sum();
        let p2_sum: i64 = bd.awards.iter().map(|r| r[1]).sum();
        assert_eq!([p1_sum, p2_sum], out.scores);
    }

    // 2. Randomized 15-card decks across the full 145-card playable pool (+ 21 tokens).
    let mut rng = Mulberry32::new(2026_1208);
    for match_idx in 0..6 {
        let deck_p1 = build_random_valid_deck(&mut rng);
        let deck_p2 = build_random_valid_deck(&mut rng);
        let first = if match_idx % 2 == 0 {
            Player::P1
        } else {
            Player::P2
        };
        let mut game = create_game_with_catalog(
            [deck_p1.as_slice(), deck_p2.as_slice()],
            30_000 + match_idx as u32,
            first,
            RulesVersion::TurnDrawV1,
            catalog(),
        )
        .unwrap();
        mulligan(&mut game, Player::P1, &[]).unwrap();
        mulligan(&mut game, Player::P2, &[]).unwrap();

        let mut turns = 0;
        while game.phase == Phase::Playing && turns < 140 {
            let current = game.turn;
            let view = observe_game(&game, current);
            let opts = BotOptions::new(BotDifficulty::Normal)
                .with_max_nodes(48)
                .with_search_mode(SearchMode::IsMcts);
            let dec = decide_with_catalog(&view, catalog(), opts);
            assert!(dec.stats.nodes <= 48);
            apply_action(&mut game, current, dec.action);
            turns += 1;
        }
        assert_eq!(
            game.phase,
            Phase::Finished,
            "random 166-card IS-MCTS match #{match_idx} must finish"
        );
    }
}
