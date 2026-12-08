// SPDX-License-Identifier: GPL-3.0-only
//! Shinra-8 Cruise Tournament screen (5 Main Elimination Rounds + Round 6 Red XIII Exhibition):
//! - Visual 5+1 Bracket Tree (`BracketEntry` + `BracketNodeStatus` + per-round scores)
//! - Opponent dossier with signature `Mini12` pixel portrait, bilingual `BanterCatalog` intro quote,
//!   15-card deck preview, and Championship reward card showcase
//! - Full lifecycle: Start New Run, Resume In-Progress Run, Advance Round, Retry on Defeat,
//!   Concede / Reset, and Challenge Red XIII Exhibition upon winning the Final.

use crate::app::{App, difficulty_label, from_challenger_difficulty};
use crate::renderer::halfblock::{SpriteSize, render_sprite};
use crate::ui::render_status_bar;
use crate::widgets::{cost_short, draw_centered_text, tr, truncate_ellipsis, truncate_width};
use qbt_core::{
    BanterCatalog, BracketNodeStatus, CardId, DECK_SIZE, Locale, Rarity, TournamentCatalog,
    TournamentSnapshot, TournamentStatus,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};
use std::collections::BTreeMap;

pub fn render_tournament(frame: &mut Frame, app: &mut App, area: Rect) {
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

    app.hit_map.tournament_rows.clear();
    app.hit_map.tournament_btn_primary = None;
    app.hit_map.tournament_btn_secondary = None;
    app.hit_map.tournament_btn_deck = None;

    let snap = app.tournament_session.as_ref().map(|s| s.snapshot());
    render_tournament_header(frame, app, root[0], snap.as_ref(), compact);

    let left_w: u16 = if area.width >= 134 {
        46
    } else if area.width >= 106 {
        38
    } else {
        32
    };
    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(left_w), Constraint::Min(44)])
        .split(root[1]);

    render_bracket_pane(frame, app, body[0], snap.as_ref(), compact);
    render_round_dossier(frame, app, body[1], snap.as_ref(), compact);
    render_status_bar(frame, app, root[2]);
}

