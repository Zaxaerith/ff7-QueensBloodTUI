// SPDX-License-Identifier: GPL-3.0-only
//! Interactive Puzzle Workshop screen (`workshop.rs`) powered by W13-A1 `qbt_core::workshop`:
//! - Strictly uniform 3x5 editable board (`compute_board_geometry`, Contract 4 Red Line 1)
//! - Direct tile editing: owner (P1/P2/empty), pawn rank 1..=3, placed cards, terrain `tile_bonus`,
//!   card `permanent_delta`, and `no_turn_draw` rule toggle
//! - Reusable 166-card Card Picker modal with sprite, 5x5 range pattern & ability preview for
//!   placing board cards and configuring both P1 & P2 fixed hands
//! - Live validation readiness (`DraftIncomplete` / `PlayablePositionOnly` / `PlayablePuzzle` /
//!   `ShareablePuzzle`), DFS solvability check (`WorkshopSolveReport`), non-destructive 1-key Test
//!   Play, 40-step Undo, 8 local draft save/load slots, `QBP1-` import/export, and cloning any of
//!   the 22 official Card Carnival stages without modifying official data.

use crate::app::{App, CodexFilter};
use crate::renderer::halfblock::{SpriteSize, render_sprite_on_bg};
use crate::storage::WORKSHOP_DRAFT_SLOTS;
use crate::theme::ThemePalette;
use crate::ui::render_status_bar;
use crate::widgets::{
    board::{compute_board_geometry, render_replay_board_cell, render_replay_lane_score},
    card_ability_inline, cost_label, cost_short, draw_centered_text,
    pattern5x5::render_pattern_5x5,
    tr4, truncate_ellipsis,
};
use qbt_core::{
    COLS, CardCatalog, CardId, Locale, Player, PuzzleCatalog, ROWS, Rarity, WorkshopDraft,
    WorkshopReadiness, WorkshopSolveReport, WorkshopSolveStatus, WorkshopValidationReport,
    localized_card_name, localized_rarity, score_breakdown_with_catalog,
};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
};

pub const MAX_WORKSHOP_UNDO: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkshopPickerTarget {
    BoardCell,
    Hand(Player),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkshopModal {
    None,
    CardPicker {
        target: WorkshopPickerTarget,
        filter: CodexFilter,
        search: String,
        search_typing: bool,
        cursor: usize,
    },
    OfficialClone {
        cursor: usize,
    },
    ImportQbp1 {
        buf: String,
    },
    RenameTitle {
        buf: String,
    },
    SlotManager {
        cursor: usize,
    },
}

#[derive(Debug, Clone)]
pub struct WorkshopState {
    pub draft: WorkshopDraft,
    pub slot: usize,
    pub row: usize,
    pub col: usize,
    pub edit_owner: Player,
    pub hand_cursor: usize,
    pub undo_stack: Vec<WorkshopDraft>,
    pub last_solve: Option<WorkshopSolveReport>,
    pub last_export_code: Option<String>,
    pub modal: WorkshopModal,
}

impl Default for WorkshopState {
    fn default() -> Self {
        Self {
            draft: WorkshopDraft::with_standard_opening("Workshop Puzzle"),
            slot: 0,
            row: 1,
            col: 0,
            edit_owner: Player::P1,
            hand_cursor: 0,
            undo_stack: Vec::new(),
            last_solve: None,
            last_export_code: None,
            modal: WorkshopModal::None,
        }
    }
}

impl WorkshopState {
    pub fn push_undo(&mut self) {
        if self.undo_stack.len() >= MAX_WORKSHOP_UNDO {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.draft.clone());
        self.last_solve = None;
        self.last_export_code = None;
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            self.draft = prev;
            self.last_solve = None;
            self.last_export_code = None;
            self.clamp_hand_cursor();
            true
        } else {
            false
        }
    }

    pub fn clamp_hand_cursor(&mut self) {
        let len = self.draft.hand(self.edit_owner).len();
        if len == 0 {
            self.hand_cursor = 0;
        } else if self.hand_cursor >= len {
            self.hand_cursor = len - 1;
        }
    }

    pub fn is_text_input_modal(&self) -> bool {
        matches!(
            self.modal,
            WorkshopModal::ImportQbp1 { .. }
                | WorkshopModal::RenameTitle { .. }
                | WorkshopModal::CardPicker {
                    search_typing: true,
                    ..
                }
        )
    }
}

pub fn workshop_filtered_cards(
    catalog: &CardCatalog,
    filter: CodexFilter,
    search: &str,
    locale: Locale,
) -> Vec<CardId> {
    let q = search.trim().to_ascii_lowercase();
    let mut ids: Vec<CardId> = catalog
        .all_cards()
        .filter(|c| filter.matches(c))
        .filter(|c| {
            if q.is_empty() {
                return true;
            }
            let id_str = c.id.to_string();
            let loc_name = localized_card_name(catalog, c.id, locale).to_ascii_lowercase();
            let en_name = c.name.to_ascii_lowercase();
            id_str.contains(&q) || loc_name.contains(&q) || en_name.contains(&q)
        })
        .map(|c| c.id)
        .collect();
    ids.sort_unstable();
    ids
}

