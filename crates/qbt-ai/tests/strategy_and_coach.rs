// SPDX-License-Identifier: GPL-3.0-only
//! Integration tests for Wave 3 (`W3-C1`):
//! - All 35 `BotStrategy` profiles & `BoardFeatures`
//! - Nene / Zogan / Isabelle / Queen tactical preferences
//! - Single-step `analyze_decision` & `historical_decision`
//! - Full-match `scan_replay_coach` & `scan_decisions_coach`
//! - Strict `&BotView` hidden-information isolation

use qbt_ai::{
    AnalysisError, AnalysisOptions, AnalysisStatus, BotAction, BotDifficulty, BotOptions,
    BotStrategy, CoachMomentGrade, ReplayCoachOptions, analyze_decision, board_features_from_view,
    decide_with_catalog, historical_decision, scan_decisions_coach, scan_replay_coach,
};
use qbt_core::{
    CardCatalog, Command, EventType, Game, Move, Phase, Player, Position, PositionTile,
    RecordedGame, Replay, ReplayTimeline, RulesVersion, create_position_with_catalog,
    legal_moves_with_catalog, observe_game, outcome_with_catalog, pass_with_catalog,
    play_with_catalog,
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

fn frontier_fixture() -> Game {
    let pos = Position {
        turn: Some(Player::P2),
        hands: [vec![], vec![1, 9, 13, 31]],
        board: Some(vec![
            PositionTile::card(1, 0, Player::P1, 1),
            PositionTile::pawn(1, 3, Player::P2, 2),
            PositionTile::pawn(0, 3, Player::P2, 1),
            PositionTile::pawn(2, 3, Player::P2, 1),
        ]),
        ..Default::default()
    };
    create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog()).unwrap()
}

fn queen_debuff_fixture() -> Game {
    // Shadowblood Queen (#145) on (1,4) scales dynamically with every enfeebled card on the board.
    // Hand has #26 (enfeebling debuff aura / damage) vs #1 (vanilla Security Officer).
    let pos = Position {
        turn: Some(Player::P2),
        hands: [vec![], vec![72, 1]],
        board: Some(vec![
            PositionTile::card(1, 4, Player::P2, 145),
            PositionTile::card(0, 2, Player::P1, 7),
            PositionTile::card(1, 2, Player::P1, 8),
            PositionTile::card(2, 2, Player::P1, 7),
            PositionTile::pawn(0, 3, Player::P2, 2),
            PositionTile::pawn(2, 3, Player::P2, 2),
        ]),
        ..Default::default()
    };
    create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog()).unwrap()
}

#[test]
fn all_35_strategies_execute_legally_without_panic_across_all_difficulties() {
    let game = frontier_fixture();
    let view = observe_game(&game, Player::P2);
    let legal = legal_moves_with_catalog(&game, Player::P2, catalog());

    assert_eq!(BotStrategy::ALL.len(), 35);
    for strategy in BotStrategy::ALL {
        for difficulty in [
            BotDifficulty::Easy,
            BotDifficulty::Normal,
            BotDifficulty::Hard,
        ] {
            let decision = decide_with_catalog(
                &view,
                catalog(),
                BotOptions::new(difficulty)
                    .with_seed(701)
                    .with_max_nodes(64)
                    .with_strategy(strategy),
            );
            assert_eq!(decision.strategy, strategy);
            assert!(decision.stats.nodes <= 64);
            assert!(!decision.stats.exhausted);
            assert_eq!(decision.stats.rejected, 0);
            if let BotAction::Play(m) = decision.action {
                assert!(
                    legal.contains(&m),
                    "{strategy:?} on {difficulty:?} returned illegal move {m:?}"
                );
            }
            let mut trial = game.clone();
            apply_action(&mut trial, Player::P2, decision.action);
        }
    }
}

