// SPDX-License-Identifier: GPL-3.0-only
//! Step-by-step Match Replay Timeline screen powered by `qbt_core::ReplayTimeline` and `qbt_ai`:
//! - Top scrubber bar with progress track, active command summary, score comparison & `[A]` AI Coach toggle
//! - Left: strictly uniform 3x5 board rendering the exact state at `step` (Contract 4 Red Line 1)
//! - Right: step events list, inspected/played card preview, and interactive AI Coach Review panel
//!   showing full-match accuracy %, Top 3 Blunder/Inaccuracy/TurningPoint moments (`[1-3]` direct jump),
//!   and per-step `analyze_decision` recommended move & score delta.

use crate::app::{App, ReplaySession};
use crate::renderer::halfblock::{SpriteSize, render_sprite_on_bg};
use crate::ui::render_status_bar;
use crate::widgets::{
    board::{compute_board_geometry, render_replay_board_cell, render_replay_lane_score},
    card_ability_inline, cost_label, draw_centered_text,
    multipv::{render_multipv_panel, search_mode_label},
    tr, tr4, truncate_ellipsis,
};
use qbt_ai::{BotAction, CoachMomentGrade, ReplayAnalysis, ReplayCoachReport};
use qbt_core::{
    COLS, CardId, Command, EventType, Locale, Player, ROWS, RuleEvent, score_breakdown_with_catalog,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};

pub fn render_replay(frame: &mut Frame, app: &mut App, area: Rect) {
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

    app.hit_map.replay_coach_moments.clear();

    let Some(session) = app.replay_session.clone() else {
        render_status_bar(frame, app, root[2]);
        return;
    };

    let current = session.current_frame();
    let score = score_breakdown_with_catalog(&current.game, app.catalog);
    let played_cell = match current.command {
        Some(Command::Play { row, col, .. }) => Some((row, col)),
        _ => None,
    };

    render_replay_header(
        frame,
        app,
        root[0],
        &session,
        current.command.as_ref(),
        score.scores,
        compact,
    );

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

    render_replay_board(
        frame,
        app,
        body[0],
        &current.game,
        &score,
        played_cell,
        (session.board_row, session.board_col),
    );
    render_replay_sidebar(
        frame,
        app,
        body[1],
        &session,
        &current.game,
        &current.events,
        &score,
        played_cell,
        compact,
    );

    render_status_bar(frame, app, root[2]);
}

