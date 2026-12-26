// SPDX-License-Identifier: GPL-3.0-only
//! World Tour screen (33 challengers across 9 regions + Boss Shadowblood Queen),
//! powered by the shared FF7 Rebirth `widgets/rb_dossier.rs` royal crimson-gold scaffold:
//! - Unified top header with 9-region + Boss clickable inverted tabs
//! - Left full-row highlighted challenger list (`★`/`●`/`×` + tier + scroll indicators)
//! - Right 3-section RB dossier: opponent signature portrait + 4-locale Banter, rules &
//!   15-card roster, first-clear reward card mini pixel preview + booster pack + Blood points
//! - Bottom active deck summary + focusable 3-button `ButtonBar`.

use crate::app::{App, TourMapButtonAction, TourViewMode, difficulty_label};
use crate::renderer::halfblock::{BackdropMode, SpriteSize, render_sprite_on_bg};
use crate::ui::render_status_bar;
use crate::widgets::{
    button_bar::{ButtonOrientation, ButtonSpec, render_button_bar},
    rb_dossier::{
        DossierDeckBarSpec, DossierHeaderSpec, DossierIdentitySpec, DossierListRow,
        DossierRewardSpec, DossierRowStatus, DossierTabItem, difficulty_stars,
        render_compact_card_roster, render_dossier_header, render_dossier_list,
        render_dossier_panel,
    },
    tr4, truncate_ellipsis,
    world_map::{WorldMapNodeInfo, WorldMapNodeState, WorldMapRenderConfig, render_world_map},
};
use qbt_ai::{BotDifficulty, BotStrategy};
use qbt_core::{
    BOSS_PROGRESSION_REGION_ID, BanterCatalog, BossChallengerDef, CardId, CareerCatalog,
    CareerUnlockKind, ChallengerCatalog, ChallengerDef, ChallengerDifficulty, GaiaLandmarkMode,
    GaiaMapCatalog, GoldSaucerCatalog, Locale, PuzzleCatalog, SHADOWBLOOD_QUEEN_CARD_ID,
    TUTORIAL_LESSON_COUNT, is_boss_unlocked, is_region_unlocked,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};

/// Lightweight borrowed view over either a standard World Tour challenger or a Boss encounter
/// from `qbt_core::ChallengerCatalog::embedded()`.
#[derive(Debug, Clone, Copy)]
pub enum TourEntry<'a> {
    Challenger(&'a ChallengerDef),
    Boss(&'a BossChallengerDef),
}

impl<'a> TourEntry<'a> {
    pub fn npc_id(&self) -> &'a str {
        match self {
            TourEntry::Challenger(c) => &c.npc_id,
            TourEntry::Boss(b) => &b.npc_id,
        }
    }

    pub fn display_name(&self, locale: Locale) -> &'a str {
        match self {
            TourEntry::Challenger(c) => c.name(locale),
            TourEntry::Boss(b) => b.name(locale),
        }
    }

    pub fn name_zh(&self) -> &'a str {
        match self {
            TourEntry::Challenger(c) => c.name(Locale::ZhCn),
            TourEntry::Boss(b) => b.name(Locale::ZhCn),
        }
    }

    pub fn name_en(&self) -> &'a str {
        match self {
            TourEntry::Challenger(c) => c.name(Locale::En),
            TourEntry::Boss(b) => b.name(Locale::En),
        }
    }

    pub fn region(&self) -> &'a str {
        match self {
            TourEntry::Challenger(c) => &c.region,
            TourEntry::Boss(b) => &b.region,
        }
    }

    pub fn tier_str(&self) -> &'static str {
        match self {
            TourEntry::Challenger(c) => c.tier.as_str(),
            TourEntry::Boss(b) => b.tier.as_str(),
        }
    }

    pub fn strategy_name(&self) -> &'a str {
        match self {
            TourEntry::Challenger(c) => &c.strategy,
            TourEntry::Boss(b) => &b.strategy,
        }
    }

    pub fn difficulty_default(&self) -> BotDifficulty {
        let d = match self {
            TourEntry::Challenger(c) => c.difficulty_default,
            TourEntry::Boss(b) => b.difficulty_default,
        };
        match d {
            ChallengerDifficulty::Easy => BotDifficulty::Easy,
            ChallengerDifficulty::Normal => BotDifficulty::Normal,
            ChallengerDifficulty::Hard => BotDifficulty::Hard,
        }
    }

    pub fn reward_card_id(&self) -> Option<CardId> {
        let id = match self {
            TourEntry::Challenger(c) => c.reward_card_id,
            TourEntry::Boss(b) => b.reward_card_id,
        };
        if id > 0 { Some(id) } else { None }
    }

    pub fn keeper(&self) -> bool {
        match self {
            TourEntry::Challenger(c) => c.keeper,
            TourEntry::Boss(_) => false,
        }
    }

    pub fn tactic_cards(&self) -> &'a [CardId] {
        match self {
            TourEntry::Challenger(c) => &c.tactic_cards,
            TourEntry::Boss(b) => &b.tactic_cards,
        }
    }

    pub fn tactic_text(&self, locale: Locale) -> &'a str {
        match self {
            TourEntry::Challenger(c) => c.tactic(locale),
            TourEntry::Boss(b) => {
                let t = b.tactic(locale);
                if t.is_empty() {
                    b.rule_summary(locale)
                } else {
                    t
                }
            }
        }
    }

    pub fn deck(&self) -> &'a [CardId] {
        match self {
            TourEntry::Challenger(c) => &c.deck,
            TourEntry::Boss(b) => &b.deck,
        }
    }

    pub fn is_boss(&self) -> bool {
        matches!(self, TourEntry::Boss(_))
    }

    pub fn bot_strategy(&self) -> BotStrategy {
        BotStrategy::from_npc_id(self.npc_id())
    }
}

/// Number of filter tabs: `[All, <9 regions...>, Boss]`.
pub fn tour_tab_count() -> usize {
    ChallengerCatalog::embedded().regions().len() + 2
}

pub fn tour_tab_id(idx: usize) -> &'static str {
    let cat = ChallengerCatalog::embedded();
    if idx == 0 {
        "all"
    } else if let Some(region) = cat.regions().get(idx - 1) {
        region.id.as_str()
    } else {
        "boss"
    }
}

pub fn tour_tab_label(idx: usize, locale: Locale) -> &'static str {
    let cat = ChallengerCatalog::embedded();
    if idx == 0 {
        tr4(locale, "全部", "全部", "All", "全て")
    } else if let Some(region) = cat.regions().get(idx - 1) {
        region.name(locale)
    } else {
        tr4(locale, "黑红女王", "黑紅女王", "Boss", "ボス")
    }
}

pub fn tour_total_entries() -> usize {
    let cat = ChallengerCatalog::embedded();
    cat.challengers().len() + cat.bosses().len()
}

