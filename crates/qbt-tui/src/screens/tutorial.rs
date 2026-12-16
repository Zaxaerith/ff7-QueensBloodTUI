// SPDX-License-Identifier: GPL-3.0-only
//! Kalm Town 5-lesson interactive official Queen's Blood tutorial screen (`screens/tutorial.rs`).
//!
//! Driven strictly by `qbt_core::TutorialSession` (zero duplicate rule logic):
//! - Top bar with lesson title, scene, instructor, and clickable `[1-5]` lesson switcher pills
//! - Strictly uniform 3x5 board (`compute_board_geometry` + `Constraint::Length`, Contract 4)
//!   with pulsing `★目标`/`★HERE` target highlight and live `MovePreview`
//! - Tactile hand dock highlighting the guided card slot (`★引导`/`★PICK`) or `[P] PASS` CTA
//! - Right-hand 4-locale instructor guidance box, gentle `TutorialHint` callout, step takeaway,
//!   and live card inspector (`Mini12`/`Detail24` + 5x5 pattern + ability text)
//! - Lesson clear & All-5 graduation overlay with 1-click jump to World Tour Kalm opener vs Nene.

use crate::app::{App, PlayInputState};
use crate::renderer::halfblock::{SpriteSize, render_sprite_on_bg};
use crate::ui::render_status_bar;
use crate::widgets::{
    board::{compute_board_geometry, render_replay_board_cell, render_replay_lane_score},
    button_bar::ButtonSpec,
    card_ability_inline, cost_label, cost_short, draw_centered_text,
    pattern5x5::render_pattern_5x5,
    rb_dossier::{
        DossierHeaderSpec, DossierIdentitySpec, DossierListRow, DossierRewardSpec,
        DossierRowStatus, render_compact_card_roster, render_dossier_header, render_dossier_list,
        render_dossier_panel,
    },
    tr4, truncate_ellipsis, truncate_width,
};
use qbt_core::{
    COLS, CardCatalog, Locale, MovePreview, Player, ROWS, Rarity, TUTORIAL_LESSON_COUNT,
    TutorialCatalog, TutorialExpectedAction, TutorialHint, TutorialSession, TutorialStepOutcome,
    legal_moves_with_catalog, localized_rarity, preview_effects, preview_influence,
    simulate_move_preview_with_catalog,
};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
};
use unicode_width::UnicodeWidthStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TutorialView {
    #[default]
    Select,
    Play,
}

#[derive(Debug, Clone)]
pub struct TutorialPlayState {
    pub session: TutorialSession,
    pub play_state: PlayInputState,
    pub board_row: usize,
    pub board_col: usize,
    pub hand_cursor: usize,
    pub selected_hand: Option<usize>,
    pub last_hint: Option<TutorialHint>,
    pub last_outcome: Option<TutorialStepOutcome>,
    pub blink_elapsed_ms: u64,
    pub complete_cursor: usize,
}

impl TutorialPlayState {
    pub fn new(lesson_index: usize, catalog: &CardCatalog) -> Self {
        let idx = lesson_index.min(TUTORIAL_LESSON_COUNT - 1);
        let session = TutorialSession::from_lesson_with_catalog(idx, catalog)
            .unwrap_or_else(|_| TutorialSession::new());
        let mut st = Self {
            session,
            play_state: PlayInputState::SelectCard,
            board_row: 1,
            board_col: 0,
            hand_cursor: 0,
            selected_hand: None,
            last_hint: None,
            last_outcome: None,
            blink_elapsed_ms: 0,
            complete_cursor: 0,
        };
        st.sync_cursor_to_step();
        st
    }

    /// Align hand & board cursors gently toward the active step's highlighted hand slot / cell.
    pub fn sync_cursor_to_step(&mut self) {
        self.play_state = PlayInputState::SelectCard;
        self.selected_hand = None;
        let hand_len = self.session.game().hands[0].len();
        if let Some(step) = self.session.current_step() {
            if let Some(hi) = step.highlight_hand_index
                && hi < hand_len
            {
                self.hand_cursor = hi;
            } else if hand_len > 0 {
                self.hand_cursor = self.hand_cursor.min(hand_len - 1);
            } else {
                self.hand_cursor = 0;
            }
            if let Some((r, c)) = step.highlight_cell {
                self.board_row = r.min(ROWS - 1);
                self.board_col = c.min(COLS - 1);
            }
        } else if hand_len == 0 {
            self.hand_cursor = 0;
        }
    }

    pub fn current_move_preview(&self, catalog: &CardCatalog) -> Option<MovePreview> {
        if self.session.is_lesson_complete() || self.play_state != PlayInputState::PlaceCard {
            return None;
        }
        let h = self.selected_hand?;
        simulate_move_preview_with_catalog(
            self.session.game(),
            Player::P1,
            h,
            self.board_row,
            self.board_col,
            catalog,
        )
    }

    pub fn is_legal_target(&self, row: usize, col: usize, catalog: &CardCatalog) -> bool {
        if self.session.is_lesson_complete() || self.play_state != PlayInputState::PlaceCard {
            return false;
        }
        let Some(h) = self.selected_hand else {
            return false;
        };
        legal_moves_with_catalog(self.session.game(), Player::P1, catalog)
            .iter()
            .any(|m| m.hand_index == h && m.row == row && m.col == col)
    }

    pub fn pulse_bright(&self) -> bool {
        (self.blink_elapsed_ms / 450).is_multiple_of(2)
    }
}

/// Strip redundant leading `"第 X 课 · "` / `"Lesson X · "` / `"レッスンX・"` prefix
/// when rendering compact lesson rows (which already carry `L1`..`L5` badges).
fn strip_lesson_prefix(title: &str) -> &str {
    if let Some((head, rest)) = title.split_once(" · ")
        && (head.starts_with("第 ") || head.starts_with("Lesson "))
    {
        return rest;
    }
    if title.starts_with("レッスン")
        && let Some((_, rest)) = title.split_once('・')
    {
        return rest;
    }
    title
}

pub fn render_tutorial(frame: &mut Frame, app: &mut App, area: Rect) {
    match app.tutorial_view {
        TutorialView::Select => render_tutorial_select(frame, app, area),
        TutorialView::Play => render_tutorial_play(frame, app, area),
    }
}

