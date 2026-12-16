// SPDX-License-Identifier: GPL-3.0-only
//! Tactile hand card dock with Balatrust-style upward lift on selected/focused cards,
//! uniform card widths, Windows-Terminal-safe badges, and 80x24 compact fallback.

use crate::app::{App, PlayInputState};
use crate::widgets::{
    card_ability_inline, cost_short, draw_centered_text, tr4, truncate_ellipsis, truncate_width,
};
use qbt_core::{Locale, Placement, Player, Rarity, localized_rarity};
use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};

const MAX_CARD_W: u16 = 18;

pub fn render_hand(frame: &mut Frame, app: &mut App, area: Rect, compact: bool) {
    let th = app.theme.palette();
    if app.hotseat_curtain.is_some() {
        app.hit_map.hand_slots.clear();
        let masked_title = tr4(
            app.locale,
            " 手牌区已隐藏（防偷看切换幕） ",
            " 手牌區已隱藏（防偷看切換幕） ",
            " Hand Hidden (Privacy Handoff Curtain) ",
            " 手札非表示（覗き見防止幕） ",
        );
        let dock = Block::default()
            .borders(Borders::TOP)
            .border_type(BorderType::Double)
            .border_style(Style::default().fg(th.accent))
            .style(Style::default().bg(th.panel_bg))
            .title(masked_title);
        let inner = dock.inner(area);
        frame.render_widget(dock, area);
        if inner.width > 0 && inner.height > 0 {
            let y = inner.y + inner.height / 2;
            let g = app.glyphs();
            let hidden_msg = match app.locale {
                Locale::ZhCn => format!(
                    "■■■ 手牌已加密遮蔽 · 等待下一位玩家按 {} 翻开 ■■■",
                    g.confirm()
                ),
                Locale::ZhTw => format!(
                    "■■■ 手牌已加密遮蔽 · 等待下一位玩家按 {} 翻開 ■■■",
                    g.confirm()
                ),
                Locale::En => format!(
                    "■■■ HAND HIDDEN · Waiting for next player to press {} ■■■",
                    g.confirm()
                ),
                Locale::Ja => format!(
                    "■■■ 手札非表示 · 次のプレイヤーが {} を押すまで待機 ■■■",
                    g.confirm()
                ),
            };
            draw_centered_text(
                frame.buffer_mut(),
                inner,
                y,
                &hidden_msg,
                Style::default()
                    .fg(th.text_dim)
                    .add_modifier(Modifier::BOLD),
            );
        }
        return;
    }

    let actor = app.active_human_player();
    let actor_tag = if app.is_hotseat() {
        if actor == Player::P1 { "P1 " } else { "P2 " }
    } else {
        ""
    };
    let hand_len = app.game.hands[actor.index()].len();
    let g = app.glyphs();
    let pick_key = g.confirm_or_slots(hand_len.min(9));
    let title = if hand_len > 0 {
        match (app.locale, app.play_state) {
            (Locale::ZhCn, PlayInputState::SelectCard) => format!(
                " ★ {actor_tag}选牌态 · 手牌 ({hand_len}) [{}移动 · {pick_key}锁牌 · {}检视] ",
                g.dir_lr(),
                g.inspect()
            ),
            (Locale::ZhCn, PlayInputState::PlaceCard) => {
                format!(
                    " {actor_tag}手牌 ({hand_len}) [已锁牌 · 棋盘落子中 · {}退回] ",
                    g.cancel()
                )
            }
            (Locale::ZhCn, PlayInputState::InspectBoard) => {
                format!(
                    " {actor_tag}手牌 ({hand_len}) [检视棋盘中 · {}/{}返回] ",
                    g.cancel(),
                    g.inspect()
                )
            }
            (Locale::ZhTw, PlayInputState::SelectCard) => format!(
                " ★ {actor_tag}選牌態 · 手牌 ({hand_len}) [{}移動 · {pick_key}鎖牌 · {}檢視] ",
                g.dir_lr(),
                g.inspect()
            ),
            (Locale::ZhTw, PlayInputState::PlaceCard) => {
                format!(
                    " {actor_tag}手牌 ({hand_len}) [已鎖牌 · 棋盤落子中 · {}退回] ",
                    g.cancel()
                )
            }
            (Locale::ZhTw, PlayInputState::InspectBoard) => {
                format!(
                    " {actor_tag}手牌 ({hand_len}) [檢視棋盤中 · {}/{}返回] ",
                    g.cancel(),
                    g.inspect()
                )
            }
            (Locale::En, PlayInputState::SelectCard) => format!(
                " ★ {actor_tag}SelectCard · Hand ({hand_len}) [{} · {pick_key} Lock · {} Inspect] ",
                g.dir_lr(),
                g.inspect()
            ),
            (Locale::En, PlayInputState::PlaceCard) => {
                format!(
                    " {actor_tag}Hand ({hand_len}) [Card Locked · {} to Return] ",
                    g.cancel()
                )
            }
            (Locale::En, PlayInputState::InspectBoard) => {
                format!(
                    " {actor_tag}Hand ({hand_len}) [Inspecting Board · {}/{} Return] ",
                    g.cancel(),
                    g.inspect()
                )
            }
            (Locale::Ja, PlayInputState::SelectCard) => format!(
                " ★ {actor_tag}選択中 · 手札 ({hand_len}) [{}移動 · {pick_key}選択 · {}確認] ",
                g.dir_lr(),
                g.inspect()
            ),
            (Locale::Ja, PlayInputState::PlaceCard) => {
                format!(
                    " {actor_tag}手札 ({hand_len}) [選択済 · 配置中 · {}で戻る] ",
                    g.cancel()
                )
            }
            (Locale::Ja, PlayInputState::InspectBoard) => {
                format!(
                    " {actor_tag}手札 ({hand_len}) [盤面確認中 · {}/{}で戻る] ",
                    g.cancel(),
                    g.inspect()
                )
            }
        }
    } else {
        tr4(
            app.locale,
            " 手牌 (0) ",
            " 手牌 (0) ",
            " Hand (0) ",
            " 手札 (0) ",
        )
        .into()
    };

    // Use a sleek top divider so all remaining vertical height belongs directly to card silhouettes
    // (enabling 1-row lift on standard screens and readable card names even on 80x24!).
    let hand_active = app.play_state == PlayInputState::SelectCard;
    let active_border_color = if app.is_hotseat() {
        if actor == Player::P1 { th.p1 } else { th.p2 }
    } else {
        th.border_focus
    };
    let dock = Block::default()
        .borders(Borders::TOP)
        .border_type(if hand_active {
            BorderType::Double
        } else {
            BorderType::Plain
        })
        .border_style(Style::default().fg(if hand_active {
            active_border_color
        } else {
            th.border
        }))
        .style(Style::default().bg(th.panel_bg))
        .title(title);

    let inner = dock.inner(area);
    frame.render_widget(dock, area);

    app.hit_map.hand_slots.clear();
    let hand = &app.game.hands[actor.index()];
    if hand.is_empty() || inner.width == 0 || inner.height == 0 {
        frame.render_widget(
            Paragraph::new(tr4(
                app.locale,
                "（当前无手牌，可按 [P] PASS 或 [R]/[N] 重新开始）",
                "（目前無手牌，可按 [P] PASS 或 [R]/[N] 重新開始）",
                "(No cards in hand — press [P] PASS or [R]/[N] to restart)",
                "（手札がありません — [P]パス または [R]/[N]リスタート）",
            ))
            .style(Style::default().fg(th.text_dim))
            .alignment(Alignment::Center),
            inner,
        );
        return;
    }

    let n = hand.len() as u16;
    let gap: u16 = if inner.width >= n * 13 + n.saturating_sub(1) {
        1
    } else {
        0
    };
    let avail_w = inner.width.saturating_sub(gap * n.saturating_sub(1));
    let card_w = (avail_w / n).min(MAX_CARD_W);
    if card_w < 5 {
        return;
    }

    let total_w = card_w * n + gap * n.saturating_sub(1);
    let start_x = inner.x + inner.width.saturating_sub(total_w) / 2;

    // Lifted card elevation when inner.height >= 5 (all non-80x24 sizes!)
    let can_lift = !compact && inner.height >= 5;
    let lift_rows: u16 = if can_lift { 1 } else { 0 };
    let card_h = inner.height.saturating_sub(lift_rows).min(6);

    for (i, &card_id) in hand.iter().enumerate() {
        let slot_x = start_x + (i as u16) * (card_w + gap);
        let hit_rect = Rect::new(slot_x, inner.y, card_w, inner.height);
        app.hit_map.hand_slots.push(hit_rect);

        let is_selected = app.selected_hand == Some(i);
        let is_focused = app.play_state == PlayInputState::SelectCard && app.hand_cursor == i;
        let is_lifted = can_lift && (is_selected || is_focused);

        let Some(def) = app.card_def(card_id) else {
            continue;
        };

        let card_y = if can_lift {
            if is_lifted {
                inner.y
            } else {
                inner.y + lift_rows
            }
        } else {
            inner.y
        };
        let card_rect = Rect::new(slot_x, card_y, card_w, card_h);

        if card_h >= 3 {
            render_framed_hand_card(
                frame,
                app,
                card_rect,
                i,
                def,
                is_selected,
                is_focused,
                compact,
            );
            // Under-tag beneath a lifted card for crisp visual anchor
            if is_lifted {
                let tag_y = card_rect.y + card_rect.height;
                if tag_y < inner.y + inner.height {
                    let (tag, color) = if is_selected {
                        (
                            tr4(app.locale, "▲ 已选", "▲ 已選", "▲ PICK", "▲ 選択"),
                            th.border_focus,
                        )
                    } else {
                        (
                            tr4(app.locale, "▲ 浏览", "▲ 瀏覽", "▲ VIEW", "▲ 閲覧"),
                            th.p1,
                        )
                    };
                    draw_centered_text(
                        frame.buffer_mut(),
                        Rect::new(slot_x, tag_y, card_w, 1),
                        tag_y,
                        tag,
                        Style::default().fg(color).add_modifier(Modifier::BOLD),
                    );
                }
            }
        } else {
            // Ultra-compact borderless fallback for extreme minimum heights (< 23 rows)
            render_minimal_hand_slot(frame, app, hit_rect, i, def, is_selected, is_focused);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_framed_hand_card(
    frame: &mut Frame,
    app: &App,
    card_rect: Rect,
    index: usize,
    def: &qbt_core::CardDef,
    is_selected: bool,
    is_focused: bool,
    compact: bool,
) {
    let th = app.theme.palette();
    let border_color = if is_selected {
        th.border_focus
    } else if is_focused {
        th.p1
    } else {
        match def.rarity {
            Rarity::Legendary => th.replace_badge,
            Rarity::Token => th.accent_alt,
            Rarity::Standard => th.border,
        }
    };

    let border_type = if is_selected || is_focused {
        BorderType::Double
    } else {
        BorderType::Rounded
    };

    let cost = cost_short(def);
    let cost_color = if def.placement == Placement::Replace {
        th.replace_badge
    } else {
        th.accent
    };
    let inner_w = card_rect.width.saturating_sub(2) as usize;
    let top_title = if inner_w >= 9 {
        Line::from(vec![
            Span::styled(
                format!(" [{}] ", index + 1),
                Style::default()
                    .fg(if is_selected {
                        th.border_focus
                    } else {
                        th.text
                    })
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{cost} "),
                Style::default().fg(cost_color).add_modifier(Modifier::BOLD),
            ),
        ])
    } else {
        Line::from(vec![
            Span::styled(
                format!("[{}] ", index + 1),
                Style::default()
                    .fg(if is_selected {
                        th.border_focus
                    } else {
                        th.text
                    })
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                cost,
                Style::default().fg(cost_color).add_modifier(Modifier::BOLD),
            ),
        ])
    };

    let card_bg = if is_selected || is_focused {
        th.select_bg
    } else {
        th.card_matte
    };
    let mut card_block = Block::default()
        .borders(Borders::ALL)
        .border_type(border_type)
        .border_style(Style::default().fg(border_color))
        .style(Style::default().bg(card_bg))
        .title(top_title);

    if card_rect.height >= 3 && inner_w >= 5 {
        let power_badge = if inner_w >= 10 {
            format!(" PWR {} ", def.power)
        } else {
            format!(" P:{} ", def.power)
        };
        let bottom_line = Line::from(Span::styled(
            power_badge,
            Style::default()
                .fg(if is_selected { th.border_focus } else { th.p1 })
                .add_modifier(Modifier::BOLD),
        ));
        card_block = card_block.title_bottom(if card_rect.height == 3 {
            bottom_line.centered()
        } else {
            bottom_line.right_aligned()
        });
    }

    let c_inner = card_block.inner(card_rect);
    frame.render_widget(card_block, card_rect);
    if c_inner.width == 0 || c_inner.height == 0 {
        return;
    }

    let name_style = Style::default()
        .fg(if is_selected || is_focused {
            th.select_fg
        } else {
            th.text
        })
        .bg(card_bg)
        .add_modifier(Modifier::BOLD);

    // Line 0: Localized card name (always visible!)
    let primary_name = app.card_name(def.id);
    draw_centered_text(
        frame.buffer_mut(),
        c_inner,
        c_inner.y,
        &primary_name,
        name_style,
    );

    // Line 1: Secondary name
    if c_inner.height >= 2 {
        let secondary = match app.locale {
            Locale::ZhCn | Locale::ZhTw | Locale::Ja => {
                if def.name.len() <= c_inner.width as usize {
                    def.name.as_str()
                } else {
                    def.short_name.as_str()
                }
            }
            Locale::En => def.name_zh.as_str(),
        };
        draw_centered_text(
            frame.buffer_mut(),
            c_inner,
            c_inner.y + 1,
            secondary,
            Style::default().fg(th.text_muted).bg(card_bg),
        );
    }

    // Line 2: Rarity / concise role tag (on 5+ row lifted cards)
    if !compact && c_inner.height >= 3 {
        let color = match def.rarity {
            Rarity::Legendary => th.replace_badge,
            Rarity::Token => th.accent_alt,
            Rarity::Standard => th.text_muted,
        };
        draw_centered_text(
            frame.buffer_mut(),
            c_inner,
            c_inner.y + 2,
            localized_rarity(def.rarity, app.locale),
            Style::default().fg(color).bg(card_bg),
        );
    }

    // Line 3: Compact ability preview from dynamic `describe_abilities` (on XL 6-row tall cards)
    if !compact && c_inner.height >= 4 {
        let ab = card_ability_inline(def, app.catalog, app.locale);
        let ability_summary = truncate_ellipsis(&ab, c_inner.width as usize);
        draw_centered_text(
            frame.buffer_mut(),
            c_inner,
            c_inner.y + 3,
            &ability_summary,
            Style::default().fg(th.p1).bg(card_bg),
        );
    }
}

fn render_minimal_hand_slot(
    frame: &mut Frame,
    app: &App,
    rect: Rect,
    index: usize,
    def: &qbt_core::CardDef,
    is_selected: bool,
    is_focused: bool,
) {
    let th = app.theme.palette();
    let header_style = if is_selected {
        Style::default()
            .fg(th.select_fg)
            .bg(th.select_bg)
            .add_modifier(Modifier::BOLD)
    } else if is_focused {
        Style::default().fg(th.p1).add_modifier(Modifier::BOLD)
    } else if def.placement == Placement::Replace {
        Style::default().fg(th.replace_badge)
    } else {
        Style::default().fg(th.accent)
    };
    let top = format!("[{}]{} P{}", index + 1, cost_short(def), def.power);
    draw_centered_text(frame.buffer_mut(), rect, rect.y, &top, header_style);
    if rect.height >= 2 {
        let name_style = Style::default()
            .fg(if is_selected {
                th.border_focus
            } else {
                th.text
            })
            .add_modifier(Modifier::BOLD);
        draw_centered_text(
            frame.buffer_mut(),
            rect,
            rect.y + 1,
            &truncate_width(&app.card_name(def.id), rect.width as usize),
            name_style,
        );
    }
}
