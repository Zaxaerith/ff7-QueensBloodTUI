// SPDX-License-Identifier: GPL-3.0-only
//! FF7 Rebirth Mode Lobby Main Menu + Unified Active Battle Deck Picker Modal:
//! - Left pane: 7-mode Lobby Navigation (World Tour, Card Carnival, Free Battle,
//!   Deck Workshop & 166 Codex, Replay History & AI Coach, Pixel Gallery, Controls)
//! - Right top pane: Dynamic mode briefing, progress summary, and Free Battle settings
//! - Right bottom pane: Global Active Battle Deck Card (8 Custom Slots + 8 Official Presets)
//!   with `[D]` Deck Picker Modal and `[E]` Edit in Workshop.

use crate::app::{App, HubCategory, MenuItem, P2EngineBackend, difficulty_label};
use crate::renderer::halfblock::{SpriteSize, render_sprite_on_bg};
use crate::screens::daily::{daily_medal_badge, today_yyyymmdd};
use crate::screens::tour::{tour_entry, tour_region_label, tour_total_entries};
use crate::screens::tutorial::tutorial_lessons;
use crate::storage::{ActiveDeckRef, CUSTOM_DECK_SLOTS};
use crate::ui::render_status_bar;
use crate::widgets::{draw_centered_text, tr, tr4, truncate_ellipsis, truncate_width};
use qbt_core::{
    DECK_SIZE, DraftPhase, DraftStatus, GoldSaucerCatalog, Locale, Player, PuzzleCatalog, Rarity,
    TUTORIAL_LESSON_COUNT, TournamentStatus, analyze_deck_curve_with_catalog, format_daily_date,
    generate_daily_challenge,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
};
use unicode_width::UnicodeWidthStr;

fn preset_summary(id: &str, locale: Locale) -> &'static str {
    match (locale, id) {
        (Locale::ZhCn, "starter") => {
            "均衡稳健的新手经典流：低费高机动十字占格，适合快速铺场抢占三线先手。"
        }
        (Locale::ZhCn, "chain") => {
            "摧毁与替换连携流：通过炸弹/圣柜龙定向清场与替换卡爆发，逆转胶着战线。"
        }
        (Locale::ZhCn, "summon") => {
            "强化与召唤体系：搭配希瓦/泰坦等核心召唤兽与强力光环，构筑中后期场面压制。"
        }
        (Locale::ZhCn, "advanced") => {
            "进阶复合能力流：结合多向占格、条件光环与战术控场，考验阵型站位与时机。"
        }
        (Locale::ZhCn, "dynamic") => {
            "动态战力与阈值流：围绕克劳德/伊弗利特等传说卡与全场计数缩放，滚雪球爆发。"
        }
        (Locale::ZhCn, "deathrattle") => {
            "亡语献祭深渊流：主动引爆提灯怪王与炸弹，触发亡语连锁收割与高额力量加成。"
        }
        (Locale::ZhCn, "enfeeble") => {
            "蚀心减益控场流：持续削弱敌方战力并定向点杀低血单位，窒息对手三线得分。"
        }
        (Locale::ZhCn, "swarm") => {
            "陆行鸟与强尼大军：衍生卡牌铺满全场与高频触发协同，形成海啸级铺场攻势。"
        }
        (Locale::ZhTw, "starter") => {
            "均衡穩健的新手經典流：低費高機動十字佔格，適合快速鋪場搶佔三線先手。"
        }
        (Locale::ZhTw, "chain") => {
            "摧毀與替換連攜流：透過炸彈/聖櫃龍定向清場與替換卡爆發，逆轉膠著戰線。"
        }
        (Locale::ZhTw, "summon") => {
            "強化與召喚體系：搭配希瓦/泰坦等核心召喚獸與強力光環，構築中後期場面壓制。"
        }
        (Locale::ZhTw, "advanced") => {
            "進階複合能力流：結合多向佔格、條件光環與戰術控場，考驗陣型站位與時機。"
        }
        (Locale::ZhTw, "dynamic") => {
            "動態戰力與閾值流：圍繞克勞德/伊弗利特等傳說卡與全場計數縮放，滾雪球爆發。"
        }
        (Locale::ZhTw, "deathrattle") => {
            "亡語獻祭深淵流：主動引爆冬貝利王與炸彈，觸發亡語連鎖收割與高額力量加成。"
        }
        (Locale::ZhTw, "enfeeble") => {
            "蝕心減益控場流：持續削弱敵方戰力並定向點殺低血單位，窒息對手三線得分。"
        }
        (Locale::ZhTw, "swarm") => {
            "陸行鳥與強尼大軍：衍生卡牌鋪滿全場與高頻觸發協同，形成海嘯級鋪場攻勢。"
        }
        (Locale::En, "starter") => {
            "Balanced starter deck with agile Rank-1 cross spread for steady 3-lane control."
        }
        (Locale::En, "chain") => {
            "Destruction & replacement synergy using Bomb, Archdragon, and power-copy chains."
        }
        (Locale::En, "summon") => {
            "Enhancement & summon archetype featuring Shiva, Titan, and potent buff auras."
        }
        (Locale::En, "advanced") => {
            "Tactical hybrid deck combining directional spread, conditional auras, and control."
        }
        (Locale::En, "dynamic") => {
            "Dynamic scaling & thresholds anchored by Cloud, Ifrit, and board-wide counters."
        }
        (Locale::En, "deathrattle") => {
            "Sacrifice & on-destroy engine chaining Tonberry King and Bomb payoffs."
        }
        (Locale::En, "enfeeble") => {
            "Enfeeble control deck draining enemy power and picking off weakened lanes."
        }
        (Locale::En, "swarm") => {
            "Chocobo & Johnny swarm flooding lanes with generated tokens and triggers."
        }
        (Locale::Ja, "starter") => "基本のバランス型：低ランクの十字陣地展開で3ラインを安定制圧。",
        (Locale::Ja, "chain") => {
            "消滅・上書き連携型：ボムやアークドラゴンで盤面を制圧し逆転を狙う。"
        }
        (Locale::Ja, "summon") => "強化・召喚獣型：シヴァやタイタンの強力なバフで中終盤を圧倒。",
        (Locale::Ja, "advanced") => {
            "戦術複合型：多方向展開と条件付きオーラで盤面を自在にコントロール。"
        }
        (Locale::Ja, "dynamic") => {
            "動的スケール型：クラウドやイフリートなど盤面数に応じて爆発力を高める。"
        }
        (Locale::Ja, "deathrattle") => {
            "消滅トリガー型：トンベリキングとボムの連鎖で圧倒的パワーを獲得。"
        }
        (Locale::Ja, "enfeeble") => "弱体化コントロール型：相手パワーを削り続けライン得点を封殺。",
        (Locale::Ja, "swarm") => {
            "チョコボ＆ジョニー大軍型：生成カードで全マスを埋め尽くす怒涛の展開。"
        }
        (Locale::ZhCn, _) => "官方预设 15 张对战牌组，开局进入 5 张起手换牌（Mulligan）阶段。",
        (Locale::ZhTw, _) => "官方預設 15 張對戰牌組，開局進入 5 張起手換牌（Mulligan）階段。",
        (Locale::En, _) => "Official 15-card preset deck with opening 5-card Mulligan.",
        (Locale::Ja, _) => "公式15枚プリセットデッキ。開始時に5枚のマリガンを行います。",
    }
}

pub fn render_menu(frame: &mut Frame, app: &mut App, area: Rect) {
    let compact = area.height < 28 || area.width < 98;
    let top_h: u16 = if compact { 2 } else { 4 };

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(top_h),
            Constraint::Min(14),
            Constraint::Length(1),
        ])
        .split(area);

    app.hit_map.hub_category_tabs.clear();
    app.hit_map.menu_items.clear();
    app.hit_map.menu_history_rows.clear();
    app.hit_map.menu_btn_start = None;
    app.hit_map.menu_btn_back_title = None;
    app.hit_map.menu_btn_first = None;
    app.hit_map.menu_btn_vs_mode = None;
    app.hit_map.menu_btn_p2_engine = None;
    app.hit_map.menu_btn_ai_deck = None;
    app.hit_map.menu_btn_ai_diff = None;
    app.hit_map.menu_btn_deck_pick = None;
    app.hit_map.menu_btn_deck_edit = None;
    app.hit_map.menu_btn_demo = None;
    app.hit_map.menu_btn_career_toggle = None;
    app.hit_map.menu_btn_career_starter = None;

    let tour_total = tour_total_entries();
    let tour_done = (0..tour_total)
        .filter_map(tour_entry)
        .filter(|c| app.storage.is_challenger_defeated(c.npc_id()))
        .count();
    let puz_cat = PuzzleCatalog::embedded();
    let puz_total = puz_cat.len();
    let puz_done = puz_cat
        .all()
        .iter()
        .filter(|p| app.storage.is_puzzle_cleared(&p.id))
        .count();

    render_menu_header(
        frame, app, root[0], compact, tour_done, tour_total, puz_done, puz_total,
    );

    let left_w: u16 = if area.width >= 134 {
        42
    } else if area.width >= 106 {
        36
    } else {
        30
    };

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(left_w), Constraint::Min(44)])
        .split(root[1]);

    render_mode_nav(
        frame, app, body[0], compact, tour_done, tour_total, puz_done, puz_total,
    );
    render_lobby_right_column(
        frame, app, body[1], compact, tour_done, tour_total, puz_done, puz_total,
    );

    if app.menu_history_open {
        render_replay_history_modal(frame, app, area);
    }
    render_status_bar(frame, app, root[2]);
}