fn render_tutorial_select(frame: &mut Frame, app: &mut App, area: Rect) {
    let compact = area.height < 28 || area.width < 100;
    let top_h: u16 = if compact { 1 } else { 3 };

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(top_h),
            Constraint::Min(14),
            Constraint::Length(1),
        ])
        .split(area);

    app.hit_map.tutorial_select_rows.clear();
    app.hit_map.tutorial_select_btn_start = None;
    app.hit_map.tutorial_select_btn_back = None;

    let lessons = TutorialCatalog::embedded().lessons();
    let done_n = app.storage.tutorial_completed_count();
    let all_done = app.storage.is_tutorial_all_completed();

    let glyphs = app.glyphs();
    let header_spec = DossierHeaderSpec {
        title: tr4(
            app.locale,
            "卡姆新手教学 · 官方 5 步互动微课",
            "卡姆新手教學 · 官方 5 步互動微課",
            "KALM OFFICIAL TUTORIAL · 5 LESSONS",
            "カーム公式チュートリアル · 全5課",
        ),
        frame_title: tr4(
            app.locale,
            " QUEEN'S BLOOD · 卡姆新手教学 ",
            " QUEEN'S BLOOD · 卡姆新手教學 ",
            " QUEEN'S BLOOD · Kalm Official Tutorial ",
            " QUEEN'S BLOOD · カーム公式チュートリアル ",
        ),
        progress_badge: format!("★ {done_n}/{TUTORIAL_LESSON_COUNT}"),
        progress_complete: all_done,
        extra_spans: Vec::new(),
        show_career_pill: false,
    };
    render_dossier_header(frame, app, root[0], &header_spec, &[], compact);

    let left_w: u16 = if area.width >= 134 {
        44
    } else if area.width >= 112 {
        42
    } else if area.width >= 96 {
        36
    } else {
        30
    };
    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(left_w), Constraint::Min(44)])
        .split(root[1]);

    let th = app.theme.palette();
    let rows: Vec<DossierListRow> = lessons
        .iter()
        .enumerate()
        .map(|(idx, lesson)| {
            let cleared = app.storage.is_tutorial_lesson_completed(idx);
            DossierListRow {
                title: strip_lesson_prefix(lesson.title(app.locale)).to_string(),
                subtitle: format!(
                    "{} · {}",
                    lesson.scene(app.locale),
                    lesson.instructor_name(app.locale)
                ),
                right_badge: format!("L{}", idx + 1),
                status: if cleared {
                    DossierRowStatus::Cleared
                } else {
                    DossierRowStatus::Available
                },
                right_badge_color: None,
                section_divider: None,
            }
        })
        .collect();

    let list_footer = if glyphs.is_gamepad() {
        match app.locale {
            Locale::ZhCn => format!("{}选课 · {}切底栏", glyphs.dir_ud(), glyphs.focus_bar_key()),
            Locale::ZhTw => format!("{}選課 · {}切底欄", glyphs.dir_ud(), glyphs.focus_bar_key()),
            Locale::En => format!("{}Lesson · {}Bar", glyphs.dir_ud(), glyphs.focus_bar_key()),
            Locale::Ja => format!(
                "{}課選択 · {}操作欄",
                glyphs.dir_ud(),
                glyphs.focus_bar_key()
            ),
        }
    } else {
        match app.locale {
            Locale::ZhCn => format!("[1-5]直达 · {}切底栏", glyphs.focus_bar_key()),
            Locale::ZhTw => format!("[1-5]直達 · {}切底欄", glyphs.focus_bar_key()),
            Locale::En => format!("[1-5]Jump · {}Bar", glyphs.focus_bar_key()),
            Locale::Ja => format!("[1-5]直行 · {}操作欄", glyphs.focus_bar_key()),
        }
    };
    let hits = render_dossier_list(
        frame,
        body[0],
        tr4(
            app.locale,
            "5 步教学大纲",
            "5 步教學大綱",
            "5-Lesson Syllabus",
            "全5課カリキュラム",
        ),
        &rows,
        app.tutorial_select_cursor,
        !app.tutorial_select_focus_bar,
        2,
        &th,
        Some(&list_footer),
    );
    app.hit_map.tutorial_select_rows = hits;

    let idx = app
        .tutorial_select_cursor
        .min(lessons.len().saturating_sub(1));
    let Some(lesson) = lessons.get(idx) else {
        render_status_bar(frame, app, root[2]);
        return;
    };
    let cleared = app.storage.is_tutorial_lesson_completed(idx);
    let featured_card = lesson
        .initial
        .hands
        .first()
        .and_then(|h| h.first())
        .copied()
        .or_else(|| {
            lesson
                .initial
                .board
                .as_ref()
                .and_then(|b| b.iter().find_map(|t| t.card_id))
        });

    let clean_title = strip_lesson_prefix(lesson.title(app.locale));
    let identity_title = match app.locale {
        Locale::ZhCn => format!(
            "第 {}/{} 课 · {clean_title}",
            idx + 1,
            TUTORIAL_LESSON_COUNT
        ),
        Locale::ZhTw => format!(
            "第 {}/{} 課 · {clean_title}",
            idx + 1,
            TUTORIAL_LESSON_COUNT
        ),
        Locale::En => format!(
            "Lesson {}/{} · {clean_title}",
            idx + 1,
            TUTORIAL_LESSON_COUNT
        ),
        Locale::Ja => format!(
            "第 {}/{} 課 · {clean_title}",
            idx + 1,
            TUTORIAL_LESSON_COUNT
        ),
    };
    let overview_quote = Some(lesson.overview(app.locale).to_string());
    let identity = DossierIdentitySpec {
        portrait_card_id: featured_card,
        title: identity_title,
        status_badge: if cleared {
            tr4(
                app.locale,
                "[★ 已掌握]",
                "[★ 已掌握]",
                "[★ MASTERED]",
                "[★ 修了済]",
            )
            .to_string()
        } else {
            tr4(app.locale, "[待演练]", "[待演練]", "[READY]", "[未受講]").to_string()
        },
        status_color: if cleared { th.positive } else { th.accent },
        meta_line: format!(
            "{} · {}: {}",
            lesson.scene(app.locale),
            tr4(app.locale, "讲师", "講師", "Instructor", "講師"),
            lesson.instructor_name(app.locale)
        ),
        difficulty_stars: Some(match idx {
            0 => "★☆☆☆☆",
            1 => "★★☆☆☆",
            2 => "★★★☆☆",
            3 => "★★★★☆",
            _ => "★★★☆☆",
        }),
        style_tag: Some(match app.locale {
            Locale::ZhCn => format!("{} 步实战引导", lesson.steps.len()),
            Locale::ZhTw => format!("{} 步實戰引導", lesson.steps.len()),
            Locale::En => format!("{} Guided Steps", lesson.steps.len()),
            Locale::Ja => format!("全{}ステップ実践", lesson.steps.len()),
        }),
        banter_quote: overview_quote,
        alert_line: None,
        is_boss: false,
    };

    let reward = DossierRewardSpec::Banner {
        section_title: tr4(
            app.locale,
            "课程掌握度与毕业引导",
            "課程掌握度與畢業引導",
            "Tutorial Mastery & Graduation",
            "習得状況・卒業ガイド",
        )
        .to_string(),
        headline: if all_done {
            tr4(
                app.locale,
                "★ 全部 5 课已毕业！随时直达世界巡回挑战卡姆首战·宁宁",
                "★ 全部 5 課已畢業！隨時直達世界巡迴挑戰卡姆首戰·寧寧",
                "★ All 5 Lessons Cleared! Ready for World Tour vs Nene",
                "★ 全5課修了！ワールドツアー・カーム初戦へ挑戦しよう",
            )
            .to_string()
        } else {
            tr4(
                app.locale,
                "完成全部 5 步官方教学，精通占格·升阶·替换·计分全机制",
                "完成全部 5 步官方教學，精通佔格·升階·替換·計分全機制",
                "Clear all 5 official lessons to master every Queen's Blood mechanic",
                "全5課クリアで陣地・ランク・上書き・得点の全基本を習得",
            )
            .to_string()
        },
        headline_color: if all_done { th.positive } else { th.accent },
        detail: tr4(
            app.locale,
            "偏离步骤享温和提示 · 零惩罚随时重练",
            "偏離步驟享溫和提示 · 零懲罰隨時重練",
            "Gentle step hints · Unlimited instant retries",
            "手順サポート付・何度でもやり直し可能",
        )
        .to_string(),
        progress_ratio: Some((done_n, TUTORIAL_LESSON_COUNT)),
    };

    let start_lbl = if cleared {
        tr4(
            app.locale,
            "[Enter] 重温本课演练",
            "[Enter] 重溫本課演練",
            "[Enter] Replay Lesson",
            "[Enter] レッスン復習",
        )
    } else {
        tr4(
            app.locale,
            "[Enter] 开始本课演练",
            "[Enter] 開始本課演練",
            "[Enter] Start Lesson",
            "[Enter] レッスン開始",
        )
    };
    let back_lbl = if all_done {
        tr4(
            app.locale,
            "[W] 挑战卡姆·宁宁",
            "[W] 挑戰卡姆·寧寧",
            "[W] Tour: Battle Nene",
            "[W] カーム初戦へ",
        )
    } else {
        tr4(
            app.locale,
            "[Esc] 返回大厅",
            "[Esc] 返回大廳",
            "[Esc] Back to Hub",
            "[Esc] ロビーへ",
        )
    };
    let btns = [
        ButtonSpec::new(start_lbl, th.accent),
        ButtonSpec::new(back_lbl, th.accent_alt),
    ];

    let sample_cards: Vec<qbt_core::CardId> = lesson.initial.hands[0].clone();
    let step_summaries: Vec<String> = lesson
        .steps
        .iter()
        .enumerate()
        .map(|(s_idx, st)| {
            format!(
                "{}. {}",
                s_idx + 1,
                glyphs.format_inline_keys(st.instruction(app.locale))
            )
        })
        .collect();

    let rects = render_dossier_panel(
        frame,
        app,
        body[1],
        clean_title,
        &identity,
        tr4(
            app.locale,
            "本课目标与演练卡牌",
            "本課目標與演練卡牌",
            "Lesson Objectives & Sample Hand",
            "学習目標・演習カード",
        ),
        |frame, mid_area, th| {
            let split_cards = !sample_cards.is_empty() && mid_area.height >= 5;
            let (obj_area, cards_area) = if split_cards {
                let split = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([Constraint::Min(2), Constraint::Length(3)])
                    .split(mid_area);
                (split[0], Some(split[1]))
            } else {
                (mid_area, None)
            };
            let lines: Vec<Line> = step_summaries
                .iter()
                .map(|s| {
                    Line::from(Span::styled(
                        s.clone(),
                        Style::default().fg(th.text).bg(th.panel_bg),
                    ))
                })
                .collect();
            frame.render_widget(
                Paragraph::new(lines)
                    .style(Style::default().bg(th.panel_bg))
                    .wrap(Wrap { trim: true }),
                obj_area,
            );
            if let Some(ca) = cards_area {
                render_compact_card_roster(frame, app, ca, &sample_cards, &[], th);
            }
        },
        &reward,
        None,
        &btns,
        app.tutorial_select_btn_cursor.min(1),
        app.tutorial_select_focus_bar,
        compact,
    );

    app.hit_map.tutorial_select_btn_start = rects.first().copied();
    app.hit_map.tutorial_select_btn_back = rects.get(1).copied();
    render_status_bar(frame, app, root[2]);
}

