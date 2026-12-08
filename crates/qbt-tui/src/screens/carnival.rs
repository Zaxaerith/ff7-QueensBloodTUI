// SPDX-License-Identifier: GPL-3.0-only
//! Card Carnival (22 official puzzles + custom `QBP1-` puzzle import/export):
//! - Select screen: chapter filter (All / Ch 6 / Ch 12), localized ZH/EN titles & hints,
//!   cleared `★` badges persisted via `storage.rs`, and `QBP1-` share-code import modal.
//! - Play screen: strictly uniform 3x5 board (`compute_board_geometry`), lifted fixed-hand dock,
//!   live MovePreview & card inspector, `[R]` instant retry, `[H]` DFS next-move hint via
//!   `verify_puzzle_solvable`, and `[E]` `QBP1-` export (with OSC 52 clipboard).

use crate::app::{App, PlayInputState};
use crate::renderer::halfblock::{SpriteSize, render_sprite};
use crate::ui::render_status_bar;
use crate::widgets::{
    board::{compute_board_geometry, render_replay_board_cell, render_replay_lane_score},
    card_ability_inline, cost_label, cost_short, draw_centered_text,
    pattern5x5::render_pattern_5x5,
    tr, truncate_ellipsis, truncate_width,
};
use qbt_core::{
    COLS, CardCatalog, CustomBoardTile, CustomPuzzleSpec, Locale, MAX_PUZZLE_TITLE_CHARS,
    MovePreview, Phase, Placement, Player, Position, PuzzleActionMode, PuzzleCatalog,
    PuzzleDefinition, PuzzleSession, PuzzleStatus, PuzzleWinCondition, PuzzleWinningMove, ROWS,
    Rarity, RulesVersion, export_position, legal_moves_with_catalog, score_breakdown_with_catalog,
    simulate_move_preview_with_catalog,
};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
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
    let top_h: u16 = if compact { 2 } else { 3 };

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

    render_select_header(frame, app, root[0], cleared_count, total_puzzles, compact);

    let left_w: u16 = if area.width >= 132 {
        48
    } else if area.width >= 104 {
        40
    } else {
        32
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

fn render_select_header(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    cleared: usize,
    total: usize,
    compact: bool,
) {
    let line = Line::from(vec![
        Span::styled(
            tr(
                app.locale,
                " 卡牌嘉年华 · 22 关残局 ",
                " CARD CARNIVAL · 22 PUZZLES ",
            ),
            Style::default()
                .fg(Color::LightYellow)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("│ ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            format!("★ {cleared}/{total}"),
            Style::default()
                .fg(if cleared == total {
                    Color::LightGreen
                } else {
                    Color::LightCyan
                })
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            format!("[F] {}  [I] QBP1-", app.carnival_filter.label(app.locale)),
            Style::default().fg(Color::Gray),
        ),
    ]);

    if compact {
        frame.render_widget(Paragraph::new(line), area);
    } else {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(tr(
                app.locale,
                " Card Carnival · [↑/↓]选关 [F]章节 [Enter]挑战 [I]导入QBP1 [Esc]返回 ",
                " Card Carnival · [Up/Dn]Select [F]Chapter [Enter]Play [I]Import QBP1 [Esc]Back ",
            ));
        frame.render_widget(Paragraph::new(line).block(block), area);
    }
}

fn render_puzzle_list(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    catalog: &PuzzleCatalog,
    filtered: &[usize],
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(Color::White))
        .title(format!(
            " {} ({}) ",
            tr(app.locale, "残局目录", "Puzzles"),
            filtered.len()
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height < 2 || inner.width < 10 {
        return;
    }

    // Chapter filter strip on first row
    let mut tab_x = inner.x;
    for filter in CarnivalChapterFilter::ALL {
        let lbl = format!(" {} ", filter.label(app.locale));
        let active = filter == app.carnival_filter;
        let w = (unicode_width::UnicodeWidthStr::width(lbl.as_str()) as u16)
            .min(inner.x + inner.width - tab_x);
        if w == 0 {
            break;
        }
        let rect = Rect::new(tab_x, inner.y, w, 1);
        app.hit_map.carnival_filter_tabs.push((filter, rect));
        let style = if active {
            Style::default()
                .fg(Color::Black)
                .bg(Color::LightYellow)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Gray)
        };
        frame
            .buffer_mut()
            .set_string(tab_x, inner.y, truncate_width(&lbl, w as usize), style);
        tab_x = tab_x.saturating_add(w + 1);
        if tab_x >= inner.x + inner.width {
            break;
        }
    }

    let list_y = inner.y + 1;
    let visible = inner.height.saturating_sub(1) as usize;
    if visible == 0 || filtered.is_empty() {
        return;
    }

    let cursor = app.carnival_cursor.min(filtered.len().saturating_sub(1));
    let scroll = if cursor >= visible {
        cursor + 1 - visible
    } else {
        0
    };

    for (slot, &p_idx) in filtered.iter().skip(scroll).take(visible).enumerate() {
        let def = &catalog.all()[p_idx];
        let y = list_y + slot as u16;
        let row_rect = Rect::new(inner.x, y, inner.width, 1);
        app.hit_map.carnival_rows.push((p_idx, row_rect));

        let selected = scroll + slot == cursor;
        let cleared = app.storage.is_puzzle_cleared(&def.id);
        let mark = if cleared { "★" } else { "·" };
        let cur = if selected { ">" } else { " " };
        let title = catalog.title(&def.id, app.locale);
        let line_text = format!("{cur}{mark} C{:02} {title}", def.chapter);

        let style = if selected {
            Style::default()
                .fg(Color::LightYellow)
                .add_modifier(Modifier::BOLD)
        } else if cleared {
            Style::default().fg(Color::LightGreen)
        } else {
            Style::default().fg(Color::White)
        };
        frame.buffer_mut().set_string(
            inner.x,
            y,
            truncate_ellipsis(&line_text, inner.width as usize),
            style,
        );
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
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray))
        .title(tr(
            app.locale,
            " 残局详情与固定手牌 ",
            " Puzzle Briefing & Fixed Hand ",
        ));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    if inner.height < 4 || inner.width < 20 {
        return;
    }

    let Some(&p_idx) = filtered.get(app.carnival_cursor.min(filtered.len().saturating_sub(1)))
    else {
        return;
    };
    let def = &catalog.all()[p_idx];
    let cleared = app.storage.is_puzzle_cleared(&def.id);
    let title = catalog.title(&def.id, app.locale);
    let hint = catalog.hint(&def.id, app.locale).unwrap_or("");
    let cat_lbl = catalog.category_label(def.category, app.locale);

    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(if compact { 5 } else { 7 }),
            Constraint::Min(4),
            Constraint::Length(3),
        ])
        .split(inner);

    let status_badge = if cleared {
        Span::styled(
            tr(app.locale, " [★ 已通关]", " [★ CLEARED]"),
            Style::default()
                .fg(Color::LightGreen)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            tr(app.locale, " [未通关]", " [UNSOLVED]"),
            Style::default().fg(Color::DarkGray),
        )
    };

    let info_lines = vec![
        Line::from(vec![
            Span::styled(
                title.to_string(),
                Style::default()
                    .fg(Color::LightYellow)
                    .add_modifier(Modifier::BOLD),
            ),
            status_badge,
        ]),
        Line::from(vec![
            Span::styled(
                format!("Ch {} · {cat_lbl}", def.chapter),
                Style::default().fg(Color::LightCyan),
            ),
            Span::styled("  │  ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!(
                    "{}: {}",
                    tr(app.locale, "固定手牌", "Hand"),
                    def.initial.hands[0].len()
                ),
                Style::default().fg(Color::White),
            ),
        ]),
        Line::from(Span::styled(
            if hint.is_empty() {
                tr(
                    app.locale,
                    "用固定手牌完成落子并使己方总分高于对手。",
                    "Play your fixed hand and finish ahead on points.",
                )
                .to_string()
            } else {
                hint.to_string()
            },
            Style::default().fg(Color::Gray),
        )),
    ];

    let lead_card = def
        .initial
        .hands
        .first()
        .and_then(|h| h.first())
        .and_then(|&id| app.card_def(id));
    if !compact && v[0].width >= 48 && v[0].height >= 6 && lead_card.is_some() {
        let top_h = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(14), Constraint::Min(28)])
            .split(v[0]);
        if let Some(card) = lead_card {
            let spr = app.sprites.resolve(card);
            render_sprite(
                frame.buffer_mut(),
                top_h[0],
                &spr,
                SpriteSize::Mini12,
                app.graphics,
                app.backdrop,
                &card.short_name,
            );
        }
        frame.render_widget(
            Paragraph::new(info_lines).wrap(Wrap { trim: true }),
            top_h[1],
        );
    } else {
        frame.render_widget(Paragraph::new(info_lines).wrap(Wrap { trim: true }), v[0]);
    }

    // Fixed hand listing + initial board tile summary
    let hand_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(Color::DarkGray))
        .title(tr(app.locale, " 可用手牌列表 ", " Fixed Hand Cards "));
    let h_inner = hand_block.inner(v[1]);
    frame.render_widget(hand_block, v[1]);
    if h_inner.height > 0 && h_inner.width > 0 {
        let mut lines = Vec::new();
        for (i, &id) in def.initial.hands[0].iter().enumerate() {
            if let Some(card) = app.card_def(id) {
                lines.push(Line::from(vec![
                    Span::styled(format!("[{}] ", i + 1), Style::default().fg(Color::Yellow)),
                    Span::styled(
                        format!("{:<2} P:{:<2} ", cost_short(card), card.power),
                        Style::default().fg(Color::LightCyan),
                    ),
                    Span::styled(
                        app.card_name(id),
                        Style::default().fg(if card.rarity == Rarity::Legendary {
                            Color::Magenta
                        } else {
                            Color::White
                        }),
                    ),
                ]));
            }
        }
        let tile_count = def.initial.board.as_ref().map(|b| b.len()).unwrap_or(0);
        lines.push(Line::from(Span::styled(
            format!(
                "{}: {tile_count}  │  {}",
                tr(app.locale, "预设格子数", "Preset tiles"),
                tr(
                    app.locale,
                    "开局后按 [H] 可调用求解器提示正解，[E] 导出 QBP1-",
                    "Press [H] in-game for DFS solver hint, [E] to export QBP1-"
                )
            ),
            Style::default().fg(Color::DarkGray),
        )));
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), h_inner);
    }

    // Action buttons: [Enter] Start | [I] Import QBP1-
    let btn_w = (v[2].width.saturating_sub(2) / 2).max(12);
    let r_start = Rect::new(v[2].x, v[2].y, btn_w, 3);
    let r_imp = Rect::new(
        v[2].x + btn_w + 1,
        v[2].y,
        v[2].width.saturating_sub(btn_w + 1),
        3,
    );
    app.hit_map.carnival_btn_start = Some(r_start);
    app.hit_map.carnival_btn_import = Some(r_imp);

    render_btn(
        frame,
        r_start,
        tr(app.locale, "[Enter] 开始挑战", "[Enter] Play Puzzle"),
        BorderType::Double,
        Color::LightYellow,
        true,
    );
    render_btn(
        frame,
        r_imp,
        tr(app.locale, "[I] 导入 QBP1- 残局码", "[I] Import QBP1- Code"),
        BorderType::Rounded,
        Color::LightCyan,
        false,
    );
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
    let status_span = match snap.result.as_ref().map(|r| r.status) {
        None => {
            if snap.score.winner == Some(Player::P1) {
                Span::styled(
                    tr(app.locale, "[★ 达标! 按P结算]", "[★ WIN READY! Press P]"),
                    Style::default()
                        .fg(Color::LightGreen)
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                Span::styled(
                    format!("[{} {legal_count}]", tr(app.locale, "可落子", "Moves")),
                    Style::default().fg(Color::LightCyan),
                )
            }
        }
        Some(PuzzleStatus::Passed) => Span::styled(
            tr(app.locale, "[★ 通关成功!]", "[★ PASSED!]"),
            Style::default()
                .fg(Color::LightGreen)
                .add_modifier(Modifier::BOLD),
        ),
        Some(PuzzleStatus::Failed) => Span::styled(
            tr(app.locale, "[✕ 挑战失败]", "[✕ FAILED]"),
            Style::default()
                .fg(Color::LightRed)
                .add_modifier(Modifier::BOLD),
        ),
        Some(PuzzleStatus::Draw) => Span::styled(
            tr(app.locale, "[= 平局未过关]", "[= DRAW]"),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ),
    };

    let line = Line::from(vec![
        Span::styled(
            format!(" ★ {} ", truncate_ellipsis(title, 26)),
            Style::default()
                .fg(Color::LightYellow)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("│ ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            format!("P1 {:>2}", score.scores[0]),
            Style::default()
                .fg(Color::LightCyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" vs "),
        Span::styled(
            format!("{:<2} OPP", score.scores[1]),
            Style::default()
                .fg(Color::LightRed)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ ", Style::default().fg(Color::DarkGray)),
        status_span,
    ]);

    if compact {
        frame.render_widget(Paragraph::new(line), area);
    } else {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(tr(
                app.locale,
                " Card Carnival · [R]重开 [H]求解提示 [E]导出QBP1 [P]结算 [Esc]选关 ",
                " Card Carnival · [R]Retry [H]Hint [E]QBP1 [P]Finish [Esc]List ",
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
            PlayInputState::PlaceCard => Color::LightYellow,
            PlayInputState::InspectBoard => Color::LightCyan,
            PlayInputState::SelectCard => Color::DarkGray,
        }))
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
                Style::default().fg(Color::DarkGray),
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
        );
        render_replay_lane_score(
            frame,
            col_chunks[COLS + 1],
            r,
            Player::P2,
            score.rows[r],
            score.bonuses[r],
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
                        .fg(Color::Black)
                        .bg(Color::LightYellow)
                        .add_modifier(Modifier::BOLD),
                );
            } else if is_legal && !is_cursor && cell_rect.width >= 6 {
                frame.buffer_mut().set_string(
                    cell_rect.x + 1,
                    cell_rect.y,
                    "[+]",
                    Style::default()
                        .fg(Color::LightGreen)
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
            Color::LightCyan
        } else {
            Color::DarkGray
        }))
        .title(format!(
            " {} ({}) [←/→ · Enter/1-{} {}] ",
            tr(app.locale, "固定手牌", "Fixed Hand"),
            hand.len(),
            hand.len().max(1),
            tr(app.locale, "锁牌 · Tab检视", "Lock · Tab Inspect")
        ));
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
            Color::LightYellow
        } else if is_hint_card {
            Color::LightGreen
        } else if is_cursor {
            Color::LightCyan
        } else if def.rarity == Rarity::Legendary {
            Color::Magenta
        } else {
            Color::Gray
        };

        let title_tag = if is_hint_card {
            format!(" [{}]★ ", idx + 1)
        } else {
            format!(" [{}] ", idx + 1)
        };
        let card_block = Block::default()
            .borders(Borders::ALL)
            .border_type(if is_selected {
                BorderType::Double
            } else {
                BorderType::Rounded
            })
            .border_style(Style::default().fg(border_color))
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
                .fg(if is_selected {
                    Color::LightYellow
                } else {
                    Color::White
                })
                .add_modifier(Modifier::BOLD),
        );
        if c_in.height >= 2 {
            let cost = if def.placement == Placement::Replace {
                "⇄".to_string()
            } else {
                format!("R{}", def.cost)
            };
            frame.buffer_mut().set_string(
                c_in.x,
                c_in.y + 1,
                truncate_width(&format!("{cost}  P:{}", def.power), c_in.width as usize),
                Style::default().fg(Color::LightCyan),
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
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray))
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
                render_sprite(
                    frame.buffer_mut(),
                    h[0],
                    &spr,
                    SpriteSize::Detail24,
                    app.graphics,
                    app.backdrop,
                    &def.short_name,
                );
                render_pattern_5x5(frame, h[1], def, Player::P1);
            } else {
                let h = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([Constraint::Length(14), Constraint::Min(11)])
                    .split(v[0]);
                render_sprite(
                    frame.buffer_mut(),
                    h[0],
                    &spr,
                    SpriteSize::Mini12,
                    app.graphics,
                    app.backdrop,
                    &def.short_name,
                );
                render_pattern_5x5(frame, h[1], def, Player::P1);
            }
            let lines = vec![
                Line::from(vec![
                    Span::styled(
                        app.card_name(def.id),
                        Style::default()
                            .fg(Color::LightYellow)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!(" ({} P:{})", cost_label(def, app.locale), def.power),
                        Style::default().fg(Color::LightCyan),
                    ),
                ]),
                Line::from(Span::styled(
                    card_ability_inline(def, app.catalog, app.locale),
                    Style::default().fg(Color::Gray),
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
                        .fg(Color::LightYellow)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    card_ability_inline(def, app.catalog, app.locale),
                    Style::default().fg(Color::Gray),
                )),
            ];
            frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), chunks[0]);
        }
    }

    // Lower: Puzzle hint + solver suggestion + MovePreview + QBP1- export code
    let h_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(Color::DarkGray))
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
                .fg(Color::LightYellow)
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
            Style::default().fg(Color::Gray),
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
            Style::default().fg(Color::LightGreen),
        )));
    } else if legal_count == 0 && snap.phase == Phase::Playing {
        lines.push(Line::from(Span::styled(
            tr(
                app.locale,
                "已无可落牌位置：按 [P] 结算或 [R] 重开",
                "No legal moves: press [P] to finish or [R] to retry",
            ),
            Style::default().fg(Color::Yellow),
        )));
    }

    if let Some(ref code) = play.last_export_code {
        lines.push(Line::from(Span::styled(
            format!(
                "QBP1: {}",
                truncate_ellipsis(code, h_in.width.saturating_sub(6) as usize)
            ),
            Style::default().fg(Color::LightCyan),
        )));
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), h_in);
}

