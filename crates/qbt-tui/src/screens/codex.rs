// SPDX-License-Identifier: GPL-3.0-only
//! 166-card Codex & 15-card Deck Builder screen:
//! - Left: live-searchable & filterable 166-card catalog (`R1/R2/R3/REP/Std/Leg/Tok`, `/` search)
//! - Middle: 15-card custom deck editor, live legality validation, rank curve histogram,
//!   `QBC1-` export (with OSC 52 clipboard) / import modal, and one-click match launch
//! - Right: 24x24 pixel portrait + 5x5 pattern + dynamic AST abilities + `[T]` parent<->token jump.

use crate::app::{App, CodexFilter, CodexFocus, CodexInputMode};
use crate::renderer::halfblock::{SpriteSize, render_sprite_on_bg};
use crate::storage::{ActiveDeckRef, CUSTOM_DECK_SLOTS, MAX_DECK_NAME_CHARS};
use crate::ui::render_status_bar;
use crate::widgets::{
    card_ability_lines, cost_label, cost_short, draw_centered_text, pattern5x5::render_pattern_5x5,
    tr, tr4, truncate_ellipsis, truncate_width,
};
use qbt_core::{
    CardId, DECK_SIZE, Locale, Placement, Player, Rarity, SynergyArchetype,
    analyze_deck_curve_with_catalog, analyze_deck_synergy, card_unlock_sources,
    derived_tokens_for_card_with_catalog, encode_deck_code_with_catalog, localized_placement_help,
    localized_rarity, parent_cards_for_token_with_catalog, validate_deck,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
};
use unicode_width::UnicodeWidthStr;

pub fn render_codex(frame: &mut Frame, app: &mut App, area: Rect) {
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

    app.hit_map.collection_tabs.clear();
    app.hit_map.codex_slot_tabs.clear();
    app.hit_map.codex_catalog_rows.clear();
    app.hit_map.codex_deck_rows.clear();
    app.hit_map.codex_filter_tabs.clear();
    app.hit_map.codex_synergy_tabs.clear();
    app.hit_map.codex_btn_play = None;
    app.hit_map.codex_btn_copy = None;
    app.hit_map.codex_btn_import = None;
    app.hit_map.codex_btn_rename = None;
    app.hit_map.codex_btn_preset = None;
    app.hit_map.codex_btn_token = None;
    app.hit_map.codex_btn_career_toggle = None;

    render_codex_header(frame, app, root[0], compact);

    let (cat_w, deck_w): (u16, u16) = if area.width >= 146 {
        (40, 42)
    } else if area.width >= 118 {
        (34, 38)
    } else if area.width >= 96 {
        (29, 32)
    } else {
        (26, 26)
    };

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(cat_w),
            Constraint::Length(deck_w),
            Constraint::Min(24),
        ])
        .split(root[1]);

    render_catalog_pane(frame, app, cols[0]);
    render_deck_builder_pane(frame, app, cols[1], compact);
    render_codex_inspector(frame, app, cols[2], compact);

    if app.codex_input_mode == CodexInputMode::ImportCode {
        render_import_modal(frame, app, root[1]);
    } else if app.codex_input_mode == CodexInputMode::RenameDeck {
        render_rename_modal(frame, app, root[1]);
    }

    render_status_bar(frame, app, root[2]);
}