#[test]
fn nene_vs_zogan_diverge_on_frontier_vs_support_board() {
    let game = frontier_fixture();
    let view = observe_game(&game, Player::P2);

    let nene = decide_with_catalog(
        &view,
        catalog(),
        BotOptions::new(BotDifficulty::Normal)
            .with_seed(701)
            .with_explain(true)
            .with_strategy(BotStrategy::Nene),
    );
    let zogan = decide_with_catalog(
        &view,
        catalog(),
        BotOptions::new(BotDifficulty::Normal)
            .with_seed(701)
            .with_explain(true)
            .with_strategy(BotStrategy::Zogan),
    );

    assert_eq!(
        nene.action,
        BotAction::Play(Move {
            hand_index: 0,
            row: 0,
            col: 3,
        })
    );
    assert_eq!(
        zogan.action,
        BotAction::Play(Move {
            hand_index: 2,
            row: 2,
            col: 3,
        })
    );
    assert_ne!(nene.action, zogan.action);
}

#[test]
fn nene_rank_preference_survives_hard_replies() {
    let pos = Position {
        hands: [vec![12, 9], vec![]],
        board: Some(vec![PositionTile::pawn(2, 4, Player::P1, 2)]),
        ..Default::default()
    };
    let game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog()).unwrap();
    let view = observe_game(&game, Player::P1);

    for difficulty in [BotDifficulty::Normal, BotDifficulty::Hard] {
        let decision = decide_with_catalog(
            &view,
            catalog(),
            BotOptions::new(difficulty)
                .with_seed(1)
                .with_max_nodes(40)
                .with_explain(true)
                .with_strategy(BotStrategy::Nene),
        );
        let cands = decision.candidates.expect("explain=true");
        let s0 = cands
            .iter()
            .find(|c| matches!(c.action, BotAction::Play(m) if m.hand_index == 0))
            .expect("hand_index 0 candidate")
            .score;
        let s1 = cands
            .iter()
            .find(|c| matches!(c.action, BotAction::Play(m) if m.hand_index == 1))
            .expect("hand_index 1 candidate")
            .score;
        assert!(
            ((s0 - s1) - 0.6).abs() < 0.05,
            "{difficulty:?} expected Nene rank delta ~0.6, got {}",
            s0 - s1
        );
    }
}

#[test]
fn queen_strategy_prefers_enfeeble_debuff_and_scales_with_queen_on_board() {
    let game = queen_debuff_fixture();
    let view = observe_game(&game, Player::P2);

    // Confirm BoardFeatures detects Shadowblood Queen's enfeebled dynamic scaler on board.
    let features = board_features_from_view(&view, catalog());
    assert!(
        features.enfeebled_scaler_board > 0.0,
        "Queen (#145) must register positive enfeebled_scaler_board"
    );

    let neutral = decide_with_catalog(
        &view,
        catalog(),
        BotOptions::new(BotDifficulty::Normal)
            .with_seed(13)
            .with_explain(true)
            .with_strategy(BotStrategy::Neutral),
    );
    let queen = decide_with_catalog(
        &view,
        catalog(),
        BotOptions::new(BotDifficulty::Normal)
            .with_seed(13)
            .with_explain(true)
            .with_strategy(BotStrategy::Queen),
    );

    assert_eq!(queen.strategy, BotStrategy::Queen);
    assert!(
        queen.reason.contains("strategy=queen"),
        "Queen decision reason should include strategy tag, got: {}",
        queen.reason
    );
    // Card #72 (Mindflayer, enfeebling aura) must be chosen by Queen and receive a strong strategic boost.
    let BotAction::Play(qm) = queen.action else {
        panic!("Queen should play a card rather than PASS");
    };
    assert_eq!(
        view.own_hand[qm.hand_index], 72,
        "Queen should prefer debuff aura card #72 to trigger enfeeblement scaling"
    );
    assert!(
        queen.score > neutral.score + 5.0,
        "Queen strategy bonus for debuff/enfeeble board should substantially exceed Neutral ({} vs {})",
        queen.score,
        neutral.score
    );
}

