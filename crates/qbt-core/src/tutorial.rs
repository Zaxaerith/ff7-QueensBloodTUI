// SPDX-License-Identifier: GPL-3.0-only
//! Kalm Town 5-lesson interactive Queen's Blood tutorial engine (`tutorial.rs`) aligned with
//! `docs/kalm_tutorial_spec.md`.
//!
//! 100% deterministic and powered purely by the standard 166-card `qbt-core` rules engine
//! (`create_position_with_catalog`, `play_with_catalog`, `pass_with_catalog`,
//! `score_breakdown_with_catalog`) with zero custom/non-standard rules.

use crate::card::CardId;
use crate::catalog::CardCatalog;
use crate::challengers::pick_4_locale;
use crate::engine::{
    EngineError, Game, Phase, Player, Position, PositionTile, RulesVersion, ScoreBreakdown,
    create_position_with_catalog, pass_with_catalog, play_with_catalog,
    score_breakdown_with_catalog,
};
use crate::i18n::Locale;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use thiserror::Error;

pub const TUTORIAL_LESSON_COUNT: usize = 5;

static EMBEDDED_TUTORIAL_CATALOG: OnceLock<TutorialCatalog> = OnceLock::new();

/// Four-locale text bundle (`zh-CN` / `zh-TW` / `en` / `ja`) used across all tutorial copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalizedText {
    pub zh_cn: String,
    pub zh_tw: String,
    pub en: String,
    pub ja: String,
}

impl LocalizedText {
    pub fn new(zh_cn: &str, zh_tw: &str, en: &str, ja: &str) -> Self {
        Self {
            zh_cn: zh_cn.to_string(),
            zh_tw: zh_tw.to_string(),
            en: en.to_string(),
            ja: ja.to_string(),
        }
    }

    pub fn get(&self, locale: Locale) -> &str {
        pick_4_locale(locale, &self.zh_cn, &self.zh_tw, &self.en, &self.ja)
    }
}

/// Guided action expected from the player (`Player::P1`) on the current tutorial step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum TutorialExpectedAction {
    Play {
        hand_index: usize,
        row: usize,
        col: usize,
    },
    Pass,
}

impl TutorialExpectedAction {
    pub const fn target_hand_index(self) -> Option<usize> {
        match self {
            Self::Play { hand_index, .. } => Some(hand_index),
            Self::Pass => None,
        }
    }

    pub const fn target_cell(self) -> Option<(usize, usize)> {
        match self {
            Self::Play { row, col, .. } => Some((row, col)),
            Self::Pass => None,
        }
    }

    pub const fn is_pass(self) -> bool {
        matches!(self, Self::Pass)
    }
}

/// Deterministic scripted response executed by the instructor opponent (`Player::P2`) after a
/// guided player step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum TutorialOpponentAction {
    Play {
        hand_index: usize,
        row: usize,
        col: usize,
    },
    Pass,
}

/// One guided interactive step inside a Kalm tutorial micro-lesson.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TutorialStepSpec {
    pub step_index: usize,
    pub expected: TutorialExpectedAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlight_hand_index: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlight_cell: Option<(usize, usize)>,
    pub title: LocalizedText,
    pub instruction: LocalizedText,
    pub nudge: LocalizedText,
    pub takeaway: LocalizedText,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent_response: Option<TutorialOpponentAction>,
}

impl TutorialStepSpec {
    pub fn title(&self, locale: Locale) -> &str {
        self.title.get(locale)
    }

    pub fn instruction(&self, locale: Locale) -> &str {
        self.instruction.get(locale)
    }

    pub fn nudge(&self, locale: Locale) -> &str {
        self.nudge.get(locale)
    }

    pub fn takeaway(&self, locale: Locale) -> &str {
        self.takeaway.get(locale)
    }
}

/// Complete declarative definition of one Kalm Town tutorial lesson.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TutorialLessonSpec {
    pub index: usize,
    pub id: String,
    pub title: LocalizedText,
    pub scene: LocalizedText,
    pub instructor_npc_id: String,
    pub instructor_name: LocalizedText,
    pub overview: LocalizedText,
    pub completion_summary: LocalizedText,
    pub initial: Position,
    pub steps: Vec<TutorialStepSpec>,
}

impl TutorialLessonSpec {
    pub fn title(&self, locale: Locale) -> &str {
        self.title.get(locale)
    }

    pub fn scene(&self, locale: Locale) -> &str {
        self.scene.get(locale)
    }

    pub fn instructor_name(&self, locale: Locale) -> &str {
        self.instructor_name.get(locale)
    }

    pub fn overview(&self, locale: Locale) -> &str {
        self.overview.get(locale)
    }

    pub fn completion_summary(&self, locale: Locale) -> &str {
        self.completion_summary.get(locale)
    }
}

/// Gentle non-fatal guidance returned when a player deviates from the expected guided step.
/// The underlying `Game` state is guaranteed to remain atomically unchanged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TutorialHint {
    pub lesson_index: usize,
    pub step_index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected: Option<TutorialExpectedAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlight_hand_index: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlight_cell: Option<(usize, usize)>,
    pub message: LocalizedText,
}

impl TutorialHint {
    pub fn message(&self, locale: Locale) -> &str {
        self.message.get(locale)
    }
}

/// Outcome returned when a player executes the guided step cleanly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TutorialStepOutcome {
    pub lesson_index: usize,
    pub completed_step_index: usize,
    pub takeaway: LocalizedText,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent_action: Option<TutorialOpponentAction>,
    pub lesson_completed: bool,
    pub all_completed: bool,
    pub score: ScoreBreakdown,
}

impl TutorialStepOutcome {
    pub fn takeaway(&self, locale: Locale) -> &str {
        self.takeaway.get(locale)
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum TutorialError {
    #[error("tutorial lesson index {0} out of bounds (expected 0..{TUTORIAL_LESSON_COUNT})")]
    InvalidLessonIndex(usize),
    #[error("already on the final tutorial lesson")]
    NoNextLesson,
    #[error(transparent)]
    Engine(#[from] EngineError),
}

/// Embedded immutable catalog of the 5 Kalm Town official interactive tutorial lessons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TutorialCatalog {
    lessons: Vec<TutorialLessonSpec>,
}

impl TutorialCatalog {
    /// Compile-time built-in 5-lesson Kalm Town tutorial curriculum.
    pub fn embedded() -> &'static Self {
        EMBEDDED_TUTORIAL_CATALOG.get_or_init(|| {
            let lessons = build_kalm_tutorial_lessons();
            assert_eq!(
                lessons.len(),
                TUTORIAL_LESSON_COUNT,
                "embedded Kalm tutorial must contain exactly {TUTORIAL_LESSON_COUNT} lessons"
            );
            Self { lessons }
        })
    }

    pub fn lessons(&self) -> &[TutorialLessonSpec] {
        &self.lessons
    }

    pub fn len(&self) -> usize {
        self.lessons.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lessons.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&TutorialLessonSpec> {
        self.lessons.get(index)
    }

    pub fn by_id(&self, id: &str) -> Option<&TutorialLessonSpec> {
        self.lessons.iter().find(|lesson| lesson.id == id)
    }
}

/// Pure deterministic interactive session driving the 5 Kalm Town tutorial lessons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TutorialSession {
    lesson_index: usize,
    step_index: usize,
    completed_lessons: [bool; TUTORIAL_LESSON_COUNT],
    last_takeaway: Option<LocalizedText>,
    game: Game,
}

impl Default for TutorialSession {
    fn default() -> Self {
        Self::new()
    }
}

impl TutorialSession {
    /// Start the Kalm Town tutorial from Lesson 1 (index `0`) using `CardCatalog::embedded()`.
    pub fn new() -> Self {
        Self::from_lesson(0).expect("embedded Lesson 1 must always initialize cleanly")
    }

    /// Start the tutorial directly at `lesson_index` (`0..5`) using `CardCatalog::embedded()`.
    pub fn from_lesson(lesson_index: usize) -> Result<Self, TutorialError> {
        Self::from_lesson_with_catalog(lesson_index, CardCatalog::embedded())
    }

