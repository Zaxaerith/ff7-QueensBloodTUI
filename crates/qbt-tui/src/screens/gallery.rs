// SPDX-License-Identifier: GPL-3.0-only
//! Pixel art showcase gallery: browse ALL loaded `.px` sprites (embedded + disk hot-loaded),
//! SingleDetail inspection (24x24 + 12x12 + 5x5 + bilingual AST abilities) and paginated 4x2 GridAll.

use crate::app::{App, GalleryLayout, ScreenMode};
use crate::renderer::halfblock::{SpriteSize, render_sprite_on_bg};
use crate::ui::render_status_bar;
use crate::widgets::{
    card_ability_lines, cost_label, cost_short, draw_centered_text, pattern5x5::render_pattern_5x5,
    tr, tr4, truncate_width,
};
use qbt_core::{CardId, Locale, Player, localized_rarity};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};
use unicode_width::UnicodeWidthStr;

pub fn render_gallery(frame: &mut Frame, app: &mut App, area: Rect) {
    let top_h: u16 = if area.height < 26 { 1 } else { 3 };
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(top_h),
            Constraint::Min(14),
            Constraint::Length(1),
        ])
        .split(area);

    app.hit_map.collection_tabs.clear();
    let card_ids = app.gallery_card_ids();
    render_gallery_header(frame, app, root[0], top_h == 1, card_ids.len());

    app.hit_map.gallery_items.clear();
    match app.gallery_layout {
        GalleryLayout::SingleDetail => render_gallery_single(frame, app, root[1], &card_ids),
        GalleryLayout::GridAll => render_gallery_grid(frame, app, root[1], &card_ids),
    }

    render_status_bar(frame, app, root[2]);
}

fn render_gallery_header(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    compact: bool,
    total_px: usize,
) {
    let th = app.theme.palette();
    let page_info = if app.gallery_layout == GalleryLayout::GridAll && total_px > 8 {
        let total_pages = total_px.div_ceil(8);
        let page = app.gallery_index / 8 + 1;
        match app.locale {
            Locale::ZhCn => format!(" · {page}/{total_pages}页"),
            Locale::ZhTw => format!(" · {page}/{total_pages}頁"),
            Locale::En => format!(" · {page}/{total_pages}"),
            Locale::Ja => format!(" · {page}/{total_pages}頁"),
        }
    } else {
        String::new()
    };

    let inner = if compact {
        area
    } else {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(th.border))
            .style(Style::default().bg(th.panel_bg))
            .title(tr4(
                app.locale,
                " 牌组与图鉴 · 166 像素立绘鉴赏台 · [G/LB/RB]切回牌组图鉴 · [S]4×2 · [Esc]返回 ",
                " 牌組與圖鑑 · 166 像素立繪鑑賞台 · [G/LB/RB]切回牌組圖鑑 · [S]4×2 · [Esc]返回 ",
                " Decks & Codex · 166 Pixel Gallery · [G/LB/RB] Codex · [S] 4x2 · [Esc] Back ",
                " デッキ・図鑑 · 166枚ドット絵ギャラリー · [G/LB/RB] 図鑑 · [S] 4×2 · [Esc] 戻る ",
            ));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        inner
    };
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let mut x = inner.x + 1;
    let y = inner.y;
    let max_x = inner.x + inner.width;

    // Unified Dual-Tab Switcher: [牌组与图鉴] <-> [▸ 像素鉴赏台]
    let tab_codex = tr4(
        app.locale,
        " 牌组与图鉴[C] ",
        " 牌組與圖鑑[C] ",
        " Codex[C] ",
        " 図鑑[C] ",
    );
    let tab_gallery = tr4(
        app.locale,
        " ▸ 像素鉴赏台 ",
        " ▸ 像素鑑賞台 ",
        " ▸ Gallery ",
        " ▸ ギャラリー ",
    );
    let cw0 = (tab_codex.width() as u16).min(max_x.saturating_sub(x));
    if cw0 > 0 {
        let r0 = Rect::new(x, y, cw0, 1);
        app.hit_map.collection_tabs.push((ScreenMode::Codex, r0));
        frame.buffer_mut().set_string(
            x,
            y,
            truncate_width(tab_codex, cw0 as usize),
            Style::default().fg(th.text_muted),
        );
        x = x.saturating_add(cw0);
    }
    let cw1 = (tab_gallery.width() as u16).min(max_x.saturating_sub(x));
    if cw1 > 0 {
        let r1 = Rect::new(x, y, cw1, 1);
        app.hit_map.collection_tabs.push((ScreenMode::Gallery, r1));
        frame.buffer_mut().set_string(
            x,
            y,
            truncate_width(tab_gallery, cw1 as usize),
            Style::default()
                .fg(th.select_fg)
                .bg(th.select_bg)
                .add_modifier(Modifier::BOLD),
        );
        x = x.saturating_add(cw1 + 1);
    }

    let rem = max_x.saturating_sub(x) as usize;
    if rem > 4 {
        let info = format!(
            "│ {total_px} .px{page_info} │ {} │ {} │ [S]4×2 │ [Ctrl+R]",
            app.graphics.label(),
            app.backdrop.label(),
        );
        frame.buffer_mut().set_string(
            x,
            y,
            truncate_width(&info, rem),
            Style::default().fg(th.text_muted),
        );
    }
}

