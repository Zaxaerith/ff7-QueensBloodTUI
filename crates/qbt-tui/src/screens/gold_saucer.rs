// SPDX-License-Identifier: GPL-3.0-only
//! Gold Saucer screen powered by the shared FF7 Rebirth `widgets/rb_dossier.rs` scaffold:
//! - Tab 1: 6 Special-Rule Single-Match Challenges (`High Ground`, `Outflanked`, etc.)
//! - Tab 2: 3 Multi-Round Survival Gauntlets (`Boot Camp` 3R, `Extreme` 4R, `Nightmare` 5R)
//! - Unified royal crimson-gold header & inverted tabs, left full-row list, right 3-section
//!   dossier with reward card mini pixel preview & Bronze/Silver/Gold targets, bottom `ButtonBar`.

use crate::app::{App, GoldSaucerTab, difficulty_label, from_challenger_difficulty};
use crate::theme::ThemePalette;
use crate::ui::render_status_bar;
use crate::widgets::{
    button_bar::ButtonSpec,
    rb_dossier::{
        DossierDeckBarSpec, DossierHeaderSpec, DossierIdentitySpec, DossierListRow,
        DossierRewardSpec, DossierRowStatus, DossierTabItem, difficulty_stars,
        render_compact_card_roster, render_dossier_header, render_dossier_list,
        render_dossier_panel,
    },
    tr, tr4, truncate_ellipsis,
};
use qbt_core::{
    CareerCatalog, CareerUnlockKind, DECK_SIZE, GoldSaucerCatalog, GoldSaucerChallengeDef,
    GoldSaucerGimmick, Locale, SHADOWBLOOD_QUEEN_CARD_ID, SurvivalChallengeDef, SurvivalMedal,
    SurvivalSnapshot,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};

fn gimmick_tag(g: GoldSaucerGimmick, locale: Locale, th: &ThemePalette) -> (&'static str, Color) {
    match (locale, g) {
        (Locale::ZhCn, GoldSaucerGimmick::Terrain) => ("地形+2", th.accent),
        (Locale::ZhCn, GoldSaucerGimmick::Formation) => ("阵型战", th.p1),
        (Locale::ZhCn, GoldSaucerGimmick::SupportHand) => ("支援牌", th.replace_badge),
        (Locale::ZhTw, GoldSaucerGimmick::Terrain) => ("地形+2", th.accent),
        (Locale::ZhTw, GoldSaucerGimmick::Formation) => ("陣型戰", th.p1),
        (Locale::ZhTw, GoldSaucerGimmick::SupportHand) => ("支援牌", th.replace_badge),
        (Locale::En, GoldSaucerGimmick::Terrain) => ("Terrain", th.accent),
        (Locale::En, GoldSaucerGimmick::Formation) => ("Form.", th.p1),
        (Locale::En, GoldSaucerGimmick::SupportHand) => ("Support", th.replace_badge),
        (Locale::Ja, GoldSaucerGimmick::Terrain) => ("地形+2", th.accent),
        (Locale::Ja, GoldSaucerGimmick::Formation) => ("陣形戦", th.p1),
        (Locale::Ja, GoldSaucerGimmick::SupportHand) => ("支援札", th.replace_badge),
    }
}

fn medal_badge(
    medal: Option<SurvivalMedal>,
    locale: Locale,
    th: &ThemePalette,
) -> (&'static str, Color) {
    match (locale, medal) {
        (Locale::ZhCn | Locale::ZhTw | Locale::Ja, Some(SurvivalMedal::Gold)) => ("★金", th.accent),
        (Locale::ZhCn | Locale::ZhTw | Locale::Ja, Some(SurvivalMedal::Silver)) => ("●银", th.text),
        (Locale::ZhCn | Locale::ZhTw | Locale::Ja, Some(SurvivalMedal::Bronze)) => {
            ("·铜", th.warning)
        }
        (Locale::En, Some(SurvivalMedal::Gold)) => ("★GLD", th.accent),
        (Locale::En, Some(SurvivalMedal::Silver)) => ("●SLV", th.text),
        (Locale::En, Some(SurvivalMedal::Bronze)) => ("·BRZ", th.warning),
        (_, None) => ("--", th.text_dim),
    }
}