fn render_carnival_result_overlay(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    title: &str,
    snap: &qbt_core::PuzzleState,
    score: &qbt_core::ScoreBreakdown,
) {
    let has_unlocks = app
        .last_carnival_rewards
        .as_ref()
        .is_some_and(|r| !r.newly_unlocked.is_empty());
    let w = area.width.min(58).max(34.min(area.width));
    let h = area
        .height
        .min(if has_unlocks { 11 } else { 9 })
        .max(6.min(area.height));
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    let modal = Rect::new(x, y, w, h);

    frame.render_widget(Clear, modal);
    let (headline, color) = match snap.result.as_ref().map(|r| r.status) {
        Some(PuzzleStatus::Passed) => (
            tr(app.locale, " ★ 残局通关成功！ ", " ★ PUZZLE CLEARED! "),
            Color::LightGreen,
        ),
        Some(PuzzleStatus::Failed) => (
            tr(
                app.locale,
                " ✕ 分数未超对手，再试一次 ",
                " ✕ PUZZLE FAILED ",
            ),
            Color::LightRed,
        ),
        Some(PuzzleStatus::Draw) => (
            tr(
                app.locale,
                " = 平局（需总分高于对手） ",
                " = DRAW (MUST LEAD) ",
            ),
            Color::Yellow,
        ),
        None => ("", Color::White),
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(color))
        .title(headline);
    let inner = block.inner(modal);
    frame.render_widget(block, modal);

    let mut lines = vec![
        Line::from(Span::styled(
            truncate_ellipsis(title, inner.width as usize),
            Style::default()
                .fg(Color::LightYellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(format!(
            "P1 {}  vs  {} OPP   (L1 {}/{}, L2 {}/{}, L3 {}/{})",
            score.scores[0],
            score.scores[1],
            score.rows[0][0],
            score.rows[0][1],
            score.rows[1][0],
            score.rows[1][1],
            score.rows[2][0],
            score.rows[2][1],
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
            truncate_ellipsis(&txt, inner.width as usize),
            Style::default()
                .fg(Color::LightGreen)
                .add_modifier(Modifier::BOLD),
        )));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        tr(
            app.locale,
            "[R] 立即重开   [N] 下一关   [Esc] 返回选关目录",
            "[R] Retry   [N] Next Puzzle   [Esc] Puzzle List",
        ),
        Style::default().fg(Color::LightCyan),
    )));
    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        inner,
    );
}