fn readiness_badge(
    r: WorkshopReadiness,
    locale: Locale,
    th: &ThemePalette,
) -> (&'static str, Color) {
    match (locale, r) {
        (Locale::ZhCn, WorkshopReadiness::ShareablePuzzle) => ("可玩+可分享QBP1", th.positive),
        (Locale::ZhCn, WorkshopReadiness::PlayablePuzzle) => ("可玩/可求解", th.p1),
        (Locale::ZhCn, WorkshopReadiness::PlayablePositionOnly) => ("仅局面草稿", th.warning),
        (Locale::ZhCn, WorkshopReadiness::DraftIncomplete) => ("未完成草稿", th.negative),
        (Locale::ZhTw, WorkshopReadiness::ShareablePuzzle) => ("可玩+可分享QBP1", th.positive),
        (Locale::ZhTw, WorkshopReadiness::PlayablePuzzle) => ("可玩/可求解", th.p1),
        (Locale::ZhTw, WorkshopReadiness::PlayablePositionOnly) => ("僅局面草稿", th.warning),
        (Locale::ZhTw, WorkshopReadiness::DraftIncomplete) => ("未完成草稿", th.negative),
        (Locale::En, WorkshopReadiness::ShareablePuzzle) => ("SHAREABLE QBP1", th.positive),
        (Locale::En, WorkshopReadiness::PlayablePuzzle) => ("PLAYABLE/SOLVE", th.p1),
        (Locale::En, WorkshopReadiness::PlayablePositionOnly) => ("POSITION DRAFT", th.warning),
        (Locale::En, WorkshopReadiness::DraftIncomplete) => ("INCOMPLETE", th.negative),
        (Locale::Ja, WorkshopReadiness::ShareablePuzzle) => ("共有可 QBP1", th.positive),
        (Locale::Ja, WorkshopReadiness::PlayablePuzzle) => ("試遊・解析可", th.p1),
        (Locale::Ja, WorkshopReadiness::PlayablePositionOnly) => ("局面下書き", th.warning),
        (Locale::Ja, WorkshopReadiness::DraftIncomplete) => ("未完成下書き", th.negative),
    }
}

pub fn render_workshop(frame: &mut Frame, app: &mut App, area: Rect) {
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

    app.hit_map.workshop_btn_solve = None;
    app.hit_map.workshop_btn_test = None;
    app.hit_map.workshop_btn_export = None;
    app.hit_map.workshop_btn_import = None;
    app.hit_map.workshop_btn_clone = None;
    app.hit_map.workshop_btn_save = None;

    let report = app.workshop.draft.validate_with_catalog(app.catalog);
    let preview_game = app
        .workshop
        .draft
        .preview_game_with_catalog(app.catalog)
        .ok();

    render_workshop_header(frame, app, root[0], &report, compact);

    let right_w: u16 = if area.width >= 152 {
        48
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

    let hand_dock_h: u16 = if compact { 4 } else { 6 };
    let left = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(11), Constraint::Length(hand_dock_h)])
        .split(body[0]);

    render_workshop_board(frame, app, left[0], preview_game.as_ref());
    render_workshop_hands_dock(frame, app, left[1], compact);
    render_workshop_sidebar(frame, app, body[1], &report, preview_game.as_ref(), compact);

    let modal_clone = app.workshop.modal.clone();
    match modal_clone {
        WorkshopModal::None => {}
        WorkshopModal::CardPicker {
            target,
            filter,
            search,
            search_typing,
            cursor,
        } => {
            render_card_picker_modal(
                frame,
                app,
                area,
                target,
                filter,
                &search,
                search_typing,
                cursor,
            );
        }
        WorkshopModal::OfficialClone { cursor } => {
            render_official_clone_modal(frame, app, area, cursor);
        }
        WorkshopModal::ImportQbp1 { buf } => {
            render_text_input_modal(
                frame,
                app,
                area,
                tr4(
                    app.locale,
                    " 导入 QBP1- 残局分享码 ",
                    " 匯入 QBP1- 殘局分享碼 ",
                    " Import QBP1- Share Code ",
                    " QBP1- コード読込 ",
                ),
                tr4(
                    app.locale,
                    "输入或粘贴 QBP1-... 分享码后按 [Enter] 导入为独立编辑草稿（[Esc] 取消）",
                    "輸入或貼上 QBP1-... 分享碼後按 [Enter] 匯入為獨立編輯草稿（[Esc] 取消）",
                    "Paste or type a QBP1-... share code and press [Enter] ([Esc] cancel)",
                    "QBP1-... コードを入力し [Enter] で読込（[Esc] 取消）",
                ),
                &buf,
            );
        }
        WorkshopModal::RenameTitle { buf } => {
            render_text_input_modal(
                frame,
                app,
                area,
                tr4(
                    app.locale,
                    " 修改残局标题 ",
                    " 修改殘局標題 ",
                    " Rename Puzzle Draft ",
                    " パズル名を変更 ",
                ),
                tr4(
                    app.locale,
                    "输入新标题（QBP1- 分享建议 ≤28 字符），按 [Enter] 保存（[Esc] 取消）",
                    "輸入新標題（QBP1- 分享建議 ≤28 字元），按 [Enter] 儲存（[Esc] 取消）",
                    "Type new draft title (<=28 chars for QBP1-), press [Enter] ([Esc] cancel)",
                    "新しいタイトルを入力し [Enter] で確定（[Esc] 取消）",
                ),
                &buf,
            );
        }
        WorkshopModal::SlotManager { cursor } => {
            render_slot_manager_modal(frame, app, area, cursor);
        }
    }

    render_status_bar(frame, app, root[2]);
}