fn render_gallery_single(frame: &mut Frame, app: &mut App, area: Rect, card_ids: &[CardId]) {
    if card_ids.is_empty() {
        return;
    }
    let th = app.theme.palette();
    let selected_idx = app.gallery_index.min(card_ids.len() - 1);

    let list_w: u16 = if area.width >= 104 { 30 } else { 22 };
    let split = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(list_w), Constraint::Min(44)])
        .split(area);

    let list_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(th.border))
        .style(Style::default().bg(th.panel_bg))
        .title(format!(
            " {} ({}/{}) ",
            tr(app.locale, "已加载 .px", "Loaded .px"),
            selected_idx + 1,
            card_ids.len()
        ));
    let list_inner = list_block.inner(split[0]);
    frame.render_widget(list_block, split[0]);

    let stride: u16 = if list_inner.height >= 18 && card_ids.len() <= 12 {
        2
    } else {
        1
    };
    let visible_rows = (list_inner.height / stride).max(1) as usize;
    let scroll_start = if selected_idx >= visible_rows {
        selected_idx + 1 - visible_rows
    } else {
        0
    };

    for _ in 0..scroll_start {
        app.hit_map.gallery_items.push(Rect::default());
    }

    for (row_offset, (idx, &id)) in card_ids
        .iter()
        .enumerate()
        .skip(scroll_start)
        .take(visible_rows)
        .enumerate()
    {
        let y = list_inner.y + (row_offset as u16) * stride;
        if y >= list_inner.y + list_inner.height {
            break;
        }
        let item_rect = Rect {
            x: list_inner.x,
            y,
            width: list_inner.width,
            height: stride.min(list_inner.y + list_inner.height - y),
        };
        app.hit_map.gallery_items.push(item_rect);

        let selected = idx == selected_idx;
        let Some(def) = app.card_def(id) else {
            continue;
        };
        let spr = app.sprites.resolve(def);
        let marker = if selected { "▶ " } else { "  " };
        let line = format!("{marker}#{:03} {}", id, app.card_name(id));
        let style = if selected {
            Style::default()
                .fg(th.select_fg)
                .bg(th.select_bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(th.text).bg(th.panel_bg)
        };
        frame.render_widget(
            Paragraph::new(truncate_width(&line, item_rect.width as usize)).style(style),
            Rect::new(item_rect.x, item_rect.y, item_rect.width, 1),
        );
        if stride >= 2 && y + 1 < list_inner.y + list_inner.height {
            let sub = format!("  {} · {}", spr.style_tag, spr.origin.badge_zh());
            frame.buffer_mut().set_string(
                item_rect.x,
                y + 1,
                truncate_width(&sub, item_rect.width as usize),
                Style::default().fg(th.text_dim).bg(th.panel_bg),
            );
        }
    }

    let card_id = card_ids[selected_idx];
    let Some(def) = app.card_def(card_id) else {
        return;
    };
    let sprite = app.sprites.resolve(def);

    let right_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(th.border))
        .style(Style::default().bg(th.panel_bg))
        .title(format!(
            " #{:03} {} ({}) · {} [{}] ",
            def.id,
            def.name_zh,
            def.name,
            sprite.style_tag,
            sprite.origin.badge_zh()
        ));
    let r_inner = right_block.inner(split[1]);
    frame.render_widget(right_block, split[1]);

    if r_inner.width == 0 || r_inner.height == 0 {
        return;
    }

    let (dw, dh) = sprite.detail_dims();
    let (mw, mh) = sprite.mini_dims();
    let want_hd_preview = dw >= 32 || dh >= 32;
    let preview_h: u16 = if want_hd_preview && r_inner.height >= 24 {
        18 // 16 inner rows for 1:1 32x32 portrait + 2 border rows
    } else if r_inner.height >= 20 {
        14
    } else if r_inner.height >= 14 {
        10.min(r_inner.height.saturating_sub(4))
    } else {
        r_inner.height / 2
    };

    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(preview_h), Constraint::Min(4)])
        .split(r_inner);

    let detail_title = match app.locale {
        Locale::ZhCn => format!(" {dw}×{dh} 详情立绘 "),
        Locale::ZhTw => format!(" {dw}×{dh} 詳情立繪 "),
        Locale::En => format!(" {dw}x{dh} Detail "),
        Locale::Ja => format!(" {dw}×{dh} 詳細絵 "),
    };
    let mini_title = match app.locale {
        Locale::ZhCn => format!(" {mw}×{mh} 棋盘 "),
        Locale::ZhTw => format!(" {mw}×{mh} 棋盤 "),
        Locale::En => format!(" {mw}x{mh} Mini "),
        Locale::Ja => format!(" {mw}×{mh} 盤面 "),
    };

    if r_inner.width >= 72 && preview_h >= 18 {
        // Large terminal HD showcase: full 1:1 32x32 (32x16 cells) + 1:1 16x16 (16x8 cells) + 5x5 pattern
        let top = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(36),
                Constraint::Length(20),
                Constraint::Min(14),
            ])
            .split(v[0]);

        let b_detail = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(th.border_subtle))
            .style(Style::default().bg(th.card_matte))
            .title(detail_title);
        let i_detail = b_detail.inner(top[0]);
        frame.render_widget(b_detail, top[0]);
        render_sprite_on_bg(
            frame.buffer_mut(),
            i_detail,
            &sprite,
            SpriteSize::Detail24,
            app.graphics,
            app.backdrop,
            Some(th.card_matte),
            &def.short_name,
        );

        let b_mini = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(th.border_subtle))
            .style(Style::default().bg(th.card_matte))
            .title(mini_title);
        let i_mini = b_mini.inner(top[1]);
        frame.render_widget(b_mini, top[1]);
        render_sprite_on_bg(
            frame.buffer_mut(),
            i_mini,
            &sprite,
            SpriteSize::Mini12,
            app.graphics,
            app.backdrop,
            Some(th.card_matte),
            &def.short_name,
        );

        let bpat = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(th.border_subtle))
            .style(Style::default().bg(th.panel_bg))
            .title(tr(app.locale, " 格型 ", " Pattern "));
        let ipat = bpat.inner(top[2]);
        frame.render_widget(bpat, top[2]);
        render_pattern_5x5(frame, ipat, def, Player::P1, &th);
    } else if r_inner.width >= 58 && preview_h >= 14 {
        let detail_w: u16 = if r_inner.width >= 68 { 34 } else { 28 };
        let mini_w: u16 = if r_inner.width >= 68 { 18 } else { 16 };
        let top = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(detail_w),
                Constraint::Length(mini_w),
                Constraint::Min(14),
            ])
            .split(v[0]);

        let b24 = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(th.border_subtle))
            .style(Style::default().bg(th.card_matte))
            .title(detail_title);
        let i24 = b24.inner(top[0]);
        frame.render_widget(b24, top[0]);
        render_sprite_on_bg(
            frame.buffer_mut(),
            i24,
            &sprite,
            SpriteSize::Detail24,
            app.graphics,
            app.backdrop,
            Some(th.card_matte),
            &def.short_name,
        );

        let b12 = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(th.border_subtle))
            .style(Style::default().bg(th.card_matte))
            .title(mini_title);
        let i12 = b12.inner(top[1]);
        frame.render_widget(b12, top[1]);
        render_sprite_on_bg(
            frame.buffer_mut(),
            i12,
            &sprite,
            SpriteSize::Mini12,
            app.graphics,
            app.backdrop,
            Some(th.card_matte),
            &def.short_name,
        );

        let bpat = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(th.border_subtle))
            .style(Style::default().bg(th.panel_bg))
            .title(tr(app.locale, " 格型 ", " Pattern "));
        let ipat = bpat.inner(top[2]);
        frame.render_widget(bpat, top[2]);
        render_pattern_5x5(frame, ipat, def, Player::P1, &th);
    } else {
        let primary_sz = if r_inner.width >= 42 && preview_h >= 12 {
            SpriteSize::Detail24
        } else {
            SpriteSize::Mini12
        };
        let primary_w: u16 = match primary_sz {
            SpriteSize::Detail24 => {
                if want_hd_preview && r_inner.width >= 50 {
                    34
                } else {
                    28
                }
            }
            SpriteSize::Mini12 => {
                if mw >= 16 && r_inner.width >= 32 {
                    18
                } else {
                    16
                }
            }
        };
        let top = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(primary_w), Constraint::Min(12)])
            .split(v[0]);

        let title = match primary_sz {
            SpriteSize::Detail24 => format!(" {dw}×{dh} "),
            SpriteSize::Mini12 => format!(" {mw}×{mh} "),
        };
        let b_art = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(th.border_subtle))
            .style(Style::default().bg(th.card_matte))
            .title(title);
        let i_art = b_art.inner(top[0]);
        frame.render_widget(b_art, top[0]);
        render_sprite_on_bg(
            frame.buffer_mut(),
            i_art,
            &sprite,
            primary_sz,
            app.graphics,
            app.backdrop,
            Some(th.card_matte),
            &def.short_name,
        );

        let bpat = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(th.border_subtle))
            .style(Style::default().bg(th.panel_bg))
            .title(tr(app.locale, " 格型 ", " Pattern "));
        let ipat = bpat.inner(top[1]);
        frame.render_widget(bpat, top[1]);
        render_pattern_5x5(frame, ipat, def, Player::P1, &th);
    }

    let fmt_tag = if sprite.has_custom_palette {
        format!("v2 {dw}×{dh}/{mw}×{mh}·16c")
    } else {
        format!("{dw}×{dh}/{mw}×{mh}")
    };
    let mut info_lines = vec![
        Line::from(Span::styled(
            format!(
                "{}: {}   {}: {}   {}: {}   {}: {} ({} · {fmt_tag})",
                tr(app.locale, "等级", "Rank"),
                cost_label(def, app.locale),
                tr(app.locale, "基础战力", "Power"),
                def.power,
                tr(app.locale, "稀有度", "Rarity"),
                localized_rarity(def.rarity, app.locale),
                tr(app.locale, "来源", "Source"),
                sprite.origin.badge_zh(),
                sprite.style_tag
            ),
            Style::default().fg(th.text),
        )),
        Line::from(""),
    ];
    for ab in card_ability_lines(def, app.catalog, app.locale) {
        info_lines.push(Line::from(Span::styled(ab, Style::default().fg(th.p1))));
    }
    info_lines.push(Line::from(""));
    info_lines.push(Line::from(Span::styled(
        tr(
            app.locale,
            "提示：[L] 切换中/英能力文本，[Ctrl+R] 实时热重载磁盘 .px，[S] 切换 4×2 网格",
            "Tip: [L] Toggle ZH/EN, [Ctrl+R] Hot-reload disk .px, [S] 4x2 Grid view",
        ),
        Style::default().fg(th.text_dim),
    )));

    frame.render_widget(Paragraph::new(info_lines).wrap(Wrap { trim: true }), v[1]);
}