fn render_qbp1_import_modal(frame: &mut Frame, app: &App, area: Rect) {
    let w = area.width.min(64).max(38.min(area.width));
    let h = area.height.min(8).max(6.min(area.height));
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    let modal = Rect::new(x, y, w, h);

    frame.render_widget(Clear, modal);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(Color::LightCyan))
        .title(tr(
            app.locale,
            " 导入 QBP1- 残局分享码 ",
            " Import QBP1- Puzzle Code ",
        ));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);

    let lines = vec![
        Line::from(Span::styled(
            tr(
                app.locale,
                "粘贴或输入 QBP1- 开头的残局码：",
                "Paste or type a QBP1- puzzle share code:",
            ),
            Style::default().fg(Color::Gray),
        )),
        Line::from(Span::styled(
            format!("> {}_", app.carnival_import_buf),
            Style::default()
                .fg(Color::LightYellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            tr(
                app.locale,
                "[Enter] 解码并开始挑战   [Esc] 取消",
                "[Enter] Decode & Play   [Esc] Cancel",
            ),
            Style::default().fg(Color::DarkGray),
        )),
    ];
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
}

fn render_btn(
    frame: &mut Frame,
    rect: Rect,
    label: &str,
    border_type: BorderType,
    color: Color,
    bold: bool,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(border_type)
        .border_style(Style::default().fg(color));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    let style = if bold {
        Style::default().fg(color).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(color)
    };
    draw_centered_text(frame.buffer_mut(), inner, inner.y, label, style);
}