fn render_workshop_header(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    report: &WorkshopValidationReport,
    compact: bool,
) {
    let th = app.theme.palette();
    let (badge, badge_color) = readiness_badge(report.readiness, app.locale, &th);
    let side_txt = if app.workshop.edit_owner == Player::P1 {
        "P1"
    } else {
        "P2"
    };
    let side_color = if app.workshop.edit_owner == Player::P1 {
        th.p1
    } else {
        th.p2
    };
    let nodraw_tag = if app.workshop.draft.no_turn_draw {
        "NoDraw:ON"
    } else {
        "NoDraw:OFF"
    };
    let title_shown = truncate_ellipsis(&app.workshop.draft.title, 20);

    let line = Line::from(vec![
        Span::styled(
            tr4(
                app.locale,
                " 残局工坊 ",
                " 殘局工坊 ",
                " WORKSHOP ",
                " 詰将棋工房 ",
            ),
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("「{title_shown}」"),
            Style::default().fg(th.text).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" [S{}/{}] ", app.workshop.slot + 1, WORKSHOP_DRAFT_SLOTS),
            Style::default().fg(th.text_dim),
        ),
        Span::styled(
            format!("[{badge}]"),
            Style::default()
                .fg(badge_color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ ", Style::default().fg(th.text_dim)),
        Span::styled(
            format!("[F:{side_txt}]"),
            Style::default().fg(side_color).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" [D:{nodraw_tag}]"),
            Style::default().fg(th.text_muted),
        ),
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
                " 可视化残局工坊 · [1-3]棋子 [P]放卡 [A]手牌 [+/-]地形 [V]DFS求解 [T]试玩 [E/I]QBP1 [O]克隆官关 ",
                " 視覺化殘局工坊 · [1-3]棋子 [P]放卡 [A]手牌 [+/-]地形 [V]DFS求解 [T]試玩 [E/I]QBP1 [O]克隆官關 ",
                " Puzzle Workshop · [1-3]Pawn [P]Card [A]Hand [+/-]Bonus [V]Solve [T]Test [E/I]QBP1 [O]Clone ",
                " パズル工房 · [1-3]陣地 [P]配置 [A]手札 [+/-]地形 [V]解析 [T]試遊 [E/I]QBP1 [O]公式複製 ",
            ));
        frame.render_widget(Paragraph::new(line).block(block), area);
    }
}

fn render_workshop_board(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    preview_game: Option<&qbt_core::Game>,
) {
    let th = app.theme.palette();
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(th.border_focus))
        .style(Style::default().bg(th.panel_bg))
        .title(tr4(
            app.locale,
            " 3×5 残局编辑盘面（方向键/点击选格 · 1-3棋子 · P置卡 · +/-地形 · 0清空） ",
            " 3×5 殘局編輯盤面（方向鍵/點擊選格 · 1-3棋子 · P置卡 · +/-地形 · 0清空） ",
            " 3x5 Workshop Board (Arrows/Click · 1-3 Pawn · P Card · +/- Bonus · 0 Clear) ",
            " 3×5 盤面エディタ（矢印/クリック · 1-3陣地 · P配置 · +/-地形 · 0消去） ",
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

    let score = preview_game.map(|g| score_breakdown_with_catalog(g, app.catalog));
    let cursor = (app.workshop.row, app.workshop.col);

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

        let lane_rows = score.as_ref().map(|s| s.rows[r]).unwrap_or([0, 0]);
        let lane_bonuses = score.as_ref().map(|s| s.bonuses[r]).unwrap_or([0, 0]);
        render_replay_lane_score(
            frame,
            col_chunks[0],
            r,
            Player::P1,
            lane_rows,
            lane_bonuses,
            &th,
        );
        render_replay_lane_score(
            frame,
            col_chunks[COLS + 1],
            r,
            Player::P2,
            lane_rows,
            lane_bonuses,
            &th,
        );

        for c in 0..COLS {
            let cell_rect = col_chunks[c + 1];
            app.hit_map.board_cells[r][c] = cell_rect;
            let is_cursor = cursor == (r, c);
            if let Some(game) = preview_game {
                render_replay_board_cell(frame, app, game, cell_rect, r, c, false, is_cursor);
            } else {
                render_raw_draft_cell(frame, app, cell_rect, r, c, is_cursor);
            }
        }
    }
}