pub fn render_gold_saucer(frame: &mut Frame, app: &mut App, area: Rect) {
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
            render_challenge_list(frame, app, body[0]);
            render_challenge_dossier(frame, app, body[1], compact);
        }
        GoldSaucerTab::Survival => {
            render_survival_list(frame, app, body[0]);
            render_survival_dossier(frame, app, body[1], compact);
        }
    }

    render_status_bar(frame, app, root[2]);
}

fn render_gs_header(frame: &mut Frame, app: &mut App, area: Rect, compact: bool) {
    let th = app.theme.palette();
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

    let total_done = ch_done + surv_done;
    let total_all = cat.challenges().len() + cat.survival_challenges().len();

    let mut extra_spans = Vec::new();
    if let Some(ref sess) = app.survival_session
        && !sess.status().is_finished()
    {
        extra_spans.push(Span::styled(
            " │ ",
            Style::default().fg(th.border_subtle).bg(th.panel_bg),
        ));
        extra_spans.push(Span::styled(
            match app.locale {
                Locale::ZhCn => format!(
                    "★生存续打 R{}/{}",
                    sess.current_round(),
                    sess.total_rounds()
                ),
                Locale::ZhTw => format!(
                    "★生存續打 R{}/{}",
                    sess.current_round(),
                    sess.total_rounds()
                ),
                Locale::En => format!("★Resume R{}/{}", sess.current_round(), sess.total_rounds()),
                Locale::Ja => format!("★再開 R{}/{}", sess.current_round(), sess.total_rounds()),
            },
            Style::default()
                .fg(th.positive)
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        ));
    }

    let tabs = [
        DossierTabItem {
            label: match app.locale {
                Locale::ZhCn => format!("特殊挑战 ({ch_done}/{})", cat.challenges().len()),
                Locale::ZhTw => format!("特殊挑戰 ({ch_done}/{})", cat.challenges().len()),
                Locale::En => format!("Challenges ({ch_done}/{})", cat.challenges().len()),
                Locale::Ja => format!("特殊挑戦 ({ch_done}/{})", cat.challenges().len()),
            },
            active: app.gold_saucer_tab == GoldSaucerTab::Challenges,
            locked: false,
            danger: false,
        },
        DossierTabItem {
            label: match app.locale {
                Locale::ZhCn => format!(
                    "多轮生存战 ({surv_done}/{})",
                    cat.survival_challenges().len()
                ),
                Locale::ZhTw => format!(
                    "多輪生存戰 ({surv_done}/{})",
                    cat.survival_challenges().len()
                ),
                Locale::En => format!("Survival ({surv_done}/{})", cat.survival_challenges().len()),
                Locale::Ja => format!(
                    "サバイバル ({surv_done}/{})",
                    cat.survival_challenges().len()
                ),
            },
            active: app.gold_saucer_tab == GoldSaucerTab::Survival,
            locked: false,
            danger: false,
        },
    ];

    let spec = DossierHeaderSpec {
        title: tr4(
            app.locale,
            "金碟游乐场 · 特殊挑战 & 生存战",
            "金碟遊樂場 · 特殊挑戰 & 生存戰",
            "GOLD SAUCER · CHALLENGES & SURVIVAL",
            "ゴールドソーサー · 特殊挑戦＆生存戦",
        ),
        frame_title: tr4(
            app.locale,
            " QUEEN'S BLOOD · 金碟游乐场 ",
            " QUEEN'S BLOOD · 金碟遊樂場 ",
            " QUEEN'S BLOOD · Gold Saucer ",
            " QUEEN'S BLOOD · ゴールドソーサー ",
        ),
        progress_badge: format!("★ {total_done}/{total_all}"),
        progress_complete: total_done == total_all,
        extra_spans,
        show_career_pill: true,
    };

    let tab_rects = render_dossier_header(frame, app, area, &spec, &tabs, compact);
    let tab_keys = [GoldSaucerTab::Challenges, GoldSaucerTab::Survival];
    for (idx, r) in tab_rects.into_iter().enumerate() {
        if let Some(&tab) = tab_keys.get(idx)
            && r.width > 0
            && r.height > 0
        {
            app.hit_map.gold_saucer_tabs.push((tab, r));
        }
    }
}

