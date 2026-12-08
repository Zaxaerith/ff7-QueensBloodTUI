// SPDX-License-Identifier: GPL-3.0-only
//! Gold Saucer screen:
//! - Tab 1: 6 Special-Rule Single-Match Challenges (`High Ground`, `Outflanked`,
//!   `Don't Fear, MAI's Here`, `Luxury Real Estate`, `Behind Enemy Lines`, `Chadley the Callous`)
//! - Tab 2: 3 Multi-Round Survival Gauntlets (`Boot Camp` 3R, `Extreme Survival` 4R,
//!   `Nightmare Survival` 5R) with shared 15-card deck, carried-over hand preview,
//!   Bronze/Silver/Gold target bar, bonus-draw lane & no-draw indicators, and checkpoint resume.

use crate::app::{App, GoldSaucerTab, difficulty_label, from_challenger_difficulty};
use crate::renderer::halfblock::{SpriteSize, render_sprite};
use crate::ui::render_status_bar;
use crate::widgets::{cost_short, draw_centered_text, tr, truncate_ellipsis, truncate_width};
use qbt_core::{
    CardId, DECK_SIZE, GoldSaucerCatalog, GoldSaucerChallengeDef, GoldSaucerGimmick, Locale,
    Rarity, SurvivalChallengeDef, SurvivalMedal, SurvivalSnapshot,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};
use std::collections::BTreeMap;
use unicode_width::UnicodeWidthStr;

fn gimmick_tag(g: GoldSaucerGimmick, locale: Locale) -> (&'static str, Color) {
    match (locale, g) {
        (Locale::ZhCn, GoldSaucerGimmick::Terrain) => ("地形+2", Color::LightYellow),
        (Locale::ZhCn, GoldSaucerGimmick::Formation) => ("阵型战", Color::LightCyan),
        (Locale::ZhCn, GoldSaucerGimmick::SupportHand) => ("支援牌", Color::Magenta),
        (Locale::ZhTw, GoldSaucerGimmick::Terrain) => ("地形+2", Color::LightYellow),
        (Locale::ZhTw, GoldSaucerGimmick::Formation) => ("陣型戰", Color::LightCyan),
        (Locale::ZhTw, GoldSaucerGimmick::SupportHand) => ("支援牌", Color::Magenta),
        (Locale::En, GoldSaucerGimmick::Terrain) => ("Terrain", Color::LightYellow),
        (Locale::En, GoldSaucerGimmick::Formation) => ("Form.", Color::LightCyan),
        (Locale::En, GoldSaucerGimmick::SupportHand) => ("Support", Color::Magenta),
        (Locale::Ja, GoldSaucerGimmick::Terrain) => ("地形+2", Color::LightYellow),
        (Locale::Ja, GoldSaucerGimmick::Formation) => ("陣形戦", Color::LightCyan),
        (Locale::Ja, GoldSaucerGimmick::SupportHand) => ("支援札", Color::Magenta),
    }
}

fn medal_badge(medal: Option<SurvivalMedal>, locale: Locale) -> (&'static str, Color) {
    match (locale, medal) {
        (Locale::ZhCn | Locale::ZhTw | Locale::Ja, Some(SurvivalMedal::Gold)) => {
            ("★金", Color::LightYellow)
        }
        (Locale::ZhCn | Locale::ZhTw | Locale::Ja, Some(SurvivalMedal::Silver)) => {
            ("●银", Color::White)
        }
        (Locale::ZhCn | Locale::ZhTw | Locale::Ja, Some(SurvivalMedal::Bronze)) => {
            ("·铜", Color::Yellow)
        }
        (Locale::En, Some(SurvivalMedal::Gold)) => ("★GLD", Color::LightYellow),
        (Locale::En, Some(SurvivalMedal::Silver)) => ("●SLV", Color::White),
        (Locale::En, Some(SurvivalMedal::Bronze)) => ("·BRZ", Color::Yellow),
        (_, None) => ("  -", Color::DarkGray),
    }
}

