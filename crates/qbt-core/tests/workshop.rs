// SPDX-License-Identifier: GPL-3.0-only
//! Integration tests for W13-A1 Puzzle Workshop Core (`qbt_core::workshop`),
//! DFS `budget_exhausted` classification, `QBP1-` compatibility, and 22-stage official parity.

use qbt_core::{
    CardCatalog, DEFAULT_PUZZLE_SOLVER_MAX_STATES, FULL_PUZZLE_COUNT, Locale,
    MAX_WORKSHOP_TILE_BONUS, MIN_WORKSHOP_TILE_BONUS, PUZZLE_CODE_PREFIX, Phase, Player,
    PuzzleCatalog, PuzzleStatus, RulesVersion, WorkshopDraft, WorkshopError, WorkshopIssueCode,
    WorkshopReadiness, WorkshopSolveStatus, decode_puzzle_code, verify_puzzle_solvable,
};

#[test]
fn workshop_board_editing_hands_terrain_and_card_power_state() {
    let mut draft = WorkshopDraft::new("High Ground Drill");

    // 1. Out-of-bounds and invalid pawn/terrain guards
    assert_eq!(
        draft.set_pawn(3, 0, Player::P1, 1),
        Err(WorkshopError::OutOfBounds { row: 3, col: 0 })
    );
    assert_eq!(
        draft.set_pawn(0, 5, Player::P1, 1),
        Err(WorkshopError::OutOfBounds { row: 0, col: 5 })
    );
    assert_eq!(
        draft.set_pawn(0, 0, Player::P1, 0),
        Err(WorkshopError::InvalidPawnRank(0))
    );
    assert_eq!(
        draft.set_pawn(0, 0, Player::P1, 4),
        Err(WorkshopError::InvalidPawnRank(4))
    );
    assert_eq!(
        draft.set_tile_bonus(0, 0, MAX_WORKSHOP_TILE_BONUS + 1),
        Err(WorkshopError::InvalidTileBonus(100))
    );
    assert_eq!(
        draft.set_tile_bonus(0, 0, MIN_WORKSHOP_TILE_BONUS - 1),
        Err(WorkshopError::InvalidTileBonus(-100))
    );

    // 2. Place pawns, terrain tile_bonus, cards, and power/threshold state
    draft.set_pawn(0, 0, Player::P1, 2).unwrap();
    draft.set_tile_bonus(0, 0, 3).unwrap();
    assert_eq!(draft.tile(0, 0).unwrap().owner, Some(Player::P1));
    assert_eq!(draft.tile(0, 0).unwrap().pawns, 2);
    assert_eq!(draft.tile(0, 0).unwrap().tile_bonus, 3);

    // Placing a card clears pawns while preserving tile_bonus
    draft.place_card(0, 0, Player::P1, 86).unwrap();
    let tile = draft.tile(0, 0).unwrap();
    assert_eq!(tile.card_id, Some(86));
    assert_eq!(tile.pawns, 0);
    assert_eq!(tile.tile_bonus, 3);

    // Legal threshold index 0 on #86 Cloud succeeds; invalid index fails cleanly
    draft
        .set_card_power_state(0, 0, 2, true, false, vec![0])
        .unwrap();
    assert!(matches!(
        draft.set_card_power_state(0, 0, 0, false, false, vec![9]),
        Err(WorkshopError::InvalidThresholdIndex {
            card_id: 86,
            ability_index: 9
        })
    ));
    assert_eq!(draft.adjust_card_permanent_delta(0, 0, -1).unwrap(), 1);

    // Stabilized preview reflects base power + permanent_delta + tile_bonus
    let preview = draft.preview_game().unwrap();
    let base_cloud = CardCatalog::embedded().get(86).unwrap().power;
    let placed = preview.board[0][0].card.as_ref().unwrap();
    assert_eq!(placed.power, base_cloud + 1 + 3);
    assert!(placed.enhanced_once);
    assert_eq!(placed.thresholds, vec![0]);

    // Clearing occupant preserves tile_bonus; clear_tile_all wipes terrain too
    draft.clear_tile(0, 0).unwrap();
    assert_eq!(draft.tile(0, 0).unwrap().card_id, None);
    assert_eq!(draft.tile(0, 0).unwrap().tile_bonus, 3);
    draft.clear_tile_all(0, 0).unwrap();
    assert!(draft.tile(0, 0).unwrap().is_completely_empty());

    // 3. Edit both P1 and P2 fixed hands + no_turn_draw
    draft.add_hand_card(Player::P1, 1).unwrap();
    draft.add_hand_card(Player::P2, 4).unwrap();
    draft.set_no_turn_draw(true);
    assert_eq!(draft.hand(Player::P1), &[1]);
    assert_eq!(draft.hand(Player::P2), &[4]);
    assert!(draft.to_position().no_turn_draw.unwrap_or(false));

    let removed = draft.remove_hand_card(Player::P2, 0).unwrap();
    assert_eq!(removed, 4);
    assert!(draft.hand(Player::P2).is_empty());
}