#[allow(clippy::too_many_arguments)]
fn render_menu_header(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    compact: bool,
    tour_done: usize,
    tour_total: usize,
    puz_done: usize,
    puz_total: usize,
) {
    let rank = app.blood_rank();
    let col = app.career_collection();
    let wide_chip = area.width >= 112;
    let mode_chip = if app.career_mode {
        if wide_chip {
            tr4(
                app.locale,
                "[Tab] ★生涯卡池(收集锁)",
                "[Tab] ★生涯卡池(收集鎖)",
                "[Tab] ★CAREER POOL(Lock)",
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
    } else if wide_chip {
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
    let th = app.theme.palette();
    let mode_style = if app.career_mode {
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
    let rank_txt = if area.width >= 124 && !rank.is_max_rank {
        match app.locale {
            Locale::ZhCn => format!(
                "Lv.{} {} (距下段+{})",
                rank.rank,
                rank.title(app.locale),
                rank.wins_to_next_rank
            ),
            Locale::ZhTw => format!(
                "Lv.{} {} (距下段+{})",
                rank.rank,
                rank.title(app.locale),
                rank.wins_to_next_rank
            ),
            Locale::En => format!(
                "Lv.{} {} (+{} to next)",
                rank.rank,
                rank.title(app.locale),
                rank.wins_to_next_rank
            ),
            Locale::Ja => format!(
                "Lv.{} {} (次まで+{})",
                rank.rank,
                rank.title(app.locale),
                rank.wins_to_next_rank
            ),
        }
    } else {
        format!("Lv.{} {}", rank.rank, rank.title(app.locale))
    };
    let col_txt = match app.locale {
        Locale::ZhCn => format!("图鉴 {}/{}", col.unlocked_unique, col.total_unique),
        Locale::ZhTw => format!("圖鑑 {}/{}", col.unlocked_unique, col.total_unique),
        Locale::En => format!("Cards {}/{}", col.unlocked_unique, col.total_unique),
        Locale::Ja => format!("収集 {}/{}", col.unlocked_unique, col.total_unique),
    };
    let tail = if area.width >= 134 {
        format!(
            " │ {tour_done}/{tour_total} · {puz_done}/{puz_total} │ [L]{}",
            app.locale.code()
        )
    } else {
        format!(" │ [L]{}", app.locale.code())
    };

    let line = Line::from(vec![
        Span::styled(
            " QBT ",
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled(mode_chip, mode_style),
        Span::styled(" │ ", Style::default().fg(th.text_dim)),
        Span::styled(
            rank_txt,
            Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ ", Style::default().fg(th.text_dim)),
        Span::styled(col_txt, Style::default().fg(th.border_focus)),
        Span::styled(tail, Style::default().fg(th.text_dim)),
    ]);

    let inner = if compact {
        area
    } else {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Double)
            .style(Style::default().bg(th.panel_bg).fg(th.text))
            .border_style(Style::default().fg(th.border))
            .title(tr4(
                app.locale,
                " QUEEN'S BLOOD · 模式大厅 (Play Hub) ",
                " QUEEN'S BLOOD · 模式大廳 (Play Hub) ",
                " QUEEN'S BLOOD · Play Hub ",
                " QUEEN'S BLOOD · プレイハブ ",
            ));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        inner
    };

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    app.hit_map.menu_btn_career_toggle =
        Some(Rect::new(inner.x + 5, inner.y, mode_chip.width() as u16, 1));
    frame.render_widget(
        Paragraph::new(line),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );

    // Row 1: 3 clean clickable Play Hub Category Tabs with royal inverted active block
    if inner.height >= 2 {
        let tab_y = inner.y + 1;
        let mut tx = inner.x + 1;
        let max_x = inner.x + inner.width;
        for (idx, cat) in HubCategory::ALL.iter().copied().enumerate() {
            let active = cat == app.hub_category;
            let count = cat.items().len();
            let chip = if active {
                format!("▌ ▶ {} ({count}) ", cat.label(app.locale))
            } else {
                format!("   {} ({count}) ", cat.label(app.locale))
            };
            let cw = chip.width() as u16;
            if tx + cw > max_x {
                break;
            }
            let rect = Rect::new(tx, tab_y, cw, 1);
            app.hit_map.hub_category_tabs.push((cat, rect));
            let style = if active {
                Style::default()
                    .fg(th.select_fg)
                    .bg(th.select_bg)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(th.text_muted).bg(th.panel_bg)
            };
            frame.buffer_mut().set_string(rect.x, rect.y, &chip, style);
            if active {
                frame.buffer_mut().set_string(
                    rect.x,
                    rect.y,
                    "▌",
                    Style::default()
                        .fg(th.border_focus)
                        .bg(th.select_bg)
                        .add_modifier(Modifier::BOLD),
                );
            }
            tx = tx.saturating_add(cw + 1);
            if idx + 1 < HubCategory::ALL.len() && tx + 2 < max_x {
                frame.buffer_mut().set_string(
                    tx,
                    tab_y,
                    "│",
                    Style::default().fg(th.border_subtle).bg(th.panel_bg),
                );
                tx = tx.saturating_add(2);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_mode_nav(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    compact: bool,
    tour_done: usize,
    tour_total: usize,
    puz_done: usize,
    puz_total: usize,
) {
    let th = app.theme.palette();
    let cat_title = format!(" {} [↑/↓ · Enter] ", app.hub_category.label(app.locale));
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(if app.hub_focus_bar {
            BorderType::Rounded
        } else {
            BorderType::Double
        })
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(if app.hub_focus_bar {
            th.border
        } else {
            th.border_focus
        }))
        .title(truncate_ellipsis(
            &cat_title,
            area.width.saturating_sub(2) as usize,
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let items = app.hub_category.items();
    let active_idx = app.hub_cursors[app.hub_category.index()].min(items.len().saturating_sub(1));
    let stride: u16 = if !compact && inner.height >= (items.len() as u16) * 3 + 2 {
        3
    } else if inner.height > (items.len() as u16) * 2 {
        2
    } else {
        1
    };

    let valid_custom = (0..CUSTOM_DECK_SLOTS)
        .filter(|&s| app.is_deck_usable_in_current_mode(ActiveDeckRef::Custom(s)))
        .count();
    let hist_n = app.storage.data.recent_replays.len();
    let px_n = app.sprites.last_summary().total_px_count;
    let gs_cat = GoldSaucerCatalog::embedded();
    let gs_ch_done = gs_cat
        .challenges()
        .iter()
        .filter(|c| {
            app.career_progress
                .gold_saucer
                .get(&c.id)
                .is_some_and(|r| r.wins > 0)
        })
        .count();
    let gs_surv_done = gs_cat
        .survival_challenges()
        .iter()
        .filter(|s| {
            app.career_progress
                .survival
                .get(&s.id)
                .is_some_and(|r| r.clears > 0 || r.best_medal.is_some())
        })
        .count();
    let has_active_tour = app
        .tournament_session
        .as_ref()
        .is_some_and(|s| s.status() == TournamentStatus::InProgress);
    let has_active_surv = app
        .survival_session
        .as_ref()
        .is_some_and(|s| !s.status().is_finished());

    for (idx, &item) in items.iter().enumerate() {
        let y = inner.y + (idx as u16) * stride;
        if y >= inner.y + inner.height {
            break;
        }
        let item_h = stride.min(inner.y + inner.height - y);
        let item_rect = Rect::new(inner.x, y, inner.width, item_h);
        app.hit_map.menu_items.push((item, item_rect));

        let selected = !app.hub_focus_bar && idx == active_idx;
        let marker = if selected { " ▶ " } else { "   " };
        let (title, sub, accent) = match item {
            MenuItem::WorldTour => (
                tr4(
                    app.locale,
                    "世界巡回 · 33挑战者&Boss",
                    "世界巡迴 · 33挑戰者&Boss",
                    "World Tour (33 + Boss)",
                    "ワールドツアー (33人+ボス)",
                )
                .to_string(),
                match app.locale {
                    Locale::ZhCn => format!("    ★ 进度 {tour_done}/{tour_total} · [W]直达"),
                    Locale::ZhTw => format!("    ★ 進度 {tour_done}/{tour_total} · [W]直達"),
                    Locale::En => format!("    ★ {tour_done}/{tour_total} defeated · [W]"),
                    Locale::Ja => format!("    ★ 撃破 {tour_done}/{tour_total} · [W]"),
                },
                th.p2,
            ),
            MenuItem::Tournament => (
                if has_active_tour {
                    tr4(
                        app.locale,
                        "第八神罗号 · 锦标赛 [续打]",
                        "第八神羅號 · 錦標賽 [續打]",
                        "Shinra-8 Cruise [RESUME]",
                        "第八神羅丸大会 [再開]",
                    )
                    .to_string()
                } else {
                    tr4(
                        app.locale,
                        "第八神罗号锦标赛 (5+1)",
                        "第八神羅號錦標賽 (5+1)",
                        "Shinra-8 Tourney (5+1)",
                        "第八神羅丸大会 (5+1)",
                    )
                    .to_string()
                },
                match app.locale {
                    Locale::ZhCn => format!(
                        "    夺冠 {} 次 · [T]直达",
                        app.career_progress.tournament.championships
                    ),
                    Locale::ZhTw => format!(
                        "    奪冠 {} 次 · [T]直達",
                        app.career_progress.tournament.championships
                    ),
                    Locale::En => format!(
                        "    Titles {} · [T]",
                        app.career_progress.tournament.championships
                    ),
                    Locale::Ja => format!(
                        "    優勝 {} 回 · [T]",
                        app.career_progress.tournament.championships
                    ),
                },
                th.border_focus,
            ),
            MenuItem::GoldSaucer => (
                if has_active_surv {
                    tr4(
                        app.locale,
                        "金碟游乐场 · 挑战&生存 [续打]",
                        "金碟遊樂場 · 挑戰&生存 [續打]",
                        "Gold Saucer [RESUME]",
                        "ゴールドソーサー [再開]",
                    )
                    .to_string()
                } else {
                    tr4(
                        app.locale,
                        "金碟游乐场 · 6挑战 & 3生存",
                        "金碟遊樂場 · 6挑戰 & 3生存",
                        "Gold Saucer (6 + 3)",
                        "ゴールドソーサー (6+3)",
                    )
                    .to_string()
                },
                match app.locale {
                    Locale::ZhCn => {
                        format!("    挑战 {gs_ch_done}/6 · 生存 {gs_surv_done}/3 · [S]直达")
                    }
                    Locale::ZhTw => {
                        format!("    挑戰 {gs_ch_done}/6 · 生存 {gs_surv_done}/3 · [S]直達")
                    }
                    Locale::En => format!("    Ch {gs_ch_done}/6 · Surv {gs_surv_done}/3 · [S]"),
                    Locale::Ja => format!("    挑戦 {gs_ch_done}/6 · 生存 {gs_surv_done}/3 · [S]"),
                },
                th.replace_badge,
            ),
            MenuItem::CardCarnival => (
                tr4(
                    app.locale,
                    "卡牌嘉年华 · 22关残局",
                    "卡牌嘉年華 · 22關殘局",
                    "Card Carnival (22 Puzzles)",
                    "カードカーニバル (22問)",
                )
                .to_string(),
                match app.locale {
                    Locale::ZhCn => format!("    ★ 通关 {puz_done}/{puz_total} · [P]直达"),
                    Locale::ZhTw => format!("    ★ 通關 {puz_done}/{puz_total} · [P]直達"),
                    Locale::En => format!("    ★ {puz_done}/{puz_total} cleared · [P]"),
                    Locale::Ja => format!("    ★ クリア {puz_done}/{puz_total} · [P]"),
                },
                th.positive,
            ),
            MenuItem::FreeBattle => (
                if app.menu_hotseat_2p {
                    tr4(
                        app.locale,
                        "自由对战 · 本地双人 2P",
                        "自由對戰 · 本地雙人 2P",
                        "Free Battle (Hotseat 2P)",
                        "フリー対戦 (ローカル2P)",
                    )
                    .to_string()
                } else {
                    tr4(
                        app.locale,
                        "自由对战 · 全卡免锁练牌",
                        "自由對戰 · 全卡免鎖練牌",
                        "Free Battle (All Unlocked)",
                        "フリーバトル (全解放)",
                    )
                    .to_string()
                },
                if app.menu_hotseat_2p {
                    format!("    2P vs {} · [V]切AI", app.p2_deck_label())
                } else if app.p2_engine_backend != P2EngineBackend::BuiltInAi {
                    format!("    {} · [I]切引擎", app.p2_engine_label())
                } else {
                    format!(
                        "    vs {} ({}) · [V]2P",
                        app.current_p2_preset_name(),
                        difficulty_label(app.ai_difficulty, app.locale)
                    )
                },
                th.accent,
            ),
            MenuItem::DeckCodex => (
                tr4(
                    app.locale,
                    "牌组工坊 & 166卡图鉴",
                    "牌組工坊 & 166卡圖鑑",
                    "Deck Workshop & Codex",
                    "デッキ工房 & 166枚図鑑",
                )
                .to_string(),
                match app.locale {
                    Locale::ZhCn => {
                        format!("    可用自建 {valid_custom}/{CUSTOM_DECK_SLOTS} 槽 · [C]直达")
                    }
                    Locale::ZhTw => {
                        format!("    可用自建 {valid_custom}/{CUSTOM_DECK_SLOTS} 槽 · [C]直達")
                    }
                    Locale::En => {
                        format!("    {valid_custom}/{CUSTOM_DECK_SLOTS} valid custom slots · [C]")
                    }
                    Locale::Ja => {
                        format!("    自作枠 {valid_custom}/{CUSTOM_DECK_SLOTS} · [C]")
                    }
                },
                th.p1,
            ),
            MenuItem::ReplayHistory => (
                tr4(
                    app.locale,
                    "对局回放 & AI教练复盘",
                    "對局回放 & AI教練複盤",
                    "Replays & AI Coach",
                    "リプレイ & AIコーチ",
                )
                .to_string(),
                match app.locale {
                    Locale::ZhCn => format!("    本地档案 {hist_n}/20 局 · [R]直达"),
                    Locale::ZhTw => format!("    本機檔案 {hist_n}/20 局 · [R]直達"),
                    Locale::En => format!("    {hist_n}/20 saved replays · [R]"),
                    Locale::Ja => format!("    保存履歴 {hist_n}/20件 · [R]"),
                },
                th.accent_alt,
            ),
            MenuItem::PixelGallery => (
                tr4(
                    app.locale,
                    "166卡像素立绘鉴赏台",
                    "166卡像素立繪鑑賞台",
                    "166-Card Pixel Gallery",
                    "166枚ドット絵ギャラリー",
                )
                .to_string(),
                match app.locale {
                    Locale::ZhCn => format!("    已加载 .px {px_n} 张 · [G]直达"),
                    Locale::ZhTw => format!("    已載入 .px {px_n} 張 · [G]直達"),
                    Locale::En => format!("    {px_n} .px sprites loaded · [G]"),
                    Locale::Ja => format!("    .px スプライト {px_n} 枚 · [G]"),
                },
                th.replace_badge,
            ),
            MenuItem::Honor => (
                tr4(
                    app.locale,
                    "荣誉战绩室 · 勋章墙",
                    "榮譽戰績室 · 勳章牆",
                    "Honor & Stats Hall",
                    "戦績・栄誉室",
                )
                .to_string(),
                match app.locale {
                    Locale::ZhCn => format!(
                        "    Lv.{} · 图鉴 {}/{} · [H]直达",
                        app.blood_rank().rank,
                        app.career_collection().unlocked_unique,
                        app.career_collection().total_unique
                    ),
                    Locale::ZhTw => format!(
                        "    Lv.{} · 圖鑑 {}/{} · [H]直達",
                        app.blood_rank().rank,
                        app.career_collection().unlocked_unique,
                        app.career_collection().total_unique
                    ),
                    Locale::En => format!(
                        "    Lv.{} · {}/{} cards · [H]",
                        app.blood_rank().rank,
                        app.career_collection().unlocked_unique,
                        app.career_collection().total_unique
                    ),
                    Locale::Ja => format!(
                        "    Lv.{} · 収集 {}/{} · [H]",
                        app.blood_rank().rank,
                        app.career_collection().unlocked_unique,
                        app.career_collection().total_unique
                    ),
                },
                th.border_focus,
            ),
            MenuItem::Controls => (
                tr4(
                    app.locale,
                    "操控与演出设置",
                    "操控與演出設定",
                    "Controls & Presentation",
                    "操作・演出設定",
                )
                .to_string(),
                match app.locale {
                    Locale::ZhCn => format!(
                        "    动画:{} · [K]直达",
                        app.controls.anim_speed.label(app.locale)
                    ),
                    Locale::ZhTw => format!(
                        "    動畫:{} · [K]直達",
                        app.controls.anim_speed.label(app.locale)
                    ),
                    Locale::En => format!(
                        "    Speed: {} · [K]",
                        app.controls.anim_speed.label(app.locale)
                    ),
                    Locale::Ja => format!(
                        "    速度:{} · [K]",
                        app.controls.anim_speed.label(app.locale)
                    ),
                },
                th.accent,
            ),
            MenuItem::DailyChallenge => {
                let today = today_yyyymmdd();
                let rec = app.storage.daily_record(today);
                let title = if rec.is_some_and(|r| r.cleared) {
                    tr4(
                        app.locale,
                        "每日挑战 · 今日已通关",
                        "每日挑戰 · 今日已通關",
                        "Daily Challenge [CLEARED]",
                        "デイリー挑戦 [達成済]",
                    )
                    .to_string()
                } else {
                    tr4(
                        app.locale,
                        "每日挑战 · 统一种子",
                        "每日挑戰 · 統一種子",
                        "Daily Unified Challenge",
                        "デイリー共通シード戦",
                    )
                    .to_string()
                };
                let sub = match rec {
                    Some(r) => {
                        let (m, _) = daily_medal_badge(r.best_medal, app.locale, &th);
                        format!(
                            "    {} [{m}] {}-{} · [Y]",
                            format_daily_date(today),
                            r.best_player_score,
                            r.best_opponent_score
                        )
                    }
                    None => format!("    {} · [Y]", format_daily_date(today)),
                };
                (title, sub, th.p1)
            }
            MenuItem::MakoDraft => {
                let has_run = app
                    .draft_session
                    .as_ref()
                    .is_some_and(|s| !s.status().is_finished());
                let title = if has_run {
                    tr4(
                        app.locale,
                        "魔晄轮抽 · 竞技场 [续打]",
                        "魔晄輪抽 · 競技場 [續打]",
                        "Mako Draft [RESUME]",
                        "魔晄ドラフト [再開]",
                    )
                    .to_string()
                } else {
                    tr4(
                        app.locale,
                        "魔晄轮抽 · 15轮三选一",
                        "魔晄輪抽 · 15輪三選一",
                        "Mako Draft Arena (15 Picks)",
                        "魔晄ドラフト (15巡3択)",
                    )
                    .to_string()
                };
                let sub = match app.draft_session.as_ref().map(|s| s.snapshot()) {
                    Some(s) if s.phase == DraftPhase::Drafting => match app.locale {
                        Locale::ZhCn => {
                            format!("    选牌 {}/{} · [U]继续", s.pick_round, s.total_picks)
                        }
                        Locale::ZhTw => {
                            format!("    選牌 {}/{} · [U]繼續", s.pick_round, s.total_picks)
                        }
                        Locale::En => {
                            format!("    Pick {}/{} · [U]", s.pick_round, s.total_picks)
                        }
                        Locale::Ja => {
                            format!("    選牌 {}/{} · [U]", s.pick_round, s.total_picks)
                        }
                    },
                    Some(s) if s.phase == DraftPhase::Battling => {
                        format!("    {}W-{}L · [U]", s.wins, s.losses)
                    }
                    _ => match app.locale {
                        Locale::ZhCn => format!(
                            "    制霸 {} 次 · 最高 {} 胜 · [U]",
                            app.storage.data.draft_stats.runs_cleared,
                            app.storage.data.draft_stats.best_wins
                        ),
                        Locale::ZhTw => format!(
                            "    制霸 {} 次 · 最高 {} 勝 · [U]",
                            app.storage.data.draft_stats.runs_cleared,
                            app.storage.data.draft_stats.best_wins
                        ),
                        Locale::En => format!(
                            "    Clears {} · Best {}W · [U]",
                            app.storage.data.draft_stats.runs_cleared,
                            app.storage.data.draft_stats.best_wins
                        ),
                        Locale::Ja => format!(
                            "    制覇 {} 回 · 最高 {} 勝 · [U]",
                            app.storage.data.draft_stats.runs_cleared,
                            app.storage.data.draft_stats.best_wins
                        ),
                    },
                };
                (title, sub, th.positive)
            }
            MenuItem::PuzzleWorkshop => {
                let saved_n = app.storage.data.workshop_drafts.len();
                let title = tr4(
                    app.locale,
                    "残局工坊 · 自制与DFS求解",
                    "殘局工坊 · 自製與DFS求解",
                    "Puzzle Workshop (Editor)",
                    "パズル工房 (自作・解析)",
                )
                .to_string();
                let sub = match app.locale {
                    Locale::ZhCn => format!("    草稿 {saved_n}/8 · QBP1分享 · [N]"),
                    Locale::ZhTw => format!("    草稿 {saved_n}/8 · QBP1分享 · [N]"),
                    Locale::En => format!("    Drafts {saved_n}/8 · QBP1 · [N]"),
                    Locale::Ja => format!("    下書き {saved_n}/8 · QBP1 · [N]"),
                };
                (title, sub, th.border_focus)
            }
            MenuItem::KalmTutorial => {
                let tut_done = app.storage.tutorial_completed_count();
                let title = match app.locale {
                    Locale::ZhCn => {
                        format!("卡姆新手教学 ({tut_done}/{TUTORIAL_LESSON_COUNT})")
                    }
                    Locale::ZhTw => {
                        format!("卡姆新手教學 ({tut_done}/{TUTORIAL_LESSON_COUNT})")
                    }
                    Locale::En => format!("Kalm Tutorial ({tut_done}/{TUTORIAL_LESSON_COUNT})"),
                    Locale::Ja => {
                        format!("カーム入門チュートリアル ({tut_done}/{TUTORIAL_LESSON_COUNT})")
                    }
                };
                let sub = if app.storage.is_tutorial_all_completed() {
                    tr4(
                        app.locale,
                        "    ★ 5课已毕业 · 随时重温 · [?]直达",
                        "    ★ 5課已畢業 · 隨時重溫 · [?]直達",
                        "    ★ All 5 Cleared · Replay · [?]",
                        "    ★ 全5課クリア済 · 復習 · [?]",
                    )
                    .to_string()
                } else {
                    match app.locale {
                        Locale::ZhCn => {
                            format!(
                                "    5步官方微课 · {tut_done}/{TUTORIAL_LESSON_COUNT} · [?]直达"
                            )
                        }
                        Locale::ZhTw => {
                            format!(
                                "    5步官方微課 · {tut_done}/{TUTORIAL_LESSON_COUNT} · [?]直達"
                            )
                        }
                        Locale::En => "    5-Lesson Interactive Guide · [?]".to_string(),
                        Locale::Ja => "    5ステップ実践ガイド · [?]".to_string(),
                    }
                };
                (title, sub, th.p1)
            }
        };

        let title_str = format!("{marker}{title}");
        let buf = frame.buffer_mut();
        if selected {
            for x in item_rect.x..(item_rect.x + item_rect.width) {
                buf[(x, y)]
                    .set_symbol(" ")
                    .set_style(Style::default().bg(th.select_bg).fg(th.select_fg));
            }
            buf.set_string(
                item_rect.x,
                y,
                "▌",
                Style::default()
                    .fg(th.border_focus)
                    .bg(th.select_bg)
                    .add_modifier(Modifier::BOLD),
            );
            buf.set_string(
                item_rect.x + 1,
                y,
                truncate_ellipsis(&title_str, item_rect.width.saturating_sub(1) as usize),
                Style::default()
                    .fg(th.select_fg)
                    .bg(th.select_bg)
                    .add_modifier(Modifier::BOLD),
            );
            if stride >= 2 && y + 1 < inner.y + inner.height {
                buf.set_string(
                    item_rect.x,
                    y + 1,
                    "│",
                    Style::default().fg(th.crimson).bg(th.panel_bg),
                );
                buf.set_string(
                    item_rect.x + 1,
                    y + 1,
                    truncate_ellipsis(&sub, item_rect.width.saturating_sub(1) as usize),
                    Style::default().fg(accent).bg(th.panel_bg),
                );
            }
        } else {
            buf.set_string(
                item_rect.x,
                y,
                truncate_ellipsis(&title_str, item_rect.width as usize),
                Style::default().fg(th.text).bg(th.panel_bg),
            );
            if stride >= 2 && y + 1 < inner.y + inner.height {
                buf.set_string(
                    item_rect.x,
                    y + 1,
                    truncate_ellipsis(&sub, item_rect.width as usize),
                    Style::default().fg(th.text_muted).bg(th.panel_bg),
                );
            }
        }
    }

    let used_h = (items.len() as u16) * stride;
    if inner.height >= used_h + 2 {
        let foot_y = inner.y + inner.height - 1;
        draw_centered_text(
            frame.buffer_mut(),
            inner,
            foot_y,
            tr4(
                app.locale,
                "[←/→]切分类 · [↓]底栏按钮 · [Esc]回标题",
                "[←/→]切分類 · [↓]底欄按鈕 · [Esc]回標題",
                "[Lt/Rt]Category · [Dn]Actions · [Esc]Title",
                "[←/→]カテゴリ · [↓]操作バー · [Esc]タイトル",
            ),
            Style::default().fg(th.text_dim),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn render_lobby_right_column(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    compact: bool,
    tour_done: usize,
    tour_total: usize,
    puz_done: usize,
    puz_total: usize,
) {
    let deck_card_h: u16 = if compact { 7 } else { 10 };
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(8), Constraint::Length(deck_card_h)])
        .split(area);

    render_mode_briefing(
        frame, app, v[0], compact, tour_done, tour_total, puz_done, puz_total,
    );
    render_active_deck_card(frame, app, v[1], compact);
}

#[allow(clippy::too_many_arguments)]
fn render_mode_briefing(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    compact: bool,
    tour_done: usize,
    tour_total: usize,
    puz_done: usize,
    puz_total: usize,
) {
    let th = app.theme.palette();
    let item = app.current_menu_item();
    let (block_title, accent) = match item {
        MenuItem::WorldTour => (
            tr(
                app.locale,
                " 模式简报 · 世界巡回 ",
                " Briefing · World Tour ",
            ),
            th.p2,
        ),
        MenuItem::Tournament => (
            tr(
                app.locale,
                " 模式简报 · 第八神罗号游轮锦标赛 ",
                " Briefing · Shinra-8 Tournament ",
            ),
            th.border_focus,
        ),
        MenuItem::GoldSaucer => (
            tr(
                app.locale,
                " 模式简报 · 金碟游乐场 ",
                " Briefing · Gold Saucer ",
            ),
            th.replace_badge,
        ),
        MenuItem::CardCarnival => (
            tr(
                app.locale,
                " 模式简报 · 卡牌嘉年华 ",
                " Briefing · Card Carnival ",
            ),
            th.positive,
        ),
        MenuItem::FreeBattle => (
            tr(
                app.locale,
                " 模式简报 · 自由对战 ",
                " Briefing · Free Battle ",
            ),
            th.accent,
        ),
        MenuItem::DeckCodex => (
            tr(
                app.locale,
                " 模式简报 · 牌组工坊 & 图鉴 ",
                " Briefing · Workshop & Codex ",
            ),
            th.p1,
        ),
        MenuItem::ReplayHistory => (
            tr(
                app.locale,
                " 模式简报 · 回放与AI教练 ",
                " Briefing · Replays & Coach ",
            ),
            th.accent_alt,
        ),
        MenuItem::PixelGallery => (
            tr(
                app.locale,
                " 模式简报 · 像素立绘鉴赏台 ",
                " Briefing · Pixel Gallery ",
            ),
            th.replace_badge,
        ),
        MenuItem::Honor => (
            tr(
                app.locale,
                " 模式简报 · 荣誉战绩室 ",
                " Briefing · Honor & Stats Hall ",
            ),
            th.border_focus,
        ),
        MenuItem::Controls => (
            tr(
                app.locale,
                " 模式简报 · 操控与演出设置 ",
                " Briefing · Controls & Speed ",
            ),
            th.accent,
        ),
        MenuItem::DailyChallenge => (
            tr4(
                app.locale,
                " 模式简报 · 每日统一种子挑战 ",
                " 模式簡報 · 每日統一種子挑戰 ",
                " Briefing · Daily Challenge ",
                " モード案内 · デイリー挑戦 ",
            ),
            th.p1,
        ),
        MenuItem::MakoDraft => (
            tr4(
                app.locale,
                " 模式简报 · 魔晄轮抽竞技场 ",
                " 模式簡報 · 魔晄輪抽競技場 ",
                " Briefing · Mako Draft Arena ",
                " モード案内 · 魔晄ドラフト ",
            ),
            th.positive,
        ),
        MenuItem::PuzzleWorkshop => (
            tr4(
                app.locale,
                " 模式简报 · 可视化残局工坊 ",
                " 模式簡報 · 視覺化殘局工坊 ",
                " Briefing · Puzzle Workshop ",
                " モード案内 · パズル工房 ",
            ),
            th.border_focus,
        ),
        MenuItem::KalmTutorial => (
            tr4(
                app.locale,
                " 模式简报 · 卡姆镇官方5步教学 ",
                " 模式簡報 · 卡姆鎮官方5步教學 ",
                " Briefing · Kalm Town Tutorial (5 Lessons) ",
                " モード案内 · カーム公式5ステップ入門 ",
            ),
            th.p1,
        ),
    };

    let outer = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(th.border))
        .title(block_title);
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    if inner.height < 3 || inner.width < 20 {
        return;
    }

    let show_qbi_row =
        item == MenuItem::FreeBattle && !app.menu_hotseat_2p && app.has_any_qbi_engine();
    let action_h: u16 = if item == MenuItem::FreeBattle {
        let base = if compact { 3 } else { 5 };
        if show_qbi_row { base + 1 } else { base }
    } else if compact {
        2
    } else {
        3
    };
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(3), Constraint::Length(action_h)])
        .split(inner);

    let mut lines: Vec<Line<'static>> = Vec::new();
    match item {
        MenuItem::WorldTour => {
            let next_target = (0..tour_total)
                .filter_map(tour_entry)
                .find(|c| !app.storage.is_challenger_defeated(c.npc_id()));
            lines.push(Line::from(vec![Span::styled(
                tr(
                    app.locale,
                    "【世界巡回 · 33 挑战者 + 血之女王】",
                    "[World Tour · 33 Challengers + Boss]",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )]));
            lines.push(Line::from(Span::styled(
                match app.locale {
                    Locale::ZhCn => format!(
                        "横跨卡姆至尼布尔海姆 9 大区域，挑战 33 位风格各异的牌手与终极 Boss 血之女王（已击败 {tour_done}/{tour_total}）。"
                    ),
                    Locale::ZhTw => format!(
                        "橫跨卡姆至尼布爾海姆 9 大區域，挑戰 33 位風格各異的牌手與終極 Boss 血之女王（已擊敗 {tour_done}/{tour_total}）。"
                    ),
                    Locale::En => format!(
                        "Battle 33 distinct opponents across 9 regions plus Boss Shadowblood Queen ({tour_done}/{tour_total} defeated)."
                    ),
                    Locale::Ja => format!(
                        "カームからニブルヘイムまで全9エリアの33人＆最終ボスに挑戦（撃破 {tour_done}/{tour_total}）。"
                    ),
                },
                Style::default().fg(th.text),
            )));
            if let Some(target) = next_target {
                let region = tour_region_label(target.region(), app.locale);
                lines.push(Line::from(vec![
                    Span::styled(
                        tr(app.locale, "下一目标：", "Next target: "),
                        Style::default().fg(th.text_dim),
                    ),
                    Span::styled(
                        format!(
                            "{} ({region} · {})",
                            target.display_name(app.locale),
                            target.tier_str().to_ascii_uppercase()
                        ),
                        Style::default()
                            .fg(th.border_focus)
                            .add_modifier(Modifier::BOLD),
                    ),
                ]));
            } else {
                lines.push(Line::from(Span::styled(
                    tr(
                        app.locale,
                        "★ 已制霸全部 34 位巡回挑战者与血之女王！",
                        "★ All 34 World Tour opponents defeated!",
                    ),
                    Style::default()
                        .fg(th.positive)
                        .add_modifier(Modifier::BOLD),
                )));
            }
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "开战自动使用下方选定的「当前出战牌组」（支持全部 8 个自建槽位与 8 套官方预设）。",
                    "Uses your Active Battle Deck below (any of 8 Custom Slots or 8 Official Presets).",
                ),
                Style::default().fg(th.text_muted),
            )));
        }
        MenuItem::Tournament => {
            let rec = &app.career_progress.tournament;
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "【第八神罗号 · 5+1 轮淘汰锦标赛】",
                    "[Shinra-8 Cruise · 5+1 Elimination Tournament]",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "连战 R1 Felix → R2 爱丽丝 → R3 巴雷特 → R4 蒂法 → R5 决赛·雷吉娜，夺冠解锁第 6 轮红十三·赤牙特别表演赛！",
                    "Defeat Felix -> Aerith -> Barret -> Tifa -> Final Regina to win the Championship and unlock Round 6 vs Red XIII!",
                ),
                Style::default().fg(th.text),
            )));
            if let Some(ref sess) = app.tournament_session {
                let s = sess.snapshot();
                lines.push(Line::from(Span::styled(
                    match app.locale {
                        Locale::ZhCn => format!(
                            "★ 检测到未完成锦标赛断点：第 {}/{} 轮 vs {}（剩 {} 次重赛）",
                            s.current_round,
                            s.main_rounds,
                            s.round_spec.opponent_name(app.locale),
                            s.retries_remaining
                        ),
                        Locale::ZhTw => format!(
                            "★ 偵測到未完成錦標賽斷點：第 {}/{} 輪 vs {}（剩 {} 次重賽）",
                            s.current_round,
                            s.main_rounds,
                            s.round_spec.opponent_name(app.locale),
                            s.retries_remaining
                        ),
                        Locale::En => format!(
                            "★ Active Checkpoint: R{}/{} vs {} ({} retries left)",
                            s.current_round,
                            s.main_rounds,
                            s.round_spec.opponent_name(app.locale),
                            s.retries_remaining
                        ),
                        Locale::Ja => format!(
                            "★ 中断データあり：第{}/{}回戦 vs {}（残りリトライ{}回）",
                            s.current_round,
                            s.main_rounds,
                            s.round_spec.opponent_name(app.locale),
                            s.retries_remaining
                        ),
                    },
                    Style::default()
                        .fg(th.positive)
                        .add_modifier(Modifier::BOLD),
                )));
            } else {
                lines.push(Line::from(Span::styled(
                    match app.locale {
                        Locale::ZhCn => format!(
                            "生涯记录：夺冠 {} 次 · 最佳 {} 胜（每轮享 1 次重赛机会，全程自动断点存档）。",
                            rec.championships, rec.best_run_wins
                        ),
                        Locale::ZhTw => format!(
                            "生涯紀錄：奪冠 {} 次 · 最佳 {} 勝（每輪享 1 次重賽機會，全程自動斷點存檔）。",
                            rec.championships, rec.best_run_wins
                        ),
                        Locale::En => format!(
                            "Career Record: {} Titles · Best {} Wins (1 retry/round, auto-saved).",
                            rec.championships, rec.best_run_wins
                        ),
                        Locale::Ja => format!(
                            "戦績：優勝 {} 回・最高 {} 勝（各戦1回リトライ可・自動中断保存）。",
                            rec.championships, rec.best_run_wins
                        ),
                    },
                    Style::default().fg(th.text_muted),
                )));
            }
        }
        MenuItem::GoldSaucer => {
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "【金碟游乐场 · 6 大特殊挑战 & 3 大多轮生存战】",
                    "[Gold Saucer · 6 Special Challenges & 3 Survival Gauntlets]",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "挑战高地 +2 地形、两翼受敌阵型、支援衍生手牌；并在 3~5 轮共享 15 卡牌库生存战中争夺奖赏抽牌行与铜/银/金奖牌！",
                    "Conquer +2 terrain, flanking formations, bonus hands, and 3-5 round Survival gauntlets with carryover hands & medals!",
                ),
                Style::default().fg(th.text),
            )));
            if let Some(ref sess) = app.survival_session
                && !sess.status().is_finished()
            {
                let s = sess.snapshot();
                lines.push(Line::from(Span::styled(
                    match app.locale {
                        Locale::ZhCn => format!(
                            "★ 生存战可续打：{} 第 {}/{} 轮 · 累计 {} 分 · 剩牌库 {} 张",
                            sess.challenge().name(app.locale),
                            s.current_round,
                            s.total_rounds,
                            s.cumulative_player_score,
                            s.remaining_player_deck.len()
                        ),
                        Locale::ZhTw => format!(
                            "★ 生存戰可續打：{} 第 {}/{} 輪 · 累計 {} 分 · 剩牌庫 {} 張",
                            sess.challenge().name(app.locale),
                            s.current_round,
                            s.total_rounds,
                            s.cumulative_player_score,
                            s.remaining_player_deck.len()
                        ),
                        Locale::En => format!(
                            "★ Active Survival: {} R{}/{} · Total {} pts · {} deck left",
                            sess.challenge().name(app.locale),
                            s.current_round,
                            s.total_rounds,
                            s.cumulative_player_score,
                            s.remaining_player_deck.len()
                        ),
                        Locale::Ja => format!(
                            "★ サバイバル再開可：{} R{}/{} · 累計 {} 点 · 残デッキ {} 枚",
                            sess.challenge().name(app.locale),
                            s.current_round,
                            s.total_rounds,
                            s.cumulative_player_score,
                            s.remaining_player_deck.len()
                        ),
                    },
                    Style::default()
                        .fg(th.positive)
                        .add_modifier(Modifier::BOLD),
                )));
            }
        }
        MenuItem::CardCarnival => {
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "【卡牌嘉年华 · 22 关战术残局解谜】",
                    "[Card Carnival · 22 Tactical Puzzles]",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                match app.locale {
                    Locale::ZhCn => format!(
                        "太阳海岸经典单人固定手牌残局，考验占位连锁、替换与毁灭计算（已通关 {puz_done}/{puz_total}）。"
                    ),
                    Locale::ZhTw => format!(
                        "太陽海岸經典單人固定手牌殘局，考驗佔位連鎖、替換與毀滅計算（已通關 {puz_done}/{puz_total}）。"
                    ),
                    Locale::En => format!(
                        "Costa del Sol single-turn tactical puzzles with fixed hands ({puz_done}/{puz_total} cleared)."
                    ),
                    Locale::Ja => format!(
                        "コスタ・デル・ソルの詰将棋パズル22問（クリア {puz_done}/{puz_total}）。"
                    ),
                },
                Style::default().fg(th.text),
            )));
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "内置 [H] DFS 求解器提示下一步正解、[R] 秒速重开，并支持 QBP1- 自定义残局导入与导出。",
                    "Includes [H] DFS solver hints, [R] instant retry, and QBP1- custom puzzle import/export.",
                ),
                Style::default().fg(th.text_muted),
            )));
        }
        MenuItem::FreeBattle => {
            if app.menu_hotseat_2p {
                lines.push(Line::from(Span::styled(
                    tr4(
                        app.locale,
                        "【自由对战 · 本地双人热座 2P（零联网同屏对弈）】",
                        "【自由對戰 · 本地雙人熱座 2P（零聯網同螢幕對弈）】",
                        "[Free Battle · Local Hotseat 2P (Zero-Network Same-Screen PvP)]",
                        "【フリーバトル · ローカル 2P ホットシート（オフライン同画面対戦）】",
                    ),
                    Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
                )));
                lines.push(Line::from(Span::styled(
                    tr4(
                        app.locale,
                        "P1 与 P2 均可自由选用 8 套官方预设或 8 个自建槽位（永远免生涯锁）。双人独立起手换牌，回合交替自动开启防偷看切换幕。",
                        "P1 與 P2 均可自由選用 8 套官方預設或 8 個自建槽位（永遠免生涯鎖）。雙人獨立起手換牌，回合交替自動開啟防偷看切換幕。",
                        "Both P1 & P2 freely pick any of 8 Official Presets or 8 Custom Slots (Career-exempt). Dual Mulligan + anti-peek Privacy Curtain every turn.",
                        "P1・P2ともに公式8組/自作8枠を自由選択（制限なし）。各自マリガン＆交代時の覗き見防止幕を完備。",
                    ),
                    Style::default().fg(th.text),
                )));
                lines.push(Line::from(vec![
                    Span::styled(
                        tr4(
                            app.locale,
                            "P2 牌组：",
                            "P2 牌組：",
                            "P2 Deck: ",
                            "P2 デッキ：",
                        ),
                        Style::default().fg(th.text_dim),
                    ),
                    Span::styled(
                        app.p2_deck_label(),
                        Style::default().fg(th.p2).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        tr4(
                            app.locale,
                            "  （按 [X] 打开选牌器 · [←/→] 快速切换 · [V] 切回单人 AI）",
                            "  （按 [X] 開啟選牌器 · [←/→] 快速切換 · [V] 切回單人 AI）",
                            "  ([X] Deck Picker · [Lt/Rt] Cycle · [V] Switch to vs AI)",
                            "  （[X] デッキ選択 · [←/→] 切替 · [V] AI対戦へ戻す）",
                        ),
                        Style::default().fg(th.text_dim),
                    ),
                ]));
            } else {
                lines.push(Line::from(Span::styled(
                    tr4(
                        app.locale,
                        "【自由对战 · 永远免生涯锁 · 全 166 卡自由切磋】",
                        "【自由對戰 · 永遠免生涯鎖 · 全 166 卡自由切磋】",
                        "[Free Battle · Always Exempt from Career Locks · All 166 Cards]",
                        "【フリーバトル · キャリア制限なし · 全166枚使用可能】",
                    ),
                    Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
                )));
                lines.push(Line::from(Span::styled(
                    tr4(
                        app.locale,
                        "无视生涯收集锁！任选 8 套官方预设与 8 个自建槽位迎战 AI，或按 [V] 切换为【本地双人热座 2P】。",
                        "無視生涯收集鎖！任選 8 套官方預設與 8 個自建槽位迎戰 AI，或按 [V] 切換為【本地雙人熱座 2P】。",
                        "Career lock never applies! Play any preset/custom deck vs AI, or press [V] for [Local Hotseat 2P].",
                        "収集制限なし！全デッキでAI対戦、または [V] で【ローカル2P対戦】に切替可能。",
                    ),
                    Style::default().fg(th.text),
                )));
                if let Some(p2) = app.catalog.presets().get(app.menu_p2_preset) {
                    lines.push(Line::from(vec![
                        Span::styled(
                            tr(app.locale, "对手卡组特色：", "Opponent archetype: "),
                            Style::default().fg(th.text_dim),
                        ),
                        Span::styled(
                            preset_summary(&p2.id, app.locale),
                            Style::default().fg(th.text_dim),
                        ),
                    ]));
                }
                if app.has_any_qbi_engine() {
                    lines.push(Line::from(vec![
                        Span::styled(
                            tr4(
                                app.locale,
                                "QBI 外部陪练：",
                                "QBI 外部陪練：",
                                "QBI Bot Mount: ",
                                "QBI 外部Bot：",
                            ),
                            Style::default().fg(th.text_dim),
                        ),
                        Span::styled(
                            app.p2_engine_label(),
                            Style::default()
                                .fg(if app.p2_engine_backend != P2EngineBackend::BuiltInAi {
                                    th.positive
                                } else {
                                    th.border_focus
                                })
                                .add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(
                            tr4(
                                app.locale,
                                "（仅传脱敏 BotView · 异常自动回退内置 AI）",
                                "（僅傳脫敏 BotView · 異常自動回退內建 AI）",
                                " (BotView-only · auto-fallback to built-in AI)",
                                "（BotView のみ送信・異常時自動フォールバック）",
                            ),
                            Style::default().fg(th.text_dim),
                        ),
                    ]));
                }
            }
        }
        MenuItem::DeckCodex => {
            let valid_n = (0..CUSTOM_DECK_SLOTS)
                .filter(|&s| app.deck_is_valid(ActiveDeckRef::Custom(s)))
                .count();
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "【牌组工坊 & 166 卡完全图鉴】",
                    "[Deck Workshop & 166-Card Codex]",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                match app.locale {
                    Locale::ZhCn => format!(
                        "管理 8 个可命名自建牌组槽位（当前合法 {valid_n}/8），实时检索全部 166 卡、等级曲线与母牌↔衍生关联。"
                    ),
                    Locale::ZhTw => format!(
                        "管理 8 個可命名自建牌組槽位（目前合法 {valid_n}/8），即時檢索全部 166 卡、等級曲線與母牌↔衍生關聯。"
                    ),
                    Locale::En => format!(
                        "Manage 8 named custom deck slots ({valid_n}/8 legal), search all 166 cards, inspect curves & parent<->token links."
                    ),
                    Locale::Ja => format!(
                        "名前付き自作デッキ8枠（完成 {valid_n}/8）を管理し、全166枚検索・ランク分布・生成カード連携を確認。"
                    ),
                },
                Style::default().fg(th.text),
            )));
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "支持 [1-8] 切槽位、[N] 改名、[P] 一键复制官方预设模板，以及 QBC1- 分享码导入导出。",
                    "Supports [1-8] slots, [N] rename, [P] copy official preset, and QBC1- share codes.",
                ),
                Style::default().fg(th.text_muted),
            )));
        }
        MenuItem::ReplayHistory => {
            let hist_n = app.storage.data.recent_replays.len();
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "【历史回放档案 & AI 教练复盘】",
                    "[Replay History & AI Coach Review]",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                match app.locale {
                    Locale::ZhCn => format!(
                        "自动记录最近 20 局完整对局（当前已存 {hist_n}/20 局），支持逐帧回放与 AI Coach 关键失误扫描。"
                    ),
                    Locale::ZhTw => format!(
                        "自動記錄最近 20 局完整對局（目前己存 {hist_n}/20 局），支援逐幀回放與 AI Coach 關鍵失誤掃描。"
                    ),
                    Locale::En => format!(
                        "Automatically archives your last 20 matches ({hist_n}/20 saved) with step-by-step replay & AI Coach."
                    ),
                    Locale::Ja => format!(
                        "直近20戦を自動保存（現在 {hist_n}/20 件）。1手ごとの再生とAIコーチ解析に対応。"
                    ),
                },
                Style::default().fg(th.text),
            )));
            if let Some(latest) = app.storage.data.recent_replays.first() {
                let title = match app.locale {
                    Locale::ZhCn | Locale::ZhTw => &latest.title_zh,
                    Locale::En | Locale::Ja => &latest.title_en,
                };
                lines.push(Line::from(Span::styled(
                    format!(
                        "最近一局：{title} ({}:{})",
                        latest.p1_score, latest.p2_score
                    ),
                    Style::default().fg(th.p1),
                )));
            }
        }
        MenuItem::PixelGallery => {
            let px_n = app.sprites.last_summary().total_px_count;
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "【166 卡原创像素立绘鉴赏台】",
                    "[166-Card Original Pixel Art Gallery]",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                match app.locale {
                    Locale::ZhCn => format!(
                        "近距离鉴赏全部 {px_n} 张原创 32×32 / 16×16 Halfblock 像素立绘，支持 4×2 网格与 [Ctrl+R] 磁盘热重载。"
                    ),
                    Locale::ZhTw => format!(
                        "近距離鑑賞全部 {px_n} 張原創 32×32 / 16×16 Halfblock 像素立繪，支援 4×2 網格與 [Ctrl+R] 磁碟熱重載。"
                    ),
                    Locale::En => format!(
                        "Inspect all {px_n} original 32x32 / 16x16 Halfblock portraits with 4x2 grid & [Ctrl+R] hot-reload."
                    ),
                    Locale::Ja => format!(
                        "オリジナル32×32/16×16ドット絵全{px_n}枚を鑑賞（4×2一覧＆[Ctrl+R]再読込対応）。"
                    ),
                },
                Style::default().fg(th.text),
            )));
        }
        MenuItem::Honor => {
            let rank = app.blood_rank();
            let col = app.career_collection();
            let trny = &app.career_progress.tournament;
            let gs_cat = GoldSaucerCatalog::embedded();
            let gs_ch_done = gs_cat
                .challenges()
                .iter()
                .filter(|c| {
                    app.career_progress
                        .gold_saucer
                        .get(&c.id)
                        .is_some_and(|r| r.wins > 0)
                })
                .count();
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "【荣誉战绩室 · 猎血者 12 段位与全模式勋章墙】",
                    "[Honor & Stats Hall · 12 Blood Ranks & All-Mode Medals]",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                match app.locale {
                    Locale::ZhCn => format!(
                        "当前段位：Lv.{}/{} {}（积分 {} pt）· 生涯图鉴 {}/{} 唯一编号（{}/{} 总张数）。",
                        rank.rank,
                        rank.max_rank,
                        rank.title(app.locale),
                        rank.points,
                        col.unlocked_unique,
                        col.total_unique,
                        col.unlocked_copies,
                        col.total_copies
                    ),
                    Locale::ZhTw => format!(
                        "目前段位：Lv.{}/{} {}（積分 {} pt）· 生涯圖鑑 {}/{} 唯一編號（{}/{} 總張數）。",
                        rank.rank,
                        rank.max_rank,
                        rank.title(app.locale),
                        rank.points,
                        col.unlocked_unique,
                        col.total_unique,
                        col.unlocked_copies,
                        col.total_copies
                    ),
                    Locale::En => format!(
                        "Rank: Lv.{}/{} {} ({} pts) · Collection {}/{} unique ({}/{} copies).",
                        rank.rank,
                        rank.max_rank,
                        rank.title(app.locale),
                        rank.points,
                        col.unlocked_unique,
                        col.total_unique,
                        col.unlocked_copies,
                        col.total_copies
                    ),
                    Locale::Ja => format!(
                        "現在ランク：Lv.{}/{} {}（{} pt）· 収集 {}/{} 種（計 {}/{} 枚）。",
                        rank.rank,
                        rank.max_rank,
                        rank.title(app.locale),
                        rank.points,
                        col.unlocked_unique,
                        col.total_unique,
                        col.unlocked_copies,
                        col.total_copies
                    ),
                },
                Style::default().fg(th.text),
            )));
            lines.push(Line::from(Span::styled(
                match app.locale {
                    Locale::ZhCn => format!(
                        "巡回 {tour_done}/{tour_total} · 神罗号夺冠 {} 次 · 金碟挑战 {gs_ch_done}/6 · 嘉年华 {puz_done}/{puz_total} · 内含双步确认生涯安全重置。",
                        trny.championships
                    ),
                    Locale::ZhTw => format!(
                        "巡迴 {tour_done}/{tour_total} · 神羅號奪冠 {} 次 · 金碟挑戰 {gs_ch_done}/6 · 嘉年華 {puz_done}/{puz_total} · 內含雙步確認生涯安全重置。",
                        trny.championships
                    ),
                    Locale::En => format!(
                        "Tour {tour_done}/{tour_total} · Shinra-8 {} titles · GS {gs_ch_done}/6 · Carnival {puz_done}/{puz_total} · Includes safe Career Reset.",
                        trny.championships
                    ),
                    Locale::Ja => format!(
                        "ツアー {tour_done}/{tour_total} · 神羅丸優勝 {} 回 · 金碟 {gs_ch_done}/6 · パズル {puz_done}/{puz_total} · 安全リセット対応。",
                        trny.championships
                    ),
                },
                Style::default().fg(th.p1),
            )));
        }
        MenuItem::Controls => {
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "【多协议手柄、键位自定义与演出节奏】",
                    "[Gamepad, Key Rebinding & Animation Speed]",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            let pad_line = match &app.gamepad_connected_name {
                Some(name) => format!(
                    "{}: {name} ({})",
                    tr(app.locale, "已连接手柄", "Connected Gamepad"),
                    app.gamepad_detected_style.label(app.locale)
                ),
                None => tr(
                    app.locale,
                    "手柄待机中（支持 Xbox / PlayStation / Switch Pro 即插即用）",
                    "Gamepad standby (Xbox / PlayStation / Switch Pro plug-and-play)",
                )
                .to_string(),
            };
            lines.push(Line::from(Span::styled(
                pad_line,
                Style::default().fg(th.text),
            )));
            lines.push(Line::from(Span::styled(
                format!(
                    "{}: {}  │  {}: {}  │  [L]{} [M]{} [B]{} [T]{}",
                    tr(app.locale, "动画速度", "Anim Speed"),
                    app.controls.anim_speed.label(app.locale),
                    tr(app.locale, "确认取消互换", "Swap A/B"),
                    if app.controls.swap_confirm_cancel {
                        "ON"
                    } else {
                        "OFF"
                    },
                    app.locale.code(),
                    app.graphics.label(),
                    app.backdrop.label(),
                    app.theme.code(),
                ),
                Style::default().fg(th.accent),
            )));
        }
        MenuItem::DailyChallenge => {
            let today = today_yyyymmdd();
            lines.push(Line::from(Span::styled(
                tr4(
                    app.locale,
                    "【每日统一种子挑战 · 离线全球同题】",
                    "【每日統一種子挑戰 · 離線全球同題】",
                    "[Daily Unified-Seed Challenge · Offline]",
                    "【デイリー共通シード挑戦 · オフライン】",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            if let Ok(spec) = generate_daily_challenge(today) {
                lines.push(Line::from(Span::styled(
                    format!(
                        "{} · {} (Seed #{:08X}) vs {}",
                        spec.formatted_date(),
                        spec.title(app.locale),
                        spec.seed,
                        spec.opponent_name(app.locale)
                    ),
                    Style::default().fg(th.text),
                )));
                lines.push(Line::from(Span::styled(
                    spec.summary(app.locale).to_string(),
                    Style::default().fg(th.text_muted),
                )));
            }
            if let Some(rec) = app.storage.daily_record(today) {
                let (m, _) = daily_medal_badge(rec.best_medal, app.locale, &th);
                lines.push(Line::from(Span::styled(
                    format!(
                        "{}: [{m}] {}-{} ({}W/{}A)",
                        tr4(app.locale, "今日成绩", "今日成績", "Today", "本日記録"),
                        rec.best_player_score,
                        rec.best_opponent_score,
                        rec.wins,
                        rec.attempts
                    ),
                    Style::default().fg(th.positive),
                )));
            }
        }
        MenuItem::MakoDraft => {
            lines.push(Line::from(Span::styled(
                tr4(
                    app.locale,
                    "【魔晄轮抽竞技场 · 15轮三选一 · 5胜制霸/2败淘汰】",
                    "【魔晄輪抽競技場 · 15輪三選一 · 5勝制霸/2敗淘汰】",
                    "[Mako Draft Arena · 15 Picks · 5W/2L Gauntlet]",
                    "【魔晄ドラフト · 15巡3択 · 5勝制覇/2敗終了】",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                tr4(
                    app.locale,
                    "每轮从 3 张曲线平衡候选卡中选 1 张，现场构筑 15 张合法牌组挑战阶梯对手，自动断点续玩。",
                    "每輪從 3 張曲線平衡候選卡中選 1 張，現場構築 15 張合法牌組挑戰階梯對手，自動斷點續玩。",
                    "Pick 1 of 3 curve-balanced cards for 15 rounds, build a legal deck, and battle escalating rivals with auto-save.",
                    "3枚から1枚を選ぶ15巡ドラフトで15枚デッキを構築し、連戦に挑みます（オートセーブ対応）。",
                ),
                Style::default().fg(th.text),
            )));
            if let Some(snap) = app.draft_session.as_ref().map(|s| s.snapshot()) {
                let state_str = match snap.status {
                    DraftStatus::Drafting => format!("Drafting {}/15", snap.pick_round),
                    DraftStatus::InRun => format!("In Run {}W-{}L", snap.wins, snap.losses),
                    DraftStatus::Cleared => format!("Cleared 5W-{}L", snap.losses),
                    DraftStatus::Eliminated => format!("Ended {}W-2L", snap.wins),
                };
                lines.push(Line::from(Span::styled(
                    format!("Seed #{:08X} · {state_str}", snap.seed),
                    Style::default().fg(th.accent),
                )));
            }
        }
        MenuItem::PuzzleWorkshop => {
            lines.push(Line::from(Span::styled(
                tr4(
                    app.locale,
                    "【可视化残局工坊 · 3×5 棋盘编排 · DFS 求解 · QBP1 分享】",
                    "【視覺化殘局工坊 · 3×5 棋盤編排 · DFS 求解 · QBP1 分享】",
                    "[Puzzle Workshop · 3x5 Board Editor · DFS Solver · QBP1-]",
                    "【パズル工房 · 3×5盤面編集 · DFS解析 · QBP1共有】",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                tr4(
                    app.locale,
                    "自由摆放棋子、卡牌、地形加成与双方固定手牌，实时验算可解性、一键试玩并导入/导出 QBP1- 分享码，亦可克隆 22 关官方残局二次创作。",
                    "自由擺放棋子、卡牌、地形加成與雙方固定手牌，即時驗算可解性、一鍵試玩並匯入/匯出 QBP1- 分享碼，亦可複製 22 關官方殘局二次創作。",
                    "Edit pawns, cards, tile bonuses & fixed hands, run the DFS solver, test-play without altering drafts, clone official stages, and share QBP1- codes.",
                    "陣地・カード・地形補正・両手札を編集し、DFS解析・非破壊試遊・公式22問の複製・QBP1コード入出力を行えます。",
                ),
                Style::default().fg(th.text),
            )));
            lines.push(Line::from(Span::styled(
                format!(
                    "{}: 「{}」 ({}/8)",
                    tr4(
                        app.locale,
                        "当前草稿",
                        "目前草稿",
                        "Active Draft",
                        "現在の下書き"
                    ),
                    truncate_ellipsis(&app.workshop.draft.title, 20),
                    app.storage.data.workshop_drafts.len()
                ),
                Style::default().fg(th.accent),
            )));
        }
        MenuItem::KalmTutorial => {
            let tut_done = app.storage.tutorial_completed_count();
            lines.push(Line::from(Span::styled(
                match app.locale {
                    Locale::ZhCn => {
                        format!("【卡姆新手教学 · 5步官方互动微课 ({tut_done}/{TUTORIAL_LESSON_COUNT})】")
                    }
                    Locale::ZhTw => {
                        format!("【卡姆新手教學 · 5步官方互動微課 ({tut_done}/{TUTORIAL_LESSON_COUNT})】")
                    }
                    Locale::En => {
                        format!("[Kalm Tutorial · 5 Interactive Official Lessons ({tut_done}/{TUTORIAL_LESSON_COUNT})]")
                    }
                    Locale::Ja => {
                        format!("【カーム入門 · 公式5ステップ実践ガイド ({tut_done}/{TUTORIAL_LESSON_COUNT})】")
                    }
                },
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                tr4(
                    app.locale,
                    "在卡姆旅馆门口与宁宁一起手把手体验女王之血 5 大核心规则，零压力步进引导，毕业直达卡姆首战！",
                    "在卡姆旅館門口與寧寧一起手把手體驗女王之血 5 大核心規則，零壓力步進引導，畢業直達卡姆首戰！",
                    "Learn all 5 core Queen's Blood rules step-by-step outside the Kalm Inn with Nene, then jump straight into your Kalm debut match!",
                    "カーム宿屋前でネネと一緒にクイーンズ・ブラッドの5大基本ルールを実践習得。卒業後はそのままカーム初戦へ！",
                ),
                Style::default().fg(th.text),
            )));
            for (i, lesson) in tutorial_lessons().iter().enumerate() {
                let cleared = app.storage.is_tutorial_lesson_completed(i);
                let mark = if cleared { "[★]" } else { "[ ]" };
                let color = if cleared { th.positive } else { th.text_muted };
                lines.push(Line::from(Span::styled(
                    format!(
                        "{mark} {}. {} — {}",
                        i + 1,
                        lesson.title(app.locale),
                        lesson.overview(app.locale)
                    ),
                    Style::default().fg(color),
                )));
            }
        }
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), rows[0]);

    // Bottom action row inside Mode Briefing
    if item == MenuItem::FreeBattle {
        let sub = if show_qbi_row {
            Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(1),
                    Constraint::Length(1),
                    Constraint::Min(if compact { 1 } else { 3 }),
                ])
                .split(rows[1])
        } else {
            Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(1),
                    Constraint::Min(if compact { 1 } else { 3 }),
                ])
                .split(rows[1])
        };
        let btn_area = if show_qbi_row { sub[2] } else { sub[1] };

        let seg_w = sub[0].width / 4;
        let r_vs = Rect::new(sub[0].x, sub[0].y, seg_w, 1);
        let r_first = Rect::new(sub[0].x + seg_w, sub[0].y, seg_w, 1);
        let r_mid = Rect::new(sub[0].x + seg_w * 2, sub[0].y, seg_w, 1);
        let r_p2 = Rect::new(
            sub[0].x + seg_w * 3,
            sub[0].y,
            sub[0].width.saturating_sub(seg_w * 3),
            1,
        );
        app.hit_map.menu_btn_vs_mode = Some(r_vs);
        app.hit_map.menu_btn_first = Some(r_first);
        app.hit_map.menu_btn_ai_diff = if app.menu_hotseat_2p {
            None
        } else {
            Some(r_mid)
        };
        app.hit_map.menu_btn_ai_deck = Some(r_p2);

        let vs_txt = if app.menu_hotseat_2p {
            tr4(app.locale, "双人2P", "雙人2P", "2P PvP", "2P対戦")
        } else {
            tr4(app.locale, "vs AI", "vs AI", "vs AI", "vs AI")
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("[V]", Style::default().fg(th.text_dim)),
                Span::styled(
                    truncate_width(vs_txt, r_vs.width.saturating_sub(3) as usize),
                    Style::default()
                        .fg(if app.menu_hotseat_2p {
                            th.accent
                        } else {
                            th.border_focus
                        })
                        .add_modifier(Modifier::BOLD),
                ),
            ])),
            r_vs,
        );
        let first_txt =
            if app.menu_hotseat_2p && app.menu_first_player == crate::app::FirstPlayerChoice::Ai {
                tr4(app.locale, "P2 先手", "P2 先手", "P2 First", "P2 先攻")
            } else {
                app.menu_first_player.label(app.locale)
            };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("[F]", Style::default().fg(th.text_dim)),
                Span::styled(
                    truncate_width(first_txt, r_first.width.saturating_sub(3) as usize),
                    Style::default()
                        .fg(th.border_focus)
                        .add_modifier(Modifier::BOLD),
                ),
            ])),
            r_first,
        );
        if app.menu_hotseat_2p {
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    truncate_width(
                        tr4(
                            app.locale,
                            "[X]选P2牌",
                            "[X]選P2牌",
                            "[X]P2 Deck",
                            "[X]P2選択",
                        ),
                        r_mid.width as usize,
                    ),
                    Style::default().fg(th.p2).add_modifier(Modifier::BOLD),
                ))),
                r_mid,
            );
            let p2_lbl = app.p2_deck_label();
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled("P2:", Style::default().fg(th.text_dim)),
                    Span::styled(
                        truncate_width(&p2_lbl, r_p2.width.saturating_sub(3) as usize),
                        Style::default().fg(th.p2).add_modifier(Modifier::BOLD),
                    ),
                ])),
                r_p2,
            );
        } else {
            let diff_color = match app.ai_difficulty {
                qbt_ai::BotDifficulty::Easy => th.p1,
                qbt_ai::BotDifficulty::Normal => th.accent,
                qbt_ai::BotDifficulty::Hard => th.p2,
            };
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled("[A]", Style::default().fg(th.text_dim)),
                    Span::styled(
                        truncate_width(
                            difficulty_label(app.ai_difficulty, app.locale),
                            r_mid.width.saturating_sub(3) as usize,
                        ),
                        Style::default().fg(diff_color).add_modifier(Modifier::BOLD),
                    ),
                ])),
                r_mid,
            );
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled("[←/→]", Style::default().fg(th.text_dim)),
                    Span::styled(
                        truncate_width(
                            app.current_p2_preset_name(),
                            r_p2.width.saturating_sub(5) as usize,
                        ),
                        Style::default().fg(th.p2).add_modifier(Modifier::BOLD),
                    ),
                ])),
                r_p2,
            );
        }

        if show_qbi_row {
            let r_qbi = sub[1];
            app.hit_map.menu_btn_p2_engine = Some(r_qbi);
            let active_qbi = app.p2_engine_backend != P2EngineBackend::BuiltInAi;
            let prefix = tr4(
                app.locale,
                "[I] P2引擎: ",
                "[I] P2引擎: ",
                "[I] P2 Engine: ",
                "[I] P2エンジン: ",
            );
            let lbl = app.p2_engine_label();
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled(prefix, Style::default().fg(th.text_dim)),
                    Span::styled(
                        truncate_width(
                            &lbl,
                            r_qbi.width.saturating_sub(prefix.width() as u16) as usize,
                        ),
                        Style::default()
                            .fg(if active_qbi {
                                th.positive
                            } else {
                                th.border_focus
                            })
                            .add_modifier(Modifier::BOLD),
                    ),
                ])),
                r_qbi,
            );
        }

        let btn_h = btn_area.height.min(3);
        let r_start = Rect::new(btn_area.x, btn_area.y, btn_area.width.min(40), btn_h);
        app.hit_map.menu_btn_start = Some(r_start);

        let start_lbl = if app.menu_hotseat_2p {
            tr4(
                app.locale,
                "开始本地双人 2P",
                "開始本地雙人 2P",
                "Start Hotseat 2P",
                "ローカル 2P 開始",
            )
        } else if app.p2_engine_backend != P2EngineBackend::BuiltInAi {
            tr4(
                app.locale,
                "开始 QBI 外部引擎对战",
                "開始 QBI 外部引擎對戰",
                "Start vs QBI Bot",
                "外部 QBI Bot と対戦",
            )
        } else {
            tr4(
                app.locale,
                "开始自由对战",
                "開始自由對戰",
                "Start Free Battle",
                "フリー対戦開始",
            )
        };
        let g = app.glyphs();
        let spec = crate::widgets::button_bar::ButtonSpec::new(start_lbl, th.accent);
        crate::widgets::button_bar::render_button_in_rect(
            frame,
            r_start,
            &spec,
            app.hub_focus_bar && app.hub_btn_cursor == 0,
            &th,
            &g,
        );
    } else {
        let btn_h = rows[1].height.min(3);
        let r_start = Rect::new(rows[1].x, rows[1].y, rows[1].width.min(38), btn_h);
        app.hit_map.menu_btn_start = Some(r_start);
        let start_lbl = match item {
            MenuItem::WorldTour => tr4(
                app.locale,
                "进入世界巡回",
                "進入世界巡迴",
                "Enter World Tour",
                "ワールドツアーへ",
            ),
            MenuItem::Tournament => tr4(
                app.locale,
                "进入第八神罗号锦标赛",
                "進入第八神羅號錦標賽",
                "Enter Shinra-8 Tourney",
                "第八神羅号大会へ",
            ),
            MenuItem::GoldSaucer => tr4(
                app.locale,
                "进入金碟游乐场",
                "進入金碟遊樂場",
                "Enter Gold Saucer",
                "ゴールドソーサーへ",
            ),
            MenuItem::CardCarnival => tr4(
                app.locale,
                "进入卡牌嘉年华",
                "進入卡牌嘉年華",
                "Enter Card Carnival",
                "カードカーニバルへ",
            ),
            MenuItem::DeckCodex => tr4(
                app.locale,
                "打开牌组工坊与图鉴",
                "開啟牌組工坊與圖鑑",
                "Open Deck Workshop",
                "デッキ工房へ",
            ),
            MenuItem::ReplayHistory => tr4(
                app.locale,
                "查看历史回放档案",
                "檢視歷史回放檔案",
                "Open Replay Archive",
                "リプレイ一覧へ",
            ),
            MenuItem::PixelGallery => tr4(
                app.locale,
                "进入像素立绘鉴赏台",
                "進入像素立繪鑑賞台",
                "Open Pixel Gallery",
                "ドット絵ギャラリーへ",
            ),
            MenuItem::Honor => tr4(
                app.locale,
                "进入荣誉战绩室",
                "進入榮譽戰績室",
                "Open Honor & Stats",
                "戦績・ランク室へ",
            ),
            MenuItem::Controls => tr4(
                app.locale,
                "打开系统设置中心",
                "開啟系統設定中心",
                "Open System Settings",
                "システム設定へ",
            ),
            MenuItem::DailyChallenge => tr4(
                app.locale,
                "进入每日统一种子挑战",
                "進入每日統一種子挑戰",
                "Open Daily Challenge",
                "デイリー挑戦へ",
            ),
            MenuItem::MakoDraft => tr4(
                app.locale,
                "进入魔晄轮抽竞技场",
                "進入魔晄輪抽競技場",
                "Open Mako Draft Arena",
                "魔晄ドラフトへ",
            ),
            MenuItem::PuzzleWorkshop => tr4(
                app.locale,
                "进入可视化残局工坊",
                "進入視覺化殘局工坊",
                "Open Puzzle Workshop",
                "パズル工房を開く",
            ),
            MenuItem::KalmTutorial => {
                if app.storage.is_tutorial_all_completed() {
                    tr4(
                        app.locale,
                        "重温卡姆新手教学",
                        "重溫卡姆新手教學",
                        "Replay Kalm Tutorial",
                        "カーム入門を復習",
                    )
                } else {
                    tr4(
                        app.locale,
                        "开始卡姆新手教学",
                        "開始卡姆新手教學",
                        "Start Kalm Tutorial",
                        "カーム入門を開始",
                    )
                }
            }
            MenuItem::FreeBattle => tr4(
                app.locale,
                "开始自由对战",
                "開始自由對戰",
                "Start Battle",
                "対戦開始",
            ),
        };
        let g = app.glyphs();
        let spec = crate::widgets::button_bar::ButtonSpec::new(start_lbl, accent);
        crate::widgets::button_bar::render_button_in_rect(
            frame,
            r_start,
            &spec,
            app.hub_focus_bar && app.hub_btn_cursor == 0,
            &th,
            &g,
        );
    }
}