pub fn render_gold_saucer(frame: &mut Frame, app: &mut App, area: Rect) {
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

    app.hit_map.gold_saucer_tabs.clear();
    app.hit_map.gold_saucer_rows.clear();
    app.hit_map.gold_saucer_btn_primary = None;
    app.hit_map.gold_saucer_btn_secondary = None;
    app.hit_map.gold_saucer_btn_deck = None;

    render_gs_header(frame, app, root[0], compact);

    let left_w: u16 = if area.width >= 134 {
        44
    } else if area.width >= 106 {
        36
    } else {
        30
    };
    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(left_w), Constraint::Min(44)])
        .split(root[1]);

    match app.gold_saucer_tab {
        GoldSaucerTab::Challenges => {
            render_challenge_list(frame, app, body[0], compact);
            render_challenge_dossier(frame, app, body[1], compact);
        }
        GoldSaucerTab::Survival => {
            render_survival_list(frame, app, body[0], compact);
            render_survival_dossier(frame, app, body[1], compact);
        }
    }

    render_status_bar(frame, app, root[2]);
}

fn render_gs_header(frame: &mut Frame, app: &mut App, area: Rect, compact: bool) {
    let inner = if compact {
        area
    } else {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(tr(
                app.locale,
                " 金碟游乐场 · [Tab/←/→]切换 特殊挑战/生存战 [↑/↓]选择 [Enter]开战 [Esc]大厅 ",
                " Gold Saucer · [Tab/Lt/Rt]Challenges/Survival [Up/Dn]Select [Enter]Play [Esc]Lobby ",
            ));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        inner
    };

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let cat = GoldSaucerCatalog::embedded();
    let ch_done = cat
        .challenges()
        .iter()
        .filter(|c| {
            app.career_progress
                .gold_saucer
                .get(&c.id)
                .is_some_and(|r| r.wins > 0)
        })
        .count();
    let surv_done = cat
        .survival_challenges()
        .iter()
        .filter(|s| {
            app.career_progress
                .survival
                .get(&s.id)
                .is_some_and(|r| r.clears > 0 || r.best_medal.is_some())
        })
        .count();

    let mut x = inner.x + 1;
    let y = inner.y;
    let right = inner.x + inner.width;

    let title = tr(app.locale, "金碟游乐场", "GOLD SAUCER");
    let tw = title.width() as u16;
    if x + tw < right {
        frame.buffer_mut().set_string(
            x,
            y,
            title,
            Style::default()
                .fg(Color::LightYellow)
                .add_modifier(Modifier::BOLD),
        );
        x += tw + 2;
    }

    let tabs = [
        (
            GoldSaucerTab::Challenges,
            match app.locale {
                Locale::ZhCn => format!(" 特殊挑战 ({ch_done}/{}) ", cat.challenges().len()),
                Locale::ZhTw => format!(" 特殊挑戰 ({ch_done}/{}) ", cat.challenges().len()),
                Locale::En => format!(" Challenges ({ch_done}/{}) ", cat.challenges().len()),
                Locale::Ja => format!(" 特殊挑戦 ({ch_done}/{}) ", cat.challenges().len()),
            },
        ),
        (
            GoldSaucerTab::Survival,
            match app.locale {
                Locale::ZhCn => format!(
                    " 多轮生存战 ({surv_done}/{}) ",
                    cat.survival_challenges().len()
                ),
                Locale::ZhTw => format!(
                    " 多輪生存戰 ({surv_done}/{}) ",
                    cat.survival_challenges().len()
                ),
                Locale::En => format!(
                    " Survival ({surv_done}/{}) ",
                    cat.survival_challenges().len()
                ),
                Locale::Ja => format!(
                    " サバイバル ({surv_done}/{}) ",
                    cat.survival_challenges().len()
                ),
            },
        ),
    ];

    for (tab, label) in tabs {
        let w = (label.width() as u16).min(right.saturating_sub(x));
        if w < 4 {
            break;
        }
        let rect = Rect::new(x, y, w, 1);
        app.hit_map.gold_saucer_tabs.push((tab, rect));
        let active = app.gold_saucer_tab == tab;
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
            .set_string(x, y, truncate_width(&label, w as usize), style);
        x = x.saturating_add(w + 1);
    }

    if let Some(ref sess) = app.survival_session
        && !sess.status().is_finished()
        && x + 10 < right
    {
        let tag = match app.locale {
            Locale::ZhCn => format!(
                "│ ★生存续打 R{}/{}",
                sess.current_round(),
                sess.total_rounds()
            ),
            Locale::ZhTw => format!(
                "│ ★生存續打 R{}/{}",
                sess.current_round(),
                sess.total_rounds()
            ),
            Locale::En => format!(
                "│ ★Resume R{}/{}",
                sess.current_round(),
                sess.total_rounds()
            ),
            Locale::Ja => format!("│ ★再開 R{}/{}", sess.current_round(), sess.total_rounds()),
        };
        frame.buffer_mut().set_string(
            x,
            y,
            truncate_width(&tag, right.saturating_sub(x) as usize),
            Style::default()
                .fg(Color::LightGreen)
                .add_modifier(Modifier::BOLD),
        );
    }
}