    /// Start the tutorial directly at `lesson_index` (`0..5`) using an explicit `CardCatalog`.
    pub fn from_lesson_with_catalog(
        lesson_index: usize,
        card_catalog: &CardCatalog,
    ) -> Result<Self, TutorialError> {
        let lesson = TutorialCatalog::embedded()
            .get(lesson_index)
            .ok_or(TutorialError::InvalidLessonIndex(lesson_index))?;
        let game =
            create_position_with_catalog(&lesson.initial, RulesVersion::TurnDrawV1, card_catalog)?;
        Ok(Self {
            lesson_index,
            step_index: 0,
            completed_lessons: [false; TUTORIAL_LESSON_COUNT],
            last_takeaway: None,
            game,
        })
    }

    pub fn lesson_index(&self) -> usize {
        self.lesson_index
    }

    pub fn lesson_count(&self) -> usize {
        TUTORIAL_LESSON_COUNT
    }

    pub fn lesson(&self) -> &'static TutorialLessonSpec {
        TutorialCatalog::embedded()
            .get(self.lesson_index)
            .expect("active tutorial lesson_index must always stay within 0..5")
    }

    pub fn step_index(&self) -> usize {
        self.step_index
    }

    pub fn step_count(&self) -> usize {
        self.lesson().steps.len()
    }

    /// Return the active guided step specification, or `None` if the current lesson is complete.
    pub fn current_step(&self) -> Option<&'static TutorialStepSpec> {
        self.lesson().steps.get(self.step_index)
    }

    /// Convenience shortcut for the active step's expected guided action.
    pub fn expected_action(&self) -> Option<TutorialExpectedAction> {
        self.current_step().map(|step| step.expected)
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    pub fn score(&self) -> ScoreBreakdown {
        score_breakdown_with_catalog(&self.game, CardCatalog::embedded())
    }

    pub fn last_takeaway(&self) -> Option<&LocalizedText> {
        self.last_takeaway.as_ref()
    }

    pub fn completed_lessons(&self) -> [bool; TUTORIAL_LESSON_COUNT] {
        self.completed_lessons
    }

    pub fn is_lesson_complete(&self) -> bool {
        self.step_index >= self.lesson().steps.len()
    }

    pub fn is_all_complete(&self) -> bool {
        self.completed_lessons.iter().all(|&done| done)
    }

    /// Submit a player action under Guided Lock using `CardCatalog::embedded()`.
    /// - If `action` matches `current_step().expected`, advances the real `Game` atomically and
    ///   executes any scripted opponent response.
    /// - If `action` deviates from guidance (or the lesson is already finished), leaves `Game`
    ///   **atomically untouched** and returns a gentle 4-locale `TutorialHint`.
    #[allow(clippy::result_large_err)]
    pub fn submit_action(
        &mut self,
        action: TutorialExpectedAction,
    ) -> Result<TutorialStepOutcome, TutorialHint> {
        self.submit_action_with_catalog(action, CardCatalog::embedded())
    }

    #[allow(clippy::result_large_err)]
    pub fn submit_action_with_catalog(
        &mut self,
        action: TutorialExpectedAction,
        card_catalog: &CardCatalog,
    ) -> Result<TutorialStepOutcome, TutorialHint> {
        let Some(step) = self.current_step() else {
            return Err(TutorialHint {
                lesson_index: self.lesson_index,
                step_index: self.step_index,
                expected: None,
                highlight_hand_index: None,
                highlight_cell: None,
                message: LocalizedText::new(
                    "本课已完成！请进入下一课，或按重玩再次练习。",
                    "本課已完成！請進入下一課，或按重玩再次練習。",
                    "Lesson complete! Advance to the next lesson or retry to practice again.",
                    "このレッスンは完了しています！次のレッスンへ進むか、やり直して復習しよう。",
                ),
            });
        };

        if action != step.expected {
            return Err(TutorialHint {
                lesson_index: self.lesson_index,
                step_index: self.step_index,
                expected: Some(step.expected),
                highlight_hand_index: step.highlight_hand_index,
                highlight_cell: step.highlight_cell,
                message: step.nudge.clone(),
            });
        }

        // Apply player's guided move and optional scripted opponent response atomically on a draft.
        let mut next_game = self.game.clone();
        let player_res = match action {
            TutorialExpectedAction::Play {
                hand_index,
                row,
                col,
            } => play_with_catalog(
                &mut next_game,
                Player::P1,
                hand_index,
                row,
                col,
                card_catalog,
            ),
            TutorialExpectedAction::Pass => {
                pass_with_catalog(&mut next_game, Player::P1, card_catalog)
            }
        };
        if player_res.is_err() {
            return Err(TutorialHint {
                lesson_index: self.lesson_index,
                step_index: self.step_index,
                expected: Some(step.expected),
                highlight_hand_index: step.highlight_hand_index,
                highlight_cell: step.highlight_cell,
                message: step.nudge.clone(),
            });
        }

        let mut applied_opponent = None;
        if let Some(opp_action) = step.opponent_response
            && next_game.phase != Phase::Finished
        {
            let opp_res = match opp_action {
                TutorialOpponentAction::Play {
                    hand_index,
                    row,
                    col,
                } => play_with_catalog(
                    &mut next_game,
                    Player::P2,
                    hand_index,
                    row,
                    col,
                    card_catalog,
                ),
                TutorialOpponentAction::Pass => {
                    pass_with_catalog(&mut next_game, Player::P2, card_catalog)
                }
            };
            if opp_res.is_err() {
                return Err(TutorialHint {
                    lesson_index: self.lesson_index,
                    step_index: self.step_index,
                    expected: Some(step.expected),
                    highlight_hand_index: step.highlight_hand_index,
                    highlight_cell: step.highlight_cell,
                    message: step.nudge.clone(),
                });
            }
            applied_opponent = Some(opp_action);
        }

        let completed_step_index = self.step_index;
        self.game = next_game;
        self.step_index += 1;
        self.last_takeaway = Some(step.takeaway.clone());

        let lesson_completed = self.is_lesson_complete();
        if lesson_completed {
            self.completed_lessons[self.lesson_index] = true;
        }
        let all_completed = self.is_all_complete();
        let score = score_breakdown_with_catalog(&self.game, card_catalog);

        Ok(TutorialStepOutcome {
            lesson_index: self.lesson_index,
            completed_step_index,
            takeaway: step.takeaway.clone(),
            opponent_action: applied_opponent,
            lesson_completed,
            all_completed,
            score,
        })
    }

    /// Restart the current lesson from its initial board (preserving completion badges of other
    /// lessons).
    pub fn retry_lesson(&mut self) {
        self.retry_lesson_with_catalog(CardCatalog::embedded());
    }

    pub fn retry_lesson_with_catalog(&mut self, card_catalog: &CardCatalog) {
        let lesson = self.lesson();
        self.game =
            create_position_with_catalog(&lesson.initial, RulesVersion::TurnDrawV1, card_catalog)
                .expect("embedded tutorial lesson initial position must always be valid");
        self.step_index = 0;
        self.last_takeaway = None;
    }

    /// Jump to any lesson (`0..5`), resetting that lesson's board while keeping `completed_lessons`.
    pub fn select_lesson(&mut self, lesson_index: usize) -> Result<(), TutorialError> {
        self.select_lesson_with_catalog(lesson_index, CardCatalog::embedded())
    }

    pub fn select_lesson_with_catalog(
        &mut self,
        lesson_index: usize,
        card_catalog: &CardCatalog,
    ) -> Result<(), TutorialError> {
        let lesson = TutorialCatalog::embedded()
            .get(lesson_index)
            .ok_or(TutorialError::InvalidLessonIndex(lesson_index))?;
        let game =
            create_position_with_catalog(&lesson.initial, RulesVersion::TurnDrawV1, card_catalog)?;
        self.lesson_index = lesson_index;
        self.step_index = 0;
        self.last_takeaway = None;
        self.game = game;
        Ok(())
    }

    /// Advance to `lesson_index + 1` and return the new lesson index, or `NoNextLesson` on Lesson 5.
    pub fn advance_next_lesson(&mut self) -> Result<usize, TutorialError> {
        self.advance_next_lesson_with_catalog(CardCatalog::embedded())
    }

    pub fn advance_next_lesson_with_catalog(
        &mut self,
        card_catalog: &CardCatalog,
    ) -> Result<usize, TutorialError> {
        let next = self.lesson_index + 1;
        if next >= TUTORIAL_LESSON_COUNT {
            return Err(TutorialError::NoNextLesson);
        }
        self.select_lesson_with_catalog(next, card_catalog)?;
        Ok(next)
    }
}

