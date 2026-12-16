// SPDX-License-Identifier: GPL-3.0-only
//! Card Carnival (22 official puzzles + custom `QBP1-` puzzle import/export):
//! - Select screen: chapter filter (All / Ch 6 / Ch 12), localized ZH/EN titles & hints,
//!   cleared `★` badges persisted via `storage.rs`, and `QBP1-` share-code import modal.
//! - Play screen: strictly uniform 3x5 board (`compute_board_geometry`), lifted fixed-hand dock,
//!   live MovePreview & card inspector, `[R]` instant retry, `[H]` DFS next-move hint via
//!   `verify_puzzle_solvable`, and `[E]` `QBP1-` export (with OSC 52 clipboard).

use crate::app::{App, PlayInputState};
use crate::renderer::halfblock::{SpriteSize, render_sprite_on_bg};
use crate::ui::render_status_bar;
use crate::widgets::{
    board::{compute_board_geometry, render_replay_board_cell, render_replay_lane_score},
    button_bar::{ButtonOrientation, ButtonSpec, render_button_bar},
    card_ability_inline, cost_label, cost_short, draw_centered_text,
    pattern5x5::render_pattern_5x5,
    rb_dossier::{
        DossierHeaderSpec, DossierIdentitySpec, DossierListRow, DossierRewardSpec,
        DossierRowStatus, DossierTabItem, render_dossier_header, render_dossier_list,
        render_dossier_panel,
    },
    tr, tr4, truncate_ellipsis, truncate_width,
};
use qbt_core::{
    COLS, CardCatalog, CareerCatalog, CareerUnlockKind, CustomBoardTile, CustomPuzzleSpec, Locale,
    MAX_PUZZLE_TITLE_CHARS, MovePreview, Phase, Placement, Player, Position, PuzzleActionMode,
    PuzzleCatalog, PuzzleDefinition, PuzzleSession, PuzzleStatus, PuzzleWinCondition,
    PuzzleWinningMove, ROWS, Rarity, RulesVersion, export_position, legal_moves_with_catalog,
    score_breakdown_with_catalog, simulate_move_preview_with_catalog,
};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarnivalChapterFilter {
    All,
    Chapter6,
    Chapter12,
}

impl CarnivalChapterFilter {
    pub const ALL: [CarnivalChapterFilter; 3] = [
        CarnivalChapterFilter::All,
        CarnivalChapterFilter::Chapter6,
        CarnivalChapterFilter::Chapter12,
    ];

    pub fn next(self) -> Self {
        match self {
            CarnivalChapterFilter::All => CarnivalChapterFilter::Chapter6,
            CarnivalChapterFilter::Chapter6 => CarnivalChapterFilter::Chapter12,
            CarnivalChapterFilter::Chapter12 => CarnivalChapterFilter::All,
        }
    }

    pub fn matches(self, chapter: u8) -> bool {
        match self {
            CarnivalChapterFilter::All => true,
            CarnivalChapterFilter::Chapter6 => chapter == 6,
            CarnivalChapterFilter::Chapter12 => chapter == 12,
        }
    }

    pub const fn label(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::ZhCn, CarnivalChapterFilter::All) => "全部 (22)",
            (Locale::ZhCn, CarnivalChapterFilter::Chapter6) => "第6章",
            (Locale::ZhCn, CarnivalChapterFilter::Chapter12) => "第12章",
            (Locale::ZhTw, CarnivalChapterFilter::All) => "全部 (22)",
            (Locale::ZhTw, CarnivalChapterFilter::Chapter6) => "第6章",
            (Locale::ZhTw, CarnivalChapterFilter::Chapter12) => "第12章",
            (Locale::En, CarnivalChapterFilter::All) => "All (22)",
            (Locale::En, CarnivalChapterFilter::Chapter6) => "Ch 6",
            (Locale::En, CarnivalChapterFilter::Chapter12) => "Ch 12",
            (Locale::Ja, CarnivalChapterFilter::All) => "全て (22)",
            (Locale::Ja, CarnivalChapterFilter::Chapter6) => "第6章",
            (Locale::Ja, CarnivalChapterFilter::Chapter12) => "第12章",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarnivalView {
    Select,
    Play,
}

#[derive(Debug, Clone)]
pub struct CarnivalPlayState {
    pub def: PuzzleDefinition,
    pub session: PuzzleSession,
    pub is_custom: bool,
    pub play_state: PlayInputState,
    pub board_row: usize,
    pub board_col: usize,
    pub hand_cursor: usize,
    pub selected_hand: Option<usize>,
    pub hint_move: Option<PuzzleWinningMove>,
    pub hint_text: Option<String>,
    pub last_export_code: Option<String>,
    pub result_cursor: usize,
}

impl CarnivalPlayState {
    pub fn new(
        def: PuzzleDefinition,
        is_custom: bool,
        catalog: &CardCatalog,
    ) -> Result<Self, String> {
        let session = PuzzleSession::new_with_catalog(&def, catalog).map_err(|e| e.to_string())?;
        Ok(Self {
            def,
            session,
            is_custom,
            play_state: PlayInputState::SelectCard,
            board_row: 1,
            board_col: 1,
            hand_cursor: 0,
            selected_hand: None,
            hint_move: None,
            hint_text: None,
            last_export_code: None,
            result_cursor: 0,
        })
    }

    /// Build a live `PuzzleDefinition` from the current mid-puzzle board & hand so
    /// `verify_puzzle_solvable` computes the exact next winning move from here.
    pub fn live_solver_definition(&self) -> PuzzleDefinition {
        let mut pos: Position = export_position(self.session.game());
        pos.decks = Some([Vec::new(), Vec::new()]);
        pos.hands[1].clear();
        pos.discard = Some([Vec::new(), Vec::new()]);
        pos.no_turn_draw = Some(true);
        pos.turn = Some(Player::P1);
        pos.phase = Some(Phase::Playing);
        pos.passes = Some(0);

        let mut def = self.def.clone();
        def.rules_version = RulesVersion::TurnDrawV1;
        def.action_mode = PuzzleActionMode::FixedHandSolo;
        def.win_condition = PuzzleWinCondition::ScoreWin;
        def.initial = pos;
        def
    }

