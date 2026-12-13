// SPDX-License-Identifier: GPL-3.0-only
//! Interactive application state machine for M2:
//! - Full embedded 166-card catalog (`CardCatalog::embedded()`), live bilingual `Locale` (`[L]`)
//! - Fair 3-difficulty AI (`Easy`/`Normal`/`Hard` via `qbt_ai::decide_with_catalog` + `public_seed_from_view`)
//! - Main Menu (8 presets + Custom Deck + AI difficulty + first player + Codex + Demo + Gallery)
//! - 166-card Codex & 15-card Deck Builder (`QBC1-` export/OSC 52 + import + `[T]` parent<->token jump)
//! - Opening Mulligan, 3x5 Tabletop gameplay, Finished Scoreboard, and step-by-step Replay Timeline.

use crate::input::{
    AnimSpeed, ControlConfig, GamepadButtonToken, GamepadPromptStyle, InputAction, KeyToken,
    RebindableAction,
};
use crate::presenter::{MatchPresenter, PresenterCommand, extract_event_groups};
use crate::qbi_client::{QbiBotClient, detect_local_qbt_engine};
use crate::renderer::halfblock::{BackdropMode, GraphicsMode};
use crate::renderer::sprite_loader::SpriteRegistry;
use crate::screens::{
    carnival::{CarnivalChapterFilter, CarnivalPlayState, CarnivalView},
    controls_modal::{CONTROLS_MODAL_ROWS, CONTROLS_MODAL_THEME_ROW},
    daily::{shift_yyyymmdd, today_yyyymmdd},
    tour::{
        TourEntry, tour_entry, tour_find_by_npc_id, tour_tab_count, tour_tab_id, tour_total_entries,
    },
    tutorial::{TutorialPlayState, make_tutorial_play_action},
    workshop::{WorkshopModal, WorkshopPickerTarget, WorkshopState, workshop_filtered_cards},
};
use crate::storage::{
    ActiveDeckRef, CUSTOM_DECK_SLOTS, MAX_DECK_NAME_CHARS, NamedDeck, SaveStore, SavedReplay,
    WORKSHOP_DRAFT_SLOTS,
};
use crate::theme::ThemeId;
use crate::widgets::{cost_label, format_osc52_clipboard, tr, tr4};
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
    DEFAULT_PUZZLE_SOLVER_MAX_STATES, DailyMedal, DraftPhase, DraftSession, DraftStatus, Game,
    GoldSaucerCatalog, Locale, MovePreview, OPENING_HAND_SIZE, Phase, Placement, Player,
    PuzzleCatalog, PuzzleDefinition, PuzzleMove, PuzzleStatus, ROWS, Rarity, Replay,
    ReplayTimeline, RulesVersion, SHADOWBLOOD_QUEEN_CARD_ID, SurvivalMedal, SurvivalSession,
    SurvivalStatus, TUTORIAL_LESSON_COUNT, TimelineFrame, TournamentCatalog, TournamentSession,
    TournamentStatus, TutorialExpectedAction, WorkshopDraft, WorkshopSolveStatus, blood_rank_info,
    card_by_id, compute_career_collection, create_boss_opening_position_with_catalog,
    create_daily_recorded_game_with_catalog, create_game_with_catalog,
    create_gold_saucer_recorded_game_with_catalog, create_position_with_catalog,
    decode_deck_code_with_catalog, decode_puzzle_code_with_catalog,
    derived_tokens_for_card_with_catalog, diff_newly_unlocked_cards, encode_deck_code_with_catalog,
    encode_puzzle_code_with_catalog, evaluate_daily_medal, export_position, format_daily_date,
    generate_daily_challenge, is_boss_unlocked, is_region_unlocked, legal_moves_with_catalog,
    localized_card_name, mulligan, observe_game, parent_cards_for_token_with_catalog,
    pass_with_catalog, play_with_catalog, score_breakdown_with_catalog,
    simulate_move_preview_with_catalog, validate_career_deck, validate_deck,
    verify_puzzle_solvable,
};
use ratatui::layout::{Position, Rect};
use std::collections::HashMap;
#[cfg(not(test))]
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenMode {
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
    Workshop,
    Tutorial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoldSaucerTab {
    Challenges,
    Survival,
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
    Restart,
    Controls,
    ReturnToMenu,
}

impl PauseMenuOption {
    pub const ALL: [PauseMenuOption; 4] = [
        PauseMenuOption::Resume,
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
    PuzzleWorkshop,
    KalmTutorial,
}

impl MenuItem {
    pub const ALL: [MenuItem; 14] = [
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
    pub menu_items: Vec<(MenuItem, Rect)>,
    pub menu_history_rows: Vec<(usize, Rect)>,
    pub menu_btn_start: Option<Rect>,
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
    pub mulligan_btn_confirm: Option<Rect>,
    pub finished_btn_rematch: Option<Rect>,
    pub finished_btn_menu: Option<Rect>,
    pub finished_btn_replay: Option<Rect>,
    pub codex_slot_tabs: Vec<(usize, Rect)>,
    pub codex_catalog_rows: Vec<(CardId, Rect)>,
    pub codex_deck_rows: Vec<(CardId, Rect)>,
    pub codex_filter_tabs: Vec<(CodexFilter, Rect)>,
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
    pub replay_coach_moments: Vec<(usize, Rect)>,
    pub honor_btn_reset: Option<Rect>,
    pub honor_reset_btn_cancel: Option<Rect>,
    pub honor_reset_btn_confirm: Option<Rect>,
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

    // Main lobby navigation, unified deck picker & replay history overlay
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

    // In-game controls & presentation settings + pause confirmation menu
    pub controls: ControlConfig,
    pub controls_open: bool,
    pub controls_cursor: usize,
    pub controls_capture: ControlsCaptureMode,
    pub gamepad_detected_style: GamepadPromptStyle,
    pub gamepad_connected_name: Option<String>,
    pub pause_menu_open: bool,
    pub pause_menu_cursor: usize,

    // Mulligan phase state (5 opening cards)
    pub mulligan_cursor: usize,
    pub mulligan_marks: [bool; OPENING_HAND_SIZE],

    // Finished overlay toggle
    pub show_finished_overlay: bool,

    // Codex & 8-slot Deck Workshop state
    pub codex_filter: CodexFilter,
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
    pub carnival_import_mode: bool,
    pub carnival_import_buf: String,
    pub carnival_play: Option<CarnivalPlayState>,
    pub carnival_return_to_workshop: bool,

    // Kalm Town 5-lesson interactive official tutorial state
    pub tutorial_play: Option<TutorialPlayState>,

    // Career Mode progression & post-match reward banners
    pub career_mode: bool,
    pub career_progress: CareerProgress,
    pub last_match_rewards: Option<MatchRewardSummary>,
    pub last_carnival_rewards: Option<MatchRewardSummary>,

    // Shinra-8 Cruise Tournament (5+1) state
    pub tournament_session: Option<TournamentSession>,
    pub tournament_cursor: usize,

    // Gold Saucer (6 Special Challenges + 3 Multi-Round Survival) state
    pub gold_saucer_tab: GoldSaucerTab,
    pub gold_saucer_cursor: usize,
    pub survival_session: Option<SurvivalSession>,

    // World Tour (33 challengers + Boss) state
    pub tour_region_idx: usize,
    pub tour_cursor: usize,

    // Replay Timeline + AI Coach screen state
    pub replay_session: Option<ReplaySession>,

    // Honor & Stats Hall safe career reset two-step guard
    pub honor_reset_confirm_open: bool,
    pub honor_reset_confirm_cursor: usize,

    // Offline Daily Unified-Seed Challenge state
    pub daily_selected_date: u32,
    pub daily_use_shared_deck: bool,

    // Mako Draft Arena (15-round 3-choice + 5W/2L gauntlet) state
    pub draft_session: Option<DraftSession>,
    pub draft_choice_cursor: usize,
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
        let px_total = sprites.last_summary().total_px_count;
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
        let game = Game::demo_showcase();
        let demo_replay = Replay::v2(&export_position(&game), RulesVersion::TurnDrawV1);
        let init_status = match locale {
            Locale::ZhCn => format!(
                "已加载 166 卡（{px_total} 张 .px 立绘）— [↑/↓]选模式 [Enter]进入 [Tab]生涯↔自由 [D]换牌组 [H]荣誉 [L]语言"
            ),
            Locale::ZhTw => format!(
                "已載入 166 卡（{px_total} 張 .px 立繪）— [↑/↓]選模式 [Enter]進入 [Tab]生涯↔自由 [D]換牌組 [H]榮譽 [L]語言"
            ),
            Locale::En => format!(
                "Loaded 166 cards ({px_total} .px sprites) — [Up/Dn]Mode [Enter]Go [Tab]Career/Free [D]Deck [H]Honor [L]Lang"
            ),
            Locale::Ja => format!(
                "166枚読込済（.px {px_total}枚）— [↑/↓]選択 [Enter]決定 [Tab]キャリア↔フリー [D]デッキ [H]戦績 [L]言語"
            ),
        };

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
            screen: ScreenMode::Menu,
            prev_screen: ScreenMode::Menu,
            gallery_layout: GalleryLayout::SingleDetail,
            gallery_index: default_gallery_index,
            graphics,
            backdrop,
            theme,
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
            controls_capture: ControlsCaptureMode::None,
            gamepad_detected_style: GamepadPromptStyle::Xbox,
            gamepad_connected_name: None,
            pause_menu_open: false,
            pause_menu_cursor: 0,
            mulligan_cursor: 0,
            mulligan_marks: [false; OPENING_HAND_SIZE],
            show_finished_overlay: false,
            codex_filter: CodexFilter::All,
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
            carnival_import_mode: false,
            carnival_import_buf: String::new(),
            carnival_play: None,
            carnival_return_to_workshop: false,
            tutorial_play: None,
            career_mode,
            career_progress,
            last_match_rewards: None,
            last_carnival_rewards: None,
            tournament_session,
            tournament_cursor: 0,
            gold_saucer_tab: GoldSaucerTab::Challenges,
            gold_saucer_cursor: 0,
            survival_session,
            tour_region_idx: 0,
            tour_cursor: 0,
            replay_session: None,
            honor_reset_confirm_open: false,
            honor_reset_confirm_cursor: 0,
            daily_selected_date: today_yyyymmdd(),
            daily_use_shared_deck: true,
            draft_session,
            draft_choice_cursor: 0,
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

    pub fn open_menu(&mut self) {
        self.screen = ScreenMode::Menu;
        self.codex_input_mode = CodexInputMode::Normal;
        self.carnival_import_mode = false;
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.pause_menu_open = false;
        self.honor_reset_confirm_open = false;
        self.presenter.reset();
        self.status_line = tr4(
            self.locale,
            "模式大厅：[↑/↓]选模式 [Enter]进入 [Tab]生涯↔自由 [D]换牌组 [E]编辑 [H]荣誉 [L]语言",
            "模式大廳：[↑/↓]選模式 [Enter]進入 [Tab]生涯↔自由 [D]換牌組 [E]編輯 [H]榮譽 [L]語言",
            "Mode Lobby: [Up/Dn]Mode [Enter]Go [Tab]Career/Free [D]Deck [E]Edit [H]Honor [L]Lang",
            "ロビー：[↑/↓]選択 [Enter]決定 [Tab]キャリア↔フリー [D]デッキ [E]編集 [H]戦績 [L]言語",
        )
        .into();
    }

    pub fn open_honor(&mut self) {
        if self.screen != ScreenMode::Honor {
            self.prev_screen = self.screen;
        }
        self.screen = ScreenMode::Honor;
        self.honor_reset_confirm_open = false;
        self.honor_reset_confirm_cursor = 0;
        self.status_line = tr4(
            self.locale,
            "荣誉战绩室：[Shift+R]安全重置生涯进度 [L/M/B]偏好切换并自动保存 [Esc]返回大厅",
            "榮譽戰績室：[Shift+R]安全重置生涯進度 [L/M/B]偏好切換並自動儲存 [Esc]返回大廳",
            "Honor & Stats Hall: [Shift+R]Safe Reset Career [L/M/B]Auto-Saved Prefs [Esc]Lobby",
            "戦績・栄誉室：[Shift+R]キャリア安全初期化 [L/M/B]自動保存設定 [Esc]ロビーへ戻る",
        )
        .into();
    }

    pub fn open_honor_reset_confirm(&mut self) {
        self.honor_reset_confirm_open = true;
        // Always default focus to Cancel (0) so accidental Enter never wipes career data.
        self.honor_reset_confirm_cursor = 0;
        self.status_line = tr4(
            self.locale,
            "二次确认：请显式选择「确认重置生涯」或按 [Esc/N] 取消",
            "二次確認：請明確選擇「確認重置生涯」或按 [Esc/N] 取消",
            "Two-step guard: explicitly select Confirm Reset or press [Esc/N] to cancel",
            "最終確認：「リセット実行」を選ぶか [Esc/N] でキャンセルしてください",
        )
        .into();
    }

    pub fn confirm_reset_career_progress(&mut self) {
        self.storage.reset_career_progress();
        self.career_progress = CareerProgress::default();
        self.tournament_session = None;
        self.survival_session = None;
        self.last_match_rewards = None;
        self.last_carnival_rewards = None;
        self.honor_reset_confirm_open = false;
        self.honor_reset_confirm_cursor = 0;
        self.status_line = tr4(
            self.locale,
            "已重置生涯进度与断点存档（已严格保留 8 套自建牌组、历史回放与操控/显示设置）",
            "已重置生涯進度與斷點存檔（已嚴格保留 8 套自建牌組、歷史回放與操控/顯示設定）",
            "Career progress & active runs reset (8 custom decks, replays & controls/prefs preserved)",
            "キャリア進捗と中断データを初期化しました（自作デッキ8枠・リプレイ・設定は保持）",
        )
        .into();
    }

    pub fn current_menu_item(&self) -> MenuItem {
        MenuItem::ALL
            .get(self.menu_cursor.min(MenuItem::ALL.len() - 1))
            .copied()
            .unwrap_or(MenuItem::WorldTour)
    }

    pub fn activate_menu_item(&mut self, item: MenuItem) {
        match item {
            MenuItem::WorldTour => self.open_tour(),
            MenuItem::Tournament => self.open_tournament(),
            MenuItem::GoldSaucer => self.open_gold_saucer(),
            MenuItem::CardCarnival => self.open_carnival(),
            MenuItem::FreeBattle => self.start_active_deck_match(true),
            MenuItem::DeckCodex => self.open_codex(),
            MenuItem::ReplayHistory => self.open_menu_history(),
            MenuItem::PixelGallery => self.open_gallery(),
            MenuItem::Honor => self.open_honor(),
            MenuItem::Controls => self.open_controls_modal(),
            MenuItem::DailyChallenge => self.open_daily(),
            MenuItem::MakoDraft => self.open_draft(),
            MenuItem::PuzzleWorkshop => self.open_workshop(),
            MenuItem::KalmTutorial => self.open_tutorial(),
        }
    }

    /// Open the Kalm Town 5-lesson interactive official tutorial, starting at the first uncompleted
    /// lesson (or Lesson 1 if all 5 are already cleared).
    pub fn open_tutorial(&mut self) {
        let first_uncompleted = (0..TUTORIAL_LESSON_COUNT)
            .find(|&idx| !self.storage.is_tutorial_lesson_completed(idx))
            .unwrap_or(0);
        self.open_tutorial_lesson(first_uncompleted);
    }

    pub fn open_tutorial_lesson(&mut self, lesson_index: usize) {
        let idx = lesson_index.min(TUTORIAL_LESSON_COUNT - 1);
        let play = TutorialPlayState::new(idx, self.catalog);
        let status = if let Some(step) = play.session.current_step() {
            step.instruction(self.locale).to_string()
        } else {
            play.session.lesson().title(self.locale).to_string()
        };
        self.tutorial_play = Some(play);
        self.screen = ScreenMode::Tutorial;
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.pause_menu_open = false;
        self.status_line = status;
    }

    pub fn tutorial_retry_lesson(&mut self) {
        if let Some(ref mut play) = self.tutorial_play {
            play.session.retry_lesson_with_catalog(self.catalog);
            play.last_hint = None;
            play.last_outcome = None;
            play.sync_cursor_to_step();
            self.status_line = if let Some(step) = play.session.current_step() {
                step.instruction(self.locale).to_string()
            } else {
                tr4(
                    self.locale,
                    "已重开本课教学",
                    "已重開本課教學",
                    "Restarted current tutorial lesson",
                    "現在のレッスンをやり直しました",
                )
                .into()
            };
        }
    }

    pub fn tutorial_lock_hand_slot(&mut self, idx: usize) {
        let Some(ref mut play) = self.tutorial_play else {
            return;
        };
        if play.session.is_lesson_complete() {
            return;
        }
        let hand_len = play.session.game().hands[0].len();
        if idx >= hand_len {
            return;
        }
        play.hand_cursor = idx;
        play.selected_hand = Some(idx);
        play.play_state = PlayInputState::PlaceCard;
        play.last_hint = None;

        // If this card matches the guided step, gently focus the highlighted target cell;
        // otherwise snap to nearest legal cell just like Tabletop.
        let target_snap = play
            .session
            .current_step()
            .filter(|s| s.highlight_hand_index == Some(idx))
            .and_then(|s| s.highlight_cell);
        if let Some((r, c)) = target_snap {
            play.board_row = r;
            play.board_col = c;
        } else {
            let (sr, sc) = snap_board_cursor_to_legal(
                play.session.game(),
                self.catalog,
                Player::P1,
                idx,
                play.board_row,
                play.board_col,
            );
            play.board_row = sr;
            play.board_col = sc;
        }
        if let Some(&cid) = play.session.game().hands[0].get(idx) {
            let cname = self.card_name(cid);
            self.status_line = match self.locale {
                Locale::ZhCn => format!(
                    "[落子态] 已选 [{0}] {cname} — 方向键移至 ★目标格按 Enter 落牌，Esc 退回选牌",
                    idx + 1
                ),
                Locale::ZhTw => format!(
                    "[落子態] 已選 [{0}] {cname} — 方向鍵移至 ★目標格按 Enter 落牌，Esc 退回選牌",
                    idx + 1
                ),
                Locale::En => format!(
                    "[PlaceCard] Selected [{0}] {cname} — Aim ★HERE & press Enter, Esc to unlock",
                    idx + 1
                ),
                Locale::Ja => format!(
                    "[配置中] [{0}] {cname} 選択 — ★目標マスで Enter、Esc で手札へ戻る",
                    idx + 1
                ),
            };
        }
    }

    pub fn tutorial_submit_action(&mut self, action: TutorialExpectedAction) {
        let Some(ref mut play) = self.tutorial_play else {
            return;
        };
        match play
            .session
            .submit_action_with_catalog(action, self.catalog)
        {
            Ok(outcome) => {
                play.last_hint = None;
                play.last_outcome = Some(outcome.clone());
                play.sync_cursor_to_step();

                let lesson_idx = outcome.lesson_index;
                if outcome.lesson_completed {
                    self.storage.mark_tutorial_lesson_completed(lesson_idx);
                    self.status_line = if self.storage.is_tutorial_all_completed()
                        && lesson_idx + 1 >= TUTORIAL_LESSON_COUNT
                    {
                        tr4(
                            self.locale,
                            "★ 卡姆新手教学 5/5 全部毕业！按 [Enter] 前往世界巡回·挑战宁宁，[Esc] 回大厅",
                            "★ 卡姆新手教學 5/5 全部畢業！按 [Enter] 前往世界巡迴·挑戰寧寧，[Esc] 回大廳",
                            "★ Kalm Tutorial 5/5 Graduated! Press [Enter] to challenge Nene in World Tour, [Esc] Lobby",
                            "★ カーム公式チュートリアル 5/5 完了！[Enter]で初戦・ネネへ、[Esc]でロビー",
                        )
                        .into()
                    } else {
                        match self.locale {
                            Locale::ZhCn => format!(
                                "★ 第 {}/{} 课通关！{} — [Enter]下一课 [R]重练 [Esc]大厅",
                                lesson_idx + 1,
                                TUTORIAL_LESSON_COUNT,
                                outcome.takeaway(self.locale)
                            ),
                            Locale::ZhTw => format!(
                                "★ 第 {}/{} 課通關！{} — [Enter]下一課 [R]重練 [Esc]大廳",
                                lesson_idx + 1,
                                TUTORIAL_LESSON_COUNT,
                                outcome.takeaway(self.locale)
                            ),
                            Locale::En => format!(
                                "★ Lesson {}/{} cleared! {} — [Enter]Next [R]Retry [Esc]Lobby",
                                lesson_idx + 1,
                                TUTORIAL_LESSON_COUNT,
                                outcome.takeaway(self.locale)
                            ),
                            Locale::Ja => format!(
                                "★ レッスン {}/{} クリア！{} — [Enter]次へ [R]再挑戦 [Esc]ロビー",
                                lesson_idx + 1,
                                TUTORIAL_LESSON_COUNT,
                                outcome.takeaway(self.locale)
                            ),
                        }
                    };
                } else {
                    self.status_line = format!("✓ {}", outcome.takeaway(self.locale));
                }
            }
            Err(hint) => {
                let msg = hint.message(self.locale).to_string();
                play.last_hint = Some(hint);
                self.status_line = format!(
                    "{}{msg}",
                    tr4(
                        self.locale,
                        "★ 引导提示：",
                        "★ 引導提示：",
                        "★ Hint: ",
                        "★ ヒント："
                    )
                );
            }
        }
    }

    pub fn tutorial_advance_or_challenge_nene(&mut self) {
        let Some(lesson_idx) = self
            .tutorial_play
            .as_ref()
            .map(|p| p.session.lesson_index())
        else {
            return;
        };
        if lesson_idx + 1 < TUTORIAL_LESSON_COUNT {
            self.open_tutorial_lesson(lesson_idx + 1);
            return;
        }
        // Graduated Lesson 5 -> jump straight to World Tour Kalm opener vs Nene!
        self.tour_region_idx = 0; // Kalm region tab
        if let Some(pos) = self
            .tour_filtered_indices()
            .iter()
            .position(|&i| tour_entry(i).is_some_and(|e| e.npc_id() == "nene"))
        {
            self.tour_cursor = pos;
        }
        if self.validate_active_deck_for_battle().is_ok() {
            self.start_tour_match("nene", true);
        } else {
            self.open_tour();
            self.tour_region_idx = 0;
            if let Some(pos) = self
                .tour_filtered_indices()
                .iter()
                .position(|&i| tour_entry(i).is_some_and(|e| e.npc_id() == "nene"))
            {
                self.tour_cursor = pos;
            }
        }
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
                Locale::ZhCn => format!("{primary}击败终极Boss·血之女王"),
                Locale::ZhTw => format!("{primary}擊敗終極Boss·血之女王"),
                Locale::En => format!("{primary}Defeat Shadowblood Queen"),
                Locale::Ja => format!("{primary}ボス・シャドウブラッド・クイーン撃破"),
            },
            CareerUnlockKind::Tournament => match self.locale {
                Locale::ZhCn => format!("{primary}第八神罗号锦标赛夺冠"),
                Locale::ZhTw => format!("{primary}第八神羅號錦標賽奪冠"),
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

    fn exec_mulligan_player(&mut self, player: Player, indices: &[usize]) -> Result<(), String> {
        self.tabletop_multipv_cache = None;
        if matches!(self.match_kind, MatchKind::Tournament { .. })
            && let Some(sess) = self.tournament_session.as_mut()
        {
            sess.mulligan_player(player, indices)
                .map_err(|e| e.to_string())?;
            self.game = sess.game().clone();
            self.active_replay = Some(sess.recorded_game().export_replay());
            let saved = sess.to_saved();
            self.storage.set_active_tournament(Some(saved));
            return Ok(());
        }
        if matches!(self.match_kind, MatchKind::MakoDraft { .. })
            && let Some(sess) = self.draft_session.as_mut()
        {
            sess.mulligan_player(player, indices)
                .map_err(|e| e.to_string())?;
            if let Some(g) = sess.game() {
                self.game = g.clone();
            }
            if let Some(rec) = sess.recorded_game() {
                self.active_replay = Some(rec.export_replay());
            }
            let saved = sess.clone();
            self.storage.set_active_draft(Some(saved));
            return Ok(());
        }
        mulligan(&mut self.game, player, indices).map_err(|e| e.to_string())?;
        if let Some(rep) = self.active_replay.as_mut() {
            rep.commands.push(Command::Mulligan {
                player,
                indices: indices.to_vec(),
            });
        }
        Ok(())
    }

    fn exec_play_move(
        &mut self,
        player: Player,
        hand_index: usize,
        row: usize,
        col: usize,
    ) -> Result<(), String> {
        self.tabletop_multipv_cache = None;
        if matches!(self.match_kind, MatchKind::Tournament { .. })
            && let Some(sess) = self.tournament_session.as_mut()
        {
            sess.play_with_catalog(hand_index, row, col, self.catalog)
                .map_err(|e| e.to_string())?;
            self.game = sess.game().clone();
            self.active_replay = Some(sess.recorded_game().export_replay());
            let saved = sess.to_saved();
            self.storage.set_active_tournament(Some(saved));
            return Ok(());
        }
        if matches!(self.match_kind, MatchKind::GoldSaucerSurvival { .. })
            && let Some(sess) = self.survival_session.as_mut()
        {
            sess.play_with_catalog(hand_index, row, col, self.catalog)
                .map_err(|e| e.to_string())?;
            self.game = sess.game().clone();
            self.active_replay = Some(sess.recorded_game().export_replay());
            let saved = sess.to_saved();
            self.storage.set_active_survival(Some(saved));
            return Ok(());
        }
        if matches!(self.match_kind, MatchKind::MakoDraft { .. })
            && let Some(sess) = self.draft_session.as_mut()
        {
            sess.play_with_catalog(hand_index, row, col, self.catalog)
                .map_err(|e| e.to_string())?;
            if let Some(g) = sess.game() {
                self.game = g.clone();
            }
            if let Some(rec) = sess.recorded_game() {
                self.active_replay = Some(rec.export_replay());
            }
            let saved = sess.clone();
            self.storage.set_active_draft(Some(saved));
            return Ok(());
        }
        play_with_catalog(&mut self.game, player, hand_index, row, col, self.catalog)
            .map_err(|e| e.to_string())?;
        if let Some(rep) = self.active_replay.as_mut() {
            rep.commands.push(Command::Play {
                player,
                hand_index,
                row,
                col,
            });
        }
        Ok(())
    }

    fn exec_pass_move(&mut self, player: Player) -> Result<(), String> {
        self.tabletop_multipv_cache = None;
        if matches!(self.match_kind, MatchKind::Tournament { .. })
            && let Some(sess) = self.tournament_session.as_mut()
        {
            sess.pass_with_catalog(self.catalog)
                .map_err(|e| e.to_string())?;
            self.game = sess.game().clone();
            self.active_replay = Some(sess.recorded_game().export_replay());
            let saved = sess.to_saved();
            self.storage.set_active_tournament(Some(saved));
            return Ok(());
        }
        if matches!(self.match_kind, MatchKind::GoldSaucerSurvival { .. })
            && let Some(sess) = self.survival_session.as_mut()
        {
            sess.pass_with_catalog(self.catalog)
                .map_err(|e| e.to_string())?;
            self.game = sess.game().clone();
            self.active_replay = Some(sess.recorded_game().export_replay());
            let saved = sess.to_saved();
            self.storage.set_active_survival(Some(saved));
            return Ok(());
        }
        if matches!(self.match_kind, MatchKind::MakoDraft { .. })
            && let Some(sess) = self.draft_session.as_mut()
        {
            sess.pass_with_catalog(self.catalog)
                .map_err(|e| e.to_string())?;
            if let Some(g) = sess.game() {
                self.game = g.clone();
            }
            if let Some(rec) = sess.recorded_game() {
                self.active_replay = Some(rec.export_replay());
            }
            let saved = sess.clone();
            self.storage.set_active_draft(Some(saved));
            return Ok(());
        }
        pass_with_catalog(&mut self.game, player, self.catalog).map_err(|e| e.to_string())?;
        if let Some(rep) = self.active_replay.as_mut() {
            rep.commands.push(Command::Pass { player });
        }
        Ok(())
    }

    pub fn current_codex_slot(&self) -> &NamedDeck {
        let idx = self
            .codex_slot
            .min(self.custom_decks.len().saturating_sub(1));
        &self.custom_decks[idx]
    }

    pub fn current_codex_deck(&self) -> &[CardId] {
        &self.current_codex_slot().cards
    }

    pub fn current_codex_deck_name(&self) -> &str {
        &self.current_codex_slot().name
    }

    pub fn select_codex_slot(&mut self, slot: usize) {
        let clamped = slot.min(CUSTOM_DECK_SLOTS - 1);
        self.codex_slot = clamped;
        self.codex_deck_cursor = 0;
        self.clamp_codex_cursors();
        let name = self.custom_decks[clamped].name.clone();
        let len = self.custom_decks[clamped].cards.len();
        self.status_line = match self.locale {
            Locale::ZhCn => format!(
                "已切换至自建槽位 {}「{name}」({len}/{DECK_SIZE} 张) — [Tab]切卡池 [N]改名 [P]复制预设 [U]出战 [S]开战",
                clamped + 1
            ),
            Locale::ZhTw => format!(
                "已切換至自建槽位 {}「{name}」({len}/{DECK_SIZE} 張) — [Tab]切卡池 [N]改名 [P]複製預設 [U]出戰 [S]開戰",
                clamped + 1
            ),
            Locale::En => format!(
                "Editing Custom Slot {} \"{name}\" ({len}/{DECK_SIZE}) — [Tab]Pool [N]Rename [P]Preset [U]Equip [S]Play",
                clamped + 1
            ),
            Locale::Ja => format!(
                "自作枠 {}「{name}」({len}/{DECK_SIZE}枚) — [Tab]プール切替 [N]改名 [P]プリセット [U]装備 [S]対戦",
                clamped + 1
            ),
        };
    }

    pub fn start_codex_rename(&mut self) {
        self.codex_rename_buf = self.current_codex_deck_name().to_string();
        self.codex_input_mode = CodexInputMode::RenameDeck;
        self.status_line = tr4(
            self.locale,
            "重命名当前自建槽位：输入新名称后按 [Enter] 保存，[Esc] 取消",
            "重新命名目前自建槽位：輸入新名稱後按 [Enter] 儲存，[Esc] 取消",
            "Rename custom deck slot: type name and press [Enter] to save, [Esc] cancel",
            "デッキ枠の名前を変更：入力後 [Enter] で保存、[Esc] でキャンセル",
        )
        .into();
    }

    pub fn commit_codex_rename(&mut self) {
        let slot = self.codex_slot.min(CUSTOM_DECK_SLOTS - 1);
        let trimmed: String = self
            .codex_rename_buf
            .trim()
            .chars()
            .take(MAX_DECK_NAME_CHARS)
            .collect();
        let final_name = if trimmed.is_empty() {
            format!("自建牌组 {}", slot + 1)
        } else {
            trimmed
        };
        self.custom_decks[slot].name = final_name.clone();
        self.storage
            .rename_custom_deck_slot(slot, final_name.clone());
        self.codex_rename_buf.clear();
        self.codex_input_mode = CodexInputMode::Normal;
        self.status_line = match self.locale {
            Locale::ZhCn => format!("槽位 {} 已重命名为「{final_name}」", slot + 1),
            Locale::ZhTw => format!("槽位 {} 已重新命名為「{final_name}」", slot + 1),
            Locale::En => format!("Slot {} renamed to \"{final_name}\"", slot + 1),
            Locale::Ja => format!("枠 {} の名前を「{final_name}」に変更しました", slot + 1),
        };
    }

    pub fn codex_copy_next_preset(&mut self) {
        let presets = self.catalog.presets();
        if presets.is_empty() {
            return;
        }
        let p_idx = self.codex_preset_copy_idx % presets.len();
        self.codex_preset_copy_idx = (p_idx + 1) % presets.len();
        let preset_cards = presets[p_idx].cards.clone();
        let preset_name_zh = presets[p_idx].name.clone();
        let preset_id = presets[p_idx].id.clone();

        let slot = self.codex_slot.min(CUSTOM_DECK_SLOTS - 1);
        self.custom_decks[slot].cards = preset_cards.clone();
        self.storage.set_custom_deck_slot(slot, preset_cards);
        self.clamp_codex_cursors();
        self.status_line = match self.locale {
            Locale::ZhCn => format!(
                "已将官方预设「{preset_name_zh}」复制到槽位 {}「{}」",
                slot + 1,
                self.custom_decks[slot].name
            ),
            Locale::ZhTw => format!(
                "已將官方預設「{preset_name_zh}」複製到槽位 {}「{}」",
                slot + 1,
                self.custom_decks[slot].name
            ),
            Locale::En => format!(
                "Copied official preset \"{preset_id}\" into Slot {} \"{}\"",
                slot + 1,
                self.custom_decks[slot].name
            ),
            Locale::Ja => format!(
                "公式プリセット「{preset_id}」を枠 {}「{}」にコピーしました",
                slot + 1,
                self.custom_decks[slot].name
            ),
        };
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

    pub fn open_deck_picker(&mut self) {
        self.menu_history_open = false;
        self.deck_picker_for_p2 = false;
        self.deck_picker_open = true;
        let entries = self.deck_picker_entries();
        self.deck_picker_cursor = entries
            .iter()
            .position(|&e| e == self.active_deck)
            .unwrap_or(0);
        self.status_line = tr(
            self.locale,
            "选择出战牌组（8 自建槽位 + 8 官方预设）：[↑/↓]选择 [Enter]确认 [E]编辑自建 [Esc]取消",
            "Pick Battle Deck (8 Custom + 8 Presets): [Up/Dn]Select [Enter]Equip [E]Edit [Esc]Close",
        )
        .into();
    }

    pub fn open_p2_deck_picker(&mut self) {
        self.menu_history_open = false;
        self.deck_picker_for_p2 = true;
        self.deck_picker_open = true;
        let entries = self.deck_picker_entries();
        self.deck_picker_cursor = entries.iter().position(|&e| e == self.p2_deck).unwrap_or(0);
        self.status_line = tr4(
            self.locale,
            "选择 P2 出战牌组（8 自建槽位 + 8 官方预设，免生涯锁）：[↑/↓]选择 [Enter]确认 [Esc]取消",
            "選擇 P2 出戰牌組（8 自建槽位 + 8 官方預設，免生涯鎖）：[↑/↓]選擇 [Enter]確認 [Esc]取消",
            "Pick P2 Battle Deck (8 Custom + 8 Presets, Career-exempt): [Up/Dn]Select [Enter]Equip [Esc]Close",
            "P2 使用デッキ選択（自作8枠+公式8組・ロック無し）：[↑/↓]選択 [Enter]決定 [Esc]閉じる",
        )
        .into();
    }

    pub fn reveal_hotseat_curtain(&mut self) {
        let Some(curtain) = self.hotseat_curtain.take() else {
            return;
        };
        let next_p = curtain.next_player;
        self.hotseat_last_revealed_player = Some(next_p);
        match curtain.reason {
            HotseatCurtainReason::OpeningMulligan => {
                self.hotseat_mulligan_player = next_p;
                self.mulligan_cursor = 0;
                self.mulligan_marks = [false; OPENING_HAND_SIZE];
                self.update_mulligan_status();
            }
            HotseatCurtainReason::TurnHandoff => {
                self.play_state = PlayInputState::SelectCard;
                self.selected_hand = None;
                let hand_len = self.game.hands[next_p.index()].len();
                if hand_len == 0 {
                    self.hand_cursor = 0;
                } else if self.hand_cursor >= hand_len {
                    self.hand_cursor = hand_len - 1;
                }
                self.board_col = if next_p == Player::P1 { 0 } else { COLS - 1 };
                let p_tag = if next_p == Player::P1 { "P1" } else { "P2" };
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "{p_tag} 回合 [选牌态]：←/→选手牌 · Enter/1-9锁定落子 · Tab/I检视棋盘 · P过牌"
                    ),
                    Locale::ZhTw => format!(
                        "{p_tag} 回合 [選牌態]：←/→選手牌 · Enter/1-9鎖定落子 · Tab/I檢視棋盤 · P過牌"
                    ),
                    Locale::En => format!(
                        "{p_tag} Turn [SelectCard]: Lt/Rt hand · Enter/1-9 lock · Tab/I inspect · P pass"
                    ),
                    Locale::Ja => format!(
                        "{p_tag} ターン [手札選択]：←/→選択・Enter/1-9配置・Tab/I確認・Pパス"
                    ),
                };
            }
        }
    }

    /// `[E]` Edit active battle deck in Codex Workshop.
    /// If a Custom slot is active, jumps straight to it; if an Official Preset is active,
    /// copies it into the first empty custom slot (or current codex slot) and equips it.
    pub fn edit_active_deck_in_codex(&mut self) {
        self.deck_picker_open = false;
        match self.active_deck {
            ActiveDeckRef::Custom(slot) => {
                self.codex_slot = slot.min(CUSTOM_DECK_SLOTS - 1);
                self.open_codex();
            }
            ActiveDeckRef::Preset(p_idx) => {
                let target_slot = self
                    .custom_decks
                    .iter()
                    .position(|d| d.cards.is_empty())
                    .unwrap_or(self.codex_slot.min(CUSTOM_DECK_SLOTS - 1));
                if let Some(preset) = self.catalog.presets().get(p_idx) {
                    let cards = preset.cards.clone();
                    let default_name = format!("自建牌组 {}", target_slot + 1);
                    if self.custom_decks[target_slot].name == default_name {
                        let suggested = format!("{}·改", preset.name);
                        self.custom_decks[target_slot].name = suggested.clone();
                        self.storage.rename_custom_deck_slot(target_slot, suggested);
                    }
                    self.custom_decks[target_slot].cards = cards.clone();
                    self.storage.set_custom_deck_slot(target_slot, cards);
                }
                self.codex_slot = target_slot;
                self.set_active_deck(ActiveDeckRef::Custom(target_slot));
                self.open_codex();
            }
        }
    }

    pub fn open_controls_modal(&mut self) {
        self.pause_menu_open = false;
        self.controls_open = true;
        self.controls_capture = ControlsCaptureMode::None;
        self.status_line = tr(
            self.locale,
            "操控与演出设置：[↑/↓]选行 [Enter/←/→]修改或重绑 [R]恢复默认 [Esc/K]保存并关闭",
            "Controls & Presentation: [Up/Dn]Select [Enter/Lt/Rt]Edit/Rebind [R]Reset [Esc/K]Close",
        )
        .into();
    }

    /// Update connected controller metadata polled from `GamepadManager`.
    pub fn sync_gamepad_status(&mut self, style: GamepadPromptStyle, name: Option<String>) {
        self.gamepad_detected_style = style;
        self.gamepad_connected_name = name;
    }

    /// Frame-driven deterministic tick (~30fps in live loop, or direct `app.tick(dt)` in tests).
    pub fn tick(&mut self, dt: Duration) {
        if self.screen == ScreenMode::Tutorial {
            if let Some(ref mut play) = self.tutorial_play {
                play.blink_elapsed_ms = play.blink_elapsed_ms.wrapping_add(dt.as_millis() as u64);
            }
            return;
        }
        if self.screen != ScreenMode::Tabletop
            || self.pause_menu_open
            || self.controls_open
            || self.game.phase == Phase::Mulligan
            || self.hotseat_curtain.is_some()
        {
            return;
        }
        let speed = self.controls.anim_speed;
        if let Some(cmd) = self.presenter.tick(dt, speed) {
            self.handle_presenter_command(cmd);
        }
    }

    fn drain_instant_presentation(&mut self) {
        if self.controls.anim_speed != AnimSpeed::Instant {
            return;
        }
        for _ in 0..128 {
            if !self.presenter.is_blocking() {
                break;
            }
            if let Some(cmd) = self.presenter.tick(Duration::ZERO, AnimSpeed::Instant) {
                self.handle_presenter_command(cmd);
            }
        }
    }

    fn handle_presenter_command(&mut self, cmd: PresenterCommand) {
        let speed = self.controls.anim_speed;
        match cmd {
            PresenterCommand::CheckNextTurn => {
                if self.game.phase == Phase::Finished {
                    let score = score_breakdown_with_catalog(&self.game, self.catalog);
                    self.show_finished_overlay = false;
                    self.presenter.start_match_end(score, speed);
                    self.drain_instant_presentation();
                    return;
                }
                let turn = self.game.turn;
                if legal_moves_with_catalog(&self.game, turn, self.catalog).is_empty() {
                    self.presenter.start_auto_pass(turn, speed);
                    self.status_line = match (self.locale, turn) {
                        (Locale::ZhCn, Player::P1) => "无可用落点 · P1 自动 PASS！".to_string(),
                        (Locale::ZhCn, Player::P2) => format!(
                            "无可用落点 · {} 自动 PASS！",
                            self.active_opponent_display_name()
                        ),
                        (Locale::ZhTw, Player::P1) => "無可用落點 · P1 自動 PASS！".to_string(),
                        (Locale::ZhTw, Player::P2) => format!(
                            "無可用落點 · {} 自動 PASS！",
                            self.active_opponent_display_name()
                        ),
                        (Locale::En, Player::P1) => {
                            "No legal moves — P1 auto-passing turn!".to_string()
                        }
                        (Locale::En, Player::P2) => format!(
                            "No legal moves — {} auto-passing turn!",
                            self.active_opponent_display_name()
                        ),
                        (Locale::Ja, Player::P1) => "配置不可 · P1 自動パス！".to_string(),
                        (Locale::Ja, Player::P2) => format!(
                            "配置不可 · {} 自動パス！",
                            self.active_opponent_display_name()
                        ),
                    };
                    self.drain_instant_presentation();
                } else if self.is_hotseat() {
                    // Local 2-Player Hotseat: NEVER invoke AI; raise Privacy Curtain whenever turn switches!
                    if self.hotseat_last_revealed_player != Some(turn) {
                        self.play_state = PlayInputState::SelectCard;
                        self.selected_hand = None;
                        self.hand_cursor = 0;
                        self.hotseat_curtain = Some(HotseatCurtain {
                            next_player: turn,
                            reason: HotseatCurtainReason::TurnHandoff,
                        });
                        let p_tag = if turn == Player::P1 { "P1" } else { "P2" };
                        self.status_line = match self.locale {
                            Locale::ZhCn => format!(
                                "防偷看切换幕：请将屏幕交给 {p_tag}，按 [Enter/Space] 翻开手牌"
                            ),
                            Locale::ZhTw => format!(
                                "防偷看切換幕：請將螢幕交給 {p_tag}，按 [Enter/Space] 翻開手牌"
                            ),
                            Locale::En => format!(
                                "Privacy Handoff: Pass controls to {p_tag} · Press [Enter/Space] to reveal hand"
                            ),
                            Locale::Ja => format!(
                                "覗き見防止幕：{p_tag} へ交代してください · [Enter/Space] で手札表示"
                            ),
                        };
                    } else {
                        self.play_state = PlayInputState::SelectCard;
                        self.selected_hand = None;
                        let hand_len = self.game.hands[turn.index()].len();
                        if hand_len > 0 && self.hand_cursor >= hand_len {
                            self.hand_cursor = hand_len - 1;
                        }
                        let p_tag = if turn == Player::P1 { "P1" } else { "P2" };
                        self.status_line = match self.locale {
                            Locale::ZhCn => format!(
                                "{p_tag} 回合 [选牌态]：←/→选手牌 · Enter/1-9锁定落子 · Tab/I检视棋盘 · P过牌"
                            ),
                            Locale::ZhTw => format!(
                                "{p_tag} 回合 [選牌態]：←/→選手牌 · Enter/1-9鎖定落子 · Tab/I檢視棋盤 · P過牌"
                            ),
                            Locale::En => format!(
                                "{p_tag} Turn [SelectCard]: Lt/Rt hand · Enter/1-9 lock · Tab/I inspect · P pass"
                            ),
                            Locale::Ja => format!(
                                "{p_tag} ターン [手札選択]：←/→選択・Enter/1-9配置・Tab/I確認・Pパス"
                            ),
                        };
                    }
                } else if turn == Player::P2 {
                    self.presenter.start_opponent_think(speed);
                    self.status_line = match self.locale {
                        Locale::ZhCn => format!(
                            "对手回合 · {} 思考中...",
                            self.active_opponent_display_name()
                        ),
                        Locale::ZhTw => format!(
                            "對手回合 · {} 思考中...",
                            self.active_opponent_display_name()
                        ),
                        Locale::En => format!(
                            "Opponent turn · {} thinking...",
                            self.active_opponent_display_name()
                        ),
                        Locale::Ja => format!(
                            "相手のターン · {} 思考中...",
                            self.active_opponent_display_name()
                        ),
                    };
                    self.drain_instant_presentation();
                } else {
                    // Ready for P1 interactive SelectCard turn
                    self.play_state = PlayInputState::SelectCard;
                    self.selected_hand = None;
                    if !self.game.hands[0].is_empty()
                        && self.hand_cursor >= self.game.hands[0].len()
                    {
                        self.hand_cursor = self.game.hands[0].len() - 1;
                    }
                    self.status_line = tr(
                        self.locale,
                        "你的回合 [选牌态]：←/→选手牌 · Enter/1-9锁定落子 · Tab/I检视棋盘 · P过牌",
                        "Your turn [SelectCard]: Lt/Rt hand · Enter/1-9 lock · Tab/I inspect · P pass",
                    )
                    .into();
                    self.refresh_tabletop_multipv();
                }
            }
            PresenterCommand::CommitAutoPass(player) => {
                if self.game.phase == Phase::Playing
                    && self.game.turn == player
                    && self.exec_pass_move(player).is_ok()
                {
                    self.selected_hand = None;
                    self.play_state = PlayInputState::SelectCard;
                }
                self.handle_presenter_command(PresenterCommand::CheckNextTurn);
            }
            PresenterCommand::ComputeOpponentDecision => {
                if self.game.phase != Phase::Playing || self.game.turn != Player::P2 {
                    self.handle_presenter_command(PresenterCommand::CheckNextTurn);
                    return;
                }
                let view = observe_game(&self.game, Player::P2);
                let mut fell_back_from_qbi = false;
                let (action, reason) = if self.is_qbi_match() {
                    let legal = legal_moves_with_catalog(&self.game, Player::P2, self.catalog);
                    let qbi_res = if let Some(ref mut client) = self.qbi_client {
                        client.request_bestmove(
                            &view,
                            self.ai_difficulty,
                            self.active_bot_strategy,
                            &legal,
                        )
                    } else {
                        Err(crate::qbi_client::QbiClientError::IoError(
                            "QBI client disconnected".into(),
                        ))
                    };
                    match qbi_res {
                        Ok(act) => (act, "QBI".to_string()),
                        Err(err) => {
                            self.fallback_qbi_to_builtin(&err.to_string());
                            fell_back_from_qbi = true;
                            let opts = BotOptions::new(self.ai_difficulty)
                                .with_seed(public_seed_from_view(&view))
                                .with_strategy(self.active_bot_strategy);
                            let decision = decide_with_catalog(&view, self.catalog, opts);
                            (decision.action, decision.reason)
                        }
                    }
                } else {
                    let opts = BotOptions::new(self.ai_difficulty)
                        .with_seed(public_seed_from_view(&view))
                        .with_strategy(self.active_bot_strategy);
                    let decision = decide_with_catalog(&view, self.catalog, opts);
                    (decision.action, decision.reason)
                };

                match action {
                    BotAction::Play(m) => {
                        self.presenter.start_opponent_scan(m, speed);
                        if !fell_back_from_qbi {
                            self.status_line = match self.locale {
                                Locale::ZhCn => format!(
                                    "{} 正在瞄准落子位置...",
                                    self.active_opponent_display_name()
                                ),
                                Locale::ZhTw => format!(
                                    "{} 正在瞄準落子位置...",
                                    self.active_opponent_display_name()
                                ),
                                Locale::En => {
                                    format!(
                                        "{} scanning board...",
                                        self.active_opponent_display_name()
                                    )
                                }
                                Locale::Ja => {
                                    format!(
                                        "{} 配置マスを探しています...",
                                        self.active_opponent_display_name()
                                    )
                                }
                            };
                        }
                    }
                    BotAction::Pass => {
                        self.presenter.start_opponent_pass(speed);
                        if !fell_back_from_qbi {
                            self.status_line = match self.locale {
                                Locale::ZhCn => format!(
                                    "{} 选择 PASS（{}）",
                                    self.active_opponent_display_name(),
                                    reason
                                ),
                                Locale::ZhTw => format!(
                                    "{} 選擇 PASS（{}）",
                                    self.active_opponent_display_name(),
                                    reason
                                ),
                                Locale::En => format!(
                                    "{} PASS ({})",
                                    self.active_opponent_display_name(),
                                    reason
                                ),
                                Locale::Ja => format!(
                                    "{} パス（{}）",
                                    self.active_opponent_display_name(),
                                    reason
                                ),
                            };
                        }
                    }
                }
                self.drain_instant_presentation();
            }
            PresenterCommand::CommitOpponentPlay(m) => {
                if self.game.phase != Phase::Playing || self.game.turn != Player::P2 {
                    self.handle_presenter_command(PresenterCommand::CheckNextTurn);
                    return;
                }
                let played_name = self.game.hands[1]
                    .get(m.hand_index)
                    .map(|&id| self.card_name(id))
                    .unwrap_or_else(|| "Card".into());
                let ev_start = self.game.events.len();
                if self
                    .exec_play_move(Player::P2, m.hand_index, m.row, m.col)
                    .is_ok()
                {
                    let groups = extract_event_groups(&self.game.events[ev_start..]);
                    self.status_line = match self.locale {
                        Locale::ZhCn => format!(
                            "{} 打出 {played_name} → (R{}, C{})",
                            self.active_opponent_display_name(),
                            m.row + 1,
                            m.col + 1,
                        ),
                        Locale::ZhTw => format!(
                            "{} 打出 {played_name} → (R{}, C{})",
                            self.active_opponent_display_name(),
                            m.row + 1,
                            m.col + 1,
                        ),
                        Locale::En => format!(
                            "{} played {played_name} -> (R{}, C{})",
                            self.active_opponent_display_name(),
                            m.row + 1,
                            m.col + 1,
                        ),
                        Locale::Ja => format!(
                            "{} が {played_name} を配置 → (R{}, C{})",
                            self.active_opponent_display_name(),
                            m.row + 1,
                            m.col + 1,
                        ),
                    };
                    self.presenter
                        .start_opponent_commit(m.row, m.col, groups, speed);
                    self.drain_instant_presentation();
                } else {
                    self.handle_presenter_command(PresenterCommand::CommitOpponentPass);
                }
            }
            PresenterCommand::CommitOpponentPass => {
                if self.game.phase == Phase::Playing && self.game.turn == Player::P2 {
                    let _ = self.exec_pass_move(Player::P2);
                }
                self.handle_presenter_command(PresenterCommand::CheckNextTurn);
            }
            PresenterCommand::RevealFinishedOverlay => {
                self.on_match_finished();
            }
        }
    }

    pub fn open_tournament(&mut self) {
        if self.screen != ScreenMode::Tournament {
            self.prev_screen = self.screen;
        }
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.pause_menu_open = false;
        self.screen = ScreenMode::Tournament;
        if let Some(ref sess) = self.tournament_session {
            self.tournament_cursor = sess.current_round().saturating_sub(1);
        }
        self.status_line = tr(
            self.locale,
            "第八神罗号锦标赛：[↑/↓]查看轮次 [Enter]开始/继续/晋级 [D]换出战牌组 [X]新开/认输 [Esc]大厅",
            "Shinra-8 Tournament: [Up/Dn]Round [Enter]Start/Continue [D]Deck [X]Reset/Concede [Esc]Lobby",
        )
        .into();
    }

    pub fn open_gold_saucer(&mut self) {
        if self.screen != ScreenMode::GoldSaucer {
            self.prev_screen = self.screen;
        }
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.pause_menu_open = false;
        self.screen = ScreenMode::GoldSaucer;
        self.status_line = tr(
            self.locale,
            "金碟游乐场：[Tab/←/→]切换 特殊挑战/生存战 [↑/↓]选择 [Enter]开始/续打 [D]换牌组 [Esc]大厅",
            "Gold Saucer: [Tab/Lt/Rt]Challenges/Survival [Up/Dn]Select [Enter]Play/Resume [D]Deck [Esc]Lobby",
        )
        .into();
    }

    pub fn open_daily(&mut self) {
        if self.screen != ScreenMode::Daily {
            self.prev_screen = self.screen;
        }
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.pause_menu_open = false;
        self.draft_abandon_confirm_open = false;
        self.screen = ScreenMode::Daily;
        self.status_line = tr4(
            self.locale,
            "每日统一种子挑战：[←/→]切日期 [T]今日 [U]统一/自选牌组 [Enter]开始挑战 [Esc]大厅",
            "每日統一種子挑戰：[←/→]切日期 [T]今日 [U]統一/自選牌組 [Enter]開始挑戰 [Esc]大廳",
            "Daily Challenge: [Lt/Rt]Date [T]Today [U]Deck Mode [Enter]Start [Esc]Lobby",
            "デイリー挑戦：[←/→]日付 [T]本日 [U]デッキ切替 [Enter]開始 [Esc]ロビー",
        )
        .into();
    }

    pub fn daily_shift_date(&mut self, delta_days: i64) {
        self.daily_selected_date = shift_yyyymmdd(self.daily_selected_date, delta_days);
        self.status_line = format!(
            "{}: {}",
            tr4(
                self.locale,
                "切换每日挑战日期",
                "切換每日挑戰日期",
                "Daily date",
                "挑戦日付"
            ),
            format_daily_date(self.daily_selected_date)
        );
    }

    pub fn daily_jump_today(&mut self) {
        self.daily_selected_date = today_yyyymmdd();
        self.status_line = format!(
            "{}: {}",
            tr4(
                self.locale,
                "已返回今日挑战",
                "已返回今日挑戰",
                "Returned to today",
                "本日の挑戦へ"
            ),
            format_daily_date(self.daily_selected_date)
        );
    }

    pub fn daily_toggle_deck_mode(&mut self) {
        self.daily_use_shared_deck = !self.daily_use_shared_deck;
        self.status_line = if self.daily_use_shared_deck {
            tr4(
                self.locale,
                "已切换为：当日统一公共牌组（全球同题同序）",
                "已切換為：當日統一公共牌組（全球同題同序）",
                "Switched to: Unified Daily Shared Deck",
                "切替：本日の共通デッキ（世界同一構成）",
            )
            .into()
        } else {
            tr4(
                self.locale,
                "已切换为：当前自选练习牌组",
                "已切換為：目前自選練習牌組",
                "Switched to: Active Practice Deck",
                "切替：現在の練習デッキ",
            )
            .into()
        };
    }

    pub fn start_daily_challenge(&mut self, date_yyyymmdd: u32, use_shared_deck: bool) {
        let spec = match generate_daily_challenge(date_yyyymmdd) {
            Ok(s) => s,
            Err(err) => {
                self.status_line = format!("Daily challenge error: {err}");
                return;
            }
        };
        let custom_deck = if use_shared_deck {
            None
        } else {
            match self.validate_active_deck_structural() {
                Ok(d) => Some(d),
                Err(msg) => {
                    self.status_line = msg;
                    return;
                }
            }
        };
        match create_daily_recorded_game_with_catalog(
            &spec,
            custom_deck.as_deref(),
            Player::P1,
            RulesVersion::TurnDrawV1,
            self.catalog,
        ) {
            Ok(recorded) => {
                self.daily_selected_date = date_yyyymmdd;
                self.daily_use_shared_deck = use_shared_deck;
                self.match_kind = MatchKind::DailyChallenge {
                    date_yyyymmdd,
                    use_shared_deck,
                };
                self.match_seed = spec.seed;
                self.active_opponent_npc_id = Some(spec.opponent_npc_id.clone());
                self.active_bot_strategy = BotStrategy::parse_strict(&spec.opponent_strategy)
                    .unwrap_or(BotStrategy::Neutral);
                self.ai_difficulty = from_challenger_difficulty(spec.difficulty);
                self.match_archived = false;
                self.last_match_rewards = None;
                self.tabletop_multipv_cache = None;
                self.active_replay = Some(recorded.export_replay());
                self.game = recorded.game().clone();
                self.screen = ScreenMode::Tabletop;
                self.play_state = PlayInputState::SelectCard;
                self.pause_menu_open = false;
                self.presenter.reset();
                self.board_row = 1;
                self.board_col = 0;
                self.hand_cursor = 0;
                self.selected_hand = None;
                self.mulligan_marks = [false; OPENING_HAND_SIZE];
                self.show_finished_overlay = false;
                self.hotseat_curtain = None;
                self.hotseat_last_revealed_player = None;
                self.hotseat_mulligan_player = Player::P1;
                self.presenter
                    .start_opening_banner(self.game.turn, self.controls.anim_speed);
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "每日挑战 {}「{}」vs {} — Seed #{:08X}",
                        spec.formatted_date(),
                        spec.title(self.locale),
                        spec.opponent_name(self.locale),
                        spec.seed
                    ),
                    Locale::ZhTw => format!(
                        "每日挑戰 {}「{}」vs {} — Seed #{:08X}",
                        spec.formatted_date(),
                        spec.title(self.locale),
                        spec.opponent_name(self.locale),
                        spec.seed
                    ),
                    Locale::En => format!(
                        "Daily {} \"{}\" vs {} — Seed #{:08X}",
                        spec.formatted_date(),
                        spec.title(self.locale),
                        spec.opponent_name(self.locale),
                        spec.seed
                    ),
                    Locale::Ja => format!(
                        "デイリー {}「{}」vs {} — Seed #{:08X}",
                        spec.formatted_date(),
                        spec.title(self.locale),
                        spec.opponent_name(self.locale),
                        spec.seed
                    ),
                };
                self.drain_instant_presentation();
            }
            Err(err) => {
                self.status_line = format!("Failed to start daily challenge: {err}");
            }
        }
    }

    pub fn open_draft(&mut self) {
        if self.screen != ScreenMode::Draft {
            self.prev_screen = self.screen;
        }
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.pause_menu_open = false;
        self.draft_abandon_confirm_open = false;
        self.draft_choice_cursor = self.draft_choice_cursor.min(2);
        self.screen = ScreenMode::Draft;
        self.status_line = tr4(
            self.locale,
            "魔晄轮抽竞技场：[1-3/←/→]选牌 [Enter]确认/出战 [X]放弃进度 [Esc]保留断点返回大厅",
            "魔晄輪抽競技場：[1-3/←/→]選牌 [Enter]確認/出戰 [X]放棄進度 [Esc]保留斷點返回大廳",
            "Mako Draft: [1-3/Lt/Rt]Pick [Enter]Confirm/Play [X]Abandon [Esc]Save & Lobby",
            "魔晄ドラフト：[1-3/←/→]選択 [Enter]決定/対戦 [X]放棄 [Esc]保存して戻る",
        )
        .into();
    }

    pub fn start_new_draft(&mut self) {
        self.match_seed = self.match_seed.wrapping_add(137).max(1);
        let seed = self.match_seed ^ today_yyyymmdd();
        match DraftSession::start_with_catalog(seed.max(1), self.catalog) {
            Ok(sess) => {
                self.storage.record_draft_run_started();
                self.storage.set_active_draft(Some(sess.clone()));
                self.draft_session = Some(sess);
                self.draft_choice_cursor = 0;
                self.draft_abandon_confirm_open = false;
                self.status_line = tr4(
                    self.locale,
                    "已开启新一轮魔晄轮抽！第 1/15 轮选牌 — 按 [1-3] 或 [←/→]+[Enter] 选卡",
                    "已開啟新一輪魔晄輪抽！第 1/15 輪選牌 — 按 [1-3] 或 [←/→]+[Enter] 選卡",
                    "Started Mako Draft! Pick 1/15 — press [1-3] or [Lt/Rt]+[Enter]",
                    "魔晄ドラフト開始！1/15 巡目 — [1-3] または [←/→]+[Enter] で選択",
                )
                .into();
            }
            Err(err) => {
                self.status_line = format!("Failed to start Mako Draft: {err}");
            }
        }
    }

    pub fn draft_pick_choice(&mut self, choice_idx: usize) {
        let Some(sess) = self.draft_session.as_mut() else {
            return;
        };
        if sess.phase() != DraftPhase::Drafting {
            return;
        }
        match sess.pick_with_catalog(choice_idx, self.catalog, ChallengerCatalog::embedded()) {
            Ok(snap) => {
                let saved = sess.clone();
                self.storage.set_active_draft(Some(saved));
                self.draft_choice_cursor = 0;
                if snap.phase == DraftPhase::Battling {
                    self.status_line = tr4(
                        self.locale,
                        "15 张轮抽牌组构筑完毕！自动进入第 1 场连胜对局！",
                        "15 張輪抽牌組構築完畢！自動進入第 1 場連勝對局！",
                        "15-card draft deck complete! Entering Match #1!",
                        "15枚デッキ完成！第1戦へ突入します！",
                    )
                    .into();
                    self.enter_draft_tabletop();
                } else {
                    self.status_line = match self.locale {
                        Locale::ZhCn => format!(
                            "已选 {}/{} 张 — 第 {} 轮三选一",
                            snap.drafted_deck.len(),
                            snap.total_picks,
                            snap.pick_round
                        ),
                        Locale::ZhTw => format!(
                            "已選 {}/{} 張 — 第 {} 輪三選一",
                            snap.drafted_deck.len(),
                            snap.total_picks,
                            snap.pick_round
                        ),
                        Locale::En => format!(
                            "Picked {}/{} — Round {} choices ready",
                            snap.drafted_deck.len(),
                            snap.total_picks,
                            snap.pick_round
                        ),
                        Locale::Ja => format!(
                            "選択済 {}/{} — 第 {} 巡の3択",
                            snap.drafted_deck.len(),
                            snap.total_picks,
                            snap.pick_round
                        ),
                    };
                }
            }
            Err(err) => {
                self.status_line = format!("Draft pick failed: {err}");
            }
        }
    }

    pub fn draft_primary_action(&mut self) {
        let Some(snap) = self.draft_session.as_ref().map(|s| s.snapshot()) else {
            self.start_new_draft();
            return;
        };
        match snap.phase {
            DraftPhase::Drafting => self.draft_pick_choice(self.draft_choice_cursor),
            DraftPhase::Finished => self.start_new_draft(),
            DraftPhase::Battling => {
                if snap.can_start_next_match {
                    if let Some(sess) = self.draft_session.as_mut() {
                        match sess.start_next_match_with_catalog(
                            self.catalog,
                            ChallengerCatalog::embedded(),
                        ) {
                            Ok(_) => {
                                let saved = sess.clone();
                                self.storage.set_active_draft(Some(saved));
                                self.enter_draft_tabletop();
                            }
                            Err(err) => {
                                self.status_line = format!("Next draft match failed: {err}");
                            }
                        }
                    }
                } else {
                    self.enter_draft_tabletop();
                }
            }
        }
    }

    fn enter_draft_tabletop(&mut self) {
        let Some(sess) = self.draft_session.as_ref() else {
            return;
        };
        let Some(opp) = sess.current_opponent().cloned() else {
            return;
        };
        let Some(game) = sess.game().cloned() else {
            return;
        };
        let replay = sess.recorded_game().map(|r| r.export_replay());
        self.match_kind = MatchKind::MakoDraft {
            match_index: opp.match_index,
        };
        self.match_seed = sess.seed();
        self.active_opponent_npc_id = Some(opp.npc_id.clone());
        self.active_bot_strategy =
            BotStrategy::parse_strict(&opp.strategy).unwrap_or(BotStrategy::Neutral);
        self.ai_difficulty = from_challenger_difficulty(opp.difficulty);
        self.match_archived = false;
        self.last_match_rewards = None;
        self.tabletop_multipv_cache = None;
        self.active_replay = replay;
        self.game = game;
        self.screen = ScreenMode::Tabletop;
        self.play_state = PlayInputState::SelectCard;
        self.pause_menu_open = false;
        self.presenter.reset();
        self.board_row = 1;
        self.board_col = 0;
        self.hand_cursor = 0;
        self.selected_hand = None;
        self.mulligan_marks = [false; OPENING_HAND_SIZE];
        self.show_finished_overlay = false;
        self.hotseat_curtain = None;
        self.hotseat_last_revealed_player = None;
        self.hotseat_mulligan_player = Player::P1;
        if self.game.phase == Phase::Playing {
            self.presenter
                .start_opening_banner(self.game.turn, self.controls.anim_speed);
        }
        self.status_line = match self.locale {
            Locale::ZhCn => format!(
                "魔晄轮抽 第 {} 战 vs {} ({})",
                opp.match_index,
                opp.name(self.locale),
                difficulty_label(self.ai_difficulty, self.locale)
            ),
            Locale::ZhTw => format!(
                "魔晄輪抽 第 {} 戰 vs {} ({})",
                opp.match_index,
                opp.name(self.locale),
                difficulty_label(self.ai_difficulty, self.locale)
            ),
            Locale::En => format!(
                "Mako Draft Match #{} vs {} ({})",
                opp.match_index,
                opp.name(self.locale),
                difficulty_label(self.ai_difficulty, self.locale)
            ),
            Locale::Ja => format!(
                "魔晄ドラフト 第{}戦 vs {} ({})",
                opp.match_index,
                opp.name(self.locale),
                difficulty_label(self.ai_difficulty, self.locale)
            ),
        };
        self.drain_instant_presentation();
    }

    pub fn open_draft_abandon_confirm(&mut self) {
        if self.draft_session.is_none() {
            return;
        }
        self.draft_abandon_confirm_open = true;
        self.draft_abandon_confirm_cursor = 0;
    }

    pub fn confirm_abandon_draft(&mut self) {
        self.draft_session = None;
        self.draft_abandon_confirm_open = false;
        self.draft_abandon_confirm_cursor = 0;
        self.draft_choice_cursor = 0;
        self.storage.set_active_draft(None);
        self.status_line = tr4(
            self.locale,
            "已清除当前魔晄轮抽断点存档，随时可开启新一轮轮抽",
            "已清除當前魔晄輪抽斷點存檔，隨時可開啟新一輪輪抽",
            "Cleared active Mako Draft checkpoint; ready for a fresh run",
            "進行中のドラフトデータを消去しました。新規開始できます",
        )
        .into();
    }

    /// Practice-mode Multi-PV availability guard: never peeks in Hotseat 2P or competitive modes.
    pub fn tabletop_multipv_allowed(&self) -> bool {
        !self.is_hotseat()
            && self.hotseat_curtain.is_none()
            && matches!(
                self.match_kind,
                MatchKind::FullPreset | MatchKind::CustomDeck | MatchKind::DemoShowcase
            )
    }

    pub fn refresh_tabletop_multipv(&mut self) {
        if !self.tabletop_multipv_open
            || !self.tabletop_multipv_allowed()
            || self.game.phase != Phase::Playing
            || self.game.turn != Player::P1
        {
            self.tabletop_multipv_cache = None;
            return;
        }
        // Strict BotView fairness boundary: opponent hand/deck/seed are physically excluded.
        let view: BotView = observe_game(&self.game, Player::P1);
        let opts = BotOptions::for_view(&view, self.ai_difficulty)
            .with_max_nodes(160)
            .with_search_mode(self.multipv_search_mode);
        self.tabletop_multipv_cache = Some(analyze_top_moves(&view, self.catalog, opts, 5));
    }

    pub fn toggle_tabletop_multipv(&mut self) {
        if !self.tabletop_multipv_allowed() {
            self.status_line = tr4(
                self.locale,
                "Top-5 AI 分析面板仅在自由对战 / 样张练习模式可用（热座双人自动禁用防偷看）",
                "Top-5 AI 分析面板僅在自由對戰 / 樣張練習模式可用（熱座雙人自動停用防偷看）",
                "Top-5 Multi-PV panel is available in Free Battle / Demo practice only",
                "Top-5 AI解析はフリー対戦・デモ練習時のみ利用可能です",
            )
            .into();
            return;
        }
        self.tabletop_multipv_open = !self.tabletop_multipv_open;
        if self.tabletop_multipv_open {
            self.refresh_tabletop_multipv();
            self.status_line = tr4(
                self.locale,
                "已开启 Top-5 Multi-PV 公平分析（BotView 隔离 · [F]切换启发式/IS-MCTS）",
                "已開啟 Top-5 Multi-PV 公平分析（BotView 隔離 · [F]切換啟發式/IS-MCTS）",
                "Top-5 Multi-PV ON (fair BotView · press [F] for Heuristic/IS-MCTS)",
                "Top-5 Multi-PV 有効（公正BotView · [F]で探索方式切替）",
            )
            .into();
        } else {
            self.tabletop_multipv_cache = None;
            self.status_line = tr4(
                self.locale,
                "已关闭 Top-5 Multi-PV 分析面板",
                "已關閉 Top-5 Multi-PV 分析面板",
                "Top-5 Multi-PV panel closed",
                "Top-5 Multi-PV パネルを閉じました",
            )
            .into();
        }
    }

    pub fn toggle_multipv_search_mode(&mut self) {
        self.multipv_search_mode = match self.multipv_search_mode {
            SearchMode::Heuristic => SearchMode::IsMcts,
            SearchMode::IsMcts => SearchMode::Heuristic,
        };
        if self.screen == ScreenMode::Tabletop {
            self.refresh_tabletop_multipv();
        } else if self.screen == ScreenMode::Replay
            && let Some(session) = self.replay_session.as_mut()
            && session.multipv_enabled
        {
            session.ensure_step_multipv(self.catalog, self.multipv_search_mode);
        }
        let label =
            crate::widgets::multipv::search_mode_label(self.multipv_search_mode, self.locale);
        self.status_line = match self.locale {
            Locale::ZhCn => format!("Multi-PV 分析引擎切换为：{label}"),
            Locale::ZhTw => format!("Multi-PV 分析引擎切換為：{label}"),
            Locale::En => format!("Multi-PV engine: {label}"),
            Locale::Ja => format!("Multi-PV 探索方式：{label}"),
        };
    }

    pub fn toggle_replay_multipv(&mut self) {
        let Some(session) = self.replay_session.as_mut() else {
            return;
        };
        session.multipv_enabled = !session.multipv_enabled;
        if session.multipv_enabled {
            session.ensure_step_multipv(self.catalog, self.multipv_search_mode);
            self.status_line = tr4(
                self.locale,
                "回放 Top-5 Multi-PV 已开启（BotView 公平视角 · [S]切换启发式/IS-MCTS）",
                "回放 Top-5 Multi-PV 已開啟（BotView 公平視角 · [S]切換啟發式/IS-MCTS）",
                "Replay Top-5 Multi-PV ON (fair BotView · [S] toggle Heuristic/IS-MCTS)",
                "リプレイ Top-5 Multi-PV 有効（公正BotView · [S]で方式切替）",
            )
            .into();
        } else {
            self.status_line = tr4(
                self.locale,
                "已关闭回放 Top-5 Multi-PV 面板",
                "已關閉回放 Top-5 Multi-PV 面板",
                "Replay Top-5 Multi-PV OFF",
                "リプレイ Top-5 Multi-PV 無効",
            )
            .into();
        }
    }

    pub fn open_workshop(&mut self) {
        if self.screen != ScreenMode::Workshop {
            self.prev_screen = self.screen;
        }
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.pause_menu_open = false;
        self.carnival_return_to_workshop = false;
        self.workshop.modal = WorkshopModal::None;
        self.screen = ScreenMode::Workshop;
        self.status_line = tr4(
            self.locale,
            "残局工坊：[方向键]选格 [1-3]棋子 [P]放卡 [A]手牌 [F]切P1/P2 [+/-]地形 [V]求解 [T]试玩 [E/I]QBP1",
            "殘局工坊：[方向鍵]選格 [1-3]棋子 [P]放卡 [A]手牌 [F]切P1/P2 [+/-]地形 [V]求解 [T]試玩 [E/I]QBP1",
            "Workshop: [Arrows]Cell [1-3]Pawn [P]Card [A]Hand [F]Side [+/-]Bonus [V]Solve [T]Test [E/I]QBP1",
            "工房：[矢印]移動 [1-3]陣地 [P]配置 [A]手札 [F]陣営 [+/-]地形 [V]解析 [T]試遊 [E/I]QBP1",
        )
        .into();
    }

    pub fn workshop_solve(&mut self) {
        match self
            .workshop
            .draft
            .solve_with_catalog(self.catalog, DEFAULT_PUZZLE_SOLVER_MAX_STATES)
        {
            Ok(report) => {
                self.status_line = match report.status {
                    WorkshopSolveStatus::Solved => match self.locale {
                        Locale::ZhCn => format!(
                            "DFS 求解成功！共 {} 步（探索 {} 态）",
                            report.winning_moves.as_ref().map_or(0, Vec::len),
                            report.explored_states
                        ),
                        Locale::ZhTw => format!(
                            "DFS 求解成功！共 {} 步（探索 {} 態）",
                            report.winning_moves.as_ref().map_or(0, Vec::len),
                            report.explored_states
                        ),
                        Locale::En => format!(
                            "DFS Solved in {} move(s) ({} states)",
                            report.winning_moves.as_ref().map_or(0, Vec::len),
                            report.explored_states
                        ),
                        Locale::Ja => format!(
                            "DFS 解あり：{}手（{}状態）",
                            report.winning_moves.as_ref().map_or(0, Vec::len),
                            report.explored_states
                        ),
                    },
                    WorkshopSolveStatus::Unsolvable => match self.locale {
                        Locale::ZhCn => {
                            format!(
                                "DFS 结论：当前残局无解（穷举 {} 态）",
                                report.explored_states
                            )
                        }
                        Locale::ZhTw => {
                            format!(
                                "DFS 結論：目前殘局無解（窮舉 {} 態）",
                                report.explored_states
                            )
                        }
                        Locale::En => format!(
                            "DFS Result: Unsolvable ({} states exhausted)",
                            report.explored_states
                        ),
                        Locale::Ja => {
                            format!("DFS 結果：解なし（{}状態探索）", report.explored_states)
                        }
                    },
                    WorkshopSolveStatus::BudgetExhausted => match self.locale {
                        Locale::ZhCn => format!(
                            "DFS 搜索预算耗尽（{}/{} 态），未证明有无解",
                            report.explored_states, report.max_states
                        ),
                        Locale::ZhTw => format!(
                            "DFS 搜尋預算耗盡（{}/{} 態），未證明有無解",
                            report.explored_states, report.max_states
                        ),
                        Locale::En => format!(
                            "DFS Budget Exhausted ({}/{} states)",
                            report.explored_states, report.max_states
                        ),
                        Locale::Ja => format!(
                            "DFS 探索上限到達（{}/{}状態）",
                            report.explored_states, report.max_states
                        ),
                    },
                };
                self.workshop.last_solve = Some(report);
            }
            Err(err) => {
                self.workshop.last_solve = None;
                self.status_line = format!(
                    "{}{err}",
                    tr4(
                        self.locale,
                        "无法求解：",
                        "無法求解：",
                        "Cannot solve: ",
                        "解析不可："
                    )
                );
            }
        }
    }

    /// Launch an isolated test-play `PuzzleSession` from a validated clone without mutating draft.
    pub fn workshop_test_play(&mut self) {
        match self
            .workshop
            .draft
            .validate_puzzle_with_catalog(self.catalog)
        {
            Ok(validated) => {
                let def = validated.definition().clone();
                self.carnival_return_to_workshop = true;
                self.screen = ScreenMode::Carnival;
                self.carnival_start_puzzle(def, true);
                self.status_line = tr4(
                    self.locale,
                    "残局工坊试玩中（原始草稿已保护，按 [Esc] 返回工坊继续编辑）",
                    "殘局工坊試玩中（原始草稿已保護，按 [Esc] 返回工坊繼續編輯）",
                    "Workshop Test Play (original draft preserved; [Esc] returns to editor)",
                    "パズル工房試遊中（下書きは保持されます・[Esc]で工房へ戻る）",
                )
                .into();
            }
            Err(err) => {
                self.status_line = format!(
                    "{}{err}",
                    tr4(
                        self.locale,
                        "草稿尚不可试玩：",
                        "草稿尚不可試玩：",
                        "Cannot test-play draft yet: ",
                        "まだ試遊できません："
                    )
                );
            }
        }
    }

    pub fn workshop_export_qbp1(&mut self) {
        match self
            .workshop
            .draft
            .export_qbp1_code_with_catalog(self.catalog)
        {
            Ok(code) => {
                #[cfg(not(test))]
                {
                    let osc = format_osc52_clipboard(&code);
                    let mut out = std::io::stdout();
                    let _ = out.write_all(osc.as_bytes());
                    let _ = out.flush();
                }
                #[cfg(test)]
                {
                    let _ = format_osc52_clipboard(&code);
                }
                self.last_copied_code = Some(code.clone());
                self.workshop.last_export_code = Some(code.clone());
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("已导出 QBP1- 分享码（已写入剪贴板）：{code}"),
                    Locale::ZhTw => format!("已匯出 QBP1- 分享碼（已寫入剪貼簿）：{code}"),
                    Locale::En => format!("Exported QBP1- share code (copied): {code}"),
                    Locale::Ja => format!("QBP1- コード出力済（コピー済）：{code}"),
                };
            }
            Err(err) => {
                self.workshop.last_export_code = None;
                self.status_line = format!(
                    "{}{err}",
                    tr4(
                        self.locale,
                        "无法导出 QBP1-：",
                        "無法匯出 QBP1-：",
                        "QBP1- export blocked: ",
                        "QBP1- 出力不可："
                    )
                );
            }
        }
    }

    pub fn workshop_import_qbp1(&mut self, raw: &str) {
        match WorkshopDraft::from_qbp1_code_with_catalog(raw, self.catalog) {
            Ok(draft) => {
                self.workshop.push_undo();
                let title = draft.title.clone();
                self.workshop.draft = draft;
                self.workshop.clamp_hand_cursor();
                self.status_line = match self.locale {
                    Locale::ZhCn => {
                        format!("已导入 QBP1- 草稿「{title}」（可自由编辑或 [Z] 撤销）")
                    }
                    Locale::ZhTw => {
                        format!("已匯入 QBP1- 草稿「{title}」（可自由編輯或 [Z] 復原）")
                    }
                    Locale::En => format!("Imported QBP1- draft \"{title}\" ([Z] to undo)"),
                    Locale::Ja => format!("QBP1- 下書き「{title}」を読込済（[Z]で戻す）"),
                };
            }
            Err(err) => {
                self.status_line = format!("QBP1- import failed: {err}");
            }
        }
    }

    pub fn workshop_clone_official(&mut self, official_idx: usize) {
        let puz_cat = PuzzleCatalog::embedded();
        let Some(def) = puz_cat.all().get(official_idx) else {
            return;
        };
        match WorkshopDraft::from_official_puzzle_with_catalogs(&def.id, self.locale, puz_cat) {
            Ok(draft) => {
                self.workshop.push_undo();
                let title = draft.title.clone();
                self.workshop.draft = draft;
                self.workshop.clamp_hand_cursor();
                self.status_line = match self.locale {
                    Locale::ZhCn => {
                        format!("已克隆官方残局「{title}」为独立草稿（不影响官方 22 关）")
                    }
                    Locale::ZhTw => {
                        format!("已複製官方殘局「{title}」為獨立草稿（不影響官方 22 關）")
                    }
                    Locale::En => format!("Cloned official stage \"{title}\" as editable draft"),
                    Locale::Ja => format!("公式問題「{title}」を独立下書きへ複製しました"),
                };
            }
            Err(err) => {
                self.status_line = format!("Clone failed: {err}");
            }
        }
    }

    pub fn workshop_save_slot(&mut self, slot: usize) {
        if slot >= WORKSHOP_DRAFT_SLOTS {
            return;
        }
        self.workshop.slot = slot;
        self.storage
            .save_workshop_draft_slot(slot, self.workshop.draft.clone());
        self.status_line = match self.locale {
            Locale::ZhCn => format!(
                "已保存草稿「{}」至本地槽位 #{}",
                self.workshop.draft.title,
                slot + 1
            ),
            Locale::ZhTw => format!(
                "已儲存草稿「{}」至本機槽位 #{}",
                self.workshop.draft.title,
                slot + 1
            ),
            Locale::En => format!(
                "Saved draft \"{}\" to slot #{}",
                self.workshop.draft.title,
                slot + 1
            ),
            Locale::Ja => format!(
                "下書き「{}」をスロット #{} へ保存しました",
                self.workshop.draft.title,
                slot + 1
            ),
        };
    }

    pub fn workshop_load_slot(&mut self, slot: usize) {
        if slot >= WORKSHOP_DRAFT_SLOTS {
            return;
        }
        self.workshop.slot = slot;
        if let Some(saved) = self.storage.workshop_draft_slot(slot).cloned() {
            self.workshop.push_undo();
            let title = saved.title.clone();
            self.workshop.draft = saved;
            self.workshop.clamp_hand_cursor();
            self.status_line = match self.locale {
                Locale::ZhCn => format!("已从槽位 #{} 加载草稿「{title}」", slot + 1),
                Locale::ZhTw => format!("已從槽位 #{} 載入草稿「{title}」", slot + 1),
                Locale::En => format!("Loaded draft \"{title}\" from slot #{}", slot + 1),
                Locale::Ja => format!("スロット #{} の下書き「{title}」を読み込みました", slot + 1),
            };
        } else {
            self.workshop.push_undo();
            self.workshop.draft = WorkshopDraft::new(format!("Draft {}", slot + 1));
            self.workshop.clamp_hand_cursor();
            self.status_line = match self.locale {
                Locale::ZhCn => format!("槽位 #{} 为空，已新建空白草稿", slot + 1),
                Locale::ZhTw => format!("槽位 #{} 為空，已新建空白草稿", slot + 1),
                Locale::En => format!("Slot #{} empty — created new blank draft", slot + 1),
                Locale::Ja => format!("スロット #{} は空のため新規下書きを作成", slot + 1),
            };
        }
    }

    fn exit_carnival_play(&mut self) {
        if self.carnival_return_to_workshop {
            self.carnival_return_to_workshop = false;
            self.screen = ScreenMode::Workshop;
            self.status_line = tr4(
                self.locale,
                "已从试玩返回残局工坊（原始编辑草稿完整保留）",
                "已從試玩返回殘局工坊（原始編輯草稿完整保留）",
                "Returned to Puzzle Workshop (original draft intact)",
                "パズル工房へ戻りました（下書きはそのまま保持）",
            )
            .into();
        } else {
            self.carnival_view = CarnivalView::Select;
        }
    }

    pub fn start_new_tournament(&mut self) {
        let deck = match self.validate_active_deck_for_battle() {
            Ok(d) => d,
            Err(msg) => {
                self.status_line = msg;
                return;
            }
        };
        self.match_seed = self.match_seed.wrapping_add(37).max(1);
        match TournamentSession::start_with_catalog(&deck, self.match_seed, self.catalog) {
            Ok(sess) => {
                let saved = sess.to_saved();
                self.storage.set_active_tournament(Some(saved));
                self.tournament_cursor = 0;
                self.tournament_session = Some(sess);
                self.enter_tournament_tabletop();
            }
            Err(err) => {
                self.status_line = format!("开启锦标赛失败：{err}");
            }
        }
    }

    pub fn resume_or_advance_tournament(&mut self) {
        let Some(snap) = self.tournament_session.as_ref().map(|s| s.snapshot()) else {
            self.start_new_tournament();
            return;
        };
        if snap.can_advance {
            if let Some(sess) = self.tournament_session.as_mut() {
                match sess.advance_round_with_catalog(self.catalog) {
                    Ok(_) => {
                        let saved = sess.to_saved();
                        self.storage.set_active_tournament(Some(saved));
                        self.tournament_cursor = sess.current_round().saturating_sub(1);
                        self.enter_tournament_tabletop();
                    }
                    Err(err) => self.status_line = format!("晋级下一轮失败：{err}"),
                }
            }
        } else if snap.can_start_exhibition {
            if let Some(sess) = self.tournament_session.as_mut() {
                match sess.start_exhibition_with_catalog(self.catalog) {
                    Ok(_) => {
                        let saved = sess.to_saved();
                        self.storage.set_active_tournament(Some(saved));
                        self.tournament_cursor = sess.current_round().saturating_sub(1);
                        self.enter_tournament_tabletop();
                    }
                    Err(err) => self.status_line = format!("开启表演赛失败：{err}"),
                }
            }
        } else if snap.can_retry {
            self.tournament_retry_current();
        } else if !snap.round_settled && snap.status == TournamentStatus::InProgress {
            self.enter_tournament_tabletop();
        } else {
            self.start_new_tournament();
        }
    }

    pub fn tournament_retry_current(&mut self) {
        let Some(sess) = self.tournament_session.as_mut() else {
            return;
        };
        match sess.retry_round_with_catalog(self.catalog) {
            Ok(_) => {
                let saved = sess.to_saved();
                self.storage.set_active_tournament(Some(saved));
                self.enter_tournament_tabletop();
            }
            Err(err) => {
                self.status_line = format!("重赛不可用：{err}");
            }
        }
    }

    pub fn tournament_concede_current(&mut self) {
        let Some(sess) = self.tournament_session.as_mut() else {
            return;
        };
        match sess.concede_with_catalog(self.catalog) {
            Ok(snap) => {
                let saved = sess.to_saved();
                self.storage.set_active_tournament(Some(saved));
                let wins = snap.wins;
                let champ = snap.championship_won;
                let exh = snap.exhibition_cleared;
                let rewards = self.apply_career_update(|p| {
                    p.record_tournament_run(wins, champ, exh);
                });
                self.last_match_rewards = Some(rewards);
                self.screen = ScreenMode::Tournament;
                self.status_line = tr(
                    self.locale,
                    "已结束本届锦标赛（按 [Enter] 可开启新届锦标赛）",
                    "Tournament run concluded (press [Enter] to start a new run)",
                )
                .into();
            }
            Err(_) => {
                self.abandon_tournament();
            }
        }
    }

    pub fn abandon_tournament(&mut self) {
        self.tournament_session = None;
        self.storage.set_active_tournament(None);
        self.status_line = tr(
            self.locale,
            "已清空进行中的锦标赛存档，可随时开启新届锦标赛",
            "Cleared saved tournament checkpoint",
        )
        .into();
    }

    fn enter_tournament_tabletop(&mut self) {
        let Some(sess) = self.tournament_session.as_ref() else {
            return;
        };
        let spec = sess.round_spec().clone();
        let game = sess.game().clone();
        let replay = sess.recorded_game().export_replay();
        self.match_kind = MatchKind::Tournament {
            round: spec.round,
            opponent_id: spec.opponent_id.clone(),
            is_exhibition: spec.is_exhibition,
        };
        self.active_opponent_npc_id = Some(spec.opponent_id.clone());
        self.active_bot_strategy =
            BotStrategy::parse_strict(&spec.opponent_strategy).unwrap_or(BotStrategy::Neutral);
        self.ai_difficulty = from_challenger_difficulty(spec.difficulty);
        self.match_archived = false;
        self.last_match_rewards = None;
        self.active_replay = Some(replay);
        self.game = game;
        self.screen = ScreenMode::Tabletop;
        self.play_state = PlayInputState::SelectCard;
        self.pause_menu_open = false;
        self.presenter.reset();
        self.board_row = 1;
        self.board_col = 0;
        self.hand_cursor = 0;
        self.selected_hand = None;
        self.mulligan_cursor = 0;
        self.mulligan_marks = [false; OPENING_HAND_SIZE];
        self.show_finished_overlay = false;

        let opp_name = spec.opponent_name(self.locale);
        let stage = spec.stage_name(self.locale);
        self.status_line = match self.locale {
            Locale::ZhCn => {
                format!("神罗号锦标赛 {stage}：vs {opp_name} — [Space/1-5]换牌 [Enter]开战")
            }
            Locale::ZhTw => {
                format!("神羅號錦標賽 {stage}：vs {opp_name} — [Space/1-5]換牌 [Enter]開戰")
            }
            Locale::En => {
                format!("Shinra-8 {stage}: vs {opp_name} — [Space/1-5]Mulligan [Enter]Confirm")
            }
            Locale::Ja => {
                format!("第八神羅丸 {stage}：vs {opp_name} — [Space/1-5]マリガン [Enter]開始")
            }
        };
        if self.game.phase == Phase::Playing {
            self.presenter
                .start_opening_banner(self.game.turn, self.controls.anim_speed);
            self.drain_instant_presentation();
        }
    }

    pub fn start_gold_saucer_challenge(&mut self, challenge_id: &str, increment_seed: bool) {
        let Some(ch) = GoldSaucerCatalog::embedded().challenge(challenge_id) else {
            return;
        };
        let deck = match self.validate_active_deck_for_battle() {
            Ok(d) => d,
            Err(msg) => {
                self.status_line = msg;
                return;
            }
        };
        if increment_seed {
            self.match_seed = self.match_seed.wrapping_add(37).max(1);
        }
        let first_player = Player::P1;
        match create_gold_saucer_recorded_game_with_catalog(
            ch,
            &deck,
            self.match_seed,
            first_player,
            RulesVersion::TurnDrawV1,
            self.catalog,
        ) {
            Ok(recorded) => {
                self.match_kind = MatchKind::GoldSaucerChallenge {
                    challenge_id: ch.id.clone(),
                };
                self.active_opponent_npc_id = None;
                self.active_bot_strategy = BotStrategy::parse_strict(&ch.opponent_strategy)
                    .unwrap_or(BotStrategy::Neutral);
                self.ai_difficulty = from_challenger_difficulty(ch.default_difficulty);
                self.match_archived = false;
                self.last_match_rewards = None;
                self.active_replay = Some(recorded.export_replay());
                self.game = recorded.game().clone();
                self.screen = ScreenMode::Tabletop;
                self.play_state = PlayInputState::SelectCard;
                self.pause_menu_open = false;
                self.presenter.reset();
                self.board_row = 1;
                self.board_col = 0;
                self.hand_cursor = 0;
                self.selected_hand = None;
                self.mulligan_marks = [false; OPENING_HAND_SIZE];
                self.show_finished_overlay = false;
                self.hotseat_curtain = None;
                self.hotseat_last_revealed_player = None;
                self.hotseat_mulligan_player = Player::P1;
                self.presenter
                    .start_opening_banner(self.game.turn, self.controls.anim_speed);
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "金碟特殊挑战「{}」vs {} — 特殊盘面已就绪！",
                        ch.name(self.locale),
                        ch.opponent_name(self.locale)
                    ),
                    Locale::ZhTw => format!(
                        "金碟特殊挑戰「{}」vs {} — 特殊盤面已就緒！",
                        ch.name(self.locale),
                        ch.opponent_name(self.locale)
                    ),
                    Locale::En => format!(
                        "Gold Saucer \"{}\" vs {} — Special rules active!",
                        ch.name(self.locale),
                        ch.opponent_name(self.locale)
                    ),
                    Locale::Ja => format!(
                        "ゴールドソーサー「{}」vs {} — 特殊ルール適用！",
                        ch.name(self.locale),
                        ch.opponent_name(self.locale)
                    ),
                };
                self.drain_instant_presentation();
            }
            Err(err) => {
                self.status_line = format!("开启金碟挑战失败：{err}");
            }
        }
    }

    pub fn start_new_survival(&mut self, challenge_id: &str) {
        let deck = match self.validate_active_deck_for_battle() {
            Ok(d) => d,
            Err(msg) => {
                self.status_line = msg;
                return;
            }
        };
        self.match_seed = self.match_seed.wrapping_add(37).max(1);
        match SurvivalSession::start_with_catalog(
            challenge_id,
            &deck,
            self.match_seed,
            self.catalog,
        ) {
            Ok(sess) => {
                let saved = sess.to_saved();
                self.storage.set_active_survival(Some(saved));
                self.survival_session = Some(sess);
                self.enter_survival_tabletop();
            }
            Err(err) => {
                self.status_line = format!("开启金碟生存战失败：{err}");
            }
        }
    }

    pub fn resume_or_advance_survival(&mut self) {
        let Some(snap) = self.survival_session.as_ref().map(|s| s.snapshot()) else {
            let list = GoldSaucerCatalog::embedded().survival_challenges();
            if let Some(def) = list.get(self.gold_saucer_cursor.min(list.len().saturating_sub(1))) {
                let id = def.id.clone();
                self.start_new_survival(&id);
            }
            return;
        };
        if snap.can_advance {
            if let Some(sess) = self.survival_session.as_mut() {
                match sess.advance_round_with_catalog(self.catalog) {
                    Ok(_) => {
                        let saved = sess.to_saved();
                        self.storage.set_active_survival(Some(saved));
                        self.enter_survival_tabletop();
                    }
                    Err(err) => self.status_line = format!("进入下一轮生存战失败：{err}"),
                }
            }
        } else if !snap.status.is_finished() && !snap.round_settled {
            self.enter_survival_tabletop();
        } else {
            let id = snap.challenge_id.clone();
            self.start_new_survival(&id);
        }
    }

    pub fn abandon_survival(&mut self) {
        self.survival_session = None;
        self.storage.set_active_survival(None);
        self.status_line = tr(
            self.locale,
            "已清空进行中的生存战断点存档",
            "Cleared saved survival checkpoint",
        )
        .into();
    }

    fn enter_survival_tabletop(&mut self) {
        let Some(sess) = self.survival_session.as_ref() else {
            return;
        };
        let challenge = sess.challenge();
        let spec = sess.round_spec().clone();
        let game = sess.game().clone();
        let replay = sess.recorded_game().export_replay();
        self.match_kind = MatchKind::GoldSaucerSurvival {
            challenge_id: challenge.id.clone(),
            round: spec.round,
        };
        self.active_opponent_npc_id = spec.boss_id.clone();
        self.active_bot_strategy =
            BotStrategy::parse_strict(&spec.opponent_strategy).unwrap_or(BotStrategy::Neutral);
        self.ai_difficulty = from_challenger_difficulty(spec.difficulty);
        self.match_archived = false;
        self.last_match_rewards = None;
        self.active_replay = Some(replay);
        self.game = game;
        self.screen = ScreenMode::Tabletop;
        self.play_state = PlayInputState::SelectCard;
        self.pause_menu_open = false;
        self.presenter.reset();
        self.board_row = 1;
        self.board_col = 0;
        self.hand_cursor = 0;
        self.selected_hand = None;
        self.mulligan_marks = [false; OPENING_HAND_SIZE];
        self.show_finished_overlay = false;
        self.presenter
            .start_opening_banner(self.game.turn, self.controls.anim_speed);
        let bonus_note = match (self.locale, spec.bonus_draw_row) {
            (Locale::ZhCn, Some(r)) => format!(" · ★L{}奖赏+1抽", r + 1),
            (Locale::ZhTw, Some(r)) => format!(" · ★L{}獎賞+1抽", r + 1),
            (Locale::En, Some(r)) => format!(" · ★L{} Bonus Draw", r + 1),
            (Locale::Ja, Some(r)) => format!(" · ★L{}ボーナス+1引", r + 1),
            _ => String::new(),
        };
        let draw_note = if spec.no_turn_draw {
            tr4(
                self.locale,
                " · [无抽牌]",
                " · [無抽牌]",
                " · [No Draw]",
                " · [ドロー無]",
            )
        } else {
            ""
        };
        self.status_line = match self.locale {
            Locale::ZhCn => format!(
                "金碟生存战「{}」第 {}/{} 轮 vs {}{bonus_note}{draw_note}",
                challenge.name(self.locale),
                spec.round,
                challenge.rounds.len(),
                spec.opponent_name(self.locale)
            ),
            Locale::ZhTw => format!(
                "金碟生存戰「{}」第 {}/{} 輪 vs {}{bonus_note}{draw_note}",
                challenge.name(self.locale),
                spec.round,
                challenge.rounds.len(),
                spec.opponent_name(self.locale)
            ),
            Locale::En => format!(
                "Survival \"{}\" R{}/{} vs {}{bonus_note}{draw_note}",
                challenge.name(self.locale),
                spec.round,
                challenge.rounds.len(),
                spec.opponent_name(self.locale)
            ),
            Locale::Ja => format!(
                "サバイバル「{}」R{}/{} vs {}{bonus_note}{draw_note}",
                challenge.name(self.locale),
                spec.round,
                challenge.rounds.len(),
                spec.opponent_name(self.locale)
            ),
        };
        self.drain_instant_presentation();
    }

    pub fn open_carnival(&mut self) {
        if self.screen != ScreenMode::Carnival {
            self.prev_screen = self.screen;
        }
        self.carnival_view = CarnivalView::Select;
        self.carnival_import_mode = false;
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.screen = ScreenMode::Carnival;
        let cleared = PuzzleCatalog::embedded()
            .all()
            .iter()
            .filter(|p| self.storage.is_puzzle_cleared(&p.id))
            .count();
        self.status_line = match self.locale {
            Locale::ZhCn => format!(
                "卡牌嘉年华（已通关 {cleared}/22）：[↑/↓]选关 [F]章节 [Enter]挑战 [I]导入QBP1 [Esc]返回"
            ),
            Locale::ZhTw => format!(
                "卡牌嘉年華（已通關 {cleared}/22）：[↑/↓]選關 [F]章節 [Enter]挑戰 [I]匯入QBP1 [Esc]返回"
            ),
            Locale::En => format!(
                "Card Carnival ({cleared}/22 cleared): [Up/Dn]Select [F]Chapter [Enter]Play [I]Import QBP1 [Esc]Back"
            ),
            Locale::Ja => format!(
                "カードカーニバル（クリア {cleared}/22）：[↑/↓]選択 [F]章 [Enter]挑戦 [I]QBP1読込 [Esc]戻る"
            ),
        };
    }

    pub fn open_tour(&mut self) {
        if self.screen != ScreenMode::Tour {
            self.prev_screen = self.screen;
        }
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.screen = ScreenMode::Tour;
        self.sync_tour_difficulty_default();
        let total = tour_total_entries();
        let defeated = (0..total)
            .filter_map(tour_entry)
            .filter(|c| self.storage.is_challenger_defeated(c.npc_id()))
            .count();
        self.status_line = match self.locale {
            Locale::ZhCn => format!(
                "世界巡回（已击败 {defeated}/{total}）：[←/→]区域 [↑/↓]挑战者 [D]换出战牌组 [E]编辑 [Enter]迎战"
            ),
            Locale::ZhTw => format!(
                "世界巡迴（已擊敗 {defeated}/{total}）：[←/→]區域 [↑/↓]挑戰者 [D]換出戰牌組 [E]編輯 [Enter]迎戰"
            ),
            Locale::En => format!(
                "World Tour ({defeated}/{total} defeated): [Lt/Rt]Region [Up/Dn]Challenger [D]Deck [E]Edit [Enter]Battle"
            ),
            Locale::Ja => format!(
                "ワールドツアー（撃破 {defeated}/{total}）：[←/→]エリア [↑/↓]相手 [D]デッキ [E]編集 [Enter]対戦"
            ),
        };
    }

    pub fn open_menu_history(&mut self) {
        self.menu_history_open = true;
        self.menu_history_cursor = 0;
        let n = self.storage.data.recent_replays.len();
        self.status_line = match self.locale {
            Locale::ZhCn => format!(
                "历史回放档案（共 {n}/20 局）：[↑/↓]选择 [Enter]观看并支持AI Coach [Esc]关闭"
            ),
            Locale::ZhTw => format!(
                "歷史回放檔案（共 {n}/20 局）：[↑/↓]選擇 [Enter]觀看並支援AI Coach [Esc]關閉"
            ),
            Locale::En => format!(
                "Replay History ({n}/20 saved): [Up/Dn]Select [Enter]Watch with AI Coach [Esc]Close"
            ),
            Locale::Ja => {
                format!("リプレイ履歴（{n}/20件）：[↑/↓]選択 [Enter]再生・AIコーチ [Esc]閉じる")
            }
        };
    }

    pub fn open_gallery(&mut self) {
        if self.screen != ScreenMode::Gallery {
            self.prev_screen = self.screen;
        }
        let ids = self.gallery_card_ids();
        if self.gallery_index >= ids.len() {
            self.gallery_index = 0;
        }
        self.screen = ScreenMode::Gallery;
        self.status_line = match self.locale {
            Locale::ZhCn => format!(
                "像素样张鉴赏台（已加载 {} 张 .px）：[↑/↓]切卡 [S]单卡/4×2 [B]衬底 [M]模式 [Ctrl+R]热重载 [G]返回",
                ids.len()
            ),
            Locale::ZhTw => format!(
                "像素樣張鑑賞台（已載入 {} 張 .px）：[↑/↓]切卡 [S]單卡/4×2 [B]襯底 [M]模式 [Ctrl+R]熱重載 [G]返回",
                ids.len()
            ),
            Locale::En => format!(
                "Pixel Gallery ({} .px loaded): [Up/Dn]Browse [S]Single/4x2 [B]Backdrop [M]Mode [Ctrl+R]Reload [G]Back",
                ids.len()
            ),
            Locale::Ja => format!(
                "ドット絵ギャラリー（.px {}枚）：[↑/↓]切替 [S]単体/4×2 [B]背景 [M]表示 [Ctrl+R]再読込 [G]戻る",
                ids.len()
            ),
        };
    }

    pub fn open_codex(&mut self) {
        if self.screen != ScreenMode::Codex {
            self.prev_screen = self.screen;
        }
        self.codex_input_mode = CodexInputMode::Normal;
        self.deck_picker_open = false;
        self.screen = ScreenMode::Codex;
        self.clamp_codex_cursors();
        self.status_line = tr4(
            self.locale,
            "牌组工坊 & 166图鉴：[Tab]生涯↔自由卡池 [←/→]切焦 [1-8]槽位 [/]搜 [+/-]编组 [U]出战 [S]开战",
            "牌組工坊 & 166圖鑑：[Tab]生涯↔自由卡池 [←/→]切焦 [1-8]槽位 [/]搜 [+/-]編組 [U]出戰 [S]開戰",
            "Deck Workshop & Codex: [Tab]Career/Free Pool [Lt/Rt]Focus [1-8]Slot [/]Find [+/-]Edit [S]Play",
            "デッキ工房 & 図鑑：[Tab]キャリア↔フリー切替 [←/→]移動 [1-8]枠 [/]検索 [+/-]編集 [S]対戦",
        )
        .into();
    }

    pub fn open_replay(&mut self) {
        let Some(replay) = self.active_replay.clone() else {
            self.status_line = tr(
                self.locale,
                "当前对局暂无可回放记录",
                "No replay transcript available for this match",
            )
            .into();
            return;
        };
        let (title_zh, title_en) = self.current_match_titles();
        let return_screen = if self.screen == ScreenMode::Replay {
            self.prev_screen
        } else {
            self.screen
        };
        self.open_replay_payload(
            replay,
            title_zh,
            title_en,
            self.active_bot_strategy,
            return_screen,
        );
    }

    pub fn open_saved_replay(&mut self, index: usize) {
        let Some(entry) = self.storage.data.recent_replays.get(index).cloned() else {
            return;
        };
        let strat = entry
            .opponent_npc_id
            .as_deref()
            .map(BotStrategy::from_npc_id)
            .unwrap_or(BotStrategy::Neutral);
        self.menu_history_open = false;
        self.open_replay_payload(
            entry.replay,
            entry.title_zh,
            entry.title_en,
            strat,
            ScreenMode::Menu,
        );
    }

    fn open_replay_payload(
        &mut self,
        replay: Replay,
        title_zh: String,
        title_en: String,
        opponent_strategy: BotStrategy,
        return_screen: ScreenMode,
    ) {
        match ReplaySession::from_replay(
            replay,
            self.catalog,
            title_zh,
            title_en,
            opponent_strategy,
            return_screen,
        ) {
            Ok(session) => {
                if self.screen != ScreenMode::Replay {
                    self.prev_screen = self.screen;
                }
                let total = session.max_step();
                self.replay_session = Some(session);
                self.screen = ScreenMode::Replay;
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "本局回放（共 {total} 步）：[←/→]步进 [A]开启AI Coach复盘 [1-3]跳关键失误 [Esc]返回"
                    ),
                    Locale::ZhTw => format!(
                        "本局回放（共 {total} 步）：[←/→]步進 [A]開啟AI Coach複盤 [1-3]跳關鍵失誤 [Esc]返回"
                    ),
                    Locale::En => format!(
                        "Replay ({total} steps): [Lt/Rt]Step [A]Toggle AI Coach [1-3]Jump Moments [Esc]Back"
                    ),
                    Locale::Ja => format!(
                        "リプレイ（全{total}手）：[←/→]コマ送り [A]AIコーチ [1-3]分岐へ移動 [Esc]戻る"
                    ),
                };
            }
            Err(err) => {
                self.status_line = format!("回放加载失败：{err}");
            }
        }
    }

    pub fn toggle_replay_coach(&mut self) {
        let Some(session) = self.replay_session.as_mut() else {
            return;
        };
        session.coach_enabled = !session.coach_enabled;
        if session.coach_enabled {
            session.ensure_coach_loaded(self.catalog);
            if let Some(ref rep) = session.coach_report {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "AI Coach 复盘已开启：P1准确度 {:.1}%（扫描 {} 步，{} 个关键点；按 [1-3] 直跳）",
                        rep.accuracy_percent,
                        rep.scanned_moves,
                        rep.moments.len()
                    ),
                    Locale::ZhTw => format!(
                        "AI Coach 複盤已開啟：P1準確度 {:.1}%（掃描 {} 步，{} 個關鍵點；按 [1-3] 直跳）",
                        rep.accuracy_percent,
                        rep.scanned_moves,
                        rep.moments.len()
                    ),
                    Locale::En => format!(
                        "AI Coach ON: P1 Accuracy {:.1}% ({} moves, {} moments; press [1-3] to jump)",
                        rep.accuracy_percent,
                        rep.scanned_moves,
                        rep.moments.len()
                    ),
                    Locale::Ja => format!(
                        "AIコーチON：P1精度 {:.1}%（{}手解析・重要点{}件・[1-3]で移動）",
                        rep.accuracy_percent,
                        rep.scanned_moves,
                        rep.moments.len()
                    ),
                };
            } else {
                self.status_line = tr(
                    self.locale,
                    "AI Coach 已开启（按 ←/→ 切换至落牌步查看决策分析）",
                    "AI Coach ON (step with Lt/Rt to inspect decision analysis)",
                )
                .into();
            }
        } else {
            self.status_line = tr(
                self.locale,
                "已收起 AI Coach 复盘面板（按 [A] 可重新展开）",
                "AI Coach panel hidden (press [A] to reopen)",
            )
            .into();
        }
    }

    pub fn start_demo_showcase(&mut self) {
        self.match_kind = MatchKind::DemoShowcase;
        self.active_opponent_npc_id = None;
        self.active_bot_strategy = BotStrategy::Neutral;
        self.match_archived = false;
        self.pause_menu_open = false;
        self.presenter.reset();
        self.game = Game::demo_showcase();
        self.active_replay = Some(Replay::v2(
            &export_position(&self.game),
            RulesVersion::TurnDrawV1,
        ));
        self.screen = ScreenMode::Tabletop;
        self.play_state = PlayInputState::SelectCard;
        self.board_row = 1;
        self.board_col = 1;
        self.hand_cursor = 0;
        self.selected_hand = None;
        self.mulligan_marks = [false; OPENING_HAND_SIZE];
        self.show_finished_overlay = false;
        self.status_line = tr(
            self.locale,
            "8 卡样张残局 [选牌态]：←/→选手牌，Enter/1-5锁定落子，Tab/I检视棋盘，[X]AI分析，Esc对局菜单",
            "Demo [SelectCard]: Lt/Rt hand, Enter/1-5 lock card, Tab/I inspect, [X]AI, Esc match menu",
        )
        .into();
        self.refresh_tabletop_multipv();
    }

    #[cfg(test)]
    pub fn start_preset_match(&mut self, increment_seed: bool) {
        let presets = self.catalog.presets();
        if presets.is_empty() {
            self.start_demo_showcase();
            return;
        }
        let p1_idx = self.menu_p1_preset.min(presets.len() - 1);
        self.active_deck = ActiveDeckRef::Preset(p1_idx);
        let p1_cards = presets[p1_idx].cards.clone();
        self.start_match_with_p1_deck(p1_cards, MatchKind::FullPreset, increment_seed);
    }

    /// Launch a Free Battle with the active Codex custom slot (ALWAYS exempt from Career locks).
    pub fn start_custom_deck_match(&mut self, increment_seed: bool) {
        let slot = self.codex_slot.min(CUSTOM_DECK_SLOTS - 1);
        self.set_active_deck(ActiveDeckRef::Custom(slot));
        let deck = match self.validate_active_deck_structural() {
            Ok(d) => d,
            Err(msg) => {
                self.status_line = msg;
                return;
            }
        };
        self.start_match_with_p1_deck(deck, MatchKind::CustomDeck, increment_seed);
    }

    /// Launch a Free Battle using the globally selected `active_deck` (any Custom Slot 1..8 or
    /// Official Preset 1..8). ALWAYS exempt from Career Mode card collection locks!
    /// When `menu_hotseat_2p` is enabled, launches Local 2-Player Hotseat PvP instead of vs AI.
    pub fn start_active_deck_match(&mut self, increment_seed: bool) {
        if self.menu_hotseat_2p {
            self.start_hotseat_match(increment_seed);
            return;
        }
        let deck = match self.validate_active_deck_structural() {
            Ok(d) => d,
            Err(msg) => {
                self.status_line = msg;
                return;
            }
        };
        let kind = match self.active_deck {
            ActiveDeckRef::Custom(_) => MatchKind::CustomDeck,
            ActiveDeckRef::Preset(_) => MatchKind::FullPreset,
        };
        self.start_match_with_p1_deck(deck, kind, increment_seed);
    }

    /// Launch a Local 2-Player Hotseat PvP match (ALWAYS exempt from Career locks).
    /// Both P1 and P2 can freely use any of the 8 Official Presets or 8 valid Custom Deck Slots.
    pub fn start_hotseat_match(&mut self, increment_seed: bool) {
        let p1_deck = match self.validate_active_deck_structural() {
            Ok(d) => d,
            Err(msg) => {
                self.status_line = msg;
                return;
            }
        };
        let p2_deck = self.deck_cards_for(self.p2_deck);
        if validate_deck(&p2_deck, self.catalog).is_err() {
            self.status_line = tr4(
                self.locale,
                "P2 牌组尚未满 15 张或不符合构筑规则，请按 [X] 或 [←/→] 切换合法 P2 牌组",
                "P2 牌組尚未滿 15 張或不符合構築規則，請按 [X] 或 [←/→] 切換合法 P2 牌組",
                "P2 deck is incomplete/invalid (needs 15 legal cards) — press [X] or [Lt/Rt] to switch",
                "P2 デッキが不完全です（15枚必要）— [X] または [←/→] で有効なデッキを選択してください",
            )
            .into();
            return;
        }
        if increment_seed {
            self.match_seed = self.match_seed.wrapping_add(37).max(1);
        }
        let first_player = self.menu_first_player.resolve(self.match_seed);
        match create_game_with_catalog(
            [&p1_deck, &p2_deck],
            self.match_seed,
            first_player,
            RulesVersion::TurnDrawV1,
            self.catalog,
        ) {
            Ok(game) => {
                self.match_kind = MatchKind::Hotseat2P;
                self.active_opponent_npc_id = None;
                self.active_bot_strategy = BotStrategy::Neutral;
                self.match_archived = false;
                self.last_match_rewards = None;
                self.active_replay = Some(Replay::v1(
                    [&p1_deck, &p2_deck],
                    self.match_seed,
                    first_player,
                    RulesVersion::TurnDrawV1,
                ));
                self.game = game;
                self.screen = ScreenMode::Tabletop;
                self.play_state = PlayInputState::SelectCard;
                self.pause_menu_open = false;
                self.presenter.reset();
                self.board_row = 1;
                self.board_col = 0;
                self.hand_cursor = 0;
                self.selected_hand = None;
                self.mulligan_cursor = 0;
                self.mulligan_marks = [false; OPENING_HAND_SIZE];
                self.show_finished_overlay = false;
                self.hotseat_mulligan_player = Player::P1;
                self.hotseat_curtain = None;
                self.hotseat_last_revealed_player = Some(Player::P1);
                let first_tag = if first_player == Player::P1 {
                    tr4(self.locale, "P1 先手", "P1 先手", "P1 First", "P1 先攻")
                } else {
                    tr4(self.locale, "P2 先手", "P2 先手", "P2 First", "P2 先攻")
                };
                let p1_label = self.active_deck_label();
                let p2_label = self.p2_deck_label();
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "本地双人 2P · P1 起手换牌（{p1_label} vs {p2_label} · {first_tag} · Seed {}）：[Space/1-5]勾选，[Enter]确认",
                        self.match_seed
                    ),
                    Locale::ZhTw => format!(
                        "本地雙人 2P · P1 起手換牌（{p1_label} vs {p2_label} · {first_tag} · Seed {}）：[Space/1-5]勾選，[Enter]確認",
                        self.match_seed
                    ),
                    Locale::En => format!(
                        "Hotseat 2P · P1 Mulligan ({p1_label} vs {p2_label} · {first_tag} · Seed {}): [Space/1-5]Toggle, [Enter]Confirm",
                        self.match_seed
                    ),
                    Locale::Ja => format!(
                        "ローカル 2P · P1 マリガン（{p1_label} vs {p2_label}・{first_tag}・Seed {}）：[Space/1-5]選択 [Enter]決定",
                        self.match_seed
                    ),
                };
            }
            Err(err) => {
                self.status_line = format!("创建本地双人对局失败：{err}");
            }
        }
    }

    fn start_match_with_p1_deck(
        &mut self,
        p1_deck: Vec<CardId>,
        kind: MatchKind,
        increment_seed: bool,
    ) {
        let presets = self.catalog.presets();
        if presets.is_empty() {
            self.start_demo_showcase();
            return;
        }
        if increment_seed {
            self.match_seed = self.match_seed.wrapping_add(37).max(1);
        }
        let p2_idx = self.menu_p2_preset.min(presets.len() - 1);
        let p2_preset = &presets[p2_idx];
        let first_player = self.menu_first_player.resolve(self.match_seed);

        match create_game_with_catalog(
            [&p1_deck, &p2_preset.cards],
            self.match_seed,
            first_player,
            RulesVersion::TurnDrawV1,
            self.catalog,
        ) {
            Ok(game) => {
                self.match_kind = kind.clone();
                self.active_opponent_npc_id = None;
                self.active_bot_strategy = BotStrategy::Neutral;
                self.match_archived = false;
                self.last_match_rewards = None;
                self.active_replay = Some(Replay::v1(
                    [&p1_deck, &p2_preset.cards],
                    self.match_seed,
                    first_player,
                    RulesVersion::TurnDrawV1,
                ));
                self.game = game;
                self.screen = ScreenMode::Tabletop;
                self.play_state = PlayInputState::SelectCard;
                self.pause_menu_open = false;
                self.presenter.reset();
                self.board_row = 1;
                self.board_col = 0;
                self.hand_cursor = 0;
                self.selected_hand = None;
                self.mulligan_cursor = 0;
                self.mulligan_marks = [false; OPENING_HAND_SIZE];
                self.show_finished_overlay = false;
                self.hotseat_curtain = None;
                self.hotseat_last_revealed_player = None;
                self.hotseat_mulligan_player = Player::P1;
                self.active_match_uses_qbi = false;

                let mut qbi_fallback_msg: Option<String> = None;
                let mut qbi_connected_name: Option<String> = None;
                if self.p2_engine_backend != P2EngineBackend::BuiltInAi {
                    match self.ensure_qbi_connected() {
                        Ok(name) => {
                            self.active_match_uses_qbi = true;
                            qbi_connected_name = Some(name);
                        }
                        Err(err) => {
                            self.fallback_qbi_to_builtin(&err);
                            qbi_fallback_msg = Some(self.status_line.clone());
                        }
                    }
                }

                let first_tag = if first_player == Player::P1 {
                    tr(self.locale, "P1 先手", "P1 First")
                } else {
                    tr(self.locale, "AI 先手", "AI First")
                };
                let p1_label = self.active_deck_label();
                let diff_tag = if let Some(ref name) = qbi_connected_name {
                    format!("QBI:{name}")
                } else {
                    difficulty_label(self.ai_difficulty, self.locale).to_string()
                };
                if let Some(msg) = qbi_fallback_msg {
                    self.status_line = msg;
                } else {
                    self.status_line = match self.locale {
                        Locale::ZhCn => format!(
                            "开局换牌（{p1_label} vs {}[{diff_tag}] · {first_tag} · Seed {}）：[Space/1-5]勾选，[Enter]开局",
                            p2_preset.name, self.match_seed
                        ),
                        Locale::ZhTw => format!(
                            "開局換牌（{p1_label} vs {}[{diff_tag}] · {first_tag} · Seed {}）：[Space/1-5]勾選，[Enter]開局",
                            p2_preset.name, self.match_seed
                        ),
                        Locale::En => format!(
                            "Mulligan ({p1_label} vs {}[{diff_tag}] · {first_tag} · Seed {}): [Space/1-5]Toggle, [Enter]Confirm",
                            p2_preset.id, self.match_seed
                        ),
                        Locale::Ja => format!(
                            "マリガン（{p1_label} vs {}[{diff_tag}]・{first_tag}・Seed {}）：[Space/1-5]選択 [Enter]開始",
                            p2_preset.id, self.match_seed
                        ),
                    };
                }
            }
            Err(err) => {
                self.status_line = format!("创建对局失败：{err}");
            }
        }
    }

    /// Launch a World Tour Challenger or Shadowblood Queen Boss battle.
    pub fn start_tour_match(&mut self, npc_id: &str, increment_seed: bool) {
        let Some(challenger) = tour_find_by_npc_id(npc_id) else {
            return;
        };
        // Enforce sequential region & Boss unlock ladder in Career Mode (Decision 1.A)
        if self.career_mode {
            let unlocked = if challenger.is_boss() {
                is_boss_unlocked(&self.career_progress)
            } else {
                is_region_unlocked(&self.career_progress, challenger.region())
            };
            if !unlocked {
                let stage = CareerCatalog::embedded().region_stage(if challenger.is_boss() {
                    qbt_core::BOSS_PROGRESSION_REGION_ID
                } else {
                    challenger.region()
                });
                let rank_now = self.blood_rank().rank;
                let def_now = self.career_progress.defeated_challenger_count();
                self.status_line = if let Some(st) = stage {
                    match self.locale {
                        Locale::ZhCn => format!(
                            "生涯模式尚未解锁「{}」：需猎血者 Lv.{} 且击败 {} 位牌手（当前 Lv.{rank_now} · {def_now} 胜）",
                            st.name(self.locale),
                            st.min_rank,
                            st.min_defeated
                        ),
                        Locale::ZhTw => format!(
                            "生涯模式尚未解鎖「{}」：需獵血者 Lv.{} 且擊敗 {} 位牌手（目前 Lv.{rank_now} · {def_now} 勝）",
                            st.name(self.locale),
                            st.min_rank,
                            st.min_defeated
                        ),
                        Locale::En => format!(
                            "Career Locked \"{}\": requires Rank {} & {} wins (now Rank {rank_now} · {def_now} wins)",
                            st.name(self.locale),
                            st.min_rank,
                            st.min_defeated
                        ),
                        Locale::Ja => format!(
                            "キャリア未解放「{}」：ランク{}＆{}勝が必要（現在 Lv.{rank_now}・{def_now}勝）",
                            st.name(self.locale),
                            st.min_rank,
                            st.min_defeated
                        ),
                    }
                } else {
                    tr(
                        self.locale,
                        "生涯模式该区域尚未解锁（可回大厅按 [Tab] 切换自由模式）",
                        "Region locked in Career Mode (press [Tab] in Lobby for Free Play)",
                    )
                    .into()
                };
                return;
            }
        }

        let p1_deck = match self.validate_active_deck_for_battle() {
            Ok(d) => d,
            Err(msg) => {
                self.status_line = msg;
                return;
            }
        };

        if increment_seed {
            self.match_seed = self.match_seed.wrapping_add(37).max(1);
        }
        let first_player = self.menu_first_player.resolve(self.match_seed);

        let setup_res: Result<(Game, Replay), String> = match challenger {
            TourEntry::Boss(boss) => create_boss_opening_position_with_catalog(
                boss,
                &p1_deck,
                self.match_seed,
                first_player,
                RulesVersion::TurnDrawV1,
                self.catalog,
            )
            .and_then(|pos| {
                let game =
                    create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, self.catalog)?;
                let replay = Replay::v2(&pos, RulesVersion::TurnDrawV1);
                Ok((game, replay))
            })
            .map_err(|e| e.to_string()),
            TourEntry::Challenger(npc) => create_game_with_catalog(
                [&p1_deck, &npc.deck],
                self.match_seed,
                first_player,
                RulesVersion::TurnDrawV1,
                self.catalog,
            )
            .map(|game| {
                let replay = Replay::v1(
                    [&p1_deck, &npc.deck],
                    self.match_seed,
                    first_player,
                    RulesVersion::TurnDrawV1,
                );
                (game, replay)
            })
            .map_err(|e| e.to_string()),
        };

        match setup_res {
            Ok((game, replay)) => {
                let npc_id_owned = challenger.npc_id().to_string();
                let is_boss = challenger.is_boss();
                self.match_kind = MatchKind::WorldTour {
                    npc_id: npc_id_owned.clone(),
                    is_boss,
                };
                self.active_opponent_npc_id = Some(npc_id_owned);
                self.active_bot_strategy = challenger.bot_strategy();
                self.match_archived = false;
                self.last_match_rewards = None;
                self.active_replay = Some(replay);
                self.game = game;
                self.screen = ScreenMode::Tabletop;
                self.play_state = PlayInputState::SelectCard;
                self.pause_menu_open = false;
                self.presenter.reset();
                self.board_row = 1;
                self.board_col = 0;
                self.hand_cursor = 0;
                self.selected_hand = None;
                self.mulligan_cursor = 0;
                self.mulligan_marks = [false; OPENING_HAND_SIZE];
                self.show_finished_overlay = false;
                self.hotseat_curtain = None;
                self.hotseat_last_revealed_player = None;
                self.hotseat_mulligan_player = Player::P1;

                let opp_name = challenger.display_name(self.locale);
                let diff_tag = difficulty_label(self.ai_difficulty, self.locale);
                self.status_line = if is_boss {
                    match self.locale {
                        Locale::ZhCn => format!(
                            "★ 终极 Boss 战：{opp_name} [{diff_tag}]（B5 已预置 #145 血之女王）— 换牌后开战！"
                        ),
                        Locale::ZhTw => format!(
                            "★ 終極 Boss 戰：{opp_name} [{diff_tag}]（B5 已預置 #145 血之女王）— 換牌後開戰！"
                        ),
                        Locale::En => format!(
                            "★ Boss Battle: {opp_name} [{diff_tag}] (#145 pre-placed on B5) — Mulligan to begin!"
                        ),
                        Locale::Ja => format!(
                            "★ 最終ボス戦：{opp_name} [{diff_tag}]（B5に#145配置済）— マリガンして開始！"
                        ),
                    }
                } else {
                    match self.locale {
                        Locale::ZhCn => format!(
                            "世界巡回战：vs {opp_name} ({} · {diff_tag}) — [Space/1-5]换牌 [Enter]开局",
                            challenger.strategy_name()
                        ),
                        Locale::ZhTw => format!(
                            "世界巡迴戰：vs {opp_name} ({} · {diff_tag}) — [Space/1-5]換牌 [Enter]開局",
                            challenger.strategy_name()
                        ),
                        Locale::En => format!(
                            "World Tour: vs {opp_name} ({} · {diff_tag}) — [Space/1-5]Mulligan [Enter]Confirm",
                            challenger.strategy_name()
                        ),
                        Locale::Ja => format!(
                            "ワールドツアー：vs {opp_name} ({}・{diff_tag}) — [Space/1-5]マリガン [Enter]開始",
                            challenger.strategy_name()
                        ),
                    }
                };
            }
            Err(err) => {
                self.status_line = format!("世界巡回开局失败：{err}");
            }
        }
    }

    pub fn active_opponent_display_name(&self) -> String {
        match &self.match_kind {
            MatchKind::Hotseat2P => {
                return format!("P2 ({})", self.p2_deck_label());
            }
            MatchKind::Tournament { round, .. } => {
                if let Some(spec) = TournamentCatalog::embedded().round(*round) {
                    return spec.opponent_name(self.locale).to_string();
                }
            }
            MatchKind::GoldSaucerChallenge { challenge_id } => {
                if let Some(ch) = GoldSaucerCatalog::embedded().challenge(challenge_id) {
                    return ch.opponent_name(self.locale).to_string();
                }
            }
            MatchKind::GoldSaucerSurvival {
                challenge_id,
                round,
            } => {
                if let Some(spec) = GoldSaucerCatalog::embedded()
                    .survival(challenge_id)
                    .and_then(|s| s.round(*round))
                {
                    return spec.opponent_name(self.locale).to_string();
                }
            }
            MatchKind::DailyChallenge { date_yyyymmdd, .. } => {
                if let Ok(spec) = generate_daily_challenge(*date_yyyymmdd) {
                    return spec.opponent_name(self.locale).to_string();
                }
            }
            MatchKind::MakoDraft { .. } => {
                if let Some(opp) = self
                    .draft_session
                    .as_ref()
                    .and_then(|s| s.current_opponent())
                {
                    return opp.name(self.locale).to_string();
                }
            }
            _ => {}
        }
        if let Some(ref npc_id) = self.active_opponent_npc_id
            && let Some(ch) = tour_find_by_npc_id(npc_id)
        {
            return ch.display_name(self.locale).to_string();
        }
        if self.is_qbi_match() {
            return self.p2_engine_label();
        }
        self.current_p2_preset_name().to_string()
    }

    fn current_match_titles(&self) -> (String, String) {
        match &self.match_kind {
            MatchKind::DemoShowcase => ("8卡样张残局".into(), "Demo Showcase".into()),
            MatchKind::Hotseat2P => (
                format!(
                    "本地双人 2P：{} vs {}",
                    self.deck_label_for(self.active_deck, Locale::ZhCn),
                    self.deck_label_for(self.p2_deck, Locale::ZhCn)
                ),
                format!(
                    "Hotseat 2P: {} vs {}",
                    self.deck_label_for(self.active_deck, Locale::En),
                    self.deck_label_for(self.p2_deck, Locale::En)
                ),
            ),
            MatchKind::CustomDeck | MatchKind::FullPreset => (
                format!(
                    "{} vs {}",
                    self.deck_label_for(self.active_deck, Locale::ZhCn),
                    self.current_p2_preset_name()
                ),
                format!(
                    "{} vs {}",
                    self.deck_label_for(self.active_deck, Locale::En),
                    self.current_p2_preset_name()
                ),
            ),
            MatchKind::WorldTour { npc_id, is_boss } => {
                if let Some(ch) = tour_find_by_npc_id(npc_id) {
                    if *is_boss {
                        (
                            format!("★ Boss战 vs {}", ch.name_zh()),
                            format!("★ Boss vs {}", ch.name_en()),
                        )
                    } else {
                        (
                            format!("巡回战 vs {}", ch.name_zh()),
                            format!("Tour vs {}", ch.name_en()),
                        )
                    }
                } else {
                    (format!("巡回战 vs {npc_id}"), format!("Tour vs {npc_id}"))
                }
            }
            MatchKind::Tournament { round, .. } => {
                if let Some(spec) = TournamentCatalog::embedded().round(*round) {
                    (
                        format!(
                            "神罗号 R{} vs {}",
                            spec.round,
                            spec.opponent_name(Locale::ZhCn)
                        ),
                        format!(
                            "Shinra-8 R{} vs {}",
                            spec.round,
                            spec.opponent_name(Locale::En)
                        ),
                    )
                } else {
                    (
                        format!("神罗号锦标赛 R{round}"),
                        format!("Shinra-8 R{round}"),
                    )
                }
            }
            MatchKind::GoldSaucerChallenge { challenge_id } => {
                if let Some(ch) = GoldSaucerCatalog::embedded().challenge(challenge_id) {
                    (
                        format!("金碟挑战·{}", ch.name(Locale::ZhCn)),
                        format!("Gold Saucer: {}", ch.name(Locale::En)),
                    )
                } else {
                    (
                        format!("金碟挑战 {challenge_id}"),
                        format!("Gold Saucer {challenge_id}"),
                    )
                }
            }
            MatchKind::GoldSaucerSurvival {
                challenge_id,
                round,
            } => {
                if let Some(surv) = GoldSaucerCatalog::embedded().survival(challenge_id) {
                    (
                        format!("金碟生存·{} R{round}", surv.name(Locale::ZhCn)),
                        format!("Survival: {} R{round}", surv.name(Locale::En)),
                    )
                } else {
                    (
                        format!("金碟生存 {challenge_id} R{round}"),
                        format!("Survival {challenge_id} R{round}"),
                    )
                }
            }
            MatchKind::DailyChallenge { date_yyyymmdd, .. } => {
                let d = format_daily_date(*date_yyyymmdd);
                (format!("每日挑战 {d}"), format!("Daily Challenge {d}"))
            }
            MatchKind::MakoDraft { match_index } => (
                format!("魔晄轮抽 第{match_index}战"),
                format!("Mako Draft Match #{match_index}"),
            ),
        }
    }

    fn on_match_finished(&mut self) {
        self.show_finished_overlay = true;
        let score = score_breakdown_with_catalog(&self.game, self.catalog);
        let p1_won = score.winner == Some(Player::P1);
        let mut extra_zh = String::new();
        let mut extra_en = String::new();

        if !self.match_archived {
            let mut rewards = MatchRewardSummary::default();
            match self.match_kind.clone() {
                MatchKind::WorldTour { npc_id, .. } => {
                    if p1_won {
                        let diff = to_challenger_difficulty(self.ai_difficulty);
                        self.storage.mark_challenger_defeated(&npc_id);
                        rewards = self.apply_career_update(|p| {
                            p.record_challenger_win(
                                &npc_id,
                                diff,
                                score.scores[0],
                                score.scores[1],
                            );
                        });
                        extra_zh = " ★已记录击败！".into();
                        extra_en = " ★Victory saved!".into();
                    }
                }
                MatchKind::GoldSaucerChallenge { challenge_id } => {
                    if p1_won {
                        rewards = self.apply_career_update(|p| {
                            p.record_gold_saucer_win(
                                &challenge_id,
                                score.scores[0],
                                score.scores[1],
                            );
                        });
                        extra_zh = " ★金碟挑战达成！".into();
                        extra_en = " ★Challenge cleared!".into();
                    }
                }
                MatchKind::Tournament { .. } => {
                    if let Some(snap) = self.tournament_session.as_ref().map(|s| s.snapshot()) {
                        if matches!(
                            snap.status,
                            TournamentStatus::Champion
                                | TournamentStatus::ExhibitionCleared
                                | TournamentStatus::Eliminated
                        ) {
                            rewards = self.apply_career_update(|p| {
                                p.record_tournament_run(
                                    snap.wins,
                                    snap.championship_won,
                                    snap.exhibition_cleared,
                                );
                            });
                        }
                        rewards.tournament_round_won = snap.round_won;
                        rewards.tournament_status = Some(snap.status);
                        rewards.tournament_can_retry = snap.can_retry;
                        rewards.tournament_can_advance = snap.can_advance;
                        rewards.tournament_can_exhibition = snap.can_start_exhibition;
                    }
                }
                MatchKind::GoldSaucerSurvival { challenge_id, .. } => {
                    if let Some(snap) = self.survival_session.as_ref().map(|s| s.snapshot()) {
                        let rounds_cleared = snap.round_scores.len();
                        let bonus_earned = snap
                            .round_scores
                            .last()
                            .is_some_and(|r| r.bonus_draw_earned);
                        if snap.status.is_finished() {
                            rewards = self.apply_career_update(|p| {
                                p.record_survival_run(
                                    &challenge_id,
                                    snap.status,
                                    snap.cumulative_player_score,
                                    rounds_cleared,
                                );
                            });
                        }
                        rewards.survival_medal = snap.status.medal();
                        rewards.survival_status = Some(snap.status);
                        rewards.survival_cumulative =
                            Some((snap.cumulative_player_score, snap.cumulative_opponent_score));
                        rewards.survival_bonus_earned = bonus_earned;
                        rewards.survival_can_advance = snap.can_advance;
                    }
                }
                MatchKind::DailyChallenge { date_yyyymmdd, .. } => {
                    let medal = generate_daily_challenge(date_yyyymmdd)
                        .ok()
                        .and_then(|spec| {
                            evaluate_daily_medal(p1_won, score.scores[0], spec.targets)
                        });
                    let (_rec, is_new_best) = self.storage.record_daily_attempt(
                        date_yyyymmdd,
                        p1_won,
                        score.scores[0],
                        score.scores[1],
                        medal,
                    );
                    rewards.daily_date = Some(date_yyyymmdd);
                    rewards.daily_medal = medal;
                    rewards.daily_is_new_best = is_new_best;
                    if p1_won {
                        extra_zh = " ★每日挑战通关！".into();
                        extra_en = " ★Daily cleared!".into();
                    }
                }
                MatchKind::MakoDraft { .. } => {
                    if let Some(sess) = self.draft_session.as_mut() {
                        if !sess.snapshot().match_settled {
                            let _ = sess.record_external_match_result(
                                score.scores[0],
                                score.scores[1],
                                score.winner,
                            );
                        }
                        let snap = sess.snapshot();
                        let saved = sess.clone();
                        self.storage.set_active_draft(Some(saved));
                        if snap.status.is_finished() {
                            self.storage.record_draft_run_finished(
                                snap.status == DraftStatus::Cleared,
                                snap.wins,
                                snap.best_score,
                            );
                        }
                        rewards.draft_record = Some((snap.wins, snap.losses));
                        rewards.draft_status = Some(snap.status);
                        rewards.draft_can_advance = snap.can_start_next_match;
                        if snap.status == DraftStatus::Cleared {
                            extra_zh = " ★魔晄轮抽 5 胜制霸！".into();
                            extra_en = " ★Mako Draft 5-Win Clear!".into();
                        }
                    }
                }
                _ => {}
            }

            if let Some(line) = self.active_opponent_banter_result(p1_won) {
                rewards.banter_speaker = Some(self.active_opponent_display_name());
                rewards.banter_line = Some(line.to_string());
            }
            if !rewards.newly_unlocked.is_empty() {
                let n = rewards.newly_unlocked.len();
                extra_zh.push_str(&format!(" ★解锁 {n} 种新卡！"));
                extra_en.push_str(&format!(" ★{n} new cards!"));
            }
            if rewards.rank_up
                && let Some(ref nr) = rewards.new_rank
            {
                extra_zh.push_str(&format!(
                    " ★升段 Lv.{} {}！",
                    nr.rank,
                    nr.title(Locale::ZhCn)
                ));
                extra_en.push_str(&format!(
                    " ★Rank Up Lv.{} {}!",
                    nr.rank,
                    nr.title(Locale::En)
                ));
            }
            self.last_match_rewards = Some(rewards);

            if let Some(replay) = self.active_replay.clone() {
                let (title_zh, title_en) = self.current_match_titles();
                let step_count = replay.commands.len();
                self.storage.record_replay(SavedReplay {
                    id: 0,
                    title_zh,
                    title_en,
                    p1_score: score.scores[0],
                    p2_score: score.scores[1],
                    winner: score.winner,
                    opponent_npc_id: self.active_opponent_npc_id.clone(),
                    step_count,
                    replay,
                });
            }
            self.match_archived = true;
        }

        self.status_line = match self.locale {
            Locale::ZhCn => {
                format!("对局结束！{extra_zh} [Enter]继续/重赛 [V]回放与AI Coach [H/Esc]返回")
            }
            Locale::ZhTw => {
                format!("對局結束！{extra_zh} [Enter]繼續/重賽 [V]回放與AI Coach [H/Esc]返回")
            }
            Locale::En => format!(
                "Match finished!{extra_en} [Enter]Continue/Rematch [V]Replay & Coach [H/Esc]Back"
            ),
            Locale::Ja => {
                format!("対戦終了！{extra_en} [Enter]続行/再戦 [V]リプレイ＆AIコーチ [H/Esc]戻る")
            }
        };
    }

    fn rematch_current_kind(&mut self, increment_seed: bool) {
        match self.match_kind.clone() {
            MatchKind::DemoShowcase => self.start_demo_showcase(),
            MatchKind::Hotseat2P => self.start_hotseat_match(increment_seed),
            MatchKind::CustomDeck | MatchKind::FullPreset => {
                self.start_active_deck_match(increment_seed)
            }
            MatchKind::WorldTour { npc_id, .. } => self.start_tour_match(&npc_id, increment_seed),
            MatchKind::Tournament { .. } => self.resume_or_advance_tournament(),
            MatchKind::GoldSaucerChallenge { challenge_id } => {
                self.start_gold_saucer_challenge(&challenge_id, increment_seed)
            }
            MatchKind::GoldSaucerSurvival { .. } => self.resume_or_advance_survival(),
            MatchKind::DailyChallenge {
                date_yyyymmdd,
                use_shared_deck,
            } => self.start_daily_challenge(date_yyyymmdd, use_shared_deck),
            MatchKind::MakoDraft { .. } => {
                if self
                    .draft_session
                    .as_ref()
                    .is_some_and(|s| s.snapshot().can_start_next_match)
                {
                    self.draft_primary_action();
                } else {
                    self.open_draft();
                }
            }
        }
    }

    /// Indices into `PuzzleCatalog::embedded().all()` matching current chapter filter.
    pub fn carnival_filtered_indices(&self) -> Vec<usize> {
        PuzzleCatalog::embedded()
            .all()
            .iter()
            .enumerate()
            .filter(|(_, p)| self.carnival_filter.matches(p.chapter))
            .map(|(i, _)| i)
            .collect()
    }

    pub fn carnival_start_selected(&mut self) {
        let filtered = self.carnival_filtered_indices();
        let Some(&p_idx) = filtered.get(self.carnival_cursor.min(filtered.len().saturating_sub(1)))
        else {
            return;
        };
        let def = PuzzleCatalog::embedded().all()[p_idx].clone();
        self.carnival_start_puzzle(def, false);
    }

    pub fn carnival_start_puzzle(&mut self, def: PuzzleDefinition, is_custom: bool) {
        let title = if is_custom {
            def.english_title.clone().unwrap_or_else(|| def.id.clone())
        } else {
            PuzzleCatalog::embedded()
                .title(&def.id, self.locale)
                .to_string()
        };
        match CarnivalPlayState::new(def, is_custom, self.catalog) {
            Ok(state) => {
                self.carnival_play = Some(state);
                self.carnival_view = CarnivalView::Play;
                self.carnival_import_mode = false;
                self.last_carnival_rewards = None;
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "残局「{title}」：按 [1-7] 选牌，方向键落子，[H] 求解提示，[R] 秒重开，[E] 导出 QBP1-"
                    ),
                    Locale::ZhTw => format!(
                        "殘局「{title}」：按 [1-7] 選牌，方向鍵落子，[H] 求解提示，[R] 秒重開，[E] 匯出 QBP1-"
                    ),
                    Locale::En => format!(
                        "Puzzle \"{title}\": [1-7] select, arrows+Enter play, [H] hint, [R] retry, [E] QBP1-"
                    ),
                    Locale::Ja => format!(
                        "パズル「{title}」：[1-7]選択、矢印+Enter配置、[H]ヒント、[R]リトライ、[E]QBP1出力"
                    ),
                };
            }
            Err(err) => {
                self.status_line = format!("无法启动残局：{err}");
            }
        }
    }

    pub fn carnival_retry(&mut self) {
        let Some(play) = self.carnival_play.as_mut() else {
            return;
        };
        play.session.retry_with_catalog(self.catalog);
        play.hint_move = None;
        play.hint_text = None;
        play.hand_cursor = 0;
        play.selected_hand = None;
        play.play_state = PlayInputState::SelectCard;
        self.pause_menu_open = false;
        self.status_line = tr(
            self.locale,
            "已秒速重置当前残局局面！←/→选手牌 · Enter/1-7锁定落子",
            "Puzzle reset! Lt/Rt hand · Enter/1-7 lock card",
        )
        .into();
    }

    pub fn carnival_finish(&mut self) {
        let Some(play) = self.carnival_play.as_mut() else {
            return;
        };
        if let Ok(snap) = play.session.finish_with_catalog(self.catalog) {
            play.hint_move = None;
            let puzzle_id = play.def.id.clone();
            let is_custom = play.is_custom;
            if snap
                .result
                .as_ref()
                .is_some_and(|r| r.status == PuzzleStatus::Passed)
            {
                let p1_score = snap.score.scores[0];
                let p2_score = snap.score.scores[1];
                if !is_custom {
                    self.storage.mark_puzzle_cleared(&puzzle_id);
                    let rewards = self.apply_career_update(|p| {
                        p.record_carnival_clear(&puzzle_id, p1_score, p2_score);
                    });
                    self.last_carnival_rewards = Some(rewards);
                } else {
                    self.last_carnival_rewards = None;
                }
                self.status_line = tr(
                    self.locale,
                    "★ 恭喜通关！已保存通关标记 — [N] 下一关  [R] 重玩  [Esc] 返回目录",
                    "★ Puzzle Cleared! Progress saved — [N] Next  [R] Retry  [Esc] List",
                )
                .into();
            } else {
                self.last_carnival_rewards = None;
                self.status_line = tr(
                    self.locale,
                    "未达到获胜分数（需己方总分严格大于对手）— 按 [R] 秒重开或 [H] 求提示",
                    "Did not beat opponent score — press [R] to retry or [H] for solver hint",
                )
                .into();
            }
        }
    }

    pub fn carnival_compute_hint(&mut self) {
        let Some(play) = self.carnival_play.as_mut() else {
            return;
        };
        let snap = play.session.snapshot_with_catalog(self.catalog);
        if snap.phase != Phase::Playing {
            return;
        }
        if snap.score.winner == Some(Player::P1) {
            play.hint_move = None;
            let msg = tr(
                self.locale,
                "当前分数已领先！直接按 [P] 结算即可通关",
                "Already ahead! Press [P] now to finish and win",
            )
            .to_string();
            play.hint_text = Some(msg.clone());
            self.status_line = msg;
            return;
        }

        let live_def = play.live_solver_definition();
        match verify_puzzle_solvable(&live_def, self.catalog, 12_000) {
            Ok(res) if res.solvable => {
                if let Some(first) = res.winning_moves.as_ref().and_then(|v| v.first()).copied() {
                    let card_name = localized_card_name(self.catalog, first.card_id, self.locale);
                    let steps_left = res.winning_moves.as_ref().map(|v| v.len()).unwrap_or(1);
                    let msg = match self.locale {
                        Locale::ZhCn => format!(
                            "建议落子：{card_name} → (R{}, C{})（剩 {steps_left} 步可胜 · 探索 {} 态）",
                            first.row + 1,
                            first.col + 1,
                            res.explored_states
                        ),
                        Locale::ZhTw => format!(
                            "建議落子：{card_name} → (R{}, C{})（剩 {steps_left} 步可勝 · 探索 {} 態）",
                            first.row + 1,
                            first.col + 1,
                            res.explored_states
                        ),
                        Locale::En => format!(
                            "Next winning move: {card_name} -> (R{}, C{}) ({steps_left} steps to win)",
                            first.row + 1,
                            first.col + 1,
                        ),
                        Locale::Ja => format!(
                            "推奨手：{card_name} → (R{}, C{})（残り{steps_left}手で勝利）",
                            first.row + 1,
                            first.col + 1,
                        ),
                    };
                    play.hint_move = Some(first);
                    play.hint_text = Some(msg.clone());
                    // Auto-aim cursor & select matching hand slot for convenience
                    if let Some(idx) = play.session.game().hands[0]
                        .iter()
                        .position(|&id| id == first.card_id)
                    {
                        play.selected_hand = Some(idx);
                        play.hand_cursor = idx;
                    }
                    play.board_row = first.row;
                    play.board_col = first.col;
                    play.play_state = PlayInputState::PlaceCard;
                    self.status_line = msg;
                }
            }
            Ok(res) => {
                play.hint_move = None;
                let msg = match self.locale {
                    Locale::ZhCn => format!(
                        "当前残局分支在 {} 态内无解，建议按 [R] 重开再按 [H]",
                        res.explored_states
                    ),
                    Locale::ZhTw => format!(
                        "目前殘局分支在 {} 態內無解，建議按 [R] 重開再按 [H]",
                        res.explored_states
                    ),
                    Locale::En => format!(
                        "No winning line found from here ({} states) — press [R] to retry",
                        res.explored_states
                    ),
                    Locale::Ja => format!(
                        "現在の局面から勝利手順なし（{}探索）— [R] でリトライしてください",
                        res.explored_states
                    ),
                };
                play.hint_text = Some(msg.clone());
                self.status_line = msg;
            }
            Err(err) => {
                self.status_line = format!("求解提示不可用：{err}");
            }
        }
    }

    pub fn carnival_export_qbp1(&mut self) {
        let Some(play) = self.carnival_play.as_mut() else {
            return;
        };
        let title = if play.is_custom {
            play.def
                .english_title
                .clone()
                .unwrap_or_else(|| play.def.id.clone())
        } else {
            PuzzleCatalog::embedded()
                .title(&play.def.id, self.locale)
                .to_string()
        };
        let spec = play.to_custom_spec(&title);
        match encode_puzzle_code_with_catalog(&spec, self.catalog) {
            Ok(code) => {
                #[cfg(not(test))]
                {
                    let osc = format_osc52_clipboard(&code);
                    let mut out = std::io::stdout();
                    let _ = out.write_all(osc.as_bytes());
                    let _ = out.flush();
                }
                #[cfg(test)]
                {
                    let _ = format_osc52_clipboard(&code);
                }
                play.last_export_code = Some(code.clone());
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("已导出并 OSC 52 复制残局码：{code}"),
                    Locale::ZhTw => format!("已匯出並 OSC 52 複製殘局碼：{code}"),
                    Locale::En => format!("Exported QBP1- code (OSC 52): {code}"),
                    Locale::Ja => format!("QBP1-コードを出力しました（OSC 52）：{code}"),
                };
            }
            Err(err) => {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("无法导出 QBP1- 残局码：{err}"),
                    Locale::ZhTw => format!("無法匯出 QBP1- 殘局碼：{err}"),
                    Locale::En => format!("Cannot export QBP1- code: {err}"),
                    Locale::Ja => format!("QBP1-コードの出力に失敗：{err}"),
                };
            }
        }
    }

    pub fn carnival_import_qbp1(&mut self, raw: &str) {
        match decode_puzzle_code_with_catalog(raw.trim(), self.catalog) {
            Ok(decoded) => {
                self.carnival_start_puzzle(decoded.puzzle, true);
                self.status_line = match self.locale {
                    Locale::ZhCn => {
                        format!("已导入 QBP1- 自定义残局「{}」！", decoded.spec.title)
                    }
                    Locale::ZhTw => {
                        format!("已匯入 QBP1- 自訂殘局「{}」！", decoded.spec.title)
                    }
                    Locale::En => {
                        format!("Imported QBP1- custom puzzle \"{}\"!", decoded.spec.title)
                    }
                    Locale::Ja => {
                        format!("QBP1-パズル「{}」を読み込みました！", decoded.spec.title)
                    }
                };
            }
            Err(err) => {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("导入 QBP1- 失败：{err}"),
                    Locale::ZhTw => format!("匯入 QBP1- 失敗：{err}"),
                    Locale::En => format!("Failed to import QBP1-: {err}"),
                    Locale::Ja => format!("QBP1-読み込み失敗：{err}"),
                };
            }
        }
    }

    fn carnival_play_selected(&mut self, row: usize, col: usize) {
        let Some(play) = self.carnival_play.as_mut() else {
            return;
        };
        let Some(hand_idx) = play.selected_hand else {
            self.status_line = tr(
                self.locale,
                "请先按 [1]-[7] 选择一张固定手牌",
                "Select a fixed hand card with [1]-[7] first",
            )
            .into();
            return;
        };
        let Some(&card_id) = play.session.game().hands[0].get(hand_idx) else {
            return;
        };
        let mv = PuzzleMove {
            hand_index: hand_idx,
            card_id,
            row,
            col,
        };
        match play.session.play_with_catalog(mv, self.catalog) {
            Ok(snap) => {
                play.hint_move = None;
                play.hint_text = None;
                let rem = play.session.game().hands[0].len();
                play.selected_hand = None;
                play.play_state = PlayInputState::SelectCard;
                if rem == 0 {
                    play.hand_cursor = 0;
                } else {
                    play.hand_cursor = play.hand_cursor.min(rem - 1);
                }

                let legal_count = play.session.moves_with_catalog(self.catalog).len();
                if legal_count == 0 && snap.phase == Phase::Playing {
                    // Auto-finish when no legal placements remain
                    self.carnival_finish();
                } else if snap.score.winner == Some(Player::P1) {
                    self.status_line = tr(
                        self.locale,
                        "★ 已达成领先分数！可继续出牌或直接按 [P] 结算通关",
                        "★ Leading! Play more cards or press [P] to finish and clear",
                    )
                    .into();
                } else {
                    self.status_line = match self.locale {
                        Locale::ZhCn => format!(
                            "已落牌 {} → (R{}, C{})，剩余手牌 {rem} 张",
                            self.card_name(card_id),
                            row + 1,
                            col + 1
                        ),
                        Locale::ZhTw => format!(
                            "已落牌 {} → (R{}, C{})，剩餘手牌 {rem} 張",
                            self.card_name(card_id),
                            row + 1,
                            col + 1
                        ),
                        Locale::En => format!(
                            "Played {} -> (R{}, C{}), {rem} cards left",
                            self.card_name(card_id),
                            row + 1,
                            col + 1
                        ),
                        Locale::Ja => format!(
                            "{} を配置 → (R{}, C{})、残り手札 {rem} 枚",
                            self.card_name(card_id),
                            row + 1,
                            col + 1
                        ),
                    };
                }
            }
            Err(err) => {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("残局非法落子：{err}"),
                    Locale::ZhTw => format!("殘局非法落子：{err}"),
                    Locale::En => format!("Illegal puzzle move: {err}"),
                    Locale::Ja => format!("配置できません：{err}"),
                };
            }
        }
    }

    pub fn carnival_next_puzzle(&mut self) {
        let filtered = self.carnival_filtered_indices();
        if filtered.is_empty() {
            return;
        }
        self.carnival_cursor = (self.carnival_cursor + 1) % filtered.len();
        self.carnival_start_selected();
    }

    /// Indices into `ChallengerCatalog::embedded()` (`challengers` followed by `bosses`)
    /// matching current region filter tab.
    pub fn tour_filtered_indices(&self) -> Vec<usize> {
        let tab_id = tour_tab_id(self.tour_region_idx);
        (0..tour_total_entries())
            .filter(|&idx| {
                let Some(c) = tour_entry(idx) else {
                    return false;
                };
                if tab_id == "all" {
                    true
                } else if tab_id == "boss" {
                    c.is_boss()
                } else {
                    c.region() == tab_id
                }
            })
            .collect()
    }

    fn sync_tour_difficulty_default(&mut self) {
        let filtered = self.tour_filtered_indices();
        if filtered.is_empty() {
            self.tour_cursor = 0;
            return;
        }
        if self.tour_cursor >= filtered.len() {
            self.tour_cursor = 0;
        }
        let idx = filtered[self.tour_cursor];
        if let Some(ch) = tour_entry(idx) {
            self.ai_difficulty = ch.difficulty_default();
        }
    }

    pub fn tour_start_selected(&mut self) {
        let filtered = self.tour_filtered_indices();
        let Some(&idx) = filtered.get(self.tour_cursor.min(filtered.len().saturating_sub(1)))
        else {
            return;
        };
        if let Some(ch) = tour_entry(idx) {
            let npc_id = ch.npc_id().to_string();
            self.start_tour_match(&npc_id, true);
        }
    }

    pub fn current_p2_preset_name(&self) -> &str {
        self.catalog
            .presets()
            .get(self.menu_p2_preset)
            .map(|p| p.name.as_str())
            .unwrap_or("摧毁与替换")
    }

    /// Return filtered and sorted catalog card IDs for Codex browsing.
    pub fn codex_filtered_ids(&self) -> Vec<CardId> {
        let q = self.codex_search.trim().to_ascii_lowercase();
        let q_num: Option<u16> = q.strip_prefix('#').unwrap_or(&q).parse().ok();

        self.catalog
            .all_cards()
            .filter(|card| self.codex_filter.matches(card))
            .filter(|card| {
                if q.is_empty() {
                    return true;
                }
                if let Some(num) = q_num
                    && card.id == num
                {
                    return true;
                }
                let id_str = format!("{:03}", card.id);
                id_str.contains(&q)
                    || card.name.to_ascii_lowercase().contains(&q)
                    || card.short_name.to_ascii_lowercase().contains(&q)
                    || card.name_zh.to_lowercase().contains(&q)
                    || card
                        .localized_name(Locale::ZhTw)
                        .to_lowercase()
                        .contains(&q)
                    || card.localized_name(Locale::Ja).to_lowercase().contains(&q)
            })
            .map(|c| c.id)
            .collect()
    }

    /// Return grouped custom deck entries `(card_id, copy_count)` sorted by cost then ID.
    pub fn codex_grouped_deck(&self) -> Vec<(CardId, usize)> {
        let mut counts = std::collections::BTreeMap::<CardId, usize>::new();
        for &id in self.current_codex_deck() {
            *counts.entry(id).or_insert(0) += 1;
        }
        let mut list: Vec<(CardId, usize)> = counts.into_iter().collect();
        list.sort_by_key(|&(id, _)| {
            let def = self.card_def(id);
            let rank_key = def
                .map(|d| {
                    if d.placement == Placement::Replace {
                        4
                    } else {
                        d.cost
                    }
                })
                .unwrap_or(9);
            (rank_key, id)
        });
        list
    }

    pub fn codex_selected_card_id(&self) -> Option<CardId> {
        match self.codex_focus {
            CodexFocus::Catalog => {
                let ids = self.codex_filtered_ids();
                ids.get(self.codex_catalog_cursor.min(ids.len().saturating_sub(1)))
                    .copied()
            }
            CodexFocus::Deck => {
                let grouped = self.codex_grouped_deck();
                grouped
                    .get(self.codex_deck_cursor.min(grouped.len().saturating_sub(1)))
                    .map(|&(id, _)| id)
                    .or_else(|| self.codex_filtered_ids().first().copied())
            }
        }
    }

    fn clamp_codex_cursors(&mut self) {
        let cat_len = self.codex_filtered_ids().len();
        if cat_len == 0 {
            self.codex_catalog_cursor = 0;
        } else if self.codex_catalog_cursor >= cat_len {
            self.codex_catalog_cursor = cat_len - 1;
        }
        let deck_len = self.codex_grouped_deck().len();
        if deck_len == 0 {
            self.codex_deck_cursor = 0;
        } else if self.codex_deck_cursor >= deck_len {
            self.codex_deck_cursor = deck_len - 1;
        }
    }

    pub fn codex_add_card(&mut self, id: CardId) {
        let Some(def) = self.card_def(id) else {
            return;
        };
        if def.rarity == Rarity::Token {
            self.status_line = tr(
                self.locale,
                "衍生卡无法直接编入 15 张牌组（按 [T] 可跳转查看其母牌）",
                "Token cards cannot be added to a deck (press [T] to jump to parent card)",
            )
            .into();
            return;
        }
        let slot = self.codex_slot.min(CUSTOM_DECK_SLOTS - 1);
        if self.custom_decks[slot].cards.len() >= DECK_SIZE {
            self.status_line = tr(
                self.locale,
                "牌组已满 15 张，请先按 [-] 移除其他卡牌",
                "Deck already has 15 cards; press [-] to remove a card first",
            )
            .into();
            return;
        }
        let max_copies = match def.rarity {
            Rarity::Legendary => 1,
            Rarity::Standard => 2,
            Rarity::Token => 0,
        };
        let current_copies = self.custom_decks[slot]
            .cards
            .iter()
            .filter(|&&c| c == id)
            .count();
        if current_copies >= max_copies {
            self.status_line = match self.locale {
                Locale::ZhCn => format!(
                    "{} 已达复制上限（最多 {max_copies} 张）",
                    self.card_name(id)
                ),
                Locale::ZhTw => format!(
                    "{} 已達複製上限（最多 {max_copies} 張）",
                    self.card_name(id)
                ),
                Locale::En => format!(
                    "{} reached copy limit (max {max_copies})",
                    self.card_name(id)
                ),
                Locale::Ja => format!(
                    "{} は上限枚数です（最大 {max_copies} 枚）",
                    self.card_name(id)
                ),
            };
            return;
        }
        if self.career_mode {
            let owned = usize::from(self.career_collection().owned(id));
            if current_copies >= owned {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "生涯卡池未拥有足够张数：{} ({owned}/{max_copies}) — 按 [Tab] 切自由卡池即可全卡组牌",
                        self.card_name(id)
                    ),
                    Locale::ZhTw => format!(
                        "生涯卡池未擁有足夠張數：{} ({owned}/{max_copies}) — 按 [Tab] 切自由卡池即可全卡組牌",
                        self.card_name(id)
                    ),
                    Locale::En => format!(
                        "Career Pool locked: {} owned {owned}/{max_copies} — press [Tab] for Free Pool (all cards open)",
                        self.card_name(id)
                    ),
                    Locale::Ja => format!(
                        "キャリア未所持：{} ({owned}/{max_copies}) — [Tab] でフリープール切替可",
                        self.card_name(id)
                    ),
                };
                return;
            }
        }
        self.custom_decks[slot].cards.push(id);
        let len = self.custom_decks[slot].cards.len();
        self.storage
            .set_custom_deck_slot(slot, self.custom_decks[slot].cards.clone());
        self.clamp_codex_cursors();
        self.status_line = match self.locale {
            Locale::ZhCn => format!("已加入 {}（当前 {len}/{DECK_SIZE} 张）", self.card_name(id)),
            Locale::ZhTw => format!("已加入 {}（目前 {len}/{DECK_SIZE} 張）", self.card_name(id)),
            Locale::En => format!("Added {} ({len}/{DECK_SIZE} cards)", self.card_name(id)),
            Locale::Ja => format!("{} を追加（{len}/{DECK_SIZE}枚）", self.card_name(id)),
        };
    }

    pub fn codex_remove_card(&mut self, id: CardId) {
        let slot = self.codex_slot.min(CUSTOM_DECK_SLOTS - 1);
        if let Some(pos) = self.custom_decks[slot].cards.iter().rposition(|&c| c == id) {
            self.custom_decks[slot].cards.remove(pos);
            let len = self.custom_decks[slot].cards.len();
            self.storage
                .set_custom_deck_slot(slot, self.custom_decks[slot].cards.clone());
            self.clamp_codex_cursors();
            self.status_line = match self.locale {
                Locale::ZhCn => {
                    format!("已移除 {}（当前 {len}/{DECK_SIZE} 张）", self.card_name(id))
                }
                Locale::ZhTw => {
                    format!("已移除 {}（目前 {len}/{DECK_SIZE} 張）", self.card_name(id))
                }
                Locale::En => {
                    format!("Removed {} ({len}/{DECK_SIZE} cards)", self.card_name(id))
                }
                Locale::Ja => {
                    format!("{} を除外（{len}/{DECK_SIZE}枚）", self.card_name(id))
                }
            };
        }
    }

    /// Jump `[T]` between a parent card and its derived token(s) in Codex.
    pub fn codex_jump_related_token_or_parent(&mut self) {
        let Some(current_id) = self.codex_selected_card_id() else {
            return;
        };
        let derived = derived_tokens_for_card_with_catalog(current_id, self.catalog);
        let parents = parent_cards_for_token_with_catalog(current_id, self.catalog);

        let target = if !derived.is_empty() {
            derived[0]
        } else if !parents.is_empty() {
            parents[0]
        } else {
            self.status_line = tr(
                self.locale,
                "当前卡牌没有关联的母牌或衍生牌",
                "This card has no linked parent or derived token cards",
            )
            .into();
            return;
        };

        // Ensure target card is visible in catalog filter & focus catalog
        self.codex_filter = CodexFilter::All;
        self.codex_search.clear();
        self.codex_focus = CodexFocus::Catalog;
        let ids = self.codex_filtered_ids();
        if let Some(idx) = ids.iter().position(|&id| id == target) {
            self.codex_catalog_cursor = idx;
            self.status_line = match self.locale {
                Locale::ZhCn => format!("已跳转至关联卡牌 #{target:03} {}", self.card_name(target)),
                Locale::ZhTw => format!("已跳轉至關聯卡牌 #{target:03} {}", self.card_name(target)),
                Locale::En => format!(
                    "Jumped to linked card #{target:03} {}",
                    self.card_name(target)
                ),
                Locale::Ja => format!(
                    "関連カード #{target:03} {} へ移動しました",
                    self.card_name(target)
                ),
            };
        }
    }

    /// Encode current custom deck to `QBC1-` share code and emit OSC 52 clipboard sequence.
    pub fn codex_copy_share_code(&mut self) {
        match encode_deck_code_with_catalog(self.current_codex_deck(), self.catalog) {
            Ok(code) => {
                #[cfg(not(test))]
                {
                    let osc = format_osc52_clipboard(&code);
                    let mut out = std::io::stdout();
                    let _ = out.write_all(osc.as_bytes());
                    let _ = out.flush();
                }
                #[cfg(test)]
                {
                    let _ = format_osc52_clipboard(&code);
                }
                self.last_copied_code = Some(code.clone());
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("已生成并尝试 OSC 52 复制分享码：{code}"),
                    Locale::ZhTw => format!("已產生並嘗試 OSC 52 複製分享碼：{code}"),
                    Locale::En => format!("Copied QBC1 code (OSC 52): {code}"),
                    Locale::Ja => format!("QBC1コードを出力しました（OSC 52）：{code}"),
                };
            }
            Err(err) => {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("无法导出 QBC1- 分享码：{err}"),
                    Locale::ZhTw => format!("無法匯出 QBC1- 分享碼：{err}"),
                    Locale::En => format!("Cannot export QBC1 code: {err}"),
                    Locale::Ja => format!("QBC1コード出力失敗：{err}"),
                };
            }
        }
    }

    pub fn codex_import_share_code(&mut self, raw: &str) {
        match decode_deck_code_with_catalog(raw.trim(), self.catalog) {
            Ok(cards) => {
                let slot = self.codex_slot.min(CUSTOM_DECK_SLOTS - 1);
                self.custom_decks[slot].cards = cards.clone();
                self.storage.set_custom_deck_slot(slot, cards);
                self.codex_focus = CodexFocus::Deck;
                self.codex_deck_cursor = 0;
                self.clamp_codex_cursors();
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "已导入 QBC1- 到槽位 {}「{}」（15 张合法卡牌）！按 [S] 即可开战",
                        slot + 1,
                        self.custom_decks[slot].name
                    ),
                    Locale::ZhTw => format!(
                        "已匯入 QBC1- 到槽位 {}「{}」（15 張合法卡牌）！按 [S] 即可開戰",
                        slot + 1,
                        self.custom_decks[slot].name
                    ),
                    Locale::En => format!(
                        "Imported QBC1- into Slot {} \"{}\" (15 legal cards)! Press [S] to play",
                        slot + 1,
                        self.custom_decks[slot].name
                    ),
                    Locale::Ja => format!(
                        "QBC1-を枠 {}「{}」へ読込（15枚完成）！[S] ですぐ対戦",
                        slot + 1,
                        self.custom_decks[slot].name
                    ),
                };
            }
            Err(err) => {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("导入 QBC1- 分享码失败：{err}"),
                    Locale::ZhTw => format!("匯入 QBC1- 分享碼失敗：{err}"),
                    Locale::En => format!("Failed to import QBC1 code: {err}"),
                    Locale::Ja => format!("QBC1コード読込失敗：{err}"),
                };
            }
        }
    }

    pub fn inspected_card_id(&self) -> Option<CardId> {
        match self.screen {
            ScreenMode::Menu | ScreenMode::Honor => self.active_deck_cards().first().copied(),
            ScreenMode::Daily => generate_daily_challenge(self.daily_selected_date)
                .ok()
                .and_then(|spec| spec.shared_deck.first().copied()),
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

    pub fn current_move_preview(&self) -> Option<MovePreview> {
        if self.game.phase != Phase::Playing
            || self.play_state != PlayInputState::PlaceCard
            || self.hotseat_curtain.is_some()
        {
            return None;
        }
        let h = self.selected_hand?;
        let actor = self.active_human_player();
        simulate_move_preview_with_catalog(
            &self.game,
            actor,
            h,
            self.board_row,
            self.board_col,
            self.catalog,
        )
    }

    pub fn is_legal_target(&self, row: usize, col: usize) -> bool {
        if self.game.phase != Phase::Playing
            || self.play_state != PlayInputState::PlaceCard
            || self.hotseat_curtain.is_some()
        {
            return false;
        }
        let Some(h) = self.selected_hand else {
            return false;
        };
        let actor = self.active_human_player();
        legal_moves_with_catalog(&self.game, actor, self.catalog)
            .iter()
            .any(|m| m.hand_index == h && m.row == row && m.col == col)
    }

    /// Process a logical gamepad button (either capturing a new rebind in `[K]` or dispatching `InputAction`).
    pub fn on_gamepad_button(&mut self, btn: GamepadButtonToken) {
        if self.controls_open
            && let ControlsCaptureMode::WaitingInput(act) = self.controls_capture
        {
            self.controls.rebind_gamepad(act, btn);
            self.storage.set_controls(self.controls.clone());
            self.controls_capture = ControlsCaptureMode::None;
            self.status_line = match self.locale {
                Locale::ZhCn => format!(
                    "已重绑手柄按键：{} → [{}]",
                    act.label(self.locale),
                    btn.label(self.gamepad_detected_style)
                ),
                Locale::ZhTw => format!(
                    "已重綁手把按鍵：{} → [{}]",
                    act.label(self.locale),
                    btn.label(self.gamepad_detected_style)
                ),
                Locale::En => format!(
                    "Rebound gamepad {}: [{}]",
                    act.label(self.locale),
                    btn.label(self.gamepad_detected_style)
                ),
                Locale::Ja => format!(
                    "パッド設定変更：{} → [{}]",
                    act.label(self.locale),
                    btn.label(self.gamepad_detected_style)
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
        if action == InputAction::OpenControls {
            self.open_controls_modal();
            return;
        }
        if action == InputAction::ToggleLocale {
            self.toggle_locale();
            return;
        }

        match self.screen {
            ScreenMode::Tabletop => self.on_tabletop_action(action),
            ScreenMode::Carnival => {
                if self.carnival_view == CarnivalView::Play {
                    self.on_carnival_play_action(action);
                } else {
                    match action {
                        InputAction::MoveUp => self.on_carnival_key(KeyCode::Up),
                        InputAction::MoveDown => self.on_carnival_key(KeyCode::Down),
                        InputAction::Confirm => self.on_carnival_key(KeyCode::Enter),
                        InputAction::Cancel => self.on_carnival_key(KeyCode::Esc),
                        InputAction::InspectBoard => self.on_carnival_key(KeyCode::Tab),
                        _ => {}
                    }
                }
            }
            ScreenMode::Menu => match action {
                InputAction::MoveUp => self.on_menu_key(KeyCode::Up),
                InputAction::MoveDown => self.on_menu_key(KeyCode::Down),
                InputAction::MoveLeft => self.on_menu_key(KeyCode::Left),
                InputAction::MoveRight => self.on_menu_key(KeyCode::Right),
                InputAction::Confirm => self.on_menu_key(KeyCode::Enter),
                InputAction::Cancel => self.on_menu_key(KeyCode::Esc),
                _ => {}
            },
            ScreenMode::Tour => match action {
                InputAction::MoveUp => self.on_tour_key(KeyCode::Up),
                InputAction::MoveDown => self.on_tour_key(KeyCode::Down),
                InputAction::MoveLeft => self.on_tour_key(KeyCode::Left),
                InputAction::MoveRight => self.on_tour_key(KeyCode::Right),
                InputAction::Confirm => self.on_tour_key(KeyCode::Enter),
                InputAction::Cancel => self.on_tour_key(KeyCode::Esc),
                _ => {}
            },
            ScreenMode::Tournament => match action {
                InputAction::MoveUp => self.on_tournament_key(KeyCode::Up),
                InputAction::MoveDown => self.on_tournament_key(KeyCode::Down),
                InputAction::Confirm => self.on_tournament_key(KeyCode::Enter),
                InputAction::Cancel => self.on_tournament_key(KeyCode::Esc),
                _ => {}
            },
            ScreenMode::GoldSaucer => match action {
                InputAction::MoveUp => self.on_gold_saucer_key(KeyCode::Up),
                InputAction::MoveDown => self.on_gold_saucer_key(KeyCode::Down),
                InputAction::MoveLeft => self.on_gold_saucer_key(KeyCode::Left),
                InputAction::MoveRight => self.on_gold_saucer_key(KeyCode::Right),
                InputAction::Confirm => self.on_gold_saucer_key(KeyCode::Enter),
                InputAction::Cancel => self.on_gold_saucer_key(KeyCode::Esc),
                InputAction::InspectBoard => self.on_gold_saucer_key(KeyCode::Tab),
                _ => {}
            },
            ScreenMode::Codex => match action {
                InputAction::MoveUp => self.on_codex_key(KeyCode::Up),
                InputAction::MoveDown => self.on_codex_key(KeyCode::Down),
                InputAction::MoveLeft => self.on_codex_key(KeyCode::Left),
                InputAction::MoveRight => self.on_codex_key(KeyCode::Right),
                InputAction::Confirm => self.on_codex_key(KeyCode::Enter),
                InputAction::Cancel => self.on_codex_key(KeyCode::Esc),
                InputAction::InspectBoard => self.on_codex_key(KeyCode::Tab),
                _ => {}
            },
            ScreenMode::Replay => match action {
                InputAction::MoveUp => self.on_replay_key(KeyCode::Up),
                InputAction::MoveDown => self.on_replay_key(KeyCode::Down),
                InputAction::MoveLeft => self.on_replay_key(KeyCode::Left),
                InputAction::MoveRight => self.on_replay_key(KeyCode::Right),
                InputAction::Confirm => self.on_replay_key(KeyCode::Right),
                InputAction::Cancel => self.on_replay_key(KeyCode::Esc),
                _ => {}
            },
            ScreenMode::Gallery => match action {
                InputAction::MoveUp => self.on_gallery_key(KeyCode::Up),
                InputAction::MoveDown => self.on_gallery_key(KeyCode::Down),
                InputAction::MoveLeft => self.on_gallery_key(KeyCode::Left),
                InputAction::MoveRight => self.on_gallery_key(KeyCode::Right),
                InputAction::Cancel => self.on_gallery_key(KeyCode::Esc),
                _ => {}
            },
            ScreenMode::Honor => {
                if action == InputAction::Cancel {
                    self.open_menu();
                }
            }
            ScreenMode::Daily => match action {
                InputAction::MoveLeft => self.on_daily_key(KeyCode::Left),
                InputAction::MoveRight => self.on_daily_key(KeyCode::Right),
                InputAction::Confirm => self.on_daily_key(KeyCode::Enter),
                InputAction::Cancel => self.on_daily_key(KeyCode::Esc),
                _ => {}
            },
            ScreenMode::Draft => match action {
                InputAction::MoveLeft => self.on_draft_key(KeyCode::Left),
                InputAction::MoveRight => self.on_draft_key(KeyCode::Right),
                InputAction::Confirm => self.on_draft_key(KeyCode::Enter),
                InputAction::Cancel => self.on_draft_key(KeyCode::Esc),
                InputAction::SelectSlot(idx) if idx < 3 => {
                    self.draft_choice_cursor = idx;
                    self.draft_pick_choice(idx);
                }
                _ => {}
            },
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

        // 3. Match pause confirmation menu
        if self.pause_menu_open {
            self.on_pause_menu_key(key);
            return;
        }

        // 3b. Unified Active Deck Picker modal (works identically on Menu and World Tour)
        if self.deck_picker_open {
            self.on_deck_picker_key(key.code);
            return;
        }

        // 3c. Honor Hall two-step Career Reset confirmation modal
        if self.honor_reset_confirm_open {
            self.on_honor_reset_confirm_key(key.code);
            return;
        }
        // 3d. Mako Draft two-step Abandon Run confirmation modal
        if self.draft_abandon_confirm_open {
            self.on_draft_abandon_confirm_key(key.code);
            return;
        }

        // 4. Open `[K]` Controls & Presentation modal globally
        if self.controls.is_open_controls_key(key) {
            self.open_controls_modal();
            return;
        }

        // 5. During active Tabletop / Carnival / Tutorial gameplay, honor custom rebound keys before global M/B/G/Q
        let in_active_tutorial = self.screen == ScreenMode::Tutorial
            && self
                .tutorial_play
                .as_ref()
                .is_some_and(|p| !p.session.is_lesson_complete());
        let in_active_play = (self.screen == ScreenMode::Tabletop
            && self.game.phase == Phase::Playing)
            || (self.screen == ScreenMode::Carnival && self.carnival_view == CarnivalView::Play)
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
                self.toggle_graphics();
                return;
            }
            KeyCode::Char('b') | KeyCode::Char('B') => {
                self.toggle_backdrop();
                return;
            }
            KeyCode::Char('g') | KeyCode::Char('G') => {
                if self.screen == ScreenMode::Gallery {
                    self.screen = self.prev_screen;
                    self.status_line =
                        tr(self.locale, "已退出样张鉴赏台", "Left Pixel Gallery").into();
                } else {
                    self.open_gallery();
                }
                return;
            }
            _ => {}
        }

        match self.screen {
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
            ScreenMode::Draft => self.on_draft_key(key.code),
            ScreenMode::Workshop => self.on_workshop_key(key.code),
            ScreenMode::Tutorial => self.on_tutorial_key(key.code),
        }
    }

    fn on_tutorial_key(&mut self, code: KeyCode) {
        let is_complete = self
            .tutorial_play
            .as_ref()
            .is_some_and(|p| p.session.is_lesson_complete());

        match code {
            KeyCode::F(n) if (1..=5).contains(&n) => {
                self.open_tutorial_lesson((n - 1) as usize);
                return;
            }
            KeyCode::Char('[') => {
                if let Some(cur) = self
                    .tutorial_play
                    .as_ref()
                    .map(|p| p.session.lesson_index())
                {
                    let prev = (cur + TUTORIAL_LESSON_COUNT - 1) % TUTORIAL_LESSON_COUNT;
                    self.open_tutorial_lesson(prev);
                }
                return;
            }
            KeyCode::Char(']') => {
                if let Some(cur) = self
                    .tutorial_play
                    .as_ref()
                    .map(|p| p.session.lesson_index())
                {
                    let next = (cur + 1) % TUTORIAL_LESSON_COUNT;
                    self.open_tutorial_lesson(next);
                }
                return;
            }
            KeyCode::Char('r') | KeyCode::Char('R') => {
                self.tutorial_retry_lesson();
                return;
            }
            _ => {}
        }

        if is_complete {
            match code {
                KeyCode::Enter | KeyCode::Char(' ') => self.tutorial_advance_or_challenge_nene(),
                KeyCode::Char(c) if ('1'..='5').contains(&c) => {
                    let idx = (c as usize) - ('1' as usize);
                    self.open_tutorial_lesson(idx);
                }
                KeyCode::Esc | KeyCode::Char('h') | KeyCode::Char('H') => self.open_menu(),
                _ => {}
            }
            return;
        }

        if matches!(code, KeyCode::Esc) {
            self.on_tutorial_action(InputAction::Cancel);
        }
    }

    fn on_tutorial_action(&mut self, action: InputAction) {
        let is_complete = self
            .tutorial_play
            .as_ref()
            .is_some_and(|p| p.session.is_lesson_complete());
        if is_complete {
            match action {
                InputAction::Confirm => self.tutorial_advance_or_challenge_nene(),
                InputAction::Rematch => self.tutorial_retry_lesson(),
                InputAction::Cancel => self.open_menu(),
                _ => {}
            }
            return;
        }

        match action {
            InputAction::Rematch => {
                self.tutorial_retry_lesson();
                return;
            }
            InputAction::Pass => {
                self.tutorial_submit_action(TutorialExpectedAction::Pass);
                return;
            }
            InputAction::SelectSlot(idx) => {
                let hand_len = self
                    .tutorial_play
                    .as_ref()
                    .map(|p| p.session.game().hands[0].len())
                    .unwrap_or(0);
                if idx < hand_len {
                    self.tutorial_lock_hand_slot(idx);
                } else if idx < TUTORIAL_LESSON_COUNT {
                    self.open_tutorial_lesson(idx);
                }
                return;
            }
            _ => {}
        }

        let Some(play_state) = self.tutorial_play.as_ref().map(|p| p.play_state) else {
            return;
        };
        match play_state {
            PlayInputState::SelectCard => match action {
                InputAction::MoveLeft => {
                    if let Some(ref mut play) = self.tutorial_play {
                        play.hand_cursor = play.hand_cursor.saturating_sub(1);
                    }
                }
                InputAction::MoveRight => {
                    if let Some(ref mut play) = self.tutorial_play {
                        let len = play.session.game().hands[0].len();
                        if play.hand_cursor + 1 < len {
                            play.hand_cursor += 1;
                        }
                    }
                }
                // Strict Rebirth two-stage lock: Up/Down never jump out of hand dock!
                InputAction::MoveUp | InputAction::MoveDown => {}
                InputAction::Confirm => {
                    let expecting_pass = self
                        .tutorial_play
                        .as_ref()
                        .and_then(|p| p.session.expected_action())
                        .is_some_and(|e| e.is_pass());
                    let hand_empty = self
                        .tutorial_play
                        .as_ref()
                        .is_some_and(|p| p.session.game().hands[0].is_empty());
                    if expecting_pass && hand_empty {
                        self.tutorial_submit_action(TutorialExpectedAction::Pass);
                    } else if let Some(idx) = self.tutorial_play.as_ref().map(|p| p.hand_cursor) {
                        self.tutorial_lock_hand_slot(idx);
                    }
                }
                InputAction::InspectBoard => {
                    if let Some(ref mut play) = self.tutorial_play {
                        play.selected_hand = None;
                        play.play_state = PlayInputState::InspectBoard;
                    }
                }
                InputAction::Cancel => self.open_menu(),
                _ => {}
            },
            PlayInputState::PlaceCard => match action {
                InputAction::MoveUp => {
                    if let Some(ref mut play) = self.tutorial_play {
                        play.board_row = play.board_row.saturating_sub(1);
                    }
                }
                InputAction::MoveDown => {
                    if let Some(ref mut play) = self.tutorial_play
                        && play.board_row + 1 < ROWS
                    {
                        play.board_row += 1;
                    }
                }
                InputAction::MoveLeft => {
                    if let Some(ref mut play) = self.tutorial_play {
                        play.board_col = play.board_col.saturating_sub(1);
                    }
                }
                InputAction::MoveRight => {
                    if let Some(ref mut play) = self.tutorial_play
                        && play.board_col + 1 < COLS
                    {
                        play.board_col += 1;
                    }
                }
                InputAction::Confirm => {
                    if let Some((h_idx, r, c)) = self
                        .tutorial_play
                        .as_ref()
                        .and_then(|p| p.selected_hand.map(|h| (h, p.board_row, p.board_col)))
                    {
                        self.tutorial_submit_action(make_tutorial_play_action(h_idx, r, c));
                    }
                }
                InputAction::Cancel => {
                    if let Some(ref mut play) = self.tutorial_play {
                        play.selected_hand = None;
                        play.play_state = PlayInputState::SelectCard;
                    }
                }
                _ => {}
            },
            PlayInputState::InspectBoard => match action {
                InputAction::MoveUp => {
                    if let Some(ref mut play) = self.tutorial_play {
                        play.board_row = play.board_row.saturating_sub(1);
                    }
                }
                InputAction::MoveDown => {
                    if let Some(ref mut play) = self.tutorial_play
                        && play.board_row + 1 < ROWS
                    {
                        play.board_row += 1;
                    }
                }
                InputAction::MoveLeft => {
                    if let Some(ref mut play) = self.tutorial_play {
                        play.board_col = play.board_col.saturating_sub(1);
                    }
                }
                InputAction::MoveRight => {
                    if let Some(ref mut play) = self.tutorial_play
                        && play.board_col + 1 < COLS
                    {
                        play.board_col += 1;
                    }
                }
                InputAction::Cancel | InputAction::InspectBoard => {
                    if let Some(ref mut play) = self.tutorial_play {
                        play.play_state = PlayInputState::SelectCard;
                    }
                }
                _ => {}
            },
        }
    }

    fn on_controls_modal_key(&mut self, key: KeyEvent) {
        if let ControlsCaptureMode::WaitingInput(act) = self.controls_capture {
            if key.code == KeyCode::Esc {
                self.controls_capture = ControlsCaptureMode::None;
                return;
            }
            if let Some(tok) = KeyToken::from_key_code(key.code) {
                self.controls.rebind_keyboard(act, tok);
                self.storage.set_controls(self.controls.clone());
                self.controls_capture = ControlsCaptureMode::None;
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "已重绑键盘按键：{} → [{}]",
                        act.label(self.locale),
                        tok.label()
                    ),
                    Locale::ZhTw => format!(
                        "已重綁鍵盤按鍵：{} → [{}]",
                        act.label(self.locale),
                        tok.label()
                    ),
                    Locale::En => {
                        format!("Rebound key {}: [{}]", act.label(self.locale), tok.label())
                    }
                    Locale::Ja => {
                        format!(
                            "キー設定変更：{} → [{}]",
                            act.label(self.locale),
                            tok.label()
                        )
                    }
                };
            }
            return;
        }

        match key.code {
            KeyCode::Esc | KeyCode::Char('k') | KeyCode::Char('K') | KeyCode::F(1) => {
                self.controls_open = false;
                self.storage.set_controls(self.controls.clone());
            }
            KeyCode::Char('r') | KeyCode::Char('R') => {
                self.controls.reset_defaults();
                self.storage.set_controls(self.controls.clone());
                self.status_line = tr(
                    self.locale,
                    "已一键恢复默认键鼠/手柄映射与标准演出速度！",
                    "Reset all controls & animation speed to defaults!",
                )
                .into();
            }
            KeyCode::Char('t') | KeyCode::Char('T') => {
                self.cycle_theme_next();
            }
            KeyCode::Up | KeyCode::Char('w') | KeyCode::Char('W') => {
                self.on_controls_modal_action(InputAction::MoveUp);
            }
            KeyCode::Down | KeyCode::Char('s') | KeyCode::Char('S') | KeyCode::Char('j') => {
                self.on_controls_modal_action(InputAction::MoveDown);
            }
            KeyCode::Left | KeyCode::Char('a') | KeyCode::Char('A') => {
                self.on_controls_modal_action(InputAction::MoveLeft);
            }
            KeyCode::Right | KeyCode::Char('d') | KeyCode::Char('D') => {
                self.on_controls_modal_action(InputAction::MoveRight);
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                self.on_controls_modal_action(InputAction::Confirm);
            }
            _ => {}
        }
    }

    fn on_controls_modal_action(&mut self, action: InputAction) {
        match action {
            InputAction::Cancel | InputAction::OpenControls => {
                self.controls_open = false;
                self.controls_capture = ControlsCaptureMode::None;
                self.storage.set_controls(self.controls.clone());
            }
            InputAction::MoveUp => {
                self.controls_cursor =
                    (self.controls_cursor + CONTROLS_MODAL_ROWS - 1) % CONTROLS_MODAL_ROWS;
            }
            InputAction::MoveDown => {
                self.controls_cursor = (self.controls_cursor + 1) % CONTROLS_MODAL_ROWS;
            }
            InputAction::MoveLeft => match self.controls_cursor {
                0 => {
                    self.controls.anim_speed = self.controls.anim_speed.prev();
                    self.storage.set_controls(self.controls.clone());
                }
                1 => {
                    self.controls.prompt_style = self.controls.prompt_style.next();
                    self.storage.set_controls(self.controls.clone());
                }
                2 => {
                    self.controls.swap_confirm_cancel = !self.controls.swap_confirm_cancel;
                    self.storage.set_controls(self.controls.clone());
                }
                n if n == CONTROLS_MODAL_THEME_ROW => {
                    self.cycle_theme_prev();
                }
                _ => {}
            },
            InputAction::MoveRight | InputAction::Confirm => match self.controls_cursor {
                0 => {
                    self.controls.anim_speed = self.controls.anim_speed.next();
                    self.storage.set_controls(self.controls.clone());
                }
                1 => {
                    self.controls.prompt_style = self.controls.prompt_style.next();
                    self.storage.set_controls(self.controls.clone());
                }
                2 => {
                    self.controls.swap_confirm_cancel = !self.controls.swap_confirm_cancel;
                    self.storage.set_controls(self.controls.clone());
                }
                n if n == CONTROLS_MODAL_THEME_ROW => {
                    self.cycle_theme_next();
                }
                n if (3..CONTROLS_MODAL_THEME_ROW).contains(&n)
                    && action == InputAction::Confirm =>
                {
                    let target = RebindableAction::ALL[n - 3];
                    self.controls_capture = ControlsCaptureMode::WaitingInput(target);
                    self.status_line = match self.locale {
                        Locale::ZhCn => format!(
                            "请按下「{}」的新键盘键或手柄按键（Esc 取消）...",
                            target.label(self.locale)
                        ),
                        Locale::ZhTw => format!(
                            "請按下「{}」的新鍵盤鍵或手把按鍵（Esc 取消）...",
                            target.label(self.locale)
                        ),
                        Locale::En => format!(
                            "Press new keyboard key or gamepad button for {} (Esc cancel)...",
                            target.label(self.locale)
                        ),
                        Locale::Ja => format!(
                            "「{}」に割り当てるキー/ボタンを押してください（Esc取消）...",
                            target.label(self.locale)
                        ),
                    };
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn on_pause_menu_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Backspace => {
                self.pause_menu_open = false;
            }
            KeyCode::Up | KeyCode::Char('w') | KeyCode::Char('W') => {
                self.on_pause_menu_action(InputAction::MoveUp);
            }
            KeyCode::Down | KeyCode::Char('s') | KeyCode::Char('S') | KeyCode::Char('j') => {
                self.on_pause_menu_action(InputAction::MoveDown);
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                self.on_pause_menu_action(InputAction::Confirm);
            }
            KeyCode::Char('k') | KeyCode::Char('K') => {
                self.open_controls_modal();
            }
            _ => {}
        }
    }

    fn on_pause_menu_action(&mut self, action: InputAction) {
        let len = PauseMenuOption::ALL.len();
        match action {
            InputAction::Cancel => {
                self.pause_menu_open = false;
            }
            InputAction::MoveUp => {
                self.pause_menu_cursor = (self.pause_menu_cursor + len - 1) % len;
            }
            InputAction::MoveDown => {
                self.pause_menu_cursor = (self.pause_menu_cursor + 1) % len;
            }
            InputAction::Confirm => {
                let opt = PauseMenuOption::ALL[self.pause_menu_cursor.min(len - 1)];
                self.pause_menu_open = false;
                match opt {
                    PauseMenuOption::Resume => {}
                    PauseMenuOption::Restart => {
                        if self.screen == ScreenMode::Carnival {
                            self.carnival_retry();
                        } else {
                            self.rematch_current_kind(false);
                        }
                    }
                    PauseMenuOption::Controls => {
                        self.open_controls_modal();
                    }
                    PauseMenuOption::ReturnToMenu => {
                        if self.screen == ScreenMode::Carnival {
                            self.exit_carnival_play();
                        } else if matches!(self.match_kind, MatchKind::DailyChallenge { .. }) {
                            self.open_daily();
                        } else if matches!(self.match_kind, MatchKind::MakoDraft { .. }) {
                            self.open_draft();
                        } else {
                            self.open_menu();
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn on_deck_picker_key(&mut self, code: KeyCode) {
        let entries = self.deck_picker_entries();
        let count = entries.len();
        if count == 0 {
            self.deck_picker_open = false;
            return;
        }
        match code {
            KeyCode::Esc | KeyCode::Char('d') | KeyCode::Char('D') => {
                self.deck_picker_open = false;
                self.deck_picker_for_p2 = false;
            }
            KeyCode::Up | KeyCode::Char('w') | KeyCode::Char('W') => {
                self.deck_picker_cursor = (self.deck_picker_cursor + count - 1) % count;
            }
            KeyCode::Down | KeyCode::Char('s') | KeyCode::Char('S') | KeyCode::Char('j') => {
                self.deck_picker_cursor = (self.deck_picker_cursor + 1) % count;
            }
            KeyCode::Left => {
                // Jump between Custom Slots block (0..8) and Presets block (8..16)
                if self.deck_picker_cursor >= CUSTOM_DECK_SLOTS {
                    self.deck_picker_cursor -= CUSTOM_DECK_SLOTS;
                }
            }
            KeyCode::Right | KeyCode::Tab => {
                if self.deck_picker_cursor < CUSTOM_DECK_SLOTS
                    && self.deck_picker_cursor + CUSTOM_DECK_SLOTS < count
                {
                    self.deck_picker_cursor += CUSTOM_DECK_SLOTS;
                } else if self.deck_picker_cursor >= CUSTOM_DECK_SLOTS {
                    self.deck_picker_cursor -= CUSTOM_DECK_SLOTS;
                }
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                let target = entries[self.deck_picker_cursor.min(count - 1)];
                if self.deck_picker_for_p2 {
                    self.set_p2_deck(target);
                } else {
                    self.set_active_deck(target);
                }
                self.deck_picker_open = false;
                self.deck_picker_for_p2 = false;
            }
            KeyCode::Char('e') | KeyCode::Char('E') => {
                let target = entries[self.deck_picker_cursor.min(count - 1)];
                self.deck_picker_for_p2 = false;
                self.set_active_deck(target);
                self.edit_active_deck_in_codex();
            }
            _ => {}
        }
    }

    fn on_deck_picker_action(&mut self, action: InputAction) {
        match action {
            InputAction::MoveUp => self.on_deck_picker_key(KeyCode::Up),
            InputAction::MoveDown => self.on_deck_picker_key(KeyCode::Down),
            InputAction::MoveLeft => self.on_deck_picker_key(KeyCode::Left),
            InputAction::MoveRight => self.on_deck_picker_key(KeyCode::Right),
            InputAction::Confirm => self.on_deck_picker_key(KeyCode::Enter),
            InputAction::Cancel => self.on_deck_picker_key(KeyCode::Esc),
            _ => {}
        }
    }

    fn on_menu_key(&mut self, code: KeyCode) {
        if self.menu_history_open {
            let count = self.storage.data.recent_replays.len();
            match code {
                KeyCode::Esc | KeyCode::Char('r') | KeyCode::Char('R') => {
                    self.menu_history_open = false;
                }
                KeyCode::Up if count > 0 => {
                    self.menu_history_cursor = self.menu_history_cursor.saturating_sub(1);
                }
                KeyCode::Down | KeyCode::Char('j') if count > 0 => {
                    if self.menu_history_cursor + 1 < count {
                        self.menu_history_cursor += 1;
                    }
                }
                KeyCode::Enter | KeyCode::Char(' ') if count > 0 => {
                    self.open_saved_replay(self.menu_history_cursor);
                }
                _ => {}
            }
            return;
        }

        let nav_count = MenuItem::ALL.len();
        match code {
            KeyCode::Up => {
                self.menu_cursor = (self.menu_cursor + nav_count - 1) % nav_count;
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.menu_cursor = (self.menu_cursor + 1) % nav_count;
            }
            KeyCode::Left => {
                self.cycle_p2_deck(-1);
            }
            KeyCode::Right | KeyCode::Char('o') | KeyCode::Char('O') => {
                self.cycle_p2_deck(1);
            }
            KeyCode::Char('v') | KeyCode::Char('V') => {
                self.toggle_free_battle_hotseat();
            }
            KeyCode::Char('i') | KeyCode::Char('I') => {
                self.cycle_p2_engine_backend();
            }
            KeyCode::Char('x') | KeyCode::Char('X') => {
                if self.menu_hotseat_2p {
                    self.open_p2_deck_picker();
                } else {
                    self.cycle_p2_deck(1);
                }
            }
            KeyCode::Tab => {
                self.toggle_career_mode();
            }
            KeyCode::Char(c) if ('1'..='9').contains(&c) => {
                let idx = (c as usize) - ('1' as usize);
                if idx < nav_count {
                    self.menu_cursor = idx;
                }
            }
            KeyCode::Char('0') => {
                self.start_demo_showcase();
            }
            KeyCode::Char('z') | KeyCode::Char('Z') => {
                self.equip_career_starter_deck();
            }
            KeyCode::Char('t') | KeyCode::Char('T') => {
                self.open_tournament();
            }
            KeyCode::Char('s') | KeyCode::Char('S') => {
                self.open_gold_saucer();
            }
            KeyCode::Char('d') | KeyCode::Char('D') => {
                self.open_deck_picker();
            }
            KeyCode::Char('e') | KeyCode::Char('E') => {
                self.edit_active_deck_in_codex();
            }
            KeyCode::Char('f') | KeyCode::Char('F') => {
                self.menu_first_player = self.menu_first_player.next();
                self.status_line = format!(
                    "{}{}",
                    tr(self.locale, "先手设定切换为：", "First player: "),
                    self.menu_first_player.label(self.locale)
                );
            }
            KeyCode::Char('a') | KeyCode::Char('A') => {
                self.ai_difficulty = next_difficulty(self.ai_difficulty);
                self.status_line = format!(
                    "{}{}",
                    tr(self.locale, "AI 难度切换为：", "AI difficulty: "),
                    difficulty_label(self.ai_difficulty, self.locale)
                );
            }
            KeyCode::Char('w') | KeyCode::Char('W') => {
                self.open_tour();
            }
            KeyCode::Char('p') | KeyCode::Char('P') => {
                self.open_carnival();
            }
            KeyCode::Char('r') | KeyCode::Char('R') => {
                self.open_menu_history();
            }
            KeyCode::Char('c') | KeyCode::Char('C') => {
                self.open_codex();
            }
            KeyCode::Char('h') | KeyCode::Char('H') => {
                self.open_honor();
            }
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                self.open_daily();
            }
            KeyCode::Char('u') | KeyCode::Char('U') => {
                self.open_draft();
            }
            KeyCode::Char('n') | KeyCode::Char('N') => {
                self.open_workshop();
            }
            KeyCode::Char('?') | KeyCode::F(2) => {
                self.open_tutorial();
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                let item = self.current_menu_item();
                self.activate_menu_item(item);
            }
            _ => {}
        }
    }

    fn on_carnival_import_input_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc => {
                self.carnival_import_buf.clear();
                self.carnival_import_mode = false;
            }
            KeyCode::Enter => {
                let raw = self.carnival_import_buf.clone();
                self.carnival_import_buf.clear();
                self.carnival_import_mode = false;
                self.carnival_import_qbp1(&raw);
            }
            KeyCode::Backspace => {
                self.carnival_import_buf.pop();
            }
            KeyCode::Char(ch) if self.carnival_import_buf.len() < 160 => {
                self.carnival_import_buf.push(ch);
            }
            _ => {}
        }
    }

    fn on_carnival_key(&mut self, code: KeyCode) {
        if self.carnival_view == CarnivalView::Select {
            let filtered = self.carnival_filtered_indices();
            let count = filtered.len();
            match code {
                KeyCode::Esc | KeyCode::Char('h') | KeyCode::Char('H') => self.open_menu(),
                KeyCode::Up | KeyCode::Char('k') if count > 0 => {
                    self.carnival_cursor = self.carnival_cursor.saturating_sub(1);
                }
                KeyCode::Down | KeyCode::Char('j') if count > 0 => {
                    if self.carnival_cursor + 1 < count {
                        self.carnival_cursor += 1;
                    }
                }
                KeyCode::Char('f') | KeyCode::Char('F') | KeyCode::Tab => {
                    self.carnival_filter = self.carnival_filter.next();
                    self.carnival_cursor = 0;
                }
                KeyCode::Char('i') | KeyCode::Char('I') => {
                    self.carnival_import_buf.clear();
                    self.carnival_import_mode = true;
                }
                KeyCode::Enter | KeyCode::Char(' ') => {
                    self.carnival_start_selected();
                }
                _ => {}
            }
            return;
        }

        // Play view
        let Some(phase) = self
            .carnival_play
            .as_ref()
            .map(|p| p.session.snapshot_with_catalog(self.catalog).phase)
        else {
            self.carnival_view = CarnivalView::Select;
            return;
        };

        if phase != Phase::Playing {
            match code {
                KeyCode::Char('r') | KeyCode::Char('R') | KeyCode::Enter => self.carnival_retry(),
                KeyCode::Char('n') | KeyCode::Char('N') => self.carnival_next_puzzle(),
                KeyCode::Char('e')
                | KeyCode::Char('E')
                | KeyCode::Char('c')
                | KeyCode::Char('C') => {
                    self.carnival_export_qbp1();
                }
                KeyCode::Esc => {
                    self.exit_carnival_play();
                }
                _ => {}
            }
            return;
        }

        // Play view non-mapped convenience keys (gameplay movement/confirm/cancel/inspect/pass
        // are already dispatched via `resolve_gameplay_key` -> `on_carnival_play_action`)
        match code {
            KeyCode::Char('r') | KeyCode::Char('R') => self.carnival_retry(),
            KeyCode::Char('h') | KeyCode::Char('H') => self.carnival_compute_hint(),
            KeyCode::Char('e') | KeyCode::Char('E') | KeyCode::Char('c') | KeyCode::Char('C') => {
                self.carnival_export_qbp1();
            }
            _ => {}
        }
    }

    fn on_carnival_play_action(&mut self, action: InputAction) {
        let Some(phase) = self
            .carnival_play
            .as_ref()
            .map(|p| p.session.snapshot_with_catalog(self.catalog).phase)
        else {
            self.carnival_view = CarnivalView::Select;
            return;
        };

        if phase != Phase::Playing {
            match action {
                InputAction::Confirm | InputAction::Rematch => self.carnival_retry(),
                InputAction::Cancel => {
                    self.exit_carnival_play();
                }
                _ => {}
            }
            return;
        }

        match action {
            InputAction::Pass => {
                self.carnival_finish();
                return;
            }
            InputAction::Rematch => {
                self.carnival_retry();
                return;
            }
            InputAction::SelectSlot(idx) => {
                self.carnival_lock_hand_slot(idx);
                return;
            }
            _ => {}
        }

        let Some(state) = self.carnival_play.as_ref().map(|p| p.play_state) else {
            return;
        };
        match state {
            PlayInputState::SelectCard => match action {
                // Strictly stay in hand bar — Up/Down NEVER jump into the board!
                InputAction::MoveLeft => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        play.hand_cursor = play.hand_cursor.saturating_sub(1);
                    }
                }
                InputAction::MoveRight => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        let len = play.session.game().hands[0].len();
                        if play.hand_cursor + 1 < len {
                            play.hand_cursor += 1;
                        }
                    }
                }
                InputAction::MoveUp | InputAction::MoveDown => {}
                InputAction::Confirm => {
                    if let Some(idx) = self.carnival_play.as_ref().map(|p| p.hand_cursor) {
                        self.carnival_lock_hand_slot(idx);
                    }
                }
                InputAction::InspectBoard => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        play.selected_hand = None;
                        play.play_state = PlayInputState::InspectBoard;
                    }
                    self.status_line = tr(
                        self.locale,
                        "[检视棋盘 · 按 取消/Tab 返回选牌]",
                        "[InspectBoard · Press Cancel/Tab to return]",
                    )
                    .into();
                }
                InputAction::Cancel => {
                    // Never exit puzzle directly on Esc — open pause confirmation menu!
                    self.pause_menu_open = true;
                    self.pause_menu_cursor = 0;
                }
                _ => {}
            },
            PlayInputState::PlaceCard => match action {
                // Strictly clamped inside 3x5 board — bottom row Down NEVER drops to hand!
                InputAction::MoveUp => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        play.board_row = play.board_row.saturating_sub(1);
                    }
                }
                InputAction::MoveDown => {
                    if let Some(play) = self.carnival_play.as_mut()
                        && play.board_row + 1 < ROWS
                    {
                        play.board_row += 1;
                    }
                }
                InputAction::MoveLeft => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        play.board_col = play.board_col.saturating_sub(1);
                    }
                }
                InputAction::MoveRight => {
                    if let Some(play) = self.carnival_play.as_mut()
                        && play.board_col + 1 < COLS
                    {
                        play.board_col += 1;
                    }
                }
                InputAction::Confirm => {
                    if let Some((r, c)) = self
                        .carnival_play
                        .as_ref()
                        .map(|p| (p.board_row, p.board_col))
                    {
                        self.carnival_play_selected(r, c);
                    }
                }
                InputAction::Cancel => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        play.selected_hand = None;
                        play.play_state = PlayInputState::SelectCard;
                    }
                    self.status_line = tr(
                        self.locale,
                        "已取消选牌，回到手牌栏 [选牌态]",
                        "Unlocked card — back to [SelectCard]",
                    )
                    .into();
                }
                _ => {}
            },
            PlayInputState::InspectBoard => match action {
                InputAction::MoveUp => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        play.board_row = play.board_row.saturating_sub(1);
                    }
                }
                InputAction::MoveDown => {
                    if let Some(play) = self.carnival_play.as_mut()
                        && play.board_row + 1 < ROWS
                    {
                        play.board_row += 1;
                    }
                }
                InputAction::MoveLeft => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        play.board_col = play.board_col.saturating_sub(1);
                    }
                }
                InputAction::MoveRight => {
                    if let Some(play) = self.carnival_play.as_mut()
                        && play.board_col + 1 < COLS
                    {
                        play.board_col += 1;
                    }
                }
                InputAction::Cancel | InputAction::InspectBoard => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        play.play_state = PlayInputState::SelectCard;
                    }
                    self.status_line = tr(
                        self.locale,
                        "已退出检视模式，回到 [选牌态]",
                        "Exited inspect mode — [SelectCard]",
                    )
                    .into();
                }
                _ => {}
            },
        }
    }

    fn carnival_lock_hand_slot(&mut self, idx: usize) {
        let Some(play) = self.carnival_play.as_mut() else {
            return;
        };
        if idx >= play.session.game().hands[0].len() {
            return;
        }
        play.hand_cursor = idx;
        play.selected_hand = Some(idx);
        play.play_state = PlayInputState::PlaceCard;
        let (sr, sc) = snap_board_cursor_to_legal(
            play.session.game(),
            self.catalog,
            Player::P1,
            idx,
            play.board_row,
            play.board_col,
        );
        play.board_row = sr;
        play.board_col = sc;
    }

    fn on_tour_key(&mut self, code: KeyCode) {
        let tab_count = tour_tab_count().max(1);
        let filtered = self.tour_filtered_indices();
        let count = filtered.len();
        match code {
            KeyCode::Esc | KeyCode::Char('h') | KeyCode::Char('H') => self.open_menu(),
            KeyCode::Left | KeyCode::Char('[') => {
                self.tour_region_idx = (self.tour_region_idx + tab_count - 1) % tab_count;
                self.tour_cursor = 0;
                self.sync_tour_difficulty_default();
            }
            KeyCode::Right | KeyCode::Tab | KeyCode::Char(']') => {
                self.tour_region_idx = (self.tour_region_idx + 1) % tab_count;
                self.tour_cursor = 0;
                self.sync_tour_difficulty_default();
            }
            KeyCode::Up | KeyCode::Char('k') if count > 0 => {
                self.tour_cursor = self.tour_cursor.saturating_sub(1);
                self.sync_tour_difficulty_default();
            }
            KeyCode::Down | KeyCode::Char('j') if count > 0 => {
                if self.tour_cursor + 1 < count {
                    self.tour_cursor += 1;
                    self.sync_tour_difficulty_default();
                }
            }
            KeyCode::Char('d') | KeyCode::Char('D') => {
                self.open_deck_picker();
            }
            KeyCode::Char('e') | KeyCode::Char('E') => {
                self.edit_active_deck_in_codex();
            }
            KeyCode::Char('z') | KeyCode::Char('Z') => {
                self.equip_career_starter_deck();
            }
            KeyCode::Char('p') | KeyCode::Char('P') => {
                let n = self.catalog.presets().len().max(1);
                let next_p = (self.menu_p1_preset + 1) % n;
                self.set_active_deck(ActiveDeckRef::Preset(next_p));
            }
            KeyCode::Char('f') | KeyCode::Char('F') => {
                self.menu_first_player = self.menu_first_player.next();
            }
            KeyCode::Char('a') | KeyCode::Char('A') => {
                self.ai_difficulty = next_difficulty(self.ai_difficulty);
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                self.tour_start_selected();
            }
            _ => {}
        }
    }

    fn on_tournament_key(&mut self, code: KeyCode) {
        let total = TournamentCatalog::embedded().rounds().len().max(1);
        match code {
            KeyCode::Esc | KeyCode::Char('h') | KeyCode::Char('H') => self.open_menu(),
            KeyCode::Up => {
                self.tournament_cursor = self.tournament_cursor.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.tournament_cursor + 1 < total {
                    self.tournament_cursor += 1;
                }
            }
            KeyCode::Char('d') | KeyCode::Char('D') => self.open_deck_picker(),
            KeyCode::Char('e') | KeyCode::Char('E') => self.edit_active_deck_in_codex(),
            KeyCode::Char('z') | KeyCode::Char('Z') => self.equip_career_starter_deck(),
            KeyCode::Char('n') | KeyCode::Char('N') => self.start_new_tournament(),
            KeyCode::Char('x') | KeyCode::Char('X') => {
                if self
                    .tournament_session
                    .as_ref()
                    .is_some_and(|s| s.snapshot().can_retry)
                {
                    self.tournament_concede_current();
                } else {
                    self.abandon_tournament();
                }
            }
            KeyCode::Enter | KeyCode::Char(' ') => self.resume_or_advance_tournament(),
            _ => {}
        }
    }

    fn on_gold_saucer_key(&mut self, code: KeyCode) {
        let count = match self.gold_saucer_tab {
            GoldSaucerTab::Challenges => GoldSaucerCatalog::embedded().challenges().len(),
            GoldSaucerTab::Survival => GoldSaucerCatalog::embedded().survival_challenges().len(),
        };
        match code {
            KeyCode::Esc | KeyCode::Char('h') | KeyCode::Char('H') => self.open_menu(),
            KeyCode::Tab | KeyCode::Left | KeyCode::Right => {
                self.gold_saucer_tab = match self.gold_saucer_tab {
                    GoldSaucerTab::Challenges => GoldSaucerTab::Survival,
                    GoldSaucerTab::Survival => GoldSaucerTab::Challenges,
                };
                self.gold_saucer_cursor = 0;
            }
            KeyCode::Up if count > 0 => {
                self.gold_saucer_cursor = self.gold_saucer_cursor.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') if count > 0 => {
                if self.gold_saucer_cursor + 1 < count {
                    self.gold_saucer_cursor += 1;
                }
            }
            KeyCode::Char('d') | KeyCode::Char('D') => self.open_deck_picker(),
            KeyCode::Char('e') | KeyCode::Char('E') => self.edit_active_deck_in_codex(),
            KeyCode::Char('z') | KeyCode::Char('Z') => self.equip_career_starter_deck(),
            KeyCode::Char('x') | KeyCode::Char('X')
                if self.gold_saucer_tab == GoldSaucerTab::Survival =>
            {
                self.abandon_survival();
            }
            KeyCode::Char('n') | KeyCode::Char('N')
                if self.gold_saucer_tab == GoldSaucerTab::Survival =>
            {
                let list = GoldSaucerCatalog::embedded().survival_challenges();
                if let Some(def) =
                    list.get(self.gold_saucer_cursor.min(list.len().saturating_sub(1)))
                {
                    let id = def.id.clone();
                    self.start_new_survival(&id);
                }
            }
            KeyCode::Enter | KeyCode::Char(' ') => match self.gold_saucer_tab {
                GoldSaucerTab::Challenges => {
                    let list = GoldSaucerCatalog::embedded().challenges();
                    if let Some(ch) =
                        list.get(self.gold_saucer_cursor.min(list.len().saturating_sub(1)))
                    {
                        let id = ch.id.clone();
                        self.start_gold_saucer_challenge(&id, true);
                    }
                }
                GoldSaucerTab::Survival => {
                    let list = GoldSaucerCatalog::embedded().survival_challenges();
                    if let Some(def) =
                        list.get(self.gold_saucer_cursor.min(list.len().saturating_sub(1)))
                    {
                        let selected_id = def.id.clone();
                        let matches_active = self.survival_session.as_ref().is_some_and(|s| {
                            s.challenge_id() == selected_id && !s.status().is_finished()
                        });
                        if matches_active {
                            self.resume_or_advance_survival();
                        } else {
                            self.start_new_survival(&selected_id);
                        }
                    }
                }
            },
            _ => {}
        }
    }

    fn on_honor_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('h') | KeyCode::Char('H') => {
                self.open_menu();
            }
            KeyCode::Char('R') => {
                self.open_honor_reset_confirm();
            }
            _ => {}
        }
    }

    fn on_honor_reset_confirm_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('n') | KeyCode::Char('N') => {
                self.honor_reset_confirm_open = false;
                self.honor_reset_confirm_cursor = 0;
                self.status_line = tr(
                    self.locale,
                    "已取消重置，生涯进度已保留",
                    "Reset cancelled; career progress kept",
                )
                .into();
            }
            KeyCode::Left | KeyCode::Right | KeyCode::Tab => {
                self.honor_reset_confirm_cursor = 1 - self.honor_reset_confirm_cursor.min(1);
            }
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                self.confirm_reset_career_progress();
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                if self.honor_reset_confirm_cursor == 1 {
                    self.confirm_reset_career_progress();
                } else {
                    self.honor_reset_confirm_open = false;
                    self.honor_reset_confirm_cursor = 0;
                    self.status_line = tr(
                        self.locale,
                        "已取消重置，生涯进度已保留",
                        "Reset cancelled; career progress kept",
                    )
                    .into();
                }
            }
            _ => {}
        }
    }

    fn on_honor_reset_confirm_action(&mut self, action: InputAction) {
        match action {
            InputAction::Cancel => self.on_honor_reset_confirm_key(KeyCode::Esc),
            InputAction::MoveLeft | InputAction::MoveRight => {
                self.on_honor_reset_confirm_key(KeyCode::Tab);
            }
            InputAction::Confirm => self.on_honor_reset_confirm_key(KeyCode::Enter),
            _ => {}
        }
    }

    fn on_daily_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc => self.open_menu(),
            KeyCode::Left => self.daily_shift_date(-1),
            KeyCode::Right => self.daily_shift_date(1),
            KeyCode::Char('t') | KeyCode::Char('T') => self.daily_jump_today(),
            KeyCode::Char('u') | KeyCode::Char('U') | KeyCode::Tab => self.daily_toggle_deck_mode(),
            KeyCode::Char('d') | KeyCode::Char('D') => self.open_deck_picker(),
            KeyCode::Enter | KeyCode::Char(' ') => {
                self.start_daily_challenge(self.daily_selected_date, self.daily_use_shared_deck);
            }
            _ => {}
        }
    }

    fn on_draft_key(&mut self, code: KeyCode) {
        let is_drafting = self
            .draft_session
            .as_ref()
            .is_some_and(|s| s.phase() == DraftPhase::Drafting);
        match code {
            KeyCode::Esc => self.open_menu(),
            KeyCode::Left if is_drafting => {
                self.draft_choice_cursor = (self.draft_choice_cursor + 2) % 3;
            }
            KeyCode::Right if is_drafting => {
                self.draft_choice_cursor = (self.draft_choice_cursor + 1) % 3;
            }
            KeyCode::Char('1') if is_drafting => {
                self.draft_choice_cursor = 0;
                self.draft_pick_choice(0);
            }
            KeyCode::Char('2') if is_drafting => {
                self.draft_choice_cursor = 1;
                self.draft_pick_choice(1);
            }
            KeyCode::Char('3') if is_drafting => {
                self.draft_choice_cursor = 2;
                self.draft_pick_choice(2);
            }
            KeyCode::Char('x') | KeyCode::Char('X') => {
                self.open_draft_abandon_confirm();
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                self.draft_primary_action();
            }
            _ => {}
        }
    }

    fn on_draft_abandon_confirm_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc | KeyCode::Backspace => {
                self.draft_abandon_confirm_open = false;
                self.draft_abandon_confirm_cursor = 0;
            }
            KeyCode::Left | KeyCode::Right | KeyCode::Tab => {
                self.draft_abandon_confirm_cursor = 1 - self.draft_abandon_confirm_cursor;
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                if self.draft_abandon_confirm_cursor == 1 {
                    self.confirm_abandon_draft();
                } else {
                    self.draft_abandon_confirm_open = false;
                    self.draft_abandon_confirm_cursor = 0;
                }
            }
            _ => {}
        }
    }

    fn on_draft_abandon_confirm_action(&mut self, action: InputAction) {
        match action {
            InputAction::MoveLeft | InputAction::MoveRight => {
                self.draft_abandon_confirm_cursor = 1 - self.draft_abandon_confirm_cursor;
            }
            InputAction::Confirm => self.on_draft_abandon_confirm_key(KeyCode::Enter),
            InputAction::Cancel => self.on_draft_abandon_confirm_key(KeyCode::Esc),
            _ => {}
        }
    }

    fn on_workshop_key(&mut self, code: KeyCode) {
        if self.workshop.modal != WorkshopModal::None {
            self.on_workshop_modal_key(code);
            return;
        }
        let r = self.workshop.row;
        let c = self.workshop.col;
        let owner = self.workshop.edit_owner;

        match code {
            KeyCode::Esc => self.open_menu(),
            KeyCode::Up => self.workshop.row = r.saturating_sub(1),
            KeyCode::Down => {
                if r + 1 < ROWS {
                    self.workshop.row = r + 1;
                }
            }
            KeyCode::Left => self.workshop.col = c.saturating_sub(1),
            KeyCode::Right => {
                if c + 1 < COLS {
                    self.workshop.col = c + 1;
                }
            }
            KeyCode::Char('f') | KeyCode::Char('F') | KeyCode::Tab => {
                self.workshop.edit_owner = owner.opponent();
                self.workshop.clamp_hand_cursor();
                let side = if self.workshop.edit_owner == Player::P1 {
                    "P1"
                } else {
                    "P2"
                };
                self.status_line = format!(
                    "{}{side}",
                    tr4(
                        self.locale,
                        "当前编辑阵营切换为：",
                        "目前編輯陣營切換為：",
                        "Workshop active side: ",
                        "編集陣営を切替："
                    )
                );
            }
            KeyCode::Char('1') => {
                self.workshop.push_undo();
                let _ = self.workshop.draft.set_pawn(r, c, owner, 1);
            }
            KeyCode::Char('2') => {
                self.workshop.push_undo();
                let _ = self.workshop.draft.set_pawn(r, c, owner, 2);
            }
            KeyCode::Char('3') => {
                self.workshop.push_undo();
                let _ = self.workshop.draft.set_pawn(r, c, owner, 3);
            }
            KeyCode::Char('0') | KeyCode::Backspace => {
                self.workshop.push_undo();
                let _ = self.workshop.draft.clear_tile(r, c);
            }
            KeyCode::Delete => {
                let len = self.workshop.draft.hand(owner).len();
                if len > 0 {
                    self.workshop.push_undo();
                    let _ = self.workshop.draft.remove_hand_card(owner, len - 1);
                    self.workshop.clamp_hand_cursor();
                }
            }
            KeyCode::Char('c') | KeyCode::Char('C') => {
                self.workshop.push_undo();
                self.workshop.draft.clear_board();
                self.status_line = tr4(
                    self.locale,
                    "已清空 3×5 棋盘（可按 [Z] 撤销）",
                    "已清空 3×5 棋盤（可按 [Z] 復原）",
                    "Cleared 3x5 board ([Z] to undo)",
                    "3×5盤面を消去しました（[Z]で戻す）",
                )
                .into();
            }
            KeyCode::Char('+') | KeyCode::Char('=') => {
                let cur = self.workshop.draft.board[r][c].tile_bonus;
                let next = (cur + 1).clamp(
                    qbt_core::MIN_WORKSHOP_TILE_BONUS,
                    qbt_core::MAX_WORKSHOP_TILE_BONUS,
                );
                if next != cur {
                    self.workshop.push_undo();
                    let _ = self.workshop.draft.set_tile_bonus(r, c, next);
                }
            }
            KeyCode::Char('-') | KeyCode::Char('_') => {
                let cur = self.workshop.draft.board[r][c].tile_bonus;
                let next = (cur - 1).clamp(
                    qbt_core::MIN_WORKSHOP_TILE_BONUS,
                    qbt_core::MAX_WORKSHOP_TILE_BONUS,
                );
                if next != cur {
                    self.workshop.push_undo();
                    let _ = self.workshop.draft.set_tile_bonus(r, c, next);
                }
            }
            KeyCode::Char(']') => {
                if self.workshop.draft.board[r][c].card_id.is_some() {
                    self.workshop.push_undo();
                    let _ = self.workshop.draft.adjust_card_permanent_delta(r, c, 1);
                }
            }
            KeyCode::Char('[') => {
                if self.workshop.draft.board[r][c].card_id.is_some() {
                    self.workshop.push_undo();
                    let _ = self.workshop.draft.adjust_card_permanent_delta(r, c, -1);
                }
            }
            KeyCode::Char('d') | KeyCode::Char('D') => {
                self.workshop.push_undo();
                let next = !self.workshop.draft.no_turn_draw;
                self.workshop.draft.set_no_turn_draw(next);
            }
            KeyCode::Char('p') | KeyCode::Char('P') | KeyCode::Enter => {
                self.workshop.modal = WorkshopModal::CardPicker {
                    target: WorkshopPickerTarget::BoardCell,
                    filter: CodexFilter::All,
                    search: String::new(),
                    search_typing: false,
                    cursor: 0,
                };
            }
            KeyCode::Char('a') | KeyCode::Char('A') => {
                self.workshop.modal = WorkshopModal::CardPicker {
                    target: WorkshopPickerTarget::Hand(owner),
                    filter: CodexFilter::All,
                    search: String::new(),
                    search_typing: false,
                    cursor: 0,
                };
            }
            KeyCode::Char('z') | KeyCode::Char('Z') => {
                if self.workshop.undo() {
                    self.status_line = tr4(
                        self.locale,
                        "已撤销上一步残局编辑",
                        "已復原上一步殘局編輯",
                        "Undid last workshop edit",
                        "直前の編集を取り消しました",
                    )
                    .into();
                } else {
                    self.status_line = tr4(
                        self.locale,
                        "无可撤销的历史步骤",
                        "無可復原的歷史步驟",
                        "Nothing to undo",
                        "取り消せる履歴がありません",
                    )
                    .into();
                }
            }
            KeyCode::Char('v') | KeyCode::Char('V') => self.workshop_solve(),
            KeyCode::Char('t') | KeyCode::Char('T') => self.workshop_test_play(),
            KeyCode::Char('e') | KeyCode::Char('E') => self.workshop_export_qbp1(),
            KeyCode::Char('i') | KeyCode::Char('I') => {
                self.workshop.modal = WorkshopModal::ImportQbp1 { buf: String::new() };
            }
            KeyCode::Char('o') | KeyCode::Char('O') => {
                self.workshop.modal = WorkshopModal::OfficialClone { cursor: 0 };
            }
            KeyCode::Char('n') | KeyCode::Char('N') => {
                let buf = self.workshop.draft.title.clone();
                self.workshop.modal = WorkshopModal::RenameTitle { buf };
            }
            KeyCode::Char('w') | KeyCode::Char('W') => {
                let slot = self.workshop.slot;
                self.workshop_save_slot(slot);
            }
            KeyCode::Char('s') | KeyCode::Char('S') => {
                self.workshop.modal = WorkshopModal::SlotManager {
                    cursor: self.workshop.slot,
                };
            }
            KeyCode::Char('x') | KeyCode::Char('X') => {
                self.workshop.push_undo();
                self.workshop.draft =
                    WorkshopDraft::new(format!("Draft {}", self.workshop.slot + 1));
                self.workshop.clamp_hand_cursor();
                self.status_line = tr4(
                    self.locale,
                    "已新建空白残局草稿（可按 [Z] 恢复旧草稿）",
                    "已新建空白殘局草稿（可按 [Z] 恢復舊草稿）",
                    "Created fresh blank draft ([Z] to undo)",
                    "新規下書きを作成しました（[Z]で戻す）",
                )
                .into();
            }
            _ => {}
        }
    }

    fn on_workshop_modal_key(&mut self, code: KeyCode) {
        let modal = self.workshop.modal.clone();
        match modal {
            WorkshopModal::None => {}
            WorkshopModal::CardPicker {
                target,
                mut filter,
                mut search,
                mut search_typing,
                mut cursor,
            } => {
                if search_typing {
                    match code {
                        KeyCode::Esc | KeyCode::Enter => {
                            search_typing = false;
                        }
                        KeyCode::Backspace => {
                            search.pop();
                            cursor = 0;
                        }
                        KeyCode::Char(ch) if search.len() < 32 => {
                            search.push(ch);
                            cursor = 0;
                        }
                        _ => {}
                    }
                    self.workshop.modal = WorkshopModal::CardPicker {
                        target,
                        filter,
                        search,
                        search_typing,
                        cursor,
                    };
                    return;
                }

                let ids = workshop_filtered_cards(self.catalog, filter, &search, self.locale);
                let count = ids.len();
                match code {
                    KeyCode::Esc => {
                        self.workshop.modal = WorkshopModal::None;
                    }
                    KeyCode::Char('/') => {
                        self.workshop.modal = WorkshopModal::CardPicker {
                            target,
                            filter,
                            search,
                            search_typing: true,
                            cursor: 0,
                        };
                    }
                    KeyCode::Tab | KeyCode::Right => {
                        filter = filter.next();
                        self.workshop.modal = WorkshopModal::CardPicker {
                            target,
                            filter,
                            search,
                            search_typing: false,
                            cursor: 0,
                        };
                    }
                    KeyCode::Left => {
                        filter = filter.prev();
                        self.workshop.modal = WorkshopModal::CardPicker {
                            target,
                            filter,
                            search,
                            search_typing: false,
                            cursor: 0,
                        };
                    }
                    KeyCode::Up if count > 0 => {
                        cursor = cursor.saturating_sub(1);
                        self.workshop.modal = WorkshopModal::CardPicker {
                            target,
                            filter,
                            search,
                            search_typing: false,
                            cursor,
                        };
                    }
                    KeyCode::Down | KeyCode::Char('j') if count > 0 => {
                        if cursor + 1 < count {
                            cursor += 1;
                        }
                        self.workshop.modal = WorkshopModal::CardPicker {
                            target,
                            filter,
                            search,
                            search_typing: false,
                            cursor,
                        };
                    }
                    KeyCode::PageUp if count > 0 => {
                        cursor = cursor.saturating_sub(8);
                        self.workshop.modal = WorkshopModal::CardPicker {
                            target,
                            filter,
                            search,
                            search_typing: false,
                            cursor,
                        };
                    }
                    KeyCode::PageDown if count > 0 => {
                        cursor = (cursor + 8).min(count - 1);
                        self.workshop.modal = WorkshopModal::CardPicker {
                            target,
                            filter,
                            search,
                            search_typing: false,
                            cursor,
                        };
                    }
                    KeyCode::Enter | KeyCode::Char(' ') if count > 0 => {
                        let cid = ids[cursor.min(count - 1)];
                        self.workshop.push_undo();
                        match target {
                            WorkshopPickerTarget::BoardCell => {
                                let r = self.workshop.row;
                                let c = self.workshop.col;
                                let owner = self.workshop.edit_owner;
                                let _ = self.workshop.draft.place_card_with_catalog(
                                    r,
                                    c,
                                    owner,
                                    cid,
                                    self.catalog,
                                );
                                self.workshop.modal = WorkshopModal::None;
                            }
                            WorkshopPickerTarget::Hand(p) => {
                                if let Err(err) = self.workshop.draft.add_hand_card_with_catalog(
                                    p,
                                    cid,
                                    self.catalog,
                                ) {
                                    self.status_line = format!("Cannot add card: {err}");
                                } else {
                                    self.workshop.clamp_hand_cursor();
                                }
                                self.workshop.modal = WorkshopModal::None;
                            }
                        }
                    }
                    _ => {}
                }
            }
            WorkshopModal::OfficialClone { mut cursor } => {
                let count = PuzzleCatalog::embedded().len();
                match code {
                    KeyCode::Esc => self.workshop.modal = WorkshopModal::None,
                    KeyCode::Up if count > 0 => {
                        cursor = cursor.saturating_sub(1);
                        self.workshop.modal = WorkshopModal::OfficialClone { cursor };
                    }
                    KeyCode::Down | KeyCode::Char('j') if count > 0 => {
                        if cursor + 1 < count {
                            cursor += 1;
                        }
                        self.workshop.modal = WorkshopModal::OfficialClone { cursor };
                    }
                    KeyCode::Enter | KeyCode::Char(' ') if count > 0 => {
                        self.workshop.modal = WorkshopModal::None;
                        self.workshop_clone_official(cursor.min(count - 1));
                    }
                    _ => {}
                }
            }
            WorkshopModal::ImportQbp1 { mut buf } => match code {
                KeyCode::Esc => self.workshop.modal = WorkshopModal::None,
                KeyCode::Enter => {
                    self.workshop.modal = WorkshopModal::None;
                    self.workshop_import_qbp1(&buf);
                }
                KeyCode::Backspace => {
                    buf.pop();
                    self.workshop.modal = WorkshopModal::ImportQbp1 { buf };
                }
                KeyCode::Char(ch) if buf.len() < 180 => {
                    buf.push(ch);
                    self.workshop.modal = WorkshopModal::ImportQbp1 { buf };
                }
                _ => {}
            },
            WorkshopModal::RenameTitle { mut buf } => match code {
                KeyCode::Esc => self.workshop.modal = WorkshopModal::None,
                KeyCode::Enter => {
                    self.workshop.modal = WorkshopModal::None;
                    self.workshop.push_undo();
                    self.workshop.draft.set_title(buf.trim());
                }
                KeyCode::Backspace => {
                    buf.pop();
                    self.workshop.modal = WorkshopModal::RenameTitle { buf };
                }
                KeyCode::Char(ch) if buf.chars().count() < 40 => {
                    buf.push(ch);
                    self.workshop.modal = WorkshopModal::RenameTitle { buf };
                }
                _ => {}
            },
            WorkshopModal::SlotManager { mut cursor } => match code {
                KeyCode::Esc => self.workshop.modal = WorkshopModal::None,
                KeyCode::Up => {
                    cursor = cursor.saturating_sub(1);
                    self.workshop.modal = WorkshopModal::SlotManager { cursor };
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if cursor + 1 < WORKSHOP_DRAFT_SLOTS {
                        cursor += 1;
                    }
                    self.workshop.modal = WorkshopModal::SlotManager { cursor };
                }
                KeyCode::Enter | KeyCode::Char(' ') => {
                    self.workshop.modal = WorkshopModal::None;
                    self.workshop_load_slot(cursor);
                }
                KeyCode::Char('w') | KeyCode::Char('W') => {
                    self.workshop.modal = WorkshopModal::None;
                    self.workshop_save_slot(cursor);
                }
                _ => {}
            },
        }
    }

    fn on_codex_text_input_key(&mut self, code: KeyCode) {
        match self.codex_input_mode {
            CodexInputMode::Search => match code {
                KeyCode::Esc => {
                    self.codex_search.clear();
                    self.codex_input_mode = CodexInputMode::Normal;
                    self.clamp_codex_cursors();
                }
                KeyCode::Enter => {
                    self.codex_input_mode = CodexInputMode::Normal;
                    self.clamp_codex_cursors();
                }
                KeyCode::Backspace => {
                    self.codex_search.pop();
                    self.clamp_codex_cursors();
                }
                KeyCode::Char(ch) if self.codex_search.chars().count() < 24 => {
                    self.codex_search.push(ch);
                    self.codex_catalog_cursor = 0;
                    self.clamp_codex_cursors();
                }
                _ => {}
            },
            CodexInputMode::ImportCode => match code {
                KeyCode::Esc => {
                    self.codex_import_buf.clear();
                    self.codex_input_mode = CodexInputMode::Normal;
                }
                KeyCode::Enter => {
                    let raw = self.codex_import_buf.clone();
                    self.codex_input_mode = CodexInputMode::Normal;
                    self.codex_import_buf.clear();
                    self.codex_import_share_code(&raw);
                }
                KeyCode::Backspace => {
                    self.codex_import_buf.pop();
                }
                KeyCode::Char(ch) if self.codex_import_buf.len() < 48 => {
                    self.codex_import_buf.push(ch);
                }
                _ => {}
            },
            CodexInputMode::RenameDeck => match code {
                KeyCode::Esc => {
                    self.codex_rename_buf.clear();
                    self.codex_input_mode = CodexInputMode::Normal;
                }
                KeyCode::Enter => {
                    self.commit_codex_rename();
                }
                KeyCode::Backspace => {
                    self.codex_rename_buf.pop();
                }
                KeyCode::Char(ch)
                    if self.codex_rename_buf.chars().count() < MAX_DECK_NAME_CHARS =>
                {
                    self.codex_rename_buf.push(ch);
                }
                _ => {}
            },
            CodexInputMode::Normal => {}
        }
    }

    fn on_codex_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc | KeyCode::Char('H') => {
                self.open_menu();
            }
            KeyCode::Tab => {
                self.toggle_career_mode();
            }
            KeyCode::Left | KeyCode::Right => {
                self.codex_focus = match self.codex_focus {
                    CodexFocus::Catalog => CodexFocus::Deck,
                    CodexFocus::Deck => CodexFocus::Catalog,
                };
            }
            KeyCode::Char('/') => {
                self.codex_focus = CodexFocus::Catalog;
                self.codex_input_mode = CodexInputMode::Search;
                self.status_line = tr(
                    self.locale,
                    "搜索模式：输入编号/中文名/英文名实时过滤，[Enter]确认，[Esc]清空退出",
                    "Search: type ID / name to filter live, [Enter] apply, [Esc] clear",
                )
                .into();
            }
            KeyCode::Char('f') | KeyCode::Char('F') | KeyCode::Char(']') => {
                self.codex_filter = self.codex_filter.next();
                self.codex_catalog_cursor = 0;
                self.clamp_codex_cursors();
            }
            KeyCode::Char('[') => {
                self.codex_filter = self.codex_filter.prev();
                self.codex_catalog_cursor = 0;
                self.clamp_codex_cursors();
            }
            KeyCode::Up | KeyCode::Char('k') => match self.codex_focus {
                CodexFocus::Catalog => {
                    self.codex_catalog_cursor = self.codex_catalog_cursor.saturating_sub(1);
                }
                CodexFocus::Deck => {
                    self.codex_deck_cursor = self.codex_deck_cursor.saturating_sub(1);
                }
            },
            KeyCode::Down | KeyCode::Char('j') => match self.codex_focus {
                CodexFocus::Catalog => {
                    let len = self.codex_filtered_ids().len();
                    if self.codex_catalog_cursor + 1 < len {
                        self.codex_catalog_cursor += 1;
                    }
                }
                CodexFocus::Deck => {
                    let len = self.codex_grouped_deck().len();
                    if self.codex_deck_cursor + 1 < len {
                        self.codex_deck_cursor += 1;
                    }
                }
            },
            KeyCode::PageUp => {
                if self.codex_focus == CodexFocus::Catalog {
                    self.codex_catalog_cursor = self.codex_catalog_cursor.saturating_sub(10);
                }
            }
            KeyCode::PageDown => {
                if self.codex_focus == CodexFocus::Catalog {
                    let len = self.codex_filtered_ids().len();
                    if len > 0 {
                        self.codex_catalog_cursor = (self.codex_catalog_cursor + 10).min(len - 1);
                    }
                }
            }
            KeyCode::Enter | KeyCode::Char('+') | KeyCode::Char('=') => match self.codex_focus {
                CodexFocus::Catalog => {
                    if let Some(id) = self.codex_selected_card_id() {
                        self.codex_add_card(id);
                    }
                }
                CodexFocus::Deck => {
                    if let Some(id) = self.codex_selected_card_id() {
                        if code == KeyCode::Enter {
                            self.codex_remove_card(id);
                        } else {
                            self.codex_add_card(id);
                        }
                    }
                }
            },
            KeyCode::Char('-') | KeyCode::Backspace => {
                if let Some(id) = self.codex_selected_card_id() {
                    self.codex_remove_card(id);
                }
            }
            KeyCode::Char(c) if ('1'..='8').contains(&c) => {
                let slot = (c as usize) - ('1' as usize);
                self.select_codex_slot(slot);
            }
            KeyCode::Char('{') => {
                let prev = (self.codex_slot + CUSTOM_DECK_SLOTS - 1) % CUSTOM_DECK_SLOTS;
                self.select_codex_slot(prev);
            }
            KeyCode::Char('}') => {
                let next = (self.codex_slot + 1) % CUSTOM_DECK_SLOTS;
                self.select_codex_slot(next);
            }
            KeyCode::Char('n') | KeyCode::Char('N') => {
                self.start_codex_rename();
            }
            KeyCode::Char('u') | KeyCode::Char('U') => {
                let slot = self.codex_slot.min(CUSTOM_DECK_SLOTS - 1);
                self.set_active_deck(ActiveDeckRef::Custom(slot));
            }
            KeyCode::Char('x') | KeyCode::Char('X') => {
                let slot = self.codex_slot.min(CUSTOM_DECK_SLOTS - 1);
                self.custom_decks[slot].cards.clear();
                self.storage.set_custom_deck_slot(slot, Vec::new());
                self.clamp_codex_cursors();
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "已清空槽位 {}「{}」",
                        slot + 1,
                        self.custom_decks[slot].name
                    ),
                    Locale::ZhTw => format!(
                        "已清空槽位 {}「{}」",
                        slot + 1,
                        self.custom_decks[slot].name
                    ),
                    Locale::En => format!(
                        "Cleared Slot {} \"{}\"",
                        slot + 1,
                        self.custom_decks[slot].name
                    ),
                    Locale::Ja => format!(
                        "枠 {}「{}」を空にしました",
                        slot + 1,
                        self.custom_decks[slot].name
                    ),
                };
            }
            KeyCode::Char('p') | KeyCode::Char('P') => {
                self.codex_copy_next_preset();
            }
            KeyCode::Char('t') | KeyCode::Char('T') => {
                self.codex_jump_related_token_or_parent();
            }
            KeyCode::Char('c') | KeyCode::Char('C') => {
                self.codex_copy_share_code();
            }
            KeyCode::Char('i') | KeyCode::Char('I') => {
                self.codex_import_buf.clear();
                self.codex_input_mode = CodexInputMode::ImportCode;
                self.status_line = tr(
                    self.locale,
                    "导入分享码：粘贴或输入 38 位 QBC1- 分享码，[Enter]确认，[Esc]取消",
                    "Import QBC1-: paste/type 38-char code, [Enter] import, [Esc] cancel",
                )
                .into();
            }
            KeyCode::Char('s') | KeyCode::Char('S') => {
                self.start_custom_deck_match(true);
            }
            _ => {}
        }
    }

    fn on_replay_key(&mut self, code: KeyCode) {
        if matches!(code, KeyCode::Char('a') | KeyCode::Char('A')) {
            self.toggle_replay_coach();
            return;
        }
        if matches!(code, KeyCode::Char('t') | KeyCode::Char('T')) {
            self.toggle_replay_multipv();
            return;
        }
        if matches!(code, KeyCode::Char('s') | KeyCode::Char('S')) {
            self.toggle_multipv_search_mode();
            return;
        }
        let mpv_mode = self.multipv_search_mode;
        let Some(session) = self.replay_session.as_mut() else {
            self.open_menu();
            return;
        };
        let max_step = session.max_step();
        let return_screen = session.return_screen;
        match code {
            KeyCode::Left => {
                session.step = session.step.saturating_sub(1);
                session.event_scroll = 0;
                session.ensure_step_analysis(self.catalog);
                session.ensure_step_multipv(self.catalog, mpv_mode);
            }
            KeyCode::Right | KeyCode::Char(' ') => {
                if session.step < max_step {
                    session.step += 1;
                    session.event_scroll = 0;
                    session.ensure_step_analysis(self.catalog);
                    session.ensure_step_multipv(self.catalog, mpv_mode);
                }
            }
            KeyCode::Home | KeyCode::Char('0') => {
                session.step = 0;
                session.event_scroll = 0;
                session.ensure_step_analysis(self.catalog);
                session.ensure_step_multipv(self.catalog, mpv_mode);
            }
            KeyCode::End => {
                session.step = max_step;
                session.event_scroll = 0;
                session.ensure_step_analysis(self.catalog);
                session.ensure_step_multipv(self.catalog, mpv_mode);
            }
            KeyCode::Char(c) if ('1'..='3').contains(&c) => {
                let idx = (c as usize) - ('1' as usize);
                if let Some(target_step) = session
                    .coach_report
                    .as_ref()
                    .and_then(|r| r.moments.get(idx))
                    .map(|m| m.step)
                {
                    session.step = target_step.min(max_step);
                    session.event_scroll = 0;
                    session.coach_enabled = true;
                    session.ensure_step_analysis(self.catalog);
                    session.ensure_step_multipv(self.catalog, mpv_mode);
                    self.status_line = match self.locale {
                        Locale::ZhCn => {
                            format!("已直跳 AI Coach 关键点 #{}: 第 {} 步", idx + 1, target_step)
                        }
                        Locale::ZhTw => {
                            format!("已直跳 AI Coach 關鍵點 #{}: 第 {} 步", idx + 1, target_step)
                        }
                        Locale::En => format!(
                            "Jumped to AI Coach moment #{}: Step {}",
                            idx + 1,
                            target_step
                        ),
                        Locale::Ja => {
                            format!("AIコーチ重要点 #{}（{}手目）へ移動", idx + 1, target_step)
                        }
                    };
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                session.board_row = session.board_row.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if session.board_row + 1 < ROWS {
                    session.board_row += 1;
                }
            }
            KeyCode::Char('[') => {
                session.board_col = session.board_col.saturating_sub(1);
            }
            KeyCode::Char(']') => {
                if session.board_col + 1 < COLS {
                    session.board_col += 1;
                }
            }
            KeyCode::Char('r') | KeyCode::Char('R') => {
                self.rematch_current_kind(true);
            }
            KeyCode::Char('h') | KeyCode::Char('H') => {
                self.open_menu();
            }
            KeyCode::Esc | KeyCode::Char('v') | KeyCode::Char('V') => {
                if return_screen == ScreenMode::Menu {
                    self.open_menu();
                } else {
                    self.screen = ScreenMode::Tabletop;
                    self.show_finished_overlay = true;
                }
            }
            _ => {}
        }
    }

    fn on_gallery_key(&mut self, code: KeyCode) {
        let n = self.gallery_card_ids().len().max(1);
        match code {
            KeyCode::Esc => {
                self.screen = self.prev_screen;
            }
            KeyCode::Char('s') | KeyCode::Char('S') => {
                self.gallery_layout = match self.gallery_layout {
                    GalleryLayout::SingleDetail => GalleryLayout::GridAll,
                    GalleryLayout::GridAll => GalleryLayout::SingleDetail,
                };
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if self.gallery_layout == GalleryLayout::GridAll {
                    self.gallery_index = (self.gallery_index + n - 4.min(n)) % n;
                } else {
                    self.gallery_index = (self.gallery_index + n - 1) % n;
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.gallery_layout == GalleryLayout::GridAll {
                    self.gallery_index = (self.gallery_index + 4.min(n)) % n;
                } else {
                    self.gallery_index = (self.gallery_index + 1) % n;
                }
            }
            KeyCode::Left => {
                self.gallery_index = (self.gallery_index + n - 1) % n;
            }
            KeyCode::Right => {
                self.gallery_index = (self.gallery_index + 1) % n;
            }
            KeyCode::PageUp => {
                self.gallery_index = self.gallery_index.saturating_sub(8);
            }
            KeyCode::PageDown => {
                self.gallery_index = (self.gallery_index + 8).min(n - 1);
            }
            KeyCode::Char(c) if ('1'..='8').contains(&c) => {
                let page_base = (self.gallery_index / 8) * 8;
                let idx = page_base + ((c as usize) - ('1' as usize));
                if idx < n {
                    self.gallery_index = idx;
                }
            }
            _ => {}
        }
    }

    fn on_tabletop_key(&mut self, key: KeyEvent) {
        let code = key.code;
        if self.hotseat_curtain.is_some() {
            match code {
                KeyCode::Enter | KeyCode::Char(' ') => self.reveal_hotseat_curtain(),
                KeyCode::Esc => {
                    self.pause_menu_open = true;
                    self.pause_menu_cursor = 0;
                }
                _ => {}
            }
            return;
        }
        match self.game.phase {
            Phase::Mulligan => {
                self.on_mulligan_key(code);
                return;
            }
            Phase::Finished => {
                if self.presenter.is_blocking() {
                    if matches!(code, KeyCode::Enter | KeyCode::Char(' ')) {
                        self.skip_presentation_beat();
                    }
                    return;
                }
                self.on_finished_key(code);
                return;
            }
            Phase::Playing => {}
        }

        match code {
            KeyCode::Char('x') | KeyCode::Char('X') => self.toggle_tabletop_multipv(),
            KeyCode::Char('f') | KeyCode::Char('F') if self.tabletop_multipv_open => {
                self.toggle_multipv_search_mode();
            }
            KeyCode::Char('r') | KeyCode::Char('R') => self.rematch_current_kind(false),
            KeyCode::Char('n') | KeyCode::Char('N') => self.rematch_current_kind(true),
            KeyCode::Char('H') => {
                self.open_menu();
            }
            _ => {}
        }
    }

    pub fn skip_presentation_beat(&mut self) {
        let speed = self.controls.anim_speed;
        if let Some(cmd) = self.presenter.skip_current(speed) {
            self.handle_presenter_command(cmd);
        }
    }

    fn on_tabletop_action(&mut self, action: InputAction) {
        if self.hotseat_curtain.is_some() {
            match action {
                InputAction::Confirm | InputAction::SkipAnim => self.reveal_hotseat_curtain(),
                InputAction::Cancel => {
                    self.pause_menu_open = true;
                    self.pause_menu_cursor = 0;
                }
                _ => {}
            }
            return;
        }
        match self.game.phase {
            Phase::Mulligan => {
                match action {
                    InputAction::MoveLeft => self.on_mulligan_key(KeyCode::Left),
                    InputAction::MoveRight => self.on_mulligan_key(KeyCode::Right),
                    InputAction::InspectBoard => self.on_mulligan_key(KeyCode::Char(' ')),
                    InputAction::Confirm => self.commit_mulligan(),
                    InputAction::Cancel => self.open_menu(),
                    InputAction::SelectSlot(idx) if idx < OPENING_HAND_SIZE => {
                        self.mulligan_cursor = idx;
                        self.toggle_mulligan_slot(idx);
                    }
                    _ => {}
                }
                return;
            }
            Phase::Finished => {
                if self.presenter.is_blocking() {
                    if matches!(action, InputAction::Confirm | InputAction::SkipAnim) {
                        self.skip_presentation_beat();
                    }
                    return;
                }
                match action {
                    InputAction::Confirm | InputAction::Rematch => self.rematch_current_kind(true),
                    InputAction::Cancel => self.on_finished_key(KeyCode::Esc),
                    InputAction::InspectBoard => self.open_replay(),
                    _ => {}
                }
                return;
            }
            Phase::Playing => {}
        }

        // During non-interactive presentation beats (P1 commit/resolve, opponent scan, auto-pass),
        // Confirm/Space fast-forwards the current beat cleanly; Cancel opens pause menu.
        if self.presenter.is_blocking() {
            match action {
                InputAction::Confirm | InputAction::SkipAnim => self.skip_presentation_beat(),
                InputAction::Cancel => {
                    self.pause_menu_open = true;
                    self.pause_menu_cursor = 0;
                }
                _ => {}
            }
            return;
        }

        // Safety check: in AI modes, if P2 is to act while presenter is idle, kick off CheckNextTurn.
        // In Hotseat 2P, if turn belongs to the other human player not yet revealed, raise Privacy Curtain.
        let actor = self.active_human_player();
        if self.game.turn != actor || (!self.is_hotseat() && self.game.turn != Player::P1) {
            self.handle_presenter_command(PresenterCommand::CheckNextTurn);
            return;
        }
        let hand_len = self.game.hands[actor.index()].len();

        match action {
            InputAction::Rematch => {
                self.rematch_current_kind(false);
                return;
            }
            InputAction::Pass => {
                if self.exec_pass_move(actor).is_ok() {
                    self.selected_hand = None;
                    self.play_state = PlayInputState::SelectCard;
                    self.status_line = if self.is_hotseat() {
                        let p_tag = if actor == Player::P1 { "P1" } else { "P2" };
                        match self.locale {
                            Locale::ZhCn => format!("{p_tag} 选择了 PASS"),
                            Locale::ZhTw => format!("{p_tag} 選擇了 PASS"),
                            Locale::En => format!("{p_tag} passed"),
                            Locale::Ja => format!("{p_tag} がパスしました"),
                        }
                    } else {
                        tr(self.locale, "你选择了 PASS", "You passed").into()
                    };
                    self.handle_presenter_command(PresenterCommand::CheckNextTurn);
                }
                return;
            }
            InputAction::SelectSlot(idx) => {
                if idx < hand_len {
                    self.select_hand_slot(idx);
                }
                return;
            }
            _ => {}
        }

        match self.play_state {
            PlayInputState::SelectCard => match action {
                // Strictly locked inside hand dock: Up/Down NEVER jump into the board!
                InputAction::MoveLeft => {
                    self.hand_cursor = self.hand_cursor.saturating_sub(1);
                }
                InputAction::MoveRight => {
                    if self.hand_cursor + 1 < hand_len {
                        self.hand_cursor += 1;
                    }
                }
                InputAction::MoveUp | InputAction::MoveDown => {}
                InputAction::Confirm => {
                    if self.hand_cursor < hand_len {
                        self.select_hand_slot(self.hand_cursor);
                    }
                }
                InputAction::InspectBoard => {
                    self.selected_hand = None;
                    self.play_state = PlayInputState::InspectBoard;
                    self.status_line = tr(
                        self.locale,
                        "[检视棋盘 · 按 取消/退回 返回选牌]",
                        "[InspectBoard · Press Cancel/Tab to return]",
                    )
                    .into();
                }
                InputAction::Cancel => {
                    // Never quit match directly on Esc in SelectCard — open lightweight pause menu!
                    self.pause_menu_open = true;
                    self.pause_menu_cursor = 0;
                }
                _ => {}
            },
            PlayInputState::PlaceCard => match action {
                // Strictly locked inside 3x5 board: bottom row Down NEVER drops to hand!
                InputAction::MoveUp => {
                    self.board_row = self.board_row.saturating_sub(1);
                }
                InputAction::MoveDown => {
                    if self.board_row + 1 < ROWS {
                        self.board_row += 1;
                    }
                }
                InputAction::MoveLeft => {
                    self.board_col = self.board_col.saturating_sub(1);
                }
                InputAction::MoveRight => {
                    if self.board_col + 1 < COLS {
                        self.board_col += 1;
                    }
                }
                InputAction::Confirm => {
                    self.try_play_selected(self.board_row, self.board_col);
                }
                InputAction::Cancel => {
                    // Sole exit back to SelectCard, preserving current hand_cursor!
                    self.selected_hand = None;
                    self.play_state = PlayInputState::SelectCard;
                    self.status_line = tr(
                        self.locale,
                        "已解锁手牌，返回 [选牌态]（保留原手牌索引）",
                        "Card unlocked — returned to [SelectCard]",
                    )
                    .into();
                }
                _ => {}
            },
            PlayInputState::InspectBoard => match action {
                InputAction::MoveUp => {
                    self.board_row = self.board_row.saturating_sub(1);
                }
                InputAction::MoveDown => {
                    if self.board_row + 1 < ROWS {
                        self.board_row += 1;
                    }
                }
                InputAction::MoveLeft => {
                    self.board_col = self.board_col.saturating_sub(1);
                }
                InputAction::MoveRight => {
                    if self.board_col + 1 < COLS {
                        self.board_col += 1;
                    }
                }
                InputAction::Cancel | InputAction::InspectBoard => {
                    self.play_state = PlayInputState::SelectCard;
                    self.status_line = tr(
                        self.locale,
                        "已退出检视棋盘，返回 [选牌态]",
                        "Exited inspect mode — [SelectCard]",
                    )
                    .into();
                }
                _ => {}
            },
        }
    }

    fn on_mulligan_key(&mut self, code: KeyCode) {
        let actor = self.active_human_player();
        let hand_len = self.game.hands[actor.index()].len().min(OPENING_HAND_SIZE);
        if hand_len == 0 {
            return;
        }
        match code {
            KeyCode::Left => {
                self.mulligan_cursor = self.mulligan_cursor.saturating_sub(1);
            }
            KeyCode::Right => {
                if self.mulligan_cursor + 1 < hand_len {
                    self.mulligan_cursor += 1;
                }
            }
            KeyCode::Char(' ') => {
                self.toggle_mulligan_slot(self.mulligan_cursor);
            }
            KeyCode::Char(c) if ('1'..='5').contains(&c) => {
                let idx = (c as usize) - ('1' as usize);
                if idx < hand_len {
                    self.mulligan_cursor = idx;
                    self.toggle_mulligan_slot(idx);
                }
            }
            KeyCode::Char('a') | KeyCode::Char('A') => {
                let all_marked = self.mulligan_marks.iter().take(hand_len).all(|&m| m);
                for mark in self.mulligan_marks.iter_mut().take(hand_len) {
                    *mark = !all_marked;
                }
                self.update_mulligan_status();
            }
            KeyCode::Enter => {
                self.commit_mulligan();
            }
            KeyCode::Esc | KeyCode::Char('H') => {
                self.open_menu();
            }
            _ => {}
        }
    }

    fn toggle_mulligan_slot(&mut self, idx: usize) {
        if idx < OPENING_HAND_SIZE {
            self.mulligan_marks[idx] = !self.mulligan_marks[idx];
            self.update_mulligan_status();
        }
    }

    fn update_mulligan_status(&mut self) {
        let count = self.mulligan_marks.iter().filter(|&&m| m).count();
        let prefix = if self.is_hotseat() {
            if self.hotseat_mulligan_player == Player::P1 {
                "P1 "
            } else {
                "P2 "
            }
        } else {
            ""
        };
        self.status_line = match self.locale {
            Locale::ZhCn => format!(
                "{prefix}开局换牌：已勾选 {count}/5 张 — [Space/1-5]勾选 [A]全选/清空 [Enter]确认"
            ),
            Locale::ZhTw => format!(
                "{prefix}開局換牌：已勾選 {count}/5 張 — [Space/1-5]勾選 [A]全選/清空 [Enter]確認"
            ),
            Locale::En => {
                format!(
                    "{prefix}Mulligan: {count}/5 marked — [Space/1-5]Toggle [A]All [Enter]Confirm"
                )
            }
            Locale::Ja => {
                format!("{prefix}マリガン：{count}/5枚選択 — [Space/1-5]切替 [A]全選択 [Enter]決定")
            }
        };
    }

    pub fn commit_mulligan(&mut self) {
        if self.game.phase != Phase::Mulligan {
            return;
        }
        let chosen_indices: Vec<usize> = self
            .mulligan_marks
            .iter()
            .enumerate()
            .filter_map(|(i, &mark)| if mark { Some(i) } else { None })
            .collect();

        if self.is_hotseat() {
            let actor = self.hotseat_mulligan_player;
            if let Err(err) = self.exec_mulligan_player(actor, &chosen_indices) {
                self.status_line = format!("换牌失败：{err}");
                return;
            }
            let swapped = chosen_indices.len();
            self.mulligan_marks = [false; OPENING_HAND_SIZE];
            self.mulligan_cursor = 0;

            if actor == Player::P1 {
                self.game
                    .history
                    .push(format!("P1 起手换牌完成（换 {swapped} 张）"));
                self.hotseat_mulligan_player = Player::P2;
                self.hotseat_curtain = Some(HotseatCurtain {
                    next_player: Player::P2,
                    reason: HotseatCurtainReason::OpeningMulligan,
                });
                self.status_line = tr4(
                    self.locale,
                    "P1 换牌完成 · 防偷看切换幕：请交给 P2，按 [Enter/Space] 翻开 P2 起手牌",
                    "P1 換牌完成 · 防偷看切換幕：請交給 P2，按 [Enter/Space] 翻開 P2 起手牌",
                    "P1 mulligan done · Privacy Curtain: pass to P2 & press [Enter/Space] to reveal P2 hand",
                    "P1 マリガン完了 · 覗き見防止幕：P2 へ交代し [Enter/Space] で手札を表示",
                )
                .into();
                return;
            }

            // P2 finished Mulligan -> Game enters Phase::Playing
            self.game
                .history
                .push(format!("P2 起手换牌完成（换 {swapped} 张）"));
            self.hand_cursor = 0;
            self.selected_hand = None;
            self.play_state = PlayInputState::SelectCard;
            self.show_finished_overlay = false;
            self.board_row = 1;
            self.board_col = if self.game.turn == Player::P1 {
                0
            } else {
                COLS - 1
            };

            if self.game.turn != Player::P2 {
                // Turn belongs to P1 while P2 was just looking at the screen -> raise anti-peek curtain!
                self.hotseat_curtain = Some(HotseatCurtain {
                    next_player: self.game.turn,
                    reason: HotseatCurtainReason::TurnHandoff,
                });
                self.status_line = tr4(
                    self.locale,
                    "双人换牌完成 · 防偷看切换幕：P1 先手，请交给 P1 按 [Enter/Space] 开战",
                    "雙人換牌完成 · 防偷看切換幕：P1 先手，請交給 P1 按 [Enter/Space] 開戰",
                    "Both mulligans done · Privacy Curtain: P1 first — pass to P1 & press [Enter/Space]",
                    "マリガン完了 · 覗き見防止幕：P1 先攻 — P1 へ交代し [Enter/Space] で開始",
                )
                .into();
            } else {
                // P2 goes first and is already looking at the screen
                self.hotseat_last_revealed_player = Some(Player::P2);
                self.presenter
                    .start_opening_banner(Player::P2, self.controls.anim_speed);
                self.status_line = tr4(
                    self.locale,
                    "双人换牌完成（P2 先手）— ←/→选手牌 · Enter/1-5锁定落子",
                    "雙人換牌完成（P2 先手）— ←/→選手牌 · Enter/1-5鎖定落子",
                    "Both mulligans done (P2 first) — Lt/Rt hand · Enter/1-5 lock",
                    "マリガン完了（P2 先攻）— ←/→手札選択・Enter/1-5配置",
                )
                .into();
                self.drain_instant_presentation();
            }
            return;
        }

        if let Err(err) = self.exec_mulligan_player(Player::P1, &chosen_indices) {
            self.status_line = format!("换牌失败：{err}");
            return;
        }

        // Fair AI mulligan using strictly public BotView (AI's own 5 opening cards only)
        let ai_view = observe_game(&self.game, Player::P2);
        let ai_indices = choose_ai_mulligan_from_view(&ai_view, self.catalog);
        let _ = self.exec_mulligan_player(Player::P2, &ai_indices);

        self.mulligan_marks = [false; OPENING_HAND_SIZE];
        self.hand_cursor = 0;
        self.selected_hand = None;
        self.play_state = PlayInputState::SelectCard;
        self.show_finished_overlay = false;
        self.board_row = 1;
        self.board_col = 0;

        let p1_swapped = chosen_indices.len();
        let ai_swapped = ai_indices.len();
        self.game.history.push(format!(
            "开局换牌完成（P1 换 {p1_swapped} 张，AI 换 {ai_swapped} 张）"
        ));

        self.presenter
            .start_opening_banner(self.game.turn, self.controls.anim_speed);
        if self.game.turn == Player::P2 && self.game.phase == Phase::Playing {
            self.status_line = match self.locale {
                Locale::ZhCn => {
                    format!("换牌完成（对手先手）：你换 {p1_swapped} 张，对手换 {ai_swapped} 张")
                }
                Locale::ZhTw => {
                    format!("換牌完成（對手先手）：你換 {p1_swapped} 張，對手換 {ai_swapped} 張")
                }
                Locale::En => format!(
                    "Mulligan done (Opponent first): P1 swapped {p1_swapped}, AI swapped {ai_swapped}"
                ),
                Locale::Ja => {
                    format!("マリガン完了（相手先攻）：P1 {p1_swapped}枚 / AI {ai_swapped}枚交換")
                }
            };
        } else {
            self.status_line = match self.locale {
                Locale::ZhCn => format!(
                    "换牌完成（P1 先手）：你换 {p1_swapped} 张，AI 换 {ai_swapped} 张 — ←/→选手牌 · Enter/1-5锁定落子"
                ),
                Locale::ZhTw => format!(
                    "換牌完成（P1 先手）：你換 {p1_swapped} 張，AI 換 {ai_swapped} 張 — ←/→選手牌 · Enter/1-5鎖定落子"
                ),
                Locale::En => format!(
                    "Mulligan done (P1 first): swapped {p1_swapped}/{ai_swapped} — Lt/Rt hand · Enter/1-5 lock"
                ),
                Locale::Ja => format!(
                    "マリガン完了（P1先攻）：{p1_swapped}/{ai_swapped}枚交換 — ←/→手札選択・Enter/1-5配置"
                ),
            };
        }
        self.drain_instant_presentation();
    }

    fn on_finished_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Enter
            | KeyCode::Char('r')
            | KeyCode::Char('R')
            | KeyCode::Char('n')
            | KeyCode::Char('N') => {
                self.rematch_current_kind(true);
            }
            KeyCode::Char('h') | KeyCode::Char('H') | KeyCode::Esc => match self.match_kind {
                MatchKind::Tournament { .. } => self.open_tournament(),
                MatchKind::GoldSaucerChallenge { .. } | MatchKind::GoldSaucerSurvival { .. } => {
                    self.open_gold_saucer()
                }
                MatchKind::DailyChallenge { .. } => self.open_daily(),
                MatchKind::MakoDraft { .. } => self.open_draft(),
                _ => self.open_menu(),
            },
            KeyCode::Char('v') | KeyCode::Char('V') => {
                self.open_replay();
            }
            _ => {}
        }
    }

    pub fn on_mouse(&mut self, mouse: MouseEvent) {
        let pos = Position::new(mouse.column, mouse.row);
        if self.honor_reset_confirm_open {
            if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                if self
                    .hit_map
                    .honor_reset_btn_cancel
                    .is_some_and(|r| r.contains(pos))
                {
                    self.honor_reset_confirm_open = false;
                    self.honor_reset_confirm_cursor = 0;
                    self.status_line = tr(
                        self.locale,
                        "已取消重置，生涯进度已保留",
                        "Reset cancelled; career progress kept",
                    )
                    .into();
                    return;
                }
                if self
                    .hit_map
                    .honor_reset_btn_confirm
                    .is_some_and(|r| r.contains(pos))
                {
                    self.confirm_reset_career_progress();
                    return;
                }
            } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                self.honor_reset_confirm_open = false;
                self.honor_reset_confirm_cursor = 0;
            }
            return;
        }
        if self.draft_abandon_confirm_open {
            if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                if self
                    .hit_map
                    .draft_confirm_cancel
                    .is_some_and(|r| r.contains(pos))
                {
                    self.draft_abandon_confirm_open = false;
                    self.draft_abandon_confirm_cursor = 0;
                    return;
                }
                if self
                    .hit_map
                    .draft_confirm_ok
                    .is_some_and(|r| r.contains(pos))
                {
                    self.confirm_abandon_draft();
                    return;
                }
            } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                self.draft_abandon_confirm_open = false;
                self.draft_abandon_confirm_cursor = 0;
            }
            return;
        }
        if self.deck_picker_open {
            if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                for &(deck_ref, rect) in &self.hit_map.deck_picker_rows {
                    if rect.contains(pos) {
                        if self.deck_picker_for_p2 {
                            self.set_p2_deck(deck_ref);
                        } else {
                            self.set_active_deck(deck_ref);
                        }
                        self.deck_picker_open = false;
                        self.deck_picker_for_p2 = false;
                        return;
                    }
                }
            } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                self.deck_picker_open = false;
                self.deck_picker_for_p2 = false;
            }
            return;
        }
        match self.screen {
            ScreenMode::Menu => {
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    if self.menu_history_open {
                        for &(idx, rect) in &self.hit_map.menu_history_rows {
                            if rect.contains(pos) {
                                self.menu_history_cursor = idx;
                                self.open_saved_replay(idx);
                                return;
                            }
                        }
                        return;
                    }
                    for (idx, &(item, rect)) in self.hit_map.menu_items.iter().enumerate() {
                        if rect.contains(pos) {
                            if self.menu_cursor == idx {
                                self.activate_menu_item(item);
                            } else {
                                self.menu_cursor = idx;
                            }
                            return;
                        }
                    }
                    if self
                        .hit_map
                        .menu_btn_career_toggle
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.toggle_career_mode();
                        return;
                    }
                    if self
                        .hit_map
                        .menu_btn_career_starter
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.equip_career_starter_deck();
                        return;
                    }
                    if self
                        .hit_map
                        .menu_btn_deck_pick
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.open_deck_picker();
                        return;
                    }
                    if self
                        .hit_map
                        .menu_btn_deck_edit
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.edit_active_deck_in_codex();
                        return;
                    }
                    if self.hit_map.menu_btn_start.is_some_and(|r| r.contains(pos)) {
                        let item = self.current_menu_item();
                        self.activate_menu_item(item);
                        return;
                    }
                    if self.hit_map.menu_btn_first.is_some_and(|r| r.contains(pos)) {
                        self.menu_first_player = self.menu_first_player.next();
                        return;
                    }
                    if self
                        .hit_map
                        .menu_btn_vs_mode
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.toggle_free_battle_hotseat();
                        return;
                    }
                    if self
                        .hit_map
                        .menu_btn_p2_engine
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.cycle_p2_engine_backend();
                        return;
                    }
                    if self
                        .hit_map
                        .menu_btn_ai_deck
                        .is_some_and(|r| r.contains(pos))
                    {
                        if self.menu_hotseat_2p {
                            self.open_p2_deck_picker();
                        } else {
                            self.cycle_p2_deck(1);
                        }
                        return;
                    }
                    if self
                        .hit_map
                        .menu_btn_ai_diff
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.ai_difficulty = next_difficulty(self.ai_difficulty);
                        return;
                    }
                    if self.hit_map.menu_btn_demo.is_some_and(|r| r.contains(pos)) {
                        self.start_demo_showcase();
                    }
                }
            }
            ScreenMode::Carnival => {
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    if self.carnival_view == CarnivalView::Select {
                        for &(filter, rect) in &self.hit_map.carnival_filter_tabs {
                            if rect.contains(pos) {
                                self.carnival_filter = filter;
                                self.carnival_cursor = 0;
                                return;
                            }
                        }
                        if self
                            .hit_map
                            .carnival_btn_start
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.carnival_start_selected();
                            return;
                        }
                        if self
                            .hit_map
                            .carnival_btn_import
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.carnival_import_buf.clear();
                            self.carnival_import_mode = true;
                            return;
                        }
                        let filtered = self.carnival_filtered_indices();
                        for &(p_idx, rect) in &self.hit_map.carnival_rows {
                            if rect.contains(pos)
                                && let Some(c) = filtered.iter().position(|&i| i == p_idx)
                            {
                                self.carnival_cursor = c;
                                return;
                            }
                        }
                    } else {
                        for (idx, rect) in self.hit_map.hand_slots.iter().enumerate() {
                            if rect.contains(pos) {
                                self.carnival_lock_hand_slot(idx);
                                return;
                            }
                        }
                        for r in 0..ROWS {
                            for c in 0..COLS {
                                if self.hit_map.board_cells[r][c].contains(pos) {
                                    let in_place = self
                                        .carnival_play
                                        .as_ref()
                                        .is_some_and(|p| p.play_state == PlayInputState::PlaceCard);
                                    if let Some(play) = self.carnival_play.as_mut() {
                                        play.board_row = r;
                                        play.board_col = c;
                                    }
                                    if in_place {
                                        self.carnival_play_selected(r, c);
                                    }
                                    return;
                                }
                            }
                        }
                    }
                } else if self.carnival_view == CarnivalView::Play {
                    match mouse.kind {
                        MouseEventKind::Down(MouseButton::Right) => {
                            self.on_carnival_play_action(InputAction::Cancel);
                        }
                        MouseEventKind::Moved => {
                            if let Some(play) = self.carnival_play.as_mut()
                                && matches!(
                                    play.play_state,
                                    PlayInputState::PlaceCard | PlayInputState::InspectBoard
                                )
                            {
                                for (r, row_cells) in self.hit_map.board_cells.iter().enumerate() {
                                    for (c, cell) in row_cells.iter().enumerate() {
                                        if cell.contains(pos) {
                                            play.board_row = r;
                                            play.board_col = c;
                                            return;
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            ScreenMode::Tour => {
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    for &(tab_idx, rect) in &self.hit_map.tour_region_tabs {
                        if rect.contains(pos) {
                            self.tour_region_idx = tab_idx;
                            self.tour_cursor = 0;
                            self.sync_tour_difficulty_default();
                            return;
                        }
                    }
                    if self.hit_map.tour_btn_start.is_some_and(|r| r.contains(pos)) {
                        self.tour_start_selected();
                        return;
                    }
                    if self.hit_map.tour_btn_deck.is_some_and(|r| r.contains(pos)) {
                        self.open_deck_picker();
                        return;
                    }
                    if self
                        .hit_map
                        .tour_btn_edit_deck
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.edit_active_deck_in_codex();
                        return;
                    }
                    let filtered = self.tour_filtered_indices();
                    for &(entry_idx, rect) in &self.hit_map.tour_rows {
                        if rect.contains(pos)
                            && let Some(c) = filtered.iter().position(|&i| i == entry_idx)
                        {
                            self.tour_cursor = c;
                            self.sync_tour_difficulty_default();
                            return;
                        }
                    }
                }
            }
            ScreenMode::Tournament => {
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    for &(r_idx, rect) in &self.hit_map.tournament_rows {
                        if rect.contains(pos) {
                            self.tournament_cursor = r_idx;
                            return;
                        }
                    }
                    if self
                        .hit_map
                        .tournament_btn_primary
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.resume_or_advance_tournament();
                        return;
                    }
                    if self
                        .hit_map
                        .tournament_btn_secondary
                        .is_some_and(|r| r.contains(pos))
                    {
                        if self
                            .tournament_session
                            .as_ref()
                            .is_some_and(|s| s.snapshot().can_retry)
                        {
                            self.tournament_concede_current();
                        } else {
                            self.abandon_tournament();
                        }
                        return;
                    }
                    if self
                        .hit_map
                        .tournament_btn_deck
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.open_deck_picker();
                    }
                }
            }
            ScreenMode::GoldSaucer => {
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    for &(tab, rect) in &self.hit_map.gold_saucer_tabs {
                        if rect.contains(pos) {
                            self.gold_saucer_tab = tab;
                            self.gold_saucer_cursor = 0;
                            return;
                        }
                    }
                    for &(idx, rect) in &self.hit_map.gold_saucer_rows {
                        if rect.contains(pos) {
                            self.gold_saucer_cursor = idx;
                            return;
                        }
                    }
                    if self
                        .hit_map
                        .gold_saucer_btn_primary
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.on_gold_saucer_key(KeyCode::Enter);
                        return;
                    }
                    if self
                        .hit_map
                        .gold_saucer_btn_secondary
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.abandon_survival();
                        return;
                    }
                    if self
                        .hit_map
                        .gold_saucer_btn_deck
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.open_deck_picker();
                    }
                }
            }
            ScreenMode::Honor => {
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    if self
                        .hit_map
                        .honor_btn_reset
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.open_honor_reset_confirm();
                    }
                } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                    self.open_menu();
                }
            }
            ScreenMode::Codex => {
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    if self
                        .hit_map
                        .codex_btn_career_toggle
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.toggle_career_mode();
                        return;
                    }
                    for &(slot, rect) in &self.hit_map.codex_slot_tabs {
                        if rect.contains(pos) {
                            self.select_codex_slot(slot);
                            return;
                        }
                    }
                    for &(filter, rect) in &self.hit_map.codex_filter_tabs {
                        if rect.contains(pos) {
                            self.codex_filter = filter;
                            self.codex_catalog_cursor = 0;
                            self.clamp_codex_cursors();
                            return;
                        }
                    }
                    if self
                        .hit_map
                        .codex_btn_rename
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.start_codex_rename();
                        return;
                    }
                    if self
                        .hit_map
                        .codex_btn_preset
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.codex_copy_next_preset();
                        return;
                    }
                    if self.hit_map.codex_btn_play.is_some_and(|r| r.contains(pos)) {
                        self.start_custom_deck_match(true);
                        return;
                    }
                    if self.hit_map.codex_btn_copy.is_some_and(|r| r.contains(pos)) {
                        self.codex_copy_share_code();
                        return;
                    }
                    if self
                        .hit_map
                        .codex_btn_import
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.codex_import_buf.clear();
                        self.codex_input_mode = CodexInputMode::ImportCode;
                        return;
                    }
                    if self
                        .hit_map
                        .codex_btn_token
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.codex_jump_related_token_or_parent();
                        return;
                    }
                    let filtered = self.codex_filtered_ids();
                    for &(card_id, rect) in &self.hit_map.codex_catalog_rows {
                        if rect.contains(pos)
                            && let Some(idx) = filtered.iter().position(|&id| id == card_id)
                        {
                            self.codex_focus = CodexFocus::Catalog;
                            self.codex_catalog_cursor = idx;
                            return;
                        }
                    }
                    let grouped = self.codex_grouped_deck();
                    for &(card_id, rect) in &self.hit_map.codex_deck_rows {
                        if rect.contains(pos)
                            && let Some(idx) = grouped.iter().position(|&(id, _)| id == card_id)
                        {
                            self.codex_focus = CodexFocus::Deck;
                            self.codex_deck_cursor = idx;
                            return;
                        }
                    }
                }
            }
            ScreenMode::Replay => {
                let mpv_mode = self.multipv_search_mode;
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left))
                    && let Some(session) = self.replay_session.as_mut()
                {
                    for &(step, rect) in &self.hit_map.replay_coach_moments {
                        if rect.contains(pos) {
                            let max_step = session.max_step();
                            session.step = step.min(max_step);
                            session.event_scroll = 0;
                            session.ensure_step_analysis(self.catalog);
                            session.ensure_step_multipv(self.catalog, mpv_mode);
                            return;
                        }
                    }
                    for (r, row_cells) in self.hit_map.board_cells.iter().enumerate() {
                        for (c, cell) in row_cells.iter().enumerate() {
                            if cell.contains(pos) {
                                session.board_row = r;
                                session.board_col = c;
                                return;
                            }
                        }
                    }
                }
            }
            ScreenMode::Daily => {
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    if self
                        .hit_map
                        .daily_btn_prev_day
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.daily_shift_date(-1);
                        return;
                    }
                    if self
                        .hit_map
                        .daily_btn_today
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.daily_jump_today();
                        return;
                    }
                    if self
                        .hit_map
                        .daily_btn_next_day
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.daily_shift_date(1);
                        return;
                    }
                    if self
                        .hit_map
                        .daily_btn_deck_mode
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.daily_toggle_deck_mode();
                        return;
                    }
                    if self
                        .hit_map
                        .daily_btn_start
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.start_daily_challenge(
                            self.daily_selected_date,
                            self.daily_use_shared_deck,
                        );
                    }
                }
            }
            ScreenMode::Draft => {
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    for &(idx, rect) in &self.hit_map.draft_choice_cards {
                        if rect.contains(pos) {
                            if self.draft_choice_cursor == idx {
                                self.draft_pick_choice(idx);
                            } else {
                                self.draft_choice_cursor = idx;
                            }
                            return;
                        }
                    }
                    if self
                        .hit_map
                        .draft_btn_primary
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.draft_primary_action();
                        return;
                    }
                    if self
                        .hit_map
                        .draft_btn_abandon
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.open_draft_abandon_confirm();
                    }
                }
            }
            ScreenMode::Workshop => {
                if self.workshop.modal != WorkshopModal::None {
                    if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                        self.workshop.modal = WorkshopModal::None;
                    }
                    return;
                }
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    for (r, row_cells) in self.hit_map.board_cells.iter().enumerate() {
                        for (c, cell) in row_cells.iter().enumerate() {
                            if cell.contains(pos) {
                                self.workshop.row = r;
                                self.workshop.col = c;
                                return;
                            }
                        }
                    }
                    if self
                        .hit_map
                        .workshop_btn_solve
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.workshop_solve();
                        return;
                    }
                    if self
                        .hit_map
                        .workshop_btn_test
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.workshop_test_play();
                        return;
                    }
                    if self
                        .hit_map
                        .workshop_btn_export
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.workshop_export_qbp1();
                        return;
                    }
                    if self
                        .hit_map
                        .workshop_btn_import
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.workshop.modal = WorkshopModal::ImportQbp1 { buf: String::new() };
                        return;
                    }
                    if self
                        .hit_map
                        .workshop_btn_clone
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.workshop.modal = WorkshopModal::OfficialClone { cursor: 0 };
                        return;
                    }
                    if self
                        .hit_map
                        .workshop_btn_save
                        .is_some_and(|r| r.contains(pos))
                    {
                        let slot = self.workshop.slot;
                        self.workshop_save_slot(slot);
                    }
                }
            }
            ScreenMode::Tutorial => {
                let is_complete = self
                    .tutorial_play
                    .as_ref()
                    .is_some_and(|p| p.session.is_lesson_complete());
                match mouse.kind {
                    MouseEventKind::Down(MouseButton::Right) => {
                        self.on_tutorial_action(InputAction::Cancel);
                    }
                    MouseEventKind::Moved if !is_complete => {
                        if let Some(ref mut play) = self.tutorial_play
                            && matches!(
                                play.play_state,
                                PlayInputState::PlaceCard | PlayInputState::InspectBoard
                            )
                        {
                            for (r, row_cells) in self.hit_map.board_cells.iter().enumerate() {
                                for (c, cell) in row_cells.iter().enumerate() {
                                    if cell.contains(pos) {
                                        play.board_row = r;
                                        play.board_col = c;
                                        return;
                                    }
                                }
                            }
                        }
                    }
                    MouseEventKind::Down(MouseButton::Left) => {
                        for &(idx, rect) in &self.hit_map.tutorial_lesson_tabs {
                            if rect.contains(pos) {
                                self.open_tutorial_lesson(idx);
                                return;
                            }
                        }
                        if is_complete {
                            if self
                                .hit_map
                                .tutorial_btn_primary
                                .is_some_and(|r| r.contains(pos))
                            {
                                self.tutorial_advance_or_challenge_nene();
                            } else if self
                                .hit_map
                                .tutorial_btn_retry
                                .is_some_and(|r| r.contains(pos))
                            {
                                self.tutorial_retry_lesson();
                            } else if self
                                .hit_map
                                .tutorial_btn_menu
                                .is_some_and(|r| r.contains(pos))
                            {
                                self.open_menu();
                            }
                            return;
                        }
                        if self
                            .hit_map
                            .tutorial_btn_pass
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.tutorial_submit_action(TutorialExpectedAction::Pass);
                            return;
                        }
                        for (idx, rect) in self.hit_map.hand_slots.iter().enumerate() {
                            if rect.contains(pos) {
                                self.tutorial_lock_hand_slot(idx);
                                return;
                            }
                        }
                        for r in 0..ROWS {
                            for c in 0..COLS {
                                if self.hit_map.board_cells[r][c].contains(pos) {
                                    let selected =
                                        self.tutorial_play.as_ref().and_then(|p| p.selected_hand);
                                    if let Some(ref mut play) = self.tutorial_play {
                                        play.board_row = r;
                                        play.board_col = c;
                                    }
                                    if let Some(h_idx) = selected {
                                        self.tutorial_submit_action(make_tutorial_play_action(
                                            h_idx, r, c,
                                        ));
                                    } else if let Some(ref mut play) = self.tutorial_play {
                                        play.play_state = PlayInputState::InspectBoard;
                                    }
                                    return;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            ScreenMode::Gallery => {
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    let ids = self.gallery_card_ids();
                    let page_base = match self.gallery_layout {
                        GalleryLayout::GridAll => (self.gallery_index / 8) * 8,
                        GalleryLayout::SingleDetail => 0,
                    };
                    for (idx, rect) in self.hit_map.gallery_items.iter().enumerate() {
                        let target = page_base + idx;
                        if rect.contains(pos) && target < ids.len() {
                            self.gallery_index = target;
                            return;
                        }
                    }
                }
            }
            ScreenMode::Tabletop => {
                if self.hotseat_curtain.is_some() {
                    if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left))
                        && self
                            .hit_map
                            .hotseat_btn_reveal
                            .is_none_or(|r| r.contains(pos))
                    {
                        self.reveal_hotseat_curtain();
                    }
                    return;
                }
                let actor = self.active_human_player();
                let actor_hand_len = self.game.hands[actor.index()].len();
                if self.game.phase == Phase::Mulligan {
                    if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                        for (idx, rect) in self.hit_map.mulligan_cards.iter().enumerate() {
                            if rect.contains(pos) && idx < actor_hand_len {
                                self.mulligan_cursor = idx;
                                self.toggle_mulligan_slot(idx);
                                return;
                            }
                        }
                        if self
                            .hit_map
                            .mulligan_btn_confirm
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.commit_mulligan();
                        }
                    } else if matches!(mouse.kind, MouseEventKind::Moved) {
                        for (idx, rect) in self.hit_map.mulligan_cards.iter().enumerate() {
                            if rect.contains(pos) && idx < actor_hand_len {
                                self.mulligan_cursor = idx;
                                return;
                            }
                        }
                    }
                    return;
                }

                if self.game.phase == Phase::Finished && self.show_finished_overlay {
                    if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                        if self
                            .hit_map
                            .finished_btn_rematch
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.rematch_current_kind(true);
                            return;
                        }
                        if self
                            .hit_map
                            .finished_btn_menu
                            .is_some_and(|r| r.contains(pos))
                        {
                            match self.match_kind {
                                MatchKind::Tournament { .. } => self.open_tournament(),
                                MatchKind::GoldSaucerChallenge { .. }
                                | MatchKind::GoldSaucerSurvival { .. } => self.open_gold_saucer(),
                                MatchKind::DailyChallenge { .. } => self.open_daily(),
                                MatchKind::MakoDraft { .. } => self.open_draft(),
                                _ => self.open_menu(),
                            }
                            return;
                        }
                        if self
                            .hit_map
                            .finished_btn_replay
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.open_replay();
                        }
                    }
                    return;
                }

                if self.presenter.is_blocking() {
                    if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                        self.skip_presentation_beat();
                    }
                    return;
                }

                match mouse.kind {
                    MouseEventKind::Moved => {
                        if matches!(
                            self.play_state,
                            PlayInputState::PlaceCard | PlayInputState::InspectBoard
                        ) {
                            for r in 0..ROWS {
                                for c in 0..COLS {
                                    if self.hit_map.board_cells[r][c].contains(pos) {
                                        self.board_row = r;
                                        self.board_col = c;
                                        return;
                                    }
                                }
                            }
                        }
                    }
                    MouseEventKind::Down(MouseButton::Right) => {
                        self.on_tabletop_action(InputAction::Cancel);
                    }
                    MouseEventKind::Down(MouseButton::Left) => {
                        for (idx, rect) in self.hit_map.hand_slots.iter().enumerate() {
                            if rect.contains(pos) && idx < actor_hand_len {
                                self.select_hand_slot(idx);
                                return;
                            }
                        }
                        for r in 0..ROWS {
                            for c in 0..COLS {
                                if self.hit_map.board_cells[r][c].contains(pos) {
                                    self.board_row = r;
                                    self.board_col = c;
                                    if self.play_state == PlayInputState::PlaceCard {
                                        self.try_play_selected(r, c);
                                    } else {
                                        self.play_state = PlayInputState::InspectBoard;
                                    }
                                    return;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    pub fn select_hand_slot(&mut self, idx: usize) {
        let actor = self.active_human_player();
        if idx >= self.game.hands[actor.index()].len() {
            return;
        }
        self.hand_cursor = idx;
        self.selected_hand = Some(idx);
        self.play_state = PlayInputState::PlaceCard;
        let (sr, sc) = snap_board_cursor_to_legal(
            &self.game,
            self.catalog,
            actor,
            idx,
            self.board_row,
            self.board_col,
        );
        self.board_row = sr;
        self.board_col = sc;
        if let Some(def) = self.game.hands[actor.index()]
            .get(idx)
            .and_then(|&id| self.card_def(id))
        {
            let name = self.card_name(def.id);
            let cost = cost_label(def, self.locale);
            self.status_line = match self.locale {
                Locale::ZhCn => format!(
                    "[落子态] 已锁 [{}] {name} ({cost} PWR:{}) — 方向键选格，Enter落牌，Esc/右键退回选牌",
                    idx + 1,
                    def.power
                ),
                Locale::ZhTw => format!(
                    "[落子態] 已鎖 [{}] {name} ({cost} PWR:{}) — 方向鍵選格，Enter落牌，Esc/右鍵退回選牌",
                    idx + 1,
                    def.power
                ),
                Locale::En => format!(
                    "[PlaceCard] Locked [{}] {name} ({cost} PWR:{}) — Arrows aim, Enter play, Esc/RClick back",
                    idx + 1,
                    def.power
                ),
                Locale::Ja => format!(
                    "[配置] 選択中 [{}] {name} ({cost} PWR:{}) — 矢印移動・Enter配置・Esc/右クリック戻る",
                    idx + 1,
                    def.power
                ),
            };
        }
    }

    fn try_play_selected(&mut self, row: usize, col: usize) {
        let actor = self.active_human_player();
        if self.game.phase != Phase::Playing
            || self.game.turn != actor
            || self.hotseat_curtain.is_some()
        {
            return;
        }
        let Some(hand_idx) = self.selected_hand else {
            self.status_line = tr(
                self.locale,
                "请先在手牌栏锁定一张卡牌",
                "Lock a card from your hand first",
            )
            .into();
            return;
        };
        let ev_start = self.game.events.len();
        match self.exec_play_move(actor, hand_idx, row, col) {
            Ok(()) => {
                self.selected_hand = None;
                self.play_state = PlayInputState::SelectCard;
                let hand_len = self.game.hands[actor.index()].len();
                if self.hand_cursor >= hand_len {
                    self.hand_cursor = hand_len.saturating_sub(1);
                }
                let groups = extract_event_groups(&self.game.events[ev_start..]);
                if actor == Player::P1 {
                    self.presenter
                        .start_p1_commit(row, col, groups, self.controls.anim_speed);
                } else {
                    self.presenter.start_opponent_commit(
                        row,
                        col,
                        groups,
                        self.controls.anim_speed,
                    );
                }
                self.drain_instant_presentation();
            }
            Err(_) => {
                // Flash red error on cell while strictly staying in PlaceCard!
                self.presenter
                    .flash_error(row, col, self.controls.anim_speed);
                let tile = &self.game.board[row][col];
                let card = self.game.hands[actor.index()]
                    .get(hand_idx)
                    .and_then(|&id| self.card_def(id));
                self.status_line = if let Some(def) = card {
                    if def.placement == Placement::Replace {
                        tr(
                            self.locale,
                            "替换卡仅可覆盖己方已场上的卡牌（按 Esc 退回选牌）",
                            "Replacement cards must replace an allied card (Esc to unlock)",
                        )
                        .into()
                    } else if tile.card.is_some() {
                        tr(
                            self.locale,
                            "该格已有卡牌（仅替换卡可覆盖友方卡；按 Esc 退回选牌）",
                            "Tile occupied (Esc to unlock)",
                        )
                        .into()
                    } else if tile.owner != Some(actor) {
                        tr(
                            self.locale,
                            "非法位置：仅可落在己方棋子格（按 Esc 退回选牌）",
                            "Illegal tile: must place on allied pawn tile (Esc to unlock)",
                        )
                        .into()
                    } else {
                        match self.locale {
                            Locale::ZhCn => {
                                format!("棋子等级不足：需要 R{}，当前仅 R{}", def.cost, tile.pawns)
                            }
                            Locale::ZhTw => {
                                format!("棋子等級不足：需要 R{}，目前僅 R{}", def.cost, tile.pawns)
                            }
                            Locale::En => format!(
                                "Insufficient rank: needs R{}, tile is R{}",
                                def.cost, tile.pawns
                            ),
                            Locale::Ja => {
                                format!("陣地ランク不足：必要 R{}、現在 R{}", def.cost, tile.pawns)
                            }
                        }
                    }
                } else {
                    tr(self.locale, "非法落牌位置", "Illegal move").into()
                };
            }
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