pub fn tour_entry(idx: usize) -> Option<TourEntry<'static>> {
    let cat = ChallengerCatalog::embedded();
    let regular_len = cat.challengers().len();
    if idx < regular_len {
        Some(TourEntry::Challenger(&cat.challengers()[idx]))
    } else {
        cat.bosses().get(idx - regular_len).map(TourEntry::Boss)
    }
}

pub fn tour_find_by_npc_id(npc_id: &str) -> Option<TourEntry<'static>> {
    let cat = ChallengerCatalog::embedded();
    if let Some(c) = cat.challenger(npc_id) {
        return Some(TourEntry::Challenger(c));
    }
    cat.boss(npc_id).map(TourEntry::Boss)
}

pub fn tour_region_label(region_id: &str, locale: Locale) -> &str {
    if region_id == "boss" {
        return tr4(locale, "终极Boss", "終極Boss", "Final Boss", "最終ボス");
    }
    ChallengerCatalog::embedded()
        .region(region_id)
        .map(|r| r.name(locale))
        .unwrap_or(region_id)
}

pub fn tour_map_short_region_label(region_id: &str, locale: Locale) -> &'static str {
    match region_id {
        "kalm" => tr4(locale, "卡姆", "卡姆", "Kalm", "カーム"),
        "under-junon" => tr4(locale, "下珠诺", "下珠諾", "Junon", "ジュノン"),
        "crows-nest" => tr4(locale, "侧珠诺", "側珠諾", "Crow's", "サイド"),
        "shinra-8" => tr4(locale, "神罗丸", "神羅丸", "Shinra-8", "神羅丸"),
        "costa-del-sol" => tr4(locale, "太阳海岸", "太陽海岸", "Costa", "コスタ"),
        "corel" => tr4(locale, "科雷陆", "科雷陸", "Corel", "コレル"),
        "gongaga" => tr4(locale, "贡加加", "貢加加", "Gongaga", "ゴンガガ"),
        "cosmo-canyon" => tr4(locale, "星陨峡谷", "星隕峽谷", "Cosmo", "コスモ"),
        "nibel" => tr4(locale, "尼福尔海姆", "尼福爾海姆", "Nibel", "ニブル"),
        "boss" => tr4(locale, "黑红女王", "黑紅女王", "Queen", "女王"),
        _ => "Gaia",
    }
}

pub fn render_tour(frame: &mut Frame, app: &mut App, area: Rect) {
    match app.tour_view {
        TourViewMode::WorldMap => render_tour_world_map(frame, app, area),
        TourViewMode::RegionDossier => render_tour_region_dossier(frame, app, area),
    }
}

fn region_entries(region_id: &str) -> Vec<TourEntry<'static>> {
    (0..tour_total_entries())
        .filter_map(tour_entry)
        .filter(|e| {
            if region_id == BOSS_PROGRESSION_REGION_ID {
                e.is_boss()
            } else {
                !e.is_boss() && e.region() == region_id
            }
        })
        .collect()
}