    /// Convert the puzzle's initial setup into a `CustomPuzzleSpec` suitable for `QBP1-` export.
    pub fn to_custom_spec(&self, localized_title: &str) -> CustomPuzzleSpec {
        let title: String = localized_title
            .trim()
            .chars()
            .take(MAX_PUZZLE_TITLE_CHARS)
            .collect();
        let title = if title.is_empty() {
            "Carnival Puzzle".to_string()
        } else {
            title
        };
        let hand = self.def.initial.hands[0].clone();
        let mut board = Vec::new();
        if let Some(tiles) = &self.def.initial.board {
            for t in tiles {
                let Some(owner) = t.owner else { continue };
                if let Some(card_id) = t.card_id {
                    board.push(CustomBoardTile::card(t.row, t.col, owner, card_id));
                } else if let Some(pawns) = t.pawns
                    && pawns > 0
                {
                    board.push(CustomBoardTile::pawn(t.row, t.col, owner, pawns));
                }
            }
        }
        CustomPuzzleSpec { title, hand, board }
    }

    pub fn current_move_preview(&self, catalog: &CardCatalog) -> Option<MovePreview> {
        let game = self.session.game();
        if game.phase != Phase::Playing {
            return None;
        }
        let h = self.selected_hand?;
        simulate_move_preview_with_catalog(
            game,
            Player::P1,
            h,
            self.board_row,
            self.board_col,
            catalog,
        )
    }

    pub fn is_legal_target(&self, row: usize, col: usize, catalog: &CardCatalog) -> bool {
        let game = self.session.game();
        if game.phase != Phase::Playing {
            return false;
        }
        let Some(h) = self.selected_hand else {
            return false;
        };
        legal_moves_with_catalog(game, Player::P1, catalog)
            .iter()
            .any(|m| m.hand_index == h && m.row == row && m.col == col)
    }
}

pub fn render_carnival(frame: &mut Frame, app: &mut App, area: Rect) {
    match app.carnival_view {
        CarnivalView::Select => render_carnival_select(frame, app, area),
        CarnivalView::Play => render_carnival_play(frame, app, area),
    }
}

fn render_carnival_select(frame: &mut Frame, app: &mut App, area: Rect) {
    let compact = area.height < 28 || area.width < 100;
    let top_h: u16 = if compact { 2 } else { 4 };

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(top_h),
            Constraint::Min(14),
            Constraint::Length(1),
        ])
        .split(area);

    app.hit_map.carnival_rows.clear();
    app.hit_map.carnival_filter_tabs.clear();
    app.hit_map.carnival_btn_start = None;
    app.hit_map.carnival_btn_import = None;

    let catalog = PuzzleCatalog::embedded();
    let total_puzzles = catalog.len();
    let cleared_count = catalog
        .all()
        .iter()
        .filter(|p| app.storage.is_puzzle_cleared(&p.id))
        .count();

    // 1. Unified Royal Header + Clickable Chapter Tabs
    let tabs: Vec<DossierTabItem> = CarnivalChapterFilter::ALL
        .iter()
        .map(|&filter| DossierTabItem {
            label: filter.label(app.locale).to_string(),
            active: filter == app.carnival_filter,
            locked: false,
            danger: false,
        })
        .collect();
    let header_spec = DossierHeaderSpec {
        title: tr4(
            app.locale,
            "卡牌嘉年华 · 22 关残局解谜",
            "卡牌嘉年華 · 22 關殘局解謎",
            "CARD CARNIVAL · 22 PUZZLES",
            "カードカーニバル · 全22問パズル",
        ),
        frame_title: tr4(
            app.locale,
            " QUEEN'S BLOOD · 卡牌嘉年华 ",
            " QUEEN'S BLOOD · 卡牌嘉年華 ",
            " QUEEN'S BLOOD · Card Carnival ",
            " QUEEN'S BLOOD · カードカーニバル ",
        ),
        progress_badge: format!("★ {cleared_count}/{total_puzzles}"),
        progress_complete: cleared_count == total_puzzles,
        extra_spans: Vec::new(),
        show_career_pill: true,
    };
    let tab_rects = render_dossier_header(frame, app, root[0], &header_spec, &tabs, compact);
    for (idx, r) in tab_rects.into_iter().enumerate() {
        if let Some(&filter) = CarnivalChapterFilter::ALL.get(idx)
            && r.width > 0
            && r.height > 0
        {
            app.hit_map.carnival_filter_tabs.push((filter, r));
        }
    }

    let left_w: u16 = if area.width >= 132 {
        46
    } else if area.width >= 104 {
        38
    } else {
        30
    };
    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(left_w), Constraint::Min(40)])
        .split(root[1]);

    let filtered = app.carnival_filtered_indices();
    render_puzzle_list(frame, app, body[0], catalog, &filtered);
    render_puzzle_preview(frame, app, body[1], catalog, &filtered, compact);

    if app.carnival_import_mode {
        render_qbp1_import_modal(frame, app, area);
    }

    render_status_bar(frame, app, root[2]);
}