fn render_tournament_header(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    snap: Option<&TournamentSnapshot>,
    compact: bool,
) {
    let cat = TournamentCatalog::embedded();
    let rec = &app.career_progress.tournament;
    let status_span = match snap {
        None => Span::styled(
            tr(app.locale, "[未开赛]", "[READY]"),
            Style::default().fg(Color::Gray),
        ),
        Some(s) => match s.status {
            TournamentStatus::InProgress => Span::styled(
                match app.locale {
                    Locale::ZhCn => format!(
                        "[进行中 · 第{}/{}轮 · 剩{}次重赛]",
                        s.current_round, s.main_rounds, s.retries_remaining
                    ),
                    Locale::ZhTw => format!(
                        "[進行中 · 第{}/{}輪 · 剩{}次重賽]",
                        s.current_round, s.main_rounds, s.retries_remaining
                    ),
                    Locale::En => format!(
                        "[LIVE · R{}/{} · {} Retry]",
                        s.current_round, s.main_rounds, s.retries_remaining
                    ),
                    Locale::Ja => format!(
                        "[開催中 · R{}/{} · 残リトライ{}]",
                        s.current_round, s.main_rounds, s.retries_remaining
                    ),
                },
                Style::default()
                    .fg(Color::LightYellow)
                    .add_modifier(Modifier::BOLD),
            ),
            TournamentStatus::Champion => Span::styled(
                tr(app.locale, "[★ 锦标赛冠军!]", "[★ CHAMPION!]"),
                Style::default()
                    .fg(Color::LightGreen)
                    .add_modifier(Modifier::BOLD),
            ),
            TournamentStatus::ExhibitionCleared => Span::styled(
                tr(app.locale, "[★ 全制霸 (含红十三)]", "[★ ALL CLEARED]"),
                Style::default()
                    .fg(Color::LightCyan)
                    .add_modifier(Modifier::BOLD),
            ),
            TournamentStatus::Eliminated => Span::styled(
                tr(app.locale, "[✕ 已淘汰]", "[✕ ELIMINATED]"),
                Style::default()
                    .fg(Color::LightRed)
                    .add_modifier(Modifier::BOLD),
            ),
        },
    };

    let career_stat = match app.locale {
        Locale::ZhCn => format!(
            "夺冠 {} 次 · 最佳 {} 胜{}",
            rec.championships,
            rec.best_run_wins,
            if rec.exhibition_cleared {
                " · ★EX"
            } else {
                ""
            }
        ),
        Locale::ZhTw => format!(
            "奪冠 {} 次 · 最佳 {} 勝{}",
            rec.championships,
            rec.best_run_wins,
            if rec.exhibition_cleared {
                " · ★EX"
            } else {
                ""
            }
        ),
        Locale::En => format!(
            "Titles: {} · Best: {}W{}",
            rec.championships,
            rec.best_run_wins,
            if rec.exhibition_cleared {
                " · ★EX"
            } else {
                ""
            }
        ),
        Locale::Ja => format!(
            "優勝 {} 回 · 最高 {} 勝{}",
            rec.championships,
            rec.best_run_wins,
            if rec.exhibition_cleared {
                " · ★EX"
            } else {
                ""
            }
        ),
    };

    let line = Line::from(vec![
        Span::styled(
            format!(" {} ", cat.name(app.locale)),
            Style::default()
                .fg(Color::LightYellow)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("│ ", Style::default().fg(Color::DarkGray)),
        status_span,
        Span::styled(" │ ", Style::default().fg(Color::DarkGray)),
        Span::styled(career_stat, Style::default().fg(Color::LightCyan)),
    ]);

    if compact {
        frame.render_widget(Paragraph::new(line), area);
    } else {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(tr(
                app.locale,
                " Shinra-8 游轮锦标赛 (5+1) · [↑/↓]选轮 [Enter]开始/继续 [D]换牌组 [Esc]大厅 ",
                " Shinra-8 Tournament (5+1) · [Up/Dn]Round [Enter]Play/Resume [D]Deck [Esc]Lobby ",
            ));
        frame.render_widget(Paragraph::new(line).block(block), area);
    }
}

fn render_bracket_pane(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    snap: Option<&TournamentSnapshot>,
    compact: bool,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(Color::White))
        .title(tr(
            app.locale,
            " 5+1 晋级对阵树 (Bracket) ",
            " 5+1 Elimination Bracket ",
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 6 || inner.width < 16 {
        return;
    }

    let cat = TournamentCatalog::embedded();
    let rounds = cat.rounds();
    let stride: u16 = if !compact && inner.height >= (rounds.len() as u16) * 2 + 5 {
        2
    } else {
        1
    };

    let mut y = inner.y;
    for (idx, round) in rounds.iter().enumerate() {
        if round.is_exhibition && y + 1 < inner.y + inner.height {
            let sep = tr(
                app.locale,
                " ── 冠军解锁 · 特别表演赛 ──",
                " -- Champion Bonus Exhibition --",
            );
            frame.buffer_mut().set_string(
                inner.x,
                y,
                truncate_width(sep, inner.width as usize),
                Style::default().fg(Color::Magenta),
            );
            y += 1;
        }
        if y >= inner.y + inner.height {
            break;
        }

        let item_h = stride.min(inner.y + inner.height - y);
        let row_rect = Rect::new(inner.x, y, inner.width, item_h);
        app.hit_map.tournament_rows.push((idx, row_rect));

        let selected = idx == app.tournament_cursor;
        let bracket_node = snap.and_then(|s| s.bracket.get(idx));
        let status = bracket_node
            .map(|b| b.status)
            .unwrap_or(if round.is_exhibition {
                BracketNodeStatus::Locked
            } else {
                BracketNodeStatus::Pending
            });

        let (badge, status_color) = match status {
            BracketNodeStatus::Won => ("★胜", Color::LightGreen),
            BracketNodeStatus::Active => ("▶战", Color::LightYellow),
            BracketNodeStatus::Lost => ("✕败", Color::LightRed),
            BracketNodeStatus::Locked => ("×锁", Color::DarkGray),
            BracketNodeStatus::Pending => ("·待", Color::Gray),
        };
        let score_suffix = match bracket_node.and_then(|b| b.player_score.zip(b.opponent_score)) {
            Some((p1, p2)) => format!(" [{p1}:{p2}]"),
            None => String::new(),
        };
        let connector = if round.is_exhibition {
            "EX"
        } else {
            match idx {
                0 => "R1",
                1 => "R2",
                2 => "R3",
                3 => "SF",
                _ => "FN",
            }
        };
        let cur = if selected { ">" } else { " " };
        let line1 = format!(
            "{cur}[{connector}] {badge} {}{score_suffix}",
            round.opponent_name(app.locale)
        );
        let title_style = if selected {
            Style::default()
                .fg(Color::LightYellow)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(status_color)
        };
        frame.buffer_mut().set_string(
            inner.x,
            y,
            truncate_ellipsis(&line1, inner.width as usize),
            title_style,
        );

        if stride >= 2 && y + 1 < inner.y + inner.height {
            let sub = format!(
                "     {} · {} ({})",
                round.stage_name(app.locale),
                round.opponent_strategy,
                difficulty_label(from_challenger_difficulty(round.difficulty), app.locale)
            );
            frame.buffer_mut().set_string(
                inner.x,
                y + 1,
                truncate_ellipsis(&sub, inner.width as usize),
                Style::default().fg(Color::DarkGray),
            );
        }
        y += item_h;
    }

    // Bottom rules & championship reward summary
    if y + 2 < inner.y + inner.height {
        let foot_y = inner.y + inner.height - 2;
        let rewards_str: Vec<String> = cat
            .championship_reward_cards()
            .iter()
            .take(2)
            .map(|&id| format!("#{id:03} {}", app.card_name(id)))
            .collect();
        let rw_line = format!(
            "{}{}",
            tr(app.locale, "夺冠奖品: ", "Champion Reward: "),
            rewards_str.join(" · ")
        );
        frame.buffer_mut().set_string(
            inner.x + 1,
            foot_y,
            truncate_ellipsis(&rw_line, inner.width.saturating_sub(2) as usize),
            Style::default().fg(Color::LightCyan),
        );
        draw_centered_text(
            frame.buffer_mut(),
            inner,
            foot_y + 1,
            tr(
                app.locale,
                "每轮享 1 次重赛机会 · 自动断点存档",
                "1 Retry/Round · Auto-Checkpoint Resume",
            ),
            Style::default().fg(Color::DarkGray),
        );
    }
}

fn render_round_dossier(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    snap: Option<&TournamentSnapshot>,
    compact: bool,
) {
    let cat = TournamentCatalog::embedded();
    let rounds = cat.rounds();
    let Some(round) = rounds.get(app.tournament_cursor.min(rounds.len().saturating_sub(1))) else {
        return;
    };

    let outer = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if round.is_exhibition {
            Color::Magenta
        } else {
            Color::DarkGray
        }))
        .title(format!(
            " {} · {} ",
            round.stage_name(app.locale),
            round.opponent_name(app.locale)
        ));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    if inner.height < 6 || inner.width < 22 {
        return;
    }

    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(if compact { 5 } else { 8 }),
            Constraint::Min(4),
            Constraint::Length(if compact { 4 } else { 5 }),
        ])
        .split(inner);

    // 1. Opponent profile + Banter intro quote + signature sprite
    let banter = BanterCatalog::embedded().intro(&round.opponent_id, app.locale);
    let mut info = vec![
        Line::from(vec![
            Span::styled(
                round.opponent_name(app.locale).to_string(),
                Style::default()
                    .fg(if round.is_exhibition {
                        Color::Magenta
                    } else {
                        Color::LightYellow
                    })
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("  [{}]", round.stage_name(app.locale)),
                Style::default().fg(Color::LightCyan),
            ),
        ]),
        Line::from(Span::styled(
            format!(
                "AI: {} ({})",
                round.opponent_strategy,
                difficulty_label(from_challenger_difficulty(round.difficulty), app.locale)
            ),
            Style::default().fg(Color::Yellow),
        )),
    ];
    if let Some(quote) = banter {
        info.push(Line::from(Span::styled(
            format!("「{quote}」"),
            Style::default().fg(Color::White),
        )));
    }
    if round.is_exhibition {
        info.push(Line::from(Span::styled(
            tr(
                app.locale,
                "★ 赢得第 5 轮决赛（雷吉娜）夺冠后解锁本场特别表演赛！",
                "★ Unlocked after defeating Regina in Round 5 Final!",
            ),
            Style::default()
                .fg(Color::Magenta)
                .add_modifier(Modifier::BOLD),
        )));
    }

    let sig_id = round
        .opponent_deck
        .iter()
        .copied()
        .rev()
        .find(|&id| {
            app.card_def(id)
                .is_some_and(|c| c.rarity == Rarity::Legendary)
        })
        .or_else(|| round.opponent_deck.last().copied());
    let sig_card = sig_id.and_then(|id| app.card_def(id));

    if !compact && v[0].width >= 46 && v[0].height >= 7 && sig_card.is_some() {
        let h = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(14), Constraint::Min(28)])
            .split(v[0]);
        if let Some(def) = sig_card {
            let spr = app.sprites.resolve(def);
            render_sprite(
                frame.buffer_mut(),
                h[0],
                &spr,
                SpriteSize::Mini12,
                app.graphics,
                app.backdrop,
                &def.short_name,
            );
        }
        frame.render_widget(Paragraph::new(info).wrap(Wrap { trim: true }), h[1]);
    } else {
        frame.render_widget(Paragraph::new(info).wrap(Wrap { trim: true }), v[0]);
    }

    // 2. Opponent 15-card deck preview
    let roster_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(Color::DarkGray))
        .title(tr(
            app.locale,
            " 对手专属 15 张牌组 ",
            " Opponent 15-Card Deck ",
        ));
    let r_in = roster_block.inner(v[1]);
    frame.render_widget(roster_block, v[1]);
    if r_in.height > 0 && r_in.width > 0 {
        let mut counts: BTreeMap<CardId, usize> = BTreeMap::new();
        for &id in &round.opponent_deck {
            *counts.entry(id).or_insert(0) += 1;
        }
        let entries: Vec<(CardId, usize)> = counts.into_iter().collect();
        let cols = if r_in.width >= 48 { 2 } else { 1 };
        let rows_avail = r_in.height as usize;
        let col_w = r_in.width / cols as u16;

        for (idx, &(id, count)) in entries.iter().enumerate() {
            let col = if cols == 2 {
                idx / rows_avail.max(1)
            } else {
                0
            };
            let row = if cols == 2 {
                idx % rows_avail.max(1)
            } else {
                idx
            };
            if col >= cols || row >= rows_avail {
                continue;
            }
            let Some(def) = app.card_def(id) else {
                continue;
            };
            let x = r_in.x + (col as u16) * col_w;
            let y = r_in.y + row as u16;
            let text = format!(
                "● ×{count} {:<2} P:{:<2} {}",
                cost_short(def),
                def.power,
                app.card_name(id)
            );
            let style = Style::default().fg(if def.rarity == Rarity::Legendary {
                Color::Magenta
            } else {
                Color::White
            });
            frame.buffer_mut().set_string(
                x,
                y,
                truncate_ellipsis(&text, col_w.saturating_sub(1) as usize),
                style,
            );
        }
    }

    // 3. Active Deck Bar + Primary/Secondary Tournament Controls
    let act_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(Color::DarkGray))
        .title(tr(
            app.locale,
            " 参赛配置 [D]换牌组 [Z]新手卡组 [Enter]行动 [X]重开/认输 ",
            " Entry Setup [D]Deck [Z]Starter [Enter]Action [X]Reset/Concede ",
        ));
    let a_in = act_block.inner(v[2]);
    frame.render_widget(act_block, v[2]);
    if a_in.height < 2 || a_in.width < 20 {
        return;
    }

    let deck_ok = app.validate_active_deck_for_battle().is_ok();
    let deck_len = app.active_deck_cards().len();
    let deck_line = Line::from(vec![
        Span::styled("[D] ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            truncate_ellipsis(
                &format!("{} ({deck_len}/{DECK_SIZE})", app.active_deck_label()),
                a_in.width.saturating_sub(14) as usize,
            ),
            Style::default()
                .fg(if deck_ok {
                    Color::LightCyan
                } else {
                    Color::LightRed
                })
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            if deck_ok {
                tr(app.locale, " [可参赛]", " [READY]")
            } else {
                tr(app.locale, " [缺卡!按Z]", " [LOCKED]")
            },
            Style::default().fg(if deck_ok {
                Color::LightGreen
            } else {
                Color::LightRed
            }),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(deck_line),
        Rect::new(a_in.x, a_in.y, a_in.width, 1),
    );

    if a_in.height >= 2 {
        let btn_y = a_in.y + 1;
        let btn_h = a_in.height.saturating_sub(1).min(3);
        let primary_w = (a_in.width * 5) / 10;
        let sec_w = (a_in.width * 3) / 10;
        let deck_w = a_in.width.saturating_sub(primary_w + sec_w);
        let r_pri = Rect::new(a_in.x, btn_y, primary_w.saturating_sub(1), btn_h);
        let r_sec = Rect::new(a_in.x + primary_w, btn_y, sec_w.saturating_sub(1), btn_h);
        let r_deck = Rect::new(a_in.x + primary_w + sec_w, btn_y, deck_w, btn_h);
        app.hit_map.tournament_btn_primary = Some(r_pri);
        app.hit_map.tournament_btn_secondary = Some(r_sec);
        app.hit_map.tournament_btn_deck = Some(r_deck);

        let (pri_lbl, pri_col, sec_lbl) = match snap {
            None => (
                tr(
                    app.locale,
                    "[Enter] 开启新届锦标赛",
                    "[Enter] Start Tournament",
                ),
                Color::LightYellow,
                tr(app.locale, "[N] 新开", "[N] New"),
            ),
            Some(s) if s.can_advance => (
                tr(app.locale, "[Enter] 晋级下一轮!", "[Enter] Next Round!"),
                Color::LightGreen,
                tr(app.locale, "[X] 重开", "[X] Reset"),
            ),
            Some(s) if s.can_start_exhibition => (
                tr(app.locale, "[Enter] 挑战红十三EX!", "[Enter] Red XIII EX!"),
                Color::Magenta,
                tr(app.locale, "[N] 新开", "[N] New"),
            ),
            Some(s) if s.can_retry => (
                tr(app.locale, "[Enter] 消耗重赛重试", "[Enter] Retry Round"),
                Color::LightYellow,
                tr(app.locale, "[X] 认输", "[X] Concede"),
            ),
            Some(s) if !s.round_settled && s.status == TournamentStatus::InProgress => (
                tr(app.locale, "[Enter] 继续当前对局", "[Enter] Resume Match"),
                Color::LightCyan,
                tr(app.locale, "[X] 放弃", "[X] Abandon"),
            ),
            Some(_) => (
                tr(
                    app.locale,
                    "[Enter] 开启新届锦标赛",
                    "[Enter] New Tournament",
                ),
                Color::LightYellow,
                tr(app.locale, "[X] 清空", "[X] Clear"),
            ),
        };

        render_box_btn(frame, r_pri, pri_lbl, BorderType::Double, pri_col);
        render_box_btn(frame, r_sec, sec_lbl, BorderType::Rounded, Color::Gray);
        render_box_btn(
            frame,
            r_deck,
            tr(app.locale, "[D] 牌组", "[D] Deck"),
            BorderType::Rounded,
            Color::LightCyan,
        );
    }
}

fn render_box_btn(
    frame: &mut Frame,
    rect: Rect,
    label: &str,
    border_type: BorderType,
    color: Color,
) {
    if rect.width == 0 || rect.height == 0 {
        return;
    }
    if rect.height >= 3 {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(border_type)
            .border_style(Style::default().fg(color));
        let inner = block.inner(rect);
        frame.render_widget(block, rect);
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