fn render_tour_world_map(frame: &mut Frame, app: &mut App, area: Rect) {
    let compact = area.height < 28 || area.width < 100;
    let top_h: u16 = if compact { 1 } else { 3 };
    let bar_h: u16 = if compact { 1 } else { 3 };

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(top_h),
            Constraint::Min(14),
            Constraint::Length(bar_h),
            Constraint::Length(1),
        ])
        .split(area);

    app.hit_map.tour_region_tabs.clear();
    app.hit_map.tour_rows.clear();
    app.hit_map.tour_btn_start = None;
    app.hit_map.tour_btn_deck = None;
    app.hit_map.tour_btn_edit_deck = None;
    app.hit_map.tour_map_nodes.clear();
    app.hit_map.tour_map_btns.clear();

    let th = app.theme.palette();
    let map_catalog = GaiaMapCatalog::embedded();
    let total = tour_total_entries();
    let defeated = (0..total)
        .filter_map(tour_entry)
        .filter(|e| app.storage.is_challenger_defeated(e.npc_id()))
        .count();

    // 1. Royal Header + Career/Free badge + Total Conquest + Active Projection Pill
    let proj_badge = if compact {
        format!(" [{}] ", app.tour_map_projection.short_label(app.locale))
    } else {
        format!(" [{}] ", app.tour_map_projection.label(app.locale))
    };
    let header_spec = DossierHeaderSpec {
        title: if compact {
            tr4(app.locale, "盖亚巡礼", "蓋亞巡禮", "GAIA MAP", "ガイア地図")
        } else {
            tr4(
                app.locale,
                "世界巡回 · 盖亚巡礼",
                "世界巡迴 · 蓋亞巡禮",
                "WORLD TOUR · GAIA WORLD MAP",
                "ワールドツアー · ガイア世界地図",
            )
        },
        frame_title: tr4(
            app.locale,
            " QUEEN'S BLOOD · 盖亚世界地图 ",
            " QUEEN'S BLOOD · 蓋亞世界地圖 ",
            " QUEEN'S BLOOD · Gaia World Map ",
            " QUEEN'S BLOOD · ガイア世界地図 ",
        ),
        progress_badge: format!("★ {defeated}/{total}"),
        progress_complete: defeated == total,
        extra_spans: vec![
            Span::styled(" │ ", Style::default().fg(th.border_subtle).bg(th.panel_bg)),
            Span::styled(
                proj_badge,
                Style::default()
                    .fg(th.border_focus)
                    .bg(th.card_matte)
                    .add_modifier(Modifier::BOLD),
            ),
        ],
        show_career_pill: true,
    };
    render_dossier_header(frame, app, root[0], &header_spec, &[], compact);

    // 2. Main Split: Left 64-68% Halfblock Gaia World Map + Right Region Intelligence Preview
    let (map_w, info_w) = if area.width < 92 {
        let rw = 28u16.min(area.width / 3 + 2);
        (area.width.saturating_sub(rw), rw)
    } else if area.width < 116 {
        let rw = 36u16;
        (area.width.saturating_sub(rw), rw)
    } else {
        let lw = ((area.width as u32) * 66 / 100) as u16;
        (lw, area.width.saturating_sub(lw))
    };
    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(map_w), Constraint::Length(info_w)])
        .split(root[1]);

    // Build per-node states from live Career/storage progress
    let node_infos: Vec<WorldMapNodeInfo> = map_catalog
        .nodes()
        .iter()
        .enumerate()
        .map(|(idx, node)| {
            let entries = region_entries(&node.region_id);
            let reg_defeated = entries
                .iter()
                .filter(|e| app.storage.is_challenger_defeated(e.npc_id()))
                .count();
            let reg_total = entries.len();
            let unlocked = app.tour_map_node_is_unlocked(idx);
            let is_boss = node.region_id == BOSS_PROGRESSION_REGION_ID;
            let state = if !unlocked {
                WorldMapNodeState::Locked
            } else if reg_total > 0 && reg_defeated >= reg_total {
                WorldMapNodeState::Cleared
            } else if is_boss {
                WorldMapNodeState::Boss
            } else {
                WorldMapNodeState::Available
            };
            WorldMapNodeInfo {
                node_idx: idx,
                region_id: node.region_id.as_str(),
                short_label: tour_map_short_region_label(&node.region_id, app.locale).to_string(),
                state,
                unlocked,
                has_landmark: node.linked_mode.is_some(),
            }
        })
        .collect();

    let map_cfg = WorldMapRenderConfig {
        catalog: map_catalog,
        projection: app.tour_map_projection,
        theme_id: app.theme,
        theme: th,
        graphics: app.graphics,
        locale: app.locale,
        anim_speed: app.controls.anim_speed,
        ambient_elapsed_ms: app.ambient_elapsed_ms,
        focused_node_idx: app.tour_map_node_idx,
        map_focused: !app.tour_focus_bar,
        cell_aspect: app.cell_aspect,
        zoom: app.tour_map_zoom,
        pan_lon: app.tour_map_pan_lon,
        pan_lat: app.tour_map_pan_lat,
        globe_center_lon: app.tour_globe_lon,
        globe_center_lat: app.tour_globe_lat,
        nodes: &node_infos,
    };
    let map_out = render_world_map(frame, body[0], &map_cfg);
    app.hit_map.tour_map_nodes = map_out.node_hits;
    app.hit_map.tour_map_rect = map_out.map_inner;
    app.hit_map.tour_map_globe_radii = map_out.globe_radii;

    render_region_preview_panel(frame, app, body[1], compact);

    // 3. Bottom Focusable ButtonBar (Contract 5 + Wave 19 dynamic device glyphs)
    let actions = app.tour_map_buttons();
    let unlocked = app.tour_map_node_is_unlocked(app.tour_map_node_idx);
    let is_boss_node = map_catalog
        .nodes()
        .get(app.tour_map_node_idx)
        .is_some_and(|n| n.region_id == BOSS_PROGRESSION_REGION_ID);
    let wide_btns = area.width >= 112;
    let labels: Vec<String> = actions
        .iter()
        .map(|&act| match act {
            TourMapButtonAction::EnterRegion => {
                if is_boss_node {
                    tr4(
                        app.locale,
                        "[Enter] 挑战黑红女王",
                        "[Enter] 挑戰黑紅女王",
                        "[Enter] Boss Sanctum",
                        "[Enter] 女王の間へ",
                    )
                    .to_string()
                } else {
                    tr4(
                        app.locale,
                        "[Enter] 进入该区域",
                        "[Enter] 進入該區域",
                        "[Enter] Enter Region",
                        "[Enter] エリアへ",
                    )
                    .to_string()
                }
            }
            TourMapButtonAction::OpenLandmark(lm) => match (lm, wide_btns) {
                (GaiaLandmarkMode::Tutorial, true) => tr4(
                    app.locale,
                    "[T] 前往卡姆教学",
                    "[T] 前往卡姆教學",
                    "[T] Kalm Tutorial",
                    "[T] カーム教学へ",
                )
                .to_string(),
                (GaiaLandmarkMode::Tutorial, false) => tr4(
                    app.locale,
                    "[T] 卡姆教学",
                    "[T] 卡姆教學",
                    "[T] Tutorial",
                    "[T] 教学",
                )
                .to_string(),
                (GaiaLandmarkMode::Tournament, true) => tr4(
                    app.locale,
                    "[T] 前往游轮锦标赛",
                    "[T] 前往遊輪錦標賽",
                    "[T] Cruise Tourney",
                    "[T] クルーズ大会へ",
                )
                .to_string(),
                (GaiaLandmarkMode::Tournament, false) => tr4(
                    app.locale,
                    "[T] 游轮锦标赛",
                    "[T] 遊輪錦標賽",
                    "[T] Tourney",
                    "[T] 大会",
                )
                .to_string(),
                (GaiaLandmarkMode::Carnival, true) => tr4(
                    app.locale,
                    "[T] 前往卡牌嘉年华",
                    "[T] 前往卡牌嘉年華",
                    "[T] Card Carnival",
                    "[T] カーニバルへ",
                )
                .to_string(),
                (GaiaLandmarkMode::Carnival, false) => tr4(
                    app.locale,
                    "[T] 卡牌嘉年华",
                    "[T] 卡牌嘉年華",
                    "[T] Carnival",
                    "[T] 嘉年華",
                )
                .to_string(),
                (GaiaLandmarkMode::GoldSaucer, true) => tr4(
                    app.locale,
                    "[T] 前往金碟游乐场",
                    "[T] 前往金碟遊樂場",
                    "[T] Gold Saucer",
                    "[T] ゴールドソーサー",
                )
                .to_string(),
                (GaiaLandmarkMode::GoldSaucer, false) => tr4(
                    app.locale,
                    "[T] 金碟游乐场",
                    "[T] 金碟遊樂場",
                    "[T] Saucer",
                    "[T] 金碟",
                )
                .to_string(),
            },
            TourMapButtonAction::CycleProjection => {
                if wide_btns {
                    format!(
                        "[J] {} ({})",
                        tr4(app.locale, "切换投影", "切換投影", "Projection", "投影切替"),
                        app.tour_map_projection.short_label(app.locale)
                    )
                } else {
                    tr4(
                        app.locale,
                        "[J] 切换投影",
                        "[J] 切換投影",
                        "[J] Projection",
                        "[J] 投影切替",
                    )
                    .to_string()
                }
            }
            TourMapButtonAction::SwitchToList => tr4(
                app.locale,
                "[M] 列表视图",
                "[M] 列表檢視",
                "[M] List View",
                "[M] リスト表示",
            )
            .to_string(),
        })
        .collect();

    let specs: Vec<ButtonSpec<'_>> = actions
        .iter()
        .enumerate()
        .map(|(i, &act)| match act {
            TourMapButtonAction::EnterRegion => {
                ButtonSpec::new(&labels[i], if is_boss_node { th.p2 } else { th.accent })
                    .enabled(unlocked)
            }
            TourMapButtonAction::OpenLandmark(_) => ButtonSpec::new(&labels[i], th.p1),
            TourMapButtonAction::CycleProjection => ButtonSpec::new(&labels[i], th.warning),
            TourMapButtonAction::SwitchToList => ButtonSpec::new(&labels[i], th.accent_alt),
        })
        .collect();

    let g = app.glyphs();
    let rects = render_button_bar(
        frame,
        root[2],
        &specs,
        app.tour_map_btn_cursor.min(specs.len().saturating_sub(1)),
        app.tour_focus_bar,
        ButtonOrientation::Horizontal,
        1,
        &th,
        &g,
    );
    for (act, rect) in actions.into_iter().zip(rects) {
        app.hit_map.tour_map_btns.push((act, rect));
    }

    render_status_bar(frame, app, root[3]);
}