fn render_puzzle_list(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    catalog: &PuzzleCatalog,
    filtered: &[usize],
) {
    let th = app.theme.palette();
    let rows: Vec<DossierListRow> = filtered
        .iter()
        .map(|&p_idx| {
            let def = &catalog.all()[p_idx];
            let cleared = app.storage.is_puzzle_cleared(&def.id);
            DossierListRow {
                title: catalog.title(&def.id, app.locale).to_string(),
                subtitle: catalog.category_label(def.category, app.locale).to_string(),
                right_badge: format!("C{:02}", def.chapter),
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

    let g = app.glyphs();
    let list_foot = if g.is_gamepad() {
        match app.locale {
            Locale::ZhCn => format!("{}切章节 · {}切底栏", g.prev_next_tab(), g.focus_bar_key()),
            Locale::ZhTw => format!("{}切章節 · {}切底欄", g.prev_next_tab(), g.focus_bar_key()),
            Locale::En => format!("{}Chapter · {}Bar", g.prev_next_tab(), g.focus_bar_key()),
            Locale::Ja => format!("{}章切替 · {}操作欄", g.prev_next_tab(), g.focus_bar_key()),
        }
    } else {
        match app.locale {
            Locale::ZhCn => format!("[F]切章节 · {}切底栏", g.focus_bar_key()),
            Locale::ZhTw => format!("[F]切章節 · {}切底欄", g.focus_bar_key()),
            Locale::En => format!("[F]Chapter · {}Bar", g.focus_bar_key()),
            Locale::Ja => format!("[F]章切替 · {}操作欄", g.focus_bar_key()),
        }
    };
    let hits = render_dossier_list(
        frame,
        area,
        tr4(
            app.locale,
            "残局目录",
            "殘局目錄",
            "Puzzle List",
            "パズル一覧",
        ),
        &rows,
        app.carnival_cursor,
        !app.carnival_select_focus_bar,
        1,
        &th,
        Some(&list_foot),
    );
    for (row_idx, rect) in hits {
        if let Some(&p_idx) = filtered.get(row_idx) {
            app.hit_map.carnival_rows.push((p_idx, rect));
        }
    }
}

fn render_puzzle_preview(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    catalog: &PuzzleCatalog,
    filtered: &[usize],
    compact: bool,
) {
    let Some(&p_idx) = filtered.get(app.carnival_cursor.min(filtered.len().saturating_sub(1)))
    else {
        return;
    };
    let th = app.theme.palette();
    let def = &catalog.all()[p_idx];
    let cleared = app.storage.is_puzzle_cleared(&def.id);
    let title = catalog.title(&def.id, app.locale);
    let hint = catalog.hint(&def.id, app.locale).unwrap_or("");
    let cat_lbl = catalog.category_label(def.category, app.locale);
    let lead_card_id = def.initial.hands.first().and_then(|h| h.first()).copied();

    let identity = DossierIdentitySpec {
        portrait_card_id: lead_card_id,
        title: title.to_string(),
        status_badge: if cleared {
            tr4(
                app.locale,
                "[★ 已通关]",
                "[★ 已通關]",
                "[★ CLEARED]",
                "[★ クリア済]",
            )
            .to_string()
        } else {
            tr4(
                app.locale,
                "[未解谜]",
                "[未解謎]",
                "[UNSOLVED]",
                "[未クリア]",
            )
            .to_string()
        },
        status_color: if cleared { th.positive } else { th.warning },
        meta_line: format!(
            "Ch {} · {cat_lbl} · {}: {}",
            def.chapter,
            tr4(app.locale, "固定手牌", "固定手牌", "Hand", "固定手札"),
            def.initial.hands[0].len()
        ),
        difficulty_stars: Some(if def.chapter >= 12 {
            "★★★★☆"
        } else {
            "★★☆☆☆"
        }),
        style_tag: None,
        banter_quote: Some(if hint.is_empty() {
            tr4(
                app.locale,
                "用固定手牌完成落子并使己方总分高于对手。",
                "用固定手牌完成落子並使己方總分高於對手。",
                "Play your fixed hand and finish ahead on points.",
                "固定手札を駆使して相手より高い得点で勝利しよう。",
            )
            .to_string()
        } else {
            hint.to_string()
        }),
        alert_line: None,
        is_boss: false,
    };

    let grant = CareerCatalog::embedded().grant_for(CareerUnlockKind::Carnival, &def.id);
    let reward_card = grant
        .and_then(|g| g.reward_card_id.or_else(|| g.cards.first().copied()))
        .or(lead_card_id);
    let reward = if let Some(cid) = reward_card {
        let count_cards = grant.map(|g| g.cards.len()).unwrap_or(1);
        DossierRewardSpec::Card {
            section_title: tr4(
                app.locale,
                "首次通关战利品",
                "首次通關戰利品",
                "First-Clear Reward",
                "初回クリア報酬",
            )
            .to_string(),
            card_id: cid,
            extra_note: if grant.is_some() {
                match app.locale {
                    Locale::ZhCn => {
                        format!(
                            "嘉年华第 {} 章残局通关奖励（解锁 {count_cards} 张卡）",
                            def.chapter
                        )
                    }
                    Locale::ZhTw => {
                        format!(
                            "嘉年華第 {} 章殘局通關獎勵（解鎖 {count_cards} 張卡）",
                            def.chapter
                        )
                    }
                    Locale::En => format!(
                        "Card Carnival Ch {} clear reward ({count_cards} card(s))",
                        def.chapter
                    ),
                    Locale::Ja => format!(
                        "カーニバル第{}章クリア報酬（{}枚解放）",
                        def.chapter, count_cards
                    ),
                }
            } else {
                tr4(
                    app.locale,
                    "开局按 [H] 可调用 DFS 求解器提示下一步正解，[E] 导出 QBP1-",
                    "開局按 [H] 可呼叫 DFS 求解器提示下一步正解，[E] 匯出 QBP1-",
                    "Press [H] in-game for DFS solver hint, [E] to export QBP1-",
                    "対局中 [H] でDFS解析ヒント、[E] で QBP1- 書き出し",
                )
                .to_string()
            },
            obtained: cleared,
            status_label: if cleared {
                tr4(
                    app.locale,
                    "[已获得 ✓]",
                    "[已獲得 ✓]",
                    "[OBTAINED ✓]",
                    "[獲得済 ✓]",
                )
                .to_string()
            } else {
                tr4(
                    app.locale,
                    "[首次通关解锁 ★]",
                    "[首次通關解鎖 ★]",
                    "[FIRST-CLEAR UNLOCK ★]",
                    "[初クリアで解放 ★]",
                )
                .to_string()
            },
        }
    } else {
        DossierRewardSpec::Banner {
            section_title: tr4(
                app.locale,
                "残局通关记录",
                "殘局通關記錄",
                "Puzzle Mastery",
                "クリア状況",
            )
            .to_string(),
            headline: if cleared {
                tr4(
                    app.locale,
                    "★ 已解开本关残局",
                    "★ 已解開本關殘局",
                    "★ Puzzle Solved",
                    "★ クリア済",
                )
                .to_string()
            } else {
                tr4(
                    app.locale,
                    "● 待挑战残局",
                    "● 待挑戰殘局",
                    "● Ready to Solve",
                    "● 挑戦可能",
                )
                .to_string()
            },
            headline_color: if cleared { th.positive } else { th.accent },
            detail: tr4(
                app.locale,
                "局内 [H] DFS 求解提示 · [R] 秒重开",
                "局內 [H] DFS 求解提示 · [R] 秒重開",
                "[H] DFS Hint · [R] Instant Retry",
                "[H] 解析ヒント・[R] 即リトライ",
            )
            .to_string(),
            progress_ratio: None,
        }
    };

    let btns = [
        ButtonSpec::new(
            tr4(
                app.locale,
                "[Enter] 开始解谜",
                "[Enter] 開始解謎",
                "[Enter] Play Puzzle",
                "[Enter] 挑戦開始",
            ),
            th.accent,
        ),
        ButtonSpec::new(
            tr4(
                app.locale,
                "[I] 导入 QBP1-",
                "[I] 匯入 QBP1-",
                "[I] Import QBP1-",
                "[I] QBP1読込",
            ),
            th.accent_alt,
        ),
    ];

    let tile_count = def.initial.board.as_ref().map(|b| b.len()).unwrap_or(0);
    let fixed_hand = &def.initial.hands[0];

    let rects = render_dossier_panel(
        frame,
        app,
        area,
        tr4(
            app.locale,
            "残局情报与固定手牌",
            "殘局情報與固定手牌",
            "Puzzle Dossier & Fixed Hand",
            "パズル詳細・固定手札",
        ),
        &identity,
        tr4(
            app.locale,
            "可用固定手牌与棋盘简报",
            "可用固定手牌與棋盤簡報",
            "Fixed Hand & Opening Board",
            "固定手札・初期盤面",
        ),
        |frame, mid_area, th| {
            let mut lines = Vec::new();
            for (i, &id) in fixed_hand.iter().enumerate() {
                if let Some(card) = app.card_def(id) {
                    let cost_col = if card.placement == Placement::Replace {
                        th.replace_badge
                    } else {
                        th.p1
                    };
                    let name_col = if card.rarity == Rarity::Legendary {
                        th.accent
                    } else {
                        th.text
                    };
                    lines.push(Line::from(vec![
                        Span::styled(
                            format!("[{}] ", i + 1),
                            Style::default().fg(th.warning).bg(th.panel_bg),
                        ),
                        Span::styled(
                            format!("{:<2} ", cost_short(card)),
                            Style::default()
                                .fg(cost_col)
                                .bg(th.panel_bg)
                                .add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(
                            format!("P:{:<2} ", card.power),
                            Style::default().fg(th.p1).bg(th.panel_bg),
                        ),
                        Span::styled(
                            app.card_name(id),
                            Style::default().fg(name_col).bg(th.panel_bg),
                        ),
                    ]));
                }
            }
            lines.push(Line::from(Span::styled(
                format!(
                    "{}: {tile_count}  │  {}",
                    tr4(
                        app.locale,
                        "预设格子数",
                        "預設格子數",
                        "Preset tiles",
                        "初期マス数"
                    ),
                    tr4(
                        app.locale,
                        "局内 [H] DFS正解提示 · [E] 导出QBP1-",
                        "局內 [H] DFS正解提示 · [E] 匯出QBP1-",
                        "[H] DFS Hint · [E] Export QBP1-",
                        "[H] 解析ヒント · [E] QBP1出力"
                    )
                ),
                Style::default().fg(th.text_dim).bg(th.panel_bg),
            )));
            frame.render_widget(
                Paragraph::new(lines)
                    .style(Style::default().bg(th.panel_bg))
                    .wrap(Wrap { trim: true }),
                mid_area,
            );
        },
        &reward,
        None,
        &btns,
        app.carnival_select_btn_cursor.min(1),
        app.carnival_select_focus_bar,
        compact,
    );
    app.hit_map.carnival_btn_start = rects.first().copied();
    app.hit_map.carnival_btn_import = rects.get(1).copied();
}

fn render_carnival_play(frame: &mut Frame, app: &mut App, area: Rect) {
    let compact_v = area.height < 28;
    let compact_inspector = area.width < 116 || area.height < 34;
    let top_h: u16 = if compact_v { 1 } else { 3 };
    let hand_h: u16 = if area.height < 26 {
        4
    } else if area.height < 35 {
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

    let Some(play) = app.carnival_play.clone() else {
        render_status_bar(frame, app, root[2]);
        return;
    };

    let catalog = PuzzleCatalog::embedded();
    let title = if play.is_custom {
        play.def
            .english_title
            .as_deref()
            .unwrap_or(play.def.id.as_str())
    } else {
        catalog.title(&play.def.id, app.locale)
    };
    let snap = play.session.snapshot_with_catalog(app.catalog);
    let legal_count = play.session.moves_with_catalog(app.catalog).len();
    let game = play.session.game();
    let score = score_breakdown_with_catalog(game, app.catalog);
    let preview = play.current_move_preview(app.catalog);

    render_play_header(
        frame,
        app,
        root[0],
        title,
        &snap,
        legal_count,
        &score,
        compact_v,
    );

    let right_w: u16 = if area.width >= 152 {
        50
    } else if area.width >= 118 {
        40
    } else if area.width >= 96 {
        32
    } else {
        26
    };
    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(50), Constraint::Length(right_w)])
        .split(root[1]);

    let left = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(11), Constraint::Length(hand_h)])
        .split(body[0]);

    render_carnival_board(frame, app, left[0], &play, &score);
    render_carnival_hand(frame, app, left[1], &play, compact_v);
    render_carnival_inspector(
        frame,
        app,
        body[1],
        &play,
        catalog,
        &snap,
        legal_count,
        preview.as_ref(),
        compact_inspector,
    );

    if snap.phase != Phase::Playing {
        render_carnival_result_overlay(frame, app, body[0], title, &snap, &score);
    } else {
        app.hit_map.carnival_result_btns.clear();
    }

    render_status_bar(frame, app, root[2]);
}

#[allow(clippy::too_many_arguments)]
fn render_play_header(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    title: &str,
    snap: &qbt_core::PuzzleState,
    legal_count: usize,
    score: &qbt_core::ScoreBreakdown,
    compact: bool,
) {
    let th = app.theme.palette();
    let g = app.glyphs();
    let status_span = match snap.result.as_ref().map(|r| r.status) {
        None => {
            if snap.score.winner == Some(Player::P1) {
                Span::styled(
                    match app.locale {
                        Locale::ZhCn => format!("[★ 达标! 按{}结算]", g.pass()),
                        Locale::ZhTw => format!("[★ 達標! 按{}結算]", g.pass()),
                        Locale::En => format!("[★ WIN READY! {}]", g.pass()),
                        Locale::Ja => format!("[★ 目標達成! {}集計]", g.pass()),
                    },
                    Style::default()
                        .fg(th.positive)
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                Span::styled(
                    format!(
                        "[{} {legal_count}]",
                        tr4(app.locale, "可落子", "可落子", "Moves", "配置可")
                    ),
                    Style::default().fg(th.p1),
                )
            }
        }
        Some(PuzzleStatus::Passed) => Span::styled(
            tr4(
                app.locale,
                "[★ 通关成功!]",
                "[★ 通關成功!]",
                "[★ PASSED!]",
                "[★ クリア!]",
            ),
            Style::default()
                .fg(th.positive)
                .add_modifier(Modifier::BOLD),
        ),
        Some(PuzzleStatus::Failed) => Span::styled(
            tr4(
                app.locale,
                "[✕ 挑战失败]",
                "[✕ 挑戰失敗]",
                "[✕ FAILED]",
                "[✕ 失敗]",
            ),
            Style::default()
                .fg(th.negative)
                .add_modifier(Modifier::BOLD),
        ),
        Some(PuzzleStatus::Draw) => Span::styled(
            tr4(
                app.locale,
                "[= 平局未过关]",
                "[= 平局未過關]",
                "[= DRAW]",
                "[= 引き分け]",
            ),
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        ),
    };

    let line = Line::from(vec![
        Span::styled(
            format!(" ★ {} ", truncate_ellipsis(title, 26)),
            Style::default()
                .fg(th.border_focus)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("│ ", Style::default().fg(th.text_dim)),
        Span::styled(
            format!("P1 {:>2}", score.scores[0]),
            Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" vs ", Style::default().fg(th.text_dim)),
        Span::styled(
            format!("{:<2} OPP", score.scores[1]),
            Style::default().fg(th.p2).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ ", Style::default().fg(th.text_dim)),
        status_span,
    ]);

    if compact {
        frame.render_widget(Paragraph::new(line), area);
    } else {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(th.border))
            .style(Style::default().bg(th.panel_bg))
            .title(tr4(
                app.locale,
                " 卡牌嘉年华 · 残局演练 ",
                " 卡牌嘉年華 · 殘局演練 ",
                " Card Carnival · Puzzle Mode ",
                " カードカーニバル · パズル挑戦 ",
            ));
        frame.render_widget(Paragraph::new(line).block(block), area);
    }
}

fn render_carnival_board(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    play: &CarnivalPlayState,
    score: &qbt_core::ScoreBreakdown,
) {
    let th = app.theme.palette();
    let board_active = matches!(
        play.play_state,
        PlayInputState::PlaceCard | PlayInputState::InspectBoard
    );
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_type(if board_active {
            BorderType::Double
        } else {
            BorderType::Plain
        })
        .border_style(Style::default().fg(match play.play_state {
            PlayInputState::PlaceCard => th.accent,
            PlayInputState::InspectBoard => th.border_focus,
            PlayInputState::SelectCard => th.border,
        }))
        .style(Style::default().bg(th.panel_bg))
        .title(match (app.locale, play.play_state) {
            (Locale::ZhCn, PlayInputState::SelectCard) => {
                " 残局 3×5 棋盘 [选牌态 · Tab/I检视 · H提示 · R重开] "
            }
            (Locale::ZhCn, PlayInputState::PlaceCard) => {
                " ★ 残局 3×5 棋盘 [落子态 · Enter落牌 · Esc退回选牌] "
            }
            (Locale::ZhCn, PlayInputState::InspectBoard) => {
                " ★ 残局 3×5 棋盘 [检视棋盘 · Esc/Tab返回选牌] "
            }
            (Locale::ZhTw, PlayInputState::SelectCard) => {
                " 殘局 3×5 棋盤 [選牌態 · Tab/I檢視 · H提示 · R重開] "
            }
            (Locale::ZhTw, PlayInputState::PlaceCard) => {
                " ★ 殘局 3×5 棋盤 [落子態 · Enter落牌 · Esc退回選牌] "
            }
            (Locale::ZhTw, PlayInputState::InspectBoard) => {
                " ★ 殘局 3×5 棋盤 [檢視棋盤 · Esc/Tab返回選牌] "
            }
            (Locale::En, PlayInputState::SelectCard) => {
                " Puzzle 3x5 Board [SelectCard · Tab/I Inspect · H Hint · R Retry] "
            }
            (Locale::En, PlayInputState::PlaceCard) => {
                " ★ Puzzle 3x5 Board [PlaceCard · Enter Play · Esc Back] "
            }
            (Locale::En, PlayInputState::InspectBoard) => {
                " ★ Puzzle 3x5 Board [InspectBoard · Esc/Tab Return] "
            }
            (Locale::Ja, PlayInputState::SelectCard) => {
                " パズル 3×5 盤面 [カード選択 · Tab/I確認 · Hヒント · R再挑戦] "
            }
            (Locale::Ja, PlayInputState::PlaceCard) => {
                " ★ パズル 3×5 盤面 [配置中 · Enter配置 · Esc戻る] "
            }
            (Locale::Ja, PlayInputState::InspectBoard) => {
                " ★ パズル 3×5 盤面 [盤面確認 · Esc/Tab戻る] "
            }
        });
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
    let hint_coord = play.hint_move.map(|m| (m.row, m.col));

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

            let is_hint = hint_coord == Some((r, c));
            let is_cursor = board_active && play.board_row == r && play.board_col == c;
            let is_legal = play.is_legal_target(r, c, app.catalog);

            render_replay_board_cell(frame, app, game, cell_rect, r, c, is_hint, is_cursor);

            // Overlay subtle legal marker or bright ★ HINT tag inside top border
            if is_hint && cell_rect.width >= 8 {
                frame.buffer_mut().set_string(
                    cell_rect.x + 1,
                    cell_rect.y,
                    "★HINT",
                    Style::default()
                        .fg(th.select_fg)
                        .bg(th.select_bg)
                        .add_modifier(Modifier::BOLD),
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

fn render_carnival_hand(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    play: &CarnivalPlayState,
    compact: bool,
) {
    let th = app.theme.palette();
    let hand = &play.session.game().hands[0];
    let hand_active = play.play_state == PlayInputState::SelectCard;
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_type(if hand_active {
            BorderType::Double
        } else {
            BorderType::Plain
        })
        .border_style(Style::default().fg(if hand_active {
            th.border_focus
        } else {
            th.border
        }))
        .style(Style::default().bg(th.panel_bg))
        .title({
            let g = app.glyphs();
            format!(
                " {} ({}) [{} · {} {} · {}] ",
                tr4(app.locale, "固定手牌", "固定手牌", "Fixed Hand", "固定手札"),
                hand.len(),
                g.dir_lr(),
                g.confirm_or_slots(hand.len().max(1)),
                tr4(app.locale, "锁牌", "鎖牌", "Lock", "選択"),
                g.inspect()
            )
        });
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    app.hit_map.hand_slots.clear();
    if inner.width == 0 || inner.height == 0 || hand.is_empty() {
        return;
    }

    let n = hand.len();
    let gap: u16 = if inner.width >= (n as u16) * 14 { 1 } else { 0 };
    let card_w = (inner
        .width
        .saturating_sub(gap * (n.saturating_sub(1) as u16))
        / (n as u16))
        .clamp(8, 22);
    let total_w = card_w * (n as u16) + gap * (n.saturating_sub(1) as u16);
    let start_x = inner.x + inner.width.saturating_sub(total_w) / 2;

    let hint_card_id = play.hint_move.map(|m| m.card_id);
    let mut hint_tagged = false;

    for (idx, &card_id) in hand.iter().enumerate() {
        let Some(def) = app.card_def(card_id).cloned() else {
            continue;
        };
        let is_selected = play.selected_hand == Some(idx);
        let is_cursor = play.play_state == PlayInputState::SelectCard && play.hand_cursor == idx;
        let is_hint_card = !hint_tagged && hint_card_id == Some(card_id);
        if is_hint_card {
            hint_tagged = true;
        }

        let lift = u16::from(!compact && inner.height >= 5 && (is_selected || is_cursor));
        let card_h = inner
            .height
            .saturating_sub(if !compact && inner.height >= 5 && lift == 0 {
                1
            } else {
                0
            });
        let y = inner.y
            + if !compact && inner.height >= 5 && lift == 0 {
                1
            } else {
                0
            };
        let x = start_x + (idx as u16) * (card_w + gap);
        let rect = Rect::new(x, y, card_w, card_h);
        app.hit_map.hand_slots.push(rect);

        let border_color = if is_selected {
            th.border_focus
        } else if is_hint_card {
            th.positive
        } else if is_cursor {
            th.p1
        } else if def.rarity == Rarity::Legendary || def.placement == Placement::Replace {
            th.replace_badge
        } else {
            th.border
        };

        let title_tag = if is_hint_card {
            format!(" [{}]★ ", idx + 1)
        } else {
            format!(" [{}] ", idx + 1)
        };
        let card_bg = if is_selected || is_cursor {
            th.select_bg
        } else {
            th.card_matte
        };
        let card_block = Block::default()
            .borders(Borders::ALL)
            .border_type(if is_selected {
                BorderType::Double
            } else {
                BorderType::Rounded
            })
            .border_style(Style::default().fg(border_color))
            .style(Style::default().bg(card_bg))
            .title(title_tag);
        let c_in = card_block.inner(rect);
        frame.render_widget(card_block, rect);

        if c_in.height == 0 || c_in.width == 0 {
            continue;
        }
        frame.buffer_mut().set_string(
            c_in.x,
            c_in.y,
            truncate_ellipsis(&app.card_name(def.id), c_in.width as usize),
            Style::default()
                .fg(if is_selected || is_cursor {
                    th.select_fg
                } else {
                    th.text
                })
                .bg(card_bg)
                .add_modifier(Modifier::BOLD),
        );
        if c_in.height >= 2 {
            let cost = if def.placement == Placement::Replace {
                "⇄".to_string()
            } else {
                format!("R{}", def.cost)
            };
            let stat_col = if def.placement == Placement::Replace {
                th.replace_badge
            } else {
                th.p1
            };
            frame.buffer_mut().set_string(
                c_in.x,
                c_in.y + 1,
                truncate_width(&format!("{cost}  P:{}", def.power), c_in.width as usize),
                Style::default().fg(stat_col).bg(card_bg),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_carnival_inspector(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    play: &CarnivalPlayState,
    catalog: &PuzzleCatalog,
    snap: &qbt_core::PuzzleState,
    legal_count: usize,
    preview: Option<&MovePreview>,
    compact: bool,
) {
    let th = app.theme.palette();
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(th.border))
        .style(Style::default().bg(th.panel_bg))
        .title(tr(
            app.locale,
            " 残局提示与卡牌检视 ",
            " Puzzle Hint & Inspector ",
        ));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    if inner.height < 4 || inner.width < 16 {
        return;
    }

    let hint_box_h: u16 = if inner.height >= 22 { 8 } else { 5 };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(8), Constraint::Length(hint_box_h)])
        .split(inner);

    // Upper: inspected card sprite + 5x5 pattern + ability
    let inspected_id = play
        .selected_hand
        .and_then(|i| play.session.game().hands[0].get(i).copied())
        .or_else(|| {
            play.session.game().board[play.board_row][play.board_col]
                .card
                .as_ref()
                .map(|c| c.id)
        })
        .or_else(|| play.session.game().hands[0].first().copied());

    if let Some(card_id) = inspected_id
        && let Some(def) = app.card_def(card_id)
    {
        let art_h: u16 = if !compact && chunks[0].height >= 16 && chunks[0].width >= 38 {
            13
        } else if chunks[0].height >= 11 && chunks[0].width >= 26 {
            7
        } else {
            0
        };
        if art_h > 0 {
            let v = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(art_h), Constraint::Min(3)])
                .split(chunks[0]);
            let spr = app.sprites.resolve(def);
            if art_h >= 12 {
                let h = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([Constraint::Length(25), Constraint::Min(11)])
                    .split(v[0]);
                render_sprite_on_bg(
                    frame.buffer_mut(),
                    h[0],
                    &spr,
                    SpriteSize::Detail24,
                    app.graphics,
                    app.backdrop,
                    Some(th.card_matte),
                    &def.short_name,
                );
                render_pattern_5x5(frame, h[1], def, Player::P1, &th);
            } else {
                let h = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([Constraint::Length(14), Constraint::Min(11)])
                    .split(v[0]);
                render_sprite_on_bg(
                    frame.buffer_mut(),
                    h[0],
                    &spr,
                    SpriteSize::Mini12,
                    app.graphics,
                    app.backdrop,
                    Some(th.card_matte),
                    &def.short_name,
                );
                render_pattern_5x5(frame, h[1], def, Player::P1, &th);
            }
            let lines = vec![
                Line::from(vec![
                    Span::styled(
                        app.card_name(def.id),
                        Style::default()
                            .fg(th.border_focus)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!(" ({} P:{})", cost_label(def, app.locale), def.power),
                        Style::default().fg(th.p1),
                    ),
                ]),
                Line::from(Span::styled(
                    card_ability_inline(def, app.catalog, app.locale),
                    Style::default().fg(th.text_muted),
                )),
            ];
            frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), v[1]);
        } else {
            let lines = vec![
                Line::from(Span::styled(
                    format!(
                        "{} ({} P:{})",
                        app.card_name(def.id),
                        cost_short(def),
                        def.power
                    ),
                    Style::default()
                        .fg(th.border_focus)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    card_ability_inline(def, app.catalog, app.locale),
                    Style::default().fg(th.text_muted),
                )),
            ];
            frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), chunks[0]);
        }
    }

    // Lower: Puzzle hint + solver suggestion + MovePreview + QBP1- export code
    let h_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(th.border_subtle))
        .title(tr(
            app.locale,
            " 求解器提示 [H] / 导出 [E] ",
            " Solver Hint [H] / QBP1 [E] ",
        ));
    let h_in = h_block.inner(chunks[1]);
    frame.render_widget(h_block, chunks[1]);
    if h_in.height == 0 || h_in.width == 0 {
        return;
    }

    let mut lines = Vec::new();
    if let Some(ref hint_msg) = play.hint_text {
        lines.push(Line::from(Span::styled(
            format!("★ {hint_msg}"),
            Style::default()
                .fg(th.border_focus)
                .add_modifier(Modifier::BOLD),
        )));
    } else {
        let base_hint = if play.is_custom {
            tr(
                app.locale,
                "自定义残局：按 [H] 调用求解器计算正解",
                "Custom puzzle: press [H] to compute DFS hint",
            )
        } else {
            catalog.hint(&play.def.id, app.locale).unwrap_or("")
        };
        lines.push(Line::from(Span::styled(
            base_hint.to_string(),
            Style::default().fg(th.text_muted),
        )));
    }

    if let Some(p) = preview {
        lines.push(Line::from(Span::styled(
            format!(
                "{}: P1 {} vs {} ({:+})",
                tr(app.locale, "落子预演", "Preview"),
                p.scores_after[0],
                p.scores_after[1],
                p.scores_after[0] - p.scores_before[0]
            ),
            Style::default().fg(th.positive),
        )));
    } else if legal_count == 0 && snap.phase == Phase::Playing {
        lines.push(Line::from(Span::styled(
            tr(
                app.locale,
                "已无可落牌位置：按 [P] 结算或 [R] 重开",
                "No legal moves: press [P] to finish or [R] to retry",
            ),
            Style::default().fg(th.accent),
        )));
    }

    if let Some(ref code) = play.last_export_code {
        lines.push(Line::from(Span::styled(
            format!(
                "QBP1: {}",
                truncate_ellipsis(code, h_in.width.saturating_sub(6) as usize)
            ),
            Style::default().fg(th.p1),
        )));
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), h_in);
}