fn render_tutorial_play(frame: &mut Frame, app: &mut App, area: Rect) {
    let Some(play) = app.tutorial_play.clone() else {
        return;
    };
    let compact = area.height < 28;
    let top_h: u16 = if compact {
        2
    } else if area.height < 42 {
        3
    } else {
        4
    };
    let hand_h: u16 = if area.height < 26 {
        4
    } else if area.height < 42 {
        6
    } else {
        7
    };

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(top_h),
            Constraint::Min(14),
            Constraint::Length(1),
        ])
        .split(area);

    app.hit_map.tutorial_lesson_tabs.clear();
    app.hit_map.tutorial_btn_pass = None;
    app.hit_map.tutorial_btn_primary = None;
    app.hit_map.tutorial_btn_retry = None;
    app.hit_map.tutorial_btn_menu = None;

    render_tutorial_top(frame, app, root[0], &play, compact);

    let right_w: u16 = if area.width >= 156 {
        54
    } else if area.width >= 134 {
        42
    } else if area.width >= 118 {
        40
    } else if area.width >= 96 {
        30
    } else {
        24
    };

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(50), Constraint::Length(right_w)])
        .split(root[1]);

    let left = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(10), Constraint::Length(hand_h)])
        .split(body[0]);

    let preview = play.current_move_preview(app.catalog);
    render_tutorial_board(frame, app, left[0], &play, preview.as_ref());
    render_tutorial_hand(frame, app, left[1], &play, compact);
    render_tutorial_sidebar(frame, app, body[1], &play, preview.as_ref(), compact);

    if play.session.is_lesson_complete() {
        render_tutorial_complete_overlay(frame, app, body[0], &play, compact);
    }

    render_status_bar(frame, app, root[2]);
}

