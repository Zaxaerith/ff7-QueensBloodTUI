// SPDX-License-Identifier: GPL-3.0-only
//! Mako Draft Arena screen (`draft.rs`):
//! - Reuses `qbt_core::DraftSession` (15-round 3-choice curve-aware draft -> legal 15-card deck
//!   -> 5-win / 2-loss progressive gauntlet with full serde checkpoint resume).
//! - Renders 3 candidate cards side by side with pixel art, rank/cost, power, 5x5 influence range,
//!   and localized ability text, plus live drafted deck progress & curve.
//! - Provides 2-step abandon confirmation modal (`[X]`) consistent with existing QBT modals.

use crate::app::{App, difficulty_label, from_challenger_difficulty};
use crate::renderer::halfblock::{SpriteSize, render_sprite};
use crate::ui::render_status_bar;
use crate::widgets::{
    card_ability_inline, cost_label, cost_short, draw_centered_text,
    pattern5x5::render_pattern_5x5, tr4, truncate_ellipsis,
};
use qbt_core::{
    CardId, DRAFT_DECK_SIZE, DRAFT_MAX_LOSSES, DRAFT_TARGET_WINS, DraftPhase, DraftSnapshot,
    DraftStatus, Locale, Player, Rarity, analyze_deck_curve_with_catalog, localized_rarity,
};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
};
use std::collections::BTreeMap;

pub fn render_draft(frame: &mut Frame, app: &mut App, area: Rect) {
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

    app.hit_map.draft_choice_cards.clear();
    app.hit_map.draft_btn_primary = None;
    app.hit_map.draft_btn_abandon = None;
    app.hit_map.draft_confirm_cancel = None;
    app.hit_map.draft_confirm_ok = None;

    let snap = app.draft_session.as_ref().map(|s| s.snapshot());
    render_draft_header(frame, app, root[0], snap.as_ref(), compact);

    match snap.as_ref() {
        None => render_draft_empty_lobby(frame, app, root[1], compact),
        Some(s) if s.phase == DraftPhase::Drafting => {
            render_draft_picking_phase(frame, app, root[1], s, compact);
        }
        Some(s) => {
            render_draft_gauntlet_hub(frame, app, root[1], s, compact);
        }
    }

    if app.draft_abandon_confirm_open {
        render_draft_abandon_modal(frame, app, area);
    }

    render_status_bar(frame, app, root[2]);
}