fn render_region_preview_panel(frame: &mut Frame, app: &App, area: Rect, compact: bool) {
    let th = app.theme.palette();
    let map = GaiaMapCatalog::embedded();
    let Some(node) = map.nodes().get(app.tour_map_node_idx) else {
        return;
    };
    let is_boss = node.region_id == BOSS_PROGRESSION_REGION_ID;
    let unlocked = app.tour_map_node_is_unlocked(app.tour_map_node_idx);
    let region_name = tour_region_label(&node.region_id, app.locale);
    let entries = region_entries(&node.region_id);
    let reg_total = entries.len();
    let reg_defeated = entries
        .iter()
        .filter(|e| app.storage.is_challenger_defeated(e.npc_id()))
        .count();

    let panel_title = format!(" {} ({}/{}) ", region_name, node.order, map.nodes().len());
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_type(if is_boss {
            BorderType::Double
        } else {
            BorderType::Rounded
        })
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(if is_boss {
            th.crimson
        } else if unlocked {
            th.border
        } else {
            th.border_subtle
        }))
        .title(truncate_ellipsis(
            &panel_title,
            area.width.saturating_sub(2) as usize,
        ));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    if inner.width < 12 || inner.height < 6 {
        return;
    }

    let has_landmark = node.linked_mode.is_some();
    let landmark_h: u16 = if !has_landmark {
        0
    } else if compact || inner.height < 18 {
        2
    } else {
        4
    };
    let spoils_h: u16 = if compact || inner.height < 18 {
        2
    } else if inner.height >= 28 && inner.width >= 32 {
        11
    } else if inner.height >= 21 && inner.width >= 28 {
        9
    } else {
        4
    };
    let header_h: u16 = if !unlocked { 4 } else { 3 };

    let bands = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(header_h),
            Constraint::Min(3),
            Constraint::Length(spoils_h),
            Constraint::Length(landmark_h),
        ])
        .split(inner);

    // Band 0: Region Conquest Bar + Unlock Condition
    let bar_slots: usize = (inner.width.saturating_sub(14) as usize).clamp(6, 16);
    let filled = (reg_defeated * bar_slots)
        .checked_div(reg_total)
        .unwrap_or(0);
    let bar_fill = "█".repeat(filled);
    let bar_empty = "░".repeat(bar_slots.saturating_sub(filled));

    let mut top_lines = Vec::new();
    top_lines.push(Line::from(vec![
        Span::styled(
            format!("{} ", region_name),
            Style::default()
                .fg(if is_boss { th.p2 } else { th.border_focus })
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{reg_defeated}/{reg_total}"),
            Style::default()
                .fg(if reg_defeated == reg_total && reg_total > 0 {
                    th.positive
                } else {
                    th.accent
                })
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        ),
    ]));
    top_lines.push(Line::from(vec![
        Span::styled(
            bar_fill,
            Style::default()
                .fg(if reg_defeated == reg_total && reg_total > 0 {
                    th.positive
                } else {
                    th.accent
                })
                .bg(th.panel_bg),
        ),
        Span::styled(bar_empty, Style::default().fg(th.text_dim).bg(th.panel_bg)),
    ]));

    if !unlocked {
        let req_text = CareerCatalog::embedded()
            .region_stage(&node.region_id)
            .map(|st| {
                let cur_r = app.blood_rank().rank;
                let cur_w = app.career_progress.defeated_challenger_count();
                match app.locale {
                    Locale::ZhCn => format!(
                        "× 需战血 Lv.{} · {}胜 (当前 Lv.{cur_r}·{cur_w}胜)",
                        st.min_rank, st.min_defeated
                    ),
                    Locale::ZhTw => format!(
                        "× 需戰血 Lv.{} · {}勝 (目前 Lv.{cur_r}·{cur_w}勝)",
                        st.min_rank, st.min_defeated
                    ),
                    Locale::En => format!(
                        "× Req Lv.{} & {}W (now Lv.{cur_r}·{cur_w}W)",
                        st.min_rank, st.min_defeated
                    ),
                    Locale::Ja => format!(
                        "× 要Lv.{}＆{}勝 (現在 Lv.{cur_r}・{cur_w}勝)",
                        st.min_rank, st.min_defeated
                    ),
                }
            })
            .unwrap_or_else(|| {
                tr4(
                    app.locale,
                    "× 生涯模式未解锁",
                    "× 生涯模式未解鎖",
                    "× Career Locked",
                    "× キャリア未解放",
                )
                .to_string()
            });
        top_lines.push(Line::from(Span::styled(
            req_text,
            Style::default()
                .fg(th.negative)
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        )));
    } else if reg_total > 0 && reg_defeated >= reg_total {
        top_lines.push(Line::from(Span::styled(
            tr4(
                app.locale,
                "★ 区域全员制霸！可随时重战",
                "★ 區域全員制霸！可隨時重戰",
                "★ Region Conquered!",
                "★ エリア完全制覇！",
            ),
            Style::default()
                .fg(th.positive)
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        )));
    } else {
        let rem = reg_total.saturating_sub(reg_defeated);
        let msg = match app.locale {
            Locale::ZhCn => format!("● 可挑战 · 尚余 {rem} 位牌手"),
            Locale::ZhTw => format!("● 可挑戰 · 尚餘 {rem} 位牌手"),
            Locale::En => format!("● Open · {rem} challenger(s) left"),
            Locale::Ja => format!("● 挑戦可 · 残り {rem} 名"),
        };
        top_lines.push(Line::from(Span::styled(
            msg,
            Style::default().fg(th.accent_alt).bg(th.panel_bg),
        )));
    }
    frame.render_widget(
        Paragraph::new(top_lines)
            .style(Style::default().bg(th.panel_bg))
            .wrap(Wrap { trim: true }),
        bands[0],
    );

    // Band 1: Challenger Compact Roster
    let roster_block = Block::default()
        .borders(Borders::TOP)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(th.border_subtle))
        .title(Span::styled(
            format!(
                " {} ",
                tr4(
                    app.locale,
                    "区域挑战者",
                    "區域挑戰者",
                    "Challengers",
                    "対戦相手"
                )
            ),
            Style::default()
                .fg(th.accent_alt)
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        ));
    let roster_inner = roster_block.inner(bands[1]);
    frame.render_widget(roster_block, bands[1]);

    if roster_inner.height > 0 && roster_inner.width > 4 {
        let max_rows = roster_inner.height as usize;
        let mut lines = Vec::new();
        for (idx, ch) in entries.iter().enumerate() {
            if idx + 1 == max_rows && entries.len() > max_rows {
                let more = entries.len() - idx;
                lines.push(Line::from(Span::styled(
                    format!(
                        "  … +{} {}",
                        more,
                        tr4(app.locale, "位牌手", "位牌手", "more", "名")
                    ),
                    Style::default().fg(th.text_dim).bg(th.panel_bg),
                )));
                break;
            }
            let ch_defeated = app.storage.is_challenger_defeated(ch.npc_id());
            let (glyph, g_col) = if !unlocked {
                ("×", th.text_muted)
            } else if ch_defeated {
                ("★", th.positive)
            } else if ch.is_boss() {
                ("★", th.crimson)
            } else {
                ("●", th.accent_alt)
            };
            let stars = if ch.is_boss() {
                "BOSS"
            } else {
                difficulty_stars(ch.difficulty_default(), false)
            };
            let show_stars = roster_inner.width >= 24;
            let name_budget = (roster_inner.width as usize).saturating_sub(if show_stars {
                stars.len() + 5
            } else {
                3
            });
            let mut spans = vec![
                Span::styled(
                    format!("{glyph} "),
                    Style::default()
                        .fg(g_col)
                        .bg(th.panel_bg)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    truncate_ellipsis(ch.display_name(app.locale), name_budget),
                    Style::default()
                        .fg(if !unlocked || ch_defeated {
                            th.text_muted
                        } else {
                            th.text
                        })
                        .bg(th.panel_bg),
                ),
            ];
            if show_stars {
                spans.push(Span::styled(
                    format!(" {stars}"),
                    Style::default()
                        .fg(if ch.is_boss() { th.p2 } else { th.warning })
                        .bg(th.panel_bg),
                ));
            }
            lines.push(Line::from(spans));
        }
        frame.render_widget(
            Paragraph::new(lines).style(Style::default().bg(th.panel_bg)),
            roster_inner,
        );
    }

    // Band 2: Unclaimed First-Win Spoils Preview (with optional 16x16 mini pixel sprite!)
    let mut unclaimed_cards: Vec<CardId> = Vec::new();
    let mut unclaimed_boosters: usize = 0;
    let mut fallback_card: Option<CardId> = None;
    for ch in &entries {
        let kind = if ch.is_boss() {
            CareerUnlockKind::Boss
        } else {
            CareerUnlockKind::Challenger
        };
        let grant = CareerCatalog::embedded().grant_for(kind, ch.npc_id());
        let rid = grant
            .and_then(|g| g.reward_card_id)
            .or_else(|| ch.reward_card_id());
        if fallback_card.is_none() {
            fallback_card = rid;
        }
        if !app.storage.is_challenger_defeated(ch.npc_id()) {
            if let Some(cid) = rid {
                unclaimed_cards.push(cid);
            }
            if let Some(g) = grant {
                unclaimed_boosters += g.booster_cards.len();
            }
        }
    }

    let spoils_block = Block::default()
        .borders(Borders::TOP)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(th.border_subtle))
        .title(Span::styled(
            format!(
                " {} ",
                tr4(
                    app.locale,
                    "未获首胜战利品",
                    "未獲首勝戰利品",
                    "Unclaimed Spoils",
                    "未獲得の初回報酬"
                )
            ),
            Style::default()
                .fg(th.accent)
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        ));
    let spoils_inner = spoils_block.inner(bands[2]);
    frame.render_widget(spoils_block, bands[2]);

    if spoils_inner.height > 0 && spoils_inner.width > 6 {
        let preview_id = unclaimed_cards
            .first()
            .copied()
            .or(fallback_card)
            .unwrap_or(SHADOWBLOOD_QUEEN_CARD_ID);
        let show_mini_sprite = !compact && spoils_inner.height >= 7 && spoils_inner.width >= 28;
        let text_area = if show_mini_sprite {
            let sprite_col_w: u16 = if spoils_inner.width >= 34 { 18 } else { 14 };
            let split = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Length(sprite_col_w), Constraint::Min(12)])
                .split(spoils_inner);
            if let Some(def) = app.card_def(preview_id) {
                let spr = app.sprites.resolve(def);
                let frame_box = Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .style(Style::default().bg(th.card_matte))
                    .border_style(Style::default().fg(if unclaimed_cards.is_empty() {
                        th.positive
                    } else {
                        th.border
                    }));
                let s_inner = frame_box.inner(split[0]);
                frame.render_widget(frame_box, split[0]);
                render_sprite_on_bg(
                    frame.buffer_mut(),
                    s_inner,
                    &spr,
                    SpriteSize::Mini12,
                    app.graphics,
                    BackdropMode::SubtleFrame,
                    Some(th.card_matte),
                    &def.short_name,
                );
            }
            split[1]
        } else {
            spoils_inner
        };

        let cname = app.card_name(preview_id);
        let mut s_lines = Vec::new();
        if unclaimed_cards.is_empty() {
            s_lines.push(Line::from(Span::styled(
                tr4(
                    app.locale,
                    "★ 本区首胜战利品全收集",
                    "★ 本區首勝戰利品全收集",
                    "★ All region rewards claimed",
                    "★ エリア初回報酬コンプ済",
                ),
                Style::default()
                    .fg(th.positive)
                    .bg(th.panel_bg)
                    .add_modifier(Modifier::BOLD),
            )));
            s_lines.push(Line::from(Span::styled(
                truncate_ellipsis(
                    &format!("#{preview_id:03} {cname}"),
                    text_area.width as usize,
                ),
                Style::default().fg(th.text_muted).bg(th.panel_bg),
            )));
        } else {
            s_lines.push(Line::from(Span::styled(
                truncate_ellipsis(
                    &format!("#{preview_id:03} {cname}"),
                    text_area.width as usize,
                ),
                Style::default()
                    .fg(th.border_focus)
                    .bg(th.panel_bg)
                    .add_modifier(Modifier::BOLD),
            )));
            let summary = match app.locale {
                Locale::ZhCn => {
                    if unclaimed_boosters > 0 {
                        format!(
                            "待获首胜卡 {} 张 · 卡包 +{} 张",
                            unclaimed_cards.len(),
                            unclaimed_boosters
                        )
                    } else {
                        format!("待获首胜战利品卡 {} 张", unclaimed_cards.len())
                    }
                }
                Locale::ZhTw => {
                    if unclaimed_boosters > 0 {
                        format!(
                            "待獲首勝卡 {} 張 · 卡包 +{} 張",
                            unclaimed_cards.len(),
                            unclaimed_boosters
                        )
                    } else {
                        format!("待獲首勝戰利品卡 {} 張", unclaimed_cards.len())
                    }
                }
                Locale::En => {
                    if unclaimed_boosters > 0 {
                        format!(
                            "{} card(s) + {} booster left",
                            unclaimed_cards.len(),
                            unclaimed_boosters
                        )
                    } else {
                        format!("{} reward card(s) left", unclaimed_cards.len())
                    }
                }
                Locale::Ja => {
                    if unclaimed_boosters > 0 {
                        format!(
                            "未獲得 {}枚・パック+{}枚",
                            unclaimed_cards.len(),
                            unclaimed_boosters
                        )
                    } else {
                        format!("未獲得報酬カード {}枚", unclaimed_cards.len())
                    }
                }
            };
            s_lines.push(Line::from(Span::styled(
                summary,
                Style::default().fg(th.text_muted).bg(th.panel_bg),
            )));
        }
        frame.render_widget(
            Paragraph::new(s_lines)
                .style(Style::default().bg(th.panel_bg))
                .wrap(Wrap { trim: true }),
            text_area,
        );
    }

    // Band 3: Landmark Activity Callout (Kalm / Shinra-8 / Costa del Sol / Corel)
    if let Some(lm) = node.linked_mode
        && bands[3].height > 0
    {
        let (lm_title, lm_detail) = match lm {
            GaiaLandmarkMode::Tutorial => {
                let done = app.storage.tutorial_completed_count();
                (
                    tr4(
                        app.locale,
                        "★ 地标 · 卡姆新手教学",
                        "★ 地標 · 卡姆新手教學",
                        "★ Landmark · Kalm Tutorial",
                        "★ 名所 · カーム公式教学",
                    ),
                    match app.locale {
                        Locale::ZhCn => {
                            format!("5 步官方微课 · 已掌握 {done}/{TUTORIAL_LESSON_COUNT}")
                        }
                        Locale::ZhTw => {
                            format!("5 步官方微課 · 已掌握 {done}/{TUTORIAL_LESSON_COUNT}")
                        }
                        Locale::En => {
                            format!("5 interactive lessons · {done}/{TUTORIAL_LESSON_COUNT} done")
                        }
                        Locale::Ja => {
                            format!("全5課チュートリアル · {done}/{TUTORIAL_LESSON_COUNT}修了")
                        }
                    },
                )
            }
            GaiaLandmarkMode::Tournament => {
                let champs = app.career_progress.tournament.championships;
                (
                    tr4(
                        app.locale,
                        "★ 地标 · 游轮锦标赛 (5+1)",
                        "★ 地標 · 遊輪錦標賽 (5+1)",
                        "★ Landmark · Cruise Tournament",
                        "★ 名所 · クルーズ大会 (5+1)",
                    ),
                    match app.locale {
                        Locale::ZhCn => format!("第八神罗丸淘汰赛 · 夺冠 {champs} 次"),
                        Locale::ZhTw => format!("第八神羅丸淘汰賽 · 奪冠 {champs} 次"),
                        Locale::En => format!("Shinra-8 5+1 bracket · {champs} title(s)"),
                        Locale::Ja => format!("第八神羅丸トーナメント · 優勝{champs}回"),
                    },
                )
            }
            GaiaLandmarkMode::Carnival => {
                let total_p = PuzzleCatalog::embedded().all().len();
                let cleared_p = PuzzleCatalog::embedded()
                    .all()
                    .iter()
                    .filter(|p| app.storage.is_puzzle_cleared(&p.id))
                    .count();
                (
                    tr4(
                        app.locale,
                        "★ 地标 · 卡牌嘉年华",
                        "★ 地標 · 卡牌嘉年華",
                        "★ Landmark · Card Carnival",
                        "★ 名所 · カードカーニバル",
                    ),
                    match app.locale {
                        Locale::ZhCn => format!("残局解谜挑战 · 已通关 {cleared_p}/{total_p}"),
                        Locale::ZhTw => format!("殘局解謎挑戰 · 已通關 {cleared_p}/{total_p}"),
                        Locale::En => format!("Tactical puzzles · {cleared_p}/{total_p} cleared"),
                        Locale::Ja => format!("詰将棋パズル · {cleared_p}/{total_p}クリア"),
                    },
                )
            }
            GaiaLandmarkMode::GoldSaucer => {
                let gs = GoldSaucerCatalog::embedded();
                let ch_tot = gs.challenges().len();
                let ch_clr = gs
                    .challenges()
                    .iter()
                    .filter(|c| {
                        app.career_progress
                            .gold_saucer
                            .get(&c.id)
                            .is_some_and(|r| r.wins > 0)
                    })
                    .count();
                let sv_tot = gs.survival_challenges().len();
                let sv_clr = gs
                    .survival_challenges()
                    .iter()
                    .filter(|s| {
                        app.career_progress
                            .survival
                            .get(&s.id)
                            .is_some_and(|r| r.clears > 0)
                    })
                    .count();
                (
                    tr4(
                        app.locale,
                        "★ 地标 · 金碟游乐场",
                        "★ 地標 · 金碟遊樂場",
                        "★ Landmark · Gold Saucer",
                        "★ 名所 · ゴールドソーサー",
                    ),
                    match app.locale {
                        Locale::ZhCn => {
                            format!("特殊挑战 {ch_clr}/{ch_tot} · 生存战 {sv_clr}/{sv_tot}")
                        }
                        Locale::ZhTw => {
                            format!("特殊挑戰 {ch_clr}/{ch_tot} · 生存戰 {sv_clr}/{sv_tot}")
                        }
                        Locale::En => {
                            format!("Challenges {ch_clr}/{ch_tot} · Survival {sv_clr}/{sv_tot}")
                        }
                        Locale::Ja => {
                            format!("特別挑戦 {ch_clr}/{ch_tot} · サバイバル {sv_clr}/{sv_tot}")
                        }
                    },
                )
            }
        };

        if bands[3].height >= 3 {
            let lm_block = Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .style(Style::default().bg(th.card_matte).fg(th.text))
                .border_style(Style::default().fg(th.p1))
                .title(Span::styled(
                    format!(" {lm_title} "),
                    Style::default()
                        .fg(th.p1)
                        .bg(th.card_matte)
                        .add_modifier(Modifier::BOLD),
                ));
            let lm_inner = lm_block.inner(bands[3]);
            frame.render_widget(lm_block, bands[3]);
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    lm_detail,
                    Style::default().fg(th.text).bg(th.card_matte),
                )))
                .style(Style::default().bg(th.card_matte))
                .wrap(Wrap { trim: true }),
                lm_inner,
            );
        } else {
            let lines = vec![
                Line::from(Span::styled(
                    truncate_ellipsis(lm_title, bands[3].width as usize),
                    Style::default()
                        .fg(th.p1)
                        .bg(th.panel_bg)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    truncate_ellipsis(&lm_detail, bands[3].width as usize),
                    Style::default().fg(th.text_muted).bg(th.panel_bg),
                )),
            ];
            frame.render_widget(
                Paragraph::new(lines).style(Style::default().bg(th.panel_bg)),
                bands[3],
            );
        }
    }
}

