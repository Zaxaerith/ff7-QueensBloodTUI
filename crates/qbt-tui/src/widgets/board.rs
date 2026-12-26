// SPDX-License-Identifier: GPL-3.0-only
//! Pixel-perfect uniform 3x5 Queen's Blood board widget with compact upper bounds,
//! flanking lane scoreboards, Halfblock mini sprites, and live MovePreview overlays.

use crate::app::{App, PlayInputState};
use crate::presenter::{CellHighlightKind, LaneScoringView};
use crate::renderer::halfblock::{SpriteSize, render_sprite_on_bg};
use crate::theme::ThemePalette;
use crate::widgets::{draw_centered_text, truncate_width};
use qbt_core::{
    COLS, CardCatalog, CardStatus, Game, Locale, MovePreview, Placement, Player, ROWS,
    card_status_with_catalog, preview_effects, preview_influence, score_breakdown_with_catalog,
};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};

/// Compact upper bounds per Contract 4 Red Line 2:
/// When displaying 12x12 sprites (12 cols x 6 rows), keep each tile crisp and taut
/// (16-18 cols x 9-10 rows) rather than stretching into huge hollow black boxes.
pub const MAX_CELL_W: u16 = 18;
pub const MAX_CELL_H: u16 = 10;

/// Exact, integer-divided, centered geometry for the 3x5 board and flanking lane scores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoardGeometry {
    pub lane_w: u16,
    pub cell_w: u16,
    pub cell_h: u16,
    /// Bounding box containing `[P1 Lane | 5x cell_w | P2 Lane]` x `3x cell_h`.
    pub board_rect: Rect,
}

/// Compute strictly uniform single-cell dimensions and center the entire 3x5 board block
/// inside `inner`. Never uses `Constraint::Ratio`, guaranteeing all 15 tiles share identical
/// width and identical height at every terminal dimension.
pub fn compute_board_geometry(inner: Rect) -> BoardGeometry {
    let lane_w: u16 = if inner.width >= 84 {
        5
    } else if inner.width >= 66 {
        4
    } else if inner.width >= 48 {
        3
    } else {
        2
    };

    let avail_grid_w = inner.width.saturating_sub(lane_w * 2);
    let cell_w = (avail_grid_w / COLS as u16).min(MAX_CELL_W);
    let cell_h = (inner.height / ROWS as u16).min(MAX_CELL_H);

    let total_w = lane_w * 2 + cell_w * COLS as u16;
    let total_h = cell_h * ROWS as u16;
    let offset_x = inner.x + inner.width.saturating_sub(total_w) / 2;
    let offset_y = inner.y + inner.height.saturating_sub(total_h) / 2;

    BoardGeometry {
        lane_w,
        cell_w,
        cell_h,
        board_rect: Rect::new(offset_x, offset_y, total_w, total_h),
    }
}

struct HoverOverlay {
    influence_targets: Vec<(usize, usize)>,
    effect_targets: Vec<(usize, usize)>,
    selected_name: Option<String>,
}

fn build_hover_overlay(app: &App, preview: Option<&MovePreview>) -> HoverOverlay {
    if app.hotseat_curtain.is_some() {
        return HoverOverlay {
            influence_targets: Vec::new(),
            effect_targets: Vec::new(),
            selected_name: None,
        };
    }
    let actor = app.active_human_player();
    let selected_def = app
        .selected_hand
        .and_then(|idx| app.game.hands[actor.index()].get(idx))
        .and_then(|&id| app.card_def(id));

    let (influence_targets, effect_targets) = if preview.is_some() {
        if let Some(def) = selected_def {
            (
                preview_influence(def, app.board_row, app.board_col, actor),
                preview_effects(def, app.board_row, app.board_col, actor),
            )
        } else {
            (Vec::new(), Vec::new())
        }
    } else {
        (Vec::new(), Vec::new())
    };

    HoverOverlay {
        influence_targets,
        effect_targets,
        selected_name: selected_def.map(|d| app.card_name(d.id)),
    }
}