fn render_draft_header(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    snap: Option<&DraftSnapshot>,
    compact: bool,
) {
    let th = app.theme.palette();
    let status_span = match snap {
        None => Span::styled(
            tr4(
                app.locale,
                "[准备开局]",
                "[準備開局]",
                "[READY]",
                "[開始待機]",
            ),
            Style::default().fg(th.text_muted),
        ),
        Some(s) => match s.phase {
            DraftPhase::Drafting => Span::styled(
                match app.locale {
                    Locale::ZhCn => {
                        format!("[选牌阶段 · 第 {}/{} 轮]", s.pick_round, s.total_picks)
                    }
                    Locale::ZhTw => {
                        format!("[選牌階段 · 第 {}/{} 輪]", s.pick_round, s.total_picks)
                    }
                    Locale::En => format!("[DRAFTING · Pick {}/{}]", s.pick_round, s.total_picks),
                    Locale::Ja => format!("[ドラフト · {}/{} 巡目]", s.pick_round, s.total_picks),
                },
                Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
            ),
            DraftPhase::Battling => Span::styled(
                match app.locale {
                    Locale::ZhCn => format!(
                        "[连胜挑战 · {}胜/{} · {}负/{}]",
                        s.wins, s.target_wins, s.losses, s.max_losses
                    ),
                    Locale::ZhTw => format!(
                        "[連勝挑戰 · {}勝/{} · {}負/{}]",
                        s.wins, s.target_wins, s.losses, s.max_losses
                    ),
                    Locale::En => format!(
                        "[GAUNTLET · {}W/{} · {}L/{}]",
                        s.wins, s.target_wins, s.losses, s.max_losses
                    ),
                    Locale::Ja => format!(
                        "[連戦中 · {}勝/{} · {}敗/{}]",
                        s.wins, s.target_wins, s.losses, s.max_losses
                    ),
                },
                Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
            ),
            DraftPhase::Finished => {
                if s.status == DraftStatus::Cleared {
                    Span::styled(
                        tr4(
                            app.locale,
                            "[★ 5胜制霸通关！]",
                            "[★ 5勝制霸通關！]",
                            "[★ 5-WIN CLEARED!]",
                            "[★ 5勝制覇！]",
                        ),
                        Style::default()
                            .fg(th.positive)
                            .add_modifier(Modifier::BOLD),
                    )
                } else {
                    Span::styled(
                        match app.locale {
                            Locale::ZhCn => format!("[已淘汰 · 最终 {} 胜]", s.wins),
                            Locale::ZhTw => format!("[已淘汰 · 最終 {} 勝]", s.wins),
                            Locale::En => format!("[ELIMINATED · {} Wins]", s.wins),
                            Locale::Ja => format!("[敗退 · 最終 {} 勝]", s.wins),
                        },
                        Style::default()
                            .fg(th.negative)
                            .add_modifier(Modifier::BOLD),
                    )
                }
            }
        },
    };

    let stats = &app.storage.data.draft_stats;
    let seed_tag = snap
        .map(|s| format!(" │ Seed #{:08X}", s.seed))
        .unwrap_or_default();
    let line = Line::from(vec![
        Span::styled(
            tr4(
                app.locale,
                " 魔晄轮抽竞技场 ",
                " 魔晄輪抽競技場 ",
                " MAKO DRAFT ARENA ",
                " 魔晄ドラフト競技場 ",
            ),
            Style::default()
                .fg(th.positive)
                .add_modifier(Modifier::BOLD),
        ),
        status_span,
        Span::styled(seed_tag, Style::default().fg(th.text_dim)),
        Span::styled(" │ ", Style::default().fg(th.text_dim)),
        Span::styled(
            match app.locale {
                Locale::ZhCn => format!(
                    "制霸 {} 次 · 最高 {} 胜",
                    stats.runs_cleared, stats.best_wins
                ),
                Locale::ZhTw => format!(
                    "制霸 {} 次 · 最高 {} 勝",
                    stats.runs_cleared, stats.best_wins
                ),
                Locale::En => format!("Clears {} · Best {}W", stats.runs_cleared, stats.best_wins),
                Locale::Ja => format!(
                    "制覇 {} 回 · 最高 {} 勝",
                    stats.runs_cleared, stats.best_wins
                ),
            },
            Style::default().fg(th.text_muted),
        ),
    ]);

    if compact {
        frame.render_widget(Paragraph::new(line), area);
    } else {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(th.border))
            .title(tr4(
                app.locale,
                " 15 轮三选一现场构筑 · 5 胜制霸 / 2 败淘汰 · 进度自动断点保存 ",
                " 15 輪三選一現場構築 · 5 勝制霸 / 2 敗淘汰 · 進度自動斷點保存 ",
                " 15-Round 3-Choice Draft · 5 Wins / 2 Losses · Auto Checkpoint Save ",
                " 15巡3択デッキ構築 · 5勝制覇/2敗終了 · オートセーブ対応 ",
            ));
        frame.render_widget(Paragraph::new(line).block(block), area);
    }
}