#[allow(clippy::too_many_arguments)]
fn render_replay_header(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    session: &ReplaySession,
    command: Option<&Command>,
    scores: [i64; 2],
    compact: bool,
) {
    let step = session.step;
    let max_step = session.max_step();
    let cmd_text = format_command_summary(command, app.locale);
    let track_w: usize = if area.width >= 116 { 16 } else { 8 };
    let knob = (step * track_w.saturating_sub(1))
        .checked_div(max_step)
        .unwrap_or(0);
    let mut track = String::with_capacity(track_w + 4);
    track.push('[');
    for i in 0..track_w {
        if i == knob {
            track.push('●');
        } else if i < knob {
            track.push('━');
        } else {
            track.push('─');
        }
    }
    track.push(']');

    let th = app.theme.palette();
    let g = app.glyphs();
    let coach_key = if g.is_gamepad() {
        g.inspect().to_string()
    } else {
        "[A]".into()
    };
    let mpv_key = if g.is_gamepad() {
        g.pass().to_string()
    } else {
        "[T]".into()
    };
    let coach_badge = if session.coach_enabled {
        let acc = session
            .coach_report
            .as_ref()
            .map(|r| format!("AI Coach {:.0}%", r.accuracy_percent))
            .unwrap_or_else(|| "AI Coach ON".into());
        Span::styled(
            format!("{coach_key}{acc}"),
            Style::default()
                .fg(th.positive)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            format!(
                "{coach_key}{}",
                tr4(app.locale, "AI复盘", "AI複盤", "Coach", "コーチ")
            ),
            Style::default().fg(th.accent),
        )
    };

    let mpv_badge = if session.multipv_enabled {
        Span::styled(
            format!(
                " {mpv_key}Top5 {}",
                search_mode_label(app.multipv_search_mode, app.locale)
            ),
            Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(format!(" {mpv_key}Top5"), Style::default().fg(th.text_dim))
    };

    let line = Line::from(vec![
        Span::styled(
            format!(" {} {step}/{max_step} ", tr(app.locale, "步", "S")),
            Style::default()
                .fg(th.border_focus)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(track, Style::default().fg(th.p1)),
        Span::styled(" │ ", Style::default().fg(th.text_dim)),
        Span::styled(
            format!("P1 {:>2}", scores[0]),
            Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" vs ", Style::default().fg(th.text_dim)),
        Span::styled(
            format!("{:<2} AI", scores[1]),
            Style::default().fg(th.p2).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ ", Style::default().fg(th.text_dim)),
        coach_badge,
        mpv_badge,
        Span::styled(" │ ", Style::default().fg(th.text_dim)),
        Span::styled(cmd_text, Style::default().fg(th.text)),
    ]);

    if compact {
        frame.render_widget(Paragraph::new(line), area);
    } else {
        let title_str = match app.locale {
            Locale::ZhCn => format!(
                " 回放: {} [←/→步进 · A复盘 · 1-3关键步 · Esc返回] ",
                truncate_ellipsis(&session.title_zh, 26)
            ),
            Locale::ZhTw => format!(
                " 回放: {} [←/→步進 · A複盤 · 1-3關鍵步 · Esc返回] ",
                truncate_ellipsis(&session.title_zh, 26)
            ),
            Locale::En => format!(
                " REPLAY: {} [Lt/Rt Step · A Coach · 1-3 Jump · Esc Back] ",
                truncate_ellipsis(&session.title_en, 26)
            ),
            Locale::Ja => format!(
                " リプレイ: {} [←/→移動 · Aコーチ · 1-3重要点 · Esc戻る] ",
                truncate_ellipsis(&session.title_en, 26)
            ),
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(th.border))
            .style(Style::default().bg(th.panel_bg))
            .title(title_str);
        frame.render_widget(Paragraph::new(line).block(block), area);
    }
}

fn format_command_summary(cmd: Option<&Command>, locale: Locale) -> String {
    match cmd {
        None => tr(locale, "开局初始局面", "Initial Board State").into(),
        Some(Command::Mulligan { player, indices }) => {
            let side = if *player == Player::P1 { "P1" } else { "AI" };
            match locale {
                Locale::ZhCn => format!("{side} 换牌 ({}张)", indices.len()),
                Locale::ZhTw => format!("{side} 換牌 ({}張)", indices.len()),
                Locale::En => format!("{side} Mulligan ({})", indices.len()),
                Locale::Ja => format!("{side} マリガン ({}枚)", indices.len()),
            }
        }
        Some(Command::Play {
            player, row, col, ..
        }) => {
            let side = if *player == Player::P1 { "P1" } else { "AI" };
            match locale {
                Locale::ZhCn | Locale::ZhTw => format!("{side} 落牌 → (R{},C{})", row + 1, col + 1),
                Locale::En => format!("{side} Play -> (R{},C{})", row + 1, col + 1),
                Locale::Ja => format!("{side} 配置 → (R{},C{})", row + 1, col + 1),
            }
        }
        Some(Command::Pass { player }) => {
            let side = if *player == Player::P1 { "P1" } else { "AI" };
            format!("{side} PASS")
        }
    }
}

fn render_replay_board(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    game: &qbt_core::Game,
    score: &qbt_core::ScoreBreakdown,
    played_cell: Option<(usize, usize)>,
    cursor: (usize, usize),
) {
    let th = app.theme.palette();
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(th.border_focus))
        .style(Style::default().bg(th.panel_bg))
        .title(tr(
            app.locale,
            " 回放棋盘 (3×5 等高网格 · 点击格查看卡牌) ",
            " Replay Board (Uniform 3x5 · Click to Inspect) ",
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
            let is_played_here = played_cell == Some((r, c));
            let is_cursor = cursor == (r, c);
            render_replay_board_cell(frame, app, game, cell_rect, r, c, is_played_here, is_cursor);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_replay_sidebar(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    session: &ReplaySession,
    game: &qbt_core::Game,
    events: &[RuleEvent],
    score: &qbt_core::ScoreBreakdown,
    played_cell: Option<(usize, usize)>,
    compact: bool,
) {
    let th = app.theme.palette();
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if session.coach_enabled {
            th.border_focus
        } else {
            th.border
        }))
        .style(Style::default().bg(th.panel_bg))
        .title(if session.coach_enabled {
            tr(
                app.locale,
                " AI Coach 深度复盘 [A关闭 · 1-3跳转] ",
                " AI Coach Review [A Off · 1-3 Jump] ",
            )
        } else {
            tr(
                app.locale,
                " 步进事件与复盘 [按A开启AI复盘] ",
                " Step Events & Review [A for AI Coach] ",
            )
        });
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    if session.multipv_enabled {
        let mpv_h = inner.height.min(if compact { 7 } else { 9 });
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(5), Constraint::Length(mpv_h)])
            .split(inner);

        if session.coach_enabled {
            render_ai_coach_panel(frame, app, chunks[0], session);
        } else {
            render_card_or_events_compact(
                frame,
                app,
                chunks[0],
                game,
                events,
                played_cell,
                (session.board_row, session.board_col),
            );
        }
        let mpv_analysis = session
            .step_multipv
            .get(&(session.step, app.multipv_search_mode))
            .and_then(|r| r.as_ref().ok());
        let hotkey_hint = tr4(
            app.locale,
            "T关·S引擎",
            "T關·S引擎",
            "T Off·S Mode",
            "T閉·S切替",
        );
        render_multipv_panel(frame, app, chunks[1], mpv_analysis, hotkey_hint);
        return;
    }

    if session.coach_enabled {
        let coach_h = inner
            .height
            .saturating_sub(if compact { 6 } else { 10 })
            .max(9);
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(5), Constraint::Length(coach_h)])
            .split(inner);

        render_card_or_events_compact(
            frame,
            app,
            chunks[0],
            game,
            events,
            played_cell,
            (session.board_row, session.board_col),
        );
        render_ai_coach_panel(frame, app, chunks[1], session);
        return;
    }

    let card_h: u16 = if !compact && inner.height >= 24 { 8 } else { 4 };
    let coach_h: u16 = if inner.height >= 18 { 4 } else { 3 };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(card_h),
            Constraint::Min(5),
            Constraint::Length(coach_h),
        ])
        .split(inner);

    // 1. Played / Focused Card Summary + Mini12 Sprite
    let focus_coord = played_cell.unwrap_or((session.board_row, session.board_col));
    let focus_card = game.board[focus_coord.0][focus_coord.1]
        .card
        .as_ref()
        .and_then(|c| app.card_def(c.id).map(|def| (c, def)));

    if let Some((placed, def)) = focus_card {
        let info_lines = vec![
            Line::from(vec![
                Span::styled(
                    app.card_name(def.id),
                    Style::default()
                        .fg(if placed.owner == Player::P1 {
                            th.p1
                        } else {
                            th.p2
                        })
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!(" ({})", cost_label(def, app.locale)),
                    Style::default().fg(th.accent),
                ),
            ]),
            Line::from(Span::styled(
                format!(
                    "{}: {} (Base {})",
                    tr(app.locale, "当前战力", "Power"),
                    placed.power,
                    def.power
                ),
                Style::default().fg(th.text),
            )),
            Line::from(Span::styled(
                truncate_ellipsis(
                    &card_ability_inline(def, app.catalog, app.locale),
                    chunks[0].width.saturating_sub(2) as usize * 2,
                ),
                Style::default().fg(th.text_muted),
            )),
        ];

        if card_h >= 8 && chunks[0].width >= 30 {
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
                Paragraph::new(info_lines).wrap(Wrap { trim: true }),
                split[1],
            );
        } else {
            frame.render_widget(
                Paragraph::new(info_lines).wrap(Wrap { trim: true }),
                chunks[0],
            );
        }
    } else {
        let lane_summary = vec![
            Line::from(Span::styled(
                format!(
                    "L1: {} vs {}   L2: {} vs {}   L3: {} vs {}",
                    score.rows[0][0],
                    score.rows[0][1],
                    score.rows[1][0],
                    score.rows[1][1],
                    score.rows[2][0],
                    score.rows[2][1],
                ),
                Style::default().fg(th.text),
            )),
            Line::from(Span::styled(
                tr(
                    app.locale,
                    "按 [←/→] 步进，按 [A] 开启真实 AI Coach 复盘分析",
                    "Use [Lt/Rt] to step, press [A] for live AI Coach review",
                ),
                Style::default().fg(th.text_dim),
            )),
        ];
        frame.render_widget(
            Paragraph::new(lane_summary).wrap(Wrap { trim: true }),
            chunks[0],
        );
    }

    // 2. Step Rule Events Stream
    let ev_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(th.border_subtle))
        .title(format!(
            " {} ({}) ",
            tr(app.locale, "本步结算事件", "Step Events"),
            events.len()
        ));
    let ev_inner = ev_block.inner(chunks[1]);
    frame.render_widget(ev_block, chunks[1]);

    if ev_inner.height > 0 && ev_inner.width > 0 {
        let ev_lines: Vec<Line> = if events.is_empty() {
            vec![Line::from(Span::styled(
                tr(app.locale, "（本步无规则事件）", "(No rule events)"),
                Style::default().fg(th.text_dim),
            ))]
        } else {
            events
                .iter()
                .take(ev_inner.height as usize)
                .map(|ev| format_rule_event_line(ev, app))
                .collect()
        };
        frame.render_widget(Paragraph::new(ev_lines).wrap(Wrap { trim: true }), ev_inner);
    }

    // 3. Collapsed AI Coach Prompt Box
    let coach_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(th.border_subtle))
        .title(tr(
            app.locale,
            " AI Coach 复盘 [按 A 启动] ",
            " AI Coach [Press A] ",
        ));
    let c_inner = coach_block.inner(chunks[2]);
    frame.render_widget(coach_block, chunks[2]);
    if c_inner.height > 0 && c_inner.width > 0 {
        let coach_lines = vec![
            Line::from(Span::styled(
                tr(
                    app.locale,
                    "按 [A] 扫描全盘准确度、Top 3 关键失误与本步最佳推荐行动",
                    "Press [A] for accuracy %, Top 3 blunders & step recommendation",
                ),
                Style::default().fg(th.accent),
            )),
            Line::from(Span::styled(
                format!(
                    "{}: P1 {} vs {} AI (L1 {}/{}, L2 {}/{}, L3 {}/{})",
                    tr(app.locale, "本步比分", "Score"),
                    score.scores[0],
                    score.scores[1],
                    score.rows[0][0],
                    score.rows[0][1],
                    score.rows[1][0],
                    score.rows[1][1],
                    score.rows[2][0],
                    score.rows[2][1],
                ),
                Style::default().fg(th.text_muted),
            )),
        ];
        frame.render_widget(
            Paragraph::new(coach_lines).wrap(Wrap { trim: true }),
            c_inner,
        );
    }
}

