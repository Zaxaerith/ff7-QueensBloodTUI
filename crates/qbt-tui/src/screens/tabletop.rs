// SPDX-License-Identifier: GPL-3.0-only
//! Draft A responsive tabletop screen: top scoreboard (with AI difficulty), strictly uniform 3x5 board,
//! lifted hand dock, right-side inspector, opening Mulligan overlay, and Finished scoreboard overlay
//! with `[V]` entry into the step-by-step Replay Timeline.

use crate::app::{
    App, HotseatCurtain, HotseatCurtainReason, MatchKind, PlayInputState, difficulty_label,
};
use crate::presenter::BannerSpec;
use crate::renderer::halfblock::{SpriteSize, render_sprite_on_bg};
use crate::screens::daily::daily_medal_badge;
use crate::ui::render_status_bar;
use crate::widgets::{
    board::render_board, cost_short, draw_centered_text, hand::render_hand,
    inspector::render_inspector, tr, tr4, truncate_ellipsis, truncate_width,
};
use qbt_core::{
    DraftStatus, GoldSaucerCatalog, Locale, Phase, Placement, Player, Rarity, ScorePolicy,
    SurvivalMedal, TournamentCatalog, format_daily_date, generate_daily_challenge,
    score_breakdown_with_catalog,
};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
};

pub fn render_tabletop(frame: &mut Frame, app: &mut App, area: Rect) {
    let compact_vertical = area.height < 28;
    let compact_inspector = area.width < 116 || area.height < 34;

    let top_h: u16 = if compact_vertical {
        if app.expedition_table() { 2 } else { 1 }
    } else {
        3
    };
    let hand_h: u16 = if area.height < 26 {
        4
    } else if area.height < 35 {
        6
    } else if area.height < 46 {
        7
    } else {
        8
    };

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(top_h),
            Constraint::Min(14),
            Constraint::Length(1),
        ])
        .split(area);

    if app.expedition_table() {
        super::expedition::hud(frame, app, root[0]);
    } else {
        render_top_bar(frame, app, root[0], compact_vertical);
    }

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
        .constraints([Constraint::Min(11), Constraint::Length(hand_h)])
        .split(body[0]);

    let preview = app.current_move_preview();
    render_board(frame, app, left[0], preview.as_ref());
    crate::widgets::fx::render_board_fx_postprocess(
        frame.buffer_mut(),
        left[0],
        &app.hit_map.board_cells,
        &app.battle_fx,
        app.locale,
        &app.theme.palette(),
    );
    render_hand(frame, app, left[1], compact_vertical);
    if app.battle_fx.active_banter().is_some() && body[1].height >= 10 {
        let banter_h: u16 = if body[1].height >= 18 { 4 } else { 3 };
        let r_split = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(banter_h), Constraint::Min(6)])
            .split(body[1]);
        render_reactive_banter_bubble(frame, app, r_split[0]);
        render_inspector(frame, app, r_split[1], preview.as_ref(), compact_inspector);
    } else {
        render_inspector(frame, app, body[1], preview.as_ref(), compact_inspector);
    }

    app.hit_map.mulligan_cards.clear();
    app.hit_map.mulligan_btn_confirm = None;
    app.hit_map.finished_btn_rematch = None;
    app.hit_map.finished_btn_menu = None;
    app.hit_map.finished_btn_replay = None;
    app.hit_map.finished_btn_share = None;
    app.hit_map.finished_btn_pack = None;
    app.hit_map.deck_tracker_rect = None;
    app.hit_map.hotseat_btn_reveal = None;
    app.hit_map.pass_confirm_btn_ok = None;
    app.hit_map.pass_confirm_btn_cancel = None;

    if let Some(curtain) = app.hotseat_curtain {
        render_hotseat_curtain(frame, app, body[0], curtain);
    } else if app.game.phase == Phase::Mulligan {
        render_mulligan_overlay(frame, app, body[0], compact_vertical);
    } else if app.deck_tracker_open && app.game.phase == Phase::Playing {
        render_deck_tracker_drawer(frame, app, root[1], body[1]);
    } else if let Some(banner) = app
        .presenter
        .banner(app.locale, &app.active_opponent_display_name())
    {
        render_presentation_banner(frame, app, left[0], &banner);
    } else if app.game.phase == Phase::Finished
        && app.show_finished_overlay
        && !app.expedition_table()
    {
        render_finished_overlay(frame, app, body[0], compact_vertical);
    }

    render_status_bar(frame, app, root[2]);
    if app.expedition_overlay() {
        super::expedition::render(frame, app, area);
    }
}

/// Fair own-remaining-deck tracker drawer (`[D]` in Playing phase, also reachable via Pause Menu).
/// Displays unordered remaining cards, 4-tier next-draw odds (with high-contrast `⇄` badge),
/// `no_turn_draw` banner when applicable, and explicit fair-play disclaimer.
fn render_deck_tracker_drawer(frame: &mut Frame, app: &mut App, body_area: Rect, right_col: Rect) {
    let th = app.theme.palette();
    let g = app.glyphs();
    let actor = app.active_human_player();
    let report = qbt_core::track_own_remaining_deck(&app.game, actor, app.catalog);

    let drawer_w = right_col
        .width
        .max(42)
        .min(body_area.width.saturating_sub(2))
        .min(54);
    let drawer_h = body_area.height.saturating_sub(2).clamp(12, 26);
    let dx = body_area.x + body_area.width.saturating_sub(drawer_w + 1);
    let dy = body_area.y + body_area.height.saturating_sub(drawer_h) / 2;
    let drawer = Rect::new(dx, dy, drawer_w, drawer_h);
    app.hit_map.deck_tracker_rect = Some(drawer);

    frame.render_widget(Clear, drawer);
    let side_tag = if app.is_hotseat() {
        if actor == Player::P1 { "P1" } else { "P2" }
    } else {
        "P1"
    };
    let title = match app.locale {
        Locale::ZhCn => format!(" ★ {side_tag} 己方剩余牌库 (Deck Tracker) "),
        Locale::ZhTw => format!(" ★ {side_tag} 己方剩餘牌庫 (Deck Tracker) "),
        Locale::En => format!(" ★ {side_tag} Own Deck Tracker "),
        Locale::Ja => format!(" ★ {side_tag} 自分の残りデッキ "),
    };
    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(th.border_focus))
        .title(truncate_ellipsis(
            &title,
            drawer_w.saturating_sub(2) as usize,
        ));
    let inner = blk.inner(drawer);
    frame.render_widget(blk, drawer);
    if inner.width < 20 || inner.height < 6 {
        return;
    }

    let hdr_h: u16 = if report.no_turn_draw { 3 } else { 2 };
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(hdr_h),
            Constraint::Min(3),
            Constraint::Length(2),
        ])
        .split(inner);

    // 1. Summary header + 4-tier next-draw odds
    let rem_str = match app.locale {
        Locale::ZhCn => format!("剩余 {} 张  │  下一抽费用分布", report.remaining_total),
        Locale::ZhTw => format!("剩餘 {} 張  │  下一抽費用分布", report.remaining_total),
        Locale::En => format!("{} cards left  │  Next-draw odds", report.remaining_total),
        Locale::Ja => format!("残り {} 枚  │  次ドロー確率", report.remaining_total),
    };
    let mut hdr_lines = vec![Line::from(Span::styled(
        truncate_ellipsis(&rem_str, v[0].width as usize),
        Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
    ))];
    if report.no_turn_draw {
        hdr_lines.push(Line::from(Span::styled(
            truncate_ellipsis(
                tr4(
                    app.locale,
                    "▲ 本局禁抽牌（仅查看余牌）",
                    "▲ 本局禁抽牌（僅查看餘牌）",
                    "▲ Turn draw disabled (remaining view only)",
                    "▲ ドロー禁止ルール（残枚数のみ表示）",
                ),
                v[0].width as usize,
            ),
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        )));
    }
    hdr_lines.push(Line::from(vec![
        Span::styled("R1 ", Style::default().fg(th.positive)),
        Span::styled(
            format!("{:.1}%", report.rank1_prob_pct),
            Style::default().fg(th.text).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" · R2 ", Style::default().fg(th.accent)),
        Span::styled(
            format!("{:.1}%", report.rank2_prob_pct),
            Style::default().fg(th.text).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" · R3 ", Style::default().fg(th.p2)),
        Span::styled(
            format!("{:.1}%", report.rank3_prob_pct),
            Style::default().fg(th.text).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" · ", Style::default().fg(th.border_subtle)),
        Span::styled(
            format!("⇄ {:.1}%", report.replace_prob_pct),
            Style::default()
                .fg(th.replace_badge)
                .add_modifier(Modifier::BOLD),
        ),
    ]));
    frame.render_widget(Paragraph::new(hdr_lines), v[0]);

    // 2. Scrollable unordered remaining cards list
    let list_blk = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(th.border_subtle));
    let l_inner = list_blk.inner(v[1]);
    frame.render_widget(list_blk, v[1]);
    if l_inner.height > 0 && l_inner.width > 0 {
        if report.entries.is_empty() {
            draw_centered_text(
                frame.buffer_mut(),
                l_inner,
                l_inner.y,
                tr4(
                    app.locale,
                    "己方牌库已抽空（0 张）",
                    "己方牌庫已抽空（0 張）",
                    "Your deck is empty (0 cards)",
                    "自分のデッキは空です（0枚）",
                ),
                Style::default().fg(th.text_dim),
            );
        } else {
            let max_scroll = report.entries.len().saturating_sub(1);
            let scroll = app.deck_tracker_scroll.min(max_scroll);
            app.deck_tracker_scroll = scroll;
            let visible = l_inner.height as usize;
            for (row_i, entry) in report.entries.iter().skip(scroll).take(visible).enumerate() {
                let y = l_inner.y + row_i as u16;
                let cost_badge = if entry.is_replace {
                    "⇄ ".to_string()
                } else {
                    format!("R{}", entry.cost)
                };
                let prefix = format!(
                    "#{:03} {:<2} P{:<2} ",
                    entry.card_id, cost_badge, entry.base_power
                );
                let suffix = format!(" ×{} {:>5.1}%", entry.count, entry.draw_prob_pct);
                let name_budget =
                    (l_inner.width as usize).saturating_sub(prefix.len() + suffix.len() + 1);
                let cname = truncate_ellipsis(&app.card_name(entry.card_id), name_budget);
                let line = Line::from(vec![
                    Span::styled(
                        prefix,
                        Style::default().fg(if entry.is_replace {
                            th.replace_badge
                        } else {
                            th.text_muted
                        }),
                    ),
                    Span::styled(cname, Style::default().fg(th.text)),
                    Span::styled(
                        suffix,
                        Style::default()
                            .fg(if report.no_turn_draw {
                                th.text_dim
                            } else {
                                th.border_focus
                            })
                            .add_modifier(Modifier::BOLD),
                    ),
                ]);
                frame.render_widget(
                    Paragraph::new(line),
                    Rect::new(l_inner.x, y, l_inner.width, 1),
                );
            }
        }
    }

    // 3. Fair-play disclaimer & dynamic close hint
    let fair_line = tr4(
        app.locale,
        "无序余牌统计 · 不含牌序与敌方暗牌",
        "無序餘牌統計 · 不含牌序與敵方暗牌",
        "Unordered own deck only · No order or enemy hand",
        "順不同の残札集計 · 山札順・相手手札は非参照",
    );
    let close_hint = match app.locale {
        Locale::ZhCn => format!("{}滚动 · [D]/{}关闭", g.dir_ud(), g.cancel()),
        Locale::ZhTw => format!("{}捲動 · [D]/{}關閉", g.dir_ud(), g.cancel()),
        Locale::En => format!("{}Scroll · [D]/{}Close", g.dir_ud(), g.cancel()),
        Locale::Ja => format!("{}移動 · [D]/{}閉じる", g.dir_ud(), g.cancel()),
    };
    let foot_lines = vec![
        Line::from(Span::styled(
            truncate_ellipsis(fair_line, v[2].width as usize),
            Style::default().fg(th.text_dim),
        )),
        Line::from(Span::styled(
            truncate_ellipsis(&close_hint, v[2].width as usize),
            Style::default().fg(th.text_muted),
        )),
    ];
    frame.render_widget(
        Paragraph::new(foot_lines).alignment(Alignment::Center),
        v[2],
    );
}