fn render_draft_empty_lobby(frame: &mut Frame, app: &mut App, area: Rect, compact: bool) {
    let th = app.theme.palette();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(th.border_focus))
        .title(tr4(
            app.locale,
            " 开启新一轮魔晄轮抽 ",
            " 開啟新一輪魔晄輪抽 ",
            " Start New Mako Draft Run ",
            " 新規魔晄ドラフト開始 ",
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width < 16 || inner.height < 6 {
        return;
    }

    let stats = &app.storage.data.draft_stats;
    let btn_h: u16 = if compact { 2 } else { 3 };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(4), Constraint::Length(btn_h)])
        .split(inner);

    let lines = vec![
        Line::from(Span::styled(
            tr4(
                app.locale,
                "★ 魔晄轮抽规则说明",
                "★ 魔晄輪抽規則說明",
                "★ Mako Draft Rules",
                "★ 魔晄ドラフトのルール",
            ),
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(tr4(
            app.locale,
            "1. 共 15 轮选牌，每轮从 3 张候选卡中选择 1 张加入牌组（自动保证合法数量上限与费用曲线）。",
            "1. 共 15 輪選牌，每輪從 3 張候選卡中選擇 1 張加入牌組（自動保證合法數量上限與費用曲線）。",
            "1. Draft 15 cards over 15 rounds (pick 1 of 3 each round with legal copy caps & curve buckets).",
            "1. 15巡にわたり毎巡3枚の候補から1枚を選択し、15枚の合法デッキを即興構築します。",
        )),
        Line::from(tr4(
            app.locale,
            "2. 组满 15 张牌后自动进入连胜车轮战，迎战逐步升级的巡回对手：先达 5 胜即制霸，累计 2 败则结束。",
            "2. 組滿 15 張牌後自動進入連勝車輪戰，迎戰逐步升級的巡迴對手：先達 5 勝即制霸，累計 2 敗則結束。",
            "2. Battle escalating challengers with your drafted deck: reach 5 wins to clear, or 2 losses to end.",
            "2. 構築完了後は段階的に強くなる対戦相手と連戦：5勝で制覇、2敗で終了となります。",
        )),
        Line::from(tr4(
            app.locale,
            "3. 每次选牌与每场对局都会自动保存断点，随时可按 [Esc] 返回大厅，下次继续游玩。",
            "3. 每次選牌與每場對局都會自動保存斷點，隨時可按 [Esc] 返回大廳，下次繼續遊玩。",
            "3. Every pick and match auto-saves locally — press [Esc] anytime to pause and resume later.",
            "3. 選択や対戦ごとに自動保存され、[Esc] で中断しても後から再開できます。",
        )),
        Line::from(""),
        Line::from(Span::styled(
            match app.locale {
                Locale::ZhCn => format!(
                    "本地轮抽记录：已发起 {} 次 · 5胜制霸 {} 次 · 最高胜场 {}/{} · 单局最高分 {}",
                    stats.runs_started,
                    stats.runs_cleared,
                    stats.best_wins,
                    DRAFT_TARGET_WINS,
                    stats.best_score
                ),
                Locale::ZhTw => format!(
                    "本機輪抽紀錄：已發起 {} 次 · 5勝制霸 {} 次 · 最高勝場 {}/{} · 單局最高分 {}",
                    stats.runs_started,
                    stats.runs_cleared,
                    stats.best_wins,
                    DRAFT_TARGET_WINS,
                    stats.best_score
                ),
                Locale::En => format!(
                    "Local Stats: {} runs · {} clears · Best {}/{} wins · Peak score {}",
                    stats.runs_started,
                    stats.runs_cleared,
                    stats.best_wins,
                    DRAFT_TARGET_WINS,
                    stats.best_score
                ),
                Locale::Ja => format!(
                    "ローカル戦績：挑戦 {} 回 · 制覇 {} 回 · 最高 {}/{} 勝 · 最高得点 {}",
                    stats.runs_started,
                    stats.runs_cleared,
                    stats.best_wins,
                    DRAFT_TARGET_WINS,
                    stats.best_score
                ),
            },
            Style::default().fg(th.accent_alt),
        )),
    ];
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), chunks[0]);

    let btn_w = chunks[1].width.saturating_sub(4).clamp(24, 44);
    let bx = chunks[1].x + chunks[1].width.saturating_sub(btn_w) / 2;
    let btn_rect = Rect::new(bx, chunks[1].y, btn_w, chunks[1].height);
    app.hit_map.draft_btn_primary = Some(btn_rect);

    let lbl = tr4(
        app.locale,
        "[Enter] 开始新一轮魔晄轮抽",
        "[Enter] 開始新一輪魔晄輪抽",
        "[Enter] Start New Mako Draft",
        "[Enter] 魔晄ドラフトを開始",
    );
    if btn_rect.height >= 3 {
        let btn = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Double)
            .border_style(Style::default().fg(th.accent));
        let b_in = btn.inner(btn_rect);
        frame.render_widget(btn, btn_rect);
        draw_centered_text(
            frame.buffer_mut(),
            b_in,
            b_in.y,
            lbl,
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        );
    } else {
        draw_centered_text(
            frame.buffer_mut(),
            btn_rect,
            btn_rect.y,
            lbl,
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        );
    }
}