fn render_card_or_events_compact(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    game: &qbt_core::Game,
    events: &[RuleEvent],
    played_cell: Option<(usize, usize)>,
    cursor: (usize, usize),
) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    let th = app.theme.palette();
    let focus_coord = played_cell.unwrap_or(cursor);
    let mut lines = Vec::new();
    if let Some(placed) = &game.board[focus_coord.0][focus_coord.1].card
        && let Some(def) = app.card_def(placed.id)
    {
        lines.push(Line::from(vec![
            Span::styled(
                app.card_name(def.id),
                Style::default()
                    .fg(if placed.owner == Player::P1 {
                        th.p1
                    } else {
                        th.p2
                    })
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" ({} P:{})", cost_label(def, app.locale), placed.power),
                Style::default().fg(th.accent),
            ),
        ]));
    }
    let max_ev = area.height.saturating_sub(lines.len() as u16) as usize;
    for ev in events.iter().take(max_ev) {
        lines.push(format_rule_event_line(ev, app));
    }
    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            tr(app.locale, "（本步无规则事件）", "(No rule events)"),
            Style::default().fg(th.text_dim),
        )));
    }
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), area);
}

fn render_ai_coach_panel(frame: &mut Frame, app: &mut App, area: Rect, session: &ReplaySession) {
    let th = app.theme.palette();
    let block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(th.border_focus))
        .title(tr(
            app.locale,
            " ★ AI Coach 全盘与单步分析 ",
            " ★ AI Coach Report & Step Study ",
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 4 || inner.width < 16 {
        return;
    }

    let report_h: u16 = if inner.height >= 12 { 6 } else { 4 };
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(report_h), Constraint::Min(3)])
        .split(inner);

    // 1. Full-match accuracy + Top 3 turning points (clickable + [1]/[2]/[3] jump!)
    if let Some(report) = session.coach_report.as_ref() {
        render_coach_summary(frame, app, v[0], report, session.step);
    } else {
        frame.render_widget(
            Paragraph::new(tr(
                app.locale,
                "未找到可扫描的 P1 决策步。",
                "No scannable P1 decision steps found.",
            ))
            .style(Style::default().fg(th.text_muted)),
            v[0],
        );
    }

    // 2. Current step `analyze_decision` comparison
    let step_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(th.border_subtle))
        .title(format!(
            " {} #{} ",
            tr(app.locale, "本步决策诊断", "Step Analysis"),
            session.step
        ));
    let s_in = step_block.inner(v[1]);
    frame.render_widget(step_block, v[1]);
    if s_in.height == 0 || s_in.width == 0 {
        return;
    }

    match session.step_analyses.get(&session.step) {
        Some(Ok(analysis)) => render_step_analysis(frame, app, s_in, analysis),
        Some(Err(msg)) => {
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    msg.clone(),
                    Style::default().fg(th.text_dim),
                )))
                .wrap(Wrap { trim: true }),
                s_in,
            );
        }
        None => {
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    tr(
                        app.locale,
                        "切换至已落牌/过牌步即可查看推荐行动与评分差。",
                        "Step to any Play/Pass turn to inspect recommended move & score delta.",
                    ),
                    Style::default().fg(th.text_dim),
                )))
                .wrap(Wrap { trim: true }),
                s_in,
            );
        }
    }
}

