// SPDX-License-Identifier: GPL-3.0-only
//! Interactive application state machine module root (pp/mod.rs).
//! Split cleanly into focused submodules:
//! - pp/tabletop.rs: Match lifecycle, Mulligan, Finished overlay, presentation beats, Hotseat 2P
//! - pp/modes.rs: Lobby, World Tour, Shinra-8, Gold Saucer, Carnival, Daily, Draft, Workshop, Codex, Replay, Gallery, Honor, Tutorial
//! - pp/modals.rs: Controls & Presentation, Pause Menu, Unified Deck Picker, Career Reset & Draft Abandon confirmations
//! - pp/mouse.rs: Unified mouse hit-testing and hover focus synchronization.

pub mod expedition;
mod modals;
mod modes;
mod mouse;
mod tabletop;

use crate::input::{
    ActiveInputDevice, AnimSpeed, ControlConfig, GamepadButtonToken, GamepadPromptStyle,
    InputAction, KeyToken, PromptGlyphs, RebindableAction,
};
use crate::presenter::{MatchPresenter, PresenterCommand, extract_event_groups};
use crate::qbi_client::{QbiBotClient, detect_local_qbt_engine};
use crate::renderer::halfblock::{BackdropMode, GraphicsMode};
use crate::renderer::sprite_loader::SpriteRegistry;
use crate::screens::{
    carnival::{CarnivalChapterFilter, CarnivalPlayState, CarnivalView},
    controls_modal::{
        CONTROLS_MODAL_ANIM_ROW, CONTROLS_MODAL_BACKDROP_ROW, CONTROLS_MODAL_GRAPHICS_ROW,
        CONTROLS_MODAL_LOCALE_ROW, CONTROLS_MODAL_PASS_CONFIRM_ROW, CONTROLS_MODAL_PROMPT_ROW,
        CONTROLS_MODAL_REBIND_START, CONTROLS_MODAL_ROWS, CONTROLS_MODAL_SWAP_ROW,
        CONTROLS_MODAL_THEME_ROW,
    },
    daily::{shift_yyyymmdd, today_yyyymmdd},
    tour::{
        TourEntry, tour_entry, tour_find_by_npc_id, tour_tab_count, tour_tab_id, tour_total_entries,
    },
    tutorial::{TutorialPlayState, TutorialView, make_tutorial_play_action},
    workshop::{WorkshopModal, WorkshopPickerTarget, WorkshopState, workshop_filtered_cards},
};
use crate::storage::{
    ActiveDeckRef, CUSTOM_DECK_SLOTS, MAX_DECK_NAME_CHARS, NamedDeck, SaveStore, SavedReplay,
    WORKSHOP_DRAFT_SLOTS,
};
use crate::theme::ThemeId;
use crate::widgets::{
    cost_label, format_osc52_clipboard,
    fx::{BanterTrigger, BattleFxState, compose_reactive_banter},
    pack_opening::PackOpeningState,
    tr, tr4,
    world_map::{
        DEFAULT_CELL_ASPECT, MAP_ZOOM_MAX, MAP_ZOOM_MIN, MapProjection, WorldMapNodeHit,
        spatial_neighbor_on_screen, wrap_lon,
    },
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use qbt_ai::{
    AnalysisOptions, BotAction, BotDifficulty, BotOptions, BotStrategy, ReplayAnalysis,
    ReplayCoachOptions, ReplayCoachReport, SearchMode, TopMovesAnalysis, analyze_decision,
    analyze_top_moves, decide_with_catalog, historical_decision, public_seed_from_view,
    scan_replay_coach,
};
use qbt_core::{
    BanterCatalog, BloodRankInfo, BotView, COLS, CardCatalog, CardDef, CardId, CardUnlockDelta,
    CardUnlockSource, CareerCatalog, CareerCollection, CareerDeckValidation, CareerProgress,
    CareerUnlockKind, ChallengerCatalog, ChallengerDifficulty, Command, DECK_SIZE,
    DEFAULT_PUZZLE_SOLVER_MAX_STATES, DailyMedal, DraftPhase, DraftSession, DraftStatus,
    GaiaLandmarkMode, GaiaMapCatalog, Game, GoldSaucerCatalog, Locale, MatchShareCardInput,
    MovePreview, OPENING_HAND_SIZE, Phase, Placement, Player, PuzzleCatalog, PuzzleDefinition,
    PuzzleMove, PuzzleStatus, ROWS, Rarity, Replay, ReplayTimeline, RulesVersion,
    SHADOWBLOOD_QUEEN_CARD_ID, SurvivalMedal, SurvivalSession, SurvivalStatus, SynergyArchetype,
    TUTORIAL_LESSON_COUNT, TimelineFrame, TournamentCatalog, TournamentSession, TournamentStatus,
    TutorialExpectedAction, WorkshopDraft, WorkshopSolveStatus, blood_rank_info, card_by_id,
    card_matches_synergy, compute_career_collection, create_boss_opening_position_with_catalog,
    create_daily_recorded_game_with_catalog, create_game_with_catalog,
    create_gold_saucer_recorded_game_with_catalog, create_position_with_catalog,
    decode_deck_code_with_catalog, decode_puzzle_code_with_catalog,
    derived_tokens_for_card_with_catalog, diff_newly_unlocked_cards, encode_deck_code_with_catalog,
    encode_puzzle_code_with_catalog, evaluate_daily_medal, export_position, format_daily_date,
    format_match_share_card, generate_daily_challenge, is_boss_unlocked, is_region_unlocked,
    legal_moves_with_catalog, localized_card_name, mulligan, observe_game,
    parent_cards_for_token_with_catalog, pass_with_catalog, play_with_catalog,
    score_breakdown_with_catalog, simulate_move_preview_with_catalog, track_own_remaining_deck,
    validate_career_deck, validate_deck, verify_puzzle_solvable,
};
use ratatui::layout::{Position, Rect};
use std::collections::HashMap;
#[cfg(not(test))]
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenMode {
    Title,
    Menu,
    Tabletop,
    Gallery,
    Codex,
    Replay,
    Carnival,
    Tour,
    Tournament,
    GoldSaucer,
    Honor,
    Daily,
    Draft,
    Expedition,
    Workshop,
    Tutorial,
}

/// Top-level 5-item ceremonial Title Screen menu (`screens/title.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleItem {
    Play,
    DecksAndCodex,
    HonorAndStats,
    Settings,
    Exit,
}

impl TitleItem {
    pub const ALL: [TitleItem; 5] = [
        TitleItem::Play,
        TitleItem::DecksAndCodex,
        TitleItem::HonorAndStats,
        TitleItem::Settings,
        TitleItem::Exit,
    ];
}

/// 3 clean top-level category tabs inside the v2.0 Play Hub (`screens/menu.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HubCategory {
    /// Story / Rebirth journey (5 items): Tutorial, World Tour, Shinra-8, Gold Saucer, Card Carnival.
    Story,
    /// Free & Arcade challenges (3 items): Free Battle (AI/2P/QBI), Daily Challenge, Mako Draft.
    Arcade,
    /// Creative & Study tools (2 items): Puzzle Workshop, Replay & AI Coach.
    Workshop,
}

impl HubCategory {
    pub const ALL: [HubCategory; 3] = [
        HubCategory::Story,
        HubCategory::Arcade,
        HubCategory::Workshop,
    ];

    pub const fn index(self) -> usize {
        match self {
            HubCategory::Story => 0,
            HubCategory::Arcade => 1,
            HubCategory::Workshop => 2,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            HubCategory::Story => HubCategory::Arcade,
            HubCategory::Arcade => HubCategory::Workshop,
            HubCategory::Workshop => HubCategory::Story,
        }
    }

    pub const fn prev(self) -> Self {
        match self {
            HubCategory::Story => HubCategory::Workshop,
            HubCategory::Arcade => HubCategory::Story,
            HubCategory::Workshop => HubCategory::Arcade,
        }
    }

    pub const fn items(self) -> &'static [MenuItem] {
        match self {
            HubCategory::Story => &[
                MenuItem::KalmTutorial,
                MenuItem::WorldTour,
                MenuItem::Tournament,
                MenuItem::GoldSaucer,
                MenuItem::CardCarnival,
            ],
            HubCategory::Arcade => &[
                MenuItem::FreeBattle,
                MenuItem::DailyChallenge,
                MenuItem::MakoDraft,
                MenuItem::Expedition,
            ],
            HubCategory::Workshop => &[MenuItem::PuzzleWorkshop, MenuItem::ReplayHistory],
        }
    }

    pub const fn label(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::ZhCn, HubCategory::Story) => "生涯与故事",
            (Locale::ZhCn, HubCategory::Arcade) => "自由与挑战",
            (Locale::ZhCn, HubCategory::Workshop) => "工坊与复盘",
            (Locale::ZhTw, HubCategory::Story) => "生涯與故事",
            (Locale::ZhTw, HubCategory::Arcade) => "自由與挑戰",
            (Locale::ZhTw, HubCategory::Workshop) => "工坊與復盤",
            (Locale::En, HubCategory::Story) => "Story & Rebirth",
            (Locale::En, HubCategory::Arcade) => "Free & Arcade",
            (Locale::En, HubCategory::Workshop) => "Workshop & Replay",
            (Locale::Ja, HubCategory::Story) => "ストーリー・生涯",
            (Locale::Ja, HubCategory::Arcade) => "フリー・挑戦",
            (Locale::Ja, HubCategory::Workshop) => "工房・リプレイ",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoldSaucerTab {
    Challenges,
    Survival,
}

/// Dual view mode inside World Tour (`WorldMap` default <-> classic `RegionDossier` list).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TourViewMode {
    #[default]
    WorldMap,
    RegionDossier,
}

/// Semantic button actions inside the Gaia World Map bottom `ButtonBar` (Contract 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TourMapButtonAction {
    EnterRegion,
    OpenLandmark(GaiaLandmarkMode),
    CycleProjection,
    SwitchToList,
}