fn render_draft_picking_phase(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    snap: &DraftSnapshot,
    compact: bool,
) {
    let deck_dock_h: u16 = if compact { 4 } else { 6 };
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(10), Constraint::Length(deck_dock_h)])
        .split(area);

    // 3 equal candidate columns
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Ratio(1, 3),
            Constraint::Ratio(1, 3),
            Constraint::Ratio(1, 3),
        ])
        .split(v[0]);

    let mut owned_counts: BTreeMap<CardId, usize> = BTreeMap::new();
    for &id in &snap.drafted_deck {
        *owned_counts.entry(id).or_insert(0) += 1;
    }

    for (idx, &cid) in snap.current_choices.iter().take(3).enumerate() {
        let rect = cols[idx];
        app.hit_map.draft_choice_cards.push((idx, rect));
        let selected = idx == app.draft_choice_cursor;
        let owned = owned_counts.get(&cid).copied().unwrap_or(0);
        render_candidate_card(frame, app, rect, idx, cid, selected, owned, compact);
    }

    render_drafted_deck_dock(frame, app, v[1], snap, compact);
}

#[allow(clippy::too_many_arguments)]
fn render_candidate_card(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    choice_idx: usize,
    card_id: CardId,
    selected: bool,
    owned_copies: usize,
    compact: bool,
) {
    let th = app.theme.palette();
    let Some(def) = app.card_def(card_id) else {
        return;
    };
    let cap = if def.rarity == Rarity::Legendary {
        1
    } else {
        2
    };
    let title = format!(
        " [{}] #{} {} ",
        choice_idx + 1,
        def.id,
        truncate_ellipsis(
            &app.card_name(def.id),
            area.width.saturating_sub(12) as usize
        )
    );
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(if selected {
            BorderType::Double
        } else {
            BorderType::Rounded
        })
        .border_style(Style::default().fg(if selected { th.border_focus } else { th.border }))
        .title(title);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width < 10 || inner.height < 5 {
        return;
    }

    // Decide art + 5x5 pattern height gracefully across 80x24..160x50
    let art_h: u16 = if !compact && inner.height >= 20 && inner.width >= 34 {
        12
    } else if inner.height >= 12 && inner.width >= 20 {
        6
    } else {
        0
    };

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(art_h),
            Constraint::Length(2),
            Constraint::Min(2),
        ])
        .split(inner);

    // 1. Sprite + 5x5 influence/effect pattern
    if art_h >= 6 {
        let sprite_size = if art_h >= 12 {
            SpriteSize::Detail24
        } else {
            SpriteSize::Mini12
        };
        let spr_w: u16 = if art_h >= 12 {
            24.min(rows[0].width.saturating_sub(12))
        } else {
            12.min(rows[0].width.saturating_sub(10))
        };
        if rows[0].width >= spr_w + 11 {
            let hsplit = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([
                    Constraint::Length(spr_w),
                    Constraint::Length(1),
                    Constraint::Min(10),
                ])
                .split(rows[0]);
            let spr = app.sprites.resolve(def);
            render_sprite(
                frame.buffer_mut(),
                hsplit[0],
                &spr,
                sprite_size,
                app.graphics,
                app.backdrop,
                &def.short_name,
            );
            render_pattern_5x5(frame, hsplit[2], def, Player::P1);
        } else {
            render_pattern_5x5(frame, rows[0], def, Player::P1);
        }
    }

    // 2. Rank / Power / Rarity / Owned copies
    let rarity_color = match def.rarity {
        Rarity::Legendary => Color::Magenta,
        Rarity::Standard => th.text_muted,
        Rarity::Token => th.p1,
    };
    let stats_lines = vec![
        Line::from(vec![
            Span::styled(
                format!("[{}] ", localized_rarity(def.rarity, app.locale)),
                Style::default().fg(rarity_color),
            ),
            Span::styled(
                cost_label(def, app.locale),
                Style::default().fg(th.warning).add_modifier(Modifier::BOLD),
            ),
            Span::styled(" · ", Style::default().fg(th.text_dim)),
            Span::styled(
                format!(
                    "{} {}",
                    tr4(app.locale, "力量", "力量", "PWR", "力"),
                    def.power
                ),
                Style::default().fg(th.text).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled(
                match app.locale {
                    Locale::ZhCn => format!("已选 {owned_copies}/{cap}"),
                    Locale::ZhTw => format!("已選 {owned_copies}/{cap}"),
                    Locale::En => format!("In deck {owned_copies}/{cap}"),
                    Locale::Ja => format!("所持 {owned_copies}/{cap}"),
                },
                Style::default().fg(if owned_copies > 0 {
                    th.accent_alt
                } else {
                    th.text_dim
                }),
            ),
            if selected {
                Span::styled(
                    tr4(
                        app.locale,
                        "  ★ [Enter]选择此卡",
                        "  ★ [Enter]選擇此卡",
                        "  ★ [Enter] Pick",
                        "  ★ [Enter] 決定",
                    ),
                    Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
                )
            } else {
                Span::raw("")
            },
        ]),
    ];
    frame.render_widget(Paragraph::new(stats_lines), rows[1]);

    // 3. Ability description (and compact 5x5 hint when art_h == 0)
    let ability = card_ability_inline(def, app.catalog, app.locale);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            ability,
            Style::default().fg(th.accent_alt),
        )))
        .wrap(Wrap { trim: true }),
        rows[2],
    );
}

