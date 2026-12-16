// SPDX-License-Identifier: GPL-3.0-only
//! Offline Unified-Seed Daily Challenge screen (`daily.rs`),
//! powered by the shared FF7 Rebirth `widgets/rb_dossier.rs` royal crimson-gold scaffold:
//! - Unified royal header with date tabs (`[←] 前一天` | `[T] 今日` | `后一天 [→]`) & seed tag
//! - Left rolling 7-day calendar & local records list with full-row crimson-gold highlight
//! - Right 3-section RB dossier: opponent signature portrait + modifier rules, 15-card deck &
//!   high-contrast curve, Bronze/Silver/Gold medal threshold progress strip, bottom `ButtonBar`.

use crate::app::{App, difficulty_label, from_challenger_difficulty};
use crate::theme::ThemePalette;
use crate::ui::render_status_bar;
use crate::widgets::{
    button_bar::ButtonSpec,
    rb_dossier::{
        DossierHeaderSpec, DossierIdentitySpec, DossierListRow, DossierRewardSpec,
        DossierRowStatus, DossierTabItem, difficulty_stars, render_compact_card_roster,
        render_dossier_header, render_dossier_list, render_dossier_panel,
    },
    tr4,
};
use qbt_core::{
    CardId, DECK_SIZE, DailyChallengeSpec, DailyMedal, Locale, analyze_deck_curve_with_catalog,
    format_daily_date, generate_daily_challenge, validate_daily_date,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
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

pub const fn daily_medal_badge(
    medal: Option<DailyMedal>,
    locale: Locale,
    th: &ThemePalette,
) -> (&'static str, Color) {
    match (locale, medal) {
        (Locale::ZhCn | Locale::ZhTw | Locale::Ja, Some(DailyMedal::Gold)) => {
            ("★金", th.border_focus)
        }
        (Locale::ZhCn | Locale::ZhTw | Locale::Ja, Some(DailyMedal::Silver)) => ("●银", th.text),
        (Locale::ZhCn | Locale::ZhTw | Locale::Ja, Some(DailyMedal::Bronze)) => {
            ("·铜", th.accent_alt)
        }
        (Locale::En, Some(DailyMedal::Gold)) => ("★GOLD", th.border_focus),
        (Locale::En, Some(DailyMedal::Silver)) => ("●SLV", th.text),
        (Locale::En, Some(DailyMedal::Bronze)) => ("·BRZ", th.accent_alt),
        (_, None) => ("--", th.text_dim),
    }
}

pub fn render_daily(frame: &mut Frame, app: &mut App, area: Rect) {
    let compact = area.height < 28 || area.width < 100;
    let top_h: u16 = if compact { 2 } else { 4 };

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(top_h),
            Constraint::Min(14),
            Constraint::Length(1),
        ])
        .split(area);

    app.hit_map.daily_rows.clear();
    app.hit_map.daily_btn_prev_day = None;
    app.hit_map.daily_btn_today = None;
    app.hit_map.daily_btn_next_day = None;
    app.hit_map.daily_btn_deck_mode = None;
    app.hit_map.daily_btn_start = None;

    let date = app.daily_selected_date;
    let today = today_yyyymmdd();
    let spec = generate_daily_challenge(date).ok();

    render_daily_header(frame, app, root[0], date, today, spec.as_ref(), compact);

    let left_w: u16 = if area.width >= 134 {
        42
    } else if area.width >= 104 {
        35
    } else {
        29
    };
    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(left_w), Constraint::Min(44)])
        .split(root[1]);

    render_daily_date_list(frame, app, body[0], date, today);

    if let Some(ref spec) = spec {
        render_daily_dossier(frame, app, body[1], spec, date == today, compact);
    } else {
        let err_msg = tr4(
            app.locale,
            "无法生成当日挑战（无效日期）",
            "無法生成當日挑戰（無效日期）",
            "Unable to generate Daily Challenge for selected date",
            "選択日のデイリーチャレンジを生成できません",
        );
        frame.render_widget(Paragraph::new(err_msg), body[1]);
    }

    render_status_bar(frame, app, root[2]);
}