// ---------------------------------------------------------------------------
// Built-in 5 Kalm Town Tutorial Lessons (aligned with docs/kalm_tutorial_spec.md)
// ---------------------------------------------------------------------------

fn pawn_tile(row: usize, col: usize, owner: Player, pawns: u8) -> PositionTile {
    PositionTile {
        row,
        col,
        owner: Some(owner),
        pawns: Some(pawns),
        card_id: None,
        permanent_delta: None,
        enhanced_once: None,
        enfeebled_once: None,
        thresholds: None,
        tile_bonus: None,
    }
}

fn card_tile(row: usize, col: usize, owner: Player, card_id: CardId) -> PositionTile {
    PositionTile {
        row,
        col,
        owner: Some(owner),
        pawns: None,
        card_id: Some(card_id),
        permanent_delta: None,
        enhanced_once: None,
        enfeebled_once: None,
        thresholds: None,
        tile_bonus: None,
    }
}

fn make_position(
    seed: u32,
    p1_hand: Vec<CardId>,
    p2_hand: Vec<CardId>,
    board: Vec<PositionTile>,
) -> Position {
    Position {
        seed: Some(seed),
        phase: Some(Phase::Playing),
        turn: Some(Player::P1),
        passes: Some(0),
        board: Some(board),
        hands: [p1_hand, p2_hand],
        decks: Some([Vec::new(), Vec::new()]),
        discard: Some([Vec::new(), Vec::new()]),
        no_turn_draw: Some(true),
    }
}

fn build_kalm_tutorial_lessons() -> Vec<TutorialLessonSpec> {
    vec![
        build_lesson_1_territory(),
        build_lesson_2_pawn_ranks(),
        build_lesson_3_effects(),
        build_lesson_4_replacement(),
        build_lesson_5_scoring(),
    ]
}

fn build_lesson_1_territory() -> TutorialLessonSpec {
    TutorialLessonSpec {
        index: 0,
        id: "kalm-1-territory".into(),
        title: LocalizedText::new(
            "第 1 课 · 占格扩张与阵地归属",
            "第 1 課 · 佔格擴張與陣地歸屬",
            "Lesson 1 · Territory & Pawns",
            "レッスン1・陣地拡大と所有権",
        ),
        scene: LocalizedText::new(
            "卡姆旅馆门口",
            "卡姆旅館門口",
            "Kalm Inn Entrance",
            "カーム宿屋前",
        ),
        instructor_npc_id: "nene".into(),
        instructor_name: LocalizedText::new(
            "腹语师 · 宁宁",
            "腹語師 · 寧寧",
            "Nene the Ventriloquist",
            "腹話術師・ネネ",
        ),
        overview: LocalizedText::new(
            "认识 3×5 棋盘、1 阶己方棋子落点，以及如何用卡牌上的黄色占格向右开拓新阵地。",
            "認識 3×5 棋盤、1 階己方棋子落點，以及如何用卡牌上的黃色佔格向右開拓新陣地。",
            "Learn the 3×5 board, how allied pawns unlock placements, and how yellow tiles expand territory.",
            "3×5盤面と自陣ランク1への配置、黄色マスで新しい陣地を広げる基本を学ぼう。",
        ),
        completion_summary: LocalizedText::new(
            "干得好！你已经学会用黄色占格步步推进，将中路阵地一路铺向棋盘中央。",
            "幹得好！你已經學會用黃色佔格步步推進，將中路陣地一路鋪向棋盤中央。",
            "Well done! You used yellow pawn tiles to claim B2 and push deep into the center.",
            "お見事！黄色マスで陣地をつなぎ、中央ラインへ一気に進出できたね。",
        ),
        initial: make_position(
            101,
            vec![1, 8],
            vec![7],
            vec![
                pawn_tile(0, 0, Player::P1, 1),
                pawn_tile(1, 0, Player::P1, 1),
                pawn_tile(2, 0, Player::P1, 1),
                pawn_tile(1, 4, Player::P2, 1),
            ],
        ),
        steps: vec![
            TutorialStepSpec {
                step_index: 0,
                expected: TutorialExpectedAction::Play {
                    hand_index: 0,
                    row: 1,
                    col: 0,
                },
                highlight_hand_index: Some(0),
                highlight_cell: Some((1, 0)),
                title: LocalizedText::new(
                    "打出「警备兵」开拓 B2",
                    "打出「警備兵」開拓 B2",
                    "Deploy Security Officer on B1",
                    "「警備兵」を B1 に配置",
                ),
                instruction: LocalizedText::new(
                    "选中手牌 1「警备兵」放到高亮格 B1，利用十字黄色占格向右开拓 B2 阵地！",
                    "選中手牌 1「警備兵」放到高亮格 B1，利用十字黃色佔格向右開拓 B2 陣地！",
                    "Select Security Officer (slot 1) and place it on highlighted tile B1 to claim B2!",
                    "手札1の「警備兵」をハイライトの B1 に配置し、十字の黄色マスで右の B2 を陣地にしよう！",
                ),
                nudge: LocalizedText::new(
                    "请先选中手牌 1「警备兵」，再落到中行最左的高亮格 B1（行 2 列 1）哦！",
                    "請先選中手牌 1「警備兵」，再落到中列最左的高亮格 B1（列 2 行 1）喔！",
                    "Pick Security Officer in slot 1 and place it on the highlighted B1 tile first!",
                    "まずは手札1の「警備兵」を選び、中段左端のハイライト B1 に置いてみよう！",
                ),
                takeaway: LocalizedText::new(
                    "B1 落牌后，右侧空白格 B2 已成为己方 1 阶阵地，上下两格也升至 2 阶！",
                    "B1 落牌後，右側空白格 B2 已成為己方 1 階陣地，上下兩格也升至 2 階！",
                    "B2 is now your Rank-1 tile, and A1/C1 upgraded to Rank 2! Nene replies on B5.",
                    "B2 が自陣ランク1になり、上下の陣地もランク2へ成長！ネネも B5 に応手した。",
                ),
                opponent_response: Some(TutorialOpponentAction::Play {
                    hand_index: 0,
                    row: 1,
                    col: 4,
                }),
            },
            TutorialStepSpec {
                step_index: 1,
                expected: TutorialExpectedAction::Play {
                    hand_index: 0,
                    row: 1,
                    col: 1,
                },
                highlight_hand_index: Some(0),
                highlight_cell: Some((1, 1)),
                title: LocalizedText::new(
                    "派「卡姆之牙」进军 B2",
                    "派「卡姆之牙」進軍 B2",
                    "Advance with Grasslands Wolf on B2",
                    "「カームファング」で B2 へ進出",
                ),
                instruction: LocalizedText::new(
                    "趁势将「卡姆之牙」放到刚刚开拓的高亮格 B2，继续向右上方扩张！",
                    "趁勢將「卡姆之牙」放到剛剛開拓的高亮格 B2，繼續向右上方擴張！",
                    "Now play Grasslands Wolf on your newly claimed tile B2 to push forward!",
                    "続けて「カームファング」を開拓したばかりの B2 に置き、前線を押し広げよう！",
                ),
                nudge: LocalizedText::new(
                    "把「卡姆之牙」放到中行第 2 格的高亮位 B2，就能继续往右前方占格啦。",
                    "把「卡姆之牙」放到中列第 2 格的高亮位 B2，就能繼續往右前方佔格啦。",
                    "Place Grasslands Wolf onto highlighted tile B2 to expand into A2 and B3.",
                    "「カームファング」をハイライトの B2 に配置して、さらに右と上へ陣地を広げよう。",
                ),
                takeaway: LocalizedText::new(
                    "成功向中路推进并一举占领 A2 与 B3！掌握阵地扩张就迈出了第一步。",
                    "成功向中路推進並一舉佔領 A2 與 B3！掌握陣地擴張就邁出了第一步。",
                    "Territory claimed on A2 and B3! Expanding pawns is the heartbeat of Queen's Blood.",
                    "A2 と B3 の陣地も獲得！こうして盤面を広げていくのが女王の血の基本だ。",
                ),
                opponent_response: None,
            },
        ],
    }
}