fn render_challenge_list(frame: &mut Frame, app: &mut App, area: Rect, compact: bool) {
    let cat = GoldSaucerCatalog::embedded();
    let list = cat.challenges();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(Color::White))
        .title(format!(
            " {} ({}) ",
            tr(app.locale, "特殊规则挑战", "Special Challenges"),
            list.len()
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 3 || inner.width < 12 {
        return;
    }

    let stride: u16 = if !compact && inner.height >= (list.len() as u16) * 2 + 2 {
        2
    } else {
        1
    };
    let cursor = app.gold_saucer_cursor.min(list.len().saturating_sub(1));

    for (idx, ch) in list.iter().enumerate() {
        let y = inner.y + (idx as u16) * stride;
        if y >= inner.y + inner.height {
            break;
        }
        let item_h = stride.min(inner.y + inner.height - y);
        let rect = Rect::new(inner.x, y, inner.width, item_h);
        app.hit_map.gold_saucer_rows.push((idx, rect));

        let selected = idx == cursor;
        let rec = app.career_progress.gold_saucer.get(&ch.id);
        let cleared = rec.is_some_and(|r| r.wins > 0);
        let mark = if cleared { "★" } else { "·" };
        let cur = if selected { ">" } else { " " };
        let (gtag, gcol) = gimmick_tag(ch.gimmick, app.locale);

        let line1 = format!("{cur}{mark} [{gtag}] {}", ch.name(app.locale));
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
            truncate_ellipsis(&line1, inner.width as usize),
            style,
        );

        if stride >= 2 && y + 1 < inner.y + inner.height {
            let best = rec
                .filter(|r| r.wins > 0)
                .map(|r| format!(" · 最高分 {}", r.best_score))
                .unwrap_or_default();
            let sub = format!(
                "    {} · 奖 #{:03}{best}",
                ch.opponent_name(app.locale),
                ch.reward_card_id
            );
            frame.buffer_mut().set_string(
                inner.x,
                y + 1,
                truncate_ellipsis(&sub, inner.width as usize),
                Style::default().fg(if selected { gcol } else { Color::DarkGray }),
            );
        }
    }
}

fn render_challenge_dossier(frame: &mut Frame, app: &mut App, area: Rect, compact: bool) {
    let list = GoldSaucerCatalog::embedded().challenges();
    let Some(ch) = list.get(app.gold_saucer_cursor.min(list.len().saturating_sub(1))) else {
        return;
    };
    render_challenge_dossier_inner(frame, app, area, ch, compact);
}