fn render_challenge_list(frame: &mut Frame, app: &mut App, area: Rect) {
    let th = app.theme.palette();
    let list = GoldSaucerCatalog::embedded().challenges();
    let rows: Vec<DossierListRow> = list
        .iter()
        .map(|ch| {
            let rec = app.career_progress.gold_saucer.get(&ch.id);
            let cleared = rec.is_some_and(|r| r.wins > 0);
            let (gtag, gcol) = gimmick_tag(ch.gimmick, app.locale, &th);
            let best = rec
                .filter(|r| r.wins > 0)
                .map(|r| format!(" · 最高 {} 分", r.best_score))
                .unwrap_or_default();
            DossierListRow {
                title: ch.name(app.locale).to_string(),
                subtitle: format!(
                    "vs {} · #{:03}{best}",
                    ch.opponent_name(app.locale),
                    ch.reward_card_id
                ),
                right_badge: gtag.to_string(),
                status: if cleared {
                    DossierRowStatus::Cleared
                } else {
                    DossierRowStatus::Available
                },
                right_badge_color: Some(gcol),
                section_divider: None,
            }
        })
        .collect();

    let g = app.glyphs();
    let ch_foot = match app.locale {
        Locale::ZhCn => format!(
            "{}切生存战 · {}切底栏",
            g.prev_next_tab(),
            g.focus_bar_key()
        ),
        Locale::ZhTw => format!(
            "{}切生存戰 · {}切底欄",
            g.prev_next_tab(),
            g.focus_bar_key()
        ),
        Locale::En => format!("{}Survival · {}Bar", g.prev_next_tab(), g.focus_bar_key()),
        Locale::Ja => format!(
            "{}生存戦へ · {}操作欄",
            g.prev_next_tab(),
            g.focus_bar_key()
        ),
    };
    let hits = render_dossier_list(
        frame,
        area,
        tr4(
            app.locale,
            "特殊规则挑战",
            "特殊規則挑戰",
            "Special Challenges",
            "特殊ルール挑戦",
        ),
        &rows,
        app.gold_saucer_cursor,
        !app.gold_saucer_focus_bar,
        2,
        &th,
        Some(&ch_foot),
    );
    app.hit_map.gold_saucer_rows = hits;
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
    let th = app.theme.palette();
    let rec = app.career_progress.gold_saucer.get(&ch.id);
    let cleared = rec.is_some_and(|r| r.wins > 0);
    let (gtag, gcol) = gimmick_tag(ch.gimmick, app.locale, &th);
    let diff = from_challenger_difficulty(ch.default_difficulty);

    let bonus_tiles = ch
        .opening_board
        .iter()
        .filter(|t| t.tile_bonus.is_some_and(|b| b != 0))
        .count();
    let mut rule_parts = Vec::new();
    if bonus_tiles > 0 {
        rule_parts.push(match app.locale {
            Locale::ZhCn | Locale::ZhTw => format!("{bonus_tiles} 格地形加成(+2)"),
            Locale::En => format!("{bonus_tiles} Terrain Bonus Tiles (+2)"),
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
            Locale::ZhCn => format!("附赠支援手牌: {}", names.join("/")),
            Locale::ZhTw => format!("附贈支援手牌: {}", names.join("/")),
            Locale::En => format!("Bonus Hand: {}", names.join("/")),
            Locale::Ja => format!("追加支援札: {}", names.join("/")),
        });
    }
    if ch.no_turn_draw {
        rule_parts.push(
            tr4(
                app.locale,
                "[无抽牌]",
                "[無抽牌]",
                "[No Draw]",
                "[ドロー無]",
            )
            .into(),
        );
    }
    if rule_parts.is_empty() {
        rule_parts.push(
            tr4(
                app.locale,
                "特殊开局棋盘阵型",
                "特殊開局棋盤陣型",
                "Special Opening Board Formation",
                "特殊盤面フォーメーション",
            )
            .into(),
        );
    }

    let identity = DossierIdentitySpec {
        portrait_card_id: ch.opponent_deck.last().copied().or(Some(ch.reward_card_id)),
        title: ch.name(app.locale).to_string(),
        status_badge: if cleared {
            tr4(
                app.locale,
                "[★ 已通关]",
                "[★ 已通關]",
                "[★ CLEARED]",
                "[★ 達成済]",
            )
            .to_string()
        } else {
            tr4(app.locale, "[新挑战]", "[新挑戰]", "[NEW]", "[未挑戦]").to_string()
        },
        status_color: if cleared { th.positive } else { gcol },
        meta_line: format!(
            "[{gtag}] vs {} ({})",
            ch.opponent_name(app.locale),
            difficulty_label(diff, app.locale)
        ),
        difficulty_stars: Some(difficulty_stars(diff, false)),
        style_tag: Some(rule_parts.join(" · ")),
        banter_quote: None,
        alert_line: rec.filter(|r| r.wins > 0).map(|r| {
            (
                match app.locale {
                    Locale::ZhCn | Locale::ZhTw => format!("历史最佳得分：{} 分", r.best_score),
                    Locale::En => format!("Personal Best: {} pts", r.best_score),
                    Locale::Ja => format!("自己ベスト：{} 点", r.best_score),
                },
                th.positive,
            )
        }),
        is_boss: false,
    };

    let grant = CareerCatalog::embedded().grant_for(CareerUnlockKind::GoldSaucer, &ch.id);
    let booster_n = grant.map(|g| g.booster_cards.len()).unwrap_or(0);
    let extra_note = if booster_n > 0 {
        match app.locale {
            Locale::ZhCn => format!("+ 金碟特别卡包 ({booster_n} 张) · 首次通关解锁"),
            Locale::ZhTw => format!("+ 金碟特別卡包 ({booster_n} 張) · 首次通關解鎖"),
            Locale::En => format!("+ Gold Saucer Pack ({booster_n} cards) on first clear"),
            Locale::Ja => format!("+ ゴールドソーサーパック ({booster_n}枚) 初達成解放"),
        }
    } else {
        tr4(
            app.locale,
            "金碟游乐场特殊挑战首胜限定战利品",
            "金碟遊樂場特殊挑戰首勝限定戰利品",
            "Gold Saucer Special Challenge First-Clear Reward",
            "ゴールドソーサー特殊挑戦・初回勝利報酬",
        )
        .to_string()
    };

    let reward = DossierRewardSpec::Card {
        section_title: tr4(
            app.locale,
            "首次获胜战利品",
            "首次獲勝戰利品",
            "First-Clear Reward",
            "初回達成報酬",
        )
        .to_string(),
        card_id: ch.reward_card_id,
        extra_note,
        obtained: cleared,
        status_label: if cleared {
            tr4(
                app.locale,
                "[已获得 ✓]",
                "[已獲得 ✓]",
                "[OBTAINED ✓]",
                "[獲得済 ✓]",
            )
            .to_string()
        } else {
            tr4(
                app.locale,
                "[首次获胜解锁 ★]",
                "[首次獲勝解鎖 ★]",
                "[FIRST-WIN UNLOCK ★]",
                "[初勝利で解放 ★]",
            )
            .to_string()
        },
    };

    let deck_bar = DossierDeckBarSpec {
        show_deck: true,
        extra_right: String::new(),
    };
    let btns = [
        ButtonSpec::new(
            tr4(
                app.locale,
                "[Enter] 开始特殊挑战",
                "[Enter] 開始特殊挑戰",
                "[Enter] Start Challenge",
                "[Enter] 特殊挑戦開始",
            ),
            th.accent,
        ),
        ButtonSpec::new(
            tr4(
                app.locale,
                "[D] 换出战牌组",
                "[D] 換出戰牌組",
                "[D] Pick Deck",
                "[D] デッキ変更",
            ),
            th.accent_alt,
        ),
    ];

    let summary_txt = ch.summary(app.locale).to_string();
    let opp_deck = &ch.opponent_deck;

    let rects = render_dossier_panel(
        frame,
        app,
        area,
        &format!("{} · [{gtag}]", ch.name(app.locale)),
        &identity,
        tr4(
            app.locale,
            "规则简报与对手 15 张卡组",
            "規則簡報與對手 15 張卡組",
            "Challenge Rules & Opponent 15-Card Deck",
            "特殊ルール・相手15枚デッキ",
        ),
        |frame, mid_area, th| {
            let show_sum = mid_area.height >= 4 && !summary_txt.is_empty();
            let roster_area = if show_sum {
                let split = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([Constraint::Length(2), Constraint::Min(2)])
                    .split(mid_area);
                frame.render_widget(
                    Paragraph::new(Line::from(Span::styled(
                        summary_txt,
                        Style::default().fg(th.text).bg(th.panel_bg),
                    )))
                    .style(Style::default().bg(th.panel_bg))
                    .wrap(Wrap { trim: true }),
                    split[0],
                );
                split[1]
            } else {
                mid_area
            };
            render_compact_card_roster(frame, app, roster_area, opp_deck, &[], th);
        },
        &reward,
        Some(&deck_bar),
        &btns,
        app.gold_saucer_btn_cursor.min(1),
        app.gold_saucer_focus_bar,
        compact,
    );

    app.hit_map.gold_saucer_btn_primary = rects.first().copied();
    app.hit_map.gold_saucer_btn_secondary = None;
    app.hit_map.gold_saucer_btn_deck = rects.get(1).copied();
}