fn build_lesson_2_pawn_ranks() -> TutorialLessonSpec {
    // Note on real 166-card engine parity (`engine.rs:1864-1871`):
    // Claiming an enemy empty pawn tile flips ownership to P1 while preserving its existing pawn
    // rank (without incrementing on the flip). Placing P2:2 on B2 (1,1) lets Step 1 steal B2 as
    // P1:2, Step 2 upgrade B2 from P1:2 -> P1:3, and Step 3 legally deploy Rank-3 #017 Screamer!
    TutorialLessonSpec {
        index: 1,
        id: "kalm-2-ranks".into(),
        title: LocalizedText::new(
            "第 2 课 · R1 → R3 棋子升阶与抢格",
            "第 2 課 · R1 → R3 棋子升階與搶格",
            "Lesson 2 · Pawn Ranks & Stealing",
            "レッスン2・陣地ランクと陣地奪取",
        ),
        scene: LocalizedText::new("卡姆广场", "卡姆廣場", "Kalm Square", "カーム広場"),
        instructor_npc_id: "zahira".into(),
        instructor_name: LocalizedText::new(
            "铁壁姬 · 芙莉",
            "鐵壁姬 · 芙莉",
            "Zahira the Iron Wall",
            "鉄壁姫・ジーヴル",
        ),
        overview: LocalizedText::new(
            "体验抢夺敌方空棋子格、将己方阵地叠升至 3 阶上限，并打出 3 阶王牌「尖叫者」。",
            "體驗搶奪敵方空棋子格、將己方陣地疊升至 3 階上限，並打出 3 階王牌「尖叫者」。",
            "Steal an opponent's empty pawn tile, upgrade it to Rank 3, and deploy Rank-3 Screamer.",
            "相手の空き陣地を奪い、ランク3まで昇格させて高ランクの「スクリーマー」を配置しよう。",
        ),
        completion_summary: LocalizedText::new(
            "精彩！抢占敌方空棋子格会直接夺取其现有阶数，再叠加己方占格即可升至最高 3 阶！",
            "精彩！搶佔敵方空棋子格會直接奪取其現有階數，再疊加己方佔格即可升至最高 3 階！",
            "Superb! Stealing an enemy tile claims its rank, and overlapping your own pawns raises it up to Rank 3!",
            "見事！敵の空き陣地を奪うとランクごと自陣になり、さらに味方マスを重ねれば最大ランク3になるぞ！",
        ),
        initial: make_position(
            102,
            vec![1, 4, 17],
            vec![],
            vec![
                pawn_tile(1, 0, Player::P1, 1),
                pawn_tile(0, 1, Player::P1, 2),
                pawn_tile(1, 1, Player::P2, 2),
            ],
        ),
        steps: vec![
            TutorialStepSpec {
                step_index: 0,
                expected: TutorialExpectedAction::Play {
                    hand_index: 0,
                    row: 1,
                    col: 0,
                },
                highlight_hand_index: Some(0),
                highlight_cell: Some((1, 0)),
                title: LocalizedText::new(
                    "夺取敌方 2 阶空格 B2",
                    "奪取敵方 2 階空格 B2",
                    "Steal Enemy Rank-2 Tile B2",
                    "敵ランク2陣地 B2 を奪取",
                ),
                instruction: LocalizedText::new(
                    "把 1 阶「警备兵」放到高亮格 B1，向右抢夺敌方的 2 阶空棋子格 B2！",
                    "把 1 階「警備兵」放到高亮格 B1，向右搶奪敵方的 2 階空棋子格 B2！",
                    "Play Rank-1 Security Officer on B1 to steal the enemy's Rank-2 tile on B2!",
                    "ランク1の「警備兵」を B1 に置き、右にある敵のランク2陣地 B2 を奪い取ろう！",
                ),
                nudge: LocalizedText::new(
                    "请将手牌 1「警备兵」放入高亮格 B1，看看敌方 B2 棋子会如何翻转为己方！",
                    "請將手牌 1「警備兵」放入高亮格 B1，看看敵方 B2 棋子會如何翻轉為己方！",
                    "Place Security Officer (slot 1) on highlighted B1 to flip B2 to your side.",
                    "手札1の「警備兵」をハイライトの B1 に置いて、敵陣 B2 を自陣へ塗り替えよう。",
                ),
                takeaway: LocalizedText::new(
                    "抢格成功！敌方 2 阶空格 B2 已直接翻转为己方 2 阶阵地！",
                    "搶格成功！敵方 2 階空格 B2 已直接翻轉為己方 2 階陣地！",
                    "Tile stolen! Enemy B2 flipped directly into your own Rank-2 tile.",
                    "陣地奪取成功！敵のランク2マス B2 がそのまま自陣ランク2に変わったぞ！",
                ),
                opponent_response: Some(TutorialOpponentAction::Pass),
            },
            TutorialStepSpec {
                step_index: 1,
                expected: TutorialExpectedAction::Play {
                    hand_index: 0,
                    row: 0,
                    col: 1,
                },
                highlight_hand_index: Some(0),
                highlight_cell: Some((0, 1)),
                title: LocalizedText::new(
                    "用「珠诺猎敌者」将 B2 升至 3 阶",
                    "用「珠諾獵敵者」將 B2 升至 3 階",
                    "Upgrade B2 to Rank 3 via A2",
                    "「ジュノンスイーパー」で B2 をランク3へ",
                ),
                instruction: LocalizedText::new(
                    "将 2 阶「珠诺猎敌者」放到己方 2 阶格 A2，利用下方占格把 B2 叠升至 3 阶！",
                    "將 2 階「珠諾獵敵者」放到己方 2 階格 A2，利用下方佔格把 B2 疊升至 3 階！",
                    "Play Rank-2 J-Unit Sweeper on A2 so its downward tile upgrades B2 to Rank 3!",
                    "ランク2の「ジュノンスイーパー」を A2 に配置し、下方向マスで B2 をランク3に昇格させよう！",
                ),
                nudge: LocalizedText::new(
                    "选择 2 阶「珠诺猎敌者」（手牌 1），落到上行高亮格 A2 即可把正下方的 B2 升至 3 阶！",
                    "選擇 2 階「珠諾獵敵者」（手牌 1），落到上列高亮格 A2 即可把正下方的 B2 升至 3 階！",
                    "Select J-Unit Sweeper (slot 1) and place it on highlighted A2 to boost B2 to Rank 3.",
                    "手札1の「ジュノンスイーパー」を上段のハイライト A2 に置けば、下の B2 がランク3になるよ！",
                ),
                takeaway: LocalizedText::new(
                    "B2 已经达到最高 3 阶（上限 3）！现在 3 阶强力卡牌可以登场了。",
                    "B2 已經達到最高 3 階（上限 3）！現在 3 階強力卡牌可以登場了。",
                    "B2 reached maximum Rank 3! High-rank cards can now deploy there.",
                    "B2 が最大のランク3に到達！いよいよランク3カードの出番だ。",
                ),
                opponent_response: Some(TutorialOpponentAction::Pass),
            },
            TutorialStepSpec {
                step_index: 2,
                expected: TutorialExpectedAction::Play {
                    hand_index: 0,
                    row: 1,
                    col: 1,
                },
                highlight_hand_index: Some(0),
                highlight_cell: Some((1, 1)),
                title: LocalizedText::new(
                    "部署 3 阶王牌「尖叫者」",
                    "部署 3 階王牌「尖叫者」",
                    "Deploy Rank-3 Screamer on B2",
                    "ランク3「スクリーマー」を配置",
                ),
                instruction: LocalizedText::new(
                    "将 3 阶「尖叫者」落于高亮格 B2，一口气向周围八格辐射扩张阵地！",
                    "將 3 階「尖叫者」落於高亮格 B2，一口氣向周圍八格輻射擴張陣地！",
                    "Deploy Rank-3 Screamer onto highlighted B2 to claim all surrounding tiles at once!",
                    "ランク3の「スクリーマー」を B2 に配置して、周囲8マスへ一気に陣地を広げよう！",
                ),
                nudge: LocalizedText::new(
                    "将手牌中的「尖叫者」落到刚升满 3 阶的高亮格 B2 吧！",
                    "將手牌中的「尖叫者」落到剛升滿 3 階的高亮格 B2 吧！",
                    "Place Screamer onto your Rank-3 highlighted tile B2!",
                    "「スクリーマー」をランク3になったハイライトの B2 に配置しよう！",
                ),
                takeaway: LocalizedText::new(
                    "3 阶「尖叫者」成功降临并辐射八方！灵活叠阶就能掌控整片棋盘。",
                    "3 階「尖叫者」成功降臨並輻射八方！靈活疊階就能掌控整片棋盤。",
                    "Rank-3 Screamer deployed and radiated across the board! Mastering ranks unlocks big plays.",
                    "ランク3「スクリーマー」が周囲8マスを制圧！ランク管理が戦局を左右する。",
                ),
                opponent_response: None,
            },
        ],
    }
}