fn render_challenge_dossier_inner(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    ch: &GoldSaucerChallengeDef,
    compact: bool,
) {
    let rec = app.career_progress.gold_saucer.get(&ch.id);
    let cleared = rec.is_some_and(|r| r.wins > 0);
    let (gtag, gcol) = gimmick_tag(ch.gimmick, app.locale);

    let outer = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray))
        .title(format!(" {} · [{gtag}] ", ch.name(app.locale)));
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

    let bonus_tiles = ch
        .opening_board
        .iter()
        .filter(|t| t.tile_bonus.is_some_and(|b| b != 0))
        .count();
    let mut rule_parts = Vec::new();
    if bonus_tiles > 0 {
        rule_parts.push(match app.locale {
            Locale::ZhCn | Locale::ZhTw => format!("{bonus_tiles} 格地形加成(+2)"),
            Locale::En => format!("{bonus_tiles} Terrain Bonus Tiles"),
            Locale::Ja => format!("地形ボーナス(+2) ×{bonus_tiles}"),
        });
    }
    if !ch.bonus_player_hand.is_empty() {
        let names: Vec<String> = ch
            .bonus_player_hand
            .iter()
            .take(2)
            .map(|&id| app.card_name(id))
            .collect();
        rule_parts.push(match app.locale {
            Locale::ZhCn => format!("附赠手牌: {}", names.join("/")),
            Locale::ZhTw => format!("附贈手牌: {}", names.join("/")),
            Locale::En => format!("Bonus Hand: {}", names.join("/")),
            Locale::Ja => format!("追加手札: {}", names.join("/")),
        });
    }
    if ch.no_turn_draw {
        rule_parts.push(tr(app.locale, "[无抽牌]", "[No Draw]").into());
    }
    if rule_parts.is_empty() {
        rule_parts.push(tr(app.locale, "特殊开局棋盘阵型", "Special Opening Formation").into());
    }

    let badge = if cleared {
        Span::styled(
            tr(app.locale, " [★ 已通关]", " [★ CLEARED]"),
            Style::default()
                .fg(Color::LightGreen)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            tr(app.locale, " [未通关]", " [NEW]"),
            Style::default().fg(Color::DarkGray),
        )
    };

    let info = vec![
        Line::from(vec![
            Span::styled(
                ch.name(app.locale).to_string(),
                Style::default()
                    .fg(Color::LightYellow)
                    .add_modifier(Modifier::BOLD),
            ),
            badge,
        ]),
        Line::from(vec![
            Span::styled(format!("[{gtag}] "), Style::default().fg(gcol)),
            Span::styled(
                rule_parts.join(" · "),
                Style::default().fg(Color::LightCyan),
            ),
        ]),
        Line::from(Span::styled(
            ch.summary(app.locale).to_string(),
            Style::default().fg(Color::White),
        )),
        Line::from(vec![
            Span::styled(
                format!(
                    "vs {} ({}) │ ",
                    ch.opponent_name(app.locale),
                    difficulty_label(
                        from_challenger_difficulty(ch.default_difficulty),
                        app.locale
                    )
                ),
                Style::default().fg(Color::Yellow),
            ),
            Span::styled(
                format!(
                    "{}: #{:03} {}",
                    tr(app.locale, "奖励卡", "Reward"),
                    ch.reward_card_id,
                    app.card_name(ch.reward_card_id)
                ),
                Style::default().fg(Color::LightGreen),
            ),
        ]),
    ];

    let sig_card = app.card_def(ch.reward_card_id);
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

    // Opponent 15-card deck preview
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
    render_compact_deck_grid(frame, app, r_in, &ch.opponent_deck);

    // Launch & Active Deck footer
    render_gs_action_footer(
        frame,
        app,
        v[2],
        tr(
            app.locale,
            "[Enter] 开始特殊挑战",
            "[Enter] Start Challenge",
        ),
        Color::LightYellow,
        None,
    );
}