fn render_raw_draft_cell(
    frame: &mut Frame,
    app: &App,
    rect: Rect,
    r: usize,
    c: usize,
    is_cursor: bool,
) {
    let th = app.theme.palette();
    let tile = &app.workshop.draft.board[r][c];
    let border_color = if is_cursor {
        th.border_focus
    } else if tile.owner == Some(Player::P1) {
        th.p1
    } else if tile.owner == Some(Player::P2) {
        th.p2
    } else {
        th.border
    };
    let bonus_tag = if tile.tile_bonus != 0 {
        format!(" {:+}", tile.tile_bonus)
    } else {
        String::new()
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(if is_cursor {
            BorderType::Double
        } else {
            BorderType::Plain
        })
        .border_style(Style::default().fg(border_color))
        .title(format!("R{}C{}{bonus_tag}", r + 1, c + 1));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    let body = if let Some(cid) = tile.card_id {
        truncate_ellipsis(&app.card_name(cid), inner.width as usize)
    } else if tile.pawns > 0 {
        "●".repeat(usize::from(tile.pawns))
    } else {
        "·".into()
    };
    draw_centered_text(
        frame.buffer_mut(),
        inner,
        inner.y + inner.height / 2,
        &body,
        Style::default().fg(th.text),
    );
}

fn render_workshop_hands_dock(frame: &mut Frame, app: &App, area: Rect, compact: bool) {
    let th = app.theme.palette();
    let active_p = app.workshop.edit_owner;
    let p1_len = app.workshop.draft.hands[0].len();
    let p2_len = app.workshop.draft.hands[1].len();
    let title = format!(
        " {} │ P1:{}  P2:{}  ([F/Tab]切阵营 [A]加手牌 [Del]删末张) ",
        tr4(
            app.locale,
            "双方固定手牌",
            "雙方固定手牌",
            "Fixed Hands",
            "両陣営固定手札"
        ),
        p1_len,
        p2_len
    );
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(th.border))
        .style(Style::default().bg(th.panel_bg))
        .title(truncate_ellipsis(&title, area.width as usize));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height == 0 || inner.width == 0 {
        return;
    }

    let fmt_hand = |player: Player| -> Line<'static> {
        let is_active = player == active_p;
        let hand = app.workshop.draft.hand(player);
        let prefix = if player == Player::P1 { "P1" } else { "P2" };
        let color = if player == Player::P1 { th.p1 } else { th.p2 };
        let mut spans = vec![Span::styled(
            format!(
                "{}{prefix}({}): ",
                if is_active { "> " } else { "  " },
                hand.len()
            ),
            Style::default().fg(color).add_modifier(if is_active {
                Modifier::BOLD
            } else {
                Modifier::empty()
            }),
        )];
        if hand.is_empty() {
            spans.push(Span::styled(
                tr4(app.locale, "(空)", "(空)", "(empty)", "(空)"),
                Style::default().fg(th.text_dim),
            ));
        } else {
            let items: Vec<String> = hand
                .iter()
                .enumerate()
                .map(|(i, &cid)| {
                    let badge = app
                        .card_def(cid)
                        .map(cost_short)
                        .unwrap_or_else(|| "R?".into());
                    format!("[{}:{badge}]{}", i + 1, app.card_name(cid))
                })
                .collect();
            spans.push(Span::styled(
                truncate_ellipsis(&items.join(" "), inner.width.saturating_sub(9) as usize),
                Style::default().fg(if is_active { th.text } else { th.text_muted }),
            ));
        }
        Line::from(spans)
    };

    let mut lines = vec![fmt_hand(Player::P1), fmt_hand(Player::P2)];
    if !compact && inner.height >= 3 {
        lines.push(Line::from(Span::styled(
            tr4(
                app.locale,
                "提示：单人残局求解/QBP1 分享需 P1 含 1~7 张牌且 P2 手牌为空；可随时用 [Z] 撤销。",
                "提示：單人殘局求解/QBP1 分享需 P1 含 1~7 張牌且 P2 手牌為空；可隨時用 [Z] 復原。",
                "Tip: Solo puzzle solve/QBP1 needs 1..7 P1 cards & empty P2 hand. Press [Z] to undo.",
                "ヒント：ソロ解析/QBP1はP1手札1〜7枚・P2空が必要。[Z]で直前の編集を元に戻せます。",
            ),
            Style::default().fg(th.text_dim),
        )));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_workshop_sidebar(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    report: &WorkshopValidationReport,
    preview_game: Option<&qbt_core::Game>,
    compact: bool,
) {
    let th = app.theme.palette();
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(th.border))
        .style(Style::default().bg(th.panel_bg))
        .title(tr4(
            app.locale,
            " 格位检视 · 校验与求解 ",
            " 格位檢視 · 校驗與求解 ",
            " Inspector · Validate & Solve ",
            " 詳細・検証・DFS解析 ",
        ));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);
    if inner.width < 12 || inner.height < 8 {
        return;
    }

    let cell_h: u16 = if !compact && inner.height >= 26 {
        10
    } else {
        5
    };
    let action_h: u16 = if compact { 3 } else { 4 };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(cell_h),
            Constraint::Min(5),
            Constraint::Length(action_h),
        ])
        .split(inner);

    // 1. Selected Cell Inspector
    let r = app.workshop.row;
    let c = app.workshop.col;
    let cell = &app.workshop.draft.board[r][c];
    let live_power = preview_game
        .and_then(|g| g.board[r][c].card.as_ref())
        .map(|card| card.power);

    let mut cell_lines = vec![Line::from(vec![
        Span::styled(
            format!("(R{},C{}) ", r + 1, c + 1),
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            match cell.owner {
                Some(Player::P1) => "P1",
                Some(Player::P2) => "P2",
                None => tr4(app.locale, "中立", "中立", "Neutral", "中立"),
            },
            Style::default().fg(match cell.owner {
                Some(Player::P1) => th.p1,
                Some(Player::P2) => th.p2,
                None => th.text_dim,
            }),
        ),
        Span::styled(
            format!(
                " · {}:{:+} · Undo:{}",
                tr4(app.locale, "地形", "地形", "Bonus", "地形"),
                cell.tile_bonus,
                app.workshop.undo_stack.len()
            ),
            Style::default().fg(th.text_muted),
        ),
    ])];

    if let Some(cid) = cell.card_id
        && let Some(def) = app.card_def(cid)
    {
        let pwr_txt = match live_power {
            Some(lp) => format!(
                "P:{lp} (base {}, delta {:+})",
                def.power, cell.permanent_delta
            ),
            None => format!("base {}, delta {:+}", def.power, cell.permanent_delta),
        };
        cell_lines.push(Line::from(Span::styled(
            format!(
                "#{cid:03} {} [{}]",
                app.card_name(cid),
                cost_label(def, app.locale)
            ),
            Style::default().fg(th.text).add_modifier(Modifier::BOLD),
        )));
        cell_lines.push(Line::from(Span::styled(
            pwr_txt,
            Style::default().fg(th.warning),
        )));
        cell_lines.push(Line::from(Span::styled(
            truncate_ellipsis(
                &card_ability_inline(def, app.catalog, app.locale),
                chunks[0].width as usize * 2,
            ),
            Style::default().fg(th.accent_alt),
        )));

        if cell_h >= 10 && chunks[0].width >= 30 {
            let split = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Length(14), Constraint::Min(14)])
                .split(chunks[0]);
            let spr = app.sprites.resolve(def);
            render_sprite_on_bg(
                frame.buffer_mut(),
                split[0],
                &spr,
                SpriteSize::Mini12,
                app.graphics,
                app.backdrop,
                Some(th.card_matte),
                &def.short_name,
            );
            frame.render_widget(
                Paragraph::new(cell_lines).wrap(Wrap { trim: true }),
                split[1],
            );
        } else {
            frame.render_widget(
                Paragraph::new(cell_lines).wrap(Wrap { trim: true }),
                chunks[0],
            );
        }
    } else {
        cell_lines.push(Line::from(Span::styled(
            if cell.pawns > 0 {
                format!(
                    "{}: {} ({})",
                    tr4(
                        app.locale,
                        "棋子等级",
                        "棋子等級",
                        "Pawn Rank",
                        "陣地ランク"
                    ),
                    cell.pawns,
                    "●".repeat(usize::from(cell.pawns))
                )
            } else {
                tr4(
                    app.locale,
                    "空格 — 按 [1/2/3] 设棋子或 [P] 放置卡牌",
                    "空格 — 按 [1/2/3] 設棋子或 [P] 放置卡牌",
                    "Empty — [1/2/3] set pawns or [P] place card",
                    "空マス — [1/2/3] 陣地 または [P] カード配置",
                )
                .into()
            },
            Style::default().fg(th.text),
        )));
        cell_lines.push(Line::from(Span::styled(
            tr4(
                app.locale,
                "[+/-] 地形加成  [[/]] 卡牌战力  [0/Bksp] 清格  [C] 清盘",
                "[+/-] 地形加成  [[/]] 卡牌戰力  [0/Bksp] 清格  [C] 清盤",
                "[+/-] Tile Bonus  [[/]] Card Delta  [0] Clear  [C] Wipe",
                "[+/-] 地形補正  [[/]] 戦力補正  [0] マス消去  [C] 全消去",
            ),
            Style::default().fg(th.text_dim),
        )));
        frame.render_widget(
            Paragraph::new(cell_lines).wrap(Wrap { trim: true }),
            chunks[0],
        );
    }

    // 2. Live Validation + DFS Solver Result + QBP1 Export Code
    let val_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(th.border))
        .title(tr4(
            app.locale,
            " 合法性与 DFS 求解 ",
            " 合法性與 DFS 求解 ",
            " Validation & DFS Solver ",
            " 検証 & DFS解析 ",
        ));
    let v_in = val_block.inner(chunks[1]);
    frame.render_widget(val_block, chunks[1]);

    if v_in.height > 0 && v_in.width > 0 {
        let mut lines = Vec::new();
        let scores_str = report
            .initial_scores
            .map(|[a, b]| format!("P1 {a} vs {b} P2"))
            .unwrap_or_else(|| "--".into());
        lines.push(Line::from(Span::styled(
            format!(
                "{}: {scores_str} · {}: {}",
                tr4(app.locale, "初盘分", "初盤分", "Score", "初期点"),
                tr4(app.locale, "合法手", "合法手", "Moves", "合法手"),
                report.p1_legal_move_count
            ),
            Style::default().fg(th.text),
        )));

        if let Some(ref solve) = app.workshop.last_solve {
            let (s_txt, s_col) = match solve.status {
                WorkshopSolveStatus::Solved => (
                    match app.locale {
                        Locale::ZhCn => format!(
                            "★ 可解！共 {} 步 (探索 {} 态)",
                            solve.winning_moves.as_ref().map_or(0, Vec::len),
                            solve.explored_states
                        ),
                        Locale::ZhTw => format!(
                            "★ 可解！共 {} 步 (探索 {} 態)",
                            solve.winning_moves.as_ref().map_or(0, Vec::len),
                            solve.explored_states
                        ),
                        Locale::En => format!(
                            "★ SOLVED in {} step(s) ({} states)",
                            solve.winning_moves.as_ref().map_or(0, Vec::len),
                            solve.explored_states
                        ),
                        Locale::Ja => format!(
                            "★ 解あり！{}手（{}状態探索）",
                            solve.winning_moves.as_ref().map_or(0, Vec::len),
                            solve.explored_states
                        ),
                    },
                    th.positive,
                ),
                WorkshopSolveStatus::Unsolvable => (
                    match app.locale {
                        Locale::ZhCn => {
                            format!("✕ 无解（已穷举 {} 态）", solve.explored_states)
                        }
                        Locale::ZhTw => {
                            format!("✕ 無解（已窮舉 {} 態）", solve.explored_states)
                        }
                        Locale::En => {
                            format!("✕ UNSOLVABLE ({} states exhausted)", solve.explored_states)
                        }
                        Locale::Ja => {
                            format!("✕ 解なし（{}状態全探索）", solve.explored_states)
                        }
                    },
                    th.negative,
                ),
                WorkshopSolveStatus::BudgetExhausted => (
                    match app.locale {
                        Locale::ZhCn => format!(
                            "! 搜索预算耗尽（{}/{} 态）",
                            solve.explored_states, solve.max_states
                        ),
                        Locale::ZhTw => format!(
                            "! 搜尋預算耗盡（{}/{} 態）",
                            solve.explored_states, solve.max_states
                        ),
                        Locale::En => format!(
                            "! BUDGET EXHAUSTED ({}/{} states)",
                            solve.explored_states, solve.max_states
                        ),
                        Locale::Ja => format!(
                            "! 探索上限到達（{}/{} 状態）",
                            solve.explored_states, solve.max_states
                        ),
                    },
                    th.warning,
                ),
            };
            lines.push(Line::from(Span::styled(
                s_txt,
                Style::default().fg(s_col).add_modifier(Modifier::BOLD),
            )));
            if let Some(ref moves) = solve.winning_moves {
                for (idx, mv) in moves.iter().take(4).enumerate() {
                    lines.push(Line::from(Span::styled(
                        truncate_ellipsis(
                            &format!(
                                "  {}. {} -> (R{},C{})",
                                idx + 1,
                                app.card_name(mv.card_id),
                                mv.row + 1,
                                mv.col + 1
                            ),
                            v_in.width as usize,
                        ),
                        Style::default().fg(th.accent_alt),
                    )));
                }
            }
        } else {
            lines.push(Line::from(Span::styled(
                tr4(
                    app.locale,
                    "按 [V] 调用内置 DFS 求解器验算可解性与步数",
                    "按 [V] 呼叫內建 DFS 求解器驗算可解性與步數",
                    "Press [V] to run built-in DFS solvability check",
                    "[V] で内蔵DFSソルバーによる解検証を実行",
                ),
                Style::default().fg(th.text_dim),
            )));
        }

        if let Some(ref code) = app.workshop.last_export_code {
            lines.push(Line::from(Span::styled(
                truncate_ellipsis(&format!("QBP1: {code}"), v_in.width as usize),
                Style::default().fg(th.accent),
            )));
        } else if !report.qbp1_blockers.is_empty() {
            lines.push(Line::from(Span::styled(
                truncate_ellipsis(
                    &format!("QBP1: {}", report.qbp1_blockers[0]),
                    v_in.width as usize,
                ),
                Style::default().fg(th.warning),
            )));
        }

        for issue in report.issues.iter().take(2) {
            lines.push(Line::from(Span::styled(
                truncate_ellipsis(&format!("! {}", issue.message), v_in.width as usize),
                Style::default().fg(th.text_muted),
            )));
        }

        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), v_in);
    }

    // 3. Action Buttons Grid (2 rows x 3 cols)
    let act_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .split(chunks[2]);
    let r1 = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Ratio(1, 3),
            Constraint::Ratio(1, 3),
            Constraint::Ratio(1, 3),
        ])
        .split(act_rows[0]);
    let r2 = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Ratio(1, 3),
            Constraint::Ratio(1, 3),
            Constraint::Ratio(1, 3),
        ])
        .split(act_rows[1]);

    app.hit_map.workshop_btn_solve = Some(r1[0]);
    app.hit_map.workshop_btn_test = Some(r1[1]);
    app.hit_map.workshop_btn_export = Some(r1[2]);
    app.hit_map.workshop_btn_import = Some(r2[0]);
    app.hit_map.workshop_btn_clone = Some(r2[1]);
    app.hit_map.workshop_btn_save = Some(r2[2]);

    draw_centered_text(
        frame.buffer_mut(),
        r1[0],
        r1[0].y,
        tr4(app.locale, "[V]求解", "[V]求解", "[V]Solve", "[V]解析"),
        Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
    );
    draw_centered_text(
        frame.buffer_mut(),
        r1[1],
        r1[1].y,
        tr4(app.locale, "[T]试玩", "[T]試玩", "[T]Test", "[T]試遊"),
        Style::default()
            .fg(if report.can_start_puzzle {
                th.positive
            } else {
                th.text_dim
            })
            .add_modifier(Modifier::BOLD),
    );
    draw_centered_text(
        frame.buffer_mut(),
        r1[2],
        r1[2].y,
        tr4(app.locale, "[E]导出", "[E]匯出", "[E]QBP1", "[E]出力"),
        Style::default().fg(if report.can_export_qbp1 {
            th.accent_alt
        } else {
            th.text_dim
        }),
    );
    draw_centered_text(
        frame.buffer_mut(),
        r2[0],
        r2[0].y,
        tr4(app.locale, "[I]导入", "[I]匯入", "[I]Import", "[I]読込"),
        Style::default().fg(th.text_muted),
    );
    draw_centered_text(
        frame.buffer_mut(),
        r2[1],
        r2[1].y,
        tr4(app.locale, "[O]官关", "[O]官關", "[O]Clone", "[O]複製"),
        Style::default().fg(th.text_muted),
    );
    draw_centered_text(
        frame.buffer_mut(),
        r2[2],
        r2[2].y,
        tr4(app.locale, "[W]保存", "[W]儲存", "[W]Save", "[W]保存"),
        Style::default().fg(th.text_muted),
    );
}