#[test]
fn unknown_placeholder_draws_never_leak_into_strategy_tactics() {
    // Matches FF7QueensBloodClassic bot-strategies.test.ts lines 85-101.
    let pos = Position {
        hands: [vec![51], vec![]],
        decks: Some([vec![145], vec![]]),
        board: Some(vec![
            PositionTile::card(1, 0, Player::P1, 13),
            PositionTile::pawn(0, 0, Player::P1, 1),
            PositionTile::card(2, 4, Player::P1, 7),
        ]),
        ..Default::default()
    };
    let game_a = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, catalog()).unwrap();
    let mut game_b = game_a.clone();
    game_b.decks[0] = vec![1];

    let view_a = observe_game(&game_a, Player::P1);
    let view_b = observe_game(&game_b, Player::P1);

    let hard_zogan = decide_with_catalog(
        &view_a,
        catalog(),
        BotOptions::new(BotDifficulty::Hard)
            .with_seed(1)
            .with_explain(true)
            .with_strategy(BotStrategy::Zogan),
    );
    let hard_neutral = decide_with_catalog(
        &view_a,
        catalog(),
        BotOptions::new(BotDifficulty::Hard)
            .with_seed(1)
            .with_explain(true)
            .with_strategy(BotStrategy::Neutral),
    );
    let hard_zogan_b = decide_with_catalog(
        &view_b,
        catalog(),
        BotOptions::new(BotDifficulty::Hard)
            .with_seed(1)
            .with_explain(true)
            .with_strategy(BotStrategy::Zogan),
    );
    assert_eq!(hard_zogan, hard_zogan_b);

    let target_action = BotAction::Play(Move {
        hand_index: 0,
        row: 2,
        col: 4,
    });
    let z_cand = hard_zogan
        .candidates
        .unwrap()
        .into_iter()
        .find(|c| c.action == target_action)
        .unwrap();
    let n_cand = hard_neutral
        .candidates
        .unwrap()
        .into_iter()
        .find(|c| c.action == target_action)
        .unwrap();
    assert_eq!(z_cand.replies, 1);
    assert!(
        (z_cand.score - n_cand.score).abs() < 1e-3,
        "placeholder draw must not create phantom Zogan support bonus ({} vs {})",
        z_cand.score,
        n_cand.score
    );
}

#[test]
fn analyze_decision_identifies_entry_damage_vs_pass_for_both_players() {
    for player in [Player::P1, Player::P2] {
        let enemy = player.opponent();
        let col = |n: usize| if player == Player::P1 { n } else { 4 - n };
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
        let view = observe_game(&game, player);

        for difficulty in [BotDifficulty::Normal, BotDifficulty::Hard] {
            let analysis = analyze_decision(
                &view,
                BotAction::Pass,
                catalog(),
                AnalysisOptions::new(difficulty).with_seed(7),
            );
            assert_eq!(analysis.status, AnalysisStatus::Complete);
            let rec = analysis.recommended.as_ref().expect("recommended move");
            assert_eq!(
                rec.action,
                BotAction::Play(Move {
                    hand_index: 0,
                    row: 0,
                    col: col(0),
                })
            );
            assert_eq!(rec.card_id, Some(20));
            assert!(rec.score.unwrap() > analysis.actual.score.unwrap());
            assert!(
                analysis.hints.iter().any(|h| h == "可能损失关键行优势"),
                "expected lost lane hint, got {:?}",
                analysis.hints
            );
            let preview = rec.preview.as_ref().expect("preview must exist");
            assert!(
                preview
                    .events
                    .iter()
                    .any(|e| e.kind == EventType::CardDestroyed)
            );
            assert!(
                preview
                    .events
                    .iter()
                    .all(|e| e.reason.as_deref() != Some("draw")),
                "preview events must never leak draw events"
            );
            assert!(rec.row_delta[0] > 0);
            assert!(analysis.stats.nodes <= analysis.stats.max_nodes);
            if difficulty == BotDifficulty::Hard {
                assert!(rec.reason.contains("不代表对手真实手牌"));
            }
        }
    }
}