fn render_tour_region_dossier(frame: &mut Frame, app: &mut App, area: Rect) {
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

    app.hit_map.tour_region_tabs.clear();
    app.hit_map.tour_rows.clear();
    app.hit_map.tour_btn_start = None;
    app.hit_map.tour_btn_deck = None;
    app.hit_map.tour_btn_edit_deck = None;

    let total = tour_total_entries();
    let defeated = (0..total)
        .filter_map(tour_entry)
        .filter(|e| app.storage.is_challenger_defeated(e.npc_id()))
        .count();

    // 1. Unified Royal Header + 9-Region & Boss Clickable Inverted Tabs
    let tab_count = tour_tab_count();
    let tabs: Vec<DossierTabItem> = (0..tab_count)
        .map(|idx| {
            let tab_id = tour_tab_id(idx);
            let locked = app.career_mode
                && tab_id != "all"
                && if tab_id == "boss" {
                    !is_boss_unlocked(&app.career_progress)
                } else {
                    !is_region_unlocked(&app.career_progress, tab_id)
                };
            DossierTabItem {
                label: tour_tab_label(idx, app.locale).to_string(),
                active: idx == app.tour_region_idx,
                locked,
                danger: tab_id == "boss",
            }
        })
        .collect();

    let header_spec = DossierHeaderSpec {
        title: tr4(
            app.locale,
            "世界巡回 · 九大区域与黑红女王",
            "世界巡迴 · 九大區域與黑紅女王",
            "WORLD TOUR · 9 REGIONS & BOSS",
            "ワールドツアー · 全9エリア＆ボス",
        ),
        frame_title: tr4(
            app.locale,
            " QUEEN'S BLOOD · 世界巡回 ",
            " QUEEN'S BLOOD · 世界巡迴 ",
            " QUEEN'S BLOOD · World Tour ",
            " QUEEN'S BLOOD · ワールドツアー ",
        ),
        progress_badge: format!("★ {defeated}/{total}"),
        progress_complete: defeated == total,
        extra_spans: Vec::new(),
        show_career_pill: true,
    };

    let tab_rects = render_dossier_header(frame, app, root[0], &header_spec, &tabs, compact);
    for (idx, r) in tab_rects.into_iter().enumerate() {
        if r.width > 0 && r.height > 0 {
            app.hit_map.tour_region_tabs.push((idx, r));
        }
    }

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

    let filtered = app.tour_filtered_indices();
    render_challenger_list(frame, app, body[0], &filtered);
    render_challenger_dossier(frame, app, body[1], &filtered, compact);
    render_status_bar(frame, app, root[2]);
}

