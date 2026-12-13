// SPDX-License-Identifier: GPL-3.0-only
//! Offline Unified-Seed Daily Challenge screen (`daily.rs`):
//! - Reuses `qbt_core::daily` (`generate_daily_challenge`, `daily_seed`, `evaluate_daily_medal`)
//! - Displays date (`YYYY-MM-DD`), unified seed, modifier rule summary, opponent & difficulty,
//!   Bronze/Silver/Gold score targets, shared 15-card deck (with optional practice-deck toggle),
//!   and local completion/best-score history without any network or account dependency.

use crate::app::{App, difficulty_label, from_challenger_difficulty};
use crate::renderer::halfblock::{SpriteSize, render_sprite};
use crate::ui::render_status_bar;
use crate::widgets::{cost_short, draw_centered_text, tr4, truncate_ellipsis};
use qbt_core::{
    CardId, DECK_SIZE, DailyChallengeSpec, DailyMedal, Locale, Rarity,
    analyze_deck_curve_with_catalog, format_daily_date, generate_daily_challenge,
    validate_daily_date,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

/// Howard Hinnant civil-from-days algorithm (exact for all Gregorian dates, zero extra crates).
pub fn civil_yyyymmdd_from_unix_days(unix_days: i64) -> u32 {
    let z = unix_days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = (y + i64::from(m <= 2)).clamp(1970, 9999) as u32;
    year * 10_000 + (m as u32) * 100 + (d as u32)
}

/// Howard Hinnant days-from-civil inverse algorithm.
pub fn unix_days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = u64::from(month);
    let d = u64::from(day);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

/// Current offline UTC calendar date encoded as `YYYYMMDD`.
pub fn today_yyyymmdd() -> u32 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    civil_yyyymmdd_from_unix_days(days)
}

/// Shift a `YYYYMMDD` date by `delta_days`, clamped to valid `1970-01-01..=9999-12-31`.
pub fn shift_yyyymmdd(date_yyyymmdd: u32, delta_days: i64) -> u32 {
    let Ok((year, month, day)) = validate_daily_date(date_yyyymmdd) else {
        return today_yyyymmdd();
    };
    let days = unix_days_from_civil(i64::from(year), u32::from(month), u32::from(day));
    let shifted = (days + delta_days).clamp(0, 2_932_896);
    civil_yyyymmdd_from_unix_days(shifted)
}

pub const fn daily_medal_badge(medal: Option<DailyMedal>, locale: Locale) -> (&'static str, Color) {
    match (locale, medal) {
        (Locale::ZhCn | Locale::ZhTw | Locale::Ja, Some(DailyMedal::Gold)) => {
            ("★金", Color::LightYellow)
        }
        (Locale::ZhCn | Locale::ZhTw | Locale::Ja, Some(DailyMedal::Silver)) => {
            ("●银", Color::White)
        }
        (Locale::ZhCn | Locale::ZhTw | Locale::Ja, Some(DailyMedal::Bronze)) => {
            ("·铜", Color::Yellow)
        }
        (Locale::En, Some(DailyMedal::Gold)) => ("★GOLD", Color::LightYellow),
        (Locale::En, Some(DailyMedal::Silver)) => ("●SLV", Color::White),
        (Locale::En, Some(DailyMedal::Bronze)) => ("·BRZ", Color::Yellow),
        (_, None) => ("--", Color::DarkGray),
    }
}

pub fn render_daily(frame: &mut Frame, app: &mut App, area: Rect) {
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

    app.hit_map.daily_btn_prev_day = None;
    app.hit_map.daily_btn_today = None;
    app.hit_map.daily_btn_next_day = None;
    app.hit_map.daily_btn_deck_mode = None;
    app.hit_map.daily_btn_start = None;

    let date = app.daily_selected_date;
    let today = today_yyyymmdd();
    let spec = generate_daily_challenge(date).ok();

    render_daily_header(frame, app, root[0], date, today, spec.as_ref(), compact);

    let left_w: u16 = if area.width >= 132 {
        56
    } else if area.width >= 104 {
        46
    } else {
        38
    };
    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(left_w), Constraint::Min(38)])
        .split(root[1]);

    if let Some(ref spec) = spec {
        render_daily_briefing(frame, app, body[0], spec, date == today, compact);
        render_daily_deck_and_actions(frame, app, body[1], spec, compact);
    } else {
        let err_msg = tr4(
            app.locale,
            "无法生成当日挑战（无效日期）",
            "無法生成當日挑戰（無效日期）",
            "Unable to generate Daily Challenge for selected date",
            "選択日のデイリーチャレンジを生成できません",
        );
        frame.render_widget(Paragraph::new(err_msg), root[1]);
    }

    render_status_bar(frame, app, root[2]);
}