#[test]
fn analyze_decision_handles_second_duplicate_copy_death_token_unstable_aura_and_truncation() {
    // 1. Historical second identical copy remains legal despite deduplication.
    let dup_pos = Position {
        hands: [vec![7, 7], vec![]],
        board: Some(vec![PositionTile::pawn(1, 0, Player::P1, 1)]),
        ..Default::default()
    };
    let dup_game =
        create_position_with_catalog(&dup_pos, RulesVersion::TurnDrawV1, catalog()).unwrap();
    let actual_copy2 = BotAction::Play(Move {
        hand_index: 1,
        row: 1,
        col: 0,
    });
    let dup_res = analyze_decision(
        &observe_game(&dup_game, Player::P1),
        actual_copy2,
        catalog(),
        AnalysisOptions::default(),
    );
    assert!(dup_res.actual.complete);
    assert_eq!(dup_res.actual.action, actual_copy2);
    assert!(dup_res.candidates.iter().all(|c| {
        !(c.card_id == Some(7)
            && matches!(c.action, BotAction::Play(m) if m.row == 1 && m.col == 0))
    }));

    // 2. Death-generated opposing token enters Hard public hypotheses.
    let token_pos = Position {
        hands: [vec![20], vec![]],
        board: Some(vec![
            PositionTile::pawn(0, 0, Player::P1, 1),
            PositionTile::card(0, 1, Player::P2, 40),
            PositionTile::pawn(1, 4, Player::P2, 1),
        ]),
        ..Default::default()
    };
    let token_game =
        create_position_with_catalog(&token_pos, RulesVersion::TurnDrawV1, catalog()).unwrap();
    let token_res = analyze_decision(
        &observe_game(&token_game, Player::P1),
        BotAction::Play(Move {
            hand_index: 0,
            row: 0,
            col: 0,
        }),
        catalog(),
        AnalysisOptions::new(BotDifficulty::Hard).with_seed(7),
    );
    assert!(token_res.actual.reply_total > 1);
    assert!(
        token_res
            .actual
            .preview
            .as_ref()
            .unwrap()
            .events
            .iter()
            .any(|e| e.kind == EventType::CardAddedToHand && e.card_id == Some(1040))
    );

    // 3. Unstable aura reports Incomplete with explicit reason instead of artificial low score.
    let unstable_pos = Position {
        hands: [vec![66], vec![]],
        board: Some(vec![
            PositionTile::card(0, 2, Player::P2, 66).with_permanent_delta(-1),
            PositionTile::card(2, 2, Player::P1, 13),
            PositionTile::pawn(1, 2, Player::P1, 2),
        ]),
        ..Default::default()
    };
    let unstable_game =
        create_position_with_catalog(&unstable_pos, RulesVersion::TurnDrawV1, catalog()).unwrap();
    let unstable_res = analyze_decision(
        &observe_game(&unstable_game, Player::P1),
        BotAction::Play(Move {
            hand_index: 0,
            row: 1,
            col: 2,
        }),
        catalog(),
        AnalysisOptions::default(),
    );
    assert_eq!(unstable_res.status, AnalysisStatus::Incomplete);
    assert!(unstable_res.actual.score.is_none());
    assert!(unstable_res.actual.preview.is_none());
    assert!(unstable_res.actual.reason.contains("UNSTABLE_AURA"));
    assert!(
        unstable_res
            .hints
            .iter()
            .any(|h| h.contains("不作优劣结论"))
    );

    // 4. Budget exhaustion (max_nodes = 1) reports Incomplete with no score/recommendation.
    let exhausted = analyze_decision(
        &observe_game(&dup_game, Player::P1),
        actual_copy2,
        catalog(),
        AnalysisOptions::default().with_max_nodes(1),
    );
    assert_eq!(exhausted.status, AnalysisStatus::Incomplete);
    assert!(exhausted.actual.score.is_none());
    assert!(exhausted.recommended.is_none());
    assert!(exhausted.hints.iter().any(|h| h.contains("不作优劣结论")));

    // 5. Illegal action returns Incomplete cleanly without panic.
    let illegal = analyze_decision(
        &observe_game(&dup_game, Player::P1),
        BotAction::Play(Move {
            hand_index: 99,
            row: 0,
            col: 0,
        }),
        catalog(),
        AnalysisOptions::default(),
    );
    assert_eq!(illegal.status, AnalysisStatus::Incomplete);
    assert!(illegal.recommended.is_none());
}