fn render_drafted_deck_dock(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    snap: &DraftSnapshot,
    _compact: bool,
) {
    let th = app.theme.palette();
    let count = snap.drafted_deck.len();
    let curve = analyze_deck_curve_with_catalog(&snap.drafted_deck, app.catalog);
    let title = format!(
        " {} ({}/{}) │ R1:{} R2:{} R3:{} ⇄:{} ★:{} ",
        tr4(
            app.locale,
            "已选牌组",
            "已選牌組",
            "Drafted Deck",
            "構築中デッキ"
        ),
        count,
        DRAFT_DECK_SIZE,
        curve.ranks.rank1,
        curve.ranks.rank2,
        curve.ranks.rank3,
        curve.ranks.replace,
        curve.rarities.legendary
    );
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(th.border))
        .title(truncate_ellipsis(&title, area.width as usize));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    if snap.drafted_deck.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                tr4(
                    app.locale,
                    "尚未选择卡牌 — 用 [←/→] 或 [1-3] 从上方三张候选牌中挑选第 1 张",
                    "尚未選擇卡牌 — 用 [←/→] 或 [1-3] 從上方三張候選牌中挑選第 1 張",
                    "No cards picked yet — press [1-3] or [Lt/Rt]+[Enter] to pick card #1",
                    "まだカード未選択 — [1-3] または [←/→]+[Enter] で1枚目を選択",
                ),
                Style::default().fg(th.text_dim),
            ))),
            inner,
        );
        return;
    }

    let mut counts: BTreeMap<CardId, usize> = BTreeMap::new();
    for &id in &snap.drafted_deck {
        *counts.entry(id).or_insert(0) += 1;
    }
    let chips: Vec<String> = counts
        .into_iter()
        .map(|(cid, qty)| {
            let badge = app
                .card_def(cid)
                .map(cost_short)
                .unwrap_or_else(|| "R?".into());
            if qty > 1 {
                format!("[{badge}]{}x{qty}", app.card_name(cid))
            } else {
                format!("[{badge}]{}", app.card_name(cid))
            }
        })
        .collect();
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            chips.join("  "),
            Style::default().fg(th.text),
        )))
        .wrap(Wrap { trim: true }),
        inner,
    );
}

