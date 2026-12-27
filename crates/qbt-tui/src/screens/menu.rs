// SPDX-License-Identifier: GPL-3.0-only
//! FF7 Rebirth Mode Lobby Main Menu + Unified Active Battle Deck Picker Modal:
//! - Left pane: 7-mode Lobby Navigation (World Tour, Card Carnival, Free Battle,
//!   Deck Workshop & 166 Codex, Replay History & AI Coach, Pixel Gallery, Controls)
//! - Right top pane: Dynamic mode briefing, progress summary, and Free Battle settings
//! - Right bottom pane: Global Active Battle Deck Card (8 Custom Slots + 8 Official Presets)
//!   with `[D]` Deck Picker Modal and `[E]` Edit in Workshop.

use crate::app::{App, HubCategory, MenuItem, P2EngineBackend, difficulty_label};
use crate::renderer::halfblock::{BackdropMode, SpriteSize, render_sprite_on_bg};
use crate::screens::daily::{daily_medal_badge, today_yyyymmdd};
use crate::screens::tour::{tour_entry, tour_region_label, tour_total_entries};
use crate::screens::tutorial::tutorial_lessons;
use crate::storage::{ActiveDeckRef, CUSTOM_DECK_SLOTS};
use crate::theme::ThemePalette;
use crate::ui::render_status_bar;
use crate::widgets::{
    button_bar::{ButtonOrientation, ButtonSpec, render_button_bar},
    cost_short, draw_centered_text, tr, tr4, truncate_ellipsis, truncate_width,
};
use qbt_core::{
    CardId, DECK_SIZE, DraftPhase, DraftStatus, GoldSaucerCatalog, Locale, Player, PuzzleCatalog,
    Rarity, SHADOWBLOOD_QUEEN_CARD_ID, TUTORIAL_LESSON_COUNT, TournamentStatus,
    analyze_deck_curve_with_catalog, format_daily_date, generate_daily_challenge,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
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
    let bar_h: u16 = if compact { 1 } else { 3 };

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(top_h),
            Constraint::Min(12),
            Constraint::Length(bar_h),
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

    let left_w: u16 = ((area.width as u32) * 41 / 100).clamp(30, 46) as u16;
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
    render_hub_bottom_bar(frame, app, root[2]);

    if app.menu_history_open {
        render_replay_history_modal(frame, app, area);
    }
    render_status_bar(frame, app, root[3]);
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
    let wide_chip = area.width >= 106;
    let mode_chip = if app.career_mode {
        if wide_chip {
            tr4(
                app.locale,
                " ★ 生涯卡池 ↔ 自由 ",
                " ★ 生涯卡池 ↔ 自由 ",
                " ★ CAREER POOL ↔ FREE ",
                " ★ キャリア ↔ フリー ",
            )
        } else {
            tr4(
                app.locale,
                " ★生涯(锁) ",
                " ★生涯(鎖) ",
                " ★CAREER ",
                " ★キャリア ",
            )
        }
    } else if wide_chip {
        tr4(
            app.locale,
            " 自由全卡 ↔ 生涯 ",
            " 自由全卡 ↔ 生涯 ",
            " FREE POOL ↔ CAREER ",
            " フリー全開 ↔ 生涯 ",
        )
    } else {
        tr4(
            app.locale,
            " 自由全卡 ",
            " 自由全卡 ",
            " FREE(All) ",
            " フリー全 ",
        )
    };
    let th = app.theme.palette();
    let mode_style = if app.hovered_hub_mode_pill {
        Style::default()
            .fg(th.panel_bg)
            .bg(th.border_focus)
            .add_modifier(Modifier::BOLD)
    } else if app.career_mode {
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
    let rank_txt = if area.width >= 122 && !rank.is_max_rank {
        match app.locale {
            Locale::ZhCn => format!(
                "Lv.{} {} (下段+{})",
                rank.rank,
                rank.title(app.locale),
                rank.wins_to_next_rank
            ),
            Locale::ZhTw => format!(
                "Lv.{} {} (下段+{})",
                rank.rank,
                rank.title(app.locale),
                rank.wins_to_next_rank
            ),
            Locale::En => format!(
                "Lv.{} {} (+{} next)",
                rank.rank,
                rank.title(app.locale),
                rank.wins_to_next_rank
            ),
            Locale::Ja => format!(
                "Lv.{} {} (次+{})",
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
        format!(" │ 巡回 {tour_done}/{tour_total} · 残局 {puz_done}/{puz_total}")
    } else {
        String::new()
    };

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

    let pill_w = mode_chip.width() as u16;
    let left_w = inner.width.saturating_sub(pill_w + 1);
    let left_line = Line::from(vec![
        Span::styled(
            " QBT ",
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled("│ ", Style::default().fg(th.border_subtle)),
        Span::styled(
            rank_txt,
            Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ ", Style::default().fg(th.border_subtle)),
        Span::styled(col_txt, Style::default().fg(th.border_focus)),
        Span::styled(" │ ", Style::default().fg(th.border_subtle)),
        Span::styled(app.locale.code(), Style::default().fg(th.text_dim)),
        Span::styled(tail, Style::default().fg(th.text_dim)),
    ]);
    frame.render_widget(
        Paragraph::new(left_line).style(Style::default().bg(th.panel_bg)),
        Rect::new(inner.x, inner.y, left_w, 1),
    );
    if pill_w > 0 && pill_w < inner.width {
        let pill_x = inner.x + inner.width - pill_w;
        let pill_rect = Rect::new(pill_x, inner.y, pill_w, 1);
        app.hit_map.menu_btn_career_toggle = Some(pill_rect);
        frame
            .buffer_mut()
            .set_string(pill_x, inner.y, mode_chip, mode_style);
    }

    // Row 1: 3 clean clickable Play Hub Category Tabs with inverted active & gold hover highlight
    if inner.height >= 2 {
        let tab_y = inner.y + 1;
        let mut tx = inner.x + 1;
        let max_x = inner.x + inner.width;
        for (idx, cat) in HubCategory::ALL.iter().copied().enumerate() {
            let active = cat == app.hub_category;
            let hovered = app.hovered_hub_tab == Some(cat) && !active;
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
            } else if hovered {
                Style::default()
                    .fg(th.border_focus)
                    .bg(th.card_matte)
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

fn hub_progress_bar(done: usize, total: usize, width: usize) -> String {
    let w = width.clamp(6, 18);
    let filled = (done.min(total) * w).checked_div(total).unwrap_or(0);
    format!("{}{}", "█".repeat(filled), "░".repeat(w - filled))
}

fn hub_showcase_card_id(app: &App, item: MenuItem) -> CardId {
    match item {
        MenuItem::KalmTutorial => 1, // Security Officer
        MenuItem::WorldTour => {
            let total = tour_total_entries();
            (0..total)
                .filter_map(tour_entry)
                .find(|c| !app.storage.is_challenger_defeated(c.npc_id()))
                .and_then(|c| {
                    if c.is_boss() {
                        Some(SHADOWBLOOD_QUEEN_CARD_ID)
                    } else {
                        c.tactic_cards()
                            .first()
                            .copied()
                            .or_else(|| c.reward_card_id())
                    }
                })
                .unwrap_or(SHADOWBLOOD_QUEEN_CARD_ID)
        }
        MenuItem::Tournament => 86, // Cloud
        MenuItem::GoldSaucer => GoldSaucerCatalog::embedded()
            .challenges()
            .iter()
            .find(|c| {
                app.career_progress
                    .gold_saucer
                    .get(&c.id)
                    .is_none_or(|r| r.wins == 0)
            })
            .map(|c| c.reward_card_id)
            .unwrap_or(88),
        MenuItem::CardCarnival => 12, // Cactuar
        MenuItem::FreeBattle | MenuItem::DeckCodex => {
            let cards = app.active_deck_cards();
            cards
                .iter()
                .copied()
                .filter_map(|id| app.card_def(id))
                .max_by_key(|d| (usize::from(d.rarity == Rarity::Legendary), d.power, d.id))
                .map(|d| d.id)
                .unwrap_or(86)
        }
        MenuItem::DailyChallenge => generate_daily_challenge(today_yyyymmdd())
            .ok()
            .and_then(|s| s.shared_deck.first().copied())
            .unwrap_or(143),
        MenuItem::Expedition => app
            .storage
            .data
            .active_expedition
            .as_ref()
            .map_or(145, |s| super::expedition::ace(app, &s.deck)),
        MenuItem::MakoDraft => app
            .draft_session
            .as_ref()
            .and_then(|s| s.drafted_deck().last().copied())
            .unwrap_or(143),
        MenuItem::PuzzleWorkshop => app
            .workshop
            .draft
            .board
            .iter()
            .flatten()
            .find_map(|c| c.card_id)
            .or_else(|| app.workshop.draft.hand(Player::P1).first().copied())
            .unwrap_or(96),
        MenuItem::ReplayHistory => 87, // Aerith
        MenuItem::PixelGallery => 143, // Sephiroth
        MenuItem::Honor => SHADOWBLOOD_QUEEN_CARD_ID,
        MenuItem::Controls => 12,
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
    let g = app.glyphs();
    let cat_title = format!(
        " {} ({}) ",
        app.hub_category.label(app.locale),
        app.hub_category.items().len()
    );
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

    if inner.width < 12 || inner.height == 0 {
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

    let list_x = inner.x + 1;
    let list_w = inner.width.saturating_sub(2).max(8);

    for (idx, &item) in items.iter().enumerate() {
        let y = inner.y + (idx as u16) * stride;
        if y >= inner.y + inner.height {
            break;
        }
        let item_h = stride.min(inner.y + inner.height - y);
        let item_rect = Rect::new(inner.x, y, inner.width, item_h);
        app.hit_map.menu_items.push((item, item_rect));

        let selected = !app.hub_focus_bar && idx == active_idx;
        let soft_selected = app.hub_focus_bar && idx == active_idx;
        let hovered = !selected && app.hovered_hub_item == Some(idx);

        // (title, right_badge, clean_subtitle, badge_color)
        let (title, badge, sub, badge_color) = match item {
            MenuItem::KalmTutorial => {
                let done = app.storage.tutorial_completed_count();
                let b = if done >= TUTORIAL_LESSON_COUNT {
                    format!("{done}/{TUTORIAL_LESSON_COUNT} ★")
                } else {
                    format!("{done}/{TUTORIAL_LESSON_COUNT}")
                };
                (
                    tr4(
                        app.locale,
                        "卡姆新手教学",
                        "卡姆新手教學",
                        "Kalm Tutorial",
                        "カーム公式入門",
                    )
                    .to_string(),
                    b,
                    tr4(
                        app.locale,
                        "5 步官方微课 · 手把手掌握规则",
                        "5 步官方微課 · 手把手掌握規則",
                        "5-lesson interactive guide",
                        "全5課インタラクティブ入門",
                    )
                    .to_string(),
                    if done >= TUTORIAL_LESSON_COUNT {
                        th.positive
                    } else {
                        th.p1
                    },
                )
            }
            MenuItem::WorldTour => (
                tr4(
                    app.locale,
                    "世界巡回 · 盖亚巡礼",
                    "世界巡迴 · 蓋亞巡禮",
                    "World Tour · Gaia Map",
                    "ワールドツアー",
                )
                .to_string(),
                if tour_done >= tour_total {
                    format!("{tour_done}/{tour_total} ★")
                } else {
                    format!("{tour_done}/{tour_total}")
                },
                tr4(
                    app.locale,
                    "盖亚世界地图 · 9 区域与黑红女王",
                    "蓋亞世界地圖 · 9 區域與黑紅女王",
                    "Gaia World Map · 9 regions & Boss",
                    "ガイア世界地図 · 全9エリア＆女王",
                )
                .to_string(),
                if tour_done >= tour_total {
                    th.positive
                } else {
                    th.p2
                },
            ),
            MenuItem::Tournament => (
                tr4(
                    app.locale,
                    "第八神罗丸锦标赛",
                    "第八神羅丸錦標賽",
                    "Shinra-8 Tournament",
                    "第八神羅丸大会",
                )
                .to_string(),
                if has_active_tour {
                    tr4(app.locale, "续打", "續打", "RESUME", "再開").to_string()
                } else {
                    format!("★{}", app.career_progress.tournament.championships)
                },
                tr4(
                    app.locale,
                    "5+1 轮游轮淘汰赛与红十三表演赛",
                    "5+1 輪遊輪淘汰賽與紅十三表演賽",
                    "5+1 cruise bracket & Red XIII EX",
                    "5+1回戦クルーズ大会＆EX戦",
                )
                .to_string(),
                if has_active_tour {
                    th.positive
                } else {
                    th.border_focus
                },
            ),
            MenuItem::GoldSaucer => (
                tr4(
                    app.locale,
                    "金碟游乐场",
                    "金碟遊樂場",
                    "Gold Saucer",
                    "ゴールドソーサー",
                )
                .to_string(),
                if has_active_surv {
                    tr4(app.locale, "续打", "續打", "RESUME", "再開").to_string()
                } else {
                    format!("{gs_ch_done}/6·{gs_surv_done}/3")
                },
                tr4(
                    app.locale,
                    "6 大特殊挑战 & 3 大多轮生存战",
                    "6 大特殊挑戰 & 3 大多輪生存戰",
                    "6 challenges & 3 survival runs",
                    "特別挑戦6種＆サバイバル3種",
                )
                .to_string(),
                if has_active_surv {
                    th.positive
                } else {
                    th.replace_badge
                },
            ),
            MenuItem::CardCarnival => (
                tr4(
                    app.locale,
                    "卡牌嘉年华",
                    "卡牌嘉年華",
                    "Card Carnival",
                    "カードカーニバル",
                )
                .to_string(),
                if puz_done >= puz_total {
                    format!("{puz_done}/{puz_total} ★")
                } else {
                    format!("{puz_done}/{puz_total}")
                },
                tr4(
                    app.locale,
                    "太阳海岸 22 关战术残局解谜",
                    "太陽海岸 22 關戰術殘局解謎",
                    "22 Costa del Sol tactical puzzles",
                    "コスタの詰将棋パズル全22問",
                )
                .to_string(),
                th.positive,
            ),
            MenuItem::FreeBattle => (
                if app.menu_hotseat_2p {
                    tr4(
                        app.locale,
                        "自由对战 · 双人热座",
                        "自由對戰 · 雙人熱座",
                        "Free Battle (2P)",
                        "フリー対戦 (2P)",
                    )
                    .to_string()
                } else {
                    tr4(
                        app.locale,
                        "自由对战 · 练牌切磋",
                        "自由對戰 · 練牌切磋",
                        "Free Battle",
                        "フリーバトル",
                    )
                    .to_string()
                },
                if app.menu_hotseat_2p {
                    "2P".to_string()
                } else if app.p2_engine_backend != P2EngineBackend::BuiltInAi {
                    "QBI".to_string()
                } else {
                    match app.ai_difficulty {
                        qbt_ai::BotDifficulty::Easy => "EASY".to_string(),
                        qbt_ai::BotDifficulty::Normal => "NORM".to_string(),
                        qbt_ai::BotDifficulty::Hard => "HARD".to_string(),
                    }
                },
                if app.menu_hotseat_2p {
                    format!("2P vs {}", app.p2_deck_label())
                } else {
                    format!(
                        "vs {} · {}",
                        app.current_p2_preset_name(),
                        tr4(app.locale, "全卡免锁", "全卡免鎖", "All Unlocked", "全解放")
                    )
                },
                th.accent,
            ),
            MenuItem::DailyChallenge => {
                let today = today_yyyymmdd();
                let rec = app.storage.daily_record(today);
                let cleared = rec.is_some_and(|r| r.cleared);
                let b = if let Some(r) = rec {
                    let (m, _) = daily_medal_badge(r.best_medal, app.locale, &th);
                    if cleared {
                        format!("{m} ★")
                    } else {
                        m.to_string()
                    }
                } else {
                    "NEW".to_string()
                };
                (
                    tr4(
                        app.locale,
                        "每日统一种子挑战",
                        "每日統一種子挑戰",
                        "Daily Challenge",
                        "デイリー挑戦",
                    )
                    .to_string(),
                    b,
                    format_daily_date(today),
                    if cleared { th.positive } else { th.p1 },
                )
            }
            MenuItem::Expedition => {
                let l = app.locale;
                (
                    tr4(
                        l,
                        "魔晄远征 · Roguelike 爬塔",
                        "魔晄遠征 · Roguelike 爬塔",
                        "Mako Expedition · Roguelike",
                        "魔晄遠征 · ローグライク",
                    )
                    .into(),
                    super::expedition::badge(app),
                    format!(
                        "{}{}",
                        if app.glyphs().is_gamepad() {
                            ""
                        } else {
                            "F3 · "
                        },
                        super::expedition::record(app)
                    ),
                    th.accent,
                )
            }
            MenuItem::MakoDraft => {
                let snap = app.draft_session.as_ref().map(|s| s.snapshot());
                let (b, sub) = match snap {
                    Some(s) if s.phase == DraftPhase::Drafting => (
                        format!("{}/{}", s.pick_round, s.total_picks),
                        tr4(
                            app.locale,
                            "15 轮三选一构筑进行中",
                            "15 輪三選一構築進行中",
                            "Drafting in progress",
                            "ドラフト選牌進行中",
                        )
                        .to_string(),
                    ),
                    Some(s) if s.phase == DraftPhase::Battling => (
                        format!("{}W-{}L", s.wins, s.losses),
                        tr4(
                            app.locale,
                            "魔晄擂台连战可续打",
                            "魔晄擂台連戰可續打",
                            "Gauntlet run resumable",
                            "連戦データ再開可能",
                        )
                        .to_string(),
                    ),
                    _ => (
                        format!("★{}", app.storage.data.draft_stats.runs_cleared),
                        tr4(
                            app.locale,
                            "15 轮三选一 · 5 胜制霸竞技场",
                            "15 輪三選一 · 5 勝制霸競技場",
                            "15 picks · 5W/2L arena",
                            "15巡3択 · 5勝制覇アリーナ",
                        )
                        .to_string(),
                    ),
                };
                (
                    tr4(
                        app.locale,
                        "魔晄轮抽竞技场",
                        "魔晄輪抽競技場",
                        "Mako Draft Arena",
                        "魔晄ドラフト",
                    )
                    .to_string(),
                    b,
                    sub,
                    th.positive,
                )
            }
            MenuItem::PuzzleWorkshop => {
                let saved_n = app.storage.data.workshop_drafts.len();
                (
                    tr4(
                        app.locale,
                        "可视化残局工坊",
                        "視覺化殘局工坊",
                        "Puzzle Workshop",
                        "パズル工房",
                    )
                    .to_string(),
                    format!("{saved_n}/8"),
                    tr4(
                        app.locale,
                        "3×5 棋盘编排 · DFS 验算 · QBP1",
                        "3×5 棋盤編排 · DFS 驗算 · QBP1",
                        "3x5 editor · DFS solver · QBP1",
                        "盤面編集 · DFS解析 · QBP1共有",
                    )
                    .to_string(),
                    th.border_focus,
                )
            }
            MenuItem::ReplayHistory => (
                tr4(
                    app.locale,
                    "对局回放与 AI 教练",
                    "對局回放與 AI 教練",
                    "Replays & AI Coach",
                    "リプレイ＆AIコーチ",
                )
                .to_string(),
                format!("{hist_n}/20"),
                tr4(
                    app.locale,
                    "逐帧时间轴与失误复盘",
                    "逐幀時間軸與失誤複盤",
                    "Step timeline & AI coach review",
                    "1手再生＆AIコーチ解析",
                )
                .to_string(),
                th.accent_alt,
            ),
            MenuItem::DeckCodex => (
                tr4(
                    app.locale,
                    "牌组工坊与图鉴",
                    "牌組工坊與圖鑑",
                    "Deck Workshop",
                    "デッキ工房",
                )
                .to_string(),
                format!("{valid_custom}/{CUSTOM_DECK_SLOTS}"),
                tr4(
                    app.locale,
                    "8 槽自建 · 166 卡完全检索",
                    "8 槽自建 · 166 卡完全檢索",
                    "8 custom slots · 166 cards",
                    "自作8枠 · 全166枚検索",
                )
                .to_string(),
                th.p1,
            ),
            MenuItem::PixelGallery => (
                tr4(
                    app.locale,
                    "像素立绘鉴赏台",
                    "像素立繪鑑賞台",
                    "Pixel Gallery",
                    "ギャラリー",
                )
                .to_string(),
                format!("{px_n}"),
                tr4(
                    app.locale,
                    "166 张原创 32×32 像素立绘",
                    "166 張原創 32×32 像素立繪",
                    "166 original HD pixel sprites",
                    "全166枚ドット絵鑑賞台",
                )
                .to_string(),
                th.replace_badge,
            ),
            MenuItem::Honor => (
                tr4(
                    app.locale,
                    "荣誉战绩室",
                    "榮譽戰績室",
                    "Honor & Stats",
                    "戦績・栄誉室",
                )
                .to_string(),
                format!("Lv.{}", app.blood_rank().rank),
                tr4(
                    app.locale,
                    "战血 12 段位与全模式勋章墙",
                    "戰血 12 段位與全模式勳章牆",
                    "12 ranks & all-mode medals",
                    "バウター12段位＆勲章",
                )
                .to_string(),
                th.border_focus,
            ),
            MenuItem::Controls => (
                tr4(
                    app.locale,
                    "系统设置中心",
                    "系統設定中心",
                    "System Settings",
                    "システム設定",
                )
                .to_string(),
                app.theme.code().to_string(),
                tr4(
                    app.locale,
                    "主题 · 语种 · 演出速度 · 手柄",
                    "主題 · 語種 · 演出速度 · 手把",
                    "Theme · Lang · Speed · Gamepad",
                    "テーマ・言語・速度・パッド",
                )
                .to_string(),
                th.accent,
            ),
        };

        let buf = frame.buffer_mut();
        let badge_w = badge.width();
        let show_badge = badge_w > 0 && (list_w as usize) > badge_w + 8;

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
            let title_str = format!("▶ {title}");
            let budget = (list_w as usize).saturating_sub(if show_badge { badge_w + 2 } else { 0 });
            buf.set_string(
                list_x,
                y,
                truncate_ellipsis(&title_str, budget),
                Style::default()
                    .fg(th.select_fg)
                    .bg(th.select_bg)
                    .add_modifier(Modifier::BOLD),
            );
            if show_badge {
                let bx = list_x + list_w - badge_w as u16;
                buf.set_string(
                    bx,
                    y,
                    &badge,
                    Style::default()
                        .fg(badge_color)
                        .bg(th.select_bg)
                        .add_modifier(Modifier::BOLD),
                );
            }
            if stride >= 2 && y + 1 < inner.y + inner.height {
                buf.set_string(
                    item_rect.x,
                    y + 1,
                    "│",
                    Style::default().fg(th.crimson).bg(th.panel_bg),
                );
                buf.set_string(
                    list_x + 2,
                    y + 1,
                    truncate_ellipsis(&sub, list_w.saturating_sub(2) as usize),
                    Style::default().fg(th.accent_alt).bg(th.panel_bg),
                );
            }
        } else {
            let row_bg = if hovered { th.card_matte } else { th.panel_bg };
            if hovered {
                for x in item_rect.x..(item_rect.x + item_rect.width) {
                    buf[(x, y)]
                        .set_symbol(" ")
                        .set_style(Style::default().bg(row_bg).fg(th.border_focus));
                }
            }
            let prefix = if soft_selected || hovered {
                "▸ "
            } else {
                "  "
            };
            let title_str = format!("{prefix}{title}");
            let budget = (list_w as usize).saturating_sub(if show_badge { badge_w + 2 } else { 0 });
            buf.set_string(
                list_x,
                y,
                truncate_ellipsis(&title_str, budget),
                Style::default()
                    .fg(if hovered {
                        th.border_focus
                    } else if soft_selected {
                        th.accent
                    } else {
                        th.text
                    })
                    .bg(row_bg)
                    .add_modifier(if hovered || soft_selected {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            );
            if show_badge {
                let bx = list_x + list_w - badge_w as u16;
                buf.set_string(bx, y, &badge, Style::default().fg(badge_color).bg(row_bg));
            }
            if stride >= 2 && y + 1 < inner.y + inner.height {
                buf.set_string(
                    list_x + 2,
                    y + 1,
                    truncate_ellipsis(&sub, list_w.saturating_sub(2) as usize),
                    Style::default().fg(th.text_dim).bg(th.panel_bg),
                );
            }
        }
    }

    let used_h = (items.len() as u16) * stride;
    if inner.height >= used_h + 2 {
        let foot_y = inner.y + inner.height - 1;
        let foot = match app.locale {
            Locale::ZhCn => format!(
                "{}切分类 · {}底栏 · {}回标题",
                g.prev_next_tab(),
                g.focus_bar_key(),
                g.cancel()
            ),
            Locale::ZhTw => format!(
                "{}切分類 · {}底欄 · {}回標題",
                g.prev_next_tab(),
                g.focus_bar_key(),
                g.cancel()
            ),
            Locale::En => format!(
                "{}Tab · {}Bar · {}Title",
                g.prev_next_tab(),
                g.focus_bar_key(),
                g.cancel()
            ),
            Locale::Ja => format!(
                "{}分類 · {}操作 · {}戻る",
                g.prev_next_tab(),
                g.focus_bar_key(),
                g.cancel()
            ),
        };
        draw_centered_text(
            frame.buffer_mut(),
            inner,
            foot_y,
            &foot,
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
    let deck_strip_h: u16 = if compact { 3 } else { 4 };
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(8), Constraint::Length(deck_strip_h)])
        .split(area);

    render_mode_briefing(
        frame, app, v[0], compact, tour_done, tour_total, puz_done, puz_total,
    );
    render_compact_deck_strip(frame, app, v[1], compact);
}

fn render_hub_showcase_card(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    card_id: CardId,
    accent: Color,
    th: &ThemePalette,
) {
    if area.width < 18 || area.height < 9 {
        return;
    }
    let Some(def) = app.card_def(card_id) else {
        return;
    };
    let spr = app.sprites.resolve(def);
    let cname = app.card_name(card_id);
    let badge = format!(" {} · PWR {} ", cost_short(def), def.power);

    let card_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .style(Style::default().bg(th.card_matte).fg(th.text))
        .border_style(Style::default().fg(accent))
        .title(Span::styled(
            format!(" #{card_id:03} "),
            Style::default()
                .fg(th.border_focus)
                .bg(th.card_matte)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = card_block.inner(area);
    frame.render_widget(card_block, area);
    if inner.width < 12 || inner.height < 6 {
        return;
    }

    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(5), Constraint::Length(2)])
        .split(inner);

    let size = if v[0].width >= 20 && v[0].height >= 10 {
        SpriteSize::Detail24
    } else {
        SpriteSize::Mini12
    };
    render_sprite_on_bg(
        frame.buffer_mut(),
        v[0],
        &spr,
        size,
        app.graphics,
        BackdropMode::SubtleFrame,
        Some(th.card_matte),
        &def.short_name,
    );

    draw_centered_text(
        frame.buffer_mut(),
        v[1],
        v[1].y,
        &truncate_ellipsis(&cname, v[1].width as usize),
        Style::default()
            .fg(th.border_focus)
            .bg(th.card_matte)
            .add_modifier(Modifier::BOLD),
    );
    if v[1].height >= 2 {
        draw_centered_text(
            frame.buffer_mut(),
            v[1],
            v[1].y + 1,
            &truncate_ellipsis(&badge, v[1].width as usize),
            Style::default().fg(th.text_muted).bg(th.card_matte),
        );
    }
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
                " 模式简报 · 第八神罗丸游轮锦标赛 ",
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
        MenuItem::Expedition => (super::expedition::title(app.locale), th.accent),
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
    let cfg_h: u16 = if item == MenuItem::FreeBattle {
        if show_qbi_row { 2 } else { 1 }
    } else {
        0
    };
    let v_parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(4), Constraint::Length(cfg_h)])
        .split(inner);

    // Split top briefing area horizontally: Left = Briefing & Progress | Right = Focus-Reactive HD Showcase Card
    let show_showcase = !compact && v_parts[0].width >= 48 && v_parts[0].height >= 9;
    let brief_area = if show_showcase {
        let showcase_w: u16 = if v_parts[0].width >= 72 { 26 } else { 22 };
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Min(24),
                Constraint::Length(1),
                Constraint::Length(showcase_w),
            ])
            .split(v_parts[0]);
        let card_id = hub_showcase_card_id(app, item);
        render_hub_showcase_card(frame, app, cols[2], card_id, accent, &th);
        cols[0]
    } else {
        v_parts[0]
    };

    let mut lines: Vec<Line<'static>> = Vec::new();
    match item {
        MenuItem::WorldTour => {
            let next_target = (0..tour_total)
                .filter_map(tour_entry)
                .find(|c| !app.storage.is_challenger_defeated(c.npc_id()));
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "【世界巡回 · 33 挑战者 + 黑红女王】",
                    "[World Tour · 33 Challengers + Boss]",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(vec![
                Span::styled(
                    format!("{} ", hub_progress_bar(tour_done, tour_total, 14)),
                    Style::default().fg(if tour_done >= tour_total {
                        th.positive
                    } else {
                        th.accent
                    }),
                ),
                Span::styled(
                    format!("{tour_done}/{tour_total}"),
                    Style::default()
                        .fg(th.border_focus)
                        .add_modifier(Modifier::BOLD),
                ),
            ]));
            lines.push(Line::from(Span::styled(
                match app.locale {
                    Locale::ZhCn => {
                        "在 4 投影真彩盖亚世界地图上自由探索 9 大区域与 4 大地标玩法，挑战 33 位牌手与终极 Boss 黑红女王。"
                    }
                    Locale::ZhTw => {
                        "在 4 投影真彩蓋亞世界地圖上自由探索 9 大區域與 4 大地標玩法，挑戰 33 位牌手與終極 Boss 黑紅女王。"
                    }
                    Locale::En => {
                        "Explore 9 regions and 4 landmark venues on the 4-projection Gaia World Map against 33 rivals and Shadowblood Queen."
                    }
                    Locale::Ja => {
                        "4投影ガイア世界地図で全9エリアと名所を巡り、33人の対戦相手と最終ボスに挑戦。"
                    }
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
                        "★ 已制霸全部 34 位巡回挑战者与黑红女王！",
                        "★ All 34 World Tour opponents defeated!",
                    ),
                    Style::default()
                        .fg(th.positive)
                        .add_modifier(Modifier::BOLD),
                )));
            }
        }
        MenuItem::Tournament => {
            let rec = &app.career_progress.tournament;
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "【第八神罗丸 · 5+1 轮淘汰锦标赛】",
                    "[Shinra-8 Cruise · 5+1 Elimination Tournament]",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(vec![
                Span::styled(
                    format!("{} ", hub_progress_bar(rec.best_run_wins, 5, 10)),
                    Style::default().fg(th.border_focus),
                ),
                Span::styled(
                    match app.locale {
                        Locale::ZhCn => format!(
                            "夺冠 {} 次 · 最佳 {}/5",
                            rec.championships, rec.best_run_wins
                        ),
                        Locale::ZhTw => format!(
                            "奪冠 {} 次 · 最佳 {}/5",
                            rec.championships, rec.best_run_wins
                        ),
                        Locale::En => format!(
                            "Titles {} · Best {}/5",
                            rec.championships, rec.best_run_wins
                        ),
                        Locale::Ja => format!(
                            "優勝 {} 回 · 最高 {}/5",
                            rec.championships, rec.best_run_wins
                        ),
                    },
                    Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
                ),
            ]));
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "连战 R1 → R2 爱丽丝 → R3 巴雷特 → R4 蒂法 → R5 决赛·雷吉娜，夺冠解锁第 6 轮红十三特别表演赛！",
                    "Defeat R1 -> Aerith -> Barret -> Tifa -> Regina to win the Championship and unlock Round 6 vs Red XIII!",
                ),
                Style::default().fg(th.text),
            )));
            if let Some(ref sess) = app.tournament_session {
                let s = sess.snapshot();
                lines.push(Line::from(Span::styled(
                    match app.locale {
                        Locale::ZhCn => format!(
                            "★ 可续打断点：第 {}/{} 轮 vs {}（剩 {} 次重赛）",
                            s.current_round,
                            s.main_rounds,
                            s.round_spec.opponent_name(app.locale),
                            s.retries_remaining
                        ),
                        Locale::ZhTw => format!(
                            "★ 可續打斷點：第 {}/{} 輪 vs {}（剩 {} 次重賽）",
                            s.current_round,
                            s.main_rounds,
                            s.round_spec.opponent_name(app.locale),
                            s.retries_remaining
                        ),
                        Locale::En => format!(
                            "★ Resumable: R{}/{} vs {} ({} retry left)",
                            s.current_round,
                            s.main_rounds,
                            s.round_spec.opponent_name(app.locale),
                            s.retries_remaining
                        ),
                        Locale::Ja => format!(
                            "★ 中断再開：第{}/{}回戦 vs {}（残リトライ{}）",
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
            }
        }
        MenuItem::GoldSaucer => {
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
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "【金碟游乐场 · 6 特殊挑战 & 3 生存战】",
                    "[Gold Saucer · 6 Special Challenges & 3 Survival]",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(vec![
                Span::styled(
                    format!("{} {gs_ch_done}/6  ", hub_progress_bar(gs_ch_done, 6, 8)),
                    Style::default().fg(th.replace_badge),
                ),
                Span::styled(
                    format!("{} {gs_surv_done}/3", hub_progress_bar(gs_surv_done, 3, 6)),
                    Style::default().fg(th.accent),
                ),
            ]));
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "征服高地 +2 地形、两翼阵型与支援手牌；并在 3~5 轮共享牌库生存战中争夺铜/银/金奖牌！",
                    "Conquer +2 terrain, flanking formations, and 3-5 round shared-deck Survival gauntlets for medals!",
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
                            "★ 生存战可续打：{} R{}/{} · 累计 {} 分",
                            sess.challenge().name(app.locale),
                            s.current_round,
                            s.total_rounds,
                            s.cumulative_player_score,
                        ),
                        Locale::ZhTw => format!(
                            "★ 生存戰可續打：{} R{}/{} · 累計 {} 分",
                            sess.challenge().name(app.locale),
                            s.current_round,
                            s.total_rounds,
                            s.cumulative_player_score,
                        ),
                        Locale::En => format!(
                            "★ Active Survival: {} R{}/{} · {} pts",
                            sess.challenge().name(app.locale),
                            s.current_round,
                            s.total_rounds,
                            s.cumulative_player_score,
                        ),
                        Locale::Ja => format!(
                            "★ サバイバル再開可：{} R{}/{} · {} 点",
                            sess.challenge().name(app.locale),
                            s.current_round,
                            s.total_rounds,
                            s.cumulative_player_score,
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
            lines.push(Line::from(vec![
                Span::styled(
                    format!("{} ", hub_progress_bar(puz_done, puz_total, 14)),
                    Style::default().fg(th.positive),
                ),
                Span::styled(
                    format!("{puz_done}/{puz_total}"),
                    Style::default()
                        .fg(th.border_focus)
                        .add_modifier(Modifier::BOLD),
                ),
            ]));
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "太阳海岸单人固定手牌残局，考验占位连锁、替换与毁灭计算。内置 [H] DFS 求解提示与 QBP1- 分享码导入导出。",
                    "Costa del Sol fixed-hand puzzles testing chain placement & destruction, with [H] DFS solver hints and QBP1- codes.",
                ),
                Style::default().fg(th.text),
            )));
        }
        MenuItem::FreeBattle => {
            if app.menu_hotseat_2p {
                lines.push(Line::from(Span::styled(
                    tr4(
                        app.locale,
                        "【自由对战 · 本地双人热座 2P】",
                        "【自由對戰 · 本地雙人熱座 2P】",
                        "[Free Battle · Local Hotseat 2P]",
                        "【フリーバトル · ローカル 2P】",
                    ),
                    Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
                )));
                lines.push(Line::from(Span::styled(
                    tr4(
                        app.locale,
                        "P1/P2 均可任选 8 套官方预设或 8 个自建槽位（永不锁卡）。独立换牌 + 回合防偷看切换幕。",
                        "P1/P2 均可任選 8 套官方預設或 8 個自建槽位（永不鎖卡）。獨立換牌 + 回合防偷看切換幕。",
                        "Both players pick any preset/custom deck (Career-exempt) with dual Mulligan & anti-peek curtain.",
                        "P1/P2とも全デッキ自由選択（制限なし）。各自マリガン＆覗き見防止幕を完備。",
                    ),
                    Style::default().fg(th.text),
                )));
            } else {
                lines.push(Line::from(Span::styled(
                    tr4(
                        app.locale,
                        "【自由对战 · 全 166 卡免锁练牌】",
                        "【自由對戰 · 全 166 卡免鎖練牌】",
                        "[Free Battle · All 166 Cards Unlocked]",
                        "【フリーバトル · 全166枚使用可能】",
                    ),
                    Style::default().fg(th.accent).add_modifier(Modifier::BOLD),
                )));
                lines.push(Line::from(Span::styled(
                    tr4(
                        app.locale,
                        "无视生涯收集锁！任选牌组迎战内置 AI 或外部 QBI Bot，也可按 [V] 一键切换本地双人热座 2P。",
                        "無視生涯收集鎖！任選牌組迎戰內建 AI 或外部 QBI Bot，也可按 [V] 一鍵切換本地雙人熱座 2P。",
                        "Career lock never applies! Challenge built-in AI or external QBI bots, or press [V] for Hotseat 2P.",
                        "収集制限なし！内蔵AIや外部QBI Botと対戦、[V]でローカル2P対戦へ切替可能。",
                    ),
                    Style::default().fg(th.text),
                )));
                if let Some(p2) = app.catalog.presets().get(app.menu_p2_preset) {
                    lines.push(Line::from(vec![
                        Span::styled(
                            tr(app.locale, "对手卡组：", "Opponent: "),
                            Style::default().fg(th.text_dim),
                        ),
                        Span::styled(
                            preset_summary(&p2.id, app.locale),
                            Style::default().fg(th.text_muted),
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
                        "管理 8 个可命名自建牌组槽位（合法 {valid_n}/8），支持全卡筛选、等级曲线、母牌↔衍生跳转与 QBC1- 分享码。"
                    ),
                    Locale::ZhTw => format!(
                        "管理 8 個可命名自建牌組槽位（合法 {valid_n}/8），支援全卡篩選、等級曲線、母牌↔衍生跳轉與 QBC1- 分享碼。"
                    ),
                    Locale::En => format!(
                        "Manage 8 custom deck slots ({valid_n}/8 valid), full 166-card search, curves, token links & QBC1- codes."
                    ),
                    Locale::Ja => format!(
                        "自作デッキ8枠（完成 {valid_n}/8）を管理。全166枚検索・分布・生成連携・QBC1対応。"
                    ),
                },
                Style::default().fg(th.text),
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
                        "自动记录最近 20 局完整对局（当前已存 {hist_n}/20 局），支持逐帧回放、Top-5 Multi-PV 与 AI 教练失误诊断。"
                    ),
                    Locale::ZhTw => format!(
                        "自動記錄最近 20 局完整對局（目前己存 {hist_n}/20 局），支援逐幀回放、Top-5 Multi-PV 與 AI 教練失誤診斷。"
                    ),
                    Locale::En => format!(
                        "Archives your last 20 matches ({hist_n}/20 saved) with step-by-step timeline, Top-5 Multi-PV & AI Coach."
                    ),
                    Locale::Ja => format!(
                        "直近20戦を自動保存（現在 {hist_n}/20 件）。1手再生・Top-5 Multi-PV・AIコーチ対応。"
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
                        "{}{title} ({}:{})",
                        tr4(app.locale, "最近一局：", "最近一局：", "Latest: ", "直近："),
                        latest.p1_score,
                        latest.p2_score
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
                        "近距离鉴赏全部 {px_n} 张原创 32×32 / 16×16 像素立绘，支持 4×2 网格与磁盘热重载。"
                    ),
                    Locale::ZhTw => format!(
                        "近距離鑑賞全部 {px_n} 張原創 32×32 / 16×16 像素立繪，支援 4×2 網格與磁碟熱重載。"
                    ),
                    Locale::En => format!(
                        "Inspect all {px_n} original 32x32 / 16x16 pixel portraits with 4x2 grid & disk hot-reload."
                    ),
                    Locale::Ja => format!(
                        "オリジナル32×32/16×16ドット絵全{px_n}枚を鑑賞（4×2一覧＆再読込対応）。"
                    ),
                },
                Style::default().fg(th.text),
            )));
        }
        MenuItem::Honor => {
            let rank = app.blood_rank();
            let col = app.career_collection();
            let trny = &app.career_progress.tournament;
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "【荣誉战绩室 · 战血 12 段位与全模式勋章墙】",
                    "[Honor & Stats Hall · 12 Blood Ranks & Medals]",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                match app.locale {
                    Locale::ZhCn => format!(
                        "Lv.{}/{} {}（{} pt）· 图鉴 {}/{}（{}/{} 张）· 第八神罗丸夺冠 {} 次。",
                        rank.rank,
                        rank.max_rank,
                        rank.title(app.locale),
                        rank.points,
                        col.unlocked_unique,
                        col.total_unique,
                        col.unlocked_copies,
                        col.total_copies,
                        trny.championships
                    ),
                    Locale::ZhTw => format!(
                        "Lv.{}/{} {}（{} pt）· 圖鑑 {}/{}（{}/{} 張）· 第八神羅丸奪冠 {} 次。",
                        rank.rank,
                        rank.max_rank,
                        rank.title(app.locale),
                        rank.points,
                        col.unlocked_unique,
                        col.total_unique,
                        col.unlocked_copies,
                        col.total_copies,
                        trny.championships
                    ),
                    Locale::En => format!(
                        "Lv.{}/{} {} ({} pts) · Cards {}/{} · Shinra-8 {} titles.",
                        rank.rank,
                        rank.max_rank,
                        rank.title(app.locale),
                        rank.points,
                        col.unlocked_unique,
                        col.total_unique,
                        trny.championships
                    ),
                    Locale::Ja => format!(
                        "Lv.{}/{} {}（{} pt）· 収集 {}/{} · 第八神羅丸優勝 {} 回。",
                        rank.rank,
                        rank.max_rank,
                        rank.title(app.locale),
                        rank.points,
                        col.unlocked_unique,
                        col.total_unique,
                        trny.championships
                    ),
                },
                Style::default().fg(th.text),
            )));
        }
        MenuItem::Controls => {
            lines.push(Line::from(Span::styled(
                tr(
                    app.locale,
                    "【系统设置 · 主题、手柄与 PASS 防误触】",
                    "[System Settings · Themes, Gamepad & PASS Guard]",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                format!(
                    "{}: {} │ {}: {}",
                    tr4(app.locale, "动画速度", "動畫速度", "Speed", "速度"),
                    app.controls.anim_speed.label(app.locale),
                    tr4(app.locale, "主题", "主題", "Theme", "テーマ"),
                    app.theme.label(app.locale)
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
        MenuItem::Expedition => {
            lines.push(Line::styled(
                super::expedition::record(app),
                Style::default().fg(accent),
            ));
            lines.push(Line::from(tr4(app.locale,"三幕十五层 · 精炼牌组，收集魔晶石，挑战黑红女王。","三幕十五層 · 精煉牌組，收集魔晶石，挑戰黑紅女王。","Three acts, 15 floors. Refine your deck and collect materia to face the Shadowblood Queen.","全3幕15階。デッキを磨き、マテリアを集めて女王に挑め。")));
        }
        MenuItem::MakoDraft => {
            lines.push(Line::from(Span::styled(
                tr4(
                    app.locale,
                    "【魔晄轮抽竞技场 · 15 轮三选一】",
                    "【魔晄輪抽競技場 · 15 輪三選一】",
                    "[Mako Draft Arena · 15 Picks · 5W/2L]",
                    "【魔晄ドラフト · 15巡3択 · 5勝制覇】",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                tr4(
                    app.locale,
                    "每轮从 3 张曲线平衡候选卡中选 1 张，现场构筑 15 张牌组挑战阶梯对手（5 胜制霸 / 2 败淘汰，自动断点续玩）。",
                    "每輪從 3 張曲線平衡候選卡中選 1 張，現場構築 15 張牌組挑戰階梯對手（5 勝制霸 / 2 敗淘汰，自動斷點續玩）。",
                    "Pick 1 of 3 balanced cards over 15 rounds and battle escalating rivals (5W clear / 2L out, auto-saved).",
                    "3枚から1枚を選ぶ15巡ドラフトで15枚デッキを組み連戦に挑戦（5勝制覇/2敗終了・自動保存）。",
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
                    "【可视化残局工坊 · 编排 · DFS · QBP1】",
                    "【視覺化殘局工坊 · 編排 · DFS · QBP1】",
                    "[Puzzle Workshop · Editor · DFS · QBP1-]",
                    "【パズル工房 · 編集 · DFS解析 · QBP1】",
                ),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                tr4(
                    app.locale,
                    "自由摆放棋子、卡牌、地形加成与固定手牌，实时 DFS 验算可解性、一键非破坏试玩并导入/导出 QBP1- 分享码。",
                    "自由擺放棋子、卡牌、地形加成與固定手牌，即時 DFS 驗算可解性、一鍵非破壞試玩並匯入/匯出 QBP1- 分享碼。",
                    "Edit pawns, cards, tile bonuses & hands, verify solvability with DFS, test-play safely, and share QBP1- codes.",
                    "陣地・カード・地形補正・手札を編集し、DFS解析・非破壊試遊・QBP1コード入出力に対応。",
                ),
                Style::default().fg(th.text),
            )));
            lines.push(Line::from(Span::styled(
                format!(
                    "{}: 「{}」 ({}/8)",
                    tr4(app.locale, "当前草稿", "目前草稿", "Draft", "下書き"),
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
                        format!(
                            "【卡姆新手教学 · 5 步官方微课 ({tut_done}/{TUTORIAL_LESSON_COUNT})】"
                        )
                    }
                    Locale::ZhTw => {
                        format!(
                            "【卡姆新手教學 · 5 步官方微課 ({tut_done}/{TUTORIAL_LESSON_COUNT})】"
                        )
                    }
                    Locale::En => {
                        format!("[Kalm Official Tutorial ({tut_done}/{TUTORIAL_LESSON_COUNT})]")
                    }
                    Locale::Ja => {
                        format!("【カーム公式入門 ({tut_done}/{TUTORIAL_LESSON_COUNT})】")
                    }
                },
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(vec![
                Span::styled(
                    format!("{} ", hub_progress_bar(tut_done, TUTORIAL_LESSON_COUNT, 10)),
                    Style::default().fg(if tut_done >= TUTORIAL_LESSON_COUNT {
                        th.positive
                    } else {
                        th.p1
                    }),
                ),
                Span::styled(
                    format!("{tut_done}/{TUTORIAL_LESSON_COUNT}"),
                    Style::default()
                        .fg(th.border_focus)
                        .add_modifier(Modifier::BOLD),
                ),
            ]));
            for (i, lesson) in tutorial_lessons().iter().enumerate() {
                let cleared = app.storage.is_tutorial_lesson_completed(i);
                let mark = if cleared { "★" } else { "·" };
                let color = if cleared { th.positive } else { th.text_muted };
                lines.push(Line::from(Span::styled(
                    format!("{mark} {}. {}", i + 1, lesson.title(app.locale)),
                    Style::default().fg(color),
                )));
            }
        }
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), brief_area);

    // Free Battle clean inline configuration chips (clickable + keyboard shortcuts)
    if item == MenuItem::FreeBattle && cfg_h > 0 {
        let cfg_rows = if show_qbi_row {
            Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(1), Constraint::Length(1)])
                .split(v_parts[1])
        } else {
            Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(1)])
                .split(v_parts[1])
        };

        let seg_w = cfg_rows[0].width / 4;
        let r_vs = Rect::new(cfg_rows[0].x, cfg_rows[0].y, seg_w, 1);
        let r_first = Rect::new(cfg_rows[0].x + seg_w, cfg_rows[0].y, seg_w, 1);
        let r_mid = Rect::new(cfg_rows[0].x + seg_w * 2, cfg_rows[0].y, seg_w, 1);
        let r_p2 = Rect::new(
            cfg_rows[0].x + seg_w * 3,
            cfg_rows[0].y,
            cfg_rows[0].width.saturating_sub(seg_w * 3),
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
            "vs AI"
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
                    Span::styled("[O]", Style::default().fg(th.text_dim)),
                    Span::styled(
                        truncate_width(
                            app.current_p2_preset_name(),
                            r_p2.width.saturating_sub(3) as usize,
                        ),
                        Style::default().fg(th.p2).add_modifier(Modifier::BOLD),
                    ),
                ])),
                r_p2,
            );
        }

        if show_qbi_row {
            let r_qbi = cfg_rows[1];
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
    }
}