fn render_daily_header(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    date: u32,
    today: u32,
    spec: Option<&DailyChallengeSpec>,
    compact: bool,
) {
    let th = app.theme.palette();
    let date_str = format_daily_date(date);
    let today_tag = if date == today {
        tr4(app.locale, " [今日]", " [今日]", " [TODAY]", " [本日]")
    } else {
        tr4(
            app.locale,
            " [历史/预演]",
            " [歷史/預演]",
            " [ARCHIVE]",
            " [過去/練習]",
        )
    };
    let cleared_days = app
        .storage
        .data
        .daily_records
        .values()
        .filter(|r| r.cleared)
        .count();
    let seed_str = spec
        .map(|s| format!("#{:08X}", s.seed))
        .unwrap_or_else(|| "--------".into());

    let line = Line::from(vec![
        Span::styled(
            tr4(
                app.locale,
                " 每日统一种子挑战 ",
                " 每日統一種子挑戰 ",
                " DAILY UNIFIED-SEED CHALLENGE ",
                " デイリー共通シード挑戦 ",
            ),
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled("│ ", Style::default().fg(th.text_dim)),
        Span::styled(
            date_str,
            Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
        ),
        Span::styled(today_tag, Style::default().fg(th.warning)),
        Span::styled(
            format!(" │ Seed {seed_str} │ "),
            Style::default().fg(th.text_dim),
        ),
        Span::styled(
            match app.locale {
                Locale::ZhCn => format!("累计通关 {cleared_days} 天"),
                Locale::ZhTw => format!("累計通關 {cleared_days} 天"),
                Locale::En => format!("{cleared_days}d cleared"),
                Locale::Ja => format!("達成 {cleared_days} 日"),
            },
            Style::default().fg(th.positive),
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
                " 离线每日挑战 · 全球同日同种子 · 无联网无账号 ",
                " 離線每日挑戰 · 全球同日同種子 · 無聯網無帳號 ",
                " Offline Daily Challenge · Same Seed Worldwide · Zero Network ",
                " オフライン・デイリー · 世界共通シード · 通信不要 ",
            ));
        frame.render_widget(Paragraph::new(line).block(block), area);
    }
}

fn render_daily_briefing(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    spec: &DailyChallengeSpec,
    is_today: bool,
    compact: bool,
) {
    let th = app.theme.palette();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(th.border_focus))
        .title(format!(
            " {} · {} ",
            spec.formatted_date(),
            truncate_ellipsis(spec.title(app.locale), 20)
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width < 12 || inner.height < 6 {
        return;
    }

    let date_bar_h: u16 = 1;
    let rec_h: u16 = if compact { 4 } else { 6 };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(date_bar_h),
            Constraint::Min(5),
            Constraint::Length(rec_h),
        ])
        .split(inner);

    // 1. Date navigation strip
    let btn_w = (chunks[0].width / 3).max(6);
    let r_prev = Rect::new(chunks[0].x, chunks[0].y, btn_w, 1);
    let r_today = Rect::new(chunks[0].x + btn_w, chunks[0].y, btn_w, 1);
    let r_next = Rect::new(
        chunks[0].x + btn_w * 2,
        chunks[0].y,
        chunks[0].width.saturating_sub(btn_w * 2),
        1,
    );
    app.hit_map.daily_btn_prev_day = Some(r_prev);
    app.hit_map.daily_btn_today = Some(r_today);
    app.hit_map.daily_btn_next_day = Some(r_next);

    draw_centered_text(
        frame.buffer_mut(),
        r_prev,
        r_prev.y,
        tr4(
            app.locale,
            "[←] 前一天",
            "[←] 前一天",
            "[<-] Prev",
            "[←] 前日",
        ),
        Style::default().fg(th.text_muted),
    );
    draw_centered_text(
        frame.buffer_mut(),
        r_today,
        r_today.y,
        tr4(app.locale, "[T] 今日", "[T] 今日", "[T] Today", "[T] 本日"),
        Style::default()
            .fg(if is_today { th.accent } else { th.text_muted })
            .add_modifier(if is_today {
                Modifier::BOLD
            } else {
                Modifier::empty()
            }),
    );
    draw_centered_text(
        frame.buffer_mut(),
        r_next,
        r_next.y,
        tr4(
            app.locale,
            "后一天 [→]",
            "後一天 [→]",
            "Next [->]",
            "翌日 [→]",
        ),
        Style::default().fg(th.text_muted),
    );

    // 2. Modifier condition, opponent & medal targets (with signature card sprite when room allows)
    let opp_diff = from_challenger_difficulty(spec.difficulty);
    let mut info_lines = vec![
        Line::from(vec![
            Span::styled(
                tr4(
                    app.locale,
                    "规则主题: ",
                    "規則主題: ",
                    "Modifier: ",
                    "ルール: ",
                ),
                Style::default().fg(th.text_dim),
            ),
            Span::styled(
                spec.title(app.locale),
                Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(Span::styled(
            spec.summary(app.locale),
            Style::default().fg(th.text),
        )),
        Line::from(vec![
            Span::styled(
                tr4(
                    app.locale,
                    "今日对手: ",
                    "今日對手: ",
                    "Opponent: ",
                    "対戦相手: ",
                ),
                Style::default().fg(th.text_dim),
            ),
            Span::styled(
                spec.opponent_name(app.locale),
                Style::default().fg(th.p2).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" ({})", difficulty_label(opp_diff, app.locale)),
                Style::default().fg(th.text_muted),
            ),
        ]),
        Line::from(vec![
            Span::styled(
                tr4(
                    app.locale,
                    "勋章目标: ",
                    "勳章目標: ",
                    "Targets:  ",
                    "目標点:   ",
                ),
                Style::default().fg(th.text_dim),
            ),
            Span::styled(
                format!(
                    "·{} {}  ",
                    tr4(app.locale, "铜", "銅", "Brz", "銅"),
                    spec.targets.bronze
                ),
                Style::default().fg(Color::Yellow),
            ),
            Span::styled(
                format!(
                    "●{} {}  ",
                    tr4(app.locale, "银", "銀", "Slv", "銀"),
                    spec.targets.silver
                ),
                Style::default().fg(Color::White),
            ),
            Span::styled(
                format!(
                    "★{} {}",
                    tr4(app.locale, "金", "金", "Gld", "金"),
                    spec.targets.gold
                ),
                Style::default()
                    .fg(Color::LightYellow)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
    ];

    if spec.no_turn_draw || !spec.bonus_player_hand.is_empty() || spec.extra_opening_draws > 0 {
        let mut tags = Vec::new();
        if spec.no_turn_draw {
            tags.push(tr4(
                app.locale,
                "[禁用回合抽牌]",
                "[禁用回合抽牌]",
                "[No Turn Draw]",
                "[ドロー無効]",
            ));
        }
        if spec.extra_opening_draws > 0 {
            tags.push(tr4(
                app.locale,
                "[起手7张]",
                "[起手7張]",
                "[7-Card Opening]",
                "[初期手札7枚]",
            ));
        }
        if !spec.bonus_player_hand.is_empty() {
            tags.push(tr4(
                app.locale,
                "[附赠支援手牌]",
                "[附贈支援手牌]",
                "[Bonus Tokens]",
                "[支援札追加]",
            ));
        }
        info_lines.push(Line::from(Span::styled(
            tags.join(" "),
            Style::default().fg(th.accent_alt),
        )));
    }

    let sig_card = spec
        .opponent_deck
        .last()
        .copied()
        .and_then(|id| app.card_def(id));
    if !compact
        && chunks[1].width >= 38
        && chunks[1].height >= 7
        && let Some(def) = sig_card
    {
        let split = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(22), Constraint::Length(14)])
            .split(chunks[1]);
        frame.render_widget(
            Paragraph::new(info_lines).wrap(Wrap { trim: true }),
            split[0],
        );
        let spr = app.sprites.resolve(def);
        render_sprite(
            frame.buffer_mut(),
            split[1],
            &spr,
            SpriteSize::Mini12,
            app.graphics,
            app.backdrop,
            &def.short_name,
        );
    } else {
        frame.render_widget(
            Paragraph::new(info_lines).wrap(Wrap { trim: true }),
            chunks[1],
        );
    }

    // 3. Local completion status & recent completed days
    let rec_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(th.border))
        .title(tr4(
            app.locale,
            " 本地战绩 ",
            " 本機戰績 ",
            " Local Record ",
            " ローカル記録 ",
        ));
    let r_in = rec_block.inner(chunks[2]);
    frame.render_widget(rec_block, chunks[2]);
    if r_in.height == 0 || r_in.width == 0 {
        return;
    }

    let mut rec_lines = Vec::new();
    if let Some(rec) = app.storage.daily_record(spec.date_yyyymmdd) {
        let (badge, badge_color) = daily_medal_badge(rec.best_medal, app.locale);
        let status_txt = if rec.cleared {
            tr4(app.locale, "已通关", "已通關", "CLEARED", "達成済")
        } else {
            tr4(app.locale, "未获胜", "未獲勝", "ATTEMPTED", "挑戦済")
        };
        rec_lines.push(Line::from(vec![
            Span::styled(
                format!("{status_txt} "),
                Style::default()
                    .fg(if rec.cleared { th.positive } else { th.warning })
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("[{badge}] "),
                Style::default()
                    .fg(badge_color)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                match app.locale {
                    Locale::ZhCn => format!(
                        "最佳 {} vs {} ({}胜/{}战)",
                        rec.best_player_score, rec.best_opponent_score, rec.wins, rec.attempts
                    ),
                    Locale::ZhTw => format!(
                        "最佳 {} vs {} ({}勝/{}戰)",
                        rec.best_player_score, rec.best_opponent_score, rec.wins, rec.attempts
                    ),
                    Locale::En => format!(
                        "Best {}-{} ({}W/{}A)",
                        rec.best_player_score, rec.best_opponent_score, rec.wins, rec.attempts
                    ),
                    Locale::Ja => format!(
                        "最高 {}-{} ({}勝/{}戦)",
                        rec.best_player_score, rec.best_opponent_score, rec.wins, rec.attempts
                    ),
                },
                Style::default().fg(th.text),
            ),
        ]));
    } else {
        rec_lines.push(Line::from(Span::styled(
            tr4(
                app.locale,
                "尚未挑战当日题目 — 按 [Enter] 开始首战！",
                "尚未挑戰當日題目 — 按 [Enter] 開始首戰！",
                "Not yet attempted — press [Enter] to start!",
                "未挑戦 — [Enter] で本日の挑戦を開始！",
            ),
            Style::default().fg(th.text_muted),
        )));
    }

    // Show up to 2 recent recorded dates below
    if r_in.height >= 2 {
        let recent: Vec<String> = app
            .storage
            .data
            .daily_records
            .values()
            .rev()
            .take(3)
            .map(|r| {
                let (m, _) = daily_medal_badge(r.best_medal, app.locale);
                format!(
                    "{} {}({}-{})",
                    format_daily_date(r.date_yyyymmdd),
                    m,
                    r.best_player_score,
                    r.best_opponent_score
                )
            })
            .collect();
        if !recent.is_empty() {
            rec_lines.push(Line::from(Span::styled(
                truncate_ellipsis(
                    &format!(
                        "{}: {}",
                        tr4(app.locale, "近期", "近期", "Recent", "履歴"),
                        recent.join(" · ")
                    ),
                    r_in.width as usize,
                ),
                Style::default().fg(th.text_dim),
            )));
        }
    }

    frame.render_widget(Paragraph::new(rec_lines).wrap(Wrap { trim: true }), r_in);
}

fn render_daily_deck_and_actions(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    spec: &DailyChallengeSpec,
    compact: bool,
) {
    let th = app.theme.palette();
    let use_shared = app.daily_use_shared_deck;
    let deck_cards: Vec<CardId> = if use_shared {
        spec.shared_deck.clone()
    } else {
        app.active_deck_cards()
    };
    let deck_title = if use_shared {
        tr4(
            app.locale,
            " 当日统一公共牌组 (15张 · 公平标准) ",
            " 當日統一公共牌組 (15張 · 公平標準) ",
            " Unified Daily Deck (15 · Standard) ",
            " 本日の共通デッキ (15枚 · 標準) ",
        )
        .to_string()
    } else {
        format!(
            " {} ({}) ",
            tr4(
                app.locale,
                "自选练习牌组",
                "自選練習牌組",
                "Practice Deck",
                "練習デッキ"
            ),
            app.active_deck_label()
        )
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(th.border))
        .title(truncate_ellipsis(&deck_title, area.width as usize));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width < 12 || inner.height < 6 {
        return;
    }

    let action_h: u16 = if compact { 3 } else { 5 };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(4), Constraint::Length(action_h)])
        .split(inner);

    // 1. Curve summary + grouped deck list
    let mut lines = Vec::new();
    if deck_cards.len() == DECK_SIZE {
        let curve = analyze_deck_curve_with_catalog(&deck_cards, app.catalog);
        lines.push(Line::from(Span::styled(
            format!(
                "R1:{}  R2:{}  R3:{}  ⇄:{}  ★Leg:{}",
                curve.ranks.rank1,
                curve.ranks.rank2,
                curve.ranks.rank3,
                curve.ranks.replace,
                curve.rarities.legendary
            ),
            Style::default().fg(th.accent_alt),
        )));
    }

    let mut counts: BTreeMap<CardId, usize> = BTreeMap::new();
    for &id in &deck_cards {
        *counts.entry(id).or_insert(0) += 1;
    }

    let max_deck_lines = chunks[0].height.saturating_sub(lines.len() as u16) as usize;
    let two_cols = chunks[0].width >= 48 && counts.len() > max_deck_lines;
    if two_cols {
        let entries: Vec<(CardId, usize)> = counts.into_iter().collect();
        let col_w = (chunks[0].width as usize) / 2;
        for row_idx in 0..max_deck_lines {
            let mut spans = Vec::new();
            for col in 0..2 {
                let idx = row_idx + col * max_deck_lines;
                if let Some(&(cid, qty)) = entries.get(idx) {
                    let badge = app
                        .card_def(cid)
                        .map(cost_short)
                        .unwrap_or_else(|| "R?".into());
                    let is_leg = app
                        .card_def(cid)
                        .is_some_and(|c| c.rarity == Rarity::Legendary);
                    let cell_txt = format!("{qty}x [{badge}] {}", app.card_name(cid));
                    let clipped = truncate_ellipsis(&cell_txt, col_w.saturating_sub(1));
                    let pad = col_w
                        .saturating_sub(unicode_width::UnicodeWidthStr::width(clipped.as_str()));
                    spans.push(Span::styled(
                        format!("{clipped}{}", " ".repeat(pad)),
                        Style::default().fg(if is_leg { th.accent } else { th.text }),
                    ));
                }
            }
            if !spans.is_empty() {
                lines.push(Line::from(spans));
            }
        }
    } else {
        for (cid, qty) in counts.into_iter().take(max_deck_lines) {
            let badge = app
                .card_def(cid)
                .map(cost_short)
                .unwrap_or_else(|| "R?".into());
            let is_leg = app
                .card_def(cid)
                .is_some_and(|c| c.rarity == Rarity::Legendary);
            let txt = format!("{qty}x [{badge}] #{cid:03} {}", app.card_name(cid));
            lines.push(Line::from(Span::styled(
                truncate_ellipsis(&txt, chunks[0].width as usize),
                Style::default().fg(if is_leg { th.accent } else { th.text }),
            )));
        }
    }
    frame.render_widget(Paragraph::new(lines), chunks[0]);

    // 2. Action buttons: Deck mode toggle + Start / Replay
    let act_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(if compact { 1 } else { 2 }),
            Constraint::Min(2),
        ])
        .split(chunks[1]);

    let deck_toggle_rect = Rect::new(act_rows[0].x, act_rows[0].y, act_rows[0].width, 1);
    app.hit_map.daily_btn_deck_mode = Some(deck_toggle_rect);
    let toggle_lbl = if use_shared {
        tr4(
            app.locale,
            "[U] 切换牌组: 统一公共牌组 -> 自选练习",
            "[U] 切換牌組: 統一公共牌組 -> 自選練習",
            "[U] Deck: Unified Daily -> Practice Deck",
            "[U] デッキ: 共通デッキ -> 練習デッキ",
        )
    } else {
        tr4(
            app.locale,
            "[U] 切换牌组: 自选练习 -> 统一公共牌组",
            "[U] 切換牌組: 自選練習 -> 統一公共牌組",
            "[U] Deck: Practice Deck -> Unified Daily",
            "[U] デッキ: 練習デッキ -> 共通デッキ",
        )
    };
    draw_centered_text(
        frame.buffer_mut(),
        deck_toggle_rect,
        deck_toggle_rect.y,
        toggle_lbl,
        Style::default().fg(th.accent_alt),
    );

    let start_rect = act_rows[1];
    app.hit_map.daily_btn_start = Some(start_rect);
    let already_played = app.storage.daily_record(spec.date_yyyymmdd).is_some();
    let start_lbl = if already_played {
        tr4(
            app.locale,
            "[Enter] 再次挑战今日题目",
            "[Enter] 再次挑戰今日題目",
            "[Enter] Replay Daily Challenge",
            "[Enter] デイリーに再挑戦",
        )
    } else {
        tr4(
            app.locale,
            "[Enter] 开始每日挑战",
            "[Enter] 開始每日挑戰",
            "[Enter] Start Daily Challenge",
            "[Enter] デイリー挑戦開始",
        )
    };

    if start_rect.height >= 3 {
        let btn = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Double)
            .border_style(Style::default().fg(th.accent));
        let b_in = btn.inner(start_rect);
        frame.render_widget(btn, start_rect);
        draw_centered_text(
            frame.buffer_mut(),
            b_in,
            b_in.y,
            start_lbl,
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        );
    } else {
        draw_centered_text(
            frame.buffer_mut(),
            start_rect,
            start_rect.y,
            start_lbl,
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        );
    }
}
