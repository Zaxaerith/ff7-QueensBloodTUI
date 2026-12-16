// SPDX-License-Identifier: GPL-3.0-only
//! World Tour screen (33 challengers across 9 regions + Boss Shadowblood Queen),
//! powered by the shared FF7 Rebirth `widgets/rb_dossier.rs` royal crimson-gold scaffold:
//! - Unified top header with 9-region + Boss clickable inverted tabs
//! - Left full-row highlighted challenger list (`★`/`●`/`×` + tier + scroll indicators)
//! - Right 3-section RB dossier: opponent signature portrait + 4-locale Banter, rules &
//!   15-card roster, first-clear reward card mini pixel preview + booster pack + Blood points
//! - Bottom active deck summary + focusable 3-button `ButtonBar`.

use crate::app::{App, difficulty_label};
use crate::ui::render_status_bar;
use crate::widgets::{
    button_bar::ButtonSpec,
    rb_dossier::{
        DossierDeckBarSpec, DossierHeaderSpec, DossierIdentitySpec, DossierListRow,
        DossierRewardSpec, DossierRowStatus, DossierTabItem, difficulty_stars,
        render_compact_card_roster, render_dossier_header, render_dossier_list,
        render_dossier_panel,
    },
    tr4,
};
use qbt_ai::{BotDifficulty, BotStrategy};
use qbt_core::{
    BOSS_PROGRESSION_REGION_ID, BanterCatalog, BossChallengerDef, CardId, CareerCatalog,
    CareerUnlockKind, ChallengerCatalog, ChallengerDef, ChallengerDifficulty, Locale,
    SHADOWBLOOD_QUEEN_CARD_ID, is_boss_unlocked, is_region_unlocked,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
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
        tr4(locale, "血之女王", "血之女王", "Boss", "ボス")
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

pub fn render_tour(frame: &mut Frame, app: &mut App, area: Rect) {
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
            "世界巡回 · 九大区域与血之女王",
            "世界巡迴 · 九大區域與血之女王",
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
                    "解锁条件：猎血者 Lv.{} 且击败 {} 位牌手（当前 Lv.{cur_r} · {cur_w} 胜）",
                    st.min_rank, st.min_defeated
                ),
                Locale::ZhTw => format!(
                    "解鎖條件：獵血者 Lv.{} 且擊敗 {} 位牌手（目前 Lv.{cur_r} · {cur_w} 勝）",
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
                "★ 特殊开局：B5 (R2,C5) 预置 #145 血之女王（Shadowblood Queen）！",
                "★ 特殊開局：B5 (R2,C5) 預置 #145 血之女王（Shadowblood Queen）！",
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
            "[Enter] 挑战血之女王!",
            "[Enter] 挑戰血之女王!",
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