fn render_daily_header(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    date: u32,
    today: u32,
    spec: Option<&DailyChallengeSpec>,
    compact: bool,
) {
    let th = app.theme.palette();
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

    let tabs = [
        DossierTabItem {
            label: tr4(
                app.locale,
                "[←] 前一天",
                "[←] 前一天",
                "[<-] Prev Day",
                "[←] 前日",
            )
            .to_string(),
            active: false,
            locked: false,
            danger: false,
        },
        DossierTabItem {
            label: format!(
                "[T] {} {}",
                tr4(app.locale, "今日", "今日", "Today", "本日"),
                format_daily_date(today)
            ),
            active: date == today,
            locked: false,
            danger: false,
        },
        DossierTabItem {
            label: tr4(
                app.locale,
                "后一天 [→]",
                "後一天 [→]",
                "Next Day [->]",
                "翌日 [→]",
            )
            .to_string(),
            active: false,
            locked: false,
            danger: false,
        },
    ];

    let header_spec = DossierHeaderSpec {
        title: tr4(
            app.locale,
            "每日统一种子挑战",
            "每日統一種子挑戰",
            "DAILY UNIFIED-SEED CHALLENGE",
            "デイリー共通シード挑戦",
        ),
        frame_title: tr4(
            app.locale,
            " QUEEN'S BLOOD · 每日挑战 · 全球同日同种子 ",
            " QUEEN'S BLOOD · 每日挑戰 · 全球同日同種子 ",
            " QUEEN'S BLOOD · Daily Challenge ",
            " QUEEN'S BLOOD · デイリー挑戦 ",
        ),
        progress_badge: match app.locale {
            Locale::ZhCn => format!("★ 通关 {cleared_days} 天"),
            Locale::ZhTw => format!("★ 通關 {cleared_days} 天"),
            Locale::En => format!("★ {cleared_days}d Cleared"),
            Locale::Ja => format!("★ 達成 {cleared_days} 日"),
        },
        progress_complete: cleared_days > 0,
        extra_spans: vec![
            Span::styled(" │ ", Style::default().fg(th.border_subtle).bg(th.panel_bg)),
            Span::styled(
                format!("Seed {seed_str}"),
                Style::default()
                    .fg(th.p1)
                    .bg(th.panel_bg)
                    .add_modifier(Modifier::BOLD),
            ),
        ],
        show_career_pill: false,
    };

    let tab_rects = render_dossier_header(frame, app, area, &header_spec, &tabs, compact);
    app.hit_map.daily_btn_prev_day = tab_rects.first().copied().filter(|r| r.width > 0);
    app.hit_map.daily_btn_today = tab_rects.get(1).copied().filter(|r| r.width > 0);
    app.hit_map.daily_btn_next_day = tab_rects.get(2).copied().filter(|r| r.width > 0);
}

fn render_daily_date_list(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    selected_date: u32,
    today: u32,
) {
    let th = app.theme.palette();
    // 7-day rolling window centered on `selected_date` (-3..=+3)
    let dates: Vec<u32> = (-3..=3)
        .map(|delta| shift_yyyymmdd(selected_date, delta))
        .collect();
    let cur_idx = 3usize;

    let rows: Vec<DossierListRow> = dates
        .iter()
        .map(|&d| {
            let rec = app.storage.daily_record(d);
            let spec_title = generate_daily_challenge(d)
                .ok()
                .map(|s| s.title(app.locale).to_string())
                .unwrap_or_default();
            let (mbadge, mcol) = daily_medal_badge(rec.and_then(|r| r.best_medal), app.locale, &th);
            let cleared = rec.is_some_and(|r| r.cleared);
            let today_mark = if d == today {
                tr4(app.locale, " · 今日", " · 今日", " · TODAY", " · 本日")
            } else {
                ""
            };
            let score_sub = match rec {
                Some(r) => format!(
                    "{spec_title} ({}-{})",
                    r.best_player_score, r.best_opponent_score
                ),
                None => spec_title,
            };
            DossierListRow {
                title: format!("{}{today_mark}", format_daily_date(d)),
                subtitle: score_sub,
                right_badge: mbadge.to_string(),
                status: if cleared {
                    DossierRowStatus::Cleared
                } else if d == today {
                    DossierRowStatus::Active
                } else {
                    DossierRowStatus::Available
                },
                right_badge_color: Some(if rec.is_some() { mcol } else { th.text_dim }),
                section_divider: None,
            }
        })
        .collect();

    let g = app.glyphs();
    let daily_foot = if g.is_gamepad() {
        match app.locale {
            Locale::ZhCn => format!("{}切日期 · {}切底栏", g.dir_lr(), g.focus_bar_key()),
            Locale::ZhTw => format!("{}切日期 · {}切底欄", g.dir_lr(), g.focus_bar_key()),
            Locale::En => format!("{}Date · {}Bar", g.dir_lr(), g.focus_bar_key()),
            Locale::Ja => format!("{}日付 · {}操作欄", g.dir_lr(), g.focus_bar_key()),
        }
    } else {
        match app.locale {
            Locale::ZhCn => format!(
                "{}切日期 · [T]今日 · {}切底栏",
                g.dir_lr(),
                g.focus_bar_key()
            ),
            Locale::ZhTw => format!(
                "{}切日期 · [T]今日 · {}切底欄",
                g.dir_lr(),
                g.focus_bar_key()
            ),
            Locale::En => format!("{}Date · [T]Today · {}Bar", g.dir_lr(), g.focus_bar_key()),
            Locale::Ja => format!("{}日付 · [T]本日 · {}操作欄", g.dir_lr(), g.focus_bar_key()),
        }
    };
    let hits = render_dossier_list(
        frame,
        area,
        tr4(
            app.locale,
            "日期与战绩",
            "日期與戰績",
            "Daily Schedule",
            "日付・戦績",
        ),
        &rows,
        cur_idx,
        !app.daily_focus_bar,
        2,
        &th,
        Some(&daily_foot),
    );
    for (row_idx, rect) in hits {
        if let Some(&d) = dates.get(row_idx) {
            app.hit_map.daily_rows.push((d, rect));
        }
    }
}