fn build_lesson_3_effects() -> TutorialLessonSpec {
    TutorialLessonSpec {
        index: 2,
        id: "kalm-3-effects".into(),
        title: LocalizedText::new(
            "第 3 课 · 强化、弱化与摧毁效果",
            "第 3 課 · 強化、弱化與消滅效果",
            "Lesson 3 · Enhance, Enfeeble & Destroy",
            "レッスン3・強化・弱体化・消滅",
        ),
        scene: LocalizedText::new("卡姆街角", "卡姆街角", "Kalm Street Corner", "カームの街角"),
        instructor_npc_id: "ned".into(),
        instructor_name: LocalizedText::new(
            "爱哭鬼 · 榭德",
            "愛哭鬼 · 榭德",
            "Ned the Crybaby",
            "泣き虫・シェド",
        ),
        overview: LocalizedText::new(
            "读懂卡牌红框技能格：用光环强化友军（绿字），再用入场弱化将敌牌力量压至 0 触发摧毁！",
            "讀懂卡牌紅框技能格：用光環強化友軍（綠字），再用入場弱化將敵牌威力壓至 0 觸發消滅！",
            "Use red ability ranges to enhance allies (green power) and enfeeble enemy cards to 0 to destroy them.",
            "赤枠のアビリティ範囲で味方を強化し、敵のパワーを0以下にして消滅させる流れを体験しよう！",
        ),
        completion_summary: LocalizedText::new(
            "漂亮！友方力量强化为绿字，敌方力量降到 0 及以下则当场被摧毁并腾出棋格。",
            "漂亮！友方威力強化為綠字，敵方威力降到 0 及以下則當場被消滅並騰出棋格。",
            "Awesome! Enhanced allies glow green, and any card reduced to 0 power is immediately destroyed.",
            "お見事！強化で味方のパワーを伸ばし、弱体化で0にした敵カードは即座に消滅するぞ。",
        ),
        initial: make_position(
            103,
            vec![13, 20],
            vec![],
            vec![
                card_tile(1, 1, Player::P1, 7),
                pawn_tile(2, 1, Player::P1, 1),
                pawn_tile(0, 1, Player::P1, 1),
                card_tile(0, 2, Player::P2, 14),
            ],
        ),
        steps: vec![
            TutorialStepSpec {
                step_index: 0,
                expected: TutorialExpectedAction::Play {
                    hand_index: 0,
                    row: 2,
                    col: 1,
                },
                highlight_hand_index: Some(0),
                highlight_cell: Some((2, 1)),
                title: LocalizedText::new(
                    "用「响板蟹」光环强化上方友军",
                    "用「響板蟹」光環強化上方友軍",
                    "Enhance Ally with Crystalline Crab",
                    "「カスタネッツ」で上の味方を強化",
                ),
                instruction: LocalizedText::new(
                    "红框代表技能作用格！先将「响板蟹」放到高亮格 C2，给正上方 B2 的友军力量 +2！",
                    "紅框代表技能作用格！先將「響板蟹」放到高亮格 C2，給正上方 B2 的友軍威力 +2！",
                    "Red squares show ability targets! Play Crystalline Crab on C2 to give the ally on B2 +2 power!",
                    "赤枠がアビリティ対象！まず「カスタネッツ」を C2 に置き、真上の B2 の味方をパワー+2しよう！",
                ),
                nudge: LocalizedText::new(
                    "请先选中手牌 1「响板蟹」，落于下行高亮格 C2 来强化正上方的「列伏利恐鸟」！",
                    "請先選中手牌 1「響板蟹」，落於下列高亮格 C2 來強化正上方的「列伏利恐鳥」！",
                    "Select Crystalline Crab (slot 1) and place it on highlighted C2 beneath your Levrikon.",
                    "手札1の「カスタネッツ」をハイライトの C2 に置いて、上の「レブリコン」を強化しよう！",
                ),
                takeaway: LocalizedText::new(
                    "B2 友军进入光环范围，力量从 2 强化至 4（绿字）！",
                    "B2 友軍進入光環範圍，威力從 2 強化至 4（綠字）！",
                    "Your Levrikon on B2 is now Enhanced (power 2 → 4) while Crystalline Crab stays in play!",
                    "B2 の味方が強化状態になり、パワーが 2 → 4 に上昇した！",
                ),
                opponent_response: Some(TutorialOpponentAction::Pass),
            },
            TutorialStepSpec {
                step_index: 1,
                expected: TutorialExpectedAction::Play {
                    hand_index: 0,
                    row: 0,
                    col: 1,
                },
                highlight_hand_index: Some(0),
                highlight_cell: Some((0, 1)),
                title: LocalizedText::new(
                    "用「圣柜龙」弱化并摧毁敌牌",
                    "用「聖櫃龍」弱化並消滅敵牌",
                    "Enfeeble & Destroy with Archdragon",
                    "「アークドラゴン」で敵を弱体化・消滅",
                ),
                instruction: LocalizedText::new(
                    "再将「圣柜龙」落于高亮格 A2，对右侧 A3 的敌方 3 力卡牌施加 -3 弱化并将其直接摧毁！",
                    "再將「聖櫃龍」落於高亮格 A2，對右側 A3 的敵方 3 力卡牌施加 -3 弱化並將其直接消滅！",
                    "Now play Archdragon on A2 to inflict -3 power on the enemy card at A3 and destroy it!",
                    "続いて「アークドラゴン」を A2 に配置し、右の敵カード(パワー3)を -3 して消滅させよう！",
                ),
                nudge: LocalizedText::new(
                    "把「圣柜龙」放到上行高亮格 A2，它入场时的右侧 -3 弱化刚好击毁 A3 的敌牌！",
                    "把「聖櫃龍」放到上列高亮格 A2，它入場時的右側 -3 弱化剛好消滅 A3 的敵牌！",
                    "Place Archdragon onto highlighted A2 so its -3 on-play ability destroys the enemy on A3.",
                    "「アークドラゴン」をハイライトの A2 に置けば、右の A3 の敵に -3 が届いて消滅するよ！",
                ),
                takeaway: LocalizedText::new(
                    "敌方力量 3 - 3 = 0，触发摧毁离场！用弱化清场是逆转局面的利器。",
                    "敵方威力 3 - 3 = 0，觸發消滅離場！用弱化清場是逆轉局面的利器。",
                    "3 - 3 = 0: Enemy destroyed! Reducing a card's power to 0 removes it from the board.",
                    "敵パワー 3 - 3 = 0 で消滅！弱体化による盤面除去は強力な勝ち筋だ。",
                ),
                opponent_response: None,
            },
        ],
    }
}