/// Strictly uniform 4x2 paginated gallery grid (integer-divided cell sizes + centered, zero Ratio).
fn render_gallery_grid(frame: &mut Frame, app: &mut App, area: Rect, card_ids: &[CardId]) {
    let th = app.theme.palette();
    let cell_w = area.width / 4;
    let cell_h = area.height / 2;
    if cell_w < 6 || cell_h < 4 || card_ids.is_empty() {
        return;
    }

    let page_base = (app.gallery_index.min(card_ids.len() - 1) / 8) * 8;

    let grid_w = cell_w * 4;
    let grid_h = cell_h * 2;
    let ox = area.x + area.width.saturating_sub(grid_w) / 2;
    let oy = area.y + area.height.saturating_sub(grid_h) / 2;
    let grid_rect = Rect::new(ox, oy, grid_w, grid_h);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(cell_h), Constraint::Length(cell_h)])
        .split(grid_rect);

    for (gy, &row_rect) in rows.iter().enumerate() {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(cell_w),
                Constraint::Length(cell_w),
                Constraint::Length(cell_w),
                Constraint::Length(cell_w),
            ])
            .split(row_rect);

        for (gx, &rect) in cols.iter().enumerate() {
            let slot_idx = gy * 4 + gx;
            let global_idx = page_base + slot_idx;
            app.hit_map.gallery_items.push(rect);

            let Some(&card_id) = card_ids.get(global_idx) else {
                let empty_block = Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .border_style(Style::default().fg(th.border_subtle))
                    .style(Style::default().bg(th.panel_bg));
                frame.render_widget(empty_block, rect);
                continue;
            };
            let Some(def) = app.card_def(card_id) else {
                continue;
            };
            let sprite = app.sprites.resolve(def);

            let selected = global_idx == app.gallery_index;
            let tile_bg = if selected {
                th.select_bg
            } else {
                th.card_matte
            };
            let block = Block::default()
                .borders(Borders::ALL)
                .border_type(if selected {
                    BorderType::Double
                } else {
                    BorderType::Rounded
                })
                .border_style(Style::default().fg(if selected {
                    th.border_focus
                } else {
                    th.border
                }))
                .style(Style::default().bg(tile_bg))
                .title(format!(" #{:03} {} ", def.id, app.card_name(def.id)));
            let inner = block.inner(rect);
            frame.render_widget(block, rect);

            if inner.width == 0 || inner.height == 0 {
                continue;
            }

            let sz = if inner.width >= 20 && inner.height >= 11 {
                SpriteSize::Detail24
            } else {
                SpriteSize::Mini12
            };
            let sprite_h = inner.height.saturating_sub(1);
            let sprite_area = Rect {
                x: inner.x,
                y: inner.y,
                width: inner.width,
                height: sprite_h,
            };
            render_sprite_on_bg(
                frame.buffer_mut(),
                sprite_area,
                &sprite,
                sz,
                app.graphics,
                app.backdrop,
                Some(tile_bg),
                &def.short_name,
            );

            if inner.height >= 2 {
                let foot = format!(
                    "{} · {} P:{}",
                    sprite.origin.badge_zh(),
                    cost_short(def),
                    def.power
                );
                draw_centered_text(
                    frame.buffer_mut(),
                    inner,
                    inner.y + inner.height - 1,
                    &foot,
                    Style::default()
                        .fg(if selected {
                            th.select_fg
                        } else {
                            th.text_muted
                        })
                        .bg(tile_bg),
                );
            }
        }
    }
}