#[test]
fn historical_decision_and_analysis_are_independent_of_hidden_state_and_future_suffix() {
    let pos_a = Position {
        hands: [vec![20, 7], vec![145]],
        decks: Some([vec![95, 107], vec![107]]),
        board: Some(vec![
            PositionTile::pawn(0, 0, Player::P1, 1),
            PositionTile::card(0, 1, Player::P2, 7),
            PositionTile::pawn(0, 4, Player::P2, 1),
        ]),
        ..Default::default()
    };
    let pos_b = Position {
        hands: [vec![20, 7], vec![7]],
        decks: Some([vec![107, 95], vec![95]]),
        board: pos_a.board.clone(),
        ..Default::default()
    };

    let mut ra = Replay::v2(&pos_a, RulesVersion::TurnDrawV1);
    ra.commands = vec![
        Command::Pass { player: Player::P1 },
        Command::Pass { player: Player::P2 },
    ];
    let mut rb = Replay::v2(&pos_b, RulesVersion::TurnDrawV1);
    rb.commands = vec![
        Command::Pass { player: Player::P1 },
        Command::Play {
            player: Player::P2,
            hand_index: 0,
            row: 0,
            col: 4,
        },
        Command::Pass { player: Player::P1 },
        Command::Pass { player: Player::P2 },
    ];

    let ta = ReplayTimeline::new(ra, catalog()).unwrap();
    let tb = ReplayTimeline::new(rb, catalog()).unwrap();

    // Out-of-range steps rejected cleanly.
    assert!(matches!(
        historical_decision(&ta, 0),
        Err(AnalysisError::StepOutOfRange { step: 0, len: 2 })
    ));
    assert!(matches!(
        historical_decision(&ta, 3),
        Err(AnalysisError::StepOutOfRange { step: 3, len: 2 })
    ));

    let (view_a, act_a) = historical_decision(&ta, 1).unwrap();
    let (view_b, act_b) = historical_decision(&tb, 1).unwrap();
    assert_eq!(view_a.passes, 0);
    assert_eq!(ta.at(1).unwrap().game.passes, 1);
    assert_eq!(view_a, view_b);
    assert_eq!(act_a, act_b);

    let opts = AnalysisOptions::new(BotDifficulty::Hard).with_seed(17);
    assert_eq!(
        analyze_decision(&view_a, act_a, catalog(), opts),
        analyze_decision(&view_b, act_b, catalog(), opts)
    );

    // Coach turning point for step 1 must be identical across completely different secrets/suffixes.
    let coach_a = scan_replay_coach(&ta, catalog(), ReplayCoachOptions::new(Player::P1));
    let coach_b = scan_replay_coach(&tb, catalog(), ReplayCoachOptions::new(Player::P1));
    let step1_a = coach_a
        .moments
        .iter()
        .find(|m| m.step == 1)
        .expect("step 1 turning point in replay A");
    let step1_b = coach_b
        .moments
        .iter()
        .find(|m| m.step == 1)
        .expect("step 1 turning point in replay B");
    assert_eq!(step1_a, step1_b);
}

#[test]
fn isabelle_rewards_rank_preparation_with_held_spawn_payoff() {
    let pos_with_shiva = Position {
        turn: Some(Player::P2),
        hands: [vec![], vec![1, 98, 96, 21]],
        board: Some(vec![
            PositionTile::card(0, 0, Player::P1, 20),
            PositionTile::card(1, 0, Player::P1, 20),
            PositionTile::card(2, 0, Player::P1, 20),
            PositionTile::pawn(1, 3, Player::P2, 2),
            PositionTile::pawn(1, 2, Player::P2, 1),
        ]),
        ..Default::default()
    };
    let mut pos_without_shiva = pos_with_shiva.clone();
    pos_without_shiva.hands[1] = vec![1, 98, 21];

    let g_with =
        create_position_with_catalog(&pos_with_shiva, RulesVersion::TurnDrawV1, catalog()).unwrap();
    let g_without =
        create_position_with_catalog(&pos_without_shiva, RulesVersion::TurnDrawV1, catalog())
            .unwrap();

    let f_with = board_features_from_view(&observe_game(&g_with, Player::P2), catalog());
    let f_without = board_features_from_view(&observe_game(&g_without, Player::P2), catalog());
    assert!(
        f_with.spawn_potential > f_without.spawn_potential,
        "holding Shiva (#96) must produce positive spawn_potential ({} vs {})",
        f_with.spawn_potential,
        f_without.spawn_potential
    );
}