fn build_lesson_4_replacement() -> TutorialLessonSpec {
    TutorialLessonSpec {
        index: 3,
        id: "kalm-4-replace".into(),
        title: LocalizedText::new(
            "第 4 课 · 紫色替换卡与力量传承",
            "第 4 課 · 覆蓋配置與威力傳承",
            "Lesson 4 · Replacement Cards",
            "レッスン4・上書き配置とパワー継承",
        ),
        scene: LocalizedText::new(
            "卡姆酒馆外",
            "卡姆酒館外",
            "Outside Kalm Tavern",
            "カーム酒場前",
        ),
        instructor_npc_id: "nene".into(),
        instructor_name: LocalizedText::new(
            "腹语师 · 宁宁",
            "腹語師 · 寧寧",
            "Nene the Ventriloquist",
            "腹話術師・ネネ",
        ),
        overview: LocalizedText::new(
            "紫色替换卡无需空棋子格，可直接覆盖己方在场卡牌；用「狮鹫」把旧卡力量传递给右上方队友！",
            "紫色替換卡無需空棋子格，可直接覆蓋己方在場卡牌；用「獅鷲」把舊卡威力傳遞給右上方隊友！",
            "Replacement cards deploy onto existing allied cards instead of empty tiles—use Griffon to pass power!",
            "上書きカードは空きマス不要で味方カードの上に配置可能！「グリフォン」でパワーを継承しよう！",
        ),
        completion_summary: LocalizedText::new(
            "太棒了！「狮鹫」替换旧牌并把 4 点力量完整转移至右上方的「警备兵」，瞬间反超上行！",
            "太棒了！「獅鷲」替換舊牌並把 4 點威力完整轉移至右上方的「警備兵」，瞬間反超上列！",
            "Brilliant! Griffon replaced Elphadunk and transferred all 4 power to Security Officer on A3 to take Top!",
            "完璧！B2 のパワー4を右上の「警備兵」へ移し、上段を一気に逆転できたね！",
        ),
        initial: make_position(
            104,
            vec![59],
            vec![],
            vec![
                card_tile(1, 1, Player::P1, 11),
                card_tile(0, 2, Player::P1, 1),
                card_tile(0, 4, Player::P2, 11),
            ],
        ),
        steps: vec![TutorialStepSpec {
            step_index: 0,
            expected: TutorialExpectedAction::Play {
                hand_index: 0,
                row: 1,
                col: 1,
            },
            highlight_hand_index: Some(0),
            highlight_cell: Some((1, 1)),
            title: LocalizedText::new(
                "用「狮鹫」替换 B2 传承力量",
                "用「獅鷲」替換 B2 傳承威力",
                "Replace B2 with Griffon",
                "「グリフォン」で B2 を上書き",
            ),
            instruction: LocalizedText::new(
                "替换卡可直接覆盖己方在场牌！将「狮鹫」落于高亮格 B2 替换 4 力「灌顶象怪」，将 4 点力量传给右上方 A3 的「警备兵」！",
                "替換卡可直接覆蓋己方在場牌！將「獅鷲」落於高亮格 B2 替換 4 力「灌頂象怪」，將 4 點威力傳給右上方 A3 的「警備兵」！",
                "Play Griffon directly onto your allied Elphadunk at highlighted B2 to pass its 4 power up-right to A3!",
                "「グリフォン」を味方「エレファダンク」がいる B2 に上書き配置し、パワー4を右上の A3 へ移そう！",
            ),
            nudge: LocalizedText::new(
                "替换卡只能盖在己方已有卡牌的格子上！请选择高亮格 B2（行 2 列 2）上的「灌顶象怪」。",
                "替換卡只能蓋在己方已有卡牌的格子上！請選擇高亮格 B2（列 2 行 2）上的「灌頂象怪」。",
                "Replacement cards target existing allied cards—place Griffon onto highlighted B2 (Elphadunk)!",
                "上書きカードは味方カードのマスに置けるよ！ハイライトの B2（エレファダンク）を選ぼう。",
            ),
            takeaway: LocalizedText::new(
                "A3「警备兵」力量从 1 暴涨至 5，成功反超上行敌方 4 点！替换卡还能触发被摧毁连锁。",
                "A3「警備兵」威力從 1 暴漲至 5，成功反超上列敵方 4 點！替換卡還能觸發被消滅連鎖。",
                "Security Officer on A3 jumped from 1 to 5 power, overtaking Top lane (5 vs 4)!",
                "A3 の「警備兵」がパワー1→5へ強化され、上段を 5 対 4 で逆転！上書きは消滅連鎖にも使えるぞ。",
            ),
            opponent_response: None,
        }],
    }
}