/// GWT-inspired anti-misclick PASS confirmation modal showing live 3-lane scores, total delta,
/// remaining hand cards, consecutive-pass final-round warning, and 2 focusable `ButtonBar` buttons.
pub fn render_pass_confirm_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    app.hit_map.pass_confirm_btn_ok = None;
    app.hit_map.pass_confirm_btn_cancel = None;

    let th = app.theme.palette();
    let g = app.glyphs();
    let w = area.width.saturating_sub(4).clamp(42, 66);
    let h = area.height.saturating_sub(4).clamp(11, 14);
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    let modal = Rect::new(x, y, w, h);

    let ends_match = app.game.passes >= 1;
    let actor = app.active_human_player();
    let hand_left = app.game.hands[actor.index()].len();
    let bd = score_breakdown_with_catalog(&app.game, app.catalog);
    let diff = bd.scores[0] - bd.scores[1];
    let diff_str = if diff > 0 {
        format!("+{diff}")
    } else {
        format!("{diff}")
    };

    frame.render_widget(Clear, modal);
    let title = tr4(
        app.locale,
        " 确认过牌 (PASS 防误触) ",
        " 確認過牌 (PASS 防誤觸) ",
        " Confirm PASS (Anti-Misclick) ",
        " パス確認（誤操作防止） ",
    );
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(if ends_match {
            th.crimson
        } else {
            th.border_focus
        }))
        .title(truncate_ellipsis(title, w.saturating_sub(2) as usize));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);
    if inner.height < 6 || inner.width < 24 {
        return;
    }

    let btn_h: u16 = if inner.height >= 9 { 3 } else { 1 };
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(4), Constraint::Length(btn_h)])
        .split(inner);

    let lane_line = Line::from(vec![
        Span::styled("L1 ", Style::default().fg(th.text_dim)),
        Span::styled(
            format!("{}:{}", bd.rows[0][0], bd.rows[0][1]),
            Style::default()
                .fg(if bd.rows[0][0] > bd.rows[0][1] {
                    th.p1
                } else if bd.rows[0][1] > bd.rows[0][0] {
                    th.p2
                } else {
                    th.text_muted
                })
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  │  L2 ", Style::default().fg(th.text_dim)),
        Span::styled(
            format!("{}:{}", bd.rows[1][0], bd.rows[1][1]),
            Style::default()
                .fg(if bd.rows[1][0] > bd.rows[1][1] {
                    th.p1
                } else if bd.rows[1][1] > bd.rows[1][0] {
                    th.p2
                } else {
                    th.text_muted
                })
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  │  L3 ", Style::default().fg(th.text_dim)),
        Span::styled(
            format!("{}:{}", bd.rows[2][0], bd.rows[2][1]),
            Style::default()
                .fg(if bd.rows[2][0] > bd.rows[2][1] {
                    th.p1
                } else if bd.rows[2][1] > bd.rows[2][0] {
                    th.p2
                } else {
                    th.text_muted
                })
                .add_modifier(Modifier::BOLD),
        ),
    ]);

    let summary_line = Line::from(vec![
        Span::styled(
            tr4(app.locale, "当前总分 ", "目前總分 ", "Total ", "合計 "),
            Style::default().fg(th.text_dim),
        ),
        Span::styled(
            format!("{} : {} ({diff_str})", bd.scores[0], bd.scores[1]),
            Style::default()
                .fg(if diff > 0 {
                    th.positive
                } else if diff < 0 {
                    th.negative
                } else {
                    th.accent
                })
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  │  ", Style::default().fg(th.border_subtle)),
        Span::styled(
            match app.locale {
                Locale::ZhCn => format!("剩余手牌 {hand_left} 张"),
                Locale::ZhTw => format!("剩餘手牌 {hand_left} 張"),
                Locale::En => format!("Hand: {hand_left} card(s)"),
                Locale::Ja => format!("残り手札 {hand_left} 枚"),
            },
            Style::default().fg(th.text),
        ),
    ]);

    let warning_line = if ends_match {
        Line::from(Span::styled(
            tr4(
                app.locale,
                "★ 对手刚刚已 PASS — 确认过牌将立即结束本局并计分！",
                "★ 對手剛剛已 PASS — 確認過牌將立即結束本局並計分！",
                "★ Opponent just PASSED — confirming ends the match immediately!",
                "★ 相手が直前にパス済 — 決定すると即座に対戦終了・集計します！",
            ),
            Style::default()
                .fg(th.negative)
                .add_modifier(Modifier::BOLD),
        ))
    } else {
        Line::from(Span::styled(
            tr4(
                app.locale,
                "跳过本回合出牌（可在 [K] 设置中关闭二次确认改为一键直过）",
                "跳過本回合出牌（可在 [K] 設定中關閉二次確認改為一鍵直過）",
                "Skip playing a card this turn (toggle instant PASS in [K] Settings)",
                "このターンをパスします（[K]設定で即時パスへ切替可能）",
            ),
            Style::default().fg(th.text_muted),
        ))
    };

    let body = Paragraph::new(vec![lane_line, summary_line, Line::from(""), warning_line])
        .alignment(Alignment::Center)
        .style(Style::default().bg(th.panel_bg).fg(th.text));
    frame.render_widget(body, v[0]);

    let btns = [
        crate::widgets::button_bar::ButtonSpec::new(
            tr4(
                app.locale,
                "确认过牌 (PASS)",
                "確認過牌 (PASS)",
                "Confirm PASS",
                "パスを確定",
            ),
            if ends_match { th.crimson } else { th.warning },
        ),
        crate::widgets::button_bar::ButtonSpec::new(
            tr4(
                app.locale,
                "[Esc] 继续出牌",
                "[Esc] 繼續出牌",
                "[Esc] Keep Playing",
                "[Esc] プレイ続行",
            ),
            th.positive,
        ),
    ];
    let rects = crate::widgets::button_bar::render_button_bar(
        frame,
        v[1],
        &btns,
        app.pass_confirm_cursor.min(1),
        true,
        crate::widgets::button_bar::ButtonOrientation::Horizontal,
        2,
        &th,
        &g,
    );
    app.hit_map.pass_confirm_btn_ok = rects.first().copied();
    app.hit_map.pass_confirm_btn_cancel = rects.get(1).copied();
}

fn render_hotseat_curtain(frame: &mut Frame, app: &mut App, area: Rect, curtain: HotseatCurtain) {
    let th = app.theme.palette();
    let modal_w = area.width.saturating_sub(4).clamp(44, 68);
    let modal_h = area.height.saturating_sub(4).clamp(9, 13);
    if modal_w < 32 || modal_h < 7 {
        return;
    }
    let mx = area.x + area.width.saturating_sub(modal_w) / 2;
    let my = area.y + area.height.saturating_sub(modal_h) / 2;
    let modal = Rect::new(mx, my, modal_w, modal_h);

    let accent = if curtain.next_player == Player::P1 {
        th.p1
    } else {
        th.p2
    };
    let p_tag = if curtain.next_player == Player::P1 {
        "P1"
    } else {
        "P2"
    };

    frame.render_widget(Clear, modal);
    let title = tr4(
        app.locale,
        " 本地双人 2P · 防偷看切换幕 ",
        " 本地雙人 2P · 防偷看切換幕 ",
        " Hotseat 2P · Privacy Handoff Curtain ",
        " ローカル 2P · 覗き見防止幕 ",
    );
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(accent))
        .title(truncate_ellipsis(title, modal_w.saturating_sub(2) as usize));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);
    if inner.width < 16 || inner.height < 5 {
        return;
    }

    let heading = match (app.locale, curtain.reason) {
        (Locale::ZhCn, HotseatCurtainReason::OpeningMulligan) => {
            format!("★ 请交由 {p_tag} 玩家接手 · 起手换牌阶段")
        }
        (Locale::ZhCn, HotseatCurtainReason::TurnHandoff) => {
            format!("★ 轮到 {p_tag} 玩家行动 · 手牌已遮蔽")
        }
        (Locale::ZhTw, HotseatCurtainReason::OpeningMulligan) => {
            format!("★ 請交由 {p_tag} 玩家接手 · 起手換牌階段")
        }
        (Locale::ZhTw, HotseatCurtainReason::TurnHandoff) => {
            format!("★ 輪到 {p_tag} 玩家行動 · 手牌已遮蔽")
        }
        (Locale::En, HotseatCurtainReason::OpeningMulligan) => {
            format!("★ Pass to {p_tag} · Opening Mulligan")
        }
        (Locale::En, HotseatCurtainReason::TurnHandoff) => {
            format!("★ {p_tag}'s Turn · Hand Hidden")
        }
        (Locale::Ja, HotseatCurtainReason::OpeningMulligan) => {
            format!("★ {p_tag} へ交代 · マリガン段階")
        }
        (Locale::Ja, HotseatCurtainReason::TurnHandoff) => {
            format!("★ {p_tag} のターン · 手札非表示")
        }
    };
    let sub = match (app.locale, curtain.reason) {
        (Locale::ZhCn, HotseatCurtainReason::OpeningMulligan) => {
            format!("确认对方已移开视线后，按确认键翻开 {p_tag} 起手 5 张牌")
        }
        (Locale::ZhCn, HotseatCurtainReason::TurnHandoff) => {
            format!("确认对方已移开视线后，按确认键翻开 {p_tag} 手牌并开始回合")
        }
        (Locale::ZhTw, HotseatCurtainReason::OpeningMulligan) => {
            format!("確認對方已移開視線後，按確認鍵翻開 {p_tag} 起手 5 張牌")
        }
        (Locale::ZhTw, HotseatCurtainReason::TurnHandoff) => {
            format!("確認對方已移開視線後，按確認鍵翻開 {p_tag} 手牌並開始回合")
        }
        (Locale::En, HotseatCurtainReason::OpeningMulligan) => {
            format!(
                "Ensure opponent looks away, then press Confirm to reveal {p_tag}'s opening hand"
            )
        }
        (Locale::En, HotseatCurtainReason::TurnHandoff) => {
            format!("Ensure opponent looks away, then press Confirm to reveal {p_tag}'s hand")
        }
        (Locale::Ja, HotseatCurtainReason::OpeningMulligan) => {
            format!("相手が目を離したのを確認し、決定キーで {p_tag} の初期手札を表示")
        }
        (Locale::Ja, HotseatCurtainReason::TurnHandoff) => {
            format!("相手が目を離したのを確認し、決定キーで {p_tag} の手札を表示")
        }
    };

    let y0 = inner.y + 1;
    draw_centered_text(
        frame.buffer_mut(),
        inner,
        y0,
        &truncate_ellipsis(&heading, inner.width as usize),
        Style::default().fg(accent).add_modifier(Modifier::BOLD),
    );
    if inner.height >= 4 {
        draw_centered_text(
            frame.buffer_mut(),
            inner,
            y0 + 1,
            &truncate_ellipsis(&sub, inner.width as usize),
            Style::default().fg(th.text),
        );
    }

    let btn_w = inner.width.saturating_sub(4).clamp(24, 40);
    let btn_h: u16 = if inner.height >= 7 { 3 } else { 1 };
    let btn_x = inner.x + inner.width.saturating_sub(btn_w) / 2;
    let btn_y = inner.y + inner.height.saturating_sub(btn_h + 1);
    let btn_rect = Rect::new(btn_x, btn_y, btn_w, btn_h);
    app.hit_map.hotseat_btn_reveal = Some(btn_rect);

    let g = app.glyphs();
    let btn_label = match app.locale {
        Locale::ZhCn => format!("{} 翻开 {p_tag} 手牌", g.confirm()),
        Locale::ZhTw => format!("{} 翻開 {p_tag} 手牌", g.confirm()),
        Locale::En => format!("{} Reveal {p_tag} Hand", g.confirm()),
        Locale::Ja => format!("{} {p_tag} の手札を表示", g.confirm()),
    };
    if btn_h >= 3 {
        let btn_block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Double)
            .border_style(Style::default().fg(th.accent));
        let b_in = btn_block.inner(btn_rect);
        frame.render_widget(btn_block, btn_rect);
        draw_centered_text(
            frame.buffer_mut(),
            b_in,
            b_in.y,
            &truncate_ellipsis(&btn_label, b_in.width as usize),
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        );
    } else {
        draw_centered_text(
            frame.buffer_mut(),
            btn_rect,
            btn_rect.y,
            &truncate_ellipsis(&btn_label, btn_rect.width as usize),
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        );
    }
}