fn render_challenger_list(frame: &mut Frame, app: &mut App, area: Rect, filtered: &[usize]) {
    let th = app.theme.palette();
    let rows: Vec<DossierListRow> = filtered
        .iter()
        .filter_map(|&entry_idx| {
            let ch = tour_entry(entry_idx)?;
            let defeated = app.storage.is_challenger_defeated(ch.npc_id());
            let locked = app.career_mode
                && if ch.is_boss() {
                    !is_boss_unlocked(&app.career_progress)
                } else {
                    !is_region_unlocked(&app.career_progress, ch.region())
                };
            let status = if locked {
                DossierRowStatus::Locked
            } else if ch.is_boss() {
                if defeated {
                    DossierRowStatus::Cleared
                } else {
                    DossierRowStatus::Boss
                }
            } else if defeated {
                DossierRowStatus::Cleared
            } else {
                DossierRowStatus::Available
            };
            let tier_tag = if ch.is_boss() {
                "BOSS".to_string()
            } else if ch.keeper() {
                format!("{}★", ch.tier_str().to_ascii_uppercase())
            } else {
                ch.tier_str().to_ascii_uppercase()
            };
            Some(DossierListRow {
                title: ch.display_name(app.locale).to_string(),
                subtitle: tour_region_label(ch.region(), app.locale).to_string(),
                right_badge: tier_tag,
                status,
                right_badge_color: if ch.is_boss() { Some(th.p2) } else { None },
                section_divider: None,
            })
        })
        .collect();

    let title = tour_tab_label(app.tour_region_idx, app.locale);
    let g = app.glyphs();
    let foot = match app.locale {
        Locale::ZhCn => format!("{}区域 · {}切底栏", g.prev_next_tab(), g.focus_bar_key()),
        Locale::ZhTw => format!("{}區域 · {}切底欄", g.prev_next_tab(), g.focus_bar_key()),
        Locale::En => format!("{}Region · {}Bar", g.prev_next_tab(), g.focus_bar_key()),
        Locale::Ja => format!("{}エリア · {}操作欄", g.prev_next_tab(), g.focus_bar_key()),
    };
    let hits = render_dossier_list(
        frame,
        area,
        title,
        &rows,
        app.tour_cursor,
        !app.tour_focus_bar,
        1,
        &th,
        Some(&foot),
    );
    for (row_idx, rect) in hits {
        if let Some(&entry_idx) = filtered.get(row_idx) {
            app.hit_map.tour_rows.push((entry_idx, rect));
        }
    }
}