fn render_draft_gauntlet_hub(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    snap: &DraftSnapshot,
    compact: bool,
) {
    let th = app.theme.palette();
    let left_w: u16 = if area.width >= 132 {
        56
    } else if area.width >= 104 {
        46
    } else {
        38
    };
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(left_w), Constraint::Min(38)])
        .split(area);

    // Left: Run Progress, Opponent Dossier & Match History
    let left_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(th.border_focus))
        .title(tr4(
            app.locale,
            " 连胜进度与对局战报 ",
            " 連勝進度與對局戰報 ",
            " Gauntlet Progress & History ",
            " 連勝状況・戦績履歴 ",
        ));
    let l_in = left_block.inner(cols[0]);
    frame.render_widget(left_block, cols[0]);

    if l_in.width >= 12 && l_in.height >= 6 {
        let mut win_bar = String::new();
        for i in 0..DRAFT_TARGET_WINS {
            win_bar.push_str(if i < snap.wins { "★" } else { "·" });
        }
        let mut loss_bar = String::new();
        for i in 0..DRAFT_MAX_LOSSES {
            loss_bar.push_str(if i < snap.losses { "✕" } else { "·" });
        }

        let mut lines = vec![
            Line::from(vec![
                Span::styled(
                    format!("{}: ", tr4(app.locale, "胜场", "勝場", "Wins", "勝利")),
                    Style::default().fg(th.text_dim),
                ),
                Span::styled(
                    format!("{win_bar} ({}/{})   ", snap.wins, DRAFT_TARGET_WINS),
                    Style::default()
                        .fg(th.positive)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{}: ", tr4(app.locale, "败场", "敗場", "Losses", "敗北")),
                    Style::default().fg(th.text_dim),
                ),
                Span::styled(
                    format!("{loss_bar} ({}/{})", snap.losses, DRAFT_MAX_LOSSES),
                    Style::default()
                        .fg(th.negative)
                        .add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(Span::styled(
                match app.locale {
                    Locale::ZhCn => format!("本轮最高得分: {}", snap.best_score),
                    Locale::ZhTw => format!("本輪最高得分: {}", snap.best_score),
                    Locale::En => format!("Run Best Score: {}", snap.best_score),
                    Locale::Ja => format!("今回最高得点: {}", snap.best_score),
                },
                Style::default().fg(th.text_muted),
            )),
            Line::from(""),
        ];

        if snap.phase == DraftPhase::Finished {
            let banner = if snap.status == DraftStatus::Cleared {
                tr4(
                    app.locale,
                    "★ 恭喜！已用自选轮抽牌组完成 5 胜制霸！",
                    "★ 恭喜！已用自選輪抽牌組完成 5 勝制霸！",
                    "★ Victory! You cleared the 5-win Mako Draft gauntlet!",
                    "★ 制覇達成！即興デッキで5勝を成し遂げました！",
                )
            } else {
                tr4(
                    app.locale,
                    "本轮魔晄轮抽已达 2 败淘汰。按 [Enter] 可开启新一轮轮抽！",
                    "本輪魔晄輪抽已達 2 敗淘汰。按 [Enter] 可開啟新一輪輪抽！",
                    "Run ended at 2 losses. Press [Enter] to start a fresh draft!",
                    "2敗により今回の挑戦は終了しました。[Enter] で新規開始できます。",
                )
            };
            lines.push(Line::from(Span::styled(
                banner,
                Style::default()
                    .fg(if snap.status == DraftStatus::Cleared {
                        th.positive
                    } else {
                        th.warning
                    })
                    .add_modifier(Modifier::BOLD),
            )));
        } else if let Some(ref opp) = snap.current_opponent {
            let diff = from_challenger_difficulty(opp.difficulty);
            lines.push(Line::from(vec![
                Span::styled(
                    match app.locale {
                        Locale::ZhCn => format!("第 {} 战对手: ", opp.match_index),
                        Locale::ZhTw => format!("第 {} 戰對手: ", opp.match_index),
                        Locale::En => format!("Match #{} vs: ", opp.match_index),
                        Locale::Ja => format!("第 {} 戦相手: ", opp.match_index),
                    },
                    Style::default().fg(th.text_dim),
                ),
                Span::styled(
                    opp.name(app.locale),
                    Style::default().fg(th.p2).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!(" ({})", difficulty_label(diff, app.locale)),
                    Style::default().fg(th.text_muted),
                ),
            ]));
            if snap.can_start_next_match {
                lines.push(Line::from(Span::styled(
                    tr4(
                        app.locale,
                        "上一战已结算 — 按 [Enter] 迎战下一位进阶挑战者！",
                        "上一戰已結算 — 按 [Enter] 迎戰下一位進階挑戰者！",
                        "Previous match settled — press [Enter] for the next opponent!",
                        "前戦終了 — [Enter] で次の挑戦者との対戦へ進みます！",
                    ),
                    Style::default().fg(th.accent),
                )));
            }
        }

        if !snap.history.is_empty() {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                tr4(
                    app.locale,
                    "── 本轮历史对局 ──",
                    "── 本輪歷史對局 ──",
                    "── Match History ──",
                    "── 対戦履歴 ──",
                ),
                Style::default().fg(th.text_dim),
            )));
            for rec in &snap.history {
                let won = rec.winner == Some(Player::P1);
                let tag = if won { "WIN " } else { "LOSS" };
                lines.push(Line::from(vec![
                    Span::styled(
                        format!("#{} [{tag}] ", rec.match_index),
                        Style::default()
                            .fg(if won { th.positive } else { th.negative })
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!(
                            "vs {} ({}-{})",
                            rec.opponent_name(app.locale),
                            rec.player_score,
                            rec.opponent_score
                        ),
                        Style::default().fg(th.text),
                    ),
                ]));
            }
        }
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), l_in);
    }

    // Right: Final 15-card Drafted Deck + Action buttons
    let right_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(th.border))
        .title(format!(
            " {} ({}/{}) ",
            tr4(
                app.locale,
                "本次轮抽牌组",
                "本次輪抽牌組",
                "Drafted Deck",
                "構築デッキ"
            ),
            snap.drafted_deck.len(),
            DRAFT_DECK_SIZE
        ));
    let r_in = right_block.inner(cols[1]);
    frame.render_widget(right_block, cols[1]);
    if r_in.width < 12 || r_in.height < 6 {
        return;
    }

    let act_h: u16 = if compact { 3 } else { 5 };
    let r_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(4), Constraint::Length(act_h)])
        .split(r_in);

    let curve = analyze_deck_curve_with_catalog(&snap.drafted_deck, app.catalog);
    let mut deck_lines = vec![Line::from(Span::styled(
        format!(
            "R1:{}  R2:{}  R3:{}  ⇄:{}  ★Leg:{}",
            curve.ranks.rank1,
            curve.ranks.rank2,
            curve.ranks.rank3,
            curve.ranks.replace,
            curve.rarities.legendary
        ),
        Style::default().fg(th.accent_alt),
    ))];
    let mut counts: BTreeMap<CardId, usize> = BTreeMap::new();
    for &id in &snap.drafted_deck {
        *counts.entry(id).or_insert(0) += 1;
    }
    let avail = r_rows[0].height.saturating_sub(1) as usize;
    for (cid, qty) in counts.into_iter().take(avail) {
        let badge = app
            .card_def(cid)
            .map(cost_short)
            .unwrap_or_else(|| "R?".into());
        let is_leg = app
            .card_def(cid)
            .is_some_and(|c| c.rarity == Rarity::Legendary);
        deck_lines.push(Line::from(Span::styled(
            truncate_ellipsis(
                &format!("{qty}x [{badge}] #{cid:03} {}", app.card_name(cid)),
                r_rows[0].width as usize,
            ),
            Style::default().fg(if is_leg { th.accent } else { th.text }),
        )));
    }
    frame.render_widget(Paragraph::new(deck_lines), r_rows[0]);

    // Primary + Abandon buttons
    let btn_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(2), Constraint::Length(1)])
        .split(r_rows[1]);

    app.hit_map.draft_btn_primary = Some(btn_rows[0]);
    let primary_lbl = if snap.phase == DraftPhase::Finished {
        tr4(
            app.locale,
            "[Enter] 开启新一轮轮抽",
            "[Enter] 開啟新一輪輪抽",
            "[Enter] Start New Draft",
            "[Enter] 新規ドラフト開始",
        )
    } else if snap.can_start_next_match {
        tr4(
            app.locale,
            "[Enter] 迎战下一场对手",
            "[Enter] 迎戰下一場對手",
            "[Enter] Start Next Match",
            "[Enter] 次の対戦へ進む",
        )
    } else {
        tr4(
            app.locale,
            "[Enter] 进入 / 继续当前对局",
            "[Enter] 進入 / 繼續當前對局",
            "[Enter] Play / Resume Match",
            "[Enter] 対戦開始 / 再開",
        )
    };
    if btn_rows[0].height >= 3 {
        let btn = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Double)
            .border_style(Style::default().fg(th.accent));
        let b_in = btn.inner(btn_rows[0]);
        frame.render_widget(btn, btn_rows[0]);
        draw_centered_text(
            frame.buffer_mut(),
            b_in,
            b_in.y,
            primary_lbl,
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        );
    } else {
        draw_centered_text(
            frame.buffer_mut(),
            btn_rows[0],
            btn_rows[0].y,
            primary_lbl,
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        );
    }

    app.hit_map.draft_btn_abandon = Some(btn_rows[1]);
    let abandon_lbl = tr4(
        app.locale,
        "[X] 放弃当前轮抽进度  │  [Esc] 保留断点返回大厅",
        "[X] 放棄當前輪抽進度  │  [Esc] 保留斷點返回大廳",
        "[X] Abandon Run  │  [Esc] Save & Return to Lobby",
        "[X] 挑戦放棄  │  [Esc] 保存してロビーへ",
    );
    draw_centered_text(
        frame.buffer_mut(),
        btn_rows[1],
        btn_rows[1].y,
        abandon_lbl,
        Style::default().fg(th.text_dim),
    );
}