fn render_survival_list(frame: &mut Frame, app: &mut App, area: Rect, compact: bool) {
    let list = GoldSaucerCatalog::embedded().survival_challenges();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(Color::White))
        .title(format!(
            " {} ({}) ",
            tr(app.locale, "多轮生存战", "Survival Gauntlets"),
            list.len()
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 3 || inner.width < 12 {
        return;
    }

    let stride: u16 = if !compact && inner.height >= (list.len() as u16) * 3 + 2 {
        3
    } else if inner.height > (list.len() as u16) * 2 {
        2
    } else {
        1
    };
    let cursor = app.gold_saucer_cursor.min(list.len().saturating_sub(1));

    for (idx, surv) in list.iter().enumerate() {
        let y = inner.y + (idx as u16) * stride;
        if y >= inner.y + inner.height {
            break;
        }
        let item_h = stride.min(inner.y + inner.height - y);
        let rect = Rect::new(inner.x, y, inner.width, item_h);
        app.hit_map.gold_saucer_rows.push((idx, rect));

        let selected = idx == cursor;
        let rec = app.career_progress.survival.get(&surv.id);
        let (mbadge, mcol) = medal_badge(rec.and_then(|r| r.best_medal), app.locale);
        let active_tag = app
            .survival_session
            .as_ref()
            .filter(|s| s.challenge_id() == surv.id && !s.status().is_finished())
            .map(|s| format!(" [续打 R{}/{}]", s.current_round(), s.total_rounds()))
            .unwrap_or_default();
        let cur = if selected { ">" } else { " " };
        let line1 = format!(
            "{cur}[{mbadge}] {} ({}R){active_tag}",
            surv.name(app.locale),
            surv.rounds.len()
        );
        let style = if selected {
            Style::default()
                .fg(Color::LightYellow)
                .add_modifier(Modifier::BOLD)
        } else if rec.and_then(|r| r.best_medal).is_some() {
            Style::default().fg(mcol)
        } else {
            Style::default().fg(Color::White)
        };
        frame.buffer_mut().set_string(
            inner.x,
            y,
            truncate_ellipsis(&line1, inner.width as usize),
            style,
        );

        if stride >= 2 && y + 1 < inner.y + inner.height {
            let sub = match app.locale {
                Locale::ZhCn => format!(
                    "    目标 铜{} / 银{} / 金{} · 奖 #{:03}",
                    surv.targets.bronze,
                    surv.targets.silver,
                    surv.targets.gold,
                    surv.reward_card_id
                ),
                Locale::ZhTw => format!(
                    "    目標 銅{} / 銀{} / 金{} · 獎 #{:03}",
                    surv.targets.bronze,
                    surv.targets.silver,
                    surv.targets.gold,
                    surv.reward_card_id
                ),
                Locale::En => format!(
                    "    Targets B:{} S:{} G:{} · #{:03}",
                    surv.targets.bronze,
                    surv.targets.silver,
                    surv.targets.gold,
                    surv.reward_card_id
                ),
                Locale::Ja => format!(
                    "    目標 銅{} / 銀{} / 金{} · 報酬 #{:03}",
                    surv.targets.bronze,
                    surv.targets.silver,
                    surv.targets.gold,
                    surv.reward_card_id
                ),
            };
            frame.buffer_mut().set_string(
                inner.x,
                y + 1,
                truncate_ellipsis(&sub, inner.width as usize),
                Style::default().fg(Color::Gray),
            );
        }
        if stride >= 3 && y + 2 < inner.y + inner.height {
            let best_line = match rec {
                Some(r) if r.best_cumulative_score > 0 => match app.locale {
                    Locale::ZhCn => format!(
                        "    最高累计 {} 分 · 最多过 {} 轮",
                        r.best_cumulative_score, r.best_rounds_cleared
                    ),
                    Locale::ZhTw => format!(
                        "    最高累計 {} 分 · 最多過 {} 輪",
                        r.best_cumulative_score, r.best_rounds_cleared
                    ),
                    Locale::En => format!(
                        "    Best {} pts · {} rounds",
                        r.best_cumulative_score, r.best_rounds_cleared
                    ),
                    Locale::Ja => format!(
                        "    最高累計 {} 点 · 最大 {} 戦",
                        r.best_cumulative_score, r.best_rounds_cleared
                    ),
                },
                _ => tr(
                    app.locale,
                    "    共享15张卡库 · 未出手牌继承下轮",
                    "    Shared 15-card deck · Carryover hand",
                )
                .to_string(),
            };
            frame.buffer_mut().set_string(
                inner.x,
                y + 2,
                truncate_ellipsis(&best_line, inner.width as usize),
                Style::default().fg(Color::DarkGray),
            );
        }
    }
}

fn render_survival_dossier(frame: &mut Frame, app: &mut App, area: Rect, compact: bool) {
    let list = GoldSaucerCatalog::embedded().survival_challenges();
    let Some(surv) = list.get(app.gold_saucer_cursor.min(list.len().saturating_sub(1))) else {
        return;
    };
    let active_snap = app
        .survival_session
        .as_ref()
        .filter(|s| s.challenge_id() == surv.id)
        .map(|s| s.snapshot());
    render_survival_dossier_inner(frame, app, area, surv, active_snap.as_ref(), compact);
}

fn render_survival_dossier_inner(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    surv: &SurvivalChallengeDef,
    active_snap: Option<&SurvivalSnapshot>,
    compact: bool,
) {
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if active_snap.is_some() {
            Color::LightGreen
        } else {
            Color::DarkGray
        }))
        .title(format!(
            " {} · {} {} ",
            surv.name(app.locale),
            surv.rounds.len(),
            tr(app.locale, "轮生存战", "Rounds")
        ));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    if inner.height < 6 || inner.width < 22 {
        return;
    }

    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(if compact { 5 } else { 7 }),
            Constraint::Min(4),
            Constraint::Length(if compact { 4 } else { 5 }),
        ])
        .split(inner);

    // 1. Header + Bronze/Silver/Gold target progress bar
    let cur_score = active_snap
        .map(|s| s.cumulative_player_score)
        .unwrap_or_else(|| {
            app.career_progress
                .survival
                .get(&surv.id)
                .map(|r| r.best_cumulative_score)
                .unwrap_or(0)
        });
    let bar_w = (v[0].width as usize).saturating_sub(28).clamp(8, 22);
    let gold_max = surv.targets.gold.max(1);
    let filled = ((cur_score.max(0) as usize * bar_w) / (gold_max as usize)).min(bar_w);
    let bar = format!("{}{}", "█".repeat(filled), "░".repeat(bar_w - filled));

    let mut top_lines = vec![
        Line::from(vec![
            Span::styled(
                surv.name(app.locale).to_string(),
                Style::default()
                    .fg(Color::LightYellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(
                    "  │  {}: #{:03} {}",
                    tr(app.locale, "通关奖励", "Reward"),
                    surv.reward_card_id,
                    app.card_name(surv.reward_card_id)
                ),
                Style::default().fg(Color::LightGreen),
            ),
        ]),
        Line::from(Span::styled(
            surv.summary(app.locale).to_string(),
            Style::default().fg(Color::White),
        )),
        Line::from(vec![
            Span::styled(
                format!("{cur_score:>3} "),
                Style::default()
                    .fg(Color::LightCyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(bar, Style::default().fg(Color::LightYellow)),
            Span::styled(
                format!(
                    " 铜{} 银{} 金{}",
                    surv.targets.bronze, surv.targets.silver, surv.targets.gold
                ),
                Style::default().fg(Color::Yellow),
            ),
        ]),
    ];

    if let Some(s) = active_snap {
        let carried_names: Vec<String> = s
            .carried_player_hand
            .iter()
            .take(4)
            .map(|&id| app.card_name(id))
            .collect();
        let more = if s.carried_player_hand.len() > 4 {
            format!(" +{}", s.carried_player_hand.len() - 4)
        } else {
            String::new()
        };
        top_lines.push(Line::from(vec![
            Span::styled(
                format!(
                    "R{}/{} │ 剩牌库 {}/{DECK_SIZE} │ 继承手牌({}): ",
                    s.current_round,
                    s.total_rounds,
                    s.remaining_player_deck.len(),
                    s.carried_player_hand.len()
                ),
                Style::default().fg(Color::LightCyan),
            ),
            Span::styled(
                format!("{}{more}", carried_names.join("、")),
                Style::default().fg(Color::White),
            ),
        ]));
    }
    frame.render_widget(Paragraph::new(top_lines).wrap(Wrap { trim: true }), v[0]);

    // 2. Round-by-round schedule & live round score records
    let sched_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(Color::DarkGray))
        .title(tr(
            app.locale,
            " 各轮赛程（奖赏抽牌行 · 无抽牌规则 · 轮次比分） ",
            " Round Schedule (Bonus Draw Lane · No-Draw · Scores) ",
        ));
    let s_in = sched_block.inner(v[1]);
    frame.render_widget(sched_block, v[1]);
    if s_in.height > 0 && s_in.width > 0 {
        let mut lines = Vec::new();
        for round in &surv.rounds {
            let rec =
                active_snap.and_then(|s| s.round_scores.iter().find(|r| r.round == round.round));
            let is_cur = active_snap
                .is_some_and(|s| s.current_round == round.round && !s.status.is_finished());
            let marker = if rec.is_some() {
                "★"
            } else if is_cur {
                "▶"
            } else {
                "·"
            };
            let bonus_str = match round.bonus_draw_row {
                Some(r) => match app.locale {
                    Locale::ZhCn | Locale::ZhTw => format!(" ★L{}+1抽", r + 1),
                    Locale::Ja => format!(" ★L{}+1引", r + 1),
                    Locale::En => format!(" ★L{}+1D", r + 1),
                },
                None => String::new(),
            };
            let nodraw_str = if round.no_turn_draw {
                tr(app.locale, " [无抽牌]", " [NoDraw]")
            } else {
                ""
            };
            let score_str = match rec {
                Some(r) => format!(
                    " [{}:{}]{}",
                    r.player_score,
                    r.opponent_score,
                    if r.bonus_draw_earned { " ★+1抽" } else { "" }
                ),
                None => String::new(),
            };
            let txt = format!(
                "{marker} R{} {} (抽{}张){bonus_str}{nodraw_str}{score_str}",
                round.round,
                round.opponent_name(app.locale),
                round.draw_at_start
            );
            lines.push(Line::from(Span::styled(
                truncate_ellipsis(&txt, s_in.width as usize),
                Style::default().fg(if is_cur {
                    Color::LightYellow
                } else if rec.is_some() {
                    Color::LightGreen
                } else if round.boss_id.is_some() {
                    Color::LightRed
                } else {
                    Color::White
                }),
            )));
        }
        frame.render_widget(Paragraph::new(lines), s_in);
    }

    // 3. Footer actions
    let (pri_lbl, pri_col, sec_opt) = match active_snap {
        Some(s) if s.can_advance => (
            tr(app.locale, "[Enter] 进入下一轮!", "[Enter] Next Round!"),
            Color::LightGreen,
            Some(tr(app.locale, "[X] 放弃", "[X] Abandon")),
        ),
        Some(s) if !s.status.is_finished() => (
            tr(
                app.locale,
                "[Enter] 继续当前生存战",
                "[Enter] Resume Survival",
            ),
            Color::LightCyan,
            Some(tr(app.locale, "[X] 放弃", "[X] Abandon")),
        ),
        _ => (
            tr(
                app.locale,
                "[Enter] 开启多轮生存战",
                "[Enter] Start Survival",
            ),
            Color::LightYellow,
            None,
        ),
    };
    render_gs_action_footer(frame, app, v[2], pri_lbl, pri_col, sec_opt);
}

fn render_compact_deck_grid(frame: &mut Frame, app: &App, area: Rect, deck: &[CardId]) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    let mut counts: BTreeMap<CardId, usize> = BTreeMap::new();
    for &id in deck {
        *counts.entry(id).or_insert(0) += 1;
    }
    let entries: Vec<(CardId, usize)> = counts.into_iter().collect();
    let cols = if area.width >= 48 { 2 } else { 1 };
    let rows_avail = area.height as usize;
    let col_w = area.width / cols as u16;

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
            area.x + (col as u16) * col_w,
            area.y + row as u16,
            truncate_ellipsis(&text, col_w.saturating_sub(1) as usize),
            style,
        );
    }
}