fn render_tutorial_top(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    play: &TutorialPlayState,
    compact: bool,
) {
    let th = app.theme.palette();
    let lesson = play.session.lesson();
    let lesson_idx = play.session.lesson_index();
    let done_n = app.storage.tutorial_completed_count();
    let score = play.session.score();

    let header_line = Line::from(vec![
        Span::styled(
            format!(" {}/{} ", lesson_idx + 1, TUTORIAL_LESSON_COUNT),
            Style::default()
                .fg(th.select_fg)
                .bg(th.select_bg)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled(
            lesson.title(app.locale).to_string(),
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ ", Style::default().fg(th.text_dim)),
        Span::styled(
            format!(
                "{} · {}",
                lesson.scene(app.locale),
                lesson.instructor_name(app.locale)
            ),
            Style::default().fg(th.accent_alt),
        ),
        Span::styled(" │ ", Style::default().fg(th.text_dim)),
        Span::styled(
            format!("P1 {:>2}", score.scores[0]),
            Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" vs ", Style::default().fg(th.text_dim)),
        Span::styled(
            format!("{:<2} P2", score.scores[1]),
            Style::default().fg(th.p2).add_modifier(Modifier::BOLD),
        ),
    ]);

    let inner = if compact {
        area
    } else if area.height < 4 {
        let block = Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(th.border));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        inner
    } else {
        let title = match app.locale {
            Locale::ZhCn => {
                format!(" 卡姆新手教学 · 官方 5 步微课 (已完成 {done_n}/{TUTORIAL_LESSON_COUNT}) ")
            }
            Locale::ZhTw => {
                format!(" 卡姆新手教學 · 官方 5 步微課 (已完成 {done_n}/{TUTORIAL_LESSON_COUNT}) ")
            }
            Locale::En => {
                format!(" Kalm Official Tutorial (Cleared {done_n}/{TUTORIAL_LESSON_COUNT}) ")
            }
            Locale::Ja => {
                format!(" カーム公式チュートリアル (完了 {done_n}/{TUTORIAL_LESSON_COUNT}) ")
            }
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(th.border))
            .style(Style::default().bg(th.panel_bg))
            .title(truncate_ellipsis(
                &title,
                area.width.saturating_sub(2) as usize,
            ));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        inner
    };

    if inner.height == 0 || inner.width == 0 {
        return;
    }
    frame.render_widget(
        Paragraph::new(header_line),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );

    if inner.height >= 2 {
        let tab_y = inner.y + 1;
        let mut cursor_x = inner.x + 1;
        let max_x = inner.x + inner.width;
        let short_names = [
            tr4(app.locale, "1.占格", "1.佔格", "1.Territory", "1.陣地"),
            tr4(app.locale, "2.升阶", "2.升階", "2.Ranks", "2.ランク"),
            tr4(
                app.locale,
                "3.强化/摧毁",
                "3.強化/消滅",
                "3.Effects",
                "3.強化/消滅",
            ),
            tr4(app.locale, "4.替换卡", "4.替換卡", "4.Replace", "4.上書き"),
            tr4(
                app.locale,
                "5.过牌计分",
                "5.過牌計分",
                "5.Scoring",
                "5.パス集計",
            ),
        ];
        for (idx, short_lbl) in short_names.iter().enumerate() {
            let cleared = app.storage.is_tutorial_lesson_completed(idx)
                || play.session.completed_lessons()[idx];
            let active = idx == lesson_idx;
            let mark = if cleared { "★" } else { "·" };
            let chip = format!(" {mark}{short_lbl} ");
            let cw = chip.width() as u16;
            if cursor_x + cw > max_x {
                break;
            }
            let rect = Rect::new(cursor_x, tab_y, cw, 1);
            app.hit_map.tutorial_lesson_tabs.push((idx, rect));
            let style = if active {
                Style::default()
                    .fg(th.select_fg)
                    .bg(th.select_bg)
                    .add_modifier(Modifier::BOLD)
            } else if cleared {
                Style::default()
                    .fg(th.positive)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(th.text_dim)
            };
            frame.buffer_mut().set_string(cursor_x, tab_y, &chip, style);
            cursor_x = cursor_x.saturating_add(cw + 1);
        }
    }
}

fn render_tutorial_board(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    play: &TutorialPlayState,
    preview: Option<&MovePreview>,
) {
    let th = app.theme.palette();
    let glyphs = app.glyphs();
    let board_active = matches!(
        play.play_state,
        PlayInputState::PlaceCard | PlayInputState::InspectBoard
    );
    let step = play.session.current_step();
    let expecting_pass = step.is_some_and(|s| s.expected.is_pass());

    let board_title = if expecting_pass {
        match app.locale {
            Locale::ZhCn => format!(
                " ★ 教学棋盘 · 请按 {} 过牌（PASS）进入逐行计分结算！ ",
                glyphs.pass()
            ),
            Locale::ZhTw => format!(
                " ★ 教學棋盤 · 請按 {} 過牌（PASS）進入逐列計分結算！ ",
                glyphs.pass()
            ),
            Locale::En => format!(
                " ★ Tutorial Board · Press {} to PASS & score all 3 lanes! ",
                glyphs.pass()
            ),
            Locale::Ja => format!(
                " ★ 盤面 · {} でパスして3レーン集計へ進もう！ ",
                glyphs.pass()
            ),
        }
    } else {
        match (app.locale, play.play_state) {
            (Locale::ZhCn, PlayInputState::SelectCard) => format!(
                " 教学 3×5 棋盘 [选牌态 · 选中★引导手牌 · {}检视] ",
                glyphs.inspect()
            ),
            (Locale::ZhCn, PlayInputState::PlaceCard) => format!(
                " ★ 教学 3×5 棋盘 [落子态 · 移至★目标格按{} · {}退回] ",
                glyphs.confirm(),
                glyphs.cancel()
            ),
            (Locale::ZhCn, PlayInputState::InspectBoard) => format!(
                " ★ 教学 3×5 棋盘 [检视棋盘 · {}/{}返回选牌] ",
                glyphs.cancel(),
                glyphs.inspect()
            ),
            (Locale::ZhTw, PlayInputState::SelectCard) => format!(
                " 教學 3×5 棋盤 [選牌態 · 選中★引導手牌 · {}檢視] ",
                glyphs.inspect()
            ),
            (Locale::ZhTw, PlayInputState::PlaceCard) => format!(
                " ★ 教學 3×5 棋盤 [落子態 · 移至★目標格按{} · {}退回] ",
                glyphs.confirm(),
                glyphs.cancel()
            ),
            (Locale::ZhTw, PlayInputState::InspectBoard) => format!(
                " ★ 教學 3×5 棋盤 [檢視棋盤 · {}/{}返回選牌] ",
                glyphs.cancel(),
                glyphs.inspect()
            ),
            (Locale::En, PlayInputState::SelectCard) => format!(
                " Tutorial 3x5 Board [SelectCard · Pick ★Guided · {} Inspect] ",
                glyphs.inspect()
            ),
            (Locale::En, PlayInputState::PlaceCard) => format!(
                " ★ Tutorial 3x5 Board [PlaceCard · Aim ★HERE {} · {} Back] ",
                glyphs.confirm(),
                glyphs.cancel()
            ),
            (Locale::En, PlayInputState::InspectBoard) => format!(
                " ★ Tutorial 3x5 Board [InspectBoard · {}/{} Return] ",
                glyphs.cancel(),
                glyphs.inspect()
            ),
            (Locale::Ja, PlayInputState::SelectCard) => format!(
                " 3×5盤面 [手札選択 · ★推奨を選択 · {}確認] ",
                glyphs.inspect()
            ),
            (Locale::Ja, PlayInputState::PlaceCard) => format!(
                " ★ 3×5盤面 [配置中 · ★目標マスで{} · {}戻る] ",
                glyphs.confirm(),
                glyphs.cancel()
            ),
            (Locale::Ja, PlayInputState::InspectBoard) => format!(
                " ★ 3×5盤面 [盤面確認 · {}/{}で戻る] ",
                glyphs.cancel(),
                glyphs.inspect()
            ),
        }
    };

    let border_col = if expecting_pass {
        th.accent
    } else {
        match play.play_state {
            PlayInputState::PlaceCard => th.accent,
            PlayInputState::InspectBoard => th.border_focus,
            PlayInputState::SelectCard => th.border,
        }
    };

    let outer = Block::default()
        .borders(Borders::ALL)
        .border_type(if board_active || expecting_pass {
            BorderType::Double
        } else {
            BorderType::Plain
        })
        .border_style(Style::default().fg(border_col))
        .style(Style::default().bg(th.panel_bg))
        .title(truncate_ellipsis(
            &board_title,
            area.width.saturating_sub(2) as usize,
        ));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let geom = compute_board_geometry(inner);
    if geom.cell_w == 0 || geom.cell_h == 0 {
        return;
    }

    if geom.board_rect.y > inner.y {
        let header_y = geom.board_rect.y - 1;
        for c in 0..COLS {
            let col_x = geom.board_rect.x + geom.lane_w + (c as u16) * geom.cell_w;
            draw_centered_text(
                frame.buffer_mut(),
                Rect::new(col_x, header_y, geom.cell_w, 1),
                header_y,
                &format!("C{}", c + 1),
                Style::default().fg(th.text_dim),
            );
        }
    }

    let row_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(geom.cell_h),
            Constraint::Length(geom.cell_h),
            Constraint::Length(geom.cell_h),
        ])
        .split(geom.board_rect);

    let game = play.session.game();
    let score = play.session.score();
    let target_cell = step.and_then(|s| s.highlight_cell);

    let (inf_preview, eff_preview) = if preview.is_some()
        && let Some(h_idx) = play.selected_hand
        && let Some(def) = game.hands[0].get(h_idx).and_then(|&id| app.card_def(id))
    {
        (
            preview_influence(def, play.board_row, play.board_col, Player::P1),
            preview_effects(def, play.board_row, play.board_col, Player::P1),
        )
    } else {
        (Vec::new(), Vec::new())
    };

    let target_tag = tr4(app.locale, "★目标", "★目標", "★HERE", "★目標");
    let pulse = play.pulse_bright();

    for r in 0..ROWS {
        let col_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(geom.lane_w),
                Constraint::Length(geom.cell_w),
                Constraint::Length(geom.cell_w),
                Constraint::Length(geom.cell_w),
                Constraint::Length(geom.cell_w),
                Constraint::Length(geom.cell_w),
                Constraint::Length(geom.lane_w),
            ])
            .split(row_chunks[r]);

        render_replay_lane_score(
            frame,
            col_chunks[0],
            r,
            Player::P1,
            score.rows[r],
            score.bonuses[r],
            &th,
        );
        render_replay_lane_score(
            frame,
            col_chunks[COLS + 1],
            r,
            Player::P2,
            score.rows[r],
            score.bonuses[r],
            &th,
        );

        for c in 0..COLS {
            let cell_rect = col_chunks[c + 1];
            app.hit_map.board_cells[r][c] = cell_rect;

            let is_target = target_cell == Some((r, c));
            let is_cursor = board_active && play.board_row == r && play.board_col == c;
            let is_legal = play.is_legal_target(r, c, app.catalog);
            let in_inf = inf_preview.contains(&(r, c));
            let in_eff = eff_preview.contains(&(r, c));

            render_replay_board_cell(frame, app, game, cell_rect, r, c, is_target, is_cursor);

            if is_target && cell_rect.width >= 7 {
                let tag_style = if pulse || is_cursor {
                    Style::default()
                        .fg(th.select_fg)
                        .bg(th.select_bg)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                        .fg(th.accent)
                        .bg(th.panel_bg)
                        .add_modifier(Modifier::BOLD)
                };
                frame.buffer_mut().set_string(
                    cell_rect.x + 1,
                    cell_rect.y,
                    truncate_width(target_tag, cell_rect.width.saturating_sub(2) as usize),
                    tag_style,
                );
                // On bottom edge show crisp coord reminder (e.g. " B1 ") when height >= 3
                if cell_rect.height >= 3 && cell_rect.width >= 8 {
                    let row_ch = ['A', 'B', 'C'][r];
                    let coord = format!(" {row_ch}{} ", c + 1);
                    let cx = cell_rect.x + cell_rect.width.saturating_sub(coord.len() as u16) / 2;
                    frame.buffer_mut().set_string(
                        cx,
                        cell_rect.y + cell_rect.height - 1,
                        &coord,
                        Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
                    );
                }
            } else if in_eff && cell_rect.width >= 7 {
                frame.buffer_mut().set_string(
                    cell_rect.x + 1,
                    cell_rect.y + cell_rect.height.saturating_sub(1),
                    tr4(app.locale, "*效果", "*效果", "*EFF", "*効果"),
                    Style::default()
                        .fg(th.negative)
                        .add_modifier(Modifier::BOLD),
                );
            } else if in_inf && cell_rect.width >= 7 {
                frame.buffer_mut().set_string(
                    cell_rect.x + 1,
                    cell_rect.y + cell_rect.height.saturating_sub(1),
                    tr4(app.locale, "+占格", "+佔格", "+PAWN", "+陣地"),
                    Style::default().fg(th.accent),
                );
            } else if is_legal && !is_cursor && cell_rect.width >= 6 {
                frame.buffer_mut().set_string(
                    cell_rect.x + 1,
                    cell_rect.y,
                    "[+]",
                    Style::default()
                        .fg(th.positive)
                        .add_modifier(Modifier::BOLD),
                );
            }
        }
    }
}