fn render_draft_abandon_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    let th = app.theme.palette();
    let w = area.width.saturating_sub(6).clamp(38, 60);
    let h = area.height.saturating_sub(6).clamp(8, 10);
    if w < 30 || h < 7 {
        return;
    }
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
        .border_style(Style::default().fg(th.negative))
        .title(tr4(
            app.locale,
            " 确认放弃当前魔晄轮抽？ ",
            " 確認放棄當前魔晄輪抽？ ",
            " Abandon Current Mako Draft? ",
            " 進行中のドラフトを放棄しますか？ ",
        ));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);
    if inner.width < 16 || inner.height < 4 {
        return;
    }

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(2), Constraint::Length(3)])
        .split(inner);

    let msg = tr4(
        app.locale,
        "放弃后将清除当前选牌与连胜断点存档（历史最高记录保留）。若仅想暂离，请按 [Esc] 保留进度。",
        "放棄後將清除當前選牌與連勝斷點存檔（歷史最高紀錄保留）。若僅想暫離，請按 [Esc] 保留進度。",
        "Abandoning clears this run's deck & checkpoint (aggregate stats remain). Press [Esc] to keep it saved.",
        "放棄すると今回の構築と進行データは消去されます（累計記録は保持）。一時中断は [Esc] を押してください。",
    );
    frame.render_widget(
        Paragraph::new(msg)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        rows[0],
    );

    let btn_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(rows[1]);
    app.hit_map.draft_confirm_cancel = Some(btn_cols[0]);
    app.hit_map.draft_confirm_ok = Some(btn_cols[1]);

    let cancel_sel = app.draft_abandon_confirm_cursor == 0;
    let ok_sel = app.draft_abandon_confirm_cursor == 1;

    let b_cancel = Block::default()
        .borders(Borders::ALL)
        .border_type(if cancel_sel {
            BorderType::Double
        } else {
            BorderType::Rounded
        })
        .border_style(Style::default().fg(if cancel_sel { th.accent } else { th.border }));
    let c_in = b_cancel.inner(btn_cols[0]);
    frame.render_widget(b_cancel, btn_cols[0]);
    draw_centered_text(
        frame.buffer_mut(),
        c_in,
        c_in.y,
        tr4(app.locale, "保留进度", "保留進度", "Keep Run", "保持する"),
        Style::default()
            .fg(if cancel_sel { th.accent } else { th.text_muted })
            .add_modifier(if cancel_sel {
                Modifier::BOLD
            } else {
                Modifier::empty()
            }),
    );

    let b_ok = Block::default()
        .borders(Borders::ALL)
        .border_type(if ok_sel {
            BorderType::Double
        } else {
            BorderType::Rounded
        })
        .border_style(Style::default().fg(if ok_sel { th.negative } else { th.border }));
    let o_in = b_ok.inner(btn_cols[1]);
    frame.render_widget(b_ok, btn_cols[1]);
    draw_centered_text(
        frame.buffer_mut(),
        o_in,
        o_in.y,
        tr4(app.locale, "确认放弃", "確認放棄", "Abandon", "放棄する"),
        Style::default()
            .fg(if ok_sel { th.negative } else { th.text_muted })
            .add_modifier(if ok_sel {
                Modifier::BOLD
            } else {
                Modifier::empty()
            }),
    );
}