#[test]
fn workshop_distinguishes_draft_position_playable_and_shareable_readiness() {
    // 1. Fresh empty draft -> PlayablePositionOnly (valid empty Game, but P1 hand is empty)
    let mut draft = WorkshopDraft::new("Readiness Probe");
    let r0 = draft.validate();
    assert_eq!(r0.readiness, WorkshopReadiness::PlayablePositionOnly);
    assert!(r0.can_start_position);
    assert!(!r0.can_start_puzzle);
    assert!(!r0.can_solve);
    assert!(!r0.can_export_qbp1);
    assert!(draft.validate_puzzle().is_err());

    // 2. Corrupt tile directly -> DraftIncomplete
    draft.board[1][1].pawns = 2; // missing owner
    let r_bad = draft.validate();
    assert_eq!(r_bad.readiness, WorkshopReadiness::DraftIncomplete);
    assert!(!r_bad.can_start_position);
    assert!(
        r_bad
            .issues
            .iter()
            .any(|i| i.code == WorkshopIssueCode::InvalidTileState)
    );
    draft.clear_tile_all(1, 1).unwrap();

    // 3. Add P1 pawn + P1 card + P2 hand -> PlayablePositionOnly (not FixedHandSolo)
    draft.set_pawn(0, 0, Player::P1, 1).unwrap();
    draft.add_hand_card(Player::P1, 1).unwrap();
    draft.add_hand_card(Player::P2, 1).unwrap();
    let r_two_sided = draft.validate();
    assert_eq!(
        r_two_sided.readiness,
        WorkshopReadiness::PlayablePositionOnly
    );
    assert!(r_two_sided.can_start_position);
    assert!(!r_two_sided.can_start_puzzle);
    assert!(
        r_two_sided
            .issues
            .iter()
            .any(|i| i.code == WorkshopIssueCode::OpponentHandNotEmpty)
    );

    // 4. Clear P2 hand + add terrain tile_bonus -> PlayablePuzzle (solvable, NOT QBP1- shareable)
    draft.clear_hand(Player::P2);
    draft.set_tile_bonus(0, 0, 2).unwrap();
    let r_terrain = draft.validate();
    assert_eq!(r_terrain.readiness, WorkshopReadiness::PlayablePuzzle);
    assert!(r_terrain.can_start_puzzle);
    assert!(r_terrain.can_solve);
    assert!(!r_terrain.can_export_qbp1);
    assert!(!r_terrain.qbp1_blockers.is_empty());

    let validated_terrain = draft.validate_puzzle().unwrap();
    assert!(!validated_terrain.can_export_qbp1());
    assert!(validated_terrain.export_qbp1_code().is_err());
    let solve_terrain = validated_terrain.solve(500).unwrap();
    assert_eq!(solve_terrain.status, WorkshopSolveStatus::Solved);
    assert_eq!(solve_terrain.final_scores, Some([3, 0])); // Security Officer (1) + tile_bonus (2)

    // 5. Remove terrain tile_bonus -> ShareablePuzzle (launches, solves, AND exports QBP1-)
    draft.set_tile_bonus(0, 0, 0).unwrap();
    let r_share = draft.validate();
    assert_eq!(r_share.readiness, WorkshopReadiness::ShareablePuzzle);
    assert!(r_share.can_export_qbp1);
    assert!(r_share.qbp1_blockers.is_empty());

    let code = draft.export_qbp1_code().unwrap();
    assert!(code.starts_with(PUZZLE_CODE_PREFIX));
    let reimported = WorkshopDraft::from_qbp1_code(&code).unwrap();
    assert_eq!(reimported.hands, draft.hands);
    assert_eq!(reimported.board, draft.board);
    assert_eq!(reimported.title, "Readiness Probe");

    // 6. Phase/passes rule configuration guard
    assert!(draft.set_phase_and_passes(Phase::Finished, 0).is_err());
    draft.set_rules_version(RulesVersion::LegacyM3V1);
    let r_legacy = draft.validate();
    assert_eq!(r_legacy.readiness, WorkshopReadiness::PlayablePuzzle);
    assert!(!r_legacy.can_export_qbp1);
}