fn render_tutorial_hand(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    play: &TutorialPlayState,
    compact: bool,
) {
    let th = app.theme.palette();
    let glyphs = app.glyphs();
    let hand = &play.session.game().hands[0];
    let step = play.session.current_step();
    let guided_hand_idx = step.and_then(|s| s.highlight_hand_index);
    let expecting_pass = step.is_some_and(|s| s.expected.is_pass());

    let hand_active = play.play_state == PlayInputState::SelectCard;
    let title = if expecting_pass {
        match app.locale {
            Locale::ZhCn => format!(" ★ 手牌区 · 本步请按 {} 执行过牌（PASS） ", glyphs.pass()),
            Locale::ZhTw => format!(" ★ 手牌區 · 本步請按 {} 執行過牌（PASS） ", glyphs.pass()),
            Locale::En => format!(
                " ★ Hand Dock · Press {} to PASS and finish scoring ",
                glyphs.pass()
            ),
            Locale::Ja => format!(" ★ 手札 · {} でパスしてレーン集計へ進もう ", glyphs.pass()),
        }
    } else if hand.is_empty() {
        tr4(
            app.locale,
            " 教学手牌 (0) ",
            " 教學手牌 (0) ",
            " Hand (0) ",
            " 手札 (0) ",
        )
        .to_string()
    } else {
        let pick_key = glyphs.confirm_or_slots(hand.len().min(9));
        match app.locale {
            Locale::ZhCn => format!(
                " 教学手牌 ({}) [{}移动 · {}锁定★引导牌] ",
                hand.len(),
                glyphs.dir_lr(),
                pick_key
            ),
            Locale::ZhTw => format!(
                " 教學手牌 ({}) [{}移動 · {}鎖定★引導牌] ",
                hand.len(),
                glyphs.dir_lr(),
                pick_key
            ),
            Locale::En => format!(
                " Tutorial Hand ({}) [{} · {} Lock ★Guided Card] ",
                hand.len(),
                glyphs.dir_lr(),
                pick_key
            ),
            Locale::Ja => format!(
                " 手札 ({}) [{}選択 · {} で★推奨カード決定] ",
                hand.len(),
                glyphs.dir_lr(),
                pick_key
            ),
        }
    };

    let dock = Block::default()
        .borders(Borders::TOP)
        .border_type(if hand_active || expecting_pass {
            BorderType::Double
        } else {
            BorderType::Plain
        })
        .border_style(Style::default().fg(if expecting_pass {
            th.accent
        } else if hand_active {
            th.border_focus
        } else {
            th.border
        }))
        .style(Style::default().bg(th.panel_bg))
        .title(truncate_ellipsis(
            &title,
            area.width.saturating_sub(2) as usize,
        ));
    let inner = dock.inner(area);
    frame.render_widget(dock, area);
    app.hit_map.hand_slots.clear();

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    if expecting_pass && hand.is_empty() {
        let btn_w = inner.width.saturating_sub(4).clamp(24, 46);
        let btn_h = inner.height.min(3);
        let bx = inner.x + inner.width.saturating_sub(btn_w) / 2;
        let by = inner.y + inner.height.saturating_sub(btn_h) / 2;
        let btn_rect = Rect::new(bx, by, btn_w, btn_h);
        app.hit_map.tutorial_btn_pass = Some(btn_rect);

        let lbl = match app.locale {
            Locale::ZhCn => format!("★ {} 立即过牌（PASS）并结算三行总分", glyphs.pass()),
            Locale::ZhTw => format!("★ {} 立即過牌（PASS）並結算三列總分", glyphs.pass()),
            Locale::En => format!("★ {} PASS Now & Score All 3 Lanes", glyphs.pass()),
            Locale::Ja => format!("★ {} パスして3レーンを集計する", glyphs.pass()),
        };
        if btn_h >= 3 {
            let b = Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Double)
                .style(Style::default().bg(th.panel_bg).fg(th.accent))
                .border_style(Style::default().fg(th.accent));
            let bi = b.inner(btn_rect);
            frame.render_widget(b, btn_rect);
            draw_centered_text(
                frame.buffer_mut(),
                bi,
                bi.y,
                &truncate_ellipsis(&lbl, bi.width as usize),
                Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
            );
        } else {
            draw_centered_text(
                frame.buffer_mut(),
                btn_rect,
                btn_rect.y,
                &truncate_ellipsis(&lbl, btn_rect.width as usize),
                Style::default()
                    .fg(th.select_fg)
                    .bg(th.select_bg)
                    .add_modifier(Modifier::BOLD),
            );
        }
        return;
    }

    if hand.is_empty() {
        draw_centered_text(
            frame.buffer_mut(),
            inner,
            inner.y + inner.height / 2,
            tr4(
                app.locale,
                "手牌已全部打出 · 请查看本课通关提示或按 [R] 重开",
                "手牌已全部打出 · 請檢視本課通關提示或按 [R] 重開",
                "All hand cards played · View summary or press [R] to retry",
                "手札をすべて配置済み · サマリーを確認または [R] でやり直し",
            ),
            Style::default().fg(th.text_dim),
        );
        return;
    }

    let n = hand.len() as u16;
    let gap: u16 = if inner.width >= n * 14 + n.saturating_sub(1) {
        1
    } else {
        0
    };
    let card_w = (inner.width.saturating_sub(gap * n.saturating_sub(1)) / n).clamp(8, 20);
    let total_w = card_w * n + gap * n.saturating_sub(1);
    let start_x = inner.x + inner.width.saturating_sub(total_w) / 2;
    let can_lift = !compact && inner.height >= 5;
    let lift: u16 = if can_lift { 1 } else { 0 };
    let card_h = inner.height.saturating_sub(lift).min(6);

    for (i, &cid) in hand.iter().enumerate() {
        let sx = start_x + (i as u16) * (card_w + gap);
        let hit = Rect::new(sx, inner.y, card_w, inner.height);
        app.hit_map.hand_slots.push(hit);

        let is_guided = guided_hand_idx == Some(i);
        let is_selected = play.selected_hand == Some(i);
        let is_focused = play.play_state == PlayInputState::SelectCard && play.hand_cursor == i;
        let is_lifted = can_lift && (is_selected || is_focused || is_guided);
        let Some(def) = app.card_def(cid) else {
            continue;
        };

        let cy = if can_lift && !is_lifted {
            inner.y + lift
        } else {
            inner.y
        };
        let rect = Rect::new(sx, cy, card_w, card_h);
        let border_col = if is_selected || is_guided {
            th.accent
        } else if is_focused {
            th.border_focus
        } else if def.rarity == Rarity::Legendary {
            th.replace_badge
        } else {
            th.border
        };

        if card_h >= 3 {
            let cost = cost_short(def);
            let title_line = Line::from(vec![
                Span::styled(
                    format!(" [{}] ", i + 1),
                    Style::default()
                        .fg(if is_selected || is_guided {
                            th.accent
                        } else {
                            th.text
                        })
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{cost} "),
                    Style::default().fg(th.warning).add_modifier(Modifier::BOLD),
                ),
            ]);
            let mut block = Block::default()
                .borders(Borders::ALL)
                .border_type(if is_selected || is_focused || is_guided {
                    BorderType::Double
                } else {
                    BorderType::Rounded
                })
                .border_style(Style::default().fg(border_col))
                .title(title_line);
            if is_guided {
                let badge = tr4(app.locale, " ★引导 ", " ★引導 ", " ★PICK ", " ★推奨 ");
                block = block.title_bottom(
                    Line::from(Span::styled(
                        badge,
                        Style::default()
                            .fg(th.select_fg)
                            .bg(th.select_bg)
                            .add_modifier(Modifier::BOLD),
                    ))
                    .centered(),
                );
            }
            let ci = block.inner(rect);
            frame.render_widget(block, rect);

            if ci.width > 0 && ci.height > 0 {
                let cname = app.card_name(def.id);
                draw_centered_text(
                    frame.buffer_mut(),
                    ci,
                    ci.y,
                    &truncate_ellipsis(&cname, ci.width as usize),
                    Style::default().fg(th.text).add_modifier(Modifier::BOLD),
                );
                if ci.height >= 2 {
                    draw_centered_text(
                        frame.buffer_mut(),
                        ci,
                        ci.y + 1,
                        &format!("PWR {}", def.power),
                        Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
                    );
                }
                if ci.height >= 3 {
                    let ab = card_ability_inline(def, app.catalog, app.locale);
                    draw_centered_text(
                        frame.buffer_mut(),
                        ci,
                        ci.y + 2,
                        &truncate_ellipsis(&ab, ci.width as usize),
                        Style::default().fg(th.text_dim),
                    );
                }
            }
        } else {
            let tag = if is_guided { "★" } else { " " };
            let txt = format!("{tag}[{}] {}", i + 1, app.card_name(def.id));
            frame.buffer_mut().set_string(
                hit.x,
                hit.y,
                truncate_ellipsis(&txt, hit.width as usize),
                Style::default()
                    .fg(if is_selected || is_guided {
                        th.accent
                    } else {
                        th.text
                    })
                    .add_modifier(if is_selected || is_focused || is_guided {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            );
        }
    }
}

fn render_tutorial_sidebar(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    play: &TutorialPlayState,
    preview: Option<&MovePreview>,
    compact: bool,
) {
    let th = app.theme.palette();
    let glyphs = app.glyphs();
    let guide_h: u16 = if area.height >= 34 {
        15
    } else if area.height >= 24 {
        12
    } else {
        9
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(guide_h), Constraint::Min(6)])
        .split(area);

    // 1. Instructor 4-locale Guidance & Feedback Card
    let lesson = play.session.lesson();
    let guide_title = format!(" {} ", lesson.instructor_name(app.locale));
    let guide_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(if play.last_hint.is_some() {
            th.accent
        } else if play.session.is_lesson_complete() {
            th.positive
        } else {
            th.border_focus
        }))
        .style(Style::default().bg(th.panel_bg))
        .title(truncate_ellipsis(
            &guide_title,
            chunks[0].width.saturating_sub(2) as usize,
        ));
    let g_in = guide_block.inner(chunks[0]);
    frame.render_widget(guide_block, chunks[0]);

    if g_in.width > 0 && g_in.height > 0 {
        let mut lines: Vec<Line<'static>> = Vec::new();
        if let Some(step) = play.session.current_step() {
            lines.push(Line::from(vec![
                Span::styled(
                    format!(
                        "[{}/{}] ",
                        play.session.step_index() + 1,
                        play.session.step_count()
                    ),
                    Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    step.title(app.locale).to_string(),
                    Style::default()
                        .fg(th.accent_alt)
                        .add_modifier(Modifier::BOLD),
                ),
            ]));
            lines.push(Line::from(Span::styled(
                glyphs.format_inline_keys(step.instruction(app.locale)),
                Style::default().fg(th.text),
            )));
            if step.expected.is_pass() {
                lines.push(Line::from(""));
                let pass_cta = match app.locale {
                    Locale::ZhCn => format!(
                        "★ 行动指引：按 {} 执行过牌（PASS）结束本局并查看逐行计分！",
                        glyphs.pass()
                    ),
                    Locale::ZhTw => format!(
                        "★ 行動指引：按 {} 執行過牌（PASS）結束本局並檢視逐列計分！",
                        glyphs.pass()
                    ),
                    Locale::En => format!(
                        "★ Next Step: Press {} to PASS and trigger 3-lane scoring!",
                        glyphs.pass()
                    ),
                    Locale::Ja => format!(
                        "★ 次の操作：{} でパスして3レーンの得点集計を確認しよう！",
                        glyphs.pass()
                    ),
                };
                lines.push(Line::from(Span::styled(
                    pass_cta,
                    Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
                )));
            }
        } else {
            lines.push(Line::from(Span::styled(
                tr4(
                    app.locale,
                    "★ 本课所有步骤已完成！",
                    "★ 本課所有步驟已完成！",
                    "★ All steps in this lesson cleared!",
                    "★ このレッスンの全ステップ完了！",
                ),
                Style::default()
                    .fg(th.positive)
                    .add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                lesson.completion_summary(app.locale).to_string(),
                Style::default().fg(th.text),
            )));
        }

        if let Some(ref hint) = play.last_hint {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                format!(
                    "{}{}",
                    tr4(
                        app.locale,
                        "★ 温馨提示：",
                        "★ 溫馨提示：",
                        "★ Hint: ",
                        "★ ヒント："
                    ),
                    glyphs.format_inline_keys(hint.message(app.locale))
                ),
                Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
            )));
        } else if let Some(takeaway) = play.session.last_takeaway() {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                format!(
                    "{}{}",
                    tr4(
                        app.locale,
                        "✓ 要点：",
                        "✓ 要點：",
                        "✓ Takeaway: ",
                        "✓ ポイント："
                    ),
                    takeaway.get(app.locale)
                ),
                Style::default().fg(th.positive),
            )));
        } else if !compact {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                lesson.overview(app.locale).to_string(),
                Style::default().fg(th.text_dim),
            )));
        }

        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), g_in);
    }

    // 2. Card Inspector (Sprite + 5x5 Pattern + Ability + Live MovePreview)
    let inspected_id = app.inspected_card_id();
    let card = inspected_id.and_then(|id| app.card_def(id));
    let insp_title = match card {
        Some(c) => format!(
            " {} #{:03} ",
            tr4(
                app.locale,
                "卡牌详情",
                "卡牌詳情",
                "Card Details",
                "カード詳細"
            ),
            c.id
        ),
        None => tr4(
            app.locale,
            " 卡牌详情 ",
            " 卡牌詳情 ",
            " Card Details ",
            " カード詳細 ",
        )
        .into(),
    };
    let insp_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(th.border))
        .style(Style::default().bg(th.panel_bg))
        .title(insp_title);
    let i_in = insp_block.inner(chunks[1]);
    frame.render_widget(insp_block, chunks[1]);

    if i_in.width == 0 || i_in.height == 0 {
        return;
    }

    let Some(def) = card else {
        let insp_empty = match app.locale {
            Locale::ZhCn => format!("选中手牌或按 {} 检视棋盘卡牌详情", glyphs.inspect()),
            Locale::ZhTw => format!("選中手牌或按 {} 檢視棋盤卡牌詳情", glyphs.inspect()),
            Locale::En => format!(
                "Select a hand card or press {} to inspect board cards",
                glyphs.inspect()
            ),
            Locale::Ja => format!("手札選択または {} で盤面カード詳細を確認", glyphs.inspect()),
        };
        frame.render_widget(
            Paragraph::new(insp_empty)
                .style(Style::default().fg(th.text_dim))
                .wrap(Wrap { trim: true }),
            i_in,
        );
        return;
    };

    let show_hero = i_in.height >= 10 && i_in.width >= 24;
    let hero_h: u16 = if !compact && i_in.height >= 19 && i_in.width >= 38 {
        12
    } else if show_hero {
        6
    } else {
        0
    };

    let sub = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(hero_h), Constraint::Min(3)])
        .split(i_in);

    if hero_h > 0 {
        let is_detail = hero_h >= 12;
        let spr_w: u16 = if is_detail { 24 } else { 12 };
        let h_split = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(spr_w),
                Constraint::Length(1),
                Constraint::Min(10),
            ])
            .split(sub[0]);
        let spr = app.sprites.resolve(def);
        render_sprite_on_bg(
            frame.buffer_mut(),
            h_split[0],
            &spr,
            if is_detail {
                SpriteSize::Detail24
            } else {
                SpriteSize::Mini12
            },
            app.graphics,
            app.backdrop,
            Some(th.card_matte),
            &def.short_name,
        );
        render_pattern_5x5(frame, h_split[2], def, Player::P1, &th);
    }

    let mut meta = vec![
        Line::from(vec![
            Span::styled(
                app.card_name(def.id),
                Style::default().fg(th.text).add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(
                format!("[{}]", localized_rarity(def.rarity, app.locale)),
                Style::default().fg(th.text_dim),
            ),
        ]),
        Line::from(vec![Span::styled(
            format!("{}  PWR:{}", cost_label(def, app.locale), def.power),
            Style::default().fg(th.accent),
        )]),
        Line::from(Span::styled(
            card_ability_inline(def, app.catalog, app.locale),
            Style::default().fg(th.accent_alt),
        )),
    ];
    if let Some(p) = preview {
        let p1_tot = p.scores_after[0];
        let p2_tot = p.scores_after[1];
        meta.push(Line::from(Span::styled(
            format!(
                "{}: P1 {p1_tot} vs {p2_tot} P2",
                tr4(
                    app.locale,
                    "落牌预测",
                    "落牌預測",
                    "Move Preview",
                    "配置予測"
                )
            ),
            Style::default()
                .fg(th.positive)
                .add_modifier(Modifier::BOLD),
        )));
    }
    frame.render_widget(Paragraph::new(meta).wrap(Wrap { trim: true }), sub[1]);
}