fn render_codex_header(frame: &mut Frame, app: &mut App, area: Rect, compact: bool) {
    let th = app.theme.palette();
    let inner = if compact {
        area
    } else {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(th.border))
            .style(Style::default().bg(th.panel_bg))
            .title(tr4(
                app.locale,
                " 牌组工坊 & 166 卡图鉴 ",
                " 牌組工坊 & 166 卡圖鑑 ",
                " Decks & 166-Card Codex ",
                " デッキ工房 & 全166枚図鑑 ",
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
    let right_limit = inner.x + inner.width;

    // Unified Dual-Tab Switcher: [牌组与图鉴] <-> [166 像素鉴赏台]
    let tab_codex = tr4(
        app.locale,
        " ▸ 牌组与图鉴 ",
        " ▸ 牌組與圖鑑 ",
        " ▸ Codex ",
        " ▸ 図鑑 ",
    );
    let gp_hdr = app.glyphs().is_gamepad();
    let tab_gallery = if gp_hdr {
        tr4(
            app.locale,
            " 像素鉴赏台 ",
            " 像素鑑賞台 ",
            " Gallery ",
            " ギャラリー ",
        )
    } else {
        tr4(
            app.locale,
            " [G]像素鉴赏台 ",
            " [G]像素鑑賞台 ",
            " [G]Gallery ",
            " [G]ギャラリー ",
        )
    };
    let cw0 = (tab_codex.width() as u16).min(right_limit.saturating_sub(x));
    if cw0 > 0 {
        let r0 = Rect::new(x, y, cw0, 1);
        app.hit_map
            .collection_tabs
            .push((crate::app::ScreenMode::Codex, r0));
        frame.buffer_mut().set_string(
            x,
            y,
            truncate_width(tab_codex, cw0 as usize),
            Style::default()
                .fg(th.select_fg)
                .bg(th.select_bg)
                .add_modifier(Modifier::BOLD),
        );
        x = x.saturating_add(cw0);
    }
    let cw1 = (tab_gallery.width() as u16).min(right_limit.saturating_sub(x));
    if cw1 > 0 {
        let r1 = Rect::new(x, y, cw1, 1);
        app.hit_map
            .collection_tabs
            .push((crate::app::ScreenMode::Gallery, r1));
        frame.buffer_mut().set_string(
            x,
            y,
            truncate_width(tab_gallery, cw1 as usize),
            Style::default().fg(th.text_muted),
        );
        x = x.saturating_add(cw1 + 1);
    }

    // Prominent clickable Career Pool <-> Free Pool toggle pill at left edge of header
    let wide_pill = inner.width >= 106;
    let pool_chip = if app.career_mode {
        if wide_pill {
            tr4(
                app.locale,
                "[Tab] ★生涯卡池(收集锁)",
                "[Tab] ★生涯卡池(收集鎖)",
                "[Tab] ★CAREER POOL(Locked)",
                "[Tab] ★キャリア(制限有)",
            )
        } else {
            tr4(
                app.locale,
                "[Tab]★生涯(锁)",
                "[Tab]★生涯(鎖)",
                "[Tab]★CAREER",
                "[Tab]★キャリア",
            )
        }
    } else if wide_pill {
        tr4(
            app.locale,
            "[Tab] 自由卡池(全卡开放)",
            "[Tab] 自由卡池(全卡開放)",
            "[Tab] FREE POOL(All Open)",
            "[Tab] フリー(全解放)",
        )
    } else {
        tr4(
            app.locale,
            "[Tab]自由(全开)",
            "[Tab]自由(全開)",
            "[Tab]FREE(All)",
            "[Tab]フリー(全)",
        )
    };
    let chip_w = (pool_chip.width() as u16).min(right_limit.saturating_sub(x));
    if chip_w > 0 {
        let chip_style = if app.career_mode {
            Style::default()
                .fg(th.select_fg)
                .bg(th.select_bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(th.p1)
                .bg(th.card_matte)
                .add_modifier(Modifier::BOLD)
        };
        frame
            .buffer_mut()
            .set_string(x, y, truncate_width(pool_chip, chip_w as usize), chip_style);
        app.hit_map.codex_btn_career_toggle = Some(Rect::new(x, y, chip_w, 1));
        x = x.saturating_add(chip_w + 1);
    }

    // Render clickable filter tabs
    for filter in CodexFilter::ALL {
        let active = app.codex_filter == filter;
        let text = if active {
            format!("[{}]", filter.label(app.locale))
        } else {
            format!(" {} ", filter.label(app.locale))
        };
        let w = text.width() as u16;
        if x + w + 12 > right_limit {
            break;
        }
        let style = if active {
            Style::default()
                .fg(th.border_focus)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(th.text_muted)
        };
        frame.buffer_mut().set_string(x, y, &text, style);
        app.hit_map
            .codex_filter_tabs
            .push((filter, Rect::new(x, y, w, 1)));
        x += w;
    }

    // Live search field on right side of filter bar
    if x + 6 < right_limit {
        let rem = (right_limit - x) as usize;
        let cursor = if app.codex_input_mode == CodexInputMode::Search {
            "_"
        } else {
            ""
        };
        let search_txt =
            if app.codex_search.is_empty() && app.codex_input_mode != CodexInputMode::Search {
                tr4(
                    app.locale,
                    " │ [/]搜索名称/编号",
                    " │ [/]搜尋名稱/編號",
                    " │ [/]Search ID/Name",
                    " │ [/]番号/名前検索",
                )
                .to_string()
            } else {
                format!(" │ /{}{cursor}", app.codex_search)
            };
        let style = if app.codex_input_mode == CodexInputMode::Search {
            Style::default().fg(th.p1).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(th.text_muted)
        };
        frame
            .buffer_mut()
            .set_string(x, y, truncate_width(&search_txt, rem), style);
    }
}

fn render_catalog_pane(frame: &mut Frame, app: &mut App, area: Rect) {
    let th = app.theme.palette();
    let ids = app.codex_filtered_ids();
    let focused = app.codex_focus == CodexFocus::Catalog;
    let title = match app.locale {
        Locale::ZhCn => format!(
            " 卡牌图鉴·{} ({}/{}) ",
            if app.career_mode {
                "生涯"
            } else {
                "全开放"
            },
            ids.len(),
            app.catalog.len()
        ),
        Locale::ZhTw => format!(
            " 卡牌圖鑑·{} ({}/{}) ",
            if app.career_mode {
                "生涯"
            } else {
                "全開放"
            },
            ids.len(),
            app.catalog.len()
        ),
        Locale::En => format!(
            " Catalog · {} ({}/{}) ",
            if app.career_mode { "Career" } else { "Free" },
            ids.len(),
            app.catalog.len()
        ),
        Locale::Ja => format!(
            " 図鑑・{} ({}/{}) ",
            if app.career_mode {
                "制限"
            } else {
                "全解放"
            },
            ids.len(),
            app.catalog.len()
        ),
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(if focused {
            BorderType::Double
        } else {
            BorderType::Plain
        })
        .border_style(Style::default().fg(if focused { th.border_focus } else { th.border }))
        .style(Style::default().bg(th.panel_bg))
        .title(title);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    // Top 1-row clickable Synergy Lens strip (`[Y]` All / Destroy / Enhance / Enfeeble / Replace / Swarm)
    let list_area = if inner.height >= 4 {
        let syn_rect = Rect::new(inner.x, inner.y, inner.width, 1);
        render_synergy_lens_bar(frame, app, syn_rect);
        Rect::new(inner.x, inner.y + 1, inner.width, inner.height - 1)
    } else {
        inner
    };

    if ids.is_empty() {
        frame.render_widget(
            Paragraph::new(tr4(
                app.locale,
                "无匹配卡牌（按 [/]、[F] 或 [Y] 重置筛选）",
                "無匹配卡牌（按 [/]、[F] 或 [Y] 重置篩選）",
                "No matching cards ([/], [F], or [Y] to reset)",
                "該当なし（[/]・[F]・[Y] で絞込解除）",
            ))
            .style(Style::default().fg(th.text_dim))
            .wrap(Wrap { trim: true }),
            list_area,
        );
        return;
    }

    let visible = list_area.height as usize;
    let cursor = app.codex_catalog_cursor.min(ids.len() - 1);
    let scroll_start = if cursor >= visible {
        cursor + 1 - visible
    } else {
        0
    };
    let career_col = if app.career_mode {
        Some(app.career_collection())
    } else {
        None
    };

    for (row_idx, (idx, &card_id)) in ids
        .iter()
        .enumerate()
        .skip(scroll_start)
        .take(visible)
        .enumerate()
    {
        let y = list_area.y + row_idx as u16;
        let row_rect = Rect::new(list_area.x, y, list_area.width, 1);
        app.hit_map.codex_catalog_rows.push((card_id, row_rect));

        let Some(def) = app.card_def(card_id) else {
            continue;
        };
        let is_selected = idx == cursor;
        let in_deck = app
            .current_codex_deck()
            .iter()
            .filter(|&&c| c == card_id)
            .count();
        let owned_cap = match def.rarity {
            Rarity::Legendary => 1u8,
            Rarity::Standard => 2u8,
            Rarity::Token => 0u8,
        };
        let owned_n = career_col.as_ref().map(|c| c.owned(card_id));
        let career_locked = app.career_mode && owned_cap > 0 && owned_n.is_some_and(|n| n == 0);

        let marker = if is_selected && focused {
            "▶"
        } else if is_selected {
            "▸"
        } else {
            " "
        };
        let px_dot = if career_locked {
            "×"
        } else if app.sprites.has_px(card_id) {
            "●"
        } else {
            "·"
        };
        let copy_tag = if in_deck > 0 {
            format!(" ×{in_deck}")
        } else if let Some(n) = owned_n
            && owned_cap > 0
        {
            format!(" {n}/{owned_cap}")
        } else {
            String::new()
        };

        let cost_str = cost_short(def);
        let prefix = format!(
            "{marker}{px_dot}#{:03} {cost_str:<2} P{:<2} ",
            def.id, def.power
        );
        let prefix_w = prefix.width();
        let suffix_w = copy_tag.width();
        let name_budget = (inner.width as usize).saturating_sub(prefix_w + suffix_w);
        let name = truncate_ellipsis(&app.card_name(card_id), name_budget);

        let row_bg = if is_selected && focused {
            th.select_bg
        } else {
            th.panel_bg
        };
        let name_color = if is_selected && focused {
            th.select_fg
        } else if is_selected {
            th.border_focus
        } else if career_locked {
            th.text_dim
        } else {
            match def.rarity {
                Rarity::Legendary => th.replace_badge,
                Rarity::Token => th.accent_alt,
                Rarity::Standard => th.text,
            }
        };
        let suffix_color = if is_selected && focused {
            th.select_fg
        } else if in_deck > 0 {
            th.positive
        } else if career_locked {
            th.text_dim
        } else {
            th.p1
        };

        let line = Line::from(vec![
            Span::styled(
                prefix,
                Style::default()
                    .fg(if is_selected && focused {
                        th.select_fg
                    } else if is_selected {
                        th.border_focus
                    } else if def.placement == Placement::Replace {
                        th.replace_badge
                    } else {
                        th.text_muted
                    })
                    .bg(row_bg),
            ),
            Span::styled(
                name,
                Style::default()
                    .fg(name_color)
                    .bg(row_bg)
                    .add_modifier(if is_selected {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
            Span::styled(
                copy_tag,
                Style::default()
                    .fg(suffix_color)
                    .bg(row_bg)
                    .add_modifier(if in_deck > 0 {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
        ]);
        frame.render_widget(
            Paragraph::new(line).style(Style::default().bg(row_bg)),
            row_rect,
        );
    }
}

fn render_deck_builder_pane(frame: &mut Frame, app: &mut App, area: Rect, compact: bool) {
    let th = app.theme.palette();
    let focused = app.codex_focus == CodexFocus::Deck;
    let slot_idx = app.codex_slot.min(CUSTOM_DECK_SLOTS - 1);
    let deck_cards = app.current_codex_deck().to_vec();
    let deck_name = app.current_codex_deck_name().to_string();
    let is_valid = validate_deck(&deck_cards, app.catalog).is_ok();
    let is_equipped = app.active_deck == ActiveDeckRef::Custom(slot_idx);
    let status_tag = if is_valid {
        tr(app.locale, "合法", "VALID")
    } else {
        tr(app.locale, "未满", "WIP")
    };
    let equipped_tag = if is_equipped { " ★" } else { "" };
    let title = format!(
        " #{slot_num} {deck_name} ({}/{DECK_SIZE}·{status_tag}{equipped_tag}) ",
        deck_cards.len(),
        slot_num = slot_idx + 1,
    );

    let outer = Block::default()
        .borders(Borders::ALL)
        .border_type(if focused {
            BorderType::Double
        } else {
            BorderType::Plain
        })
        .border_style(Style::default().fg(if focused {
            th.border_focus
        } else if is_valid {
            th.positive
        } else {
            th.border
        }))
        .style(Style::default().bg(th.panel_bg))
        .title(truncate_width(
            &title,
            area.width.saturating_sub(2) as usize,
        ));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let slot_bar_h: u16 = if inner.height >= 16 { 2 } else { 1 };
    let curve_h: u16 = if compact { 6 } else { 8 };
    let footer_h: u16 = if compact { 3 } else { 5 };
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(slot_bar_h),
            Constraint::Min(3),
            Constraint::Length(curve_h),
            Constraint::Length(footer_h),
        ])
        .split(inner);

    // 0. 8-Slot Switcher Bar (`[1]..[8]`) + Rename / Copy Preset actions
    render_slot_bar(frame, app, v[0], slot_idx);

    // 1. Current custom deck list
    let grouped = app.codex_grouped_deck();
    if grouped.is_empty() {
        frame.render_widget(
            Paragraph::new(tr(
                app.locale,
                "当前槽位为空：左侧 [Enter/+] 加卡，[P] 复制官方预设，[N] 改名，或 [I] 导入 QBC1-",
                "Empty slot: [Enter/+] add card, [P] copy preset, [N] rename, or [I] import QBC1-",
            ))
            .style(Style::default().fg(th.text_dim))
            .wrap(Wrap { trim: true }),
            v[1],
        );
    } else {
        let visible = v[1].height as usize;
        let cursor = app.codex_deck_cursor.min(grouped.len() - 1);
        let scroll_start = if cursor >= visible {
            cursor + 1 - visible
        } else {
            0
        };
        for (row_idx, (idx, &(card_id, count))) in grouped
            .iter()
            .enumerate()
            .skip(scroll_start)
            .take(visible)
            .enumerate()
        {
            let y = v[1].y + row_idx as u16;
            let row_rect = Rect::new(v[1].x, y, v[1].width, 1);
            app.hit_map.codex_deck_rows.push((card_id, row_rect));

            let Some(def) = app.card_def(card_id) else {
                continue;
            };
            let is_sel = idx == cursor;
            let marker = if is_sel && focused { "▶" } else { " " };
            let text = format!(
                "{marker}×{count} {:<2} P{:<2} {}",
                cost_short(def),
                def.power,
                app.card_name(card_id)
            );
            let row_bg = if is_sel && focused {
                th.select_bg
            } else {
                th.panel_bg
            };
            let fg = if is_sel && focused {
                th.select_fg
            } else if def.rarity == Rarity::Legendary || def.placement == Placement::Replace {
                th.replace_badge
            } else {
                th.text
            };
            let style = Style::default()
                .fg(fg)
                .bg(row_bg)
                .add_modifier(if is_sel && focused {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                });
            frame.render_widget(
                Paragraph::new(truncate_ellipsis(&text, row_rect.width as usize)).style(style),
                row_rect,
            );
        }
    }

    // 2. Live Rank Curve Histogram + Real-Time 5-Archetype Synergy & Health Check
    let curve_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(th.border_subtle))
        .title(tr4(
            app.locale,
            " 曲线与流派体检 ",
            " 曲線與流派體檢 ",
            " Curve & Synergy ",
            " カーブ＆診断 ",
        ));
    let c_inner = curve_block.inner(v[2]);
    frame.render_widget(curve_block, v[2]);
    if c_inner.height > 0 && c_inner.width > 0 {
        let curve = analyze_deck_curve_with_catalog(&deck_cards, app.catalog);
        let health = analyze_deck_synergy(&deck_cards, app.catalog);
        let max_bar = (c_inner.width as usize).saturating_sub(22).clamp(4, 12);
        let bar = |cnt: usize| -> String {
            let filled = ((cnt * max_bar) / DECK_SIZE.max(1)).min(max_bar);
            let fill_ch = if cnt > 0 && filled == 0 { 1 } else { filled };
            format!("{}{}", "█".repeat(fill_ch), " ".repeat(max_bar - fill_ch))
        };
        let mut curve_lines = vec![
            Line::from(vec![
                Span::styled("R1 ", Style::default().fg(th.positive)),
                Span::styled(bar(curve.ranks.rank1), Style::default().fg(th.positive)),
                Span::styled(
                    format!(
                        " {:>2}  {} {:.1}",
                        curve.ranks.rank1,
                        tr(app.locale, "均力", "Avg"),
                        curve.avg_power
                    ),
                    Style::default().fg(th.text_muted),
                ),
            ]),
            Line::from(vec![
                Span::styled("R2 ", Style::default().fg(th.accent)),
                Span::styled(bar(curve.ranks.rank2), Style::default().fg(th.accent)),
                Span::styled(
                    format!(
                        " {:>2}  {}:{}",
                        curve.ranks.rank2,
                        tr(app.locale, "标准", "Std"),
                        curve.rarities.standard
                    ),
                    Style::default().fg(th.text_muted),
                ),
            ]),
            Line::from(vec![
                Span::styled("R3 ", Style::default().fg(th.p2)),
                Span::styled(bar(curve.ranks.rank3), Style::default().fg(th.p2)),
                Span::styled(
                    format!(
                        " {:>2}  {}:{}",
                        curve.ranks.rank3,
                        tr(app.locale, "传奇", "Leg"),
                        curve.rarities.legendary
                    ),
                    Style::default().fg(th.text_muted),
                ),
            ]),
            Line::from(vec![
                Span::styled(
                    "⇄  ",
                    Style::default()
                        .fg(th.replace_badge)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    bar(curve.ranks.replace),
                    Style::default().fg(th.replace_badge),
                ),
                Span::styled(
                    format!(
                        " {:>2}  +{} -{} ✕{}",
                        curve.ranks.replace,
                        curve.mechanics.enhance,
                        curve.mechanics.enfeeble,
                        curve.mechanics.destroy
                    ),
                    Style::default().fg(th.text_muted),
                ),
            ]),
        ];

        // Synergy badge + Health diagnostic line(s)
        let arch_badge = match health.primary_archetype {
            Some(arch) => {
                let cnt = health.archetype_counts[arch.index()];
                match app.locale {
                    Locale::ZhCn => format!("流派: {} ({cnt})", arch.label(app.locale)),
                    Locale::ZhTw => format!("流派: {} ({cnt})", arch.label(app.locale)),
                    Locale::En => format!("Synergy: {} ({cnt})", arch.label(app.locale)),
                    Locale::Ja => format!("軸: {} ({cnt})", arch.label(app.locale)),
                }
            }
            None => tr4(
                app.locale,
                "流派: 待定",
                "流派: 待定",
                "Synergy: None",
                "軸: 未定",
            )
            .to_string(),
        };
        let (health_txt, health_col) = if let Some(first_warn) = health.warnings.first() {
            let more = if health.warnings.len() > 1 {
                format!(" (+{})", health.warnings.len() - 1)
            } else {
                String::new()
            };
            (
                format!("▲ {}{more}", first_warn.message(app.locale)),
                th.border_focus,
            )
        } else {
            (
                tr4(
                    app.locale,
                    "✓ 曲线均衡 · 构筑健康",
                    "✓ 曲線均衡 · 構築健康",
                    "✓ Balanced Curve · Healthy",
                    "✓ バランス良好・安定構築",
                )
                .to_string(),
                th.positive,
            )
        };
        if c_inner.height >= 6 {
            curve_lines.push(Line::from(Span::styled(
                truncate_ellipsis(&arch_badge, c_inner.width as usize),
                Style::default()
                    .fg(th.accent_alt)
                    .add_modifier(Modifier::BOLD),
            )));
            curve_lines.push(Line::from(Span::styled(
                truncate_ellipsis(&health_txt, c_inner.width as usize),
                Style::default().fg(health_col).add_modifier(Modifier::BOLD),
            )));
        } else if c_inner.height >= 5 {
            let combined = format!("{arch_badge} │ {health_txt}");
            curve_lines.push(Line::from(Span::styled(
                truncate_ellipsis(&combined, c_inner.width as usize),
                Style::default().fg(health_col).add_modifier(Modifier::BOLD),
            )));
        }
        frame.render_widget(Paragraph::new(curve_lines), c_inner);
    }

    // 3. QBC1- Share Code + Action Buttons
    let code_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(th.border_subtle))
        .title(" QBC1- ");
    let f_inner = code_block.inner(v[3]);
    frame.render_widget(code_block, v[3]);
    if f_inner.height == 0 || f_inner.width == 0 {
        return;
    }

    let code_line = match encode_deck_code_with_catalog(&deck_cards, app.catalog) {
        Ok(code) => Line::from(Span::styled(
            truncate_width(&code, f_inner.width as usize),
            Style::default().fg(th.p1),
        )),
        Err(_) => Line::from(Span::styled(
            tr(
                app.locale,
                "编满 15 张合法卡牌后自动生成 QBC1- 分享码",
                "Complete 15 legal cards to generate QBC1- code",
            ),
            Style::default().fg(th.text_dim),
        )),
    };
    frame.render_widget(
        Paragraph::new(code_line),
        Rect::new(f_inner.x, f_inner.y, f_inner.width, 1),
    );

    if f_inner.height >= 2 {
        let btn_y = f_inner.y + 1;
        let btn_h = if f_inner.height >= 4 { 3 } else { 1 };
        let w = f_inner.width / 3;
        let r_copy = Rect::new(f_inner.x, btn_y, w, btn_h);
        let r_imp = Rect::new(f_inner.x + w, btn_y, w, btn_h);
        let r_play = Rect::new(
            f_inner.x + w * 2,
            btn_y,
            f_inner.width.saturating_sub(w * 2),
            btn_h,
        );
        app.hit_map.codex_btn_copy = Some(r_copy);
        app.hit_map.codex_btn_import = Some(r_imp);
        app.hit_map.codex_btn_play = Some(r_play);

        let play_color = if is_valid { th.positive } else { th.text_dim };
        let gp = app.glyphs().is_gamepad();
        let lbl_copy = if gp {
            tr4(app.locale, "复制码", "複製碼", "Copy", "コピー")
        } else {
            tr4(app.locale, "[C]复制", "[C]複製", "[C]Copy", "[C]出力")
        };
        let lbl_imp = if gp {
            tr4(app.locale, "导入码", "匯入碼", "Import", "読込")
        } else {
            tr4(app.locale, "[I]导入", "[I]匯入", "[I]Imp", "[I]読込")
        };
        let lbl_play = if gp {
            tr4(app.locale, "开战", "開戰", "Play", "対戦")
        } else {
            tr4(app.locale, "[S]开战", "[S]開戰", "[S]Play", "[S]対戦")
        };
        draw_codex_chip(
            frame,
            r_copy,
            lbl_copy,
            if app.hovered_codex_btn == Some(0) {
                th.border_focus
            } else {
                th.accent_alt
            },
            btn_h >= 3,
        );
        draw_codex_chip(
            frame,
            r_imp,
            lbl_imp,
            if app.hovered_codex_btn == Some(1) {
                th.border_focus
            } else {
                th.accent
            },
            btn_h >= 3,
        );
        draw_codex_chip(
            frame,
            r_play,
            lbl_play,
            if app.hovered_codex_btn == Some(2) {
                th.border_focus
            } else {
                play_color
            },
            btn_h >= 3,
        );
    }
}

fn synergy_short_label(arch: Option<SynergyArchetype>, locale: Locale) -> &'static str {
    match (arch, locale) {
        (None, Locale::ZhCn) => "全部",
        (None, Locale::ZhTw) => "全部",
        (None, Locale::En) => "All",
        (None, Locale::Ja) => "全",
        (Some(SynergyArchetype::Destroy), Locale::ZhCn) => "摧毁",
        (Some(SynergyArchetype::Destroy), Locale::ZhTw) => "摧毀",
        (Some(SynergyArchetype::Destroy), Locale::En) => "Dst",
        (Some(SynergyArchetype::Destroy), Locale::Ja) => "破壊",
        (Some(SynergyArchetype::Enhance), Locale::ZhCn) => "强化",
        (Some(SynergyArchetype::Enhance), Locale::ZhTw) => "強化",
        (Some(SynergyArchetype::Enhance), Locale::En) => "Enh",
        (Some(SynergyArchetype::Enhance), Locale::Ja) => "強化",
        (Some(SynergyArchetype::Enfeeble), Locale::ZhCn) => "弱化",
        (Some(SynergyArchetype::Enfeeble), Locale::ZhTw) => "弱化",
        (Some(SynergyArchetype::Enfeeble), Locale::En) => "Enf",
        (Some(SynergyArchetype::Enfeeble), Locale::Ja) => "弱体",
        (Some(SynergyArchetype::Replace), Locale::ZhCn) => "替换",
        (Some(SynergyArchetype::Replace), Locale::ZhTw) => "替換",
        (Some(SynergyArchetype::Replace), Locale::En) => "Rep",
        (Some(SynergyArchetype::Replace), Locale::Ja) => "入替",
        (Some(SynergyArchetype::Swarm), Locale::ZhCn) => "铺场",
        (Some(SynergyArchetype::Swarm), Locale::ZhTw) => "鋪場",
        (Some(SynergyArchetype::Swarm), Locale::En) => "Swm",
        (Some(SynergyArchetype::Swarm), Locale::Ja) => "展開",
    }
}

fn render_synergy_lens_bar(frame: &mut Frame, app: &mut App, area: Rect) {
    let th = app.theme.palette();
    let gp = app.glyphs().is_gamepad();
    let mut x = area.x;
    let right = area.x + area.width;
    if !gp && area.width >= 26 {
        let prefix = "[Y]";
        frame.buffer_mut().set_string(
            x,
            area.y,
            prefix,
            Style::default()
                .fg(th.border_focus)
                .add_modifier(Modifier::BOLD),
        );
        x = x.saturating_add(prefix.width() as u16 + 1);
    }
    let options: [Option<SynergyArchetype>; 6] = [
        None,
        Some(SynergyArchetype::Destroy),
        Some(SynergyArchetype::Enhance),
        Some(SynergyArchetype::Enfeeble),
        Some(SynergyArchetype::Replace),
        Some(SynergyArchetype::Swarm),
    ];
    for opt in options {
        let active = app.codex_synergy == opt;
        let hovered = app.hovered_codex_synergy == Some(opt) && !active;
        let lbl = synergy_short_label(opt, app.locale);
        let text = if active {
            format!("▸{lbl}")
        } else {
            lbl.to_string()
        };
        let w = text.width() as u16;
        if x + w > right {
            break;
        }
        let rect = Rect::new(x, area.y, w, 1);
        app.hit_map.codex_synergy_tabs.push((opt, rect));
        let style = if active {
            Style::default()
                .fg(th.select_fg)
                .bg(th.select_bg)
                .add_modifier(Modifier::BOLD)
        } else if hovered {
            Style::default()
                .fg(th.border_focus)
                .bg(th.card_matte)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(th.text_muted)
        };
        frame.buffer_mut().set_string(x, area.y, &text, style);
        x = x.saturating_add(w + 1);
    }
}

fn render_slot_bar(frame: &mut Frame, app: &mut App, area: Rect, active_slot: usize) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let th = app.theme.palette();
    let wide = area.width >= 32;
    let mut x = area.x;
    let right_limit = area.x + area.width;
    for slot in 0..CUSTOM_DECK_SLOTS {
        let valid = app.deck_is_valid(ActiveDeckRef::Custom(slot));
        let is_cur = slot == active_slot;
        let is_eq = app.active_deck == ActiveDeckRef::Custom(slot);
        let chip = if wide {
            let dot = if is_eq {
                "★"
            } else if valid {
                "●"
            } else {
                "·"
            };
            format!("[{}{dot}]", slot + 1)
        } else if is_cur {
            format!("[{}]", slot + 1)
        } else {
            format!(" {} ", slot + 1)
        };
        let w = chip.width() as u16;
        if x + w > right_limit {
            break;
        }
        let style = if is_cur {
            Style::default()
                .fg(th.select_fg)
                .bg(th.select_bg)
                .add_modifier(Modifier::BOLD)
        } else if valid {
            Style::default().fg(th.positive)
        } else {
            Style::default().fg(th.text_dim)
        };
        frame.buffer_mut().set_string(x, area.y, &chip, style);
        app.hit_map
            .codex_slot_tabs
            .push((slot, Rect::new(x, area.y, w, 1)));
        x += w;
    }

    if area.height >= 2 {
        let y2 = area.y + 1;
        let half = area.width / 2;
        let r_rename = Rect::new(area.x, y2, half, 1);
        let r_preset = Rect::new(area.x + half, y2, area.width.saturating_sub(half), 1);
        app.hit_map.codex_btn_rename = Some(r_rename);
        app.hit_map.codex_btn_preset = Some(r_preset);
        let gp = app.glyphs().is_gamepad();
        let rename_lbl = if gp {
            tr4(
                app.locale,
                "改名 / 出战",
                "改名 / 出戰",
                "Name / Use",
                "名前/装備",
            )
        } else if area.width >= 30 {
            tr4(
                app.locale,
                "[N]改名 [U]出战",
                "[N]改名 [U]出戰",
                "[N]Name [U]Equip",
                "[N]名 [U]装備",
            )
        } else {
            tr4(app.locale, "[N]改名", "[N]改名", "[N]Name", "[N]名前")
        };
        let preset_lbl = if gp {
            tr4(
                app.locale,
                "预设 / 清空",
                "預設 / 清空",
                "Preset/Clr",
                "雛形/消去",
            )
        } else if area.width >= 32 {
            tr4(
                app.locale,
                "[P]复制预设 [X]清空",
                "[P]複製預設 [X]清空",
                "[P]Preset [X]Clr",
                "[P]雛形 [X]消去",
            )
        } else {
            tr4(
                app.locale,
                "[P]复制预设",
                "[P]複製預設",
                "[P]Preset",
                "[P]雛形",
            )
        };
        frame.buffer_mut().set_string(
            r_rename.x,
            y2,
            truncate_width(rename_lbl, r_rename.width as usize),
            Style::default().fg(th.p1),
        );
        frame.buffer_mut().set_string(
            r_preset.x,
            y2,
            truncate_width(preset_lbl, r_preset.width as usize),
            Style::default().fg(th.accent),
        );
    }
}

fn draw_codex_chip(frame: &mut Frame, rect: Rect, label: &str, color: Color, framed: bool) {
    if rect.width == 0 || rect.height == 0 {
        return;
    }
    if framed {
        let b = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(color));
        let inner = b.inner(rect);
        frame.render_widget(b, rect);
        draw_centered_text(
            frame.buffer_mut(),
            inner,
            inner.y,
            label,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        );
    } else {
        draw_centered_text(
            frame.buffer_mut(),
            rect,
            rect.y,
            label,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        );
    }
}

fn render_codex_inspector(frame: &mut Frame, app: &mut App, area: Rect, compact: bool) {
    let th = app.theme.palette();
    let card_id = app.codex_selected_card_id();
    let card = card_id.and_then(|id| app.card_def(id));
    let title = match card {
        Some(c) => {
            let tag = if app.sprites.has_px(c.id) {
                ".px"
            } else {
                tr(app.locale, "徽章", "Emb")
            };
            format!(" #{:03} {} [{tag}] ", c.id, app.card_name(c.id))
        }
        None => tr(app.locale, " 卡牌详情 ", " Card Detail ").into(),
    };

    let outer = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(th.border))
        .style(Style::default().bg(th.panel_bg))
        .title(title);
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }
    let Some(def) = card else {
        return;
    };

    let sprite = app.sprites.resolve(def);
    let is_v2_detail_32 = sprite.detail.height > 24;
    let hero_h: u16 = if !compact && is_v2_detail_32 && inner.width >= 46 && inner.height >= 28 {
        17
    } else if !compact && inner.width >= 37 && inner.height >= 24 {
        13
    } else if inner.width >= 26 && inner.height >= 18 {
        7
    } else {
        6
    };
    let lineage_h: u16 = if inner.height >= 20 { 4 } else { 3 };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(hero_h),
            Constraint::Min(5),
            Constraint::Length(lineage_h),
        ])
        .split(inner);

    // 1. Portrait + 5x5 Pattern
    if hero_h == 17 || hero_h == 13 || hero_h == 7 {
        let is_detail = hero_h >= 13;
        let spr_h: u16 = if hero_h == 17 {
            16
        } else if hero_h == 13 {
            12
        } else {
            6
        };
        let spr_w: u16 = if hero_h == 17 {
            34.min(chunks[0].width.saturating_sub(12))
        } else if hero_h == 13 {
            if chunks[0].width >= 44 { 26 } else { 24 }
        } else {
            13
        };
        let gap: u16 = if chunks[0].width >= spr_w + 12 { 1 } else { 0 };
        let h_split = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(spr_w),
                Constraint::Length(gap),
                Constraint::Min(10),
            ])
            .split(Rect::new(chunks[0].x, chunks[0].y, chunks[0].width, spr_h));

        render_sprite_on_bg(
            frame.buffer_mut(),
            h_split[0],
            &sprite,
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
    } else {
        render_pattern_5x5(frame, chunks[0], def, Player::P1, &th);
    }

    // 2. Bilingual Nameplate + Placement Help + Dynamic AST Abilities
    let rarity_color = match def.rarity {
        Rarity::Legendary => th.replace_badge,
        Rarity::Token => th.accent_alt,
        Rarity::Standard => th.text_muted,
    };
    let cost_color = if def.placement == Placement::Replace {
        th.replace_badge
    } else {
        th.accent
    };
    let mut meta_lines = vec![
        Line::from(vec![
            Span::styled(
                app.card_name(def.id),
                Style::default().fg(th.text).add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(
                match app.locale {
                    Locale::ZhCn | Locale::ZhTw | Locale::Ja => def.name.as_str(),
                    Locale::En => def.name_zh.as_str(),
                },
                Style::default().fg(th.text_muted),
            ),
        ]),
        Line::from(vec![
            Span::styled(
                format!("[{}]", localized_rarity(def.rarity, app.locale)),
                Style::default()
                    .fg(rarity_color)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" │ ", Style::default().fg(th.border_subtle)),
            Span::styled(cost_label(def, app.locale), Style::default().fg(cost_color)),
            Span::styled(" │ ", Style::default().fg(th.border_subtle)),
            Span::styled(
                format!("PWR {}", def.power),
                Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
            ),
        ]),
    ];

    for ab in card_ability_lines(def, app.catalog, app.locale) {
        meta_lines.push(Line::from(Span::styled(ab, Style::default().fg(th.p1))));
    }
    // Career Mode ownership & deterministic unlock sources (`card_unlock_sources`)
    let sources = card_unlock_sources(def.id);
    if !sources.is_empty() {
        let cap = match def.rarity {
            Rarity::Legendary => 1u8,
            Rarity::Standard => 2u8,
            Rarity::Token => 0u8,
        };
        let owned = app.career_collection().owned(def.id);
        let own_label = if app.career_mode {
            match app.locale {
                Locale::ZhCn => format!("生涯拥有 {owned}/{cap} · 来源: "),
                Locale::ZhTw => format!("生涯擁有 {owned}/{cap} · 來源: "),
                Locale::En => format!("Owned {owned}/{cap} · From: "),
                Locale::Ja => format!("所持 {owned}/{cap} · 入手: "),
            }
        } else {
            match app.locale {
                Locale::ZhCn => format!("自由开放 ({cap}/{cap}) · 生涯来源: "),
                Locale::ZhTw => format!("自由開放 ({cap}/{cap}) · 生涯來源: "),
                Locale::En => format!("Free Open ({cap}/{cap}) · Career: "),
                Locale::Ja => format!("フリー解放 ({cap}/{cap}) · 入手: "),
            }
        };
        let src_text: Vec<String> = sources
            .iter()
            .take(2)
            .map(|s| app.format_unlock_source(s))
            .collect();
        meta_lines.push(Line::from(vec![
            Span::styled(
                own_label,
                Style::default()
                    .fg(if !app.career_mode {
                        th.p1
                    } else if owned > 0 {
                        th.positive
                    } else {
                        th.accent
                    })
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(src_text.join(" / "), Style::default().fg(th.text_muted)),
        ]));
    }
    if chunks[1].height >= 7 {
        meta_lines.push(Line::from(Span::styled(
            localized_placement_help(def, app.locale),
            Style::default().fg(th.text_dim),
        )));
    }
    frame.render_widget(
        Paragraph::new(meta_lines).wrap(Wrap { trim: true }),
        chunks[1],
    );

    // 3. Parent <-> Derived Token Lineage Box (`[T]` jump!)
    let derived = derived_tokens_for_card_with_catalog(def.id, app.catalog);
    let parents = parent_cards_for_token_with_catalog(def.id, app.catalog);
    let has_link = !derived.is_empty() || !parents.is_empty();

    let lin_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(if has_link {
            th.border_focus
        } else {
            th.border_subtle
        }))
        .title(if has_link {
            tr(
                app.locale,
                " 母牌↔衍生牌 [T]一键跳转 ",
                " Parent<->Token [T] Jump ",
            )
        } else {
            tr(app.locale, " 衍生关联 ", " Token Links ")
        });
    let l_inner = lin_block.inner(chunks[2]);
    frame.render_widget(lin_block, chunks[2]);
    if has_link {
        app.hit_map.codex_btn_token = Some(chunks[2]);
    }

    let format_id_list = |ids: &[CardId]| -> String {
        ids.iter()
            .map(|&id| format!("#{id:03} {}", app.card_name(id)))
            .collect::<Vec<_>>()
            .join(", ")
    };

    let lin_lines = if !derived.is_empty() {
        vec![Line::from(vec![
            Span::styled(
                tr(app.locale, "→ 衍生: ", "-> Tokens: "),
                Style::default()
                    .fg(th.border_focus)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(format_id_list(&derived), Style::default().fg(th.accent_alt)),
        ])]
    } else if !parents.is_empty() {
        vec![Line::from(vec![
            Span::styled(
                tr(app.locale, "← 母牌: ", "<- Parents: "),
                Style::default()
                    .fg(th.border_focus)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(format_id_list(&parents), Style::default().fg(th.text)),
        ])]
    } else {
        vec![Line::from(Span::styled(
            tr(
                app.locale,
                "无母牌或衍生牌关联",
                "No linked parent or token cards",
            ),
            Style::default().fg(th.text_dim),
        ))]
    };
    frame.render_widget(Paragraph::new(lin_lines).wrap(Wrap { trim: true }), l_inner);
}

fn render_import_modal(frame: &mut Frame, app: &App, area: Rect) {
    let th = app.theme.palette();
    let modal_w = area.width.saturating_sub(6).clamp(44, 62);
    let modal_h = 7_u16.min(area.height.saturating_sub(2));
    if modal_w < 38 || modal_h < 6 {
        return;
    }
    let mx = area.x + area.width.saturating_sub(modal_w) / 2;
    let my = area.y + area.height.saturating_sub(modal_h) / 2;
    let modal = Rect::new(mx, my, modal_w, modal_h);

    frame.render_widget(Clear, modal);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(th.border_focus))
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .title(tr(
            app.locale,
            " 导入 QBC1- 牌组分享码 ",
            " Import QBC1- Deck Code ",
        ));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);

    let lines = vec![
        Line::from(Span::styled(
            tr(
                app.locale,
                "粘贴或输入 38 位 QBC1-... 分享码：",
                "Paste or type 38-char QBC1-... share code:",
            ),
            Style::default().fg(th.text_muted),
        )),
        Line::from(""),
        Line::from(Span::styled(
            format!("> {}_", app.codex_import_buf),
            Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            app.glyphs().format_inline_keys(tr4(
                app.locale,
                "[Enter] 确认导入   [Esc] 取消",
                "[Enter] 確認匯入   [Esc] 取消",
                "[Enter] Import   [Esc] Cancel",
                "[Enter] 読込   [Esc] キャンセル",
            )),
            Style::default().fg(th.text_dim),
        )),
    ];
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_rename_modal(frame: &mut Frame, app: &App, area: Rect) {
    let th = app.theme.palette();
    let modal_w = area.width.saturating_sub(6).clamp(40, 56);
    let modal_h = 7_u16.min(area.height.saturating_sub(2));
    if modal_w < 36 || modal_h < 6 {
        return;
    }
    let mx = area.x + area.width.saturating_sub(modal_w) / 2;
    let my = area.y + area.height.saturating_sub(modal_h) / 2;
    let modal = Rect::new(mx, my, modal_w, modal_h);

    frame.render_widget(Clear, modal);
    let slot_num = app.codex_slot + 1;
    let title = match app.locale {
        Locale::ZhCn => format!(" 重命名自建牌组槽位 #{slot_num} "),
        Locale::ZhTw => format!(" 重新命名自建牌組槽位 #{slot_num} "),
        Locale::En => format!(" Rename Custom Deck Slot #{slot_num} "),
        Locale::Ja => format!(" 自作デッキ枠 #{slot_num} の名前変更 "),
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(th.border_focus))
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .title(title);
    let inner = block.inner(modal);
    frame.render_widget(block, modal);

    let len = app.codex_rename_buf.chars().count();
    let lines = vec![
        Line::from(Span::styled(
            match app.locale {
                Locale::ZhCn => {
                    format!("输入牌组名称（最多 {MAX_DECK_NAME_CHARS} 字，当前 {len}）：")
                }
                Locale::ZhTw => {
                    format!("輸入牌組名稱（最多 {MAX_DECK_NAME_CHARS} 字，目前 {len}）：")
                }
                Locale::En => {
                    format!("Deck name (max {MAX_DECK_NAME_CHARS} chars, current {len}):")
                }
                Locale::Ja => {
                    format!("デッキ名を入力（最大 {MAX_DECK_NAME_CHARS} 文字・現在 {len}）：")
                }
            },
            Style::default().fg(th.text_muted),
        )),
        Line::from(""),
        Line::from(Span::styled(
            format!("> {}_", app.codex_rename_buf),
            Style::default()
                .fg(th.border_focus)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            app.glyphs().format_inline_keys(tr4(
                app.locale,
                "[Enter] 保存名称   [Esc] 取消",
                "[Enter] 儲存名稱   [Esc] 取消",
                "[Enter] Save Name   [Esc] Cancel",
                "[Enter] 保存   [Esc] キャンセル",
            )),
            Style::default().fg(th.text_dim),
        )),
    ];
    frame.render_widget(Paragraph::new(lines), inner);
}