#[allow(clippy::too_many_arguments)]
fn render_card_picker_modal(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    target: WorkshopPickerTarget,
    filter: CodexFilter,
    search: &str,
    search_typing: bool,
    cursor: usize,
) {
    let th = app.theme.palette();
    let w = area.width.saturating_sub(4).clamp(56, 94);
    let h = area.height.saturating_sub(4).clamp(16, 30);
    let modal = Rect::new(
        area.x + area.width.saturating_sub(w) / 2,
        area.y + area.height.saturating_sub(h) / 2,
        w,
        h,
    );
    frame.render_widget(Clear, modal);

    let target_lbl = match target {
        WorkshopPickerTarget::BoardCell => match app.locale {
            Locale::ZhCn => format!(
                "放置卡牌到 (R{},C{}) [{}]",
                app.workshop.row + 1,
                app.workshop.col + 1,
                if app.workshop.edit_owner == Player::P1 {
                    "P1"
                } else {
                    "P2"
                }
            ),
            Locale::ZhTw => format!(
                "放置卡牌到 (R{},C{}) [{}]",
                app.workshop.row + 1,
                app.workshop.col + 1,
                if app.workshop.edit_owner == Player::P1 {
                    "P1"
                } else {
                    "P2"
                }
            ),
            Locale::En => format!(
                "Place Card at (R{},C{}) [{}]",
                app.workshop.row + 1,
                app.workshop.col + 1,
                if app.workshop.edit_owner == Player::P1 {
                    "P1"
                } else {
                    "P2"
                }
            ),
            Locale::Ja => format!(
                "(R{},C{}) に配置 [{}]",
                app.workshop.row + 1,
                app.workshop.col + 1,
                if app.workshop.edit_owner == Player::P1 {
                    "P1"
                } else {
                    "P2"
                }
            ),
        },
        WorkshopPickerTarget::Hand(p) => {
            let side = if p == Player::P1 { "P1" } else { "P2" };
            match app.locale {
                Locale::ZhCn => format!("添加卡牌至 {side} 固定手牌"),
                Locale::ZhTw => format!("新增卡牌至 {side} 固定手牌"),
                Locale::En => format!("Add Card to {side} Fixed Hand"),
                Locale::Ja => format!("{side} 固定手札にカード追加"),
            }
        }
    };

    let g = app.glyphs();
    let picker_title = match app.locale {
        Locale::ZhCn => format!(" {target_lbl} · {}选定 {}关闭 ", g.confirm(), g.cancel()),
        Locale::ZhTw => format!(" {target_lbl} · {}選定 {}關閉 ", g.confirm(), g.cancel()),
        Locale::En => format!(" {target_lbl} · {}Pick {}Close ", g.confirm(), g.cancel()),
        Locale::Ja => format!(" {target_lbl} · {}決定 {}閉じる ", g.confirm(), g.cancel()),
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(th.border_focus))
        .title(picker_title);
    let inner = block.inner(modal);
    frame.render_widget(block, modal);
    if inner.width < 24 || inner.height < 8 {
        return;
    }

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(6)])
        .split(inner);

    let search_bar = format!(
        "Filter: [{}]  Search{}: {}",
        filter.label(app.locale),
        if search_typing { " (typing)" } else { " [/]" },
        if search.is_empty() { "-" } else { search }
    );
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            truncate_ellipsis(&search_bar, rows[0].width as usize),
            Style::default().fg(if search_typing {
                th.accent
            } else {
                th.text_muted
            }),
        ))),
        rows[0],
    );

    let ids = workshop_filtered_cards(app.catalog, filter, search, app.locale);
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(48), Constraint::Percentage(52)])
        .split(rows[1]);

    // Left: scrollable card list
    let list_h = cols[0].height as usize;
    let clamped = cursor.min(ids.len().saturating_sub(1));
    let start = clamped.saturating_sub(list_h / 2);
    let mut list_lines = Vec::new();
    for (idx, &cid) in ids.iter().enumerate().skip(start).take(list_h) {
        let sel = idx == clamped;
        let badge = app
            .card_def(cid)
            .map(cost_short)
            .unwrap_or_else(|| "R?".into());
        let pwr = app.card_def(cid).map(|c| c.power).unwrap_or(0);
        let txt = format!(
            "{}#{cid:03} [{badge} P{pwr}] {}",
            if sel { "> " } else { "  " },
            app.card_name(cid)
        );
        list_lines.push(Line::from(Span::styled(
            truncate_ellipsis(&txt, cols[0].width as usize),
            Style::default()
                .fg(if sel { th.accent } else { th.text })
                .add_modifier(if sel {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                }),
        )));
    }
    if list_lines.is_empty() {
        list_lines.push(Line::from(Span::styled(
            tr4(
                app.locale,
                "(无匹配卡牌)",
                "(無符合卡牌)",
                "(No matching cards)",
                "(該当なし)",
            ),
            Style::default().fg(th.text_dim),
        )));
    }
    frame.render_widget(Paragraph::new(list_lines), cols[0]);

    // Right: Sprite + 5x5 pattern + Ability inspector
    if let Some(&cid) = ids.get(clamped)
        && let Some(def) = app.card_def(cid)
    {
        let art_h: u16 = if cols[1].height >= 12 { 7 } else { 0 };
        let r_parts = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(art_h), Constraint::Min(4)])
            .split(cols[1]);

        if art_h >= 6 && r_parts[0].width >= 24 {
            let hsplit = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Length(13), Constraint::Min(10)])
                .split(r_parts[0]);
            let spr = app.sprites.resolve(def);
            render_sprite_on_bg(
                frame.buffer_mut(),
                hsplit[0],
                &spr,
                SpriteSize::Mini12,
                app.graphics,
                app.backdrop,
                Some(th.card_matte),
                &def.short_name,
            );
            render_pattern_5x5(frame, hsplit[1], def, app.workshop.edit_owner, &th);
        }

        let rarity_color = match def.rarity {
            Rarity::Legendary => th.replace_badge,
            Rarity::Standard => th.text_muted,
            Rarity::Token => th.p1,
        };
        let detail_lines = vec![
            Line::from(Span::styled(
                format!("#{} {}", def.id, app.card_name(def.id)),
                Style::default().fg(th.text).add_modifier(Modifier::BOLD),
            )),
            Line::from(vec![
                Span::styled(
                    format!("[{}] ", localized_rarity(def.rarity, app.locale)),
                    Style::default().fg(rarity_color),
                ),
                Span::styled(
                    format!("{} · P:{}", cost_label(def, app.locale), def.power),
                    Style::default().fg(th.warning),
                ),
            ]),
            Line::from(Span::styled(
                card_ability_inline(def, app.catalog, app.locale),
                Style::default().fg(th.accent_alt),
            )),
        ];
        frame.render_widget(
            Paragraph::new(detail_lines).wrap(Wrap { trim: true }),
            r_parts[1],
        );
    }
}