fn render_tutorial_complete_overlay(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    play: &TutorialPlayState,
    compact: bool,
) {
    let th = app.theme.palette();
    let lesson = play.session.lesson();
    let idx = play.session.lesson_index();
    let is_last = idx + 1 >= TUTORIAL_LESSON_COUNT;
    let all_done = app.storage.is_tutorial_all_completed() || play.session.is_all_complete();
    let score = play.session.score();

    let w = area.width.saturating_sub(4).clamp(46, 72);
    let h = area
        .height
        .saturating_sub(2)
        .clamp(12, if compact { 15 } else { 18 });
    if w < 38 || h < 10 {
        return;
    }
    let mx = area.x + area.width.saturating_sub(w) / 2;
    let my = area.y + area.height.saturating_sub(h) / 2;
    let modal = Rect::new(mx, my, w, h);

    frame.render_widget(Clear, modal);
    let title = if all_done && is_last {
        tr4(
            app.locale,
            " ★ 卡姆新手教学全部毕业！(5/5) ",
            " ★ 卡姆新手教學全部畢業！(5/5) ",
            " ★ Kalm Tutorial Graduated! (5/5) ",
            " ★ カーム公式チュートリアル全完了！(5/5) ",
        )
    } else {
        tr4(
            app.locale,
            " ★ 本课通关！ ",
            " ★ 本課通關！ ",
            " ★ Lesson Complete! ",
            " ★ レッスンクリア！ ",
        )
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(if all_done && is_last {
            th.accent
        } else {
            th.positive
        }))
        .title(truncate_ellipsis(title, w.saturating_sub(2) as usize));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);
    if inner.width < 20 || inner.height < 6 {
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(5), Constraint::Length(3)])
        .split(inner);

    let mut lines = vec![
        Line::from(Span::styled(
            format!(
                "{} ({}/{})",
                lesson.title(app.locale),
                idx + 1,
                TUTORIAL_LESSON_COUNT
            ),
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            lesson.completion_summary(app.locale).to_string(),
            Style::default().fg(th.text),
        )),
    ];

    if let Some(ref outcome) = play.last_outcome {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            outcome.takeaway(app.locale).to_string(),
            Style::default().fg(th.positive),
        )));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled(
            format!(
                "L1 {}:{}  │  L2 {}:{}  │  L3 {}:{}  =>  ",
                score.rows[0][0],
                score.rows[0][1],
                score.rows[1][0],
                score.rows[1][1],
                score.rows[2][0],
                score.rows[2][1],
            ),
            Style::default().fg(th.text_dim),
        ),
        Span::styled(
            format!("P1 {} : {} P2", score.scores[0], score.scores[1]),
            Style::default()
                .fg(th.accent_alt)
                .add_modifier(Modifier::BOLD),
        ),
    ]));

    if all_done && is_last {
        lines.push(Line::from(Span::styled(
            tr4(
                app.locale,
                "★ 荣誉徽章已解锁：卡姆见习毕业！现在可一键前往世界巡回挑战卡姆首战「腹语师·宁宁」！",
                "★ 榮譽徽章已解鎖：卡姆見習畢業！現在可一鍵前往世界巡迴挑戰卡姆首戰「腹語師·寧寧」！",
                "★ Badge unlocked: Kalm Graduate! Ready for your first World Tour match vs Nene!",
                "★ 称号獲得：カーム見習い卒業！ワールドツアー初戦「ネネ」に挑戦しよう！",
            ),
            Style::default()
                .fg(th.accent)
                .add_modifier(Modifier::BOLD),
        )));
    }

    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        chunks[0],
    );

    // Focusable 3-button ButtonBar: [Next Lesson / Challenge Nene] | [Retry] | [Lobby]
    let btn_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(48),
            Constraint::Percentage(26),
            Constraint::Percentage(26),
        ])
        .split(chunks[1]);

    app.hit_map.tutorial_btn_primary = Some(btn_cols[0]);
    app.hit_map.tutorial_btn_retry = Some(btn_cols[1]);
    app.hit_map.tutorial_btn_menu = Some(btn_cols[2]);

    let primary_lbl = if !is_last {
        match app.locale {
            Locale::ZhCn => format!("下一课 ({}/{})", idx + 2, TUTORIAL_LESSON_COUNT),
            Locale::ZhTw => format!("下一課 ({}/{})", idx + 2, TUTORIAL_LESSON_COUNT),
            Locale::En => format!("Next ({}/{})", idx + 2, TUTORIAL_LESSON_COUNT),
            Locale::Ja => format!("次へ ({}/{})", idx + 2, TUTORIAL_LESSON_COUNT),
        }
    } else {
        tr4(
            app.locale,
            "世界巡回·挑战宁宁",
            "世界巡迴·挑戰寧寧",
            "Tour: Battle Nene",
            "初戦・ネネに挑戦",
        )
        .to_string()
    };
    let retry_lbl = tr4(
        app.locale,
        "[R] 重练",
        "[R] 重練",
        "[R] Retry",
        "[R] 再挑戦",
    );
    let menu_lbl = tr4(
        app.locale,
        "[Esc] 大厅",
        "[Esc] 大廳",
        "[Esc] Lobby",
        "[Esc] ロビー",
    );

    let glyphs = app.glyphs();
    let sel = play.complete_cursor.min(2);
    let b0 = crate::widgets::button_bar::ButtonSpec::new(&primary_lbl, th.accent);
    let b1 = crate::widgets::button_bar::ButtonSpec::new(retry_lbl, th.accent_alt);
    let b2 = crate::widgets::button_bar::ButtonSpec::new(menu_lbl, th.text);
    crate::widgets::button_bar::render_button_in_rect(
        frame,
        btn_cols[0],
        &b0,
        sel == 0,
        &th,
        &glyphs,
    );
    crate::widgets::button_bar::render_button_in_rect(
        frame,
        btn_cols[1],
        &b1,
        sel == 1,
        &th,
        &glyphs,
    );
    crate::widgets::button_bar::render_button_in_rect(
        frame,
        btn_cols[2],
        &b2,
        sel == 2,
        &th,
        &glyphs,
    );
}

/// Helper to retrieve the 5 Kalm Tutorial lesson specs for lobby previews.
pub fn tutorial_lessons() -> &'static [qbt_core::TutorialLessonSpec] {
    TutorialCatalog::embedded().lessons()
}

/// Convert a tutorial play attempt into `TutorialExpectedAction::Play`.
pub fn make_tutorial_play_action(
    hand_index: usize,
    row: usize,
    col: usize,
) -> TutorialExpectedAction {
    TutorialExpectedAction::Play {
        hand_index,
        row,
        col,
    }
}