fn render_active_deck_card(frame: &mut Frame, app: &mut App, area: Rect, compact: bool) {
    let cards = app.active_deck_cards();
    let struct_valid = app.active_deck_is_valid();
    let career_check = app.career_deck_validation(&cards);
    let free_battle_exempt = app.current_menu_item() == MenuItem::FreeBattle;
    let usable = struct_valid && (!app.career_mode || free_battle_exempt || career_check.ok);
    let label = app.active_deck_label();
    let curve = analyze_deck_curve_with_catalog(&cards, app.catalog);

    let th = app.theme.palette();
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(if usable { th.border } else { th.negative }))
        .title(tr(
            app.locale,
            " 当前出战牌组（全模式共享） [D 切换 · E 编辑 · Z 新手牌组] ",
            " Active Battle Deck (All Modes) [D Pick · E Edit · Z Starter] ",
        ));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    if inner.height < 3 || inner.width < 22 {
        return;
    }

    let hero_id = cards
        .iter()
        .copied()
        .rev()
        .find(|&id| {
            app.sprites.has_px(id)
                && app
                    .card_def(id)
                    .is_some_and(|c| c.rarity == Rarity::Legendary)
        })
        .or_else(|| {
            cards
                .iter()
                .copied()
                .rev()
                .find(|&id| app.sprites.has_px(id))
        })
        .or_else(|| cards.last().copied());

    let show_hero = !compact && inner.width >= 52 && inner.height >= 7 && hero_id.is_some();
    let right_area = if show_hero {
        let split = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(14), Constraint::Min(30)])
            .split(inner);
        if let Some(id) = hero_id
            && let Some(def) = app.card_def(id)
        {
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
        }
        split[1]
    } else {
        inner
    };

    let btn_h: u16 = if right_area.height >= 6 { 3 } else { 1 };
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(2), Constraint::Length(btn_h)])
        .split(right_area);

    let valid_badge = if !struct_valid {
        Span::styled(
            format!(
                " [{}/{DECK_SIZE} {}]",
                cards.len(),
                tr4(app.locale, "未满!", "未滿!", "WIP!", "未完成!")
            ),
            Style::default()
                .fg(th.negative)
                .add_modifier(Modifier::BOLD),
        )
    } else if app.career_mode && free_battle_exempt && !career_check.ok {
        Span::styled(
            format!(
                " [{}/{DECK_SIZE} {}]",
                cards.len(),
                tr4(
                    app.locale,
                    "自由对战免锁",
                    "自由對戰免鎖",
                    "FREE MATCH OK",
                    "フリー対戦可"
                )
            ),
            Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
        )
    } else if app.career_mode && !career_check.ok {
        Span::styled(
            match app.locale {
                Locale::ZhCn => format!(" [生涯缺{}卡·Tab切自由]", career_check.locked_cards.len()),
                Locale::ZhTw => format!(" [生涯缺{}卡·Tab切自由]", career_check.locked_cards.len()),
                Locale::En => format!(" [Locked {} · Tab Free]", career_check.locked_cards.len()),
                Locale::Ja => format!(" [未所持{} · Tab切替]", career_check.locked_cards.len()),
            },
            Style::default()
                .fg(th.negative)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            format!(
                " [{}/{DECK_SIZE} {}]",
                cards.len(),
                if app.career_mode {
                    tr4(
                        app.locale,
                        "生涯可用",
                        "生涯可用",
                        "CAREER OK",
                        "キャリア可",
                    )
                } else {
                    tr4(app.locale, "全卡可用", "全卡可用", "FREE OK", "フリー可")
                }
            ),
            Style::default()
                .fg(th.positive)
                .add_modifier(Modifier::BOLD),
        )
    };

    let mut deck_lines = vec![
        Line::from(vec![
            Span::styled("▶ ", Style::default().fg(th.border_focus)),
            Span::styled(
                truncate_ellipsis(&label, v[0].width.saturating_sub(16) as usize),
                Style::default()
                    .fg(th.border_focus)
                    .add_modifier(Modifier::BOLD),
            ),
            valid_badge,
        ]),
        Line::from(vec![
            Span::styled(
                tr(app.locale, "曲线 ", "Curve "),
                Style::default().fg(th.text_dim),
            ),
            Span::styled(
                format!("R1:{} ", curve.ranks.rank1),
                Style::default().fg(th.positive),
            ),
            Span::styled(
                format!("R2:{} ", curve.ranks.rank2),
                Style::default().fg(th.accent),
            ),
            Span::styled(
                format!("R3:{} ", curve.ranks.rank3),
                Style::default().fg(th.p2),
            ),
            Span::styled(
                format!("⇄:{} ", curve.ranks.replace),
                Style::default()
                    .fg(th.replace_badge)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("│ {} {:.1}", tr(app.locale, "均力", "Avg"), curve.avg_power),
                Style::default().fg(th.p1),
            ),
        ]),
    ];

    if v[0].height >= 3 {
        let note = match app.active_deck {
            ActiveDeckRef::Preset(idx) => app
                .catalog
                .presets()
                .get(idx)
                .map(|p| preset_summary(&p.id, app.locale).to_string())
                .unwrap_or_default(),
            ActiveDeckRef::Custom(slot) => match app.locale {
                Locale::ZhCn => format!(
                    "自建槽位 #{} · 自由对战永远免生涯锁；巡回/锦标赛/金碟依当前卡池判定",
                    slot + 1
                ),
                Locale::ZhTw => format!(
                    "自建槽位 #{} · 自由對戰永遠免生涯鎖；巡迴/錦標賽/金碟依目前卡池判定",
                    slot + 1
                ),
                Locale::En => format!(
                    "Custom Slot #{} · Always unlocked in Free Battle; Tour/Trny/GS follow active pool",
                    slot + 1
                ),
                Locale::Ja => format!(
                    "自作枠 #{} · フリー対戦は常時使用可／ツアー等は現在のプール設定に従います",
                    slot + 1
                ),
            },
        };
        deck_lines.push(Line::from(Span::styled(
            truncate_ellipsis(&note, v[0].width as usize),
            Style::default().fg(th.text_muted),
        )));
    }
    frame.render_widget(Paragraph::new(deck_lines), v[0]);

    // Focusable bottom ButtonBar inside Active Deck Card:
    // [D] Switch Deck (hub_btn_cursor == 1) | [E] Edit Deck (2) | [Esc] Title (3)
    // (or [Z] Starter Deck when Career locked)
    let show_starter_btn = app.career_mode && !usable && v[1].width >= 36;
    if show_starter_btn {
        let btns = [
            crate::widgets::button_bar::ButtonSpec::new(
                tr4(
                    app.locale,
                    "[D] 换牌组",
                    "[D] 換牌組",
                    "[D] Deck",
                    "[D] デッキ",
                ),
                th.accent_alt,
            ),
            crate::widgets::button_bar::ButtonSpec::new(
                tr4(app.locale, "[E] 工坊", "[E] 工坊", "[E] Edit", "[E] 編集"),
                th.accent,
            ),
            crate::widgets::button_bar::ButtonSpec::new(
                tr4(
                    app.locale,
                    "[Z] 新手牌组",
                    "[Z] 新手牌組",
                    "[Z] Starter",
                    "[Z] 初期",
                ),
                th.positive,
            ),
        ];
        let focused_idx = if app.hub_focus_bar && (1..=3).contains(&app.hub_btn_cursor) {
            Some(app.hub_btn_cursor - 1)
        } else {
            None
        };
        let g = app.glyphs();
        let rects = crate::widgets::button_bar::render_button_bar(
            frame,
            Rect::new(v[1].x, v[1].y, v[1].width, btn_h),
            &btns,
            focused_idx.unwrap_or(0),
            focused_idx.is_some(),
            crate::widgets::button_bar::ButtonOrientation::Horizontal,
            1,
            &th,
            &g,
        );
        app.hit_map.menu_btn_deck_pick = rects.first().copied();
        app.hit_map.menu_btn_deck_edit = rects.get(1).copied();
        app.hit_map.menu_btn_career_starter = rects.get(2).copied();
    } else {
        let pick_lbl = if v[1].width >= 48 {
            tr4(
                app.locale,
                "[D] 换牌组",
                "[D] 換牌組",
                "[D] Deck",
                "[D] デッキ",
            )
        } else {
            tr4(app.locale, "[D] 牌组", "[D] 牌組", "[D] Deck", "[D] 枠")
        };
        let edit_lbl = tr4(app.locale, "[E] 编辑", "[E] 編輯", "[E] Edit", "[E] 編集");
        let back_lbl = tr4(
            app.locale,
            "[Esc] 标题",
            "[Esc] 標題",
            "[Esc] Title",
            "[Esc] タイトル",
        );
        let btns = [
            crate::widgets::button_bar::ButtonSpec::new(pick_lbl, th.accent_alt),
            crate::widgets::button_bar::ButtonSpec::new(edit_lbl, th.accent),
            crate::widgets::button_bar::ButtonSpec::new(back_lbl, th.text),
        ];
        let focused_idx = if app.hub_focus_bar && (1..=3).contains(&app.hub_btn_cursor) {
            Some(app.hub_btn_cursor - 1)
        } else {
            None
        };
        let g = app.glyphs();
        let rects = crate::widgets::button_bar::render_button_bar(
            frame,
            Rect::new(v[1].x, v[1].y, v[1].width, btn_h),
            &btns,
            focused_idx.unwrap_or(0),
            focused_idx.is_some(),
            crate::widgets::button_bar::ButtonOrientation::Horizontal,
            1,
            &th,
            &g,
        );
        app.hit_map.menu_btn_deck_pick = rects.first().copied();
        app.hit_map.menu_btn_deck_edit = rects.get(1).copied();
        app.hit_map.menu_btn_back_title = rects.get(2).copied();
    }
}