fn render_compact_deck_strip(frame: &mut Frame, app: &App, area: Rect, compact: bool) {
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
        .title(tr4(
            app.locale,
            " 当前出战牌组（全模式共享） ",
            " 目前出戰牌組（全模式共享） ",
            " Active Battle Deck ",
            " 使用デッキ（全モード共通） ",
        ));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    if inner.height == 0 || inner.width < 16 {
        return;
    }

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
                Locale::ZhCn => format!(" [生涯缺{}卡]", career_check.locked_cards.len()),
                Locale::ZhTw => format!(" [生涯缺{}卡]", career_check.locked_cards.len()),
                Locale::En => format!(" [Locked {}]", career_check.locked_cards.len()),
                Locale::Ja => format!(" [未所持{}]", career_check.locked_cards.len()),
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

    if compact || inner.height == 1 {
        let single = Line::from(vec![
            Span::styled("▶ ", Style::default().fg(th.border_focus)),
            Span::styled(
                truncate_ellipsis(&label, inner.width.saturating_sub(28) as usize),
                Style::default()
                    .fg(th.border_focus)
                    .add_modifier(Modifier::BOLD),
            ),
            valid_badge,
            Span::styled(
                format!(
                    " │ R1:{} R2:{} R3:{} ",
                    curve.ranks.rank1, curve.ranks.rank2, curve.ranks.rank3
                ),
                Style::default().fg(th.text_muted),
            ),
            Span::styled(
                format!("⇄:{}", curve.ranks.replace),
                Style::default()
                    .fg(th.replace_badge)
                    .add_modifier(Modifier::BOLD),
            ),
        ]);
        frame.render_widget(Paragraph::new(single), inner);
    } else {
        let lines = vec![
            Line::from(vec![
                Span::styled("▶ ", Style::default().fg(th.border_focus)),
                Span::styled(
                    truncate_ellipsis(&label, inner.width.saturating_sub(18) as usize),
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
        frame.render_widget(Paragraph::new(lines), inner);
    }
}

/// Single unified full-width bottom `ButtonBar` for Play Hub (aligned with TTT/TMT/GWT flow).
fn render_hub_bottom_bar(frame: &mut Frame, app: &mut App, area: Rect) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let th = app.theme.palette();
    let g = app.glyphs();
    let item = app.current_menu_item();
    let cards = app.active_deck_cards();
    let struct_valid = app.active_deck_is_valid();
    let career_ok = app.career_deck_validation(&cards).ok;
    let free_battle_exempt = item == MenuItem::FreeBattle;
    let usable = struct_valid && (!app.career_mode || free_battle_exempt || career_ok);
    let show_starter_btn = app.career_mode && !usable;

    let start_lbl = match item {
        MenuItem::WorldTour => tr4(
            app.locale,
            "[Enter] 进入世界巡回",
            "[Enter] 進入世界巡迴",
            "[Enter] Enter World Tour",
            "[Enter] ワールドツアーへ",
        ),
        MenuItem::Tournament => tr4(
            app.locale,
            "[Enter] 进入第八神罗丸",
            "[Enter] 進入第八神羅丸",
            "[Enter] Shinra-8 Tourney",
            "[Enter] 第八神羅丸大会へ",
        ),
        MenuItem::GoldSaucer => tr4(
            app.locale,
            "[Enter] 进入金碟游乐场",
            "[Enter] 進入金碟遊樂場",
            "[Enter] Gold Saucer",
            "[Enter] ゴールドソーサーへ",
        ),
        MenuItem::CardCarnival => tr4(
            app.locale,
            "[Enter] 进入卡牌嘉年华",
            "[Enter] 進入卡牌嘉年華",
            "[Enter] Card Carnival",
            "[Enter] カーニバルへ",
        ),
        MenuItem::FreeBattle => {
            if app.menu_hotseat_2p {
                tr4(
                    app.locale,
                    "[Enter] 开始双人 2P",
                    "[Enter] 開始雙人 2P",
                    "[Enter] Start 2P",
                    "[Enter] 2P対戦開始",
                )
            } else {
                tr4(
                    app.locale,
                    "[Enter] 开始自由对战",
                    "[Enter] 開始自由對戰",
                    "[Enter] Start Battle",
                    "[Enter] フリー対戦開始",
                )
            }
        }
        MenuItem::DailyChallenge => tr4(
            app.locale,
            "[Enter] 进入每日挑战",
            "[Enter] 進入每日挑戰",
            "[Enter] Daily Challenge",
            "[Enter] デイリー挑戦へ",
        ),
        MenuItem::Expedition => super::expedition::title(app.locale),
        MenuItem::MakoDraft => tr4(
            app.locale,
            "[Enter] 进入魔晄轮抽",
            "[Enter] 進入魔晄輪抽",
            "[Enter] Mako Draft",
            "[Enter] 魔晄ドラフトへ",
        ),
        MenuItem::PuzzleWorkshop => tr4(
            app.locale,
            "[Enter] 进入残局工坊",
            "[Enter] 進入殘局工坊",
            "[Enter] Puzzle Workshop",
            "[Enter] パズル工房へ",
        ),
        MenuItem::ReplayHistory => tr4(
            app.locale,
            "[Enter] 打开回放档案",
            "[Enter] 開啟回放檔案",
            "[Enter] Replay Archive",
            "[Enter] リプレイ一覧へ",
        ),
        MenuItem::KalmTutorial => tr4(
            app.locale,
            "[Enter] 开始卡姆教学",
            "[Enter] 開始卡姆教學",
            "[Enter] Kalm Tutorial",
            "[Enter] カーム入門へ",
        ),
        MenuItem::DeckCodex => tr4(
            app.locale,
            "[Enter] 打开牌组工坊",
            "[Enter] 開啟牌組工坊",
            "[Enter] Deck Workshop",
            "[Enter] デッキ工房へ",
        ),
        MenuItem::PixelGallery => tr4(
            app.locale,
            "[Enter] 像素鉴赏台",
            "[Enter] 像素鑑賞台",
            "[Enter] Pixel Gallery",
            "[Enter] ギャラリーへ",
        ),
        MenuItem::Honor => tr4(
            app.locale,
            "[Enter] 荣誉战绩室",
            "[Enter] 榮譽戰績室",
            "[Enter] Honor Hall",
            "[Enter] 戦績室へ",
        ),
        MenuItem::Controls => tr4(
            app.locale,
            "[Enter] 系统设置",
            "[Enter] 系統設定",
            "[Enter] Settings",
            "[Enter] システム設定",
        ),
    };

    let fourth_lbl = if show_starter_btn {
        tr4(
            app.locale,
            "[Z] 新手牌组",
            "[Z] 新手牌組",
            "[Z] Starter Deck",
            "[Z] 初期デッキ",
        )
    } else {
        tr4(
            app.locale,
            "[Esc] 返回标题",
            "[Esc] 返回標題",
            "[Esc] Title",
            "[Esc] タイトル",
        )
    };
    let btns = [
        ButtonSpec::new(start_lbl, th.accent),
        ButtonSpec::new(
            tr4(
                app.locale,
                "[D] 换牌组",
                "[D] 換牌組",
                "[D] Pick Deck",
                "[D] デッキ",
            ),
            th.accent_alt,
        ),
        ButtonSpec::new(
            tr4(
                app.locale,
                "[E] 编辑牌组",
                "[E] 編輯牌組",
                "[E] Edit Deck",
                "[E] 編集",
            ),
            th.warning,
        ),
        ButtonSpec::new(
            fourth_lbl,
            if show_starter_btn {
                th.positive
            } else {
                th.text_muted
            },
        ),
    ];

    let rects = render_button_bar(
        frame,
        area,
        &btns,
        app.hub_btn_cursor.min(3),
        app.hub_focus_bar,
        ButtonOrientation::Horizontal,
        1,
        &th,
        &g,
    );
    app.hit_map.menu_btn_start = rects.first().copied();
    app.hit_map.menu_btn_deck_pick = rects.get(1).copied();
    app.hit_map.menu_btn_deck_edit = rects.get(2).copied();
    if show_starter_btn {
        app.hit_map.menu_btn_career_starter = rects.get(3).copied();
    } else {
        app.hit_map.menu_btn_back_title = rects.get(3).copied();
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
