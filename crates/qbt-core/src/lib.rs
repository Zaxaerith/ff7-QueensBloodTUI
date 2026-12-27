// SPDX-License-Identifier: GPL-3.0-only
//! Pure Queen's Blood rule engine, 166-card catalog loader, deterministic PRNG,
//! Replay v1/v2, `QBC1-` share codes, and strict AI observation view.

pub mod banter;
pub mod bot_view;
pub mod card;
pub mod career;
pub mod catalog;
pub mod challengers;
pub mod daily;
pub mod deck_code;
pub mod deck_insights;
pub mod draft;
pub mod engine;
pub mod expedition;
pub mod gold_saucer;
pub mod i18n;
pub mod puzzle;
pub mod puzzle_code;
pub mod replay;
pub mod rng;
pub mod survival;
pub mod tournament;
pub mod tutorial;
pub mod workshop;
pub mod world_map;

#[cfg(test)]
mod tests;

pub use banter::{
    BANTER_SCHEMA_VERSION, BanterCatalog, BanterEntry, BanterError, BanterLines, FULL_BANTER_COUNT,
};
pub use bot_view::{BotView, observe_game};
pub use card::{
    Ability, Action, Amount, CardDef, CardId, CardStatus, Condition, Offset, Placement, Rarity,
    SAMPLE_CARD_IDS, ScorePolicy, Selector, SelectorScope, Side, TOKEN_DIAMOND_DUST_2,
    TOKEN_DIAMOND_DUST_4, TOKEN_DIAMOND_DUST_6, Trigger, all_sample_cards, card_by_id,
    sample_cards,
};
pub use career::{
    BOSS_PROGRESSION_REGION_ID, BloodRankDef, BloodRankInfo, CAREER_SCHEMA_VERSION,
    CardUnlockDelta, CardUnlockSource, CareerCatalog, CareerCollection, CareerDeckValidation,
    CareerError, CareerLockedCard, CareerProgress, CareerUnlockKind, CarnivalRecord,
    ChallengerRecord, FULL_BLOOD_RANK_COUNT, FULL_CAREER_MAX_COPIES, FULL_CAREER_NUMBERED_CARDS,
    FULL_PROGRESSION_STAGE_COUNT, FULL_WORLD_TOUR_REGION_COUNT, GoldSaucerRecord,
    RegionProgressionDef, SurvivalRecord, TournamentRecord, UnlockGrantDef, blood_rank_info,
    blood_rank_info_with_catalog, card_unlock_sources, card_unlock_sources_with_catalog,
    compute_career_collection, compute_career_collection_with_catalog, diff_newly_unlocked_cards,
    is_boss_unlocked, is_boss_unlocked_with_catalog, is_region_unlocked,
    is_region_unlocked_with_catalog, unlocked_regions, unlocked_regions_with_catalog,
    validate_career_deck,
};
pub use catalog::{
    CATALOG_SCHEMA_VERSION, CardCatalog, CatalogError, DeckPreset, FULL_CATALOG_COUNT,
    FULL_NUMBERED_COUNT, FULL_TOKEN_COUNT, NUMBERED_CARD_MAX, NUMBERED_CARD_MIN,
};
pub use challengers::{
    BossChallengerDef, CHALLENGER_SCHEMA_VERSION, ChallengerCatalog, ChallengerDef,
    ChallengerDifficulty, ChallengerError, ChallengerTier, FULL_BOSS_COUNT, FULL_CHALLENGER_COUNT,
    FULL_REGION_COUNT, RegionInfo, SHADOWBLOOD_QUEEN_CARD_ID, SHADOWBLOOD_QUEEN_COL,
    SHADOWBLOOD_QUEEN_ID, SHADOWBLOOD_QUEEN_ROW, create_boss_game, create_boss_game_with_catalog,
    create_boss_opening_position, create_boss_opening_position_with_catalog,
    create_boss_recorded_game, create_boss_recorded_game_with_catalog,
};
pub use daily::{
    DAILY_SCHEMA_VERSION, DailyChallengeSpec, DailyError, DailyMedal, DailyModifierKind,
    DailyTargets, create_daily_game, create_daily_game_with_catalog, create_daily_opening_position,
    create_daily_opening_position_with_catalog, create_daily_recorded_game,
    create_daily_recorded_game_with_catalog, daily_seed, evaluate_daily_medal, format_daily_date,
    generate_daily_challenge, generate_daily_challenge_with_catalog, validate_daily_date,
};
pub use deck_code::{
    DECK_CODE_LEN, DECK_CODE_PREFIX, DeckCodeError, DeckCurveAnalysis, MechanicCounts, RankCurve,
    RarityBreakdown, analyze_deck_curve, analyze_deck_curve_with_catalog, decode_deck_code,
    decode_deck_code_with_catalog, derived_tokens_for_card, derived_tokens_for_card_with_catalog,
    encode_deck_code, encode_deck_code_with_catalog, parent_cards_for_token,
    parent_cards_for_token_with_catalog,
};
pub use deck_insights::{
    DeckHealthReport, DeckHealthWarning, MatchShareCardInput, OwnDeckTrackerReport,
    RemainingDeckEntry, SynergyArchetype, analyze_deck_synergy, card_matches_synergy,
    card_synergy_tags, format_match_share_card, track_own_remaining_deck,
};
pub use draft::{
    DRAFT_CHOICES_PER_PICK, DRAFT_DECK_SIZE, DRAFT_MAX_LOSSES, DRAFT_SCHEMA_VERSION,
    DRAFT_TARGET_WINS, DraftError, DraftMatchRecord, DraftOpponentSpec, DraftPhase, DraftSession,
    DraftSnapshot, DraftStatus, draft_match_seed,
};
pub use engine::{
    COLS, ChangedCellPreview, Command, DECK_SIZE, DestroyedCellPreview, EngineError, EventStage,
    EventType, Game, InstanceId, LEGACY_RULES_VERSION, MAX_RESOLUTION_STEPS, MAX_SAFE_POWER,
    MULLIGAN_SEED_SALT, Move, MovePreview, OPENING_HAND_SIZE, Outcome, Phase, PlacedCard, Player,
    Position, PositionTile, ROWS, RuleEvent, RulesVersion, ScoreBreakdown, TURN_DRAW_RULES_VERSION,
    Tile, card_status, card_status_with_catalog, create_game, create_game_with_catalog,
    create_position, create_position_with_catalog, export_position, legal_moves,
    legal_moves_with_catalog, mulligan, normalize_position, opening_board, outcome,
    outcome_with_catalog, pass, pass_with_catalog, play, play_with_catalog, preview_effects,
    preview_influence, score_breakdown, score_breakdown_with_catalog, simulate_move_preview,
    simulate_move_preview_with_catalog, validate_deck,
};
pub use expedition::*;
pub use gold_saucer::{
    FULL_GOLD_SAUCER_CHALLENGE_COUNT, FULL_SURVIVAL_CHALLENGE_COUNT, GOLD_SAUCER_SCHEMA_VERSION,
    GoldSaucerCatalog, GoldSaucerChallengeDef, GoldSaucerError, GoldSaucerGimmick,
    SurvivalChallengeDef, SurvivalRoundSpec, SurvivalTargets, create_gold_saucer_game,
    create_gold_saucer_game_with_catalog, create_gold_saucer_opening_position,
    create_gold_saucer_opening_position_with_catalog, create_gold_saucer_recorded_game,
    create_gold_saucer_recorded_game_with_catalog,
};
pub use i18n::{
    Locale, describe_abilities, describe_card_summary, localized_card_name,
    localized_placement_help, localized_rarity, localized_side, localized_status,
};
pub use puzzle::{
    DEFAULT_PUZZLE_SOLVER_MAX_STATES, FULL_PUZZLE_COUNT, PUZZLE_SCHEMA_VERSION, PuzzleActionMode,
    PuzzleCatalog, PuzzleCategory, PuzzleDefinition, PuzzleError, PuzzleLocalizedText, PuzzleMove,
    PuzzleResult, PuzzleSession, PuzzleSolvabilityResult, PuzzleState, PuzzleStatus,
    PuzzleWinCondition, PuzzleWinningMove, validate_puzzle_definition, verify_puzzle_solvable,
};
pub use puzzle_code::{
    CustomBoardTile, CustomPuzzleSpec, DEFAULT_CUSTOM_PUZZLE_TITLE, DecodedPuzzle,
    MAX_PUZZLE_BOARD_TILES, MAX_PUZZLE_HAND_SIZE, MAX_PUZZLE_TITLE_BYTES, MAX_PUZZLE_TITLE_CHARS,
    MIN_PUZZLE_HAND_SIZE, PUZZLE_BINARY_VERSION, PUZZLE_CODE_PREFIX, PuzzleCodeError,
    decode_puzzle_code, decode_puzzle_code_with_catalog, encode_puzzle_code,
    encode_puzzle_code_with_catalog, puzzle_definition_to_custom_spec,
    puzzle_definition_to_custom_spec_with_catalog, spec_to_puzzle_definition,
    spec_to_puzzle_definition_with_catalog, verify_custom_puzzle_solvable,
};
pub use replay::{
    MAX_REPLAY_BYTES, MAX_REPLAY_COMMANDS, RecordedGame, Replay, ReplayTimeline, TimelineFrame,
    checked_replay, export_replay, fnv1a_32, replay_match, replay_match_with_catalog,
    replay_recorded, replay_recorded_with_catalog, state_check,
};
pub use rng::Mulberry32;
pub use survival::{
    SURVIVAL_SCHEMA_VERSION, SavedSurvival, SurvivalError, SurvivalMedal, SurvivalRoundRecord,
    SurvivalSession, SurvivalSnapshot, SurvivalStatus, evaluate_survival_status,
    survival_round_seed,
};
pub use tournament::{
    BracketEntry, BracketNodeStatus, SHINRA_8_TOURNAMENT_ID, SavedTournament,
    TOURNAMENT_MAIN_ROUNDS, TOURNAMENT_RETRIES_PER_ROUND, TOURNAMENT_SCHEMA_VERSION,
    TOURNAMENT_TOTAL_ROUNDS, TournamentCatalog, TournamentError, TournamentRoundResult,
    TournamentRoundSpec, TournamentSession, TournamentSnapshot, TournamentStage, TournamentStatus,
    tournament_match_seed,
};
pub use tutorial::{
    LocalizedText, TUTORIAL_LESSON_COUNT, TutorialCatalog, TutorialError, TutorialExpectedAction,
    TutorialHint, TutorialLessonSpec, TutorialOpponentAction, TutorialSession, TutorialStepOutcome,
    TutorialStepSpec,
};
pub use workshop::{
    MAX_WORKSHOP_HAND_SIZE, MAX_WORKSHOP_TILE_BONUS, MIN_WORKSHOP_TILE_BONUS,
    ValidatedWorkshopPuzzle, WORKSHOP_CUSTOM_PUZZLE_ID, WORKSHOP_SCHEMA_VERSION, WorkshopDraft,
    WorkshopError, WorkshopIssue, WorkshopIssueCode, WorkshopIssueSeverity, WorkshopReadiness,
    WorkshopSolveReport, WorkshopSolveStatus, WorkshopTile, WorkshopValidationReport,
};
pub use world_map::{
    GAIA_MAP_DEFAULT_HEIGHT, GAIA_MAP_DEFAULT_SHADE, GAIA_MAP_DEFAULT_WIDTH, GAIA_MAP_MAX_SHADE,
    GAIA_MAP_MIN_SCHEMA_VERSION, GAIA_MAP_NODE_COUNT, GAIA_MAP_SCHEMA_VERSION, GaiaBiome,
    GaiaLandmarkMode, GaiaMapCatalog, GaiaMapNode, GaiaMapRoute, GaiaRouteKind, WorldMapError,
    decode_rle_row, decode_shade_rle_row,
};