/// Post-match career unlock, Blood Hunter rank-up, opponent banter, and mode-progression summary.
#[derive(Debug, Clone, Default)]
pub struct MatchRewardSummary {
    pub newly_unlocked: Vec<CardUnlockDelta>,
    pub old_rank: Option<BloodRankInfo>,
    pub new_rank: Option<BloodRankInfo>,
    pub rank_up: bool,
    pub banter_speaker: Option<String>,
    pub banter_line: Option<String>,
    pub survival_medal: Option<SurvivalMedal>,
    pub survival_status: Option<SurvivalStatus>,
    pub survival_cumulative: Option<(i64, i64)>,
    pub survival_bonus_earned: bool,
    pub survival_can_advance: bool,
    pub tournament_round_won: Option<bool>,
    pub tournament_status: Option<TournamentStatus>,
    pub tournament_can_retry: bool,
    pub tournament_can_advance: bool,
    pub tournament_can_exhibition: bool,
    pub daily_date: Option<u32>,
    pub daily_medal: Option<DailyMedal>,
    pub daily_is_new_best: bool,
    pub draft_record: Option<(usize, usize)>,
    pub draft_status: Option<DraftStatus>,
    pub draft_can_advance: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalleryLayout {
    SingleDetail,
    GridAll,
}

/// Strict FF7 Rebirth two-stage gameplay input state machine (unified across Tabletop & Carnival).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayInputState {
    /// Default turn state: Left/Right moves strictly inside hand dock; Up/Down NEVER jump to board.
    SelectCard,
    /// Card locked for placement: Up/Down/Left/Right moves strictly inside 3x5 board;
    /// bottom row Down NEVER drops to hand; only Cancel unlocks back to SelectCard.
    PlaceCard,
    /// Explicit read-only board inspection (entered via Tab/I/Gamepad X); Cancel returns to SelectCard.
    InspectBoard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlsCaptureMode {
    None,
    WaitingInput(RebindableAction),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseMenuOption {
    Resume,
    DeckTracker,
    ExpeditionDeck,
    Restart,
    Controls,
    ReturnToMenu,
}

impl PauseMenuOption {
    pub const STANDARD: [PauseMenuOption; 4] = [
        PauseMenuOption::Resume,
        PauseMenuOption::Restart,
        PauseMenuOption::Controls,
        PauseMenuOption::ReturnToMenu,
    ];

    pub const WITH_TRACKER: [PauseMenuOption; 5] = [
        PauseMenuOption::Resume,
        PauseMenuOption::DeckTracker,
        PauseMenuOption::Restart,
        PauseMenuOption::Controls,
        PauseMenuOption::ReturnToMenu,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstPlayerChoice {
    P1,
    Ai,
    Random,
}

impl FirstPlayerChoice {
    pub fn next(self) -> Self {
        match self {
            FirstPlayerChoice::P1 => FirstPlayerChoice::Ai,
            FirstPlayerChoice::Ai => FirstPlayerChoice::Random,
            FirstPlayerChoice::Random => FirstPlayerChoice::P1,
        }
    }

    pub const fn label(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::ZhCn, FirstPlayerChoice::P1) => "P1 先手",
            (Locale::ZhCn, FirstPlayerChoice::Ai) => "AI 先手",
            (Locale::ZhCn, FirstPlayerChoice::Random) => "随机先手",
            (Locale::ZhTw, FirstPlayerChoice::P1) => "P1 先手",
            (Locale::ZhTw, FirstPlayerChoice::Ai) => "AI 先手",
            (Locale::ZhTw, FirstPlayerChoice::Random) => "隨機先手",
            (Locale::En, FirstPlayerChoice::P1) => "P1 First",
            (Locale::En, FirstPlayerChoice::Ai) => "AI First",
            (Locale::En, FirstPlayerChoice::Random) => "Random",
            (Locale::Ja, FirstPlayerChoice::P1) => "P1 先攻",
            (Locale::Ja, FirstPlayerChoice::Ai) => "AI 先攻",
            (Locale::Ja, FirstPlayerChoice::Random) => "ランダム",
        }
    }

    pub fn resolve(self, seed: u32) -> Player {
        match self {
            FirstPlayerChoice::P1 => Player::P1,
            FirstPlayerChoice::Ai => Player::P2,
            FirstPlayerChoice::Random => {
                if seed.is_multiple_of(2) {
                    Player::P1
                } else {
                    Player::P2
                }
            }
        }
    }
}

pub fn next_difficulty(d: BotDifficulty) -> BotDifficulty {
    match d {
        BotDifficulty::Easy => BotDifficulty::Normal,
        BotDifficulty::Normal => BotDifficulty::Hard,
        BotDifficulty::Hard => BotDifficulty::Easy,
    }
}

pub const fn difficulty_label(d: BotDifficulty, locale: Locale) -> &'static str {
    match (locale, d) {
        (Locale::ZhCn, BotDifficulty::Easy) => "简单 Easy",
        (Locale::ZhCn, BotDifficulty::Normal) => "普通 Normal",
        (Locale::ZhCn, BotDifficulty::Hard) => "困难 Hard",
        (Locale::ZhTw, BotDifficulty::Easy) => "簡單 Easy",
        (Locale::ZhTw, BotDifficulty::Normal) => "普通 Normal",
        (Locale::ZhTw, BotDifficulty::Hard) => "困難 Hard",
        (Locale::En, BotDifficulty::Easy) => "Easy",
        (Locale::En, BotDifficulty::Normal) => "Normal",
        (Locale::En, BotDifficulty::Hard) => "Hard",
        (Locale::Ja, BotDifficulty::Easy) => "イージー Easy",
        (Locale::Ja, BotDifficulty::Normal) => "ノーマル Normal",
        (Locale::Ja, BotDifficulty::Hard) => "ハード Hard",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotseatCurtainReason {
    OpeningMulligan,
    TurnHandoff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotseatCurtain {
    pub next_player: Player,
    pub reason: HotseatCurtainReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MatchKind {
    FullPreset,
    CustomDeck,
    Hotseat2P,
    DemoShowcase,
    WorldTour {
        npc_id: String,
        is_boss: bool,
    },
    Tournament {
        round: usize,
        opponent_id: String,
        is_exhibition: bool,
    },
    GoldSaucerChallenge {
        challenge_id: String,
    },
    GoldSaucerSurvival {
        challenge_id: String,
        round: usize,
    },
    DailyChallenge {
        date_yyyymmdd: u32,
        use_shared_deck: bool,
    },
    Expedition,
    MakoDraft {
        match_index: usize,
    },
}

pub fn to_challenger_difficulty(d: BotDifficulty) -> ChallengerDifficulty {
    match d {
        BotDifficulty::Easy => ChallengerDifficulty::Easy,
        BotDifficulty::Normal => ChallengerDifficulty::Normal,
        BotDifficulty::Hard => ChallengerDifficulty::Hard,
    }
}

pub fn from_challenger_difficulty(d: ChallengerDifficulty) -> BotDifficulty {
    match d {
        ChallengerDifficulty::Easy => BotDifficulty::Easy,
        ChallengerDifficulty::Normal => BotDifficulty::Normal,
        ChallengerDifficulty::Hard => BotDifficulty::Hard,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodexFilter {
    All,
    Rank1,
    Rank2,
    Rank3,
    Replace,
    Standard,
    Legendary,
    Token,
}

impl CodexFilter {
    pub const ALL: [CodexFilter; 8] = [
        CodexFilter::All,
        CodexFilter::Rank1,
        CodexFilter::Rank2,
        CodexFilter::Rank3,
        CodexFilter::Replace,
        CodexFilter::Standard,
        CodexFilter::Legendary,
        CodexFilter::Token,
    ];

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&f| f == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|&f| f == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub const fn label(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::ZhCn, CodexFilter::All) => "全部",
            (Locale::ZhCn, CodexFilter::Rank1) => "R1",
            (Locale::ZhCn, CodexFilter::Rank2) => "R2",
            (Locale::ZhCn, CodexFilter::Rank3) => "R3",
            (Locale::ZhCn, CodexFilter::Replace) => "替换",
            (Locale::ZhCn, CodexFilter::Standard) => "标准",
            (Locale::ZhCn, CodexFilter::Legendary) => "传奇",
            (Locale::ZhCn, CodexFilter::Token) => "衍生",
            (Locale::ZhTw, CodexFilter::All) => "全部",
            (Locale::ZhTw, CodexFilter::Rank1) => "R1",
            (Locale::ZhTw, CodexFilter::Rank2) => "R2",
            (Locale::ZhTw, CodexFilter::Rank3) => "R3",
            (Locale::ZhTw, CodexFilter::Replace) => "替換",
            (Locale::ZhTw, CodexFilter::Standard) => "標準",
            (Locale::ZhTw, CodexFilter::Legendary) => "傳奇",
            (Locale::ZhTw, CodexFilter::Token) => "衍生",
            (Locale::En, CodexFilter::All) => "All",
            (Locale::En, CodexFilter::Rank1) => "R1",
            (Locale::En, CodexFilter::Rank2) => "R2",
            (Locale::En, CodexFilter::Rank3) => "R3",
            (Locale::En, CodexFilter::Replace) => "REP",
            (Locale::En, CodexFilter::Standard) => "Std",
            (Locale::En, CodexFilter::Legendary) => "Leg",
            (Locale::En, CodexFilter::Token) => "Tok",
            (Locale::Ja, CodexFilter::All) => "全て",
            (Locale::Ja, CodexFilter::Rank1) => "R1",
            (Locale::Ja, CodexFilter::Rank2) => "R2",
            (Locale::Ja, CodexFilter::Rank3) => "R3",
            (Locale::Ja, CodexFilter::Replace) => "上書",
            (Locale::Ja, CodexFilter::Standard) => "通常",
            (Locale::Ja, CodexFilter::Legendary) => "伝説",
            (Locale::Ja, CodexFilter::Token) => "生成",
        }
    }

    pub fn matches(self, card: &CardDef) -> bool {
        match self {
            CodexFilter::All => true,
            CodexFilter::Rank1 => card.placement == Placement::Normal && card.cost == 1,
            CodexFilter::Rank2 => card.placement == Placement::Normal && card.cost == 2,
            CodexFilter::Rank3 => card.placement == Placement::Normal && card.cost == 3,
            CodexFilter::Replace => card.placement == Placement::Replace,
            CodexFilter::Standard => card.rarity == Rarity::Standard,
            CodexFilter::Legendary => card.rarity == Rarity::Legendary,
            CodexFilter::Token => card.rarity == Rarity::Token,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodexFocus {
    Catalog,
    Deck,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    WorldTour,
    Tournament,
    GoldSaucer,
    CardCarnival,
    FreeBattle,
    DeckCodex,
    ReplayHistory,
    PixelGallery,
    Honor,
    Controls,
    DailyChallenge,
    MakoDraft,
    Expedition,
    PuzzleWorkshop,
    KalmTutorial,
}

impl MenuItem {
    pub const ALL: [MenuItem; 15] = [
        MenuItem::WorldTour,
        MenuItem::Tournament,
        MenuItem::GoldSaucer,
        MenuItem::CardCarnival,
        MenuItem::FreeBattle,
        MenuItem::DeckCodex,
        MenuItem::ReplayHistory,
        MenuItem::PixelGallery,
        MenuItem::Honor,
        MenuItem::Controls,
        MenuItem::DailyChallenge,
        MenuItem::MakoDraft,
        MenuItem::PuzzleWorkshop,
        MenuItem::KalmTutorial,
        MenuItem::Expedition,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodexInputMode {
    Normal,
    Search,
    ImportCode,
    RenameDeck,
}

#[derive(Debug, Clone)]
pub struct ReplaySession {
    pub title_zh: String,
    pub title_en: String,
    pub replay: Replay,
    pub frames: Vec<TimelineFrame>,
    pub step: usize,
    pub board_row: usize,
    pub board_col: usize,
    pub event_scroll: usize,
    pub opponent_strategy: BotStrategy,
    pub return_screen: ScreenMode,
    pub coach_enabled: bool,
    pub coach_report: Option<ReplayCoachReport>,
    pub step_analyses: HashMap<usize, Result<ReplayAnalysis, String>>,
    pub multipv_enabled: bool,
    pub step_multipv: HashMap<(usize, SearchMode), Result<TopMovesAnalysis, String>>,
}

impl ReplaySession {
    pub fn from_replay(
        replay: Replay,
        catalog: &CardCatalog,
        title_zh: String,
        title_en: String,
        opponent_strategy: BotStrategy,
        return_screen: ScreenMode,
    ) -> Result<Self, String> {
        let timeline = ReplayTimeline::new(replay.clone(), catalog)
            .or_else(|_| ReplayTimeline::from_any_phase(replay.clone(), catalog))
            .map_err(|e| e.to_string())?;
        let mut frames = Vec::with_capacity(timeline.len() + 1);
        for s in 0..=timeline.len() {
            frames.push(timeline.at(s).map_err(|e| e.to_string())?);
        }
        let last = frames.len().saturating_sub(1);
        Ok(Self {
            title_zh,
            title_en,
            replay,
            frames,
            step: last,
            board_row: 1,
            board_col: 2,
            event_scroll: 0,
            opponent_strategy,
            return_screen,
            coach_enabled: false,
            coach_report: None,
            step_analyses: HashMap::new(),
            multipv_enabled: false,
            step_multipv: HashMap::new(),
        })
    }

    pub fn current_frame(&self) -> &TimelineFrame {
        &self.frames[self.step.min(self.frames.len().saturating_sub(1))]
    }

    pub fn max_step(&self) -> usize {
        self.frames.len().saturating_sub(1)
    }

    fn build_timeline<'a>(&self, catalog: &'a CardCatalog) -> Result<ReplayTimeline<'a>, String> {
        ReplayTimeline::new(self.replay.clone(), catalog)
            .or_else(|_| ReplayTimeline::from_any_phase(self.replay.clone(), catalog))
            .map_err(|e| e.to_string())
    }

    pub fn ensure_coach_loaded(&mut self, catalog: &CardCatalog) {
        let Ok(timeline) = self.build_timeline(catalog) else {
            return;
        };
        if self.coach_report.is_none() {
            let opts = ReplayCoachOptions::new(Player::P1)
                .with_difficulty(BotDifficulty::Normal)
                .with_strategy(self.opponent_strategy);
            let report = scan_replay_coach(&timeline, catalog, opts);
            self.coach_report = Some(report);
        }
        self.ensure_step_analysis_with_timeline(&timeline, catalog);
    }

    pub fn ensure_step_analysis(&mut self, catalog: &CardCatalog) {
        if !self.coach_enabled || self.step_analyses.contains_key(&self.step) {
            return;
        }
        let Ok(timeline) = self.build_timeline(catalog) else {
            return;
        };
        self.ensure_step_analysis_with_timeline(&timeline, catalog);
    }

    fn ensure_step_analysis_with_timeline(
        &mut self,
        timeline: &ReplayTimeline<'_>,
        catalog: &CardCatalog,
    ) {
        if self.step_analyses.contains_key(&self.step) {
            return;
        }
        if self.step == 0 {
            self.step_analyses.insert(
                0,
                Err("初始局面无历史行动（请按 → 步进至落牌/过牌回合）".into()),
            );
            return;
        }
        let res = match historical_decision(timeline, self.step) {
            Ok((view, actual)) => {
                let strat = if view.player == Player::P2 {
                    self.opponent_strategy
                } else {
                    BotStrategy::Neutral
                };
                let opts = AnalysisOptions::new(BotDifficulty::Normal)
                    .with_max_nodes(96)
                    .with_strategy(strat);
                Ok(analyze_decision(&view, actual, catalog, opts))
            }
            Err(err) => Err(err.to_string()),
        };
        self.step_analyses.insert(self.step, res);
    }

    /// Compute and cache Top-5 Multi-PV candidates for `self.step` strictly through `&BotView`.
    pub fn ensure_step_multipv(&mut self, catalog: &CardCatalog, mode: SearchMode) {
        if !self.multipv_enabled || self.step_multipv.contains_key(&(self.step, mode)) {
            return;
        }
        let res = if self.step == 0 {
            let frame = self.current_frame();
            if frame.game.phase == Phase::Playing {
                let view = observe_game(&frame.game, frame.game.turn);
                let strat = if view.player == Player::P2 {
                    self.opponent_strategy
                } else {
                    BotStrategy::Neutral
                };
                let opts = BotOptions::for_view(&view, BotDifficulty::Normal)
                    .with_max_nodes(160)
                    .with_strategy(strat)
                    .with_search_mode(mode);
                Ok(analyze_top_moves(&view, catalog, opts, 5))
            } else {
                Err("Initial frame is not in Playing phase".into())
            }
        } else {
            match self.build_timeline(catalog) {
                Ok(timeline) => match historical_decision(&timeline, self.step) {
                    Ok((view, _actual)) => {
                        let strat = if view.player == Player::P2 {
                            self.opponent_strategy
                        } else {
                            BotStrategy::Neutral
                        };
                        let opts = BotOptions::for_view(&view, BotDifficulty::Normal)
                            .with_max_nodes(160)
                            .with_strategy(strat)
                            .with_search_mode(mode);
                        Ok(analyze_top_moves(&view, catalog, opts, 5))
                    }
                    Err(err) => Err(err.to_string()),
                },
                Err(err) => Err(err),
            }
        };
        self.step_multipv.insert((self.step, mode), res);
    }
}

/// P2 opponent engine backend selectable in Free Battle (when not in Hotseat 2P).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum P2EngineBackend {
    #[default]
    BuiltInAi,
    LocalQbtEngine {
        command: String,
    },
    CustomQbi {
        command: String,
    },
}

#[derive(Debug, Default, Clone)]
pub struct UiHitMap {
    pub board_cells: [[Rect; COLS]; ROWS],
    pub hand_slots: Vec<Rect>,
    pub gallery_items: Vec<Rect>,
    pub title_items: Vec<(TitleItem, Rect)>,
    pub title_btn_locale: Option<Rect>,
    pub hub_category_tabs: Vec<(HubCategory, Rect)>,
    pub menu_items: Vec<(MenuItem, Rect)>,
    pub menu_history_rows: Vec<(usize, Rect)>,
    pub menu_btn_start: Option<Rect>,
    pub menu_btn_back_title: Option<Rect>,
    pub collection_tabs: Vec<(ScreenMode, Rect)>,
    pub controls_footer_btns: Vec<Rect>,
    pub menu_btn_first: Option<Rect>,
    pub menu_btn_vs_mode: Option<Rect>,
    pub menu_btn_p2_engine: Option<Rect>,
    pub menu_btn_ai_deck: Option<Rect>,
    pub menu_btn_ai_diff: Option<Rect>,
    pub menu_btn_deck_pick: Option<Rect>,
    pub menu_btn_deck_edit: Option<Rect>,
    pub menu_btn_demo: Option<Rect>,
    pub menu_btn_career_toggle: Option<Rect>,
    pub menu_btn_career_starter: Option<Rect>,
    pub hotseat_btn_reveal: Option<Rect>,
    pub deck_picker_rows: Vec<(ActiveDeckRef, Rect)>,
    pub tournament_rows: Vec<(usize, Rect)>,
    pub tournament_btn_primary: Option<Rect>,
    pub tournament_btn_secondary: Option<Rect>,
    pub tournament_btn_deck: Option<Rect>,
    pub gold_saucer_tabs: Vec<(GoldSaucerTab, Rect)>,
    pub gold_saucer_rows: Vec<(usize, Rect)>,
    pub gold_saucer_btn_primary: Option<Rect>,
    pub gold_saucer_btn_secondary: Option<Rect>,
    pub gold_saucer_btn_deck: Option<Rect>,
    pub mulligan_cards: Vec<Rect>,
    pub mulligan_btn_toggle_all: Option<Rect>,
    pub mulligan_btn_confirm: Option<Rect>,
    pub finished_btn_rematch: Option<Rect>,
    pub finished_btn_menu: Option<Rect>,
    pub finished_btn_replay: Option<Rect>,
    pub finished_btn_share: Option<Rect>,
    pub finished_btn_pack: Option<Rect>,
    pub deck_tracker_rect: Option<Rect>,
    pub pack_cards: Vec<(usize, Rect)>,
    pub pack_btns: Vec<Rect>,
    pub pause_menu_rows: Vec<(usize, Rect)>,
    pub pass_confirm_btn_ok: Option<Rect>,
    pub pass_confirm_btn_cancel: Option<Rect>,
    pub controls_modal_rows: Vec<(usize, Rect)>,
    pub carnival_result_btns: Vec<Rect>,
    pub honor_btn_back: Option<Rect>,
    pub codex_slot_tabs: Vec<(usize, Rect)>,
    pub codex_catalog_rows: Vec<(CardId, Rect)>,
    pub codex_deck_rows: Vec<(CardId, Rect)>,
    pub codex_filter_tabs: Vec<(CodexFilter, Rect)>,
    pub codex_synergy_tabs: Vec<(Option<SynergyArchetype>, Rect)>,
    pub codex_btn_play: Option<Rect>,
    pub codex_btn_copy: Option<Rect>,
    pub codex_btn_import: Option<Rect>,
    pub codex_btn_rename: Option<Rect>,
    pub codex_btn_preset: Option<Rect>,
    pub codex_btn_token: Option<Rect>,
    pub codex_btn_career_toggle: Option<Rect>,
    pub carnival_rows: Vec<(usize, Rect)>,
    pub carnival_filter_tabs: Vec<(CarnivalChapterFilter, Rect)>,
    pub carnival_btn_start: Option<Rect>,
    pub carnival_btn_import: Option<Rect>,
    pub tour_region_tabs: Vec<(usize, Rect)>,
    pub tour_rows: Vec<(usize, Rect)>,
    pub tour_btn_start: Option<Rect>,
    pub tour_btn_deck: Option<Rect>,
    pub tour_btn_edit_deck: Option<Rect>,
    pub tour_map_nodes: Vec<WorldMapNodeHit>,
    pub tour_map_btns: Vec<(TourMapButtonAction, Rect)>,
    pub tour_map_rect: Rect,
    pub tour_map_globe_radii: (f64, f64),
    pub replay_coach_moments: Vec<(usize, Rect)>,
    pub honor_btn_reset: Option<Rect>,
    pub honor_reset_btn_cancel: Option<Rect>,
    pub honor_reset_btn_confirm: Option<Rect>,
    pub daily_rows: Vec<(u32, Rect)>,
    pub daily_btn_prev_day: Option<Rect>,
    pub daily_btn_today: Option<Rect>,
    pub daily_btn_next_day: Option<Rect>,
    pub daily_btn_deck_mode: Option<Rect>,
    pub daily_btn_start: Option<Rect>,
    pub draft_choice_cards: Vec<(usize, Rect)>,
    pub draft_btn_primary: Option<Rect>,
    pub draft_btn_abandon: Option<Rect>,
    pub draft_confirm_cancel: Option<Rect>,
    pub draft_confirm_ok: Option<Rect>,
    pub workshop_btn_solve: Option<Rect>,
    pub workshop_btn_test: Option<Rect>,
    pub workshop_btn_export: Option<Rect>,
    pub workshop_btn_import: Option<Rect>,
    pub workshop_btn_clone: Option<Rect>,
    pub workshop_btn_save: Option<Rect>,
    pub tutorial_select_rows: Vec<(usize, Rect)>,
    pub tutorial_select_btn_start: Option<Rect>,
    pub tutorial_select_btn_back: Option<Rect>,
    pub tutorial_lesson_tabs: Vec<(usize, Rect)>,
    pub tutorial_btn_pass: Option<Rect>,
    pub tutorial_btn_primary: Option<Rect>,
    pub tutorial_btn_retry: Option<Rect>,
    pub tutorial_btn_menu: Option<Rect>,
}

pub struct App {
    pub catalog: &'static CardCatalog,
    pub sprites: SpriteRegistry,
    pub storage: SaveStore,
    pub locale: Locale,

    pub screen: ScreenMode,
    pub prev_screen: ScreenMode,
    pub gallery_layout: GalleryLayout,
    pub gallery_index: usize,
    pub graphics: GraphicsMode,
    pub backdrop: BackdropMode,
    pub theme: ThemeId,

    // Ceremonial Title Screen & 3-Category Play Hub navigation + mouse hover feedback
    pub title_cursor: usize,
    pub hovered_title_locale: bool,
    pub ambient_elapsed_ms: u64,
    pub hub_category: HubCategory,
    pub hub_cursors: [usize; 3],
    pub hub_focus_bar: bool,
    pub hub_btn_cursor: usize,
    pub hovered_hub_tab: Option<HubCategory>,
    pub hovered_hub_mode_pill: bool,
    pub hovered_hub_item: Option<usize>,
    pub collection_return_screen: ScreenMode,
    pub honor_return_screen: ScreenMode,
    pub menu_cursor: usize,
    pub menu_p1_preset: usize,
    pub menu_p2_preset: usize,
    pub menu_hotseat_2p: bool,
    pub p2_deck: ActiveDeckRef,
    pub menu_first_player: FirstPlayerChoice,
    pub ai_difficulty: BotDifficulty,
    pub p2_engine_backend: P2EngineBackend,
    pub local_qbt_engine_cmd: Option<String>,
    pub custom_qbi_engine_cmd: Option<String>,
    pub qbi_client: Option<QbiBotClient>,
    pub qbi_engine_display_name: Option<String>,
    pub active_match_uses_qbi: bool,
    pub active_deck: ActiveDeckRef,
    pub deck_picker_open: bool,
    pub deck_picker_for_p2: bool,
    pub deck_picker_cursor: usize,
    pub menu_history_open: bool,
    pub menu_history_cursor: usize,

    // Local 2-Player Hotseat anti-peek handoff state
    pub hotseat_mulligan_player: Player,
    pub hotseat_curtain: Option<HotseatCurtain>,
    pub hotseat_last_revealed_player: Option<Player>,

    // Active match & replay recording state
    pub match_kind: MatchKind,
    pub match_seed: u32,
    pub game: Game,
    pub active_replay: Option<Replay>,
    pub active_opponent_npc_id: Option<String>,
    pub active_bot_strategy: BotStrategy,
    pub match_archived: bool,
    pub play_state: PlayInputState,
    pub board_row: usize,
    pub board_col: usize,
    pub hand_cursor: usize,
    pub selected_hand: Option<usize>,

    // Frame-driven match presentation timeline
    pub presenter: MatchPresenter,

    // In-game System Settings Center (`[K]`) + pause confirmation menu
    pub controls: ControlConfig,
    pub controls_open: bool,
    pub controls_cursor: usize,
    pub controls_focus_bar: bool,
    pub controls_btn_cursor: usize,
    pub controls_capture: ControlsCaptureMode,
    pub gamepad_detected_style: GamepadPromptStyle,
    pub gamepad_connected_name: Option<String>,
    pub active_device: ActiveInputDevice,
    pub pause_menu_open: bool,
    pub pause_menu_cursor: usize,
    pub pass_confirm_open: bool,
    pub pass_confirm_cursor: usize,

    // Wave 21B: Tabletop combat VFX, reactive opponent banter & Royal Booster Pack ceremony
    pub battle_fx: BattleFxState,
    pub pack_opening: Option<PackOpeningState>,
    pub pack_ceremony_claimed: bool,

    // Wave 22: Fair Own-Deck Tracker drawer, Match max chain & Share Card export
    pub deck_tracker_open: bool,
    pub deck_tracker_scroll: usize,
    pub match_max_chain: usize,
    pub last_share_card: Option<String>,
    pub share_card_copied_feedback: bool,

    // Mulligan phase state (5 opening cards + bottom 2-button ButtonBar)
    pub mulligan_cursor: usize,
    pub mulligan_marks: [bool; OPENING_HAND_SIZE],
    pub mulligan_focus_buttons: bool,
    pub mulligan_btn_cursor: usize,

    // Finished overlay toggle & 3-button ButtonBar cursor (0: Rematch/Next, 1: Replay, 2: Back)
    pub show_finished_overlay: bool,
    pub finished_cursor: usize,

    // Codex & 8-slot Deck Workshop state
    pub codex_filter: CodexFilter,
    pub codex_synergy: Option<SynergyArchetype>,
    pub hovered_codex_synergy: Option<Option<SynergyArchetype>>,
    pub hovered_codex_btn: Option<usize>,
    pub codex_search: String,
    pub codex_input_mode: CodexInputMode,
    pub codex_import_buf: String,
    pub codex_rename_buf: String,
    pub codex_focus: CodexFocus,
    pub codex_catalog_cursor: usize,
    pub codex_deck_cursor: usize,
    pub codex_slot: usize,
    pub codex_preset_copy_idx: usize,
    pub custom_decks: Vec<NamedDeck>,
    pub last_copied_code: Option<String>,

    // Card Carnival 22-puzzle state
    pub carnival_view: CarnivalView,
    pub carnival_filter: CarnivalChapterFilter,
    pub carnival_cursor: usize,
    pub carnival_select_focus_bar: bool,
    pub carnival_select_btn_cursor: usize,
    pub carnival_import_mode: bool,
    pub carnival_import_buf: String,
    pub carnival_play: Option<CarnivalPlayState>,
    pub carnival_return_to_workshop: bool,

    // Kalm Town 5-lesson interactive official tutorial state
    pub tutorial_view: TutorialView,
    pub tutorial_select_cursor: usize,
    pub tutorial_select_focus_bar: bool,
    pub tutorial_select_btn_cursor: usize,
    pub tutorial_play: Option<TutorialPlayState>,

    // Career Mode progression & post-match reward banners
    pub career_mode: bool,
    pub career_progress: CareerProgress,
    pub last_match_rewards: Option<MatchRewardSummary>,
    pub last_carnival_rewards: Option<MatchRewardSummary>,

    // Shinra-8 Cruise Tournament (5+1) state
    pub tournament_session: Option<TournamentSession>,
    pub tournament_cursor: usize,
    pub tournament_focus_bar: bool,
    pub tournament_btn_cursor: usize,

    // Gold Saucer (6 Special Challenges + 3 Multi-Round Survival) state
    pub gold_saucer_tab: GoldSaucerTab,
    pub gold_saucer_cursor: usize,
    pub gold_saucer_focus_bar: bool,
    pub gold_saucer_btn_cursor: usize,
    pub survival_session: Option<SurvivalSession>,

    // World Tour (Gaia World Map + 33 challengers & Boss dossier) state
    pub cell_aspect: f64,
    pub tour_view: TourViewMode,
    pub tour_map_node_idx: usize,
    pub tour_map_projection: MapProjection,
    pub tour_map_btn_cursor: usize,
    pub tour_map_zoom: f64,
    pub tour_map_pan_lon: f64,
    pub tour_map_pan_lat: f64,
    pub tour_map_manual_cam: bool,
    pub tour_map_drag_anchor: Option<(u16, u16, f64, f64, bool)>,
    pub tour_globe_lon: f64,
    pub tour_globe_lat: f64,
    pub tour_globe_target_lon: f64,
    pub tour_globe_target_lat: f64,
    pub tour_map_last_click_node: Option<usize>,
    pub tour_region_idx: usize,
    pub tour_cursor: usize,
    pub tour_focus_bar: bool,
    pub tour_btn_cursor: usize,

    // Replay Timeline + AI Coach screen state
    pub replay_session: Option<ReplaySession>,

    // Honor & Stats Hall safe career reset two-step guard & ButtonBar
    pub honor_btn_cursor: usize,
    pub honor_reset_confirm_open: bool,
    pub honor_reset_confirm_cursor: usize,

    // Offline Daily Unified-Seed Challenge state
    pub daily_selected_date: u32,
    pub daily_use_shared_deck: bool,
    pub daily_focus_bar: bool,
    pub daily_btn_cursor: usize,

    // Mako Draft Arena (15-round 3-choice + 5W/2L gauntlet) state
    pub expedition: expedition::ExpeditionUi,
    pub draft_session: Option<DraftSession>,
    pub draft_choice_cursor: usize,
    pub draft_focus_bar: bool,
    pub draft_btn_cursor: usize,
    pub draft_abandon_confirm_open: bool,
    pub draft_abandon_confirm_cursor: usize,

    // Optional fair Top-5 Multi-PV AI analysis panel (Practice Tabletop + Replay)
    pub tabletop_multipv_open: bool,
    pub multipv_search_mode: SearchMode,
    pub tabletop_multipv_cache: Option<TopMovesAnalysis>,

    // Interactive Puzzle Workshop state (W13-E2)
    pub workshop: WorkshopState,

    pub status_line: String,
    pub should_quit: bool,
    pub hit_map: UiHitMap,
}

impl App {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::new_internal(None, SaveStore::in_memory(), None, None, None)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn new_with_dirs(assets_dir: Option<PathBuf>, data_dir: Option<PathBuf>) -> Self {
        Self::new_with_cli_opts(assets_dir, data_dir, None, None, None)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn new_with_dirs_and_lang(
        assets_dir: Option<PathBuf>,
        data_dir: Option<PathBuf>,
        lang_override: Option<Locale>,
    ) -> Self {
        Self::new_with_cli_opts(assets_dir, data_dir, lang_override, None, None)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn new_with_dirs_and_opts(
        assets_dir: Option<PathBuf>,
        data_dir: Option<PathBuf>,
        lang_override: Option<Locale>,
        theme_override: Option<ThemeId>,
    ) -> Self {
        Self::new_with_cli_opts(assets_dir, data_dir, lang_override, theme_override, None)
    }

    pub fn new_with_cli_opts(
        assets_dir: Option<PathBuf>,
        data_dir: Option<PathBuf>,
        lang_override: Option<Locale>,
        theme_override: Option<ThemeId>,
        engine_p2_cmd: Option<String>,
    ) -> Self {
        let storage = SaveStore::load(data_dir);
        Self::new_internal(
            assets_dir,
            storage,
            lang_override,
            theme_override,
            engine_p2_cmd,
        )
    }

    fn new_internal(
        assets_dir: Option<PathBuf>,
        storage: SaveStore,
        lang_override: Option<Locale>,
        theme_override: Option<ThemeId>,
        engine_p2_cmd: Option<String>,
    ) -> Self {
        let catalog = CardCatalog::embedded();
        let sprites = SpriteRegistry::load(assets_dir);
        let gallery_ids = sprites.loaded_px_ids();
        let default_gallery_index = gallery_ids.iter().position(|&id| id == 86).unwrap_or(0);
        let p2_default = usize::from(catalog.presets().len() > 1);
        let career_mode = storage.data.career_mode;
        let career_progress = storage.data.career_progress.clone();
        let tournament_session = storage
            .data
            .active_tournament
            .as_ref()
            .and_then(|s| TournamentSession::from_saved_with_catalog(s, catalog).ok());
        let survival_session = storage
            .data
            .active_survival
            .as_ref()
            .and_then(|s| SurvivalSession::from_saved_with_catalog(s, catalog).ok());
        let draft_session = storage.data.active_draft.clone();
        let mut workshop = WorkshopState::default();
        if let Some(saved_draft) = storage.workshop_draft_slot(0) {
            workshop.draft = saved_draft.clone();
        }

        let mut custom_decks = storage.data.custom_decks.clone();
        if custom_decks.len() < CUSTOM_DECK_SLOTS {
            for idx in custom_decks.len()..CUSTOM_DECK_SLOTS {
                custom_decks.push(NamedDeck::default_slot(idx));
            }
        }
        let fresh_custom_decks = custom_decks.iter().all(|d| d.cards.is_empty());
        // Seed Slot 1 with the Career Starter 15-card deck on a brand-new profile so Career Mode
        // and Codex Workshop immediately give players a 100% owned, legal starting deck.
        if fresh_custom_decks {
            let starter_cards = CareerCatalog::embedded().starter_deck().to_vec();
            if !starter_cards.is_empty() {
                custom_decks[0].cards = starter_cards;
            } else if let Some(starter) = catalog.presets().first() {
                custom_decks[0].cards = starter.cards.clone();
            }
        }

        let mut active_deck = match storage.data.active_deck {
            ActiveDeckRef::Preset(idx) => {
                ActiveDeckRef::Preset(idx.min(catalog.presets().len().saturating_sub(1)))
            }
            ActiveDeckRef::Custom(idx) => ActiveDeckRef::Custom(idx.min(CUSTOM_DECK_SLOTS - 1)),
        };
        if career_mode && fresh_custom_decks {
            let col = compute_career_collection(&career_progress);
            let active_cards = match active_deck {
                ActiveDeckRef::Preset(i) => catalog
                    .presets()
                    .get(i)
                    .map(|p| p.cards.as_slice())
                    .unwrap_or(&[]),
                ActiveDeckRef::Custom(i) => custom_decks
                    .get(i)
                    .map(|d| d.cards.as_slice())
                    .unwrap_or(&[]),
            };
            if !validate_career_deck(active_cards, &col).ok
                && validate_career_deck(&custom_decks[0].cards, &col).ok
            {
                active_deck = ActiveDeckRef::Custom(0);
            }
        }
        let initial_p1_preset = match active_deck {
            ActiveDeckRef::Preset(idx) => idx,
            ActiveDeckRef::Custom(_) => 0,
        };
        let initial_codex_slot = match active_deck {
            ActiveDeckRef::Custom(idx) => idx,
            ActiveDeckRef::Preset(_) => 0,
        };

        let controls = storage.data.controls.clone();
        let locale = lang_override.unwrap_or(storage.data.locale);
        let graphics = storage.data.graphics;
        let backdrop = storage.data.backdrop;
        let theme = theme_override.unwrap_or(storage.data.theme);
        let map_projection = storage.data.map_projection;
        let (init_globe_lon, init_globe_lat) = GaiaMapCatalog::embedded()
            .nodes()
            .first()
            .map(|n| (n.lon, n.lat))
            .unwrap_or((66.2, 3.27));
        let game = Game::demo_showcase();
        let demo_replay = Replay::v2(&export_position(&game), RulesVersion::TurnDrawV1);
        let init_status = tr4(
            locale,
            "欢迎来到女王之血",
            "歡迎來到女王之血",
            "Welcome to Queen's Blood",
            "クイーンズ・ブラッドへようこそ",
        )
        .to_string();

        let local_qbt_engine_cmd = detect_local_qbt_engine();
        let custom_qbi_engine_cmd = engine_p2_cmd
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let p2_engine_backend = if let Some(ref cmd) = custom_qbi_engine_cmd {
            P2EngineBackend::CustomQbi {
                command: cmd.clone(),
            }
        } else {
            P2EngineBackend::BuiltInAi
        };

        Self {
            catalog,
            sprites,
            storage,
            locale,
            screen: ScreenMode::Title,
            prev_screen: ScreenMode::Title,
            gallery_layout: GalleryLayout::SingleDetail,
            gallery_index: default_gallery_index,
            graphics,
            backdrop,
            theme,
            title_cursor: 0,
            hovered_title_locale: false,
            ambient_elapsed_ms: 0,
            hub_category: HubCategory::Story,
            hub_cursors: [1, 0, 0], // Default Story item = World Tour (or Tutorial if 0/5); Arcade = FreeBattle; Workshop = PuzzleWorkshop
            hub_focus_bar: false,
            hub_btn_cursor: 0,
            hovered_hub_tab: None,
            hovered_hub_mode_pill: false,
            hovered_hub_item: None,
            collection_return_screen: ScreenMode::Title,
            honor_return_screen: ScreenMode::Title,
            menu_cursor: 0,
            menu_p1_preset: initial_p1_preset,
            menu_p2_preset: p2_default,
            menu_hotseat_2p: false,
            p2_deck: ActiveDeckRef::Preset(p2_default),
            menu_first_player: FirstPlayerChoice::P1,
            ai_difficulty: BotDifficulty::Normal,
            p2_engine_backend,
            local_qbt_engine_cmd,
            custom_qbi_engine_cmd,
            qbi_client: None,
            qbi_engine_display_name: None,
            active_match_uses_qbi: false,
            active_deck,
            deck_picker_open: false,
            deck_picker_for_p2: false,
            deck_picker_cursor: 0,
            menu_history_open: false,
            menu_history_cursor: 0,
            hotseat_mulligan_player: Player::P1,
            hotseat_curtain: None,
            hotseat_last_revealed_player: None,
            match_kind: MatchKind::DemoShowcase,
            match_seed: 701,
            game,
            active_replay: Some(demo_replay),
            active_opponent_npc_id: None,
            active_bot_strategy: BotStrategy::Neutral,
            match_archived: false,
            play_state: PlayInputState::SelectCard,
            board_row: 1,
            board_col: 1,
            hand_cursor: 0,
            selected_hand: None,
            presenter: MatchPresenter::new(),
            controls,
            controls_open: false,
            controls_cursor: 0,
            controls_focus_bar: false,
            controls_btn_cursor: 2,
            controls_capture: ControlsCaptureMode::None,
            gamepad_detected_style: GamepadPromptStyle::Xbox,
            gamepad_connected_name: None,
            active_device: ActiveInputDevice::KeyboardMouse,
            pause_menu_open: false,
            pause_menu_cursor: 0,
            pass_confirm_open: false,
            pass_confirm_cursor: 0,
            battle_fx: BattleFxState::new(),
            pack_opening: None,
            pack_ceremony_claimed: false,
            deck_tracker_open: false,
            deck_tracker_scroll: 0,
            match_max_chain: 0,
            last_share_card: None,
            share_card_copied_feedback: false,
            mulligan_cursor: 0,
            mulligan_marks: [false; OPENING_HAND_SIZE],
            mulligan_focus_buttons: false,
            mulligan_btn_cursor: 1,
            show_finished_overlay: false,
            finished_cursor: 0,
            codex_filter: CodexFilter::All,
            codex_synergy: None,
            hovered_codex_synergy: None,
            hovered_codex_btn: None,
            codex_search: String::new(),
            codex_input_mode: CodexInputMode::Normal,
            codex_import_buf: String::new(),
            codex_rename_buf: String::new(),
            codex_focus: CodexFocus::Catalog,
            codex_catalog_cursor: 0,
            codex_deck_cursor: 0,
            codex_slot: initial_codex_slot,
            codex_preset_copy_idx: 0,
            custom_decks,
            last_copied_code: None,
            carnival_view: CarnivalView::Select,
            carnival_filter: CarnivalChapterFilter::All,
            carnival_cursor: 0,
            carnival_select_focus_bar: false,
            carnival_select_btn_cursor: 0,
            carnival_import_mode: false,
            carnival_import_buf: String::new(),
            carnival_play: None,
            carnival_return_to_workshop: false,
            tutorial_view: TutorialView::Select,
            tutorial_select_cursor: 0,
            tutorial_select_focus_bar: false,
            tutorial_select_btn_cursor: 0,
            tutorial_play: None,
            career_mode,
            career_progress,
            last_match_rewards: None,
            last_carnival_rewards: None,
            tournament_session,
            tournament_cursor: 0,
            tournament_focus_bar: false,
            tournament_btn_cursor: 0,
            gold_saucer_tab: GoldSaucerTab::Challenges,
            gold_saucer_cursor: 0,
            gold_saucer_focus_bar: false,
            gold_saucer_btn_cursor: 0,
            survival_session,
            cell_aspect: DEFAULT_CELL_ASPECT,
            tour_view: TourViewMode::WorldMap,
            tour_map_node_idx: 0,
            tour_map_projection: map_projection,
            tour_map_btn_cursor: 0,
            tour_map_zoom: 1.0,
            tour_map_pan_lon: 0.0,
            tour_map_pan_lat: 0.0,
            tour_map_manual_cam: false,
            tour_map_drag_anchor: None,
            tour_globe_lon: init_globe_lon,
            tour_globe_lat: init_globe_lat,
            tour_globe_target_lon: init_globe_lon,
            tour_globe_target_lat: init_globe_lat,
            tour_map_last_click_node: None,
            tour_region_idx: 0,
            tour_cursor: 0,
            tour_focus_bar: false,
            tour_btn_cursor: 0,
            replay_session: None,
            honor_btn_cursor: 0,
            honor_reset_confirm_open: false,
            honor_reset_confirm_cursor: 0,
            daily_selected_date: today_yyyymmdd(),
            daily_use_shared_deck: true,
            daily_focus_bar: false,
            daily_btn_cursor: 0,
            expedition: Default::default(),
            draft_session,
            draft_choice_cursor: 0,
            draft_focus_bar: false,
            draft_btn_cursor: 0,
            draft_abandon_confirm_open: false,
            draft_abandon_confirm_cursor: 0,
            tabletop_multipv_open: false,
            multipv_search_mode: SearchMode::Heuristic,
            tabletop_multipv_cache: None,
            workshop,
            status_line: init_status,
            should_quit: false,
            hit_map: UiHitMap::default(),
        }
    }

    #[cfg(test)]
    pub fn new_demo() -> Self {
        let mut app = Self::new();
        app.start_demo_showcase();
        app
    }

    pub fn card_def(&self, id: CardId) -> Option<&CardDef> {
        self.catalog.get(id).or_else(|| card_by_id(id))
    }

    pub fn card_name(&self, id: CardId) -> String {
        localized_card_name(self.catalog, id, self.locale)
    }

    pub fn gallery_card_ids(&self) -> Vec<CardId> {
        let ids = self.sprites.loaded_px_ids();
        if ids.is_empty() {
            qbt_core::SAMPLE_CARD_IDS.to_vec()
        } else {
            ids
        }
    }

    pub fn reload_sprites(&mut self) {
        let summary = self.sprites.reload();
        let ids = self.gallery_card_ids();
        if self.gallery_index >= ids.len() {
            self.gallery_index = ids.len().saturating_sub(1);
        }
        self.status_line = match self.locale {
            Locale::ZhCn => {
                let err_note = if summary.disk_errors > 0 {
                    format!("，跳过异常 {} 个", summary.disk_errors)
                } else {
                    String::new()
                };
                format!(
                    "已热重载像素立绘：共 {} 张（内置 {} · 磁盘 {}{}）",
                    summary.total_px_count,
                    summary.embedded_count,
                    summary.disk_loaded_count,
                    err_note
                )
            }
            Locale::ZhTw => {
                let err_note = if summary.disk_errors > 0 {
                    format!("，跳過異常 {} 個", summary.disk_errors)
                } else {
                    String::new()
                };
                format!(
                    "已熱重載像素立繪：共 {} 張（內建 {} · 磁碟 {}{}）",
                    summary.total_px_count,
                    summary.embedded_count,
                    summary.disk_loaded_count,
                    err_note
                )
            }
            Locale::En => format!(
                "Hot-reloaded sprites: {} total ({} embedded, {} disk, {} errors)",
                summary.total_px_count,
                summary.embedded_count,
                summary.disk_loaded_count,
                summary.disk_errors
            ),
            Locale::Ja => format!(
                "スプライト再読込完了：計{}枚（内蔵{}・ディスク{}・エラー{}）",
                summary.total_px_count,
                summary.embedded_count,
                summary.disk_loaded_count,
                summary.disk_errors
            ),
        };
    }

    pub fn toggle_locale(&mut self) {
        self.locale = self.locale.next();
        self.storage.set_locale(self.locale);
        self.status_line = match self.locale {
            Locale::ZhCn => "界面与卡牌描述已切换为：简体中文（已自动保存）".into(),
            Locale::ZhTw => "介面與卡牌描述已切換為：繁體中文（已自動儲存）".into(),
            Locale::En => "Language switched to: English (auto-saved)".into(),
            Locale::Ja => "表示言語を日本語に切り替えました（自動保存）".into(),
        };
    }

    pub fn toggle_graphics(&mut self) {
        self.graphics = self.graphics.toggle();
        self.storage.set_graphics(self.graphics);
        self.status_line = format!(
            "{}{}",
            tr4(
                self.locale,
                "图形模式切换为：",
                "圖形模式切換為：",
                "Graphics mode: ",
                "グラフィック表示：",
            ),
            self.graphics.label_localized(self.locale)
        );
    }

    pub fn toggle_backdrop(&mut self) {
        self.backdrop = self.backdrop.toggle();
        self.storage.set_backdrop(self.backdrop);
        self.status_line = format!(
            "{}{}",
            tr4(
                self.locale,
                "立绘衬底切换为：",
                "立繪襯底切換為：",
                "Backdrop: ",
                "背景マット：",
            ),
            self.backdrop.label_localized(self.locale)
        );
    }

    pub fn toggle_career_mode(&mut self) {
        self.career_mode = !self.career_mode;
        self.storage.set_career_mode(self.career_mode);
        self.status_line = if self.career_mode {
            tr4(
                self.locale,
                "已切换至 ★ 生涯卡池（收集锁 + 区域循序解锁；注：自由对战永远免锁）",
                "已切換至 ★ 生涯卡池（收集鎖 + 區域循序解鎖；註：自由對戰永遠免鎖）",
                "Switched to ★ Career Pool (collection locks & region ladder; Free Battle always unlocked)",
                "★ キャリアプールに切替（収集ロック＆エリア進行制／フリーバトルは常時解放）",
            )
            .into()
        } else {
            tr4(
                self.locale,
                "已切换至 自由卡池（全 166 卡、全 9 区域与全部模式 100% 开放，零锁卡！）",
                "已切換至 自由卡池（全 166 卡、全 9 區域與全部模式 100% 開放，零鎖卡！）",
                "Switched to Free Pool (all 166 cards, 9 regions & all modes 100% unlocked!)",
                "フリープールに切替（全166枚・全9エリア・全モード完全解放！）",
            )
            .into()
        };
    }

    pub fn blood_rank(&self) -> BloodRankInfo {
        blood_rank_info(&self.career_progress)
    }

    pub fn career_collection(&self) -> CareerCollection {
        compute_career_collection(&self.career_progress)
    }

    pub fn career_deck_validation(&self, cards: &[CardId]) -> CareerDeckValidation {
        let col = self.career_collection();
        validate_career_deck(cards, &col)
    }

    pub fn is_deck_usable_in_current_mode(&self, deck_ref: ActiveDeckRef) -> bool {
        let cards = self.deck_cards_for(deck_ref);
        if validate_deck(&cards, self.catalog).is_err() {
            return false;
        }
        if self.career_mode {
            self.career_deck_validation(&cards).ok
        } else {
            true
        }
    }

    /// One-click Career Mode fallback: ensure Slot 1 (or first matching slot) holds the owned
    /// 15-card Career Starter deck and equip it immediately.
    pub fn equip_career_starter_deck(&mut self) {
        let starter = CareerCatalog::embedded().starter_deck().to_vec();
        if starter.is_empty() {
            return;
        }
        // Prefer an existing custom slot that already matches the starter deck; otherwise use Slot 0.
        let target_slot = self
            .custom_decks
            .iter()
            .position(|d| d.cards == starter)
            .unwrap_or(0);
        if self.custom_decks[target_slot].cards != starter {
            self.custom_decks[target_slot].cards = starter.clone();
            self.storage.set_custom_deck_slot(target_slot, starter);
        }
        self.set_active_deck(ActiveDeckRef::Custom(target_slot));
        self.status_line = match self.locale {
            Locale::ZhCn => format!(
                "已一键装备生涯新手基础牌组（槽位 #{}，15/15 全部已拥有）！",
                target_slot + 1
            ),
            Locale::ZhTw => format!(
                "已一鍵裝備生涯新手基礎牌組（槽位 #{}，15/15 全部已擁有）！",
                target_slot + 1
            ),
            Locale::En => format!(
                "Equipped Career Starter Deck (Slot #{}, 15/15 owned)!",
                target_slot + 1
            ),
            Locale::Ja => format!(
                "キャリア初期デッキを装備しました（スロット #{}・15/15 所持済）！",
                target_slot + 1
            ),
        };
    }

    /// Structural 15-card deck validation only (used by Free Battle, which is ALWAYS exempt from
    /// Career card collection locks regardless of `career_mode`).
    pub fn validate_active_deck_structural(&self) -> Result<Vec<CardId>, String> {
        let deck = self.active_deck_cards();
        if let Err(err) = validate_deck(&deck, self.catalog) {
            return Err(match self.locale {
                Locale::ZhCn => format!(
                    "当前出战牌组「{}」未满 15 张合法卡（按 [D] 切换或 [E] 编辑）：{err}",
                    self.active_deck_label()
                ),
                Locale::ZhTw => format!(
                    "目前出戰牌組「{}」未滿 15 張合法卡（按 [D] 切換或 [E] 編輯）：{err}",
                    self.active_deck_label()
                ),
                Locale::En => format!(
                    "Active deck \"{}\" is incomplete ([D] switch or [E] edit): {err}",
                    self.active_deck_label()
                ),
                Locale::Ja => format!(
                    "使用デッキ「{}」が15枚未完成です（[D]変更 / [E]編集）：{err}",
                    self.active_deck_label()
                ),
            });
        }
        Ok(deck)
    }

    pub fn validate_active_deck_for_battle(&self) -> Result<Vec<CardId>, String> {
        let deck = self.validate_active_deck_structural()?;
        if self.career_mode {
            let check = self.career_deck_validation(&deck);
            if !check.ok {
                let sample: Vec<String> = check
                    .locked_cards
                    .iter()
                    .take(3)
                    .map(|lc| {
                        format!(
                            "#{} {}({}/{})",
                            lc.card_id,
                            self.card_name(lc.card_id),
                            lc.owned,
                            lc.needed
                        )
                    })
                    .collect();
                let more = if check.locked_cards.len() > 3 {
                    format!(" +{}", check.locked_cards.len() - 3)
                } else {
                    String::new()
                };
                return Err(match self.locale {
                    Locale::ZhCn => format!(
                        "生涯卡池缺失卡牌：{}{} — 按 [Z] 切新手牌组，或 [D] 换牌组 / [Tab] 切自由卡池",
                        sample.join("、"),
                        more
                    ),
                    Locale::ZhTw => format!(
                        "生涯卡池缺少卡牌：{}{} — 按 [Z] 切新手牌組，或 [D] 換牌組 / [Tab] 切自由卡池",
                        sample.join("、"),
                        more
                    ),
                    Locale::En => format!(
                        "Career Pool missing cards: {}{} — press [Z] Starter Deck, [D] Switch, or [Tab] Free Pool",
                        sample.join(", "),
                        more
                    ),
                    Locale::Ja => format!(
                        "キャリア未所持カード：{}{} — [Z]初期デッキ / [D]変更 / [Tab]フリー切替",
                        sample.join("・"),
                        more
                    ),
                });
            }
        }
        Ok(deck)
    }

    pub fn format_unlock_source(&self, src: &CardUnlockSource) -> String {
        let primary = if src.is_primary_reward { "★" } else { "" };
        match src.kind {
            CareerUnlockKind::Starter => tr4(
                self.locale,
                "新手初始牌组/备牌",
                "新手初始牌組/備牌",
                "Starter Deck / Sideboard",
                "初期デッキ・予備カード",
            )
            .into(),
            CareerUnlockKind::Challenger => {
                let target = src.target_id.as_deref().unwrap_or("");
                if let Some(ch) = ChallengerCatalog::embedded().challenger(target) {
                    let region = crate::screens::tour::tour_region_label(&ch.region, self.locale);
                    match self.locale {
                        Locale::ZhCn => {
                            format!("{primary}击败 {region}·{}", ch.name(self.locale))
                        }
                        Locale::ZhTw => {
                            format!("{primary}擊敗 {region}·{}", ch.name(self.locale))
                        }
                        Locale::En => {
                            format!("{primary}Defeat {} ({region})", ch.name(self.locale))
                        }
                        Locale::Ja => {
                            format!("{primary}{region}・{}に勝利", ch.name(self.locale))
                        }
                    }
                } else {
                    format!("{primary}{target}")
                }
            }
            CareerUnlockKind::Boss => match self.locale {
                Locale::ZhCn => format!("{primary}击败终极Boss·黑红女王"),
                Locale::ZhTw => format!("{primary}擊敗終極Boss·黑紅女王"),
                Locale::En => format!("{primary}Defeat Shadowblood Queen"),
                Locale::Ja => format!("{primary}ボス・シャドウブラッド・クイーン撃破"),
            },
            CareerUnlockKind::Tournament => match self.locale {
                Locale::ZhCn => format!("{primary}第八神罗丸锦标赛夺冠"),
                Locale::ZhTw => format!("{primary}第八神羅丸錦標賽奪冠"),
                Locale::En => format!("{primary}Win Shinra-8 Tournament"),
                Locale::Ja => format!("{primary}第八神羅丸トーナメント優勝"),
            },
            CareerUnlockKind::Carnival => {
                let target = src.target_id.as_deref().unwrap_or("");
                let puz = PuzzleCatalog::embedded();
                let title = puz.title(target, self.locale);
                match self.locale {
                    Locale::ZhCn => format!("{primary}嘉年华残局·{title}"),
                    Locale::ZhTw => format!("{primary}嘉年華殘局·{title}"),
                    Locale::En => format!("{primary}Card Carnival: {title}"),
                    Locale::Ja => format!("{primary}カードカーニバル：{title}"),
                }
            }
            CareerUnlockKind::GoldSaucer => {
                let target = src.target_id.as_deref().unwrap_or("");
                let name = GoldSaucerCatalog::embedded()
                    .challenge(target)
                    .map(|c| c.name(self.locale))
                    .unwrap_or(target);
                match self.locale {
                    Locale::ZhCn => format!("{primary}金碟特殊挑战·{name}"),
                    Locale::ZhTw => format!("{primary}金碟特殊挑戰·{name}"),
                    Locale::En => format!("{primary}Gold Saucer: {name}"),
                    Locale::Ja => format!("{primary}ゴールドソーサー：{name}"),
                }
            }
            CareerUnlockKind::Survival => {
                let target = src.target_id.as_deref().unwrap_or("");
                let name = GoldSaucerCatalog::embedded()
                    .survival(target)
                    .map(|s| s.name(self.locale))
                    .unwrap_or(target);
                match self.locale {
                    Locale::ZhCn => format!("{primary}金碟生存战·{name}"),
                    Locale::ZhTw => format!("{primary}金碟生存戰·{name}"),
                    Locale::En => format!("{primary}Survival: {name}"),
                    Locale::Ja => format!("{primary}サバイバル：{name}"),
                }
            }
        }
    }

    pub fn apply_career_update<F>(&mut self, update: F) -> MatchRewardSummary
    where
        F: FnOnce(&mut CareerProgress),
    {
        let before_rank = self.blood_rank();
        let before_col = self.career_collection();
        update(&mut self.career_progress);
        self.storage
            .save_career_progress(self.career_progress.clone());
        let after_rank = self.blood_rank();
        let after_col = self.career_collection();
        let newly_unlocked = diff_newly_unlocked_cards(&before_col, &after_col);
        let rank_up = after_rank.rank > before_rank.rank;
        MatchRewardSummary {
            newly_unlocked,
            old_rank: Some(before_rank),
            new_rank: Some(after_rank),
            rank_up,
            ..MatchRewardSummary::default()
        }
    }

    pub fn active_survival_bonus_row(&self) -> Option<usize> {
        if matches!(self.match_kind, MatchKind::GoldSaucerSurvival { .. })
            && let Some(ref sess) = self.survival_session
        {
            return sess.round_spec().bonus_draw_row;
        }
        None
    }

    pub fn active_opponent_banter_intro(&self) -> Option<&'static str> {
        let npc_id = self.active_opponent_npc_id.as_deref()?;
        BanterCatalog::embedded().intro(npc_id, self.locale)
    }

    pub fn active_opponent_banter_result(&self, p1_won: bool) -> Option<&'static str> {
        let npc_id = self.active_opponent_npc_id.as_deref()?;
        if p1_won {
            BanterCatalog::embedded().player_win(npc_id, self.locale)
        } else {
            BanterCatalog::embedded().player_loss(npc_id, self.locale)
        }
    }

    pub fn deck_cards_for(&self, deck_ref: ActiveDeckRef) -> Vec<CardId> {
        match deck_ref {
            ActiveDeckRef::Preset(idx) => self
                .catalog
                .presets()
                .get(idx)
                .map(|p| p.cards.clone())
                .unwrap_or_default(),
            ActiveDeckRef::Custom(slot) => self
                .custom_decks
                .get(slot)
                .map(|d| d.cards.clone())
                .unwrap_or_default(),
        }
    }

    pub fn active_deck_cards(&self) -> Vec<CardId> {
        self.deck_cards_for(self.active_deck)
    }

    pub fn deck_is_valid(&self, deck_ref: ActiveDeckRef) -> bool {
        validate_deck(&self.deck_cards_for(deck_ref), self.catalog).is_ok()
    }

    pub fn active_deck_is_valid(&self) -> bool {
        self.deck_is_valid(self.active_deck)
    }

    pub fn deck_label_for(&self, deck_ref: ActiveDeckRef, locale: Locale) -> String {
        match deck_ref {
            ActiveDeckRef::Preset(idx) => {
                if let Some(p) = self.catalog.presets().get(idx) {
                    match locale {
                        Locale::ZhCn => format!("预设·{}", p.name),
                        Locale::ZhTw => format!("預設·{}", p.name),
                        Locale::En => format!("Preset: {}", p.id),
                        Locale::Ja => format!("公式：{}", p.id),
                    }
                } else {
                    tr4(
                        locale,
                        "预设·经典基础",
                        "預設·經典基礎",
                        "Preset: starter",
                        "公式：starter",
                    )
                    .into()
                }
            }
            ActiveDeckRef::Custom(slot) => {
                let name = self
                    .custom_decks
                    .get(slot)
                    .map(|d| d.name.as_str())
                    .unwrap_or("自建牌组");
                match locale {
                    Locale::ZhCn => format!("自建#{}「{name}」", slot + 1),
                    Locale::ZhTw => format!("自建#{}「{name}」", slot + 1),
                    Locale::En => format!("Custom #{} \"{name}\"", slot + 1),
                    Locale::Ja => format!("自作#{}「{name}」", slot + 1),
                }
            }
        }
    }

    pub fn active_deck_label(&self) -> String {
        self.deck_label_for(self.active_deck, self.locale)
    }

    pub fn set_active_deck(&mut self, deck_ref: ActiveDeckRef) {
        let clamped = match deck_ref {
            ActiveDeckRef::Preset(idx) => {
                let p = idx.min(self.catalog.presets().len().saturating_sub(1));
                self.menu_p1_preset = p;
                ActiveDeckRef::Preset(p)
            }
            ActiveDeckRef::Custom(slot) => ActiveDeckRef::Custom(slot.min(CUSTOM_DECK_SLOTS - 1)),
        };
        self.active_deck = clamped;
        self.storage.set_active_deck(clamped);
        let lbl = self.active_deck_label();
        self.status_line = match self.locale {
            Locale::ZhCn => format!("当前出战牌组已切换为：{lbl}"),
            Locale::ZhTw => format!("目前出戰牌組已切換為：{lbl}"),
            Locale::En => format!("Active battle deck switched to: {lbl}"),
            Locale::Ja => format!("使用デッキを切り替えました：{lbl}"),
        };
    }

    pub fn deck_picker_entries(&self) -> Vec<ActiveDeckRef> {
        let mut list = Vec::with_capacity(CUSTOM_DECK_SLOTS + self.catalog.presets().len());
        for slot in 0..CUSTOM_DECK_SLOTS {
            list.push(ActiveDeckRef::Custom(slot));
        }
        for idx in 0..self.catalog.presets().len() {
            list.push(ActiveDeckRef::Preset(idx));
        }
        list
    }

    pub fn cycle_theme_next(&mut self) {
        self.theme = self.theme.next();
        self.storage.set_theme(self.theme);
        self.status_line = match self.locale {
            Locale::ZhCn => format!("终端配色主题已切换为：{}", self.theme.label(self.locale)),
            Locale::ZhTw => format!("終端配色主題已切換為：{}", self.theme.label(self.locale)),
            Locale::En => format!("Color theme switched to: {}", self.theme.label(self.locale)),
            Locale::Ja => format!("カラーテーマを変更：{}", self.theme.label(self.locale)),
        };
    }

    pub fn cycle_theme_prev(&mut self) {
        self.theme = self.theme.prev();
        self.storage.set_theme(self.theme);
        self.status_line = match self.locale {
            Locale::ZhCn => format!("终端配色主题已切换为：{}", self.theme.label(self.locale)),
            Locale::ZhTw => format!("終端配色主題已切換為：{}", self.theme.label(self.locale)),
            Locale::En => format!("Color theme switched to: {}", self.theme.label(self.locale)),
            Locale::Ja => format!("カラーテーマを変更：{}", self.theme.label(self.locale)),
        };
    }

    pub fn is_hotseat(&self) -> bool {
        self.match_kind == MatchKind::Hotseat2P
    }

    pub fn has_any_qbi_engine(&self) -> bool {
        self.local_qbt_engine_cmd.is_some() || self.custom_qbi_engine_cmd.is_some()
    }

    pub fn is_qbi_match(&self) -> bool {
        self.active_match_uses_qbi
            && matches!(
                self.match_kind,
                MatchKind::FullPreset | MatchKind::CustomDeck
            )
    }

    pub fn p2_engine_label(&self) -> String {
        match &self.p2_engine_backend {
            P2EngineBackend::BuiltInAi => {
                tr4(self.locale, "内置 AI", "內建 AI", "Built-in AI", "内蔵 AI").to_string()
            }
            P2EngineBackend::LocalQbtEngine { .. } => {
                if let Some(ref client) = self.qbi_client
                    && self
                        .local_qbt_engine_cmd
                        .as_deref()
                        .is_some_and(|c| c == client.command_line())
                {
                    format!("QBI: {}", client.engine_name())
                } else {
                    tr4(
                        self.locale,
                        "本地 qbt-engine (QBI)",
                        "本機 qbt-engine (QBI)",
                        "Local qbt-engine (QBI)",
                        "ローカル qbt-engine (QBI)",
                    )
                    .to_string()
                }
            }
            P2EngineBackend::CustomQbi { command } => {
                if let Some(ref client) = self.qbi_client
                    && client.command_line() == command
                {
                    format!("QBI: {}", client.engine_name())
                } else if let Some(ref name) = self.qbi_engine_display_name {
                    format!("QBI: {name}")
                } else {
                    match self.locale {
                        Locale::ZhCn => "自定义 QBI Bot".into(),
                        Locale::ZhTw => "自訂 QBI Bot".into(),
                        Locale::En => "Custom QBI Bot".into(),
                        Locale::Ja => "外部 QBI Bot".into(),
                    }
                }
            }
        }
    }

    pub fn disconnect_qbi_client(&mut self) {
        if let Some(mut client) = self.qbi_client.take() {
            client.shutdown();
        }
        self.active_match_uses_qbi = false;
    }

    pub fn cycle_p2_engine_backend(&mut self) {
        let mut choices: Vec<P2EngineBackend> = vec![P2EngineBackend::BuiltInAi];
        if let Some(ref cmd) = self.local_qbt_engine_cmd {
            choices.push(P2EngineBackend::LocalQbtEngine {
                command: cmd.clone(),
            });
        }
        if let Some(ref cmd) = self.custom_qbi_engine_cmd {
            choices.push(P2EngineBackend::CustomQbi {
                command: cmd.clone(),
            });
        }

        if choices.len() <= 1 {
            self.status_line = tr4(
                self.locale,
                "未检测到外部 QBI 引擎：可用 `--engine-p2 \"<命令>\"` 启动挂载自定义 QBI Bot",
                "未偵測到外部 QBI 引擎：可用 `--engine-p2 \"<指令>\"` 啟動掛載自訂 QBI Bot",
                "No external QBI engine found: pass `--engine-p2 \"<cmd>\"` to mount a custom QBI bot",
                "外部 QBI エンジン未検出：`--engine-p2 \"<コマンド>\"` で外部 Bot を接続可能",
            )
            .into();
            return;
        }

        let cur = choices
            .iter()
            .position(|c| c == &self.p2_engine_backend)
            .unwrap_or(0);
        let next = choices[(cur + 1) % choices.len()].clone();
        if next == P2EngineBackend::BuiltInAi {
            self.disconnect_qbi_client();
        }
        self.p2_engine_backend = next;
        let lbl = self.p2_engine_label();
        self.status_line = match self.locale {
            Locale::ZhCn => format!("自由对战 P2 引擎已切换为：{lbl}"),
            Locale::ZhTw => format!("自由對戰 P2 引擎已切換為：{lbl}"),
            Locale::En => format!("Free Battle P2 engine switched to: {lbl}"),
            Locale::Ja => format!("フリー対戦 P2 エンジンを切替：{lbl}"),
        };
    }

    fn ensure_qbi_connected(&mut self) -> Result<String, String> {
        let cmd = match &self.p2_engine_backend {
            P2EngineBackend::BuiltInAi => return Err("BuiltInAi selected".into()),
            P2EngineBackend::LocalQbtEngine { command }
            | P2EngineBackend::CustomQbi { command } => command.clone(),
        };

        if let Some(ref client) = self.qbi_client
            && client.command_line() == cmd
        {
            return Ok(client.engine_name().to_string());
        }

        self.disconnect_qbi_client();
        match QbiBotClient::spawn(&cmd) {
            Ok(client) => {
                let name = client.engine_name().to_string();
                self.qbi_engine_display_name = Some(name.clone());
                self.qbi_client = Some(client);
                Ok(name)
            }
            Err(err) => Err(err.to_string()),
        }
    }

    fn fallback_qbi_to_builtin(&mut self, detail: &str) {
        self.disconnect_qbi_client();
        self.status_line = match self.locale {
            Locale::ZhCn => format!("外部 QBI 引擎异常（{detail}），已自动回退内置 AI"),
            Locale::ZhTw => format!("外部 QBI 引擎異常（{detail}），已自動回退內建 AI"),
            Locale::En => format!("External QBI engine error ({detail}); fell back to built-in AI"),
            Locale::Ja => format!("外部 QBI エンジン異常（{detail}）、内蔵 AI に自動切替"),
        };
    }

    /// The human player whose hand/perspective is currently active on screen.
    /// In AI modes this is always `Player::P1`.
    /// In Hotseat 2P: during Mulligan it tracks `hotseat_mulligan_player`;
    /// during Playing/Finished it tracks `hotseat_last_revealed_player` so opponent cards
    /// NEVER leak during placement animations before the Privacy Curtain is revealed.
    pub fn active_human_player(&self) -> Player {
        if !self.is_hotseat() {
            return Player::P1;
        }
        if self.game.phase == Phase::Mulligan {
            self.hotseat_mulligan_player
        } else {
            self.hotseat_last_revealed_player.unwrap_or(self.game.turn)
        }
    }

    pub fn p2_deck_label(&self) -> String {
        self.deck_label_for(self.p2_deck, self.locale)
    }

    pub fn set_p2_deck(&mut self, deck_ref: ActiveDeckRef) {
        let clamped = match deck_ref {
            ActiveDeckRef::Preset(idx) => {
                let p = idx.min(self.catalog.presets().len().saturating_sub(1));
                self.menu_p2_preset = p;
                ActiveDeckRef::Preset(p)
            }
            ActiveDeckRef::Custom(slot) => ActiveDeckRef::Custom(slot.min(CUSTOM_DECK_SLOTS - 1)),
        };
        self.p2_deck = clamped;
        let lbl = self.p2_deck_label();
        self.status_line = match self.locale {
            Locale::ZhCn => format!("P2 出战牌组已切换为：{lbl}"),
            Locale::ZhTw => format!("P2 出戰牌組已切換為：{lbl}"),
            Locale::En => format!("P2 deck switched to: {lbl}"),
            Locale::Ja => format!("P2 デッキを切り替えました：{lbl}"),
        };
    }

    pub fn cycle_p2_deck(&mut self, dir: i32) {
        let preset_count = self.catalog.presets().len().max(1);
        if !self.menu_hotseat_2p {
            let next = if dir < 0 {
                (self.menu_p2_preset + preset_count - 1) % preset_count
            } else {
                (self.menu_p2_preset + 1) % preset_count
            };
            self.menu_p2_preset = next;
            self.p2_deck = ActiveDeckRef::Preset(next);
            return;
        }
        // In Hotseat 2P, cycle across all valid custom slots + all official presets!
        let mut pool: Vec<ActiveDeckRef> = Vec::new();
        for slot in 0..CUSTOM_DECK_SLOTS {
            let r = ActiveDeckRef::Custom(slot);
            if self.deck_is_valid(r) {
                pool.push(r);
            }
        }
        for idx in 0..preset_count {
            pool.push(ActiveDeckRef::Preset(idx));
        }
        if pool.is_empty() {
            return;
        }
        let cur = pool.iter().position(|&r| r == self.p2_deck).unwrap_or(0);
        let next = if dir < 0 {
            (cur + pool.len() - 1) % pool.len()
        } else {
            (cur + 1) % pool.len()
        };
        self.set_p2_deck(pool[next]);
    }

    pub fn toggle_free_battle_hotseat(&mut self) {
        self.menu_hotseat_2p = !self.menu_hotseat_2p;
        if !self.menu_hotseat_2p {
            self.p2_deck = ActiveDeckRef::Preset(
                self.menu_p2_preset
                    .min(self.catalog.presets().len().saturating_sub(1)),
            );
        }
        self.status_line = if self.menu_hotseat_2p {
            tr4(
                self.locale,
                "自由对战已切换为【本地双人热座 2P】（同屏防偷看切换幕 · P1/P2 均可自由选 8 预设/8 自建 · 永不锁卡）",
                "自由對戰已切換為【本地雙人熱座 2P】（同螢幕防偷看切換幕 · P1/P2 均可自由選 8 預設/8 自建 · 永不鎖卡）",
                "Free Battle mode: [Hotseat 2P] (anti-peek curtain · P1/P2 pick any preset/custom · zero Career lock)",
                "フリー対戦：【ローカル 2P ホットシート】（覗き見防止幕・P1/P2自由選択・ロック無し）",
            )
            .into()
        } else {
            tr4(
                self.locale,
                "自由对战已切换为【单人 vs AI】模式",
                "自由對戰已切換為【單人 vs AI】模式",
                "Free Battle mode: [Solo vs AI]",
                "フリー対戦：【ソロ vs AI】モード",
            )
            .into()
        };
    }

    /// Update connected controller metadata polled from `GamepadManager` and auto-switch
    /// active input modality on plug/unplug transitions (`None -> Some` => Gamepad, `Some -> None` => KeyboardMouse).
    pub fn sync_gamepad_status(&mut self, style: GamepadPromptStyle, name: Option<String>) {
        let was_connected = self.gamepad_connected_name.is_some();
        let is_connected = name.is_some();
        if !was_connected && is_connected {
            self.active_device = ActiveInputDevice::Gamepad;
        } else if was_connected && !is_connected {
            self.active_device = ActiveInputDevice::KeyboardMouse;
        }
        self.gamepad_detected_style = style;
        self.gamepad_connected_name = name;
    }

    /// Resolve dynamic prompt glyphs for the current active input device, controller style,
    /// `swap_confirm_cancel`, live `[K]` keybinds, and UI locale.
    pub fn glyphs(&self) -> PromptGlyphs {
        PromptGlyphs::resolve(
            self.active_device,
            &self.controls,
            self.gamepad_detected_style,
            self.locale,
        )
    }

    pub fn inspected_card_id(&self) -> Option<CardId> {
        match self.screen {
            ScreenMode::Title | ScreenMode::Menu | ScreenMode::Honor => {
                self.active_deck_cards().first().copied()
            }
            ScreenMode::Daily => generate_daily_challenge(self.daily_selected_date)
                .ok()
                .and_then(|spec| spec.shared_deck.first().copied()),
            ScreenMode::Expedition => self
                .storage
                .data
                .active_expedition
                .as_ref()
                .map(|s| s.deck[0]),
            ScreenMode::Draft => self.draft_session.as_ref().and_then(|s| {
                s.current_choices()
                    .get(self.draft_choice_cursor)
                    .copied()
                    .or_else(|| s.drafted_deck().last().copied())
            }),
            ScreenMode::Workshop => self.workshop.draft.board[self.workshop.row][self.workshop.col]
                .card_id
                .or_else(|| {
                    self.workshop
                        .draft
                        .hand(self.workshop.edit_owner)
                        .first()
                        .copied()
                }),
            ScreenMode::Tutorial => {
                let play = self.tutorial_play.as_ref()?;
                let game = play.session.game();
                match play.play_state {
                    PlayInputState::SelectCard => {
                        game.hands[0].get(play.hand_cursor).copied().or_else(|| {
                            game.board[play.board_row][play.board_col]
                                .card
                                .as_ref()
                                .map(|c| c.id)
                        })
                    }
                    PlayInputState::PlaceCard => play
                        .selected_hand
                        .and_then(|h| game.hands[0].get(h).copied())
                        .or_else(|| game.hands[0].get(play.hand_cursor).copied()),
                    PlayInputState::InspectBoard => game.board[play.board_row][play.board_col]
                        .card
                        .as_ref()
                        .map(|c| c.id)
                        .or_else(|| game.hands[0].get(play.hand_cursor).copied()),
                }
            }
            ScreenMode::Gallery => {
                let ids = self.gallery_card_ids();
                ids.get(self.gallery_index).copied()
            }
            ScreenMode::Codex => self.codex_selected_card_id(),
            ScreenMode::Carnival => {
                if let Some(ref play) = self.carnival_play
                    && self.carnival_view == CarnivalView::Play
                {
                    return play
                        .selected_hand
                        .and_then(|i| play.session.game().hands[0].get(i).copied())
                        .or_else(|| {
                            play.session.game().board[play.board_row][play.board_col]
                                .card
                                .as_ref()
                                .map(|c| c.id)
                        });
                }
                let filtered = self.carnival_filtered_indices();
                let &idx =
                    filtered.get(self.carnival_cursor.min(filtered.len().saturating_sub(1)))?;
                PuzzleCatalog::embedded().all()[idx].initial.hands[0]
                    .first()
                    .copied()
            }
            ScreenMode::Tour => {
                let filtered = self.tour_filtered_indices();
                let &idx = filtered.get(self.tour_cursor.min(filtered.len().saturating_sub(1)))?;
                let ch = tour_entry(idx)?;
                if ch.is_boss() {
                    Some(SHADOWBLOOD_QUEEN_CARD_ID)
                } else {
                    ch.tactic_cards()
                        .first()
                        .copied()
                        .or_else(|| ch.reward_card_id())
                }
            }
            ScreenMode::Tournament => {
                let rounds = TournamentCatalog::embedded().rounds();
                rounds
                    .get(self.tournament_cursor.min(rounds.len().saturating_sub(1)))
                    .and_then(|r| r.opponent_deck.last().copied())
            }
            ScreenMode::GoldSaucer => match self.gold_saucer_tab {
                GoldSaucerTab::Challenges => {
                    let list = GoldSaucerCatalog::embedded().challenges();
                    list.get(self.gold_saucer_cursor.min(list.len().saturating_sub(1)))
                        .map(|c| c.reward_card_id)
                }
                GoldSaucerTab::Survival => {
                    let list = GoldSaucerCatalog::embedded().survival_challenges();
                    list.get(self.gold_saucer_cursor.min(list.len().saturating_sub(1)))
                        .map(|s| s.reward_card_id)
                }
            },
            ScreenMode::Replay => {
                let session = self.replay_session.as_ref()?;
                let frame = session.current_frame();
                if let Some(Command::Play { row, col, .. }) = frame.command
                    && let Some(c) = &frame.game.board[row][col].card
                {
                    return Some(c.id);
                }
                frame.game.board[session.board_row][session.board_col]
                    .card
                    .as_ref()
                    .map(|c| c.id)
            }
            ScreenMode::Tabletop => {
                if self.hotseat_curtain.is_some() {
                    return None;
                }
                let actor = self.active_human_player();
                let hand = &self.game.hands[actor.index()];
                if self.game.phase == Phase::Mulligan {
                    return hand.get(self.mulligan_cursor).copied();
                }
                match self.play_state {
                    PlayInputState::SelectCard => hand.get(self.hand_cursor).copied(),
                    PlayInputState::PlaceCard => self
                        .selected_hand
                        .and_then(|h| hand.get(h).copied())
                        .or_else(|| hand.get(self.hand_cursor).copied()),
                    PlayInputState::InspectBoard => self.game.board[self.board_row][self.board_col]
                        .card
                        .as_ref()
                        .map(|c| c.id)
                        .or_else(|| hand.get(self.hand_cursor).copied()),
                }
            }
        }
    }

    /// Process a logical gamepad button (either capturing a new rebind in `[K]` or dispatching `InputAction`).
    pub fn on_gamepad_button(&mut self, btn: GamepadButtonToken) {
        self.active_device = ActiveInputDevice::Gamepad;
        if self.controls_open
            && let ControlsCaptureMode::WaitingInput(act) = self.controls_capture
        {
            self.controls.rebind_gamepad(act, btn);
            self.storage.set_controls(self.controls.clone());
            self.controls_capture = ControlsCaptureMode::None;
            let resolved_style = match self.controls.prompt_style {
                GamepadPromptStyle::Auto => self.gamepad_detected_style,
                explicit => explicit,
            };
            self.status_line = match self.locale {
                Locale::ZhCn => format!(
                    "已重绑手柄按键：{} → [{}]",
                    act.label(self.locale),
                    btn.label(resolved_style)
                ),
                Locale::ZhTw => format!(
                    "已重綁手把按鍵：{} → [{}]",
                    act.label(self.locale),
                    btn.label(resolved_style)
                ),
                Locale::En => format!(
                    "Rebound gamepad {}: [{}]",
                    act.label(self.locale),
                    btn.label(resolved_style)
                ),
                Locale::Ja => format!(
                    "パッド設定変更：{} → [{}]",
                    act.label(self.locale),
                    btn.label(resolved_style)
                ),
            };
            return;
        }
        if let Some(action) = self.controls.resolve_gamepad_button(btn) {
            self.on_action(action);
        }
    }

    /// Unified semantic action dispatcher shared by keyboard, gamepad, and tests.
    pub fn on_action(&mut self, action: InputAction) {
        if self.controls_open {
            self.on_controls_modal_action(action);
            return;
        }
        if self.pause_menu_open {
            self.on_pause_menu_action(action);
            return;
        }
        if self.pass_confirm_open {
            self.on_pass_confirm_action(action);
            return;
        }
        if self.pack_opening.is_some() {
            self.on_pack_opening_action(action);
            return;
        }
        if self.screen == ScreenMode::Tabletop && self.deck_tracker_open {
            self.on_deck_tracker_action(action);
            return;
        }
        if self.deck_picker_open {
            self.on_deck_picker_action(action);
            return;
        }
        if self.honor_reset_confirm_open {
            self.on_honor_reset_confirm_action(action);
            return;
        }
        if self.draft_abandon_confirm_open {
            self.on_draft_abandon_confirm_action(action);
            return;
        }
        if self.expedition_overlay() {
            self.expedition_action(action);
            return;
        }
        if action == InputAction::OpenControls {
            self.open_controls_modal();
            return;
        }
        if action == InputAction::ToggleLocale {
            self.toggle_locale();
            return;
        }

        match self.screen {
            ScreenMode::Title => self.on_title_action(action),
            ScreenMode::Tabletop => self.on_tabletop_action(action),
            ScreenMode::Carnival => {
                if self.carnival_view == CarnivalView::Play {
                    self.on_carnival_play_action(action);
                } else {
                    self.on_carnival_select_action(action);
                }
            }
            ScreenMode::Menu => self.on_menu_action(action),
            ScreenMode::Tour => self.on_tour_action(action),
            ScreenMode::Tournament => self.on_tournament_action(action),
            ScreenMode::GoldSaucer => self.on_gold_saucer_action(action),
            ScreenMode::Codex => self.on_codex_action(action),
            ScreenMode::Replay => self.on_replay_action(action),
            ScreenMode::Gallery => self.on_gallery_action(action),
            ScreenMode::Honor => self.on_honor_action(action),
            ScreenMode::Daily => self.on_daily_action(action),
            ScreenMode::Expedition => self.expedition_action(action),
            ScreenMode::Draft => self.on_draft_action(action),
            ScreenMode::Workshop => match action {
                InputAction::MoveUp => self.on_workshop_key(KeyCode::Up),
                InputAction::MoveDown => self.on_workshop_key(KeyCode::Down),
                InputAction::MoveLeft => self.on_workshop_key(KeyCode::Left),
                InputAction::MoveRight => self.on_workshop_key(KeyCode::Right),
                InputAction::Confirm => self.on_workshop_key(KeyCode::Enter),
                InputAction::Cancel => self.on_workshop_key(KeyCode::Esc),
                InputAction::InspectBoard => self.on_workshop_key(KeyCode::Tab),
                _ => {}
            },
            ScreenMode::Tutorial => self.on_tutorial_action(action),
        }
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        self.active_device = ActiveInputDevice::KeyboardMouse;
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('c') | KeyCode::Char('C') => {
                    self.should_quit = true;
                    return;
                }
                KeyCode::Char('r') | KeyCode::Char('R') => {
                    self.reload_sprites();
                    return;
                }
                _ => {}
            }
        }

        // 1. Controls & Presentation modal takes priority (including rebind capture)
        if self.controls_open {
            self.on_controls_modal_key(key);
            return;
        }

        if self.screen == ScreenMode::Expedition && self.expedition.seed_input.is_some() {
            self.expedition_text(key);
            return;
        }
        // 2. Text input modals route directly before global hotkeys
        if self.screen == ScreenMode::Codex && self.codex_input_mode != CodexInputMode::Normal {
            self.on_codex_text_input_key(key.code);
            return;
        }
        if self.screen == ScreenMode::Carnival && self.carnival_import_mode {
            self.on_carnival_import_input_key(key.code);
            return;
        }
        if self.screen == ScreenMode::Workshop && self.workshop.is_text_input_modal() {
            self.on_workshop_modal_key(key.code);
            return;
        }

        // 3. Match pause confirmation menu & PASS anti-misclick modal
        if self.pause_menu_open {
            self.on_pause_menu_key(key);
            return;
        }
        if self.pass_confirm_open {
            self.on_pass_confirm_key(key);
            return;
        }
        if self.pack_opening.is_some() {
            self.on_pack_opening_key(key);
            return;
        }
        if self.screen == ScreenMode::Tabletop && self.deck_tracker_open {
            self.on_deck_tracker_key(key);
            return;
        }

        // 3b. Unified Active Deck Picker modal (works identically on Menu and World Tour)
        if self.deck_picker_open {
            self.on_deck_picker_key(key);
            return;
        }

        // 3c. Honor Hall two-step Career Reset confirmation modal
        if self.honor_reset_confirm_open {
            self.on_honor_reset_confirm_key(key);
            return;
        }
        // 3d. Mako Draft two-step Abandon Run confirmation modal
        if self.draft_abandon_confirm_open {
            self.on_draft_abandon_confirm_key(key);
            return;
        }

        // 4. Open `[K]` Controls & Presentation modal globally
        if self.controls.is_open_controls_key(key) {
            self.open_controls_modal();
            return;
        }

        if self.expedition_key(key) {
            return;
        }
        // 4b. Tabletop Playing `[D]` toggles Fair Own-Deck Tracker before default WASD `d` = MoveRight
        //     (still respects explicit user custom rebinds via `resolve_custom_rebound_key`).
        if self.screen == ScreenMode::Tabletop
            && self.game.phase == Phase::Playing
            && self.hotseat_curtain.is_none()
            && matches!(key.code, KeyCode::Char('d') | KeyCode::Char('D'))
            && self.controls.resolve_custom_rebound_key(key).is_none()
        {
            self.toggle_deck_tracker();
            return;
        }

        // 5. Active Tabletop / Carnival / Tutorial gameplay & Hotseat Curtain:
        //    route full ControlConfig gameplay bindings before global toggles.
        let in_active_tutorial = self.screen == ScreenMode::Tutorial
            && self.tutorial_view == TutorialView::Play
            && self
                .tutorial_play
                .as_ref()
                .is_some_and(|p| !p.session.is_lesson_complete());
        let in_active_carnival = self.screen == ScreenMode::Carnival
            && self.carnival_view == CarnivalView::Play
            && self.carnival_play.as_ref().is_some_and(|p| {
                p.session.snapshot_with_catalog(self.catalog).phase == Phase::Playing
            });
        let in_active_play = (self.screen == ScreenMode::Tabletop
            && (self.game.phase == Phase::Playing || self.hotseat_curtain.is_some()))
            || in_active_carnival
            || in_active_tutorial;
        if in_active_play
            && let Some(action) = self.controls.resolve_gameplay_key(
                key,
                self.screen == ScreenMode::Tabletop || in_active_tutorial,
            )
        {
            self.on_action(action);
            return;
        }

        // 5b. Result overlays (Finished Tabletop / Finished Carnival / Completed Tutorial):
        //     route overlay ControlConfig bindings (arrows/WASD/Enter/Space/Esc/Backspace + custom rebinds)
        //     before global toggles while keeping legacy single-letter shortcuts (R/V/H/N/E) intact.
        let in_finished_overlay = (self.screen == ScreenMode::Tabletop
            && self.game.phase == Phase::Finished)
            || (self.screen == ScreenMode::Carnival
                && self.carnival_view == CarnivalView::Play
                && !in_active_carnival)
            || (self.screen == ScreenMode::Tutorial
                && self.tutorial_view == TutorialView::Play
                && !in_active_tutorial);
        if in_finished_overlay && let Some(action) = self.controls.resolve_overlay_key(key) {
            self.on_action(action);
            return;
        }

        // 5c. Any explicitly user-customized rebind (away from defaults) works on ALL 24 screens
        //     even if bound to a letter that would otherwise trigger a global/screen hotkey.
        if let Some(action) = self.controls.resolve_custom_rebound_key(key) {
            self.on_action(action);
            return;
        }

        // 6. Global toggles available on every screen
        match key.code {
            KeyCode::Char('q') | KeyCode::Char('Q') => {
                self.should_quit = true;
                return;
            }
            KeyCode::Char('l') | KeyCode::Char('L') => {
                self.toggle_locale();
                return;
            }
            KeyCode::Char('m') | KeyCode::Char('M') => {
                if self.screen == ScreenMode::Tour {
                    self.toggle_tour_view_mode();
                } else {
                    self.toggle_graphics();
                }
                return;
            }
            KeyCode::Char('b') | KeyCode::Char('B') => {
                self.toggle_backdrop();
                return;
            }
            KeyCode::Char('g') | KeyCode::Char('G') => {
                if self.screen == ScreenMode::Gallery {
                    self.screen = self.prev_screen;
                    self.status_line = tr4(
                        self.locale,
                        "已退出样张鉴赏台",
                        "已退出樣張鑑賞台",
                        "Left Pixel Gallery",
                        "ギャラリーを閉じました",
                    )
                    .into();
                } else {
                    self.open_gallery();
                }
                return;
            }
            _ => {}
        }

        // 6b. World Map Shift+Arrow smooth camera rotation/pan without mouse
        if self.screen == ScreenMode::Tour
            && self.tour_view == TourViewMode::WorldMap
            && key.modifiers.contains(KeyModifiers::SHIFT)
        {
            let step = (18.0 / self.tour_map_zoom).clamp(4.0, 20.0);
            match key.code {
                KeyCode::Left => {
                    self.tour_map_nudge_camera(-step, 0.0);
                    return;
                }
                KeyCode::Right => {
                    self.tour_map_nudge_camera(step, 0.0);
                    return;
                }
                KeyCode::Up => {
                    self.tour_map_nudge_camera(0.0, step * 0.7);
                    return;
                }
                KeyCode::Down => {
                    self.tour_map_nudge_camera(0.0, -step * 0.7);
                    return;
                }
                _ => {}
            }
        }

        // 7. Standard non-letter navigation keys (`Up/Down/Left/Right/Enter/Space/Esc/Backspace/Tab`)
        //    route uniformly through `ControlConfig` -> `on_action` on non-text screens
        //    (except Mulligan `Space` which toggles selection on cards, and Workshop `Backspace` which clears tiles).
        let is_mulligan_space = self.screen == ScreenMode::Tabletop
            && self.game.phase == Phase::Mulligan
            && key.code == KeyCode::Char(' ');
        let is_workshop_clear_bksp = self.screen == ScreenMode::Workshop
            && self.workshop.modal == WorkshopModal::None
            && key.code == KeyCode::Backspace;
        if !is_mulligan_space
            && !is_workshop_clear_bksp
            && let Some(action) = self.controls.resolve_screen_nav_key(key)
        {
            self.on_action(action);
            return;
        }

        match self.screen {
            ScreenMode::Title => self.on_title_key(key.code),
            ScreenMode::Menu => self.on_menu_key(key.code),
            ScreenMode::Gallery => self.on_gallery_key(key.code),
            ScreenMode::Codex => self.on_codex_key(key.code),
            ScreenMode::Replay => self.on_replay_key(key.code),
            ScreenMode::Tabletop => self.on_tabletop_key(key),
            ScreenMode::Carnival => self.on_carnival_key(key.code),
            ScreenMode::Tour => self.on_tour_key(key.code),
            ScreenMode::Tournament => self.on_tournament_key(key.code),
            ScreenMode::GoldSaucer => self.on_gold_saucer_key(key.code),
            ScreenMode::Honor => self.on_honor_key(key),
            ScreenMode::Daily => self.on_daily_key(key.code),
            ScreenMode::Expedition => {}
            ScreenMode::Draft => self.on_draft_key(key.code),
            ScreenMode::Workshop => self.on_workshop_key(key.code),
            ScreenMode::Tutorial => self.on_tutorial_key(key.code),
        }
    }
}

/// Auto-snap board cursor to the nearest legal target for `hand_idx` (keeps current cell if already legal).
fn snap_board_cursor_to_legal(
    game: &Game,
    catalog: &CardCatalog,
    player: Player,
    hand_idx: usize,
    cur_row: usize,
    cur_col: usize,
) -> (usize, usize) {
    let legals: Vec<(usize, usize)> = legal_moves_with_catalog(game, player, catalog)
        .into_iter()
        .filter(|m| m.hand_index == hand_idx)
        .map(|m| (m.row, m.col))
        .collect();
    if legals.is_empty() || legals.contains(&(cur_row, cur_col)) {
        return (cur_row, cur_col);
    }
    legals
        .into_iter()
        .min_by_key(|&(r, c)| (r.abs_diff(cur_row) + c.abs_diff(cur_col), r, c))
        .unwrap_or((cur_row, cur_col))
}

/// Fair AI opening mulligan operating strictly on `BotView::own_hand`.
fn choose_ai_mulligan_from_view(view: &BotView, catalog: &CardCatalog) -> Vec<usize> {
    let rank1_count = view
        .own_hand
        .iter()
        .filter(|&&id| {
            catalog
                .get(id)
                .is_some_and(|c| c.placement == Placement::Normal && c.cost == 1)
        })
        .count();

    let mut swap = Vec::new();
    for (idx, &id) in view.own_hand.iter().enumerate() {
        let Some(def) = catalog.get(id) else { continue };
        let expensive = def.placement == Placement::Replace || def.cost >= 3;
        let heavy_without_openers = rank1_count < 2 && def.cost >= 2;
        if expensive || heavy_without_openers {
            swap.push(idx);
        }
    }
    swap.truncate(view.deck_counts[view.player.index()].min(3));
    swap
}