pub fn render_board(frame: &mut Frame, app: &mut App, area: Rect, preview: Option<&MovePreview>) {
    let board_active = matches!(
        app.play_state,
        PlayInputState::PlaceCard | PlayInputState::InspectBoard
    );
    let bonus_draw_row = app.active_survival_bonus_row();
    let bonus_title_suffix = match (app.locale, bonus_draw_row) {
        (Locale::ZhCn | Locale::ZhTw, Some(r)) => format!("· ★L{}+1抽 ", r + 1),
        (Locale::Ja, Some(r)) => format!("· ★L{}+1引 ", r + 1),
        (Locale::En, Some(r)) => format!("· ★L{}+1D ", r + 1),
        _ => String::new(),
    };
    let g = app.glyphs();
    let board_title = match (app.locale, app.play_state) {
        (Locale::ZhCn, PlayInputState::SelectCard) => {
            format!(
                " 3×5 棋盘 [选牌态 · {}检视] {bonus_title_suffix}",
                g.inspect()
            )
        }
        (Locale::ZhCn, PlayInputState::PlaceCard) => {
            format!(
                " ★ 3×5 棋盘 [落子态 · {}落牌 · {}退回] {bonus_title_suffix}",
                g.confirm(),
                g.cancel()
            )
        }
        (Locale::ZhCn, PlayInputState::InspectBoard) => {
            format!(
                " ★ 3×5 棋盘 [检视棋盘 · {}/{}返回] {bonus_title_suffix}",
                g.cancel(),
                g.inspect()
            )
        }
        (Locale::ZhTw, PlayInputState::SelectCard) => {
            format!(
                " 3×5 棋盤 [選牌態 · {}檢視] {bonus_title_suffix}",
                g.inspect()
            )
        }
        (Locale::ZhTw, PlayInputState::PlaceCard) => {
            format!(
                " ★ 3×5 棋盤 [落子態 · {}落牌 · {}退回] {bonus_title_suffix}",
                g.confirm(),
                g.cancel()
            )
        }
        (Locale::ZhTw, PlayInputState::InspectBoard) => {
            format!(
                " ★ 3×5 棋盤 [檢視棋盤 · {}/{}返回] {bonus_title_suffix}",
                g.cancel(),
                g.inspect()
            )
        }
        (Locale::En, PlayInputState::SelectCard) => {
            format!(
                " 3x5 Board [SelectCard · {} Inspect] {bonus_title_suffix}",
                g.inspect()
            )
        }
        (Locale::En, PlayInputState::PlaceCard) => {
            format!(
                " ★ 3x5 Board [PlaceCard · {} Play · {} Back] {bonus_title_suffix}",
                g.confirm(),
                g.cancel()
            )
        }
        (Locale::En, PlayInputState::InspectBoard) => {
            format!(
                " ★ 3x5 Board [InspectBoard · {}/{} Return] {bonus_title_suffix}",
                g.cancel(),
                g.inspect()
            )
        }
        (Locale::Ja, PlayInputState::SelectCard) => {
            format!(
                " 3×5 盤面 [カード選択 · {}確認] {bonus_title_suffix}",
                g.inspect()
            )
        }
        (Locale::Ja, PlayInputState::PlaceCard) => {
            format!(
                " ★ 3×5 盤面 [配置モード · {}配置 · {}戻る] {bonus_title_suffix}",
                g.confirm(),
                g.cancel()
            )
        }
        (Locale::Ja, PlayInputState::InspectBoard) => {
            format!(
                " ★ 3×5 盤面 [盤面確認 · {}/{}戻る] {bonus_title_suffix}",
                g.cancel(),
                g.inspect()
            )
        }
    };
    let th = app.theme.palette();
    let actor = app.active_human_player();
    let outer_color = match app.play_state {
        PlayInputState::PlaceCard => th.accent,
        PlayInputState::InspectBoard => th.border_focus,
        PlayInputState::SelectCard => th.border,
    };
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_type(if board_active {
            BorderType::Double
        } else {
            BorderType::Plain
        })
        .border_style(Style::default().fg(outer_color))
        .style(Style::default().bg(th.panel_bg))
        .title(board_title);
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let geom = compute_board_geometry(inner);
    if geom.cell_w == 0 || geom.cell_h == 0 {
        return;
    }

    let score = score_breakdown_with_catalog(&app.game, app.catalog);
    let overlay = build_hover_overlay(app, preview);
    let scoring_view = app.presenter.lane_scoring_view();

    // Optional subtle column coordinate strip above the centered grid when vertical slack allows
    if geom.board_rect.y > inner.y {
        let header_y = geom.board_rect.y - 1;
        for c in 0..COLS {
            let col_x = geom.board_rect.x + geom.lane_w + (c as u16) * geom.cell_w;
            let col_rect = Rect::new(col_x, header_y, geom.cell_w, 1);
            let is_active_col = board_active && app.board_col == c;
            let style = if is_active_col {
                Style::default().fg(th.accent).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(th.text_dim)
            };
            draw_centered_text(
                frame.buffer_mut(),
                col_rect,
                header_y,
                &format!("C{}", c + 1),
                style,
            );
        }
    }

    // Explicit Constraint::Length for every row and column -> pixel-perfect equal dimensions!
    let row_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(geom.cell_h),
            Constraint::Length(geom.cell_h),
            Constraint::Length(geom.cell_h),
        ])
        .split(geom.board_rect);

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

        render_lane_score(
            frame,
            col_chunks[0],
            r,
            Player::P1,
            actor,
            score.rows[r],
            score.bonuses[r],
            preview,
            scoring_view.as_ref(),
            bonus_draw_row == Some(r),
            app.locale,
            &th,
        );
        render_lane_score(
            frame,
            col_chunks[COLS + 1],
            r,
            Player::P2,
            actor,
            score.rows[r],
            score.bonuses[r],
            preview,
            scoring_view.as_ref(),
            false,
            app.locale,
            &th,
        );

        for c in 0..COLS {
            let cell_rect = col_chunks[c + 1];
            app.hit_map.board_cells[r][c] = cell_rect;
            render_board_cell(
                frame,
                app,
                cell_rect,
                r,
                c,
                preview,
                &overlay,
                scoring_view.as_ref(),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_lane_score(
    frame: &mut Frame,
    area: Rect,
    row: usize,
    player: Player,
    actor: Player,
    lane_powers: [i64; 2],
    lane_bonuses: [i64; 2],
    preview: Option<&MovePreview>,
    scoring_view: Option<&LaneScoringView>,
    is_bonus_draw_lane: bool,
    locale: Locale,
    th: &crate::theme::ThemePalette,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let idx = player.index();
    let other = player.opponent().index();
    let winning = lane_powers[idx] > lane_powers[other];
    let is_scoring_row = scoring_view.is_some_and(|v| v.active_lane == Some(row));
    let is_revealed_row = scoring_view.is_some_and(|v| row < v.revealed_lanes);

    let color = if is_scoring_row || is_revealed_row {
        if winning {
            if player == Player::P1 {
                th.positive
            } else {
                th.p2
            }
        } else {
            th.text_dim
        }
    } else if winning {
        if player == Player::P1 { th.p1 } else { th.p2 }
    } else {
        th.text_dim
    };

    let crown = if winning {
        if player == Player::P1 { ">" } else { "<" }
    } else {
        " "
    };

    let score_text = if area.width >= 4 {
        if player == Player::P1 {
            format!("{:>2}{crown}", lane_powers[idx])
        } else {
            format!("{crown}{:<2}", lane_powers[idx])
        }
    } else {
        format!("{:>2}", lane_powers[idx])
    };

    let mut lines = vec![
        Line::from(Span::styled(
            if is_scoring_row {
                format!("★L{}", row + 1)
            } else {
                format!("L{}", row + 1)
            },
            Style::default()
                .fg(if is_scoring_row {
                    th.border_focus
                } else {
                    th.text_muted
                })
                .add_modifier(if is_scoring_row {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                }),
        )),
        Line::from(Span::styled(
            score_text,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        )),
    ];

    if (is_scoring_row || is_revealed_row) && area.height >= 3 {
        if winning {
            let shown = if is_scoring_row {
                let p = scoring_view.map(|v| v.roll_progress).unwrap_or(1.0);
                crate::widgets::fx::ease_out_i64(0, lane_powers[idx], p)
            } else {
                lane_powers[idx]
            };
            lines.push(Line::from(Span::styled(
                format!("+{shown}"),
                Style::default()
                    .fg(th.border_focus)
                    .add_modifier(Modifier::BOLD),
            )));
        } else {
            lines.push(Line::from(Span::styled(
                "→0",
                Style::default().fg(th.text_dim),
            )));
        }
    } else if let Some(p) = preview {
        let delta = p.row_deltas[row][idx];
        if delta != 0 {
            let d_color = if (player == actor && delta > 0) || (player != actor && delta < 0) {
                th.positive
            } else {
                th.negative
            };
            lines.push(Line::from(Span::styled(
                format!("{:+}", delta),
                Style::default().fg(d_color).add_modifier(Modifier::BOLD),
            )));
        }
    } else if lane_bonuses[idx] != 0 && area.height >= 4 {
        lines.push(Line::from(Span::styled(
            format!("{:+}", lane_bonuses[idx]),
            Style::default().fg(th.accent),
        )));
    }
    if is_bonus_draw_lane && area.height >= 3 {
        let tag = if area.width >= 5 {
            match locale {
                Locale::ZhCn | Locale::ZhTw => "★+1抽",
                Locale::Ja => "★+1引",
                Locale::En => "★+1D",
            }
        } else if area.width >= 4 {
            match locale {
                Locale::ZhCn | Locale::ZhTw => "★+抽",
                Locale::Ja => "★+引",
                Locale::En => "★+1D",
            }
        } else if area.width >= 3 {
            "★+1"
        } else {
            "★+"
        };
        lines.push(Line::from(Span::styled(
            tag,
            Style::default()
                .fg(th.border_focus)
                .add_modifier(Modifier::BOLD),
        )));
    }

    let y_pad = area.height.saturating_sub(lines.len() as u16) / 2;
    let draw_rect = Rect {
        x: area.x,
        y: area.y + y_pad,
        width: area.width,
        height: area.height.saturating_sub(y_pad),
    };
    frame.render_widget(
        Paragraph::new(lines).alignment(Alignment::Center),
        draw_rect,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_board_cell(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    row: usize,
    col: usize,
    preview: Option<&MovePreview>,
    overlay: &HoverOverlay,
    scoring_view: Option<&LaneScoringView>,
) {
    let tile = &app.game.board[row][col];
    let board_active = matches!(
        app.play_state,
        PlayInputState::PlaceCard | PlayInputState::InspectBoard
    );
    let is_cursor = !app.presenter.is_blocking()
        && board_active
        && app.board_row == row
        && app.board_col == col;
    let is_legal = app.is_legal_target(row, col);
    let opp_scan = app
        .presenter
        .opponent_scan_cursor()
        .filter(|&(r, c, _)| r == row && c == col)
        .map(|(_, _, locked)| locked);
    let anim_hl = app.presenter.cell_highlight(row, col);
    let in_scoring_lane = scoring_view.is_some_and(|v| v.active_lane == Some(row));

    let destroyed_here = preview
        .map(|p| {
            p.destroyed_cells
                .iter()
                .any(|d| d.row == row && d.col == col)
        })
        .unwrap_or(false);
    let power_delta_here = preview.and_then(|p| {
        p.changed_cells
            .iter()
            .find(|ch| ch.row == row && ch.col == col)
            .map(|ch| ch.delta)
    });
    let in_inf_preview =
        !is_cursor && tile.card.is_none() && overlay.influence_targets.contains(&(row, col));
    let in_eff_preview = !is_cursor && overlay.effect_targets.contains(&(row, col));

    let th = app.theme.palette();
    let border_color = if opp_scan.is_some() {
        th.p2
    } else if let Some(hl) = anim_hl {
        match hl {
            CellHighlightKind::CommitP1 => th.border_focus,
            CellHighlightKind::CommitP2 => th.p2,
            CellHighlightKind::Claim => th.p1,
            CellHighlightKind::Enhance(_) => th.positive,
            CellHighlightKind::Enfeeble(_) => th.replace_badge,
            CellHighlightKind::Destroy | CellHighlightKind::ErrorFlash => th.negative,
            CellHighlightKind::Spawn => th.replace_badge,
        }
    } else if in_scoring_lane {
        th.border_focus
    } else if is_cursor {
        if is_legal {
            th.border_focus
        } else if app.play_state == PlayInputState::InspectBoard {
            th.p1
        } else {
            th.text
        }
    } else if destroyed_here {
        th.negative
    } else if let Some(delta) = power_delta_here {
        if delta > 0 {
            th.positive
        } else {
            th.replace_badge
        }
    } else if is_legal {
        th.accent
    } else if let Some(card) = &tile.card {
        if card.owner == Player::P1 {
            th.p1
        } else {
            th.p2
        }
    } else if in_inf_preview {
        th.accent
    } else {
        th.border_subtle
    };

    let border_type = if opp_scan.is_some()
        || anim_hl.is_some()
        || in_scoring_lane
        || is_cursor
        || destroyed_here
    {
        BorderType::Double
    } else if tile.card.is_none() && (is_legal || tile.owner.is_some()) {
        BorderType::Rounded
    } else {
        BorderType::Plain
    };

    // Build semantic top title line (all safe 1-col symbols, zero banned glyphs)
    let top_title = if let Some(locked) = opp_scan {
        Line::from(Span::styled(
            if locked {
                " [AI★锁定] "
            } else {
                " [AI 寻路] "
            },
            Style::default().fg(th.p2).add_modifier(Modifier::BOLD),
        ))
    } else if let Some(hl) = anim_hl {
        let (lbl, col_c): (String, Color) = match hl {
            CellHighlightKind::CommitP1 => (" ★落牌 ".into(), th.border_focus),
            CellHighlightKind::CommitP2 => (" ★敌落 ".into(), th.p2),
            CellHighlightKind::Claim => (" +●占格 ".into(), th.p1),
            CellHighlightKind::Enhance(d) => (format!(" ↑+{d} "), th.positive),
            CellHighlightKind::Enfeeble(d) => (format!(" ↓{d} "), th.replace_badge),
            CellHighlightKind::Destroy => (" ✕摧毁 ".into(), th.negative),
            CellHighlightKind::Spawn => (" +★衍生 ".into(), th.replace_badge),
            CellHighlightKind::ErrorFlash => (" ✕非法 ".into(), th.negative),
        };
        Line::from(Span::styled(
            lbl,
            Style::default().fg(col_c).add_modifier(Modifier::BOLD),
        ))
    } else {
        build_cell_top_title(
            tile,
            app.catalog,
            is_cursor,
            is_legal,
            destroyed_here,
            power_delta_here,
            overlay.selected_name.as_deref(),
            area.width.saturating_sub(2) as usize,
            &th,
        )
    };

    let tile_bg = if tile.card.is_some() {
        th.card_matte
    } else {
        th.panel_bg
    };
    let mut block = Block::default()
        .borders(Borders::ALL)
        .border_type(border_type)
        .border_style(Style::default().fg(border_color))
        .style(Style::default().bg(tile_bg))
        .title(top_title);

    // When inner height exactly fits the sprite (12x12 in 6 rows, 16x16 v2 in 8 rows,
    // or scaled mini in 5 rows), display card name cleanly on the bottom border!
    let predicted_inner_w = area.width.saturating_sub(2);
    let predicted_inner_h = area.height.saturating_sub(2);
    if let Some(card) = &tile.card {
        let is_v2_mini_16 = app
            .card_def(card.id)
            .is_some_and(|d| app.sprites.resolve(d).mini.height >= 16);
        let name_on_bottom_border = (predicted_inner_w >= 10
            && (predicted_inner_h == 5 || predicted_inner_h == 6))
            || (is_v2_mini_16 && predicted_inner_w >= 16 && predicted_inner_h == 8);
        if name_on_bottom_border {
            let name = app.card_name(card.id);
            let max_bottom = predicted_inner_w.saturating_sub(2) as usize;
            let clipped = truncate_width(&name, max_bottom);
            let name_color = if destroyed_here {
                th.negative
            } else if card.owner == Player::P1 {
                th.p1
            } else {
                th.p2
            };
            block = block.title_bottom(
                Line::from(Span::styled(
                    format!(" {clipped} "),
                    Style::default().fg(name_color),
                ))
                .centered(),
            );
        } else if tile.tile_bonus != 0 && predicted_inner_w >= 5 {
            let lbl = if predicted_inner_w >= 9 {
                format!(" 地形{:+} ", tile.tile_bonus)
            } else {
                format!(" {:+} ", tile.tile_bonus)
            };
            block = block.title_bottom(
                Line::from(Span::styled(
                    lbl,
                    Style::default()
                        .fg(th.border_focus)
                        .add_modifier(Modifier::BOLD),
                ))
                .right_aligned(),
            );
        }
    } else if in_inf_preview && predicted_inner_w >= 8 {
        block = block.title_bottom(
            Line::from(Span::styled(" +占格 ", Style::default().fg(th.accent))).centered(),
        );
    } else if in_eff_preview && predicted_inner_w >= 8 {
        block = block.title_bottom(
            Line::from(Span::styled(" ◆效果 ", Style::default().fg(th.p2))).centered(),
        );
    } else if tile.tile_bonus != 0 && predicted_inner_w >= 5 {
        let lbl = if predicted_inner_w >= 9 {
            format!(" 地形{:+} ", tile.tile_bonus)
        } else {
            format!(" {:+} ", tile.tile_bonus)
        };
        block = block.title_bottom(
            Line::from(Span::styled(
                lbl,
                Style::default()
                    .fg(th.border_focus)
                    .add_modifier(Modifier::BOLD),
            ))
            .centered(),
        );
    }

    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    if let Some(card) = &tile.card {
        render_occupied_interior(
            frame,
            app,
            inner,
            card,
            tile.tile_bonus,
            destroyed_here,
            power_delta_here,
            &th,
        );
    } else if let Some(owner) = tile.owner {
        render_pawn_interior(
            frame,
            app,
            inner,
            owner,
            tile.pawns,
            is_cursor,
            is_legal,
            in_inf_preview,
            &th,
        );
    } else {
        render_neutral_interior(frame, inner, in_inf_preview, in_eff_preview, &th);
    }
}

#[allow(clippy::too_many_arguments)]
fn build_cell_top_title<'a>(
    tile: &qbt_core::Tile,
    catalog: &CardCatalog,
    is_cursor: bool,
    is_legal: bool,
    destroyed_here: bool,
    power_delta_here: Option<i64>,
    selected_name: Option<&str>,
    max_width: usize,
    th: &ThemePalette,
) -> Line<'a> {
    if max_width < 4 {
        return Line::default();
    }

    if let Some(card) = &tile.card {
        let owner_tag = if card.owner == Player::P1 { "P1" } else { "P2" };
        let owner_color = if card.owner == Player::P1 {
            th.p1
        } else {
            th.p2
        };
        let (status_mark, power_color) = match card_status_with_catalog(card, catalog) {
            CardStatus::Enhanced => ("↑", th.positive),
            CardStatus::Enfeebled => ("↓", th.replace_badge),
            CardStatus::Neutral => ("", th.text),
        };

        let mut spans = if max_width >= 8 {
            vec![
                Span::raw(" "),
                Span::styled(
                    owner_tag,
                    Style::default()
                        .fg(owner_color)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(" "),
                Span::styled(
                    format!("{}{status_mark}", card.power),
                    Style::default()
                        .fg(power_color)
                        .add_modifier(Modifier::BOLD),
                ),
            ]
        } else {
            vec![
                Span::styled(
                    owner_tag,
                    Style::default()
                        .fg(owner_color)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(" "),
                Span::styled(
                    format!("{}{status_mark}", card.power),
                    Style::default()
                        .fg(power_color)
                        .add_modifier(Modifier::BOLD),
                ),
            ]
        };

        if destroyed_here && max_width >= 7 {
            spans.push(Span::styled(
                if max_width >= 9 { " ✕" } else { "✕" },
                Style::default()
                    .fg(th.negative)
                    .add_modifier(Modifier::BOLD),
            ));
        } else if let Some(d) = power_delta_here
            && max_width >= 9
        {
            let d_color = if d > 0 { th.positive } else { th.negative };
            spans.push(Span::styled(
                format!(" {:+}", d),
                Style::default().fg(d_color).add_modifier(Modifier::BOLD),
            ));
        }
        if max_width >= 8 {
            spans.push(Span::raw(" "));
        }
        Line::from(spans)
    } else if is_cursor && is_legal {
        let label = if let Some(name) = selected_name {
            let trimmed = truncate_width(name, max_width.saturating_sub(3));
            if trimmed.is_empty() {
                " 落牌 ".into()
            } else {
                format!(" +{trimmed} ")
            }
        } else {
            " 落牌 ".into()
        };
        Line::from(Span::styled(
            label,
            Style::default()
                .fg(th.border_focus)
                .add_modifier(Modifier::BOLD),
        ))
    } else if is_legal && max_width >= 6 {
        Line::from(Span::styled(" 可落 ", Style::default().fg(th.accent)))
    } else {
        Line::default()
    }
}

#[allow(clippy::too_many_arguments)]
fn render_occupied_interior(
    frame: &mut Frame,
    app: &App,
    inner: Rect,
    card: &qbt_core::PlacedCard,
    tile_bonus: i16,
    destroyed_here: bool,
    power_delta_here: Option<i64>,
    th: &ThemePalette,
) {
    let def = app.card_def(card.id);
    let short_label = def.map(|d| d.short_name.as_str()).unwrap_or("Card");
    let display_card_name = app.card_name(card.id);
    let name_zh = display_card_name.as_str();

    let name_style = Style::default()
        .fg(if destroyed_here {
            th.negative
        } else if card.owner == Player::P1 {
            th.p1
        } else {
            th.p2
        })
        .bg(th.card_matte)
        .add_modifier(if destroyed_here {
            Modifier::BOLD
        } else {
            Modifier::empty()
        });

    let is_v2_mini_16 = def.is_some_and(|d| app.sprites.resolve(d).mini.height >= 16);
    if is_v2_mini_16 && inner.width >= 16 && inner.height == 8 {
        // Full 1:1 16x16 (.px v2) Halfblock sprite filling the 16x8 interior (name sits on bottom border!)
        if let Some(d) = def {
            let sprite = app.sprites.resolve(d);
            render_sprite_on_bg(
                frame.buffer_mut(),
                inner,
                &sprite,
                SpriteSize::Mini12,
                app.graphics,
                app.backdrop,
                Some(th.card_matte),
                short_label,
            );
        }
    } else if inner.width >= 10 && inner.height >= 7 {
        // 6-row Halfblock sprite (1:1 for 12x12 v1 or crisp scaled 12x12 for 16x16 v2) + centered name
        let sprite_area = Rect {
            x: inner.x,
            y: inner.y,
            width: inner.width,
            height: 6,
        };
        if let Some(d) = def {
            let sprite = app.sprites.resolve(d);
            render_sprite_on_bg(
                frame.buffer_mut(),
                sprite_area,
                &sprite,
                SpriteSize::Mini12,
                app.graphics,
                app.backdrop,
                Some(th.card_matte),
                short_label,
            );
        }
        let name_y = inner.y + 6;
        let display_name = if destroyed_here {
            format!("✕ {name_zh}")
        } else {
            name_zh.to_string()
        };
        draw_centered_text(frame.buffer_mut(), inner, name_y, &display_name, name_style);

        if inner.height >= 8 {
            let foot_y = inner.y + 7;
            let (foot_text, foot_style) = if destroyed_here {
                (
                    "✕ 摧毁预警".to_string(),
                    Style::default()
                        .fg(th.negative)
                        .bg(th.card_matte)
                        .add_modifier(Modifier::BOLD),
                )
            } else if let Some(d) = power_delta_here {
                (
                    format!("战力 {:+}", d),
                    Style::default()
                        .fg(if d > 0 { th.positive } else { th.negative })
                        .bg(th.card_matte)
                        .add_modifier(Modifier::BOLD),
                )
            } else if tile_bonus != 0 {
                (
                    format!("地形 {:+}", tile_bonus),
                    Style::default().fg(th.accent).bg(th.card_matte),
                )
            } else {
                (
                    format!("#{:03} {short_label}", card.id),
                    Style::default().fg(th.text_muted).bg(th.card_matte),
                )
            };
            draw_centered_text(frame.buffer_mut(), inner, foot_y, &foot_text, foot_style);
        }
    } else if inner.width >= 10 && (inner.height == 5 || inner.height == 6) {
        // Exact 5- or 6-row Halfblock sprite (card name is already placed cleanly on bottom border!)
        if let Some(d) = def {
            let sprite = app.sprites.resolve(d);
            render_sprite_on_bg(
                frame.buffer_mut(),
                inner,
                &sprite,
                SpriteSize::Mini12,
                app.graphics,
                app.backdrop,
                Some(th.card_matte),
                short_label,
            );
        }
    } else {
        // Compact text card face (80x24 / 100x30)
        let mut lines = vec![Line::from(Span::styled(
            truncate_width(name_zh, inner.width as usize),
            name_style.add_modifier(Modifier::BOLD),
        ))];
        if inner.height >= 2 {
            let (sub, sub_style) = if destroyed_here {
                (
                    truncate_width("✕ 摧毁", inner.width as usize),
                    Style::default()
                        .fg(th.negative)
                        .add_modifier(Modifier::BOLD),
                )
            } else if let Some(d) = power_delta_here {
                (
                    format!("Δ {:+}", d),
                    Style::default()
                        .fg(if d > 0 { th.positive } else { th.negative })
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                (
                    format!("#{:03}", card.id),
                    Style::default().fg(th.text_muted),
                )
            };
            lines.push(Line::from(Span::styled(sub, sub_style)));
        }
        if inner.height >= 3 {
            lines.push(Line::from(Span::styled(
                truncate_width(short_label, inner.width as usize),
                Style::default().fg(th.text_dim),
            )));
        }
        let y_pad = inner.height.saturating_sub(lines.len() as u16) / 2;
        let centered = Rect {
            x: inner.x,
            y: inner.y + y_pad,
            width: inner.width,
            height: inner.height.saturating_sub(y_pad),
        };
        frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center), centered);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_pawn_interior(
    frame: &mut Frame,
    app: &App,
    inner: Rect,
    owner: Player,
    pawns: u8,
    is_cursor: bool,
    is_legal: bool,
    in_inf_preview: bool,
    th: &ThemePalette,
) {
    let (sym, color, side_tag) = match owner {
        Player::P1 => ("●", th.positive, "P1"),
        Player::P2 => ("◆", th.p2, "P2"),
    };

    let pawn_count = pawns as usize;
    let pawns_str = if inner.width >= (pawn_count as u16) * 2 {
        std::iter::repeat_n(sym, pawn_count)
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        sym.repeat(pawn_count)
    };

    let mut lines = vec![Line::from(Span::styled(
        pawns_str,
        Style::default().fg(color).add_modifier(Modifier::BOLD),
    ))];

    if inner.height >= 2 {
        let rank_text = if inner.width >= 9 {
            format!("{side_tag} · R{pawns}")
        } else {
            format!("R{pawns}")
        };
        lines.push(Line::from(Span::styled(
            rank_text,
            Style::default().fg(if is_legal { th.accent } else { th.text_dim }),
        )));
    }

    if inner.height >= 4 {
        let actor = app.active_human_player();
        if is_cursor && is_legal {
            lines.push(Line::from(Span::styled(
                truncate_width("Enter 确认", inner.width as usize),
                Style::default()
                    .fg(th.border_focus)
                    .add_modifier(Modifier::BOLD),
            )));
        } else if is_cursor
            && !is_legal
            && let Some(idx) = app.selected_hand
            && let Some(def) = app.game.hands[actor.index()]
                .get(idx)
                .and_then(|&id| app.card_def(id))
        {
            let hint = if owner != actor {
                "敌方格".to_string()
            } else if def.placement == Placement::Replace {
                "需友方牌".to_string()
            } else {
                format!("需 R{}", def.cost)
            };
            lines.push(Line::from(Span::styled(
                truncate_width(&hint, inner.width as usize),
                Style::default().fg(th.text_muted),
            )));
        } else if in_inf_preview {
            lines.push(Line::from(Span::styled(
                if owner == actor {
                    "● 升阶"
                } else {
                    "● 夺格"
                },
                Style::default().fg(th.accent),
            )));
        }
    }

    let y_pad = inner.height.saturating_sub(lines.len() as u16) / 2;
    let centered = Rect {
        x: inner.x,
        y: inner.y + y_pad,
        width: inner.width,
        height: inner.height.saturating_sub(y_pad),
    };
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center), centered);
}

fn render_neutral_interior(
    frame: &mut Frame,
    inner: Rect,
    in_inf_preview: bool,
    in_eff_preview: bool,
    th: &ThemePalette,
) {
    let mid_y = inner.y + inner.height / 2;
    if in_inf_preview {
        draw_centered_text(
            frame.buffer_mut(),
            inner,
            mid_y,
            "+●",
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        );
    } else if in_eff_preview {
        draw_centered_text(
            frame.buffer_mut(),
            inner,
            mid_y,
            "◆",
            Style::default().fg(th.p2),
        );
    } else {
        draw_centered_text(
            frame.buffer_mut(),
            inner,
            mid_y,
            "·",
            Style::default().fg(th.text_dim),
        );
    }
}

/// Public lane score renderer reused by `screens/replay.rs` and other uniform-board screens.
pub fn render_replay_lane_score(
    frame: &mut Frame,
    area: Rect,
    row: usize,
    player: Player,
    lane_powers: [i64; 2],
    lane_bonuses: [i64; 2],
    th: &ThemePalette,
) {
    render_lane_score(
        frame,
        area,
        row,
        player,
        Player::P1,
        lane_powers,
        lane_bonuses,
        None,
        None,
        false,
        Locale::ZhCn,
        th,
    );
}

/// Public single-cell renderer reused by `screens/replay.rs` to draw any historical `Game` frame
/// with the exact same uniform grid geometry and sprite renderer.
#[allow(clippy::too_many_arguments)]
pub fn render_replay_board_cell(
    frame: &mut Frame,
    app: &App,
    game: &Game,
    area: Rect,
    row: usize,
    col: usize,
    is_played_here: bool,
    is_cursor: bool,
) {
    let th = app.theme.palette();
    let tile = &game.board[row][col];
    let border_color = if is_played_here {
        th.border_focus
    } else if is_cursor {
        th.text
    } else if let Some(card) = &tile.card {
        if card.owner == Player::P1 {
            th.p1
        } else {
            th.p2
        }
    } else {
        th.border_subtle
    };

    let border_type = if is_played_here || is_cursor {
        BorderType::Double
    } else if tile.card.is_none() && tile.owner.is_some() {
        BorderType::Rounded
    } else {
        BorderType::Plain
    };

    let top_title = build_cell_top_title(
        tile,
        app.catalog,
        false,
        false,
        false,
        None,
        None,
        area.width.saturating_sub(2) as usize,
        &th,
    );

    let tile_bg = if tile.card.is_some() {
        th.card_matte
    } else {
        th.panel_bg
    };
    let mut block = Block::default()
        .borders(Borders::ALL)
        .border_type(border_type)
        .border_style(Style::default().fg(border_color))
        .style(Style::default().bg(tile_bg))
        .title(top_title);

    let predicted_inner_w = area.width.saturating_sub(2);
    let predicted_inner_h = area.height.saturating_sub(2);
    if let Some(card) = &tile.card
        && predicted_inner_w >= 12
        && predicted_inner_h == 6
    {
        let name = truncate_width(
            &app.card_name(card.id),
            predicted_inner_w.saturating_sub(2) as usize,
        );
        let color = if card.owner == Player::P1 {
            th.p1
        } else {
            th.p2
        };
        block = block.title_bottom(
            Line::from(Span::styled(
                format!(" {name} "),
                Style::default().fg(color),
            ))
            .centered(),
        );
    }

    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    if let Some(card) = &tile.card {
        render_occupied_interior(frame, app, inner, card, tile.tile_bonus, false, None, &th);
    } else if let Some(owner) = tile.owner {
        render_pawn_interior(
            frame, app, inner, owner, tile.pawns, false, false, false, &th,
        );
    } else {
        render_neutral_interior(frame, inner, false, false, &th);
    }
}