fn render_coach_summary(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    report: &ReplayCoachReport,
    current_step: usize,
) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    let th = app.theme.palette();

    let acc_color = if report.accuracy_percent >= 85.0 {
        th.positive
    } else if report.accuracy_percent >= 65.0 {
        th.accent
    } else {
        th.negative
    };

    let head = Line::from(vec![
        Span::styled(
            format!(
                "{}: {:.1}%",
                tr(app.locale, "P1准确度", "Accuracy"),
                report.accuracy_percent
            ),
            Style::default().fg(acc_color).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(
                "  ({} {})",
                report.scanned_moves,
                tr(app.locale, "步", "moves")
            ),
            Style::default().fg(th.text_dim),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(head),
        Rect::new(area.x, area.y, area.width, 1),
    );

    if area.height < 2 {
        return;
    }

    if report.moments.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                tr(
                    app.locale,
                    "★ 本局发挥稳健，未发现明显失误或大转折点！",
                    "★ Solid play — no major blunders or turning points!",
                ),
                Style::default().fg(th.positive),
            )))
            .wrap(Wrap { trim: true }),
            Rect::new(area.x, area.y + 1, area.width, area.height - 1),
        );
        return;
    }

    let max_rows = (area.height - 1) as usize;
    for (idx, m) in report.moments.iter().take(3.min(max_rows)).enumerate() {
        let y = area.y + 1 + idx as u16;
        let row_rect = Rect::new(area.x, y, area.width, 1);
        app.hit_map.replay_coach_moments.push((m.step, row_rect));

        let (grade_lbl, grade_color) = match m.grade {
            CoachMomentGrade::Blunder => (tr(app.locale, "大失误", "BLUND"), th.negative),
            CoachMomentGrade::Inaccuracy => (tr(app.locale, "缓手", "INACC"), th.warning),
            CoachMomentGrade::TurningPoint => (tr(app.locale, "转折", "TURN"), th.p1),
        };
        let active_mark = if m.step == current_step { "▶" } else { " " };
        let best_str = format_bot_action(m.best_action, m.best_card_id, app);
        let text = format!(
            "{active_mark}[{}] S{} {grade_lbl} -{:.1} → {best_str}",
            idx + 1,
            m.step,
            m.swing_delta
        );
        let style = if m.step == current_step {
            Style::default()
                .fg(th.select_fg)
                .bg(th.select_bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(grade_color)
        };
        frame.render_widget(
            Paragraph::new(truncate_ellipsis(&text, area.width as usize)).style(style),
            row_rect,
        );
    }
}