fn build_lesson_5_scoring() -> TutorialLessonSpec {
    TutorialLessonSpec {
        index: 4,
        id: "kalm-5-scoring".into(),
        title: LocalizedText::new(
            "第 5 课 · 过牌（PASS）与逐行计分",
            "第 5 課 · 過牌（PASS）與逐列計分",
            "Lesson 5 · Pass & Lane Scoring",
            "レッスン5・パスとレーン集計",
        ),
        scene: LocalizedText::new(
            "卡姆广场终考",
            "卡姆廣場終考",
            "Kalm Square Final Exam",
            "カーム広場・卒業試験",
        ),
        instructor_npc_id: "nene".into(),
        instructor_name: LocalizedText::new(
            "腹语师 · 宁宁",
            "腹語師 · 寧寧",
            "Nene the Ventriloquist",
            "腹話術師・ネネ",
        ),
        overview: LocalizedText::new(
            "每行仅赢家得分、输家或平局记 0 分！用田忌赛马拿下两行后主动 PASS，8 : 5 锁定胜局。",
            "每列僅贏家得分、輸家或平手記 0 分！用田忌賽馬拿下兩列後主動 PASS，8 : 5 鎖定勝局。",
            "Only each lane's winner scores; losers and ties get 0! Win two lanes, then Pass to seal an 8 : 5 victory.",
            "各レーンは勝者だけが得点し、敗者や同点は0点！2レーンを制してパスで 8 : 5 の勝利を決めよう。",
        ),
        completion_summary: LocalizedText::new(
            "恭喜卡姆教学毕业！你已掌握《女王之血》全部核心规则，去世界巡礼挑战宁宁、榭德与芙莉吧！",
            "恭喜卡姆教學畢業！你已掌握《女王之血》全部核心規則，去世界巡禮挑戰寧寧、榭德與芙莉吧！",
            "Kalm Tutorial complete! You know every core Queen's Blood rule—now challenge Kalm's players on World Tour!",
            "カーム入門チュートリアル卒業おめでとう！ワールドツアーでネネ・シェド・ジーヴルに挑戦しよう！",
        ),
        initial: make_position(
            105,
            vec![11],
            vec![],
            vec![
                pawn_tile(0, 1, Player::P1, 2),
                card_tile(0, 4, Player::P2, 2),
                card_tile(1, 1, Player::P1, 11),
                card_tile(1, 4, Player::P2, 7),
                pawn_tile(2, 1, Player::P1, 2),
                card_tile(2, 4, Player::P2, 21),
            ],
        ),
        steps: vec![
            TutorialStepSpec {
                step_index: 0,
                expected: TutorialExpectedAction::Play {
                    hand_index: 0,
                    row: 0,
                    col: 1,
                },
                highlight_hand_index: Some(0),
                highlight_cell: Some((0, 1)),
                title: LocalizedText::new(
                    "弃下保上：A2 落「灌顶象怪」",
                    "棄下保上：A2 落「灌頂象怪」",
                    "Win Top Lane on A2 (4 vs 3)",
                    "下段を捨て A2 で上段を制圧",
                ),
                instruction: LocalizedText::new(
                    "对比敌方力量：上行 3 点、下行 5 点。放弃下行，将 4 力「灌顶象怪」落于高亮格 A2 反超上行！",
                    "對比敵方威力：上列 3 點、下列 5 點。放棄下列，將 4 力「灌頂象怪」落於高亮格 A2 反超上列！",
                    "Compare lanes: Top has 3, Bottom has 5. Abandon Bottom and play Elphadunk (4) on A2 to win Top!",
                    "敵パワーは上段3・下段5。下段は捨てて、パワー4の「エレファダンク」を A2 に置き上段を奪おう！",
                ),
                nudge: LocalizedText::new(
                    "如果落下行 C2，4 仍小于敌方 5 点会得 0 分！请把「灌顶象怪」放到上行高亮格 A2。",
                    "如果落下列 C2，4 仍小於敵方 5 點會得 0 分！請把「灌頂象怪」放到上列高亮格 A2。",
                    "Playing on C2 loses 4 vs 5 for 0 points! Place Elphadunk on highlighted A2 to beat 3.",
                    "下段 C2 だと 4 対 5 で負けて0点になるよ！上段のハイライト A2 に置いて 4 対 3 で勝とう。",
                ),
                takeaway: LocalizedText::new(
                    "上行 4:3、中行 4:2，两行到手总分已达 8 : 5！对手无牌可出已过牌，接下来按 PASS 结束对局。",
                    "上列 4:3、中列 4:2，兩列到手總分已達 8 : 5！對手無牌可出已過牌，接下來按 PASS 結束對局。",
                    "Top (4:3) and Mid (4:2) give you 8 vs 5! Nene passed—now Pass to trigger final scoring.",
                    "上段 4:3・中段 4:2 で合計 8 対 5 のリード！相手はパスしたので、次は自分もパスして決着だ。",
                ),
                opponent_response: Some(TutorialOpponentAction::Pass),
            },
            TutorialStepSpec {
                step_index: 1,
                expected: TutorialExpectedAction::Pass,
                highlight_hand_index: None,
                highlight_cell: None,
                title: LocalizedText::new(
                    "执行 PASS 触发逐行计分",
                    "執行 PASS 觸發逐列計分",
                    "Pass to Trigger Final Scoring",
                    "パスしてレーン集計へ",
                ),
                instruction: LocalizedText::new(
                    "双方连续过牌即结束对局！按 [P] 执行 PASS，进入三行逐行结算锁定 8 : 5 胜利！",
                    "雙方連續過牌即結束對局！按 [P] 執行 PASS，進入三列逐列結算鎖定 8 : 5 勝利！",
                    "Two consecutive Passes end the match! Press [P] to Pass and claim your 8 : 5 victory!",
                    "両者が連続でパスすると終局！[P] でパスして3レーン集計に入り、8 : 5 で勝利を決めよう！",
                ),
                nudge: LocalizedText::new(
                    "现在无需再出牌，请执行 PASS（快捷键 [P]）完成终局计分！",
                    "現在無需再出牌，請執行 PASS（快捷鍵 [P]）完成終局計分！",
                    "No more plays needed—choose Pass ([P]) to finish the match and tally the lanes!",
                    "ここはパス（[P]）を選んで終局集計へ進もう！",
                ),
                takeaway: LocalizedText::new(
                    "逐行结算：上行 4:0、中行 4:0、下行 0:5 → 总分 8 : 5 胜利！卡姆教学全部通关！",
                    "逐列結算：上列 4:0、中列 4:0、下列 0:5 → 總分 8 : 5 勝利！卡姆教學全部通關！",
                    "Lane scoring: Top 4:0, Mid 4:0, Bot 0:5 → 8 : 5 Victory! Kalm Tutorial cleared!",
                    "レーン集計：上段 4:0・中段 4:0・下段 0:5 → 8 : 5 勝利！カーム入門を完全クリア！",
                ),
                opponent_response: None,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::CardStatus;
    use crate::engine::{card_status_with_catalog, legal_moves_with_catalog};
    use crate::replay::state_check;

    fn assert_clean_4_locale(ctx: &str, text: &LocalizedText) {
        for locale in Locale::ALL {
            let s = text.get(locale);
            assert!(
                !s.trim().is_empty(),
                "{ctx} ({}) must not be empty",
                locale.code()
            );
            assert!(
                !s.contains('\u{FFFD}'),
                "{ctx} ({}) contains Unicode replacement char: '{s}'",
                locale.code()
            );
            assert!(
                !s.contains('⟦') && !s.contains('⟧'),
                "{ctx} ({}) contains unrendered placeholder: '{s}'",
                locale.code()
            );
        }
    }

    #[test]
    fn tutorial_catalog_has_5_lessons_with_complete_clean_4_locale_copy() {
        let catalog = TutorialCatalog::embedded();
        assert_eq!(catalog.len(), TUTORIAL_LESSON_COUNT);
        assert!(!catalog.is_empty());

        for (idx, lesson) in catalog.lessons().iter().enumerate() {
            assert_eq!(lesson.index, idx);
            assert_eq!(catalog.get(idx), Some(lesson));
            assert_eq!(catalog.by_id(&lesson.id), Some(lesson));
            assert!(!lesson.steps.is_empty());

            let prefix = format!("lesson[{idx}:{}]", lesson.id);
            assert_clean_4_locale(&format!("{prefix}.title"), &lesson.title);
            assert_clean_4_locale(&format!("{prefix}.scene"), &lesson.scene);
            assert_clean_4_locale(&format!("{prefix}.instructor"), &lesson.instructor_name);
            assert_clean_4_locale(&format!("{prefix}.overview"), &lesson.overview);
            assert_clean_4_locale(&format!("{prefix}.summary"), &lesson.completion_summary);

            for (s_idx, step) in lesson.steps.iter().enumerate() {
                assert_eq!(step.step_index, s_idx);
                let sp = format!("{prefix}.step[{s_idx}]");
                assert_clean_4_locale(&format!("{sp}.title"), &step.title);
                assert_clean_4_locale(&format!("{sp}.instruction"), &step.instruction);
                assert_clean_4_locale(&format!("{sp}.nudge"), &step.nudge);
                assert_clean_4_locale(&format!("{sp}.takeaway"), &step.takeaway);
            }
        }
    }

    #[test]
    fn all_5_kalm_tutorial_lessons_execute_legally_and_verify_real_engine_mechanics() {
        let cards = CardCatalog::embedded();
        let mut session = TutorialSession::new();
        assert_eq!(session.lesson_count(), 5);
        assert_eq!(session.lesson_index(), 0);
        assert!(!session.is_all_complete());

        // --- Lesson 1: Territory & Pawns ---
        // Step 1: Security Officer (#1) at B1 (1, 0) claims B2 (1, 1) as P1:1; Nene replies B5 (1, 4).
        let step1_1 = session
            .submit_action(TutorialExpectedAction::Play {
                hand_index: 0,
                row: 1,
                col: 0,
            })
            .expect("Lesson 1 step 1 must succeed");
        assert!(!step1_1.lesson_completed);
        assert_eq!(
            step1_1.opponent_action,
            Some(TutorialOpponentAction::Play {
                hand_index: 0,
                row: 1,
                col: 4,
            })
        );
        assert_eq!(session.game().board[1][1].owner, Some(Player::P1));
        assert_eq!(session.game().board[1][1].pawns, 1);
        assert_eq!(session.game().board[0][0].pawns, 2);
        assert_eq!(session.game().board[2][0].pawns, 2);
        assert_eq!(session.game().board[1][4].card.as_ref().unwrap().id, 7);

        // Step 2: Grasslands Wolf (#8) at B2 (1, 1) claims A2 (0, 1) and B3 (1, 2).
        let step1_2 = session
            .submit_action(TutorialExpectedAction::Play {
                hand_index: 0,
                row: 1,
                col: 1,
            })
            .expect("Lesson 1 step 2 must succeed");
        assert!(step1_2.lesson_completed);
        assert!(session.is_lesson_complete());
        assert_eq!(session.game().board[0][1].owner, Some(Player::P1));
        assert_eq!(session.game().board[1][2].owner, Some(Player::P1));

        // --- Lesson 2: Pawn Ranks (R1 -> R2 steal -> R3 upgrade -> Screamer) ---
        assert_eq!(session.advance_next_lesson().unwrap(), 1);
        // Step 1: Security Officer at B1 (1, 0) steals enemy P2:2 on B2 (1, 1) -> P1:2!
        let step2_1 = session
            .submit_action(TutorialExpectedAction::Play {
                hand_index: 0,
                row: 1,
                col: 0,
            })
            .expect("Lesson 2 step 1 must succeed");
        assert!(!step2_1.lesson_completed);
        assert_eq!(session.game().board[1][1].owner, Some(Player::P1));
        assert_eq!(session.game().board[1][1].pawns, 2);

        // Step 2: J-Unit Sweeper (#4) at A2 (0, 1) upgrades B2 (1, 1) to P1:3!
        let step2_2 = session
            .submit_action(TutorialExpectedAction::Play {
                hand_index: 0,
                row: 0,
                col: 1,
            })
            .expect("Lesson 2 step 2 must succeed");
        assert!(!step2_2.lesson_completed);
        assert_eq!(session.game().board[1][1].owner, Some(Player::P1));
        assert_eq!(session.game().board[1][1].pawns, 3);

        // Step 3: Rank-3 Screamer (#17) deploys legally on B2 (1, 1) and expands to 8 surrounding tiles!
        let step2_3 = session
            .submit_action(TutorialExpectedAction::Play {
                hand_index: 0,
                row: 1,
                col: 1,
            })
            .expect("Lesson 2 step 3 must succeed");
        assert!(step2_3.lesson_completed);
        assert_eq!(session.game().board[1][1].card.as_ref().unwrap().id, 17);
        assert_eq!(session.game().board[1][2].owner, Some(Player::P1));
        assert_eq!(session.game().board[2][1].owner, Some(Player::P1));

        // --- Lesson 3: Enhance / Enfeeble / Destroy ---
        assert_eq!(session.advance_next_lesson().unwrap(), 2);
        // Step 1: Crystalline Crab (#13) at C2 (2, 1) enhances Levrikon (#7) at B2 (1, 1) from 2 -> 4!
        let step3_1 = session
            .submit_action(TutorialExpectedAction::Play {
                hand_index: 0,
                row: 2,
                col: 1,
            })
            .expect("Lesson 3 step 1 must succeed");
        assert!(!step3_1.lesson_completed);
        let buffed = session.game().board[1][1].card.as_ref().unwrap();
        assert_eq!(buffed.power, 4);
        assert_eq!(
            card_status_with_catalog(buffed, cards),
            CardStatus::Enhanced
        );

        // Step 2: Archdragon (#20) at A2 (0, 1) enfeebles Quetzalcoatl (#14, power 3) at A3 (0, 2) by -3 -> DESTROYED!
        let step3_2 = session
            .submit_action(TutorialExpectedAction::Play {
                hand_index: 0,
                row: 0,
                col: 1,
            })
            .expect("Lesson 3 step 2 must succeed");
        assert!(step3_2.lesson_completed);
        assert!(
            session.game().board[0][2].card.is_none(),
            "enemy card at A3 must be destroyed by Archdragon's -3 enfeeble"
        );

        // --- Lesson 4: Replacement Cards & Power Transfer ---
        assert_eq!(session.advance_next_lesson().unwrap(), 3);
        // Verify Griffon (#59) only has legal replacement moves on allied card tiles (B2 and A3).
        let replace_moves = legal_moves_with_catalog(session.game(), Player::P1, cards);
        assert_eq!(replace_moves.len(), 2);
        let step4_1 = session
            .submit_action(TutorialExpectedAction::Play {
                hand_index: 0,
                row: 1,
                col: 1,
            })
            .expect("Lesson 4 step 1 must succeed");
        assert!(step4_1.lesson_completed);
        assert_eq!(session.game().board[1][1].card.as_ref().unwrap().id, 59);
        let transferred = session.game().board[0][2].card.as_ref().unwrap();
        assert_eq!(transferred.id, 1);
        assert_eq!(transferred.power, 5);
        assert_eq!(
            card_status_with_catalog(transferred, cards),
            CardStatus::Enhanced
        );
        assert_eq!(step4_1.score.rows[0], [5, 4]);

        // --- Lesson 5: Pass & Lane Scoring ---
        assert_eq!(session.advance_next_lesson().unwrap(), 4);
        // Initial score is 4 : 8 (P1 trailing).
        assert_eq!(session.score().scores, [4, 8]);

        // Step 1: Elphadunk (#11, power 4) at A2 (0, 1) flips Top lane 4:3 -> overall 8:5; P2 passes.
        let step5_1 = session
            .submit_action(TutorialExpectedAction::Play {
                hand_index: 0,
                row: 0,
                col: 1,
            })
            .expect("Lesson 5 step 1 must succeed");
        assert!(!step5_1.lesson_completed);
        assert_eq!(step5_1.opponent_action, Some(TutorialOpponentAction::Pass));
        assert_eq!(session.game().passes, 1);
        assert_eq!(step5_1.score.scores, [8, 5]);

        // Step 2: P1 executes Pass -> 2nd consecutive pass finishes match with 8:5 Victory!
        let step5_2 = session
            .submit_action(TutorialExpectedAction::Pass)
            .expect("Lesson 5 step 2 must succeed");
        assert!(step5_2.lesson_completed);
        assert!(step5_2.all_completed);
        assert!(session.is_all_complete());
        assert_eq!(session.game().phase, Phase::Finished);
        assert_eq!(step5_2.score.rows, [[4, 3], [4, 2], [0, 5]]);
        assert_eq!(step5_2.score.awards, [[4, 0], [4, 0], [0, 5]]);
        assert_eq!(step5_2.score.scores, [8, 5]);
        assert_eq!(step5_2.score.winner, Some(Player::P1));

        // Advancing past Lesson 5 returns NoNextLesson cleanly.
        assert_eq!(
            session.advance_next_lesson(),
            Err(TutorialError::NoNextLesson)
        );
    }

    #[test]
    fn deviating_from_guided_step_returns_gentle_hint_and_preserves_game_atomically() {
        let mut session = TutorialSession::new();
        let before_check = state_check(session.game());
        let before_step = session.step_index();

        // Wrong cell on Lesson 1 Step 1 (playing #1 on A1 instead of guided B1).
        let hint_wrong_cell = session
            .submit_action(TutorialExpectedAction::Play {
                hand_index: 0,
                row: 0,
                col: 0,
            })
            .expect_err("off-script play must return gentle TutorialHint");
        assert_eq!(hint_wrong_cell.lesson_index, 0);
        assert_eq!(hint_wrong_cell.step_index, 0);
        assert_eq!(hint_wrong_cell.highlight_hand_index, Some(0));
        assert_eq!(hint_wrong_cell.highlight_cell, Some((1, 0)));
        assert_clean_4_locale("hint.wrong_cell", &hint_wrong_cell.message);
        assert_eq!(state_check(session.game()), before_check);
        assert_eq!(session.step_index(), before_step);

        // Passing instead of playing on Lesson 1 Step 1 also leaves state untouched.
        let hint_pass = session
            .submit_action(TutorialExpectedAction::Pass)
            .expect_err("off-script pass must return gentle TutorialHint");
        assert_eq!(
            hint_pass.expected,
            Some(TutorialExpectedAction::Play {
                hand_index: 0,
                row: 1,
                col: 0,
            })
        );
        assert_eq!(state_check(session.game()), before_check);

        // Lesson 5 trap: playing Elphadunk on Bottom C2 (2, 1) instead of Top A2 (0, 1) is nudged!
        session.select_lesson(4).unwrap();
        let l5_before = state_check(session.game());
        let l5_hint = session
            .submit_action(TutorialExpectedAction::Play {
                hand_index: 0,
                row: 2,
                col: 1,
            })
            .expect_err("playing on C2 in Lesson 5 must gently redirect to A2");
        assert_eq!(l5_hint.highlight_cell, Some((0, 1)));
        assert_clean_4_locale("lesson5.c2_nudge", &l5_hint.message);
        assert_eq!(state_check(session.game()), l5_before);

        // Retry & invalid lesson selection checks.
        session.retry_lesson();
        assert_eq!(session.step_index(), 0);
        assert_eq!(state_check(session.game()), l5_before);
        assert_eq!(
            session.select_lesson(5),
            Err(TutorialError::InvalidLessonIndex(5))
        );
    }
}