fn render_carnival_result_overlay(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    title: &str,
    snap: &qbt_core::PuzzleState,
    score: &qbt_core::ScoreBreakdown,
) {
    let th = app.theme.palette();
    let has_unlocks = app
        .last_carnival_rewards
        .as_ref()
        .is_some_and(|r| !r.newly_unlocked.is_empty());
    let w = area.width.min(64).max(38.min(area.width));
    let h = area
        .height
        .min(if has_unlocks { 12 } else { 10 })
        .max(8.min(area.height));
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    let modal = Rect::new(x, y, w, h);

    frame.render_widget(Clear, modal);
    let (headline, color) = match snap.result.as_ref().map(|r| r.status) {
        Some(PuzzleStatus::Passed) => (
            tr(app.locale, " ★ 残局通关成功！ ", " ★ PUZZLE CLEARED! "),
            th.positive,
        ),
        Some(PuzzleStatus::Failed) => (
            tr(
                app.locale,
                " ✕ 分数未超对手，再试一次 ",
                " ✕ PUZZLE FAILED ",
            ),
            th.negative,
        ),
        Some(PuzzleStatus::Draw) => (
            tr(
                app.locale,
                " = 平局（需总分高于对手） ",
                " = DRAW (MUST LEAD) ",
            ),
            th.accent,
        ),
        None => ("", th.text),
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(color))
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .title(headline);
    let inner = block.inner(modal);
    frame.render_widget(block, modal);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(3),
            Constraint::Length(if inner.height >= 6 { 3 } else { 1 }),
        ])
        .split(inner);

    let mut lines = vec![
        Line::from(Span::styled(
            truncate_ellipsis(title, sections[0].width as usize),
            Style::default()
                .fg(th.border_focus)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            format!(
                "P1 {}  vs  {} OPP   (L1 {}/{}, L2 {}/{}, L3 {}/{})",
                score.scores[0],
                score.scores[1],
                score.rows[0][0],
                score.rows[0][1],
                score.rows[1][0],
                score.rows[1][1],
                score.rows[2][0],
                score.rows[2][1],
            ),
            Style::default().fg(th.text),
        )),
    ];
    if let Some(ref rw) = app.last_carnival_rewards
        && !rw.newly_unlocked.is_empty()
    {
        let names: Vec<String> = rw
            .newly_unlocked
            .iter()
            .take(3)
            .map(|d| {
                format!(
                    "#{:03} {} ×{}",
                    d.card_id,
                    app.card_name(d.card_id),
                    d.after_copies
                )
            })
            .collect();
        let txt = format!(
            "{}{}",
            tr(app.locale, "★ 获得新卡：", "★ Unlocked: "),
            names.join(" · ")
        );
        lines.push(Line::from(Span::styled(
            truncate_ellipsis(&txt, sections[0].width as usize),
            Style::default()
                .fg(th.positive)
                .add_modifier(Modifier::BOLD),
        )));
    }
    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        sections[0],
    );

    let result_btns = [
        ButtonSpec::new(
            tr4(
                app.locale,
                "[R] 重开",
                "[R] 重開",
                "[R] Retry",
                "[R] 再挑戦",
            ),
            th.accent,
        ),
        ButtonSpec::new(
            tr4(
                app.locale,
                "[N] 下一关",
                "[N] 下一關",
                "[N] Next",
                "[N] 次へ",
            ),
            th.positive,
        ),
        ButtonSpec::new(
            tr4(app.locale, "[E] QBP1", "[E] QBP1", "[E] QBP1", "[E] QBP1"),
            th.accent_alt,
        ),
        ButtonSpec::new(
            tr4(
                app.locale,
                "[Esc] 目录",
                "[Esc] 目錄",
                "[Esc] List",
                "[Esc] 一覧",
            ),
            th.text,
        ),
    ];
    let result_cursor = app
        .carnival_play
        .as_ref()
        .map(|p| p.result_cursor)
        .unwrap_or(0);
    let g = app.glyphs();
    let rects = render_button_bar(
        frame,
        sections[1],
        &result_btns,
        result_cursor,
        true,
        ButtonOrientation::Horizontal,
        1,
        &th,
        &g,
    );
    app.hit_map.carnival_result_btns = rects;
}