fn render_step_analysis(frame: &mut Frame, app: &App, area: Rect, analysis: &ReplayAnalysis) {
    let th = app.theme.palette();
    let actual_str = format_bot_action(analysis.actual.action, analysis.actual.card_id, app);
    let actual_sc = analysis
        .actual
        .score
        .map(|s| format!("{s:+.1}"))
        .unwrap_or_else(|| "--".into());

    let mut lines = vec![Line::from(vec![
        Span::styled(
            tr(app.locale, "实际: ", "Act: "),
            Style::default().fg(th.text_dim),
        ),
        Span::styled(
            truncate_ellipsis(&actual_str, area.width.saturating_sub(14) as usize),
            Style::default().fg(th.text),
        ),
        Span::styled(
            format!(" ({actual_sc})"),
            Style::default().fg(th.text_muted),
        ),
    ])];

    if let Some(ref rec) = analysis.recommended {
        let rec_str = format_bot_action(rec.action, rec.card_id, app);
        let rec_sc = rec
            .score
            .map(|s| format!("{s:+.1}"))
            .unwrap_or_else(|| "--".into());
        let delta_text = match (rec.score, analysis.actual.score) {
            (Some(best), Some(act)) => {
                let diff = (best - act).max(0.0);
                if diff < 0.05 {
                    tr(app.locale, " ★最佳", " ★Best").to_string()
                } else {
                    format!(" Δ-{diff:.1}")
                }
            }
            _ => String::new(),
        };
        lines.push(Line::from(vec![
            Span::styled(
                tr(app.locale, "推荐: ", "Best: "),
                Style::default().fg(th.positive),
            ),
            Span::styled(
                truncate_ellipsis(&rec_str, area.width.saturating_sub(16) as usize),
                Style::default()
                    .fg(th.border_focus)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" ({rec_sc}){delta_text}"),
                Style::default().fg(th.p1),
            ),
        ]));
    }

    for hint in analysis.hints.iter().take(2) {
        lines.push(Line::from(Span::styled(
            format!("· {hint}"),
            Style::default().fg(th.text_muted),
        )));
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), area);
}