fn render_daily_dossier(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    spec: &DailyChallengeSpec,
    is_today: bool,
    compact: bool,
) {
    let th = app.theme.palette();
    let opp_diff = from_challenger_difficulty(spec.difficulty);
    let rec = app.storage.daily_record(spec.date_yyyymmdd);
    let sig_id = spec.opponent_deck.last().copied();

    let mut rule_tags = Vec::new();
    if spec.no_turn_draw {
        rule_tags.push(tr4(
            app.locale,
            "[禁用回合抽牌]",
            "[禁用回合抽牌]",
            "[No Turn Draw]",
            "[ドロー無効]",
        ));
    }
    if spec.extra_opening_draws > 0 {
        rule_tags.push(tr4(
            app.locale,
            "[起手7张]",
            "[起手7張]",
            "[7-Card Opening]",
            "[初期手札7枚]",
        ));
    }
    if !spec.bonus_player_hand.is_empty() {
        rule_tags.push(tr4(
            app.locale,
            "[附赠支援手牌]",
            "[附贈支援手牌]",
            "[Bonus Tokens]",
            "[支援札追加]",
        ));
    }

    let identity = DossierIdentitySpec {
        portrait_card_id: sig_id,
        title: format!("{} · {}", spec.formatted_date(), spec.title(app.locale)),
        status_badge: if is_today {
            tr4(app.locale, "[★ 今日]", "[★ 今日]", "[★ TODAY]", "[★ 本日]").to_string()
        } else {
            tr4(
                app.locale,
                "[历史/预演]",
                "[歷史/預演]",
                "[ARCHIVE]",
                "[過去/練習]",
            )
            .to_string()
        },
        status_color: if is_today { th.border_focus } else { th.p1 },
        meta_line: format!(
            "vs {} ({}) · Seed #{:08X}",
            spec.opponent_name(app.locale),
            difficulty_label(opp_diff, app.locale),
            spec.seed
        ),
        difficulty_stars: Some(difficulty_stars(opp_diff, false)),
        style_tag: if rule_tags.is_empty() {
            None
        } else {
            Some(rule_tags.join(" "))
        },
        banter_quote: Some(spec.summary(app.locale).to_string()),
        alert_line: None,
        is_boss: false,
    };

    let (headline, headline_color, cur_best) = if let Some(r) = rec {
        let (badge, _) = daily_medal_badge(r.best_medal, app.locale, &th);
        let status_txt = if r.cleared {
            tr4(app.locale, "已通关", "已通關", "CLEARED", "達成済")
        } else {
            tr4(app.locale, "已尝试", "已嘗試", "ATTEMPTED", "挑戦済")
        };
        (
            match app.locale {
                Locale::ZhCn => format!(
                    "{status_txt} [{badge}] · 最佳 {} vs {} ({}胜/{}战)",
                    r.best_player_score, r.best_opponent_score, r.wins, r.attempts
                ),
                Locale::ZhTw => format!(
                    "{status_txt} [{badge}] · 最佳 {} vs {} ({}勝/{}戰)",
                    r.best_player_score, r.best_opponent_score, r.wins, r.attempts
                ),
                Locale::En => format!(
                    "{status_txt} [{badge}] · Best {}-{} ({}W/{}A)",
                    r.best_player_score, r.best_opponent_score, r.wins, r.attempts
                ),
                Locale::Ja => format!(
                    "{status_txt} [{badge}] · 最高 {}-{} ({}勝/{}戦)",
                    r.best_player_score, r.best_opponent_score, r.wins, r.attempts
                ),
            },
            if r.cleared { th.positive } else { th.warning },
            r.best_player_score.max(0) as usize,
        )
    } else {
        (
            app.glyphs().format_inline_keys(tr4(
                app.locale,
                "尚未挑战当日题目 — 按 [Enter] 开始全球同题首战！",
                "尚未挑戰當日題目 — 按 [Enter] 開始全球同題首戰！",
                "Not yet attempted — press [Enter] for the unified-seed match!",
                "未挑戦 — [Enter] で本日の共通シード対戦を開始！",
            )),
            th.accent,
            0,
        )
    };

    let reward = DossierRewardSpec::Banner {
        section_title: tr4(
            app.locale,
            "铜/银/金勋章目标与本地战绩",
            "銅/銀/金勳章目標與本機戰績",
            "Bronze / Silver / Gold Targets & Record",
            "銅・銀・金目標点＆ローカル記録",
        )
        .to_string(),
        headline,
        headline_color,
        detail: match app.locale {
            Locale::ZhCn => format!(
                "·铜 {}  ●银 {}  ★金 {}",
                spec.targets.bronze, spec.targets.silver, spec.targets.gold
            ),
            Locale::ZhTw => format!(
                "·銅 {}  ●銀 {}  ★金 {}",
                spec.targets.bronze, spec.targets.silver, spec.targets.gold
            ),
            Locale::En => format!(
                "·Brz {}  ●Slv {}  ★Gld {}",
                spec.targets.bronze, spec.targets.silver, spec.targets.gold
            ),
            Locale::Ja => format!(
                "·銅 {}  ●銀 {}  ★金 {}",
                spec.targets.bronze, spec.targets.silver, spec.targets.gold
            ),
        },
        progress_ratio: Some((cur_best, spec.targets.gold.max(1) as usize)),
    };

    let use_shared = app.daily_use_shared_deck;
    let deck_cards: Vec<CardId> = if use_shared {
        spec.shared_deck.clone()
    } else {
        app.active_deck_cards()
    };
    let mid_title = if use_shared {
        tr4(
            app.locale,
            "当日统一公共牌组 (15张 · 公平标准)",
            "當日統一公共牌組 (15張 · 公平標準)",
            "Unified Daily Deck (15 · Standard)",
            "本日の共通デッキ (15枚 · 標準)",
        )
        .to_string()
    } else {
        format!(
            "{} ({})",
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

    let already_played = rec.is_some();
    let start_lbl = if already_played {
        tr4(
            app.locale,
            "[Enter] 再次挑战今日",
            "[Enter] 再次挑戰今日",
            "[Enter] Replay Daily",
            "[Enter] デイリー再挑戦",
        )
    } else {
        tr4(
            app.locale,
            "[Enter] 开始每日挑战",
            "[Enter] 開始每日挑戰",
            "[Enter] Start Daily",
            "[Enter] デイリー開始",
        )
    };
    let toggle_lbl = if use_shared {
        tr4(
            app.locale,
            "[U] 统一卡组 → 练习卡组",
            "[U] 統一卡組 → 練習卡組",
            "[U] Unified -> Practice",
            "[U] 共通 → 練習デッキ",
        )
    } else {
        tr4(
            app.locale,
            "[U] 练习卡组 → 统一卡组",
            "[U] 練習卡組 → 統一卡組",
            "[U] Practice -> Unified",
            "[U] 練習 → 共通デッキ",
        )
    };

    let btns = [
        ButtonSpec::new(start_lbl, th.accent),
        ButtonSpec::new(toggle_lbl, th.accent_alt),
    ];

    let rects = render_dossier_panel(
        frame,
        app,
        area,
        &format!("{} · {}", spec.formatted_date(), spec.title(app.locale)),
        &identity,
        &mid_title,
        |frame, mid_area, th| {
            let show_curve = deck_cards.len() == DECK_SIZE && mid_area.height >= 3;
            let roster_area = if show_curve {
                let curve = analyze_deck_curve_with_catalog(&deck_cards, app.catalog);
                let split = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([Constraint::Length(1), Constraint::Min(2)])
                    .split(mid_area);
                let curve_line = Line::from(vec![
                    Span::styled(
                        format!(
                            "R1:{}  R2:{}  R3:{}  ",
                            curve.ranks.rank1, curve.ranks.rank2, curve.ranks.rank3
                        ),
                        Style::default().fg(th.text_muted).bg(th.panel_bg),
                    ),
                    Span::styled(
                        format!("⇄:{}  ", curve.ranks.replace),
                        Style::default()
                            .fg(th.replace_badge)
                            .bg(th.panel_bg)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("★Leg:{}", curve.rarities.legendary),
                        Style::default().fg(th.accent).bg(th.panel_bg),
                    ),
                ]);
                frame.render_widget(
                    Paragraph::new(curve_line).style(Style::default().bg(th.panel_bg)),
                    split[0],
                );
                split[1]
            } else {
                mid_area
            };
            render_compact_card_roster(frame, app, roster_area, &deck_cards, &[], th);
        },
        &reward,
        None,
        &btns,
        app.daily_btn_cursor.min(1),
        app.daily_focus_bar,
        compact,
    );

    app.hit_map.daily_btn_start = rects.first().copied();
    app.hit_map.daily_btn_deck_mode = rects.get(1).copied();
}