fn render_official_clone_modal(frame: &mut Frame, app: &App, area: Rect, cursor: usize) {
    let th = app.theme.palette();
    let w = area.width.saturating_sub(6).clamp(46, 74);
    let h = area.height.saturating_sub(4).clamp(14, 26);
    let modal = Rect::new(
        area.x + area.width.saturating_sub(w) / 2,
        area.y + area.height.saturating_sub(h) / 2,
        w,
        h,
    );
    frame.render_widget(Clear, modal);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(th.border_focus))
        .title(tr4(
            app.locale,
            " 复制官方 22 关残局为独立草稿（不修改官方数据） ",
            " 複製官方 22 關殘局為獨立草稿（不修改官方資料） ",
            " Clone Official Puzzle to Independent Draft (Read-Only Source) ",
            " 公式22問を独立下書きへ複製（公式データ非破壊） ",
        ));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);
    if inner.height < 4 || inner.width < 20 {
        return;
    }

    let puz_cat = PuzzleCatalog::embedded();
    let all = puz_cat.all();
    let list_h = inner.height.saturating_sub(1) as usize;
    let clamped = cursor.min(all.len().saturating_sub(1));
    let start = clamped.saturating_sub(list_h / 2);

    let mut lines = Vec::new();
    for (idx, def) in all.iter().enumerate().skip(start).take(list_h) {
        let sel = idx == clamped;
        let txt = format!(
            "{}{:02}. [Ch{}] {} ({} cards)",
            if sel { "> " } else { "  " },
            idx + 1,
            def.chapter,
            puz_cat.title(&def.id, app.locale),
            def.initial.hands[0].len()
        );
        lines.push(Line::from(Span::styled(
            truncate_ellipsis(&txt, inner.width as usize),
            Style::default()
                .fg(if sel { th.accent } else { th.text })
                .add_modifier(if sel {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                }),
        )));
    }
    lines.push(Line::from(Span::styled(
        app.glyphs().format_inline_keys(tr4(
            app.locale,
            "[↑/↓] 选择官方关卡 · [Enter] 复制为草稿 · [Esc] 取消",
            "[↑/↓] 選擇官方關卡 · [Enter] 複製為草稿 · [Esc] 取消",
            "[Up/Dn] Select · [Enter] Clone as Draft · [Esc] Cancel",
            "[↑/↓] 選択 · [Enter] 下書きへ複製 · [Esc] 取消",
        )),
        Style::default().fg(th.text_dim),
    )));
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_slot_manager_modal(frame: &mut Frame, app: &App, area: Rect, cursor: usize) {
    let th = app.theme.palette();
    let w = area.width.saturating_sub(6).clamp(44, 68);
    let h = area.height.saturating_sub(4).clamp(12, 16);
    let modal = Rect::new(
        area.x + area.width.saturating_sub(w) / 2,
        area.y + area.height.saturating_sub(h) / 2,
        w,
        h,
    );
    frame.render_widget(Clear, modal);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(th.border_focus))
        .title(tr4(
            app.locale,
            " 本地草稿槽位管理 (1~8) ",
            " 本機草稿槽位管理 (1~8) ",
            " Local Draft Slots (1..8) ",
            " ローカル下書きスロット (1〜8) ",
        ));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);
    if inner.height < 4 || inner.width < 20 {
        return;
    }

    let mut lines = Vec::new();
    for slot in 0..WORKSHOP_DRAFT_SLOTS {
        let sel = slot == cursor;
        let summary = if let Some(saved) = app.storage.workshop_draft_slot(slot) {
            format!(
                "「{}」 (P1:{}, P2:{})",
                truncate_ellipsis(&saved.title, 22),
                saved.hands[0].len(),
                saved.hands[1].len()
            )
        } else {
            tr4(
                app.locale,
                "(空槽位)",
                "(空槽位)",
                "(Empty Slot)",
                "(空きスロット)",
            )
            .into()
        };
        let active_mark = if slot == app.workshop.slot { " *" } else { "" };
        lines.push(Line::from(Span::styled(
            truncate_ellipsis(
                &format!(
                    "{}Slot {}{active_mark}: {summary}",
                    if sel { "> " } else { "  " },
                    slot + 1
                ),
                inner.width as usize,
            ),
            Style::default()
                .fg(if sel { th.accent } else { th.text })
                .add_modifier(if sel {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                }),
        )));
    }
    lines.push(Line::from(Span::styled(
        app.glyphs().format_inline_keys(tr4(
            app.locale,
            "[Enter] 加载槽位 · [W] 存至选中槽 · [Esc] 关闭",
            "[Enter] 載入槽位 · [W] 存至選中槽 · [Esc] 關閉",
            "[Enter] Load Slot · [W] Save Here · [Esc] Close",
            "[Enter] 読込 · [W] ここへ保存 · [Esc] 閉じる",
        )),
        Style::default().fg(th.text_dim),
    )));
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_text_input_modal(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    title: &str,
    hint: &str,
    buf: &str,
) {
    let th = app.theme.palette();
    let w = area.width.saturating_sub(6).clamp(40, 70);
    let h: u16 = 7;
    let modal = Rect::new(
        area.x + area.width.saturating_sub(w) / 2,
        area.y + area.height.saturating_sub(h) / 2,
        w,
        h,
    );
    frame.render_widget(Clear, modal);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(th.accent))
        .title(title);
    let inner = block.inner(modal);
    frame.render_widget(block, modal);
    if inner.height < 3 || inner.width < 16 {
        return;
    }

    let lines = vec![
        Line::from(Span::styled(
            truncate_ellipsis(hint, inner.width as usize),
            Style::default().fg(th.text_muted),
        )),
        Line::from(""),
        Line::from(Span::styled(
            format!("> {buf}_"),
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        )),
    ];
    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Left)
            .wrap(Wrap { trim: true }),
        inner,
    );
}