fn format_bot_action(action: BotAction, card_id: Option<CardId>, app: &App) -> String {
    match action {
        BotAction::Pass => "PASS".into(),
        BotAction::Play(m) => {
            let name = card_id
                .map(|id| app.card_name(id))
                .unwrap_or_else(|| format!("#{}", m.hand_index + 1));
            format!("{name}({},{})", m.row + 1, m.col + 1)
        }
    }
}

fn format_rule_event_line(ev: &RuleEvent, app: &App) -> Line<'static> {
    let th = app.theme.palette();
    let side = match ev.player {
        Some(Player::P1) => "P1 ",
        Some(Player::P2) => "AI ",
        None => "",
    };
    let card_tag = ev.card_id.map(|id| app.card_name(id)).unwrap_or_default();
    let coord = match (ev.row, ev.col) {
        (Some(r), Some(c)) => format!(" ({},{})", r + 1, c + 1),
        _ => String::new(),
    };

    let (text, color) = match ev.kind {
        EventType::MatchStarted => (
            tr(app.locale, "对局开始", "Match started").to_string(),
            th.text_muted,
        ),
        EventType::MulliganCommitted => (
            format!(
                "{side}{} ({})",
                tr(app.locale, "完成换牌", "Mulligan"),
                ev.amount.unwrap_or(0)
            ),
            th.accent,
        ),
        EventType::CardPlayed => (
            format!(
                "{side}{} {card_tag}{coord}",
                tr(app.locale, "打出", "Played")
            ),
            if ev.player == Some(Player::P1) {
                th.p1
            } else {
                th.p2
            },
        ),
        EventType::CardSpawned => (
            format!(
                "{side}+{} {card_tag}{coord}",
                tr(app.locale, "衍生", "Spawned")
            ),
            th.accent_alt,
        ),
        EventType::CardDestroyed => (
            format!(
                "{side}✕{} {card_tag}{coord}",
                tr(app.locale, "摧毁", "Destroyed")
            ),
            th.negative,
        ),
        EventType::CardReplaced => (
            format!(
                "{side}⇄{} {card_tag}{coord}",
                tr(app.locale, "替换", "Replaced")
            ),
            th.replace_badge,
        ),
        EventType::PowerChanged | EventType::DerivedPowerChanged => (
            format!("{side}{card_tag}{coord} {:+}", ev.amount.unwrap_or(0)),
            if ev.amount.unwrap_or(0) >= 0 {
                th.positive
            } else {
                th.replace_badge
            },
        ),
        EventType::CardEnhanced => (format!("{side}↑{card_tag}{coord}"), th.positive),
        EventType::CardEnfeebled => (format!("{side}↓{card_tag}{coord}"), th.replace_badge),
        EventType::PawnsClaimed => (
            format!(
                "{side}{} R{}{coord}",
                tr(app.locale, "占格", "Claim"),
                ev.amount.unwrap_or(1)
            ),
            th.accent,
        ),
        EventType::TurnPassed => (format!("{side}PASS"), th.text_dim),
        EventType::MatchEnded => (
            tr(app.locale, "对局结束", "Match ended").to_string(),
            th.border_focus,
        ),
        _ => (format!("{side}{:?}{coord}", ev.kind), th.text_dim),
    };

    Line::from(Span::styled(
        format!("· {text}"),
        Style::default().fg(color),
    ))
}