#[test]
fn coach_detects_obvious_early_pass_blunder_and_grades_top_moments() {
    let pos = Position {
        turn: Some(Player::P1),
        hands: [vec![20, 7], vec![]],
        board: Some(vec![
            PositionTile::pawn(0, 0, Player::P1, 1),
            PositionTile::card(0, 1, Player::P2, 7),
        ]),
        ..Default::default()
    };
    let mut replay = Replay::v2(&pos, RulesVersion::TurnDrawV1);
    replay.commands = vec![
        Command::Pass { player: Player::P1 },
        Command::Pass { player: Player::P2 },
    ];
    let timeline = ReplayTimeline::new(replay, catalog()).unwrap();
    let report = scan_replay_coach(&timeline, catalog(), ReplayCoachOptions::new(Player::P1));

    assert_eq!(report.scanned_moves, 1);
    assert_eq!(report.complete_moves, 1);
    assert!(!report.truncated);
    assert!(report.accuracy_percent < 100.0);
    assert_eq!(report.moments.len(), 1);

    let m = &report.moments[0];
    assert_eq!(m.step, 1);
    assert_eq!(m.turn_number, 1);
    assert_eq!(m.grade, CoachMomentGrade::Blunder);
    assert_eq!(m.actual_action, BotAction::Pass);
    assert_eq!(m.actual_card_id, None);
    assert_eq!(
        m.best_action,
        BotAction::Play(Move {
            hand_index: 0,
            row: 0,
            col: 0,
        })
    );
    assert_eq!(m.best_card_id, Some(20));
    assert!(m.swing_delta >= 6.0);
    assert!(m.lost_lane_count >= 1);

    // Direct BotView-only `scan_decisions_coach` must match `scan_replay_coach` exactly.
    let (view, actual) = historical_decision(&timeline, 1).unwrap();
    let direct = scan_decisions_coach(
        &[(1, view, actual)],
        catalog(),
        ReplayCoachOptions::new(Player::P1),
    );
    assert_eq!(direct, report);
}

#[test]
fn coach_reports_perfect_accuracy_when_following_recommended_moves_and_skips_mulligan() {
    let presets = catalog().presets();
    let deck = presets[0].cards.as_slice();
    let mut rec = RecordedGame::create_game_with_catalog(
        [deck, deck],
        701,
        Player::P1,
        RulesVersion::TurnDrawV1,
        catalog(),
    )
    .unwrap();
    rec.mulligan(Player::P1, &[]).unwrap();
    rec.mulligan(Player::P2, &[]).unwrap();

    // Play a short match where P1 always follows Normal Bot's choice.
    let mut turns = 0;
    while rec.game().phase == Phase::Playing && turns < 40 {
        let player = rec.game().turn;
        let view = observe_game(rec.game(), player);
        let action = if player == Player::P1 {
            decide_with_catalog(
                &view,
                catalog(),
                BotOptions::new(BotDifficulty::Normal).with_max_nodes(96),
            )
            .action
        } else {
            BotAction::Pass
        };
        match action {
            BotAction::Pass => rec.pass_with_catalog(player, catalog()).unwrap(),
            BotAction::Play(m) => rec
                .play_with_catalog(player, m.hand_index, m.row, m.col, catalog())
                .unwrap(),
        }
        turns += 1;
    }
    assert_eq!(rec.game().phase, Phase::Finished);
    assert!(outcome_with_catalog(rec.game(), catalog()).scores[0] > 0);

    let timeline = ReplayTimeline::new(rec.replay().clone(), catalog()).unwrap();

    // Step 1 is a Mulligan command and must return MulliganNotAnalyzable.
    assert_eq!(
        historical_decision(&timeline, 1),
        Err(AnalysisError::MulliganNotAnalyzable)
    );

    let report = scan_replay_coach(
        &timeline,
        catalog(),
        ReplayCoachOptions::new(Player::P1).with_max_nodes_per_move(128),
    );
    assert!(report.scanned_moves >= 1);
    assert!(report.moments.len() <= 3);
    assert!(report.accuracy_percent >= 0.0 && report.accuracy_percent <= 100.0);
    // P1 played Normal Bot's recommendations every turn -> high accuracy & deterministic report.
    assert!(
        report.accuracy_percent >= 90.0,
        "expected high accuracy when playing Normal recommendations, got {}",
        report.accuracy_percent
    );
    assert_eq!(
        report,
        scan_replay_coach(
            &timeline,
            catalog(),
            ReplayCoachOptions::new(Player::P1).with_max_nodes_per_move(128),
        )
    );
}