fn render_qbp1_import_modal(frame: &mut Frame, app: &App, area: Rect) {
    let th = app.theme.palette();
    let g = app.glyphs();
    let w = area.width.min(64).max(38.min(area.width));
    let h = area.height.min(8).max(6.min(area.height));
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    let modal = Rect::new(x, y, w, h);

    frame.render_widget(Clear, modal);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(th.border_focus))
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .title(tr4(
            app.locale,
            " 导入 QBP1- 残局分享码 ",
            " 匯入 QBP1- 殘局分享碼 ",
            " Import QBP1- Puzzle Code ",
            " QBP1- パズルコード読込 ",
        ));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);

    let import_hint = match app.locale {
        Locale::ZhCn => format!("{} 解码并开始挑战   {} 取消", g.confirm(), g.cancel()),
        Locale::ZhTw => format!("{} 解碼並開始挑戰   {} 取消", g.confirm(), g.cancel()),
        Locale::En => format!("{} Decode & Play   {} Cancel", g.confirm(), g.cancel()),
        Locale::Ja => format!("{} 読込して挑戦   {} キャンセル", g.confirm(), g.cancel()),
    };
    let lines = vec![
        Line::from(Span::styled(
            tr4(
                app.locale,
                "粘贴或输入 QBP1- 开头的残局码：",
                "貼上或輸入 QBP1- 開頭的殘局碼：",
                "Paste or type a QBP1- puzzle share code:",
                "QBP1- で始まるパズルコードを入力：",
            ),
            Style::default().fg(th.text_muted),
        )),
        Line::from(Span::styled(
            format!("> {}_", app.carnival_import_buf),
            Style::default()
                .fg(th.border_focus)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(import_hint, Style::default().fg(th.text_dim))),
    ];
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
}