fn render_gs_action_footer(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    pri_lbl: &str,
    pri_col: Color,
    sec_lbl: Option<&str>,
) {
    let act_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(Color::DarkGray))
        .title(tr(
            app.locale,
            " 出战配置 [D]换牌组 [Z]新手卡组 [Enter]开战 ",
            " Battle Setup [D]Deck [Z]Starter [Enter]Play ",
        ));
    let a_in = act_block.inner(area);
    frame.render_widget(act_block, area);
    if a_in.height < 2 || a_in.width < 20 {
        return;
    }

    let deck_ok = app.validate_active_deck_for_battle().is_ok();
    let deck_len = app.active_deck_cards().len();
    let line = Line::from(vec![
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
                tr(app.locale, " [可出战]", " [READY]")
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
        Paragraph::new(line),
        Rect::new(a_in.x, a_in.y, a_in.width, 1),
    );

    let btn_y = a_in.y + 1;
    let btn_h = a_in.height.saturating_sub(1).min(3);
    if let Some(s_lbl) = sec_lbl {
        let p_w = (a_in.width * 5) / 10;
        let s_w = (a_in.width * 25) / 100;
        let d_w = a_in.width.saturating_sub(p_w + s_w);
        let r_pri = Rect::new(a_in.x, btn_y, p_w.saturating_sub(1), btn_h);
        let r_sec = Rect::new(a_in.x + p_w, btn_y, s_w.saturating_sub(1), btn_h);
        let r_deck = Rect::new(a_in.x + p_w + s_w, btn_y, d_w, btn_h);
        app.hit_map.gold_saucer_btn_primary = Some(r_pri);
        app.hit_map.gold_saucer_btn_secondary = Some(r_sec);
        app.hit_map.gold_saucer_btn_deck = Some(r_deck);
        render_gs_btn(frame, r_pri, pri_lbl, BorderType::Double, pri_col);
        render_gs_btn(frame, r_sec, s_lbl, BorderType::Rounded, Color::Gray);
        render_gs_btn(
            frame,
            r_deck,
            tr(app.locale, "[D] 牌组", "[D] Deck"),
            BorderType::Rounded,
            Color::LightCyan,
        );
    } else {
        let p_w = (a_in.width * 6) / 10;
        let d_w = a_in.width.saturating_sub(p_w);
        let r_pri = Rect::new(a_in.x, btn_y, p_w.saturating_sub(1), btn_h);
        let r_deck = Rect::new(a_in.x + p_w, btn_y, d_w, btn_h);
        app.hit_map.gold_saucer_btn_primary = Some(r_pri);
        app.hit_map.gold_saucer_btn_deck = Some(r_deck);
        render_gs_btn(frame, r_pri, pri_lbl, BorderType::Double, pri_col);
        render_gs_btn(
            frame,
            r_deck,
            tr(app.locale, "[D] 换出战牌组", "[D] Pick Deck"),
            BorderType::Rounded,
            Color::LightCyan,
        );
    }
}

fn render_gs_btn(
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