/// Shared Active Battle Deck Picker Modal (rendered above Menu and World Tour).
/// Lists all 8 Named Custom Slots + all 8 Official Presets with live curve preview.
pub fn render_deck_picker_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    app.hit_map.deck_picker_rows.clear();
    let entries = app.deck_picker_entries();
    if entries.is_empty() {
        return;
    }

    let w = area.width.saturating_sub(4).clamp(48, 84);
    let h = area.height.saturating_sub(4).clamp(14, 21);
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    let modal = Rect::new(x, y, w, h);

    frame.render_widget(Clear, modal);
    let th = app.theme.palette();
    let g = app.glyphs();
    let picker_title = if app.deck_picker_for_p2 {
        tr4(
            app.locale,
            " 选择 P2 出战牌组（免生涯锁）· 8自建 + 8预设 ",
            " 選擇 P2 出戰牌組（免生涯鎖）· 8自建 + 8預設 ",
            " Pick P2 Deck (Career-Exempt) · 8 Custom + 8 Presets ",
            " P2 デッキ選択（制限なし）· 自作8枠 + 公式8組 ",
        )
    } else {
        tr4(
            app.locale,
            " 选择出战牌组 · 8自建槽位 + 8官方预设 ",
            " 選擇出戰牌組 · 8自建槽位 + 8官方預設 ",
            " Pick Battle Deck · 8 Custom + 8 Presets ",
            " 出戦デッキ選択 · 自作8枠 + 公式8組 ",
        )
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(if app.deck_picker_for_p2 {
            th.p2
        } else {
            th.border_focus
        }))
        .title(picker_title);
    let inner = block.inner(modal);
    frame.render_widget(block, modal);
    if inner.height < 4 || inner.width < 24 {
        return;
    }

    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(6), Constraint::Length(3)])
        .split(inner);

    let cursor = app.deck_picker_cursor.min(entries.len() - 1);
    let two_cols = v[0].width >= 60 && v[0].height >= (CUSTOM_DECK_SLOTS as u16 + 1);

    if two_cols {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(v[0]);

        // Left column: 8 Custom Slots
        frame.buffer_mut().set_string(
            cols[0].x,
            cols[0].y,
            truncate_width(
                tr(
                    app.locale,
                    " ── 自建牌组槽位 (1-8) ──",
                    " -- Custom Slots (1-8) --",
                ),
                cols[0].width as usize,
            ),
            Style::default()
                .fg(th.border_focus)
                .add_modifier(Modifier::BOLD),
        );
        for slot in 0..CUSTOM_DECK_SLOTS {
            let row_y = cols[0].y + 1 + slot as u16;
            if row_y >= cols[0].y + cols[0].height {
                break;
            }
            let rect = Rect::new(cols[0].x, row_y, cols[0].width.saturating_sub(1), 1);
            let deck_ref = ActiveDeckRef::Custom(slot);
            app.hit_map.deck_picker_rows.push((deck_ref, rect));
            render_deck_picker_row(frame, app, rect, deck_ref, cursor == slot);
        }

        // Right column: 8 Official Presets
        frame.buffer_mut().set_string(
            cols[1].x,
            cols[1].y,
            truncate_width(
                tr(
                    app.locale,
                    " ── 官方预设牌组 (1-8) ──",
                    " -- Official Presets (1-8) --",
                ),
                cols[1].width as usize,
            ),
            Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
        );
        let preset_len = app.catalog.presets().len();
        for p_idx in 0..preset_len {
            let row_y = cols[1].y + 1 + p_idx as u16;
            if row_y >= cols[1].y + cols[1].height {
                break;
            }
            let rect = Rect::new(cols[1].x, row_y, cols[1].width, 1);
            let deck_ref = ActiveDeckRef::Preset(p_idx);
            app.hit_map.deck_picker_rows.push((deck_ref, rect));
            render_deck_picker_row(
                frame,
                app,
                rect,
                deck_ref,
                cursor == CUSTOM_DECK_SLOTS + p_idx,
            );
        }
    } else {
        let visible = v[0].height as usize;
        let scroll = if cursor >= visible {
            cursor + 1 - visible
        } else {
            0
        };
        for (slot_y, (idx, &deck_ref)) in entries
            .iter()
            .enumerate()
            .skip(scroll)
            .take(visible)
            .enumerate()
        {
            let rect = Rect::new(v[0].x, v[0].y + slot_y as u16, v[0].width, 1);
            app.hit_map.deck_picker_rows.push((deck_ref, rect));
            render_deck_picker_row(frame, app, rect, deck_ref, idx == cursor);
        }
    }

    // Bottom live preview bar for highlighted deck
    let selected_ref = entries[cursor];
    let cards = app.deck_cards_for(selected_ref);
    let curve = analyze_deck_curve_with_catalog(&cards, app.catalog);
    let valid = app.deck_is_valid(selected_ref);
    let footer_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(th.border_subtle));
    let f_in = footer_block.inner(v[1]);
    frame.render_widget(footer_block, v[1]);
    if f_in.height > 0 && f_in.width > 0 {
        let line1 = Line::from(vec![
            Span::styled(
                format!(" {} ", app.deck_label_for(selected_ref, app.locale)),
                Style::default()
                    .fg(th.border_focus)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(
                    "({}/{DECK_SIZE}) │ R1:{} R2:{} R3:{} ⇄:{} │ {} {:.1}",
                    cards.len(),
                    curve.ranks.rank1,
                    curve.ranks.rank2,
                    curve.ranks.rank3,
                    curve.ranks.replace,
                    tr(app.locale, "均力", "Avg"),
                    curve.avg_power
                ),
                Style::default().fg(if valid { th.positive } else { th.negative }),
            ),
        ]);
        frame.render_widget(
            Paragraph::new(line1),
            Rect::new(f_in.x, f_in.y, f_in.width, 1),
        );
        if f_in.height >= 2 {
            let dp_hint = if g.is_gamepad() {
                match app.locale {
                    Locale::ZhCn => format!(
                        "{}移动  {}设为出战  {}关闭",
                        g.dir_all(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        "{}移動  {}設為出戰  {}關閉",
                        g.dir_all(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        "{}Move  {}Equip  {}Close",
                        g.dir_all(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        "{}移動  {}装備  {}閉じる",
                        g.dir_all(),
                        g.confirm(),
                        g.cancel()
                    ),
                }
            } else {
                match app.locale {
                    Locale::ZhCn => format!(
                        "{}移动  {}设为出战  [E]去工坊编辑  {}关闭",
                        g.dir_all(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        "{}移動  {}設為出戰  [E]去工坊編輯  {}關閉",
                        g.dir_all(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        "{}Move  {}Equip  [E]Edit in Workshop  {}Close",
                        g.dir_all(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        "{}移動  {}装備  [E]工房で編集  {}閉じる",
                        g.dir_all(),
                        g.confirm(),
                        g.cancel()
                    ),
                }
            };
            draw_centered_text(
                frame.buffer_mut(),
                f_in,
                f_in.y + 1,
                &dp_hint,
                Style::default().fg(th.text_dim),
            );
        }
    }
}

fn render_deck_picker_row(
    frame: &mut Frame,
    app: &App,
    rect: Rect,
    deck_ref: ActiveDeckRef,
    is_cursor: bool,
) {
    let th = app.theme.palette();
    let cards = app.deck_cards_for(deck_ref);
    let valid = app.deck_is_valid(deck_ref);
    let free_battle_exempt = app.deck_picker_for_p2
        || (app.screen == crate::app::ScreenMode::Menu
            && app.current_menu_item() == MenuItem::FreeBattle);
    let usable = if free_battle_exempt {
        valid
    } else {
        app.is_deck_usable_in_current_mode(deck_ref)
    };
    let equipped = if app.deck_picker_for_p2 {
        app.p2_deck == deck_ref
    } else {
        app.active_deck == deck_ref
    };
    let cur = if is_cursor { "▶" } else { " " };
    let star = if equipped {
        "★"
    } else if usable {
        "●"
    } else if valid {
        "×"
    } else {
        "·"
    };
    let count_tag = if valid && app.career_mode && !usable {
        tr4(app.locale, " 生涯缺卡", " 生涯缺卡", " LCK", " 未所持").to_string()
    } else {
        format!(" {}/{DECK_SIZE}", cards.len())
    };
    let name = match deck_ref {
        ActiveDeckRef::Custom(slot) => {
            let n = app
                .custom_decks
                .get(slot)
                .map(|d| d.name.as_str())
                .unwrap_or("自建牌组");
            format!("#{}: {n}", slot + 1)
        }
        ActiveDeckRef::Preset(idx) => {
            if let Some(p) = app.catalog.presets().get(idx) {
                match app.locale {
                    Locale::ZhCn | Locale::ZhTw => format!("#{}: {}", idx + 1, p.name),
                    Locale::En | Locale::Ja => format!("#{}: {}", idx + 1, p.id),
                }
            } else {
                format!("#{}", idx + 1)
            }
        }
    };
    let text = format!("{cur}{star} {name}{count_tag}");
    let style = if is_cursor {
        Style::default()
            .fg(th.select_fg)
            .bg(th.select_bg)
            .add_modifier(Modifier::BOLD)
    } else if equipped {
        Style::default()
            .fg(th.p1)
            .bg(th.panel_bg)
            .add_modifier(Modifier::BOLD)
    } else if valid {
        Style::default().fg(th.text).bg(th.panel_bg)
    } else {
        Style::default().fg(th.text_dim).bg(th.panel_bg)
    };
    frame.render_widget(
        Paragraph::new(truncate_ellipsis(&text, rect.width as usize)).style(style),
        rect,
    );
}

fn render_replay_history_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    let th = app.theme.palette();
    let w = area.width.saturating_sub(6).min(76).max(46.min(area.width));
    let h = area
        .height
        .saturating_sub(4)
        .min(20)
        .max(10.min(area.height));
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    let modal = Rect::new(x, y, w, h);

    frame.render_widget(Clear, modal);
    let g = app.glyphs();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(th.border_focus))
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .title(format!(
            " {} ({}/20) ",
            tr4(
                app.locale,
                "历史回放档案",
                "歷史回放檔案",
                "Replay History",
                "リプレイ履歴"
            ),
            app.storage.data.recent_replays.len()
        ));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);
    if inner.height < 2 || inner.width < 16 {
        return;
    }

    let replays = &app.storage.data.recent_replays;
    if replays.is_empty() {
        let close_hint = match app.locale {
            Locale::ZhCn => format!("按 {} 返回模式大厅", g.cancel()),
            Locale::ZhTw => format!("按 {} 返回模式大廳", g.cancel()),
            Locale::En => format!("Press {} to close", g.cancel()),
            Locale::Ja => format!("{} で戻る", g.cancel()),
        };
        let msg = vec![
            Line::from(""),
            Line::from(Span::styled(
                tr4(
                    app.locale,
                    "尚无本地存档回放：完成任意一局对战后将自动记录在此（最多保留最近 20 局）。",
                    "尚無本地存檔回放：完成任意一局對戰後將自動記錄在此（最多保留最近 20 局）。",
                    "No saved replays yet. Finish any match to archive it here (up to 20 matches).",
                    "保存済みのリプレイはありません。対戦終了後に自動で最大20件まで保存されます。",
                ),
                Style::default().fg(th.text_muted),
            )),
            Line::from(""),
            Line::from(Span::styled(close_hint, Style::default().fg(th.text_dim))),
        ];
        frame.render_widget(Paragraph::new(msg).wrap(Wrap { trim: true }), inner);
        return;
    }

    let visible = inner.height.saturating_sub(1) as usize;
    let cursor = app.menu_history_cursor.min(replays.len().saturating_sub(1));
    let scroll = if cursor >= visible {
        cursor + 1 - visible
    } else {
        0
    };

    for (slot, (idx, entry)) in replays
        .iter()
        .enumerate()
        .skip(scroll)
        .take(visible)
        .enumerate()
    {
        let row_y = inner.y + slot as u16;
        let row_rect = Rect::new(inner.x, row_y, inner.width, 1);
        app.hit_map.menu_history_rows.push((idx, row_rect));

        let selected = idx == cursor;
        let marker = if selected { "▶" } else { " " };
        let res_tag = match entry.winner {
            Some(Player::P1) => tr(app.locale, "胜", "W"),
            Some(Player::P2) => tr(app.locale, "负", "L"),
            None => tr(app.locale, "平", "D"),
        };
        let title = match app.locale {
            Locale::ZhCn | Locale::ZhTw => entry.title_zh.as_str(),
            Locale::En | Locale::Ja => entry.title_en.as_str(),
        };
        let text = format!(
            "{marker} #{:02} [{res_tag}] {}:{} │ {title} ({}步)",
            idx + 1,
            entry.p1_score,
            entry.p2_score,
            entry.step_count
        );
        let style = if selected {
            Style::default()
                .fg(th.select_fg)
                .bg(th.select_bg)
                .add_modifier(Modifier::BOLD)
        } else {
            match entry.winner {
                Some(Player::P1) => Style::default().fg(th.positive).bg(th.panel_bg),
                Some(Player::P2) => Style::default().fg(th.p2).bg(th.panel_bg),
                None => Style::default().fg(th.text_muted).bg(th.panel_bg),
            }
        };
        frame.render_widget(
            Paragraph::new(truncate_ellipsis(&text, row_rect.width as usize)).style(style),
            row_rect,
        );
    }

    let foot_y = inner.y + inner.height - 1;
    let hist_hint = match app.locale {
        Locale::ZhCn => format!(
            "{}选择  {}打开回放时间轴  {}关闭",
            g.dir_ud(),
            g.confirm(),
            g.cancel()
        ),
        Locale::ZhTw => format!(
            "{}選擇  {}開啟回放時間軸  {}關閉",
            g.dir_ud(),
            g.confirm(),
            g.cancel()
        ),
        Locale::En => format!(
            "{}Select  {}Open Replay  {}Close",
            g.dir_ud(),
            g.confirm(),
            g.cancel()
        ),
        Locale::Ja => format!(
            "{}選択  {}リプレイ再生  {}閉じる",
            g.dir_ud(),
            g.confirm(),
            g.cancel()
        ),
    };
    draw_centered_text(
        frame.buffer_mut(),
        inner,
        foot_y,
        &hist_hint,
        Style::default().fg(th.text_dim),
    );
}