#[test]
fn workshop_solver_distinguishes_solved_unsolvable_and_budget_exhausted() {
    // 1. Solvable puzzle: P1 plays Security Officer (#1, power 1) vs empty board
    let mut solvable = WorkshopDraft::new("One Move Win");
    solvable.set_pawn(1, 0, Player::P1, 1).unwrap();
    solvable.add_hand_card(Player::P1, 1).unwrap();

    let solved = solvable.solve(DEFAULT_PUZZLE_SOLVER_MAX_STATES).unwrap();
    assert_eq!(solved.status, WorkshopSolveStatus::Solved);
    assert!(solved.solvable);
    assert!(!solved.budget_exhausted);
    let moves = solved.winning_moves.as_ref().unwrap();
    assert_eq!(moves.len(), 1);

    let validated = solvable.validate_puzzle().unwrap();
    let mut session = validated.start_session().unwrap();
    for &wm in moves {
        session.play(wm.into()).unwrap();
    }
    let end = session.finish().unwrap();
    assert_eq!(end.result.unwrap().status, PuzzleStatus::Passed);

    // 2. Definitely unsolvable puzzle: Security Officer (1) vs Mythril Golem (#114, power 8)
    let mut impossible = WorkshopDraft::new("Wall");
    impossible.set_pawn(0, 0, Player::P1, 1).unwrap();
    impossible.place_card(0, 4, Player::P2, 114).unwrap();
    impossible.add_hand_card(Player::P1, 1).unwrap();

    let unsolvable = impossible.solve(1000).unwrap();
    assert_eq!(unsolvable.status, WorkshopSolveStatus::Unsolvable);
    assert!(!unsolvable.solvable);
    assert!(!unsolvable.budget_exhausted);
    assert!(unsolvable.winning_moves.is_none());

    // 3. Budget exhausted: max_states == 0 AND tight max_states == 1 on multi-step official puzzle
    let zero_budget = solvable.solve(0).unwrap();
    assert_eq!(zero_budget.status, WorkshopSolveStatus::BudgetExhausted);
    assert!(!zero_budget.solvable);
    assert!(zero_budget.budget_exhausted);
    assert_eq!(zero_budget.explored_states, 0);

    let official = PuzzleCatalog::embedded()
        .get("cc-three-card-stud")
        .expect("official puzzle must exist");
    let tight = verify_puzzle_solvable(official, CardCatalog::embedded(), 1).unwrap();
    assert!(!tight.solvable);
    assert!(tight.budget_exhausted);
    assert_eq!(tight.explored_states, 1);
}

#[test]
fn workshop_clones_all_22_official_puzzles_with_qbp1_and_serde_roundtrip() {
    let puzzles = PuzzleCatalog::embedded();
    assert_eq!(puzzles.len(), FULL_PUZZLE_COUNT);

    for def in puzzles.all() {
        let draft = WorkshopDraft::from_official_puzzle(&def.id, Locale::En).unwrap();
        assert_eq!(draft.source_puzzle_id.as_deref(), Some(def.id.as_str()));

        // JSON draft persistence roundtrip
        let json = serde_json::to_string(&draft).unwrap();
        let restored: WorkshopDraft = serde_json::from_str(&json).unwrap();
        assert_eq!(draft, restored);

        let report = draft.validate();
        assert_eq!(
            report.readiness,
            WorkshopReadiness::ShareablePuzzle,
            "official puzzle {} should clone cleanly as ShareablePuzzle: {:?}",
            def.id,
            report.issues
        );

        // QBP1- roundtrip compatibility preserved
        let code = draft.export_qbp1_code().unwrap();
        let decoded = decode_puzzle_code(&code).unwrap();
        assert_eq!(decoded.spec.hand, def.initial.hands[0]);
    }
}