fn render_survival_list(frame: &mut Frame, app: &mut App, area: Rect) {
    let th = app.theme.palette();
    let list = GoldSaucerCatalog::embedded().survival_challenges();
    let rows: Vec<DossierListRow> = list
        .iter()
        .map(|surv| {
            let rec = app.career_progress.survival.get(&surv.id);
            let (mbadge, mcol) = medal_badge(rec.and_then(|r| r.best_medal), app.locale, &th);
            let active_tag = app
                .survival_session
                .as_ref()
                .filter(|s| s.challenge_id() == surv.id && !s.status().is_finished())
                .map(|s| format!(" [R{}/{}]", s.current_round(), s.total_rounds()))
                .unwrap_or_default();
            let has_active = !active_tag.is_empty();
            let cleared = rec.is_some_and(|r| r.clears > 0 || r.best_medal.is_some());
            DossierListRow {
                title: format!(
                    "{} ({}R){active_tag}",
                    surv.name(app.locale),
                    surv.rounds.len()
                ),
                subtitle: match app.locale {
                    Locale::ZhCn | Locale::ZhTw => format!(
                        "铜{} / 银{} / 金{} · 奖 #{:03}",
                        surv.targets.bronze,
                        surv.targets.silver,
                        surv.targets.gold,
                        surv.reward_card_id
                    ),
                    Locale::En => format!(
                        "B:{} S:{} G:{} · #{:03}",
                        surv.targets.bronze,
                        surv.targets.silver,
                        surv.targets.gold,
                        surv.reward_card_id
                    ),
                    Locale::Ja => format!(
                        "銅{} / 銀{} / 金{} · #{:03}",
                        surv.targets.bronze,
                        surv.targets.silver,
                        surv.targets.gold,
                        surv.reward_card_id
                    ),
                },
                right_badge: mbadge.to_string(),
                status: if has_active {
                    DossierRowStatus::Active
                } else if cleared {
                    DossierRowStatus::Cleared
                } else {
                    DossierRowStatus::Available
                },
                right_badge_color: Some(mcol),
                section_divider: None,
            }
        })
        .collect();

    let g = app.glyphs();
    let surv_foot = match app.locale {
        Locale::ZhCn => format!("{}切特殊挑战 · 共享15张卡库", g.prev_next_tab()),
        Locale::ZhTw => format!("{}切特殊挑戰 · 共享15張卡庫", g.prev_next_tab()),
        Locale::En => format!("{}Challenges · Shared 15-Card Deck", g.prev_next_tab()),
        Locale::Ja => format!("{}特殊挑戦へ · 15枚デッキ共有", g.prev_next_tab()),
    };
    let hits = render_dossier_list(
        frame,
        area,
        tr4(
            app.locale,
            "多轮生存连战",
            "多輪生存連戰",
            "Survival Gauntlets",
            "サバイバル連戦",
        ),
        &rows,
        app.gold_saucer_cursor,
        !app.gold_saucer_focus_bar,
        2,
        &th,
        Some(&surv_foot),
    );
    app.hit_map.gold_saucer_rows = hits;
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
    let th = app.theme.palette();
    let rec = app.career_progress.survival.get(&surv.id);
    let cleared = rec.is_some_and(|r| r.clears > 0 || r.best_medal.is_some());
    let (mbadge, mcol) = medal_badge(rec.and_then(|r| r.best_medal), app.locale, &th);
    let has_boss = surv.rounds.iter().any(|r| r.boss_id.is_some());
    let cur_score = active_snap
        .map(|s| s.cumulative_player_score)
        .unwrap_or_else(|| rec.map(|r| r.best_cumulative_score).unwrap_or(0));

    let live_alert = active_snap.map(|s| {
        let carried: Vec<String> = s
            .carried_player_hand
            .iter()
            .take(3)
            .map(|&id| app.card_name(id))
            .collect();
        let txt = match app.locale {
            Locale::ZhCn | Locale::ZhTw => format!(
                "进行中 R{}/{} · 剩牌库 {}/{DECK_SIZE} · 继承手牌({}) {}",
                s.current_round,
                s.total_rounds,
                s.remaining_player_deck.len(),
                s.carried_player_hand.len(),
                carried.join("/")
            ),
            Locale::En => format!(
                "Live R{}/{} · Deck {}/{DECK_SIZE} · Carry({}) {}",
                s.current_round,
                s.total_rounds,
                s.remaining_player_deck.len(),
                s.carried_player_hand.len(),
                carried.join("/")
            ),
            Locale::Ja => format!(
                "進行中 R{}/{} · 山札 {}/{DECK_SIZE} · 持越({}) {}",
                s.current_round,
                s.total_rounds,
                s.remaining_player_deck.len(),
                s.carried_player_hand.len(),
                carried.join("/")
            ),
        };
        (txt, th.positive)
    });

    let portrait_id = if has_boss {
        Some(SHADOWBLOOD_QUEEN_CARD_ID)
    } else {
        Some(surv.reward_card_id)
    };
    let identity = DossierIdentitySpec {
        portrait_card_id: portrait_id,
        title: format!(
            "{} ({}{})",
            surv.name(app.locale),
            surv.rounds.len(),
            tr4(app.locale, "轮", "輪", "R", "戦")
        ),
        status_badge: format!("[{mbadge}]"),
        status_color: mcol,
        meta_line: surv.summary(app.locale).to_string(),
        difficulty_stars: Some(if has_boss {
            "★★★★★"
        } else if surv.rounds.len() >= 4 {
            "★★★★☆"
        } else {
            "★★★☆☆"
        }),
        style_tag: Some(match app.locale {
            Locale::ZhCn | Locale::ZhTw => format!(
                "累计 {} 分 · 铜{} 银{} 金{}",
                cur_score, surv.targets.bronze, surv.targets.silver, surv.targets.gold
            ),
            Locale::En => format!(
                "Score {} · B:{} S:{} G:{}",
                cur_score, surv.targets.bronze, surv.targets.silver, surv.targets.gold
            ),
            Locale::Ja => format!(
                "累計 {} 点 · 銅{} 銀{} 金{}",
                cur_score, surv.targets.bronze, surv.targets.silver, surv.targets.gold
            ),
        }),
        banter_quote: None,
        alert_line: live_alert,
        is_boss: has_boss,
    };

    let reward = DossierRewardSpec::Card {
        section_title: tr4(
            app.locale,
            "生存战通关战利品与奖牌",
            "生存戰通關戰利品與獎牌",
            "Survival Reward & Medals",
            "サバイバル報酬＆メダル",
        )
        .to_string(),
        card_id: surv.reward_card_id,
        extra_note: match app.locale {
            Locale::ZhCn => format!(
                "目标积分：·铜 {} / ●银 {} / ★金 {}（当前最高 {} 分）",
                surv.targets.bronze, surv.targets.silver, surv.targets.gold, cur_score
            ),
            Locale::ZhTw => format!(
                "目標積分：·銅 {} / ●銀 {} / ★金 {}（目前最高 {} 分）",
                surv.targets.bronze, surv.targets.silver, surv.targets.gold, cur_score
            ),
            Locale::En => format!(
                "Medal Targets: ·Brz {} / ●Slv {} / ★Gld {} (Best {})",
                surv.targets.bronze, surv.targets.silver, surv.targets.gold, cur_score
            ),
            Locale::Ja => format!(
                "目標累計点：·銅 {} / ●銀 {} / ★金 {}（最高 {} 点）",
                surv.targets.bronze, surv.targets.silver, surv.targets.gold, cur_score
            ),
        },
        obtained: cleared,
        status_label: if cleared {
            tr4(
                app.locale,
                "[已获得 ✓]",
                "[已獲得 ✓]",
                "[OBTAINED ✓]",
                "[獲得済 ✓]",
            )
            .to_string()
        } else {
            tr4(
                app.locale,
                "[首次通关解锁 ★]",
                "[首次通關解鎖 ★]",
                "[FIRST-CLEAR UNLOCK ★]",
                "[初制覇で解放 ★]",
            )
            .to_string()
        },
    };

    let (pri_lbl, pri_col, sec_opt) = match active_snap {
        Some(s) if s.can_advance => (
            tr4(
                app.locale,
                "[Enter] 进入下一轮!",
                "[Enter] 進入下一輪!",
                "[Enter] Next Round!",
                "[Enter] 次の回戦へ!",
            ),
            th.positive,
            Some(tr4(
                app.locale,
                "[X] 放弃",
                "[X] 放棄",
                "[X] Abandon",
                "[X] 放棄",
            )),
        ),
        Some(s) if !s.status.is_finished() => (
            tr4(
                app.locale,
                "[Enter] 继续生存战",
                "[Enter] 繼續生存戰",
                "[Enter] Resume Run",
                "[Enter] 連戦再開",
            ),
            th.p1,
            Some(tr4(
                app.locale,
                "[X] 放弃",
                "[X] 放棄",
                "[X] Abandon",
                "[X] 放棄",
            )),
        ),
        _ => (
            tr4(
                app.locale,
                "[Enter] 开启生存战",
                "[Enter] 開啟生存戰",
                "[Enter] Start Survival",
                "[Enter] サバイバル開始",
            ),
            th.accent,
            None,
        ),
    };

    let deck_lbl = tr4(app.locale, "[D] 牌组", "[D] 牌組", "[D] Deck", "[D] デッキ");
    let mut btns = vec![ButtonSpec::new(pri_lbl, pri_col)];
    if let Some(s_lbl) = sec_opt {
        btns.push(ButtonSpec::new(s_lbl, th.text));
    }
    btns.push(ButtonSpec::new(deck_lbl, th.accent_alt));

    let deck_bar = DossierDeckBarSpec {
        show_deck: true,
        extra_right: String::new(),
    };

    let rects = render_dossier_panel(
        frame,
        app,
        area,
        &format!(
            "{} · {} {}",
            surv.name(app.locale),
            surv.rounds.len(),
            tr(app.locale, "轮生存战", "Rounds")
        ),
        &identity,
        tr4(
            app.locale,
            "各轮赛程（奖赏抽牌行 · 无抽牌规则 · 轮次比分）",
            "各輪賽程（獎賞抽牌行 · 無抽牌規則 · 輪次比分）",
            "Round Schedule (Bonus Draw Lane · No-Draw · Scores)",
            "全回戦予定（ボーナス行・ドロー無・戦績）",
        ),
        |frame, mid_area, th| {
            let mut lines = Vec::new();
            for round in &surv.rounds {
                let r_rec = active_snap
                    .and_then(|s| s.round_scores.iter().find(|r| r.round == round.round));
                let is_cur = active_snap
                    .is_some_and(|s| s.current_round == round.round && !s.status.is_finished());
                let marker = if r_rec.is_some() {
                    "★"
                } else if is_cur {
                    "▶"
                } else {
                    "●"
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
                    tr4(
                        app.locale,
                        " [无抽牌]",
                        " [無抽牌]",
                        " [NoDraw]",
                        " [ドロー無]",
                    )
                } else {
                    ""
                };
                let score_str = match r_rec {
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
                let fg = if is_cur {
                    th.border_focus
                } else if r_rec.is_some() {
                    th.positive
                } else if round.boss_id.is_some() {
                    th.p2
                } else {
                    th.text
                };
                lines.push(Line::from(Span::styled(
                    truncate_ellipsis(&txt, mid_area.width as usize),
                    Style::default().fg(fg).bg(th.panel_bg),
                )));
            }
            frame.render_widget(
                Paragraph::new(lines).style(Style::default().bg(th.panel_bg)),
                mid_area,
            );
        },
        &reward,
        Some(&deck_bar),
        &btns,
        app.gold_saucer_btn_cursor.min(btns.len() - 1),
        app.gold_saucer_focus_bar,
        compact,
    );

    if sec_opt.is_some() {
        app.hit_map.gold_saucer_btn_primary = rects.first().copied();
        app.hit_map.gold_saucer_btn_secondary = rects.get(1).copied();
        app.hit_map.gold_saucer_btn_deck = rects.get(2).copied();
    } else {
        app.hit_map.gold_saucer_btn_primary = rects.first().copied();
        app.hit_map.gold_saucer_btn_secondary = None;
        app.hit_map.gold_saucer_btn_deck = rects.get(1).copied();
    }
}