fn render_challenger_dossier(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    filtered: &[usize],
    compact: bool,
) {
    let Some(&entry_idx) = filtered.get(app.tour_cursor.min(filtered.len().saturating_sub(1)))
    else {
        return;
    };
    let Some(ch) = tour_entry(entry_idx) else {
        return;
    };
    let th = app.theme.palette();
    let defeated = app.storage.is_challenger_defeated(ch.npc_id());
    let locked = app.career_mode
        && if ch.is_boss() {
            !is_boss_unlocked(&app.career_progress)
        } else {
            !is_region_unlocked(&app.career_progress, ch.region())
        };

    let (status_badge, status_color) = if locked {
        (
            tr4(
                app.locale,
                "[× 生涯未解锁]",
                "[× 生涯未解鎖]",
                "[× CAREER LOCKED]",
                "[× 未解放]",
            )
            .to_string(),
            th.negative,
        )
    } else if defeated {
        (
            tr4(
                app.locale,
                "[★ 已击败]",
                "[★ 已擊敗]",
                "[★ DEFEATED]",
                "[★ 撃破済]",
            )
            .to_string(),
            th.positive,
        )
    } else if ch.is_boss() {
        (
            tr4(
                app.locale,
                "[终极 BOSS]",
                "[終極 BOSS]",
                "[FINAL BOSS]",
                "[最終ボス]",
            )
            .to_string(),
            th.p2,
        )
    } else {
        (
            tr4(app.locale, "[可挑战]", "[可挑戰]", "[OPEN]", "[挑戦可]").to_string(),
            th.accent_alt,
        )
    };

    let region_name = tour_region_label(ch.region(), app.locale);
    let unlock_or_boss_alert = if locked {
        let stage_key = if ch.is_boss() {
            BOSS_PROGRESSION_REGION_ID
        } else {
            ch.region()
        };
        CareerCatalog::embedded().region_stage(stage_key).map(|st| {
            let cur_r = app.blood_rank().rank;
            let cur_w = app.career_progress.defeated_challenger_count();
            let txt = match app.locale {
                Locale::ZhCn => format!(
                    "解锁条件：战血 Lv.{} 且击败 {} 位牌手（当前 Lv.{cur_r} · {cur_w} 胜）",
                    st.min_rank, st.min_defeated
                ),
                Locale::ZhTw => format!(
                    "解鎖條件：戰血 Lv.{} 且擊敗 {} 位牌手（目前 Lv.{cur_r} · {cur_w} 勝）",
                    st.min_rank, st.min_defeated
                ),
                Locale::En => format!(
                    "Unlock: Blood Rank Lv.{} & {} wins (now Lv.{cur_r} · {cur_w} wins)",
                    st.min_rank, st.min_defeated
                ),
                Locale::Ja => format!(
                    "解放条件：ランク Lv.{}＆{}勝（現在 Lv.{cur_r}・{cur_w}勝）",
                    st.min_rank, st.min_defeated
                ),
            };
            (txt, th.negative)
        })
    } else if ch.is_boss() {
        Some((
            tr4(
                app.locale,
                "★ 特殊开局：B5 (R2,C5) 预置 #145 黑红女王（Shadowblood Queen）！",
                "★ 特殊開局：B5 (R2,C5) 預置 #145 黑紅女王（Shadowblood Queen）！",
                "★ Boss Setup: #145 Shadowblood Queen pre-placed on B5 (R2,C5)!",
                "★ 特殊開始：B5 (R2,C5) に #145 紅の女王を初期配置！",
            )
            .to_string(),
            th.p2,
        ))
    } else {
        None
    };

    let sig_id = if ch.is_boss() {
        Some(SHADOWBLOOD_QUEEN_CARD_ID)
    } else {
        ch.tactic_cards()
            .first()
            .copied()
            .or_else(|| ch.reward_card_id())
    };
    let banter = if locked {
        None
    } else {
        BanterCatalog::embedded()
            .intro(ch.npc_id(), app.locale)
            .map(str::to_string)
    };

    let identity = DossierIdentitySpec {
        portrait_card_id: sig_id,
        title: ch.display_name(app.locale).to_string(),
        status_badge,
        status_color,
        meta_line: format!("{region_name} · {}", ch.tier_str().to_ascii_uppercase()),
        difficulty_stars: Some(difficulty_stars(ch.difficulty_default(), ch.is_boss())),
        style_tag: Some(format!(
            "{} ({})",
            ch.strategy_name(),
            difficulty_label(ch.difficulty_default(), app.locale)
        )),
        banter_quote: banter,
        alert_line: unlock_or_boss_alert,
        is_boss: ch.is_boss(),
    };

    // Career reward card + region booster info
    let grant_kind = if ch.is_boss() {
        CareerUnlockKind::Boss
    } else {
        CareerUnlockKind::Challenger
    };
    let grant = CareerCatalog::embedded().grant_for(grant_kind, ch.npc_id());
    let reward_card_id = grant
        .and_then(|g| g.reward_card_id)
        .or_else(|| ch.reward_card_id())
        .or(sig_id)
        .unwrap_or(SHADOWBLOOD_QUEEN_CARD_ID);
    let booster_n = grant.map(|g| g.booster_cards.len()).unwrap_or(0);
    let extra_note = match app.locale {
        Locale::ZhCn => {
            if booster_n > 0 {
                format!("+ {region_name}区域卡包 ({booster_n} 张) · 首次击败 +1 战血积分")
            } else {
                "首次击败 +1 战血积分 · 解锁后续区域挑战".to_string()
            }
        }
        Locale::ZhTw => {
            if booster_n > 0 {
                format!("+ {region_name}區域卡包 ({booster_n} 張) · 首次擊敗 +1 戰血積分")
            } else {
                "首次擊敗 +1 戰血積分 · 解鎖後續區域挑戰".to_string()
            }
        }
        Locale::En => {
            if booster_n > 0 {
                format!("+ {region_name} Booster ({booster_n} cards) · +1 Blood Point")
            } else {
                "+1 Blood Hunter Point on first victory".to_string()
            }
        }
        Locale::Ja => {
            if booster_n > 0 {
                format!("+ {region_name}パック ({booster_n}枚) · 初勝利でバウター+1pt")
            } else {
                "初勝利でバウターポイント +1".to_string()
            }
        }
    };
    let reward = DossierRewardSpec::Card {
        section_title: tr4(
            app.locale,
            "首次获胜战利品",
            "首次獲勝戰利品",
            "First-Victory Reward",
            "初回勝利報酬",
        )
        .to_string(),
        card_id: reward_card_id,
        extra_note,
        obtained: defeated,
        status_label: if defeated {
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
        extra_right: format!(
            "[F]{} [A]{}",
            app.menu_first_player.label(app.locale),
            difficulty_label(app.ai_difficulty, app.locale)
        ),
    };

    let start_lbl = if ch.is_boss() {
        tr4(
            app.locale,
            "[Enter] 挑战黑红女王!",
            "[Enter] 挑戰黑紅女王!",
            "[Enter] Challenge Boss!",
            "[Enter] 女王に挑戦!",
        )
    } else {
        tr4(
            app.locale,
            "[Enter] 迎战对手",
            "[Enter] 迎戰對手",
            "[Enter] Start Match",
            "[Enter] 対戦開始",
        )
    };
    let deck_lbl = tr4(
        app.locale,
        "[D] 切换牌组",
        "[D] 切換牌組",
        "[D] Pick Deck",
        "[D] デッキ",
    );
    let edit_lbl = tr4(app.locale, "[E] 编辑", "[E] 編輯", "[E] Edit", "[E] 編集");
    let btns = [
        ButtonSpec::new(start_lbl, if ch.is_boss() { th.p2 } else { th.accent }).enabled(!locked),
        ButtonSpec::new(deck_lbl, th.accent_alt),
        ButtonSpec::new(edit_lbl, th.warning),
    ];

    let panel_title = format!(
        "{} · {}",
        tr4(
            app.locale,
            "挑战者情报",
            "挑戰者情報",
            "Challenger Dossier",
            "対戦相手情報"
        ),
        ch.display_name(app.locale)
    );
    let mid_title = tr4(
        app.locale,
        "牌局情报与对手 15 张卡组",
        "牌局情報與對手 15 張卡組",
        "Match Brief & Opponent 15-Card Deck",
        "戦術メモ・相手15枚デッキ",
    );
    let tactic_text = ch.tactic_text(app.locale).to_string();
    let opp_deck = ch.deck();
    let tactic_cards = ch.tactic_cards();

    let btn_rects = render_dossier_panel(
        frame,
        app,
        area,
        &panel_title,
        &identity,
        mid_title,
        |frame, mid_area, th| {
            let show_tactic_bar = mid_area.height >= 4 && !tactic_text.is_empty();
            let roster_area = if show_tactic_bar {
                let split = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([Constraint::Length(2), Constraint::Min(2)])
                    .split(mid_area);
                let line = Line::from(vec![
                    Span::styled(
                        tr4(app.locale, "战术: ", "戰術: ", "Tactic: ", "戦術: "),
                        Style::default().fg(th.text_dim).bg(th.panel_bg),
                    ),
                    Span::styled(tactic_text, Style::default().fg(th.text).bg(th.panel_bg)),
                ]);
                frame.render_widget(
                    Paragraph::new(line)
                        .style(Style::default().bg(th.panel_bg))
                        .wrap(Wrap { trim: true }),
                    split[0],
                );
                split[1]
            } else {
                mid_area
            };
            render_compact_card_roster(frame, app, roster_area, opp_deck, tactic_cards, th);
        },
        &reward,
        Some(&deck_bar),
        &btns,
        app.tour_btn_cursor.min(2),
        app.tour_focus_bar,
        compact,
    );

    app.hit_map.tour_btn_start = btn_rects.first().copied();
    app.hit_map.tour_btn_deck = btn_rects.get(1).copied();
    app.hit_map.tour_btn_edit_deck = btn_rects.get(2).copied();
}