fn render_presentation_banner(frame: &mut Frame, app: &App, board_area: Rect, banner: &BannerSpec) {
    let th = app.theme.palette();
    if board_area.width < 26 || board_area.height < 6 {
        return;
    }
    let w = board_area.width.saturating_sub(6).clamp(26, 56);
    let h: u16 = 4.min(board_area.height.saturating_sub(2));
    if h < 3 {
        return;
    }
    let x = board_area.x + board_area.width.saturating_sub(w) / 2;
    let y = board_area.y + board_area.height.saturating_sub(h) / 2;
    let rect = Rect::new(x, y, w, h);

    frame.render_widget(Clear, rect);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(banner.accent));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    if inner.height == 0 || inner.width == 0 {
        return;
    }

    let lines = vec![
        Line::from(Span::styled(
            truncate_ellipsis(&banner.title, inner.width as usize),
            Style::default()
                .fg(banner.accent)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            truncate_ellipsis(&banner.subtitle, inner.width as usize),
            Style::default().fg(th.text),
        )),
    ];
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center), inner);
}

fn render_reactive_banter_bubble(frame: &mut Frame, app: &App, area: Rect) {
    let Some(banter) = app.battle_fx.active_banter() else {
        return;
    };
    if area.width < 12 || area.height < 2 {
        return;
    }
    let th = app.theme.palette();
    let pulse = (banter.elapsed_ms / 180).is_multiple_of(2);
    let border_col = match banter.aura {
        crate::widgets::fx::BanterAura::GoldConfidence => {
            if pulse {
                th.border_focus
            } else {
                th.accent
            }
        }
        crate::widgets::fx::BanterAura::CrimsonShock => {
            if pulse {
                th.crimson
            } else {
                th.negative
            }
        }
    };
    let title = format!(" ★ {} ", banter.speaker);
    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .style(Style::default().bg(th.card_matte).fg(th.text))
        .border_style(Style::default().fg(border_col))
        .title(truncate_ellipsis(
            &title,
            area.width.saturating_sub(2) as usize,
        ));
    let inner = blk.inner(area);
    frame.render_widget(blk, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    let quote = format!("「{}」", banter.text);
    frame.render_widget(
        Paragraph::new(quote)
            .style(
                Style::default()
                    .fg(th.text)
                    .bg(th.card_matte)
                    .add_modifier(Modifier::BOLD),
            )
            .wrap(ratatui::widgets::Wrap { trim: true }),
        inner,
    );
}

fn render_top_bar(frame: &mut Frame, app: &App, area: Rect, compact_vertical: bool) {
    let th = app.theme.palette();
    let score = score_breakdown_with_catalog(&app.game, app.catalog);
    let displayed_scores = app
        .presenter
        .lane_scoring_view()
        .map(|v| v.display_totals)
        .unwrap_or(score.scores);
    let diff = difficulty_label(app.ai_difficulty, app.locale);
    let is_hotseat = app.is_hotseat();

    let turn_tag = if let Some(curtain) = app.hotseat_curtain {
        let p_tag = if curtain.next_player == Player::P1 {
            "P1"
        } else {
            "P2"
        };
        Span::styled(
            match app.locale {
                Locale::ZhCn => format!(" [切换幕 · 请交由 {p_tag}] "),
                Locale::ZhTw => format!(" [切換幕 · 請交由 {p_tag}] "),
                Locale::En => format!(" [Handoff -> {p_tag}] "),
                Locale::Ja => format!(" [交代幕 -> {p_tag}] "),
            },
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        )
    } else {
        match app.game.phase {
            Phase::Mulligan => Span::styled(
                if is_hotseat {
                    let p_tag = if app.hotseat_mulligan_player == Player::P1 {
                        "P1"
                    } else {
                        "P2"
                    };
                    match app.locale {
                        Locale::ZhCn => format!(" [{p_tag} 起手换牌] "),
                        Locale::ZhTw => format!(" [{p_tag} 起手換牌] "),
                        Locale::En => format!(" [{p_tag} Mulligan] "),
                        Locale::Ja => format!(" [{p_tag} マリガン] "),
                    }
                } else if compact_vertical {
                    tr4(app.locale, "[换牌]", "[換牌]", "[Mulligan]", "[マリガン]").to_string()
                } else {
                    tr4(
                        app.locale,
                        " [开局换牌 Mulligan] ",
                        " [開局換牌 Mulligan] ",
                        " [Opening Mulligan] ",
                        " [初期マリガン] ",
                    )
                    .to_string()
                },
                Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
            ),
            Phase::Finished => {
                if app.presenter.is_blocking() {
                    Span::styled(
                        tr4(
                            app.locale,
                            " [★ 终局逐行计分中...] ",
                            " [★ 終局逐行計分中...] ",
                            " [★ Scoring Lanes...] ",
                            " [★ ライン集計中...] ",
                        ),
                        Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
                    )
                } else {
                    match score.winner {
                        Some(Player::P1) => Span::styled(
                            tr4(
                                app.locale,
                                " [★ P1 胜] ",
                                " [★ P1 勝] ",
                                " [★ P1 WINS] ",
                                " [★ P1 勝利] ",
                            ),
                            Style::default()
                                .fg(th.positive)
                                .add_modifier(Modifier::BOLD),
                        ),
                        Some(Player::P2) => Span::styled(
                            if is_hotseat {
                                tr4(
                                    app.locale,
                                    " [★ P2 胜] ",
                                    " [★ P2 勝] ",
                                    " [★ P2 WINS] ",
                                    " [★ P2 勝利] ",
                                )
                            } else {
                                tr4(
                                    app.locale,
                                    " [✕ DEFEAT · AI 胜] ",
                                    " [✕ DEFEAT · AI 勝] ",
                                    " [✕ DEFEAT · AI] ",
                                    " [✕ 敗北 · AI] ",
                                )
                            },
                            Style::default().fg(th.p2).add_modifier(Modifier::BOLD),
                        ),
                        None => Span::styled(
                            tr4(
                                app.locale,
                                " [= DRAW · 平局] ",
                                " [= DRAW · 平局] ",
                                " [= DRAW] ",
                                " [= 引き分け] ",
                            ),
                            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
                        ),
                    }
                }
            }
            Phase::Playing => {
                if app.presenter.is_blocking() {
                    Span::styled(
                        tr4(
                            app.locale,
                            " [演出中 · Space跳过] ",
                            " [演出中 · Space跳過] ",
                            " [Animating · Space] ",
                            " [演出中 · Space] ",
                        ),
                        Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
                    )
                } else if is_hotseat || app.game.turn == Player::P1 {
                    let p_tag = if is_hotseat && app.active_human_player() == Player::P2 {
                        "P2"
                    } else {
                        "P1"
                    };
                    let p_col = if is_hotseat && app.active_human_player() == Player::P2 {
                        th.p2
                    } else {
                        th.p1
                    };
                    match app.play_state {
                        PlayInputState::SelectCard => Span::styled(
                            if compact_vertical {
                                match app.locale {
                                    Locale::ZhCn => format!("[{p_tag}选牌]"),
                                    Locale::ZhTw => format!("[{p_tag}選牌]"),
                                    Locale::En => format!("[{p_tag} Sel]"),
                                    Locale::Ja => format!("[{p_tag}選択]"),
                                }
                            } else {
                                match app.locale {
                                    Locale::ZhCn => format!(" [{p_tag} 选牌态] "),
                                    Locale::ZhTw => format!(" [{p_tag} 選牌態] "),
                                    Locale::En => format!(" [{p_tag} SelectCard] "),
                                    Locale::Ja => format!(" [{p_tag} 手札選択] "),
                                }
                            },
                            Style::default().fg(p_col).add_modifier(Modifier::BOLD),
                        ),
                        PlayInputState::PlaceCard => Span::styled(
                            if compact_vertical {
                                match app.locale {
                                    Locale::ZhCn => format!("[{p_tag}落子]"),
                                    Locale::ZhTw => format!("[{p_tag}落子]"),
                                    Locale::En => format!("[{p_tag} Place]"),
                                    Locale::Ja => format!("[{p_tag}配置]"),
                                }
                            } else {
                                match app.locale {
                                    Locale::ZhCn => format!(" [{p_tag} 落子态 · Esc退回] "),
                                    Locale::ZhTw => format!(" [{p_tag} 落子態 · Esc退回] "),
                                    Locale::En => format!(" [{p_tag} PlaceCard · Esc] "),
                                    Locale::Ja => format!(" [{p_tag} 配置中 · Esc戻る] "),
                                }
                            },
                            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
                        ),
                        PlayInputState::InspectBoard => Span::styled(
                            if compact_vertical {
                                tr4(
                                    app.locale,
                                    "[检视·Esc返]",
                                    "[檢視·Esc返]",
                                    "[Inspect]",
                                    "[盤面確認]",
                                )
                            } else {
                                tr4(
                                    app.locale,
                                    " [检视棋盘 · 按 Esc/Tab 返回选牌] ",
                                    " [檢視棋盤 · 按 Esc/Tab 返回選牌] ",
                                    " [InspectBoard · Esc/Tab Return] ",
                                    " [盤面確認 · Esc/Tab で戻る] ",
                                )
                            },
                            Style::default()
                                .fg(th.positive)
                                .add_modifier(Modifier::BOLD),
                        ),
                    }
                } else {
                    Span::styled(
                        if compact_vertical {
                            tr4(app.locale, "[AI 回合]", "[AI 回合]", "[AI Turn]", "[AI 番]")
                        } else {
                            tr4(
                                app.locale,
                                " [AI 思考中] ",
                                " [AI 思考中] ",
                                " [AI Thinking] ",
                                " [AI 思考中] ",
                            )
                        },
                        Style::default().fg(th.p2).add_modifier(Modifier::BOLD),
                    )
                }
            }
        }
    };

    if compact_vertical {
        let mode_badge = if is_hotseat { "2P" } else { diff };
        let meta = format!(
            " │ {}/{}-{}/{} │ {mode_badge}",
            app.game.decks[0].len(),
            app.game.decks[1].len(),
            app.game.hands[0].len(),
            app.game.hands[1].len(),
        );
        let line = Line::from(vec![
            Span::styled(
                " QBT ",
                Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled("│ ", Style::default().fg(th.text_dim)),
            Span::styled(
                format!("P1 {:>2}", displayed_scores[0]),
                Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
            ),
            Span::raw(" vs "),
            Span::styled(
                format!("{:<2} P2", displayed_scores[1]),
                Style::default().fg(th.p2).add_modifier(Modifier::BOLD),
            ),
            Span::styled(" │ ", Style::default().fg(th.text_dim)),
            turn_tag,
            Span::styled(
                truncate_width(&meta, area.width.saturating_sub(34) as usize),
                Style::default().fg(th.text_dim),
            ),
        ]);
        frame.render_widget(Paragraph::new(line), area);
        return;
    }

    let p1_hdr = if is_hotseat { " P1 " } else { " P1 YOU " };
    let p2_hdr = if is_hotseat {
        " P2 ".to_string()
    } else {
        format!(" AI({diff}) ")
    };
    let mut spans = vec![
        Span::styled(
            p1_hdr,
            Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{:>2}", displayed_scores[0]),
            Style::default().fg(th.text).add_modifier(Modifier::BOLD),
        ),
        Span::styled("  vs  ", Style::default().fg(th.text_dim)),
        Span::styled(
            format!("{:<2}", displayed_scores[1]),
            Style::default().fg(th.text).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            p2_hdr,
            Style::default().fg(th.p2).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ ", Style::default().fg(th.text_dim)),
        turn_tag,
        Span::styled(" │ ", Style::default().fg(th.text_dim)),
        Span::styled(
            match app.locale {
                Locale::ZhCn => format!(
                    "牌库 {}/{}  手牌 {}/{}",
                    app.game.decks[0].len(),
                    app.game.decks[1].len(),
                    app.game.hands[0].len(),
                    app.game.hands[1].len(),
                ),
                Locale::ZhTw => format!(
                    "牌庫 {}/{}  手牌 {}/{}",
                    app.game.decks[0].len(),
                    app.game.decks[1].len(),
                    app.game.hands[0].len(),
                    app.game.hands[1].len(),
                ),
                Locale::En => format!(
                    "Deck {}/{}  Hand {}/{}",
                    app.game.decks[0].len(),
                    app.game.decks[1].len(),
                    app.game.hands[0].len(),
                    app.game.hands[1].len(),
                ),
                Locale::Ja => format!(
                    "山札 {}/{}  手札 {}/{}",
                    app.game.decks[0].len(),
                    app.game.decks[1].len(),
                    app.game.hands[0].len(),
                    app.game.hands[1].len(),
                ),
            },
            Style::default().fg(th.text_muted),
        ),
    ];

    if app.game.no_turn_draw {
        spans.push(Span::styled(" │ ", Style::default().fg(th.text_dim)));
        spans.push(Span::styled(
            tr4(
                app.locale,
                "[无抽牌]",
                "[無抽牌]",
                "[No Draw]",
                "[ドロー無]",
            ),
            Style::default()
                .fg(th.replace_badge)
                .add_modifier(Modifier::BOLD),
        ));
    }

    if area.width >= 104 {
        spans.push(Span::styled(" │ ", Style::default().fg(th.text_dim)));
        spans.push(Span::styled(
            app.locale.code(),
            Style::default().fg(th.text_dim),
        ));
    }

    let mode_title = match &app.match_kind {
        MatchKind::DemoShowcase => tr(
            app.locale,
            " QUEEN'S BLOOD TUI · 8卡样张展示残局 ",
            " QUEEN'S BLOOD TUI · Demo Showcase ",
        )
        .to_string(),
        MatchKind::Hotseat2P => format!(
            " HOTSEAT 2P · {} vs {} ",
            app.active_deck_label(),
            app.p2_deck_label()
        ),
        MatchKind::CustomDeck | MatchKind::FullPreset => format!(
            " QUEEN'S BLOOD TUI · {} vs {} ",
            app.active_deck_label(),
            app.current_p2_preset_name()
        ),
        MatchKind::WorldTour { is_boss, .. } => {
            let opp = app.active_opponent_display_name();
            if *is_boss {
                format!(" ★ BOSS BATTLE · {} vs {} ", app.active_deck_label(), opp)
            } else {
                format!(" WORLD TOUR · {} vs {} ", app.active_deck_label(), opp)
            }
        }
        MatchKind::Tournament {
            round,
            is_exhibition,
            ..
        } => {
            let opp = app.active_opponent_display_name();
            let stage = TournamentCatalog::embedded()
                .round(*round)
                .map(|r| r.stage_name(app.locale))
                .unwrap_or("Round");
            if *is_exhibition {
                format!(" ★ SHINRA-8 EX · {stage} vs {opp} ")
            } else {
                format!(" SHINRA-8 TOURNAMENT · R{round} {stage} vs {opp} ")
            }
        }
        MatchKind::GoldSaucerChallenge { challenge_id } => {
            let name = GoldSaucerCatalog::embedded()
                .challenge(challenge_id)
                .map(|c| c.name(app.locale))
                .unwrap_or(challenge_id.as_str());
            format!(
                " GOLD SAUCER · {name} vs {} ",
                app.active_opponent_display_name()
            )
        }
        MatchKind::GoldSaucerSurvival {
            challenge_id,
            round,
        } => {
            let name = GoldSaucerCatalog::embedded()
                .survival(challenge_id)
                .map(|s| s.name(app.locale))
                .unwrap_or(challenge_id.as_str());
            let total_r = GoldSaucerCatalog::embedded()
                .survival(challenge_id)
                .map(|s| s.rounds.len())
                .unwrap_or(3);
            let cum = app
                .survival_session
                .as_ref()
                .map(|s| s.snapshot().cumulative_player_score)
                .unwrap_or(0);
            format!(
                " SURVIVAL · {name} R{round}/{total_r} ({} {cum}) ",
                tr(app.locale, "累计", "Total")
            )
        }
        MatchKind::DailyChallenge { date_yyyymmdd, .. } => {
            let mod_name = generate_daily_challenge(*date_yyyymmdd)
                .map(|s| s.title(app.locale).to_string())
                .unwrap_or_else(|_| "Daily".into());
            format!(
                " DAILY {} · {mod_name} vs {} ",
                format_daily_date(*date_yyyymmdd),
                app.active_opponent_display_name()
            )
        }
        MatchKind::Expedition => String::from("MAKO"),
        MatchKind::MakoDraft { match_index } => {
            let (w, l) = app
                .draft_session
                .as_ref()
                .map(|s| {
                    let sn = s.snapshot();
                    (sn.wins, sn.losses)
                })
                .unwrap_or((0, 0));
            format!(
                " MAKO DRAFT · M{match_index} ({w}W-{l}L) vs {} ",
                app.active_opponent_display_name()
            )
        }
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(th.border))
        .style(Style::default().bg(th.panel_bg))
        .title(mode_title);
    frame.render_widget(Paragraph::new(Line::from(spans)).block(block), area);
}

fn render_mulligan_overlay(frame: &mut Frame, app: &mut App, area: Rect, compact: bool) {
    let th = app.theme.palette();
    let modal_w = area.width.saturating_sub(2).min(96);
    let modal_h = if compact {
        area.height.saturating_sub(2).min(14)
    } else if area.height >= 24 {
        18
    } else {
        area.height.saturating_sub(2).min(15)
    };
    if modal_w < 46 || modal_h < 10 {
        return;
    }

    let mx = area.x + area.width.saturating_sub(modal_w) / 2;
    let my = area.y + area.height.saturating_sub(modal_h) / 2;
    let modal = Rect::new(mx, my, modal_w, modal_h);

    frame.render_widget(Clear, modal);
    let actor = app.active_human_player();
    let p_prefix = if app.is_hotseat() {
        if actor == Player::P1 { "P1 " } else { "P2 " }
    } else {
        ""
    };
    let first_tag = if app.game.turn == Player::P1 {
        tr4(app.locale, "P1 先手", "P1 先手", "P1 First", "P1 先攻")
    } else if app.is_hotseat() {
        tr4(app.locale, "P2 先手", "P2 先手", "P2 First", "P2 先攻")
    } else {
        tr4(app.locale, "AI 先手", "AI 先手", "AI First", "AI 先攻")
    };
    let swapped = app.mulligan_marks.iter().filter(|&&m| m).count();
    let title = match app.locale {
        Locale::ZhCn => {
            format!(" {p_prefix}开局换牌 (Mulligan) · {first_tag} · 已选换 {swapped}/5 ")
        }
        Locale::ZhTw => {
            format!(" {p_prefix}開局換牌 (Mulligan) · {first_tag} · 已選換 {swapped}/5 ")
        }
        Locale::En => format!(" {p_prefix}Opening Mulligan · {first_tag} · Swap {swapped}/5 "),
        Locale::Ja => format!(" {p_prefix}マリガン · {first_tag} · 交換 {swapped}/5 "),
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(
            Style::default().fg(if app.is_hotseat() && actor == Player::P2 {
                th.p2
            } else {
                th.accent
            }),
        )
        .title(title);
    let inner = block.inner(modal);
    frame.render_widget(block, modal);

    if inner.width == 0 || inner.height < 6 {
        return;
    }

    let intro_banter = app.active_opponent_banter_intro();
    let header_h: u16 = if intro_banter.is_some() && inner.height >= 10 {
        2
    } else {
        1
    };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(header_h),
            Constraint::Min(5),
            Constraint::Length(3),
        ])
        .split(inner);

    if let Some(quote) = intro_banter
        && header_h >= 2
    {
        let speaker = app.active_opponent_display_name();
        let line = format!("{speaker}: 「{quote}」");
        draw_centered_text(
            frame.buffer_mut(),
            chunks[0],
            chunks[0].y,
            &truncate_ellipsis(&line, chunks[0].width as usize),
            Style::default().fg(th.accent_alt),
        );
    }

    let g = app.glyphs();
    let hint_text = if g.is_gamepad() {
        match app.locale {
            Locale::ZhCn => format!(
                "{}选牌  {}底栏  {}勾选/确认  {}暂停",
                g.dir_lr(),
                g.dir_down(),
                g.confirm(),
                g.cancel()
            ),
            Locale::ZhTw => format!(
                "{}選牌  {}底欄  {}勾選/確認  {}暫停",
                g.dir_lr(),
                g.dir_down(),
                g.confirm(),
                g.cancel()
            ),
            Locale::En => format!(
                "{}Card  {}Bar  {}Mark/Confirm  {}Pause",
                g.dir_lr(),
                g.dir_down(),
                g.confirm(),
                g.cancel()
            ),
            Locale::Ja => format!(
                "{}選択  {}ボタン  {}切替/決定  {}停止",
                g.dir_lr(),
                g.dir_down(),
                g.confirm(),
                g.cancel()
            ),
        }
    } else if chunks[0].width >= 66 {
        match app.locale {
            Locale::ZhCn => format!(
                "{}查看详情  [Space/1-5]勾选换牌  [A]全换/清空  {}确认开局",
                g.dir_lr(),
                g.confirm()
            ),
            Locale::ZhTw => format!(
                "{}檢視詳情  [Space/1-5]勾選換牌  [A]全換/清空  {}確認開局",
                g.dir_lr(),
                g.confirm()
            ),
            Locale::En => format!(
                "{}Inspect  [Space/1-5]Toggle Swap  [A]All/None  {}Confirm",
                g.dir_lr(),
                g.confirm()
            ),
            Locale::Ja => format!(
                "{}詳細  [Space/1-5]交換切替  [A]全選択  {}開始",
                g.dir_lr(),
                g.confirm()
            ),
        }
    } else {
        match app.locale {
            Locale::ZhCn => format!("[Space/1-5]勾选  [A]全选  {}确认开局", g.confirm()),
            Locale::ZhTw => format!("[Space/1-5]勾選  [A]全選  {}確認開局", g.confirm()),
            Locale::En => format!("[Space/1-5]Toggle  [A]All  {}Confirm", g.confirm()),
            Locale::Ja => format!("[Space/1-5]切替  [A]全選択  {}開始", g.confirm()),
        }
    };
    let hint_y = if header_h >= 2 {
        chunks[0].y + 1
    } else {
        chunks[0].y
    };
    draw_centered_text(
        frame.buffer_mut(),
        chunks[0],
        hint_y,
        &hint_text,
        Style::default().fg(th.text_muted),
    );

    let hand = app.game.hands[actor.index()].clone();
    let n = hand.len().min(5) as u16;
    if n > 0 {
        let gap: u16 = if chunks[1].width >= n * 12 + n.saturating_sub(1) {
            1
        } else {
            0
        };
        let avail_w = chunks[1].width.saturating_sub(gap * n.saturating_sub(1));
        let card_w = (avail_w / n).min(17);
        let total_w = card_w * n + gap * n.saturating_sub(1);
        let start_x = chunks[1].x + chunks[1].width.saturating_sub(total_w) / 2;

        let can_lift = chunks[1].height >= 7;
        let lift: u16 = if can_lift { 1 } else { 0 };
        let card_h = chunks[1].height.saturating_sub(lift).min(10);

        for (i, &card_id) in hand.iter().take(5).enumerate() {
            let slot_x = start_x + (i as u16) * (card_w + gap);
            let hit_rect = Rect::new(slot_x, chunks[1].y, card_w, chunks[1].height);
            app.hit_map.mulligan_cards.push(hit_rect);

            let is_cursor = app.mulligan_cursor == i;
            let is_marked = app.mulligan_marks[i];
            let card_y = if can_lift {
                if is_marked || is_cursor {
                    chunks[1].y
                } else {
                    chunks[1].y + lift
                }
            } else {
                chunks[1].y
            };
            let card_rect = Rect::new(slot_x, card_y, card_w, card_h);

            let Some(def) = app.card_def(card_id) else {
                continue;
            };
            let card_name = app.card_name(card_id);
            let border_color = if is_marked {
                th.border_focus
            } else if is_cursor {
                th.p1
            } else if def.rarity == Rarity::Legendary || def.placement == Placement::Replace {
                th.replace_badge
            } else {
                th.border
            };
            let border_type = if is_cursor || is_marked {
                BorderType::Double
            } else {
                BorderType::Rounded
            };

            let status_badge = if is_marked {
                tr(app.locale, " 换掉 ", " SWAP ")
            } else {
                tr(app.locale, " 保留 ", " KEEP ")
            };
            let status_color = if is_marked {
                th.border_focus
            } else {
                th.text_dim
            };
            let card_bg = if is_marked || is_cursor {
                th.select_bg
            } else {
                th.card_matte
            };

            let c_block = Block::default()
                .borders(Borders::ALL)
                .border_type(border_type)
                .border_style(Style::default().fg(border_color))
                .style(Style::default().bg(card_bg))
                .title(format!(" [{}] {} ", i + 1, cost_short(def)))
                .title_bottom(
                    Line::from(Span::styled(
                        status_badge,
                        Style::default()
                            .fg(status_color)
                            .add_modifier(if is_marked {
                                Modifier::BOLD
                            } else {
                                Modifier::empty()
                            }),
                    ))
                    .centered(),
                );
            let c_inner = c_block.inner(card_rect);
            frame.render_widget(c_block, card_rect);

            if c_inner.width > 0 && c_inner.height > 0 {
                if c_inner.width >= 12 && c_inner.height >= 8 {
                    let spr_area = Rect::new(c_inner.x, c_inner.y, c_inner.width, 6);
                    let spr = app.sprites.resolve(def);
                    render_sprite_on_bg(
                        frame.buffer_mut(),
                        spr_area,
                        &spr,
                        SpriteSize::Mini12,
                        app.graphics,
                        app.backdrop,
                        Some(card_bg),
                        &def.short_name,
                    );
                    draw_centered_text(
                        frame.buffer_mut(),
                        c_inner,
                        c_inner.y + 6,
                        &card_name,
                        Style::default()
                            .fg(if is_marked || is_cursor {
                                th.select_fg
                            } else {
                                th.text
                            })
                            .bg(card_bg)
                            .add_modifier(Modifier::BOLD),
                    );
                    draw_centered_text(
                        frame.buffer_mut(),
                        c_inner,
                        c_inner.y + 7,
                        &format!("PWR {}", def.power),
                        Style::default().fg(th.p1).bg(card_bg),
                    );
                } else {
                    let mut lines = vec![Line::from(Span::styled(
                        truncate_width(&card_name, c_inner.width as usize),
                        Style::default()
                            .fg(if is_marked || is_cursor {
                                th.select_fg
                            } else {
                                th.text
                            })
                            .add_modifier(Modifier::BOLD),
                    ))];
                    if c_inner.height >= 2 {
                        lines.push(Line::from(Span::styled(
                            format!("PWR {}", def.power),
                            Style::default().fg(th.p1),
                        )));
                    }
                    if c_inner.height >= 3 {
                        lines.push(Line::from(Span::styled(
                            truncate_width(&def.short_name, c_inner.width as usize),
                            Style::default().fg(th.text_muted),
                        )));
                    }
                    let y_pad = c_inner.height.saturating_sub(lines.len() as u16) / 2;
                    let centered = Rect::new(
                        c_inner.x,
                        c_inner.y + y_pad,
                        c_inner.width,
                        c_inner.height.saturating_sub(y_pad),
                    );
                    frame.render_widget(
                        Paragraph::new(lines).alignment(Alignment::Center),
                        centered,
                    );
                }
            }

            if can_lift && (is_marked || is_cursor) {
                let tag_y = card_rect.y + card_rect.height;
                if tag_y < chunks[1].y + chunks[1].height {
                    let (tag, color) = if is_marked {
                        (tr(app.locale, "▲ 待换", "▲ SWAP"), th.border_focus)
                    } else {
                        (tr(app.locale, "▲ 检视", "▲ VIEW"), th.p1)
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
        }
    }

    let all_marked = app.mulligan_marks.iter().take(hand.len()).all(|&m| m);
    let toggle_all_label = if all_marked {
        tr4(
            app.locale,
            "[A] 清空勾选",
            "[A] 清空勾選",
            "[A] Clear All",
            "[A] 全解除",
        )
    } else {
        tr4(
            app.locale,
            "[A] 全选换牌",
            "[A] 全選換牌",
            "[A] Select All",
            "[A] 全選択",
        )
    };
    let confirm_label = if swapped == 0 {
        tr4(
            app.locale,
            "[Enter] 保留开局",
            "[Enter] 保留開局",
            "[Enter] Keep & Start",
            "[Enter] そのまま開始",
        )
    } else {
        tr4(
            app.locale,
            "[Enter] 确认换牌",
            "[Enter] 確認換牌",
            "[Enter] Commit Mulligan",
            "[Enter] 交換して開始",
        )
    };
    let btns = [
        crate::widgets::button_bar::ButtonSpec::new(toggle_all_label, th.accent),
        crate::widgets::button_bar::ButtonSpec::new(confirm_label, th.positive),
    ];
    let bar_w = chunks[2].width.min(54);
    let bar_x = chunks[2].x + chunks[2].width.saturating_sub(bar_w) / 2;
    let bar_area = Rect::new(bar_x, chunks[2].y, bar_w, chunks[2].height.min(3));
    let rects = crate::widgets::button_bar::render_button_bar(
        frame,
        bar_area,
        &btns,
        app.mulligan_btn_cursor,
        app.mulligan_focus_buttons,
        crate::widgets::button_bar::ButtonOrientation::Horizontal,
        1,
        &th,
        &g,
    );
    app.hit_map.mulligan_btn_toggle_all = rects.first().copied();
    app.hit_map.mulligan_btn_confirm = rects.get(1).copied();
}

fn render_finished_overlay(frame: &mut Frame, app: &mut App, area: Rect, compact: bool) {
    let rewards = app.last_match_rewards.clone();
    let extra_rows: u16 = rewards.as_ref().map_or(0, |r| {
        let mut n = 0u16;
        if r.banter_line.is_some() {
            n += 1;
        }
        if r.rank_up {
            n += 1;
        }
        if !r.newly_unlocked.is_empty() {
            n += 1;
        }
        if r.survival_cumulative.is_some() {
            n += 1;
        }
        n
    }) + u16::from(app.share_card_copied_feedback);
    let modal_w = area.width.saturating_sub(2).clamp(52, 78).min(area.width);
    let target_h = (if compact { 15 } else { 17 } + extra_rows).min(23);
    let modal_h = target_h.min(area.height.saturating_sub(2));
    if modal_w < 44 || modal_h < 12 {
        return;
    }

    let mx = area.x + area.width.saturating_sub(modal_w) / 2;
    let my = area.y + area.height.saturating_sub(modal_h) / 2;
    let modal = Rect::new(mx, my, modal_w, modal_h);

    let score = score_breakdown_with_catalog(&app.game, app.catalog);
    let winner_takes_both = app.game.cards_on_board().iter().any(|&(_, _, c)| {
        app.card_def(c.id)
            .is_some_and(|d| d.score_policy == ScorePolicy::WinnerTakesBoth)
    });

    let th = app.theme.palette();
    let (banner_text, banner_color) = match score.winner {
        Some(Player::P1) => (
            tr4(
                app.locale,
                "★ VICTORY · P1 赢得对局",
                "★ VICTORY · P1 贏得對局",
                "★ VICTORY · P1 WINS",
                "★ 勝利 · P1 の勝ち",
            ),
            th.positive,
        ),
        Some(Player::P2) => (
            if app.is_hotseat() {
                tr4(
                    app.locale,
                    "★ VICTORY · P2 赢得对局",
                    "★ VICTORY · P2 贏得對局",
                    "★ VICTORY · P2 WINS",
                    "★ 勝利 · P2 の勝ち",
                )
            } else {
                tr4(
                    app.locale,
                    "✕ DEFEAT · AI 赢得对局",
                    "✕ DEFEAT · AI 贏得對局",
                    "✕ DEFEAT · AI WINS",
                    "✕ 敗北 · AI の勝ち",
                )
            },
            th.p2,
        ),
        None => (
            tr4(
                app.locale,
                "= DRAW · 双方平局",
                "= DRAW · 雙方平局",
                "= DRAW · TIED MATCH",
                "= DRAW · 引き分け",
            ),
            th.accent,
        ),
    };

    frame.render_widget(Clear, modal);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(banner_color))
        .title(tr4(
            app.locale,
            " 终局计分板 ",
            " 終局計分板 ",
            " FINAL SCOREBOARD ",
            " 最終スコアボード ",
        ));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Min(6),
            Constraint::Length(3),
        ])
        .split(inner);

    draw_centered_text(
        frame.buffer_mut(),
        sections[0],
        sections[0].y,
        banner_text,
        Style::default()
            .fg(banner_color)
            .add_modifier(Modifier::BOLD),
    );

    let mut table_lines = vec![
        Line::from(Span::styled(
            tr(
                app.locale,
                "行  P1战力 加分 得分 │ 得分 加分 P2战力",
                "Ln  P1 Pwr  Bon  Pts │ Pts  Bon  P2 Pwr",
            ),
            Style::default().fg(th.text_muted),
        )),
        Line::from(Span::styled(
            "─────────────────────┼────────────────────",
            Style::default().fg(th.border_subtle),
        )),
    ];

    for r in 0..3 {
        let p1_pow = score.rows[r][0];
        let p2_pow = score.rows[r][1];
        let p1_bon = score.bonuses[r][0];
        let p2_bon = score.bonuses[r][1];
        let p1_aw = score.awards[r][0];
        let p2_aw = score.awards[r][1];

        let p1_win = p1_pow > p2_pow;
        let p2_win = p2_pow > p1_pow;
        let p1_style = if p1_win {
            Style::default().fg(th.p1).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(th.text_dim)
        };
        let p2_style = if p2_win {
            Style::default().fg(th.p2).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(th.text_dim)
        };

        let p1_b_str = if p1_bon != 0 {
            format!("{p1_bon:+3}")
        } else {
            "  -".into()
        };
        let p2_b_str = if p2_bon != 0 {
            format!("{p2_bon:+3}")
        } else {
            "  -".into()
        };
        let p1_mark = if p1_win { ">" } else { " " };
        let p2_mark = if p2_win { "<" } else { " " };

        table_lines.push(Line::from(vec![
            Span::styled(format!("L{} ", r + 1), Style::default().fg(th.text_muted)),
            Span::styled(
                format!("{p1_pow:>4}  {p1_b_str} {p1_aw:>3}{p1_mark}"),
                p1_style,
            ),
            Span::styled(" │ ", Style::default().fg(th.border_subtle)),
            Span::styled(
                format!("{p2_mark}{p2_aw:<3} {p2_b_str}  {p2_pow:<4}"),
                p2_style,
            ),
        ]));
    }

    table_lines.push(Line::from(Span::styled(
        "─────────────────────┼────────────────────",
        Style::default().fg(th.border_subtle),
    )));

    let diff = score.scores[0] - score.scores[1];
    table_lines.push(Line::from(vec![
        Span::styled(
            tr(app.locale, "总分  ", "TOTAL "),
            Style::default().fg(th.text),
        ),
        Span::styled(
            format!("P1 {:>3}", score.scores[0]),
            Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
        ),
        Span::styled("   vs   ", Style::default().fg(th.text_dim)),
        Span::styled(
            format!(
                "{:<3} {}",
                score.scores[1],
                if app.is_hotseat() { "P2" } else { "AI" }
            ),
            Style::default().fg(th.p2).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!(" ({diff:+})"), Style::default().fg(banner_color)),
    ]));

    if winner_takes_both {
        table_lines.push(Line::from(Span::styled(
            tr(
                app.locale,
                "[!] 触发「赢家通吃」计分规则",
                "[!] Winner-Takes-Both scoring active",
            ),
            Style::default().fg(th.accent),
        )));
    }

    if let Some(ref rw) = rewards {
        if let Some((cum_p1, cum_p2)) = rw.survival_cumulative {
            let medal_tag = match rw.survival_medal {
                Some(SurvivalMedal::Gold) => tr(app.locale, " · ★金奖牌!", " · ★GOLD MEDAL!"),
                Some(SurvivalMedal::Silver) => tr(app.locale, " · ●银奖牌!", " · ●SILVER MEDAL!"),
                Some(SurvivalMedal::Bronze) => tr(app.locale, " · ·铜奖牌!", " · ·BRONZE MEDAL!"),
                None => "",
            };
            let bonus_tag = if rw.survival_bonus_earned {
                tr(app.locale, " · ★下轮+1抽", " · ★+1 Draw Next")
            } else {
                ""
            };
            table_lines.push(Line::from(Span::styled(
                format!(
                    "{}: {cum_p1} vs {cum_p2}{bonus_tag}{medal_tag}",
                    tr(app.locale, "生存战累计分", "Survival Total")
                ),
                Style::default()
                    .fg(th.border_focus)
                    .add_modifier(Modifier::BOLD),
            )));
        }
        if let Some(date) = rw.daily_date {
            let (badge, badge_color) = daily_medal_badge(rw.daily_medal, app.locale, &th);
            let best_tag = if rw.daily_is_new_best {
                tr4(
                    app.locale,
                    " · ★刷新最佳!",
                    " · ★刷新最佳!",
                    " · ★NEW BEST!",
                    " · ★自己ベスト!",
                )
            } else {
                ""
            };
            table_lines.push(Line::from(Span::styled(
                format!(
                    "{} {} [{badge}]{best_tag}",
                    tr4(app.locale, "每日挑战", "每日挑戰", "Daily", "デイリー"),
                    format_daily_date(date),
                ),
                Style::default()
                    .fg(badge_color)
                    .add_modifier(Modifier::BOLD),
            )));
        }
        if let Some((w, l)) = rw.draft_record {
            let status_txt = match rw.draft_status {
                Some(DraftStatus::Cleared) => tr4(
                    app.locale,
                    "★ 5胜制霸通关!",
                    "★ 5勝制霸通關!",
                    "★ 5-WIN CLEARED!",
                    "★ 5勝制覇達成!",
                ),
                Some(DraftStatus::Eliminated) => tr4(
                    app.locale,
                    "2败淘汰 · 本轮结束",
                    "2敗淘汰 · 本輪結束",
                    "Eliminated (2L)",
                    "2敗終了",
                ),
                _ => tr4(
                    app.locale,
                    "可进入下一场对局",
                    "可進入下一場對局",
                    "Ready for Next Match",
                    "次の対戦へ進めます",
                ),
            };
            table_lines.push(Line::from(Span::styled(
                format!(
                    "{} {w}W-{l}L · {status_txt}",
                    tr4(
                        app.locale,
                        "魔晄轮抽",
                        "魔晄輪抽",
                        "Mako Draft",
                        "魔晄ドラフト"
                    ),
                ),
                Style::default()
                    .fg(th.positive)
                    .add_modifier(Modifier::BOLD),
            )));
        }
        if rw.rank_up
            && let (Some(old_r), Some(new_r)) = (&rw.old_rank, &rw.new_rank)
        {
            table_lines.push(Line::from(Span::styled(
                match app.locale {
                    Locale::ZhCn => format!(
                        "★ 战血升段：Lv.{} → Lv.{} {}！",
                        old_r.rank,
                        new_r.rank,
                        new_r.title(app.locale)
                    ),
                    Locale::ZhTw => format!(
                        "★ 戰血升段：Lv.{} → Lv.{} {}！",
                        old_r.rank,
                        new_r.rank,
                        new_r.title(app.locale)
                    ),
                    Locale::En => format!(
                        "★ BLOOD RANK UP: Lv.{} -> Lv.{} {}!",
                        old_r.rank,
                        new_r.rank,
                        new_r.title(app.locale)
                    ),
                    Locale::Ja => format!(
                        "★ ランクアップ：Lv.{} → Lv.{} {}！",
                        old_r.rank,
                        new_r.rank,
                        new_r.title(app.locale)
                    ),
                },
                Style::default()
                    .fg(th.border_focus)
                    .add_modifier(Modifier::BOLD),
            )));
        }
        if !rw.newly_unlocked.is_empty() {
            let preview_cards: Vec<String> = rw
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
            let more = if rw.newly_unlocked.len() > 3 {
                format!(" +{}", rw.newly_unlocked.len() - 3)
            } else {
                String::new()
            };
            let txt = format!(
                "{}{}{more}",
                tr(app.locale, "★ 获得新卡：", "★ Unlocked: "),
                preview_cards.join(" · ")
            );
            table_lines.push(Line::from(Span::styled(
                truncate_ellipsis(&txt, sections[1].width as usize),
                Style::default()
                    .fg(th.positive)
                    .add_modifier(Modifier::BOLD),
            )));
        }
        if let Some(ref quote) = rw.banter_line {
            let speaker = rw.banter_speaker.as_deref().unwrap_or("");
            let line_txt = format!("「{quote}」 — {speaker}");
            table_lines.push(Line::from(Span::styled(
                truncate_ellipsis(&line_txt, sections[1].width as usize),
                Style::default().fg(th.accent_alt),
            )));
        }
    }
    if app.share_card_copied_feedback {
        table_lines.push(Line::from(Span::styled(
            truncate_ellipsis(
                tr4(
                    app.locale,
                    "✓ 精美战报卡已复制至剪贴板（支持直接粘贴分享）",
                    "✓ 精美戰報卡已複製至剪貼簿（支援直接貼上分享）",
                    "✓ Match Share Card copied to clipboard (ready to paste!)",
                    "✓ 戦績シェアカードをクリップボードにコピーしました！",
                ),
                sections[1].width as usize,
            ),
            Style::default()
                .fg(th.positive)
                .add_modifier(Modifier::BOLD),
        )));
    }

    frame.render_widget(
        Paragraph::new(table_lines).alignment(Alignment::Center),
        sections[1],
    );

    let primary_lbl = match &app.match_kind {
        MatchKind::Tournament { .. } => {
            if rewards.as_ref().is_some_and(|r| r.tournament_can_advance) {
                tr4(
                    app.locale,
                    "[R] 晋级下轮",
                    "[R] 晉級下輪",
                    "[R] Next Rnd",
                    "[R] 次の回戦",
                )
            } else if rewards
                .as_ref()
                .is_some_and(|r| r.tournament_can_exhibition)
            {
                tr4(
                    app.locale,
                    "[R] 红十三EX",
                    "[R] 紅十三EX",
                    "[R] Red XIII",
                    "[R] レッドXIII戦",
                )
            } else if rewards.as_ref().is_some_and(|r| r.tournament_can_retry) {
                tr4(
                    app.locale,
                    "[R] 重赛重试",
                    "[R] 重賽重試",
                    "[R] Retry",
                    "[R] 再挑戦",
                )
            } else {
                tr4(
                    app.locale,
                    "[R] 新届锦标",
                    "[R] 新屆錦標",
                    "[R] New Run",
                    "[R] 新規大会",
                )
            }
        }
        MatchKind::GoldSaucerSurvival { .. } => {
            if rewards.as_ref().is_some_and(|r| r.survival_can_advance) {
                tr4(
                    app.locale,
                    "[R] 下轮生存",
                    "[R] 下輪生存",
                    "[R] Next Rnd",
                    "[R] 次の連戦",
                )
            } else {
                tr4(
                    app.locale,
                    "[R] 再战生存",
                    "[R] 再戰生存",
                    "[R] Retry Run",
                    "[R] 再挑戦",
                )
            }
        }
        MatchKind::DailyChallenge { .. } => tr4(
            app.locale,
            "[R] 再战今日",
            "[R] 再戰今日",
            "[R] Retry Daily",
            "[R] 再挑戦",
        ),
        MatchKind::Expedition => super::expedition::title(app.locale),
        MatchKind::MakoDraft { .. } => {
            if rewards.as_ref().is_some_and(|r| r.draft_can_advance) {
                tr4(
                    app.locale,
                    "[R] 下一战",
                    "[R] 下一戰",
                    "[R] Next Match",
                    "[R] 次の対戦",
                )
            } else {
                tr4(
                    app.locale,
                    "[R] 轮抽大厅",
                    "[R] 輪抽大廳",
                    "[R] Draft Hub",
                    "[R] ドラフトへ",
                )
            }
        }
        _ => tr4(
            app.locale,
            "[R] 再来一局",
            "[R] 再來一局",
            "[R] Rematch",
            "[R] 再戦",
        ),
    };
    let replay_lbl = tr4(
        app.locale,
        "[V] 本局回放",
        "[V] 本局回放",
        "[V] Replay",
        "[V] リプレイ",
    );
    let back_lbl = match &app.match_kind {
        MatchKind::Tournament { .. } => tr4(
            app.locale,
            "[H] 锦标赛树",
            "[H] 錦標賽樹",
            "[H] Bracket",
            "[H] トーナメント",
        ),
        MatchKind::GoldSaucerChallenge { .. } | MatchKind::GoldSaucerSurvival { .. } => tr4(
            app.locale,
            "[H] 金碟大厅",
            "[H] 金碟大廳",
            "[H] Saucer",
            "[H] ソーサー",
        ),
        MatchKind::DailyChallenge { .. } => tr4(
            app.locale,
            "[H] 每日挑战",
            "[H] 每日挑戰",
            "[H] Daily",
            "[H] デイリー",
        ),
        MatchKind::Expedition => super::expedition::title(app.locale),
        MatchKind::MakoDraft { .. } => tr4(
            app.locale,
            "[H] 轮抽大厅",
            "[H] 輪抽大廳",
            "[H] Draft Hub",
            "[H] ドラフト",
        ),
        _ => tr4(
            app.locale,
            "[H] 回主菜单",
            "[H] 回主選單",
            "[H] Menu",
            "[H] ロビー",
        ),
    };

    let fin_glyphs = app.glyphs();
    let has_pack = app.has_unclaimed_pack();
    let share_lbl = tr4(
        app.locale,
        "[C] 复制战报卡",
        "[C] 複製戰報卡",
        "[C] Share Card",
        "[C] 戦績コピー",
    );
    let pack_lbl = tr4(
        app.locale,
        "[O] ★开启卡包",
        "[O] ★開啟卡包",
        "[O] ★Open Pack",
        "[O] ★パック開封",
    );
    let mut fin_btns = vec![
        crate::widgets::button_bar::ButtonSpec::new(primary_lbl, th.accent),
        crate::widgets::button_bar::ButtonSpec::new(replay_lbl, th.accent_alt),
        crate::widgets::button_bar::ButtonSpec::new(back_lbl, th.text),
        crate::widgets::button_bar::ButtonSpec::new(share_lbl, th.p1),
    ];
    if has_pack {
        fin_btns.push(crate::widgets::button_bar::ButtonSpec::new(
            pack_lbl,
            th.border_focus,
        ));
    }
    let fin_rects = crate::widgets::button_bar::render_button_bar(
        frame,
        sections[2],
        &fin_btns,
        app.finished_cursor.min(fin_btns.len().saturating_sub(1)),
        true,
        crate::widgets::button_bar::ButtonOrientation::Horizontal,
        1,
        &th,
        &fin_glyphs,
    );
    app.hit_map.finished_btn_rematch = fin_rects.first().copied();
    app.hit_map.finished_btn_replay = fin_rects.get(1).copied();
    app.hit_map.finished_btn_menu = fin_rects.get(2).copied();
    app.hit_map.finished_btn_share = fin_rects.get(3).copied();
    app.hit_map.finished_btn_pack = fin_rects.get(4).copied();
}
