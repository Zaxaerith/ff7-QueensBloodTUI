// SPDX-License-Identifier: GPL-3.0-only
//! World Tour screen (33 challengers across 9 regions + Boss Shadowblood Queen):
//! - Directly consumes `qbt_core::ChallengerCatalog::embedded()` (zero duplicate JSON parsing)
//! - Region filter tabs (All, 9 regions, Boss) + defeated `★` progress persisted via `storage.rs`
//! - Opponent dossier with signature card sprite, tactic summary, Boss B5 `#145` rule alert,
//!   15-card opponent deck preview, and player Preset / Custom deck toggle.

use crate::app::{App, difficulty_label};
use crate::renderer::halfblock::{SpriteSize, render_sprite};
use crate::ui::render_status_bar;
use crate::widgets::{cost_short, draw_centered_text, tr, truncate_ellipsis, truncate_width};
use qbt_ai::{BotDifficulty, BotStrategy};
use qbt_core::{
    BOSS_PROGRESSION_REGION_ID, BanterCatalog, BossChallengerDef, CardId, CareerCatalog,
    ChallengerCatalog, ChallengerDef, ChallengerDifficulty, DECK_SIZE, Locale, Rarity,
    SHADOWBLOOD_QUEEN_CARD_ID, is_boss_unlocked, is_region_unlocked,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};
use std::collections::BTreeMap;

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
        tr(locale, "全部", "All")
    } else if let Some(region) = cat.regions().get(idx - 1) {
        region.name(locale)
    } else {
        tr(locale, "终极Boss", "Boss")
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
        return tr(locale, "终极Boss", "Boss");
    }
    ChallengerCatalog::embedded()
        .region(region_id)
        .map(|r| r.name(locale))
        .unwrap_or(region_id)
}

pub fn render_tour(frame: &mut Frame, app: &mut App, area: Rect) {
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

    render_tour_header(frame, app, root[0], defeated, total, compact);

    let left_w: u16 = if area.width >= 132 {
        44
    } else if area.width >= 104 {
        36
    } else {
        30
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

fn render_tour_header(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    defeated: usize,
    total: usize,
    compact: bool,
) {
    let region_tab = tour_tab_label(app.tour_region_idx, app.locale);

    let line = Line::from(vec![
        Span::styled(
            tr(
                app.locale,
                " 世界巡回 · 33 挑战者 + 血之女王 ",
                " WORLD TOUR · 33 CHALLENGERS + BOSS ",
            ),
            Style::default()
                .fg(Color::LightYellow)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("│ ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            format!("★ {defeated}/{total}"),
            Style::default()
                .fg(if defeated == total {
                    Color::LightGreen
                } else {
                    Color::LightCyan
                })
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            format!("[←/→] {region_tab}"),
            Style::default()
                .fg(Color::Magenta)
                .add_modifier(Modifier::BOLD),
        ),
    ]);

    if compact {
        frame.render_widget(Paragraph::new(line), area);
    } else {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(tr(
                app.locale,
                " World Tour · [←/→]区域筛选 [↑/↓]选对手 [D]换出战牌组 [E]编辑 [Enter]开战 [Esc]返回 ",
                " World Tour · [Lt/Rt]Region [Up/Dn]Select [D]Deck [E]Edit [Enter]Battle [Esc]Back ",
            ));
        frame.render_widget(Paragraph::new(line).block(block), area);
    }
}

fn render_challenger_list(frame: &mut Frame, app: &mut App, area: Rect, filtered: &[usize]) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(Color::White))
        .title(format!(
            " {} ({}) ",
            tr(app.locale, "区域与挑战者", "Regions & Challengers"),
            filtered.len()
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 3 || inner.width < 12 {
        return;
    }

    // Region selector strip on top row (centered around current region tab)
    let mut tab_x = inner.x;
    let tab_count = tour_tab_count();
    let start_tab = app.tour_region_idx.saturating_sub(1);
    for offset in 0..tab_count {
        let idx = (start_tab + offset) % tab_count;
        let name = tour_tab_label(idx, app.locale);
        let tab_id = tour_tab_id(idx);
        let tab_locked = app.career_mode
            && tab_id != "all"
            && if tab_id == "boss" {
                !is_boss_unlocked(&app.career_progress)
            } else {
                !is_region_unlocked(&app.career_progress, tab_id)
            };
        let chip = if tab_locked {
            format!(" ×{name} ")
        } else {
            format!(" {name} ")
        };
        let w = (unicode_width::UnicodeWidthStr::width(chip.as_str()) as u16)
            .min(inner.x + inner.width - tab_x);
        if w < 3 {
            break;
        }
        let rect = Rect::new(tab_x, inner.y, w, 1);
        app.hit_map.tour_region_tabs.push((idx, rect));
        let active = idx == app.tour_region_idx;
        let style = if active {
            Style::default()
                .fg(Color::Black)
                .bg(if tab_locked {
                    Color::DarkGray
                } else if tab_id == "boss" {
                    Color::LightRed
                } else {
                    Color::LightYellow
                })
                .add_modifier(Modifier::BOLD)
        } else if tab_locked {
            Style::default().fg(Color::DarkGray)
        } else {
            Style::default().fg(Color::Gray)
        };
        frame
            .buffer_mut()
            .set_string(tab_x, inner.y, truncate_width(&chip, w as usize), style);
        tab_x = tab_x.saturating_add(w + 1);
        if tab_x >= inner.x + inner.width {
            break;
        }
    }

    let list_y = inner.y + 1;
    let visible = inner.height.saturating_sub(1) as usize;
    if visible == 0 || filtered.is_empty() {
        return;
    }

    let cursor = app.tour_cursor.min(filtered.len().saturating_sub(1));
    let scroll = if cursor >= visible {
        cursor + 1 - visible
    } else {
        0
    };

    for (slot, &entry_idx) in filtered.iter().skip(scroll).take(visible).enumerate() {
        let Some(ch) = tour_entry(entry_idx) else {
            continue;
        };
        let y = list_y + slot as u16;
        let row_rect = Rect::new(inner.x, y, inner.width, 1);
        app.hit_map.tour_rows.push((entry_idx, row_rect));

        let selected = scroll + slot == cursor;
        let defeated = app.storage.is_challenger_defeated(ch.npc_id());
        let locked = app.career_mode
            && if ch.is_boss() {
                !is_boss_unlocked(&app.career_progress)
            } else {
                !is_region_unlocked(&app.career_progress, ch.region())
            };
        let mark = if locked {
            "×"
        } else if defeated {
            "★"
        } else {
            "·"
        };
        let cur = if selected { ">" } else { " " };
        let tier_tag = if ch.is_boss() {
            "BOSS".to_string()
        } else {
            ch.tier_str().to_ascii_uppercase()
        };
        let keeper_tag = if ch.keeper() { "!" } else { "" };
        let text = format!(
            "{cur}{mark} [{tier_tag}{keeper_tag}] {}",
            ch.display_name(app.locale)
        );
        let style = if selected {
            Style::default()
                .fg(if locked {
                    Color::Gray
                } else if ch.is_boss() {
                    Color::LightRed
                } else {
                    Color::LightYellow
                })
                .add_modifier(Modifier::BOLD)
        } else if locked {
            Style::default().fg(Color::DarkGray)
        } else if ch.is_boss() {
            Style::default().fg(Color::LightRed)
        } else if defeated {
            Style::default().fg(Color::LightGreen)
        } else {
            Style::default().fg(Color::White)
        };
        frame.buffer_mut().set_string(
            inner.x,
            y,
            truncate_ellipsis(&text, inner.width as usize),
            style,
        );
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
    let defeated = app.storage.is_challenger_defeated(ch.npc_id());

    let outer = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if ch.is_boss() {
            Color::LightRed
        } else {
            Color::DarkGray
        }))
        .title(format!(
            " {} · {} ",
            tr(app.locale, "挑战者情报", "Challenger Dossier"),
            ch.display_name(app.locale)
        ));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    if inner.height < 6 || inner.width < 20 {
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

    // 1. Dossier header + signature card sprite + Career lock & Banter intro
    let region_name = tour_region_label(ch.region(), app.locale);
    let locked = app.career_mode
        && if ch.is_boss() {
            !is_boss_unlocked(&app.career_progress)
        } else {
            !is_region_unlocked(&app.career_progress, ch.region())
        };
    let badge = if locked {
        Span::styled(
            tr(app.locale, " [× 生涯未解锁]", " [× CAREER LOCKED]"),
            Style::default()
                .fg(Color::LightRed)
                .add_modifier(Modifier::BOLD),
        )
    } else if defeated {
        Span::styled(
            tr(app.locale, " [★ 已击败]", " [★ DEFEATED]"),
            Style::default()
                .fg(Color::LightGreen)
                .add_modifier(Modifier::BOLD),
        )
    } else if ch.is_boss() {
        Span::styled(
            tr(app.locale, " [终极 BOSS]", " [FINAL BOSS]"),
            Style::default()
                .fg(Color::LightRed)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            tr(app.locale, " [未击败]", " [UNDEFEATED]"),
            Style::default().fg(Color::DarkGray),
        )
    };

    let mut info = vec![
        Line::from(vec![
            Span::styled(
                ch.display_name(app.locale).to_string(),
                Style::default()
                    .fg(if ch.is_boss() {
                        Color::LightRed
                    } else {
                        Color::LightYellow
                    })
                    .add_modifier(Modifier::BOLD),
            ),
            badge,
        ]),
        Line::from(vec![
            Span::styled(
                format!("{region_name} · {}", ch.tier_str().to_ascii_uppercase()),
                Style::default().fg(Color::LightCyan),
            ),
            Span::styled(" │ ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!(
                    "AI: {} ({})",
                    ch.strategy_name(),
                    difficulty_label(ch.difficulty_default(), app.locale)
                ),
                Style::default().fg(Color::Yellow),
            ),
        ]),
        Line::from(Span::styled(
            ch.tactic_text(app.locale).to_string(),
            Style::default().fg(Color::White),
        )),
    ];
    if locked {
        let stage_key = if ch.is_boss() {
            BOSS_PROGRESSION_REGION_ID
        } else {
            ch.region()
        };
        if let Some(st) = CareerCatalog::embedded().region_stage(stage_key) {
            let cur_r = app.blood_rank().rank;
            let cur_w = app.career_progress.defeated_challenger_count();
            info.push(Line::from(Span::styled(
                match app.locale {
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
                },
                Style::default()
                    .fg(Color::LightRed)
                    .add_modifier(Modifier::BOLD),
            )));
        }
    } else if let Some(quote) = BanterCatalog::embedded().intro(ch.npc_id(), app.locale) {
        info.push(Line::from(Span::styled(
            format!("「{quote}」"),
            Style::default().fg(Color::LightCyan),
        )));
    }
    if ch.is_boss() {
        info.push(Line::from(Span::styled(
            tr(
                app.locale,
                "★ 特殊开局：B5 (R2,C5) 预置 #145 血之女王（Shadowblood Queen）！",
                "★ Boss Setup: #145 Shadowblood Queen pre-placed on B5 (R2,C5)!",
            ),
            Style::default()
                .fg(Color::LightRed)
                .add_modifier(Modifier::BOLD),
        )));
    } else if let Some(reward_id) = ch.reward_card_id() {
        info.push(Line::from(Span::styled(
            format!(
                "{}: #{reward_id:03} {}",
                tr(app.locale, "参考奖品卡", "Reference Card"),
                app.card_name(reward_id)
            ),
            Style::default().fg(Color::Gray),
        )));
    }

    let sig_id = if ch.is_boss() {
        Some(SHADOWBLOOD_QUEEN_CARD_ID)
    } else {
        ch.tactic_cards()
            .first()
            .copied()
            .or_else(|| ch.reward_card_id())
    };
    let sig_card = sig_id.and_then(|id| app.card_def(id));
    if !compact && v[0].width >= 48 && v[0].height >= 7 && sig_card.is_some() {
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

    // 2. Opponent 15-card deck roster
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
        for &id in ch.deck() {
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
            let is_tactic = ch.tactic_cards().contains(&id);
            let tactic_star = if is_tactic {
                "★"
            } else if app.sprites.has_px(id) {
                "●"
            } else {
                "·"
            };
            let text = format!(
                "{tactic_star} ×{count} {:<2} P:{:<2} {}",
                cost_short(def),
                def.power,
                app.card_name(id)
            );
            let style = Style::default().fg(if is_tactic {
                Color::LightYellow
            } else if def.rarity == Rarity::Legendary {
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

    // 3. Player loadout + Battle launch bar (Unified Active Battle Deck)
    let act_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(Color::DarkGray))
        .title(tr(
            app.locale,
            " 出战配置 [D]选择牌组 [E]工坊编辑 [F]先手 [A]难度 ",
            " Battle Setup [D]Pick Deck [E]Edit [F]First [A]Diff ",
        ));
    let a_in = act_block.inner(v[2]);
    frame.render_widget(act_block, v[2]);
    if a_in.height < 2 || a_in.width < 20 {
        return;
    }

    let deck_valid = app.validate_active_deck_for_battle().is_ok();
    let deck_len = app.active_deck_cards().len();
    let deck_label = if deck_valid {
        format!("{} ({deck_len}/{DECK_SIZE})", app.active_deck_label())
    } else if app.career_mode && app.active_deck_is_valid() {
        format!("{} (缺卡!按Z)", app.active_deck_label())
    } else {
        format!("{} ({deck_len}/{DECK_SIZE}!)", app.active_deck_label())
    };

    let info_y = a_in.y;
    let info_line = Line::from(vec![
        Span::styled("[D] ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            truncate_ellipsis(&deck_label, a_in.width.saturating_sub(26) as usize),
            Style::default()
                .fg(if deck_valid {
                    Color::LightCyan
                } else {
                    Color::LightRed
                })
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            format!(
                "[F]{} [A]{}",
                app.menu_first_player.label(app.locale),
                difficulty_label(app.ai_difficulty, app.locale)
            ),
            Style::default().fg(Color::Yellow),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(info_line),
        Rect::new(a_in.x, info_y, a_in.width, 1),
    );

    if a_in.height >= 3 {
        let btn_y = a_in.y + 1;
        let btn_h = a_in.height.saturating_sub(1).min(3);
        let start_w = (a_in.width * 5) / 10;
        let deck_w = (a_in.width * 3) / 10;
        let edit_w = a_in.width.saturating_sub(start_w + deck_w);
        let r_start = Rect::new(a_in.x, btn_y, start_w.saturating_sub(1), btn_h);
        let r_deck = Rect::new(a_in.x + start_w, btn_y, deck_w.saturating_sub(1), btn_h);
        let r_edit = Rect::new(a_in.x + start_w + deck_w, btn_y, edit_w, btn_h);
        app.hit_map.tour_btn_start = Some(r_start);
        app.hit_map.tour_btn_deck = Some(r_deck);
        app.hit_map.tour_btn_edit_deck = Some(r_edit);

        let start_lbl = if ch.is_boss() {
            tr(
                app.locale,
                "[Enter] 挑战血之女王!",
                "[Enter] Challenge Boss!",
            )
        } else {
            tr(
                app.locale,
                "[Enter] 开始巡回对战",
                "[Enter] Start Tour Match",
            )
        };
        let deck_btn_lbl = if r_deck.width >= 15 {
            tr(app.locale, "[D] 换出战牌组", "[D] Pick Deck")
        } else {
            tr(app.locale, "[D] 换牌组", "[D] Deck")
        };
        let edit_btn_lbl = tr(app.locale, "[E] 编辑", "[E] Edit");
        if btn_h >= 3 {
            render_box_btn(
                frame,
                r_start,
                start_lbl,
                BorderType::Double,
                if ch.is_boss() {
                    Color::LightRed
                } else {
                    Color::LightYellow
                },
            );
            render_box_btn(
                frame,
                r_deck,
                deck_btn_lbl,
                BorderType::Rounded,
                Color::LightCyan,
            );
            render_box_btn(
                frame,
                r_edit,
                edit_btn_lbl,
                BorderType::Rounded,
                Color::Yellow,
            );
        } else {
            draw_centered_text(
                frame.buffer_mut(),
                r_start,
                btn_y,
                start_lbl,
                Style::default()
                    .fg(Color::LightYellow)
                    .add_modifier(Modifier::BOLD),
            );
            draw_centered_text(
                frame.buffer_mut(),
                r_deck,
                btn_y,
                deck_btn_lbl,
                Style::default().fg(Color::LightCyan),
            );
            draw_centered_text(
                frame.buffer_mut(),
                r_edit,
                btn_y,
                edit_btn_lbl,
                Style::default().fg(Color::Yellow),
            );
        }
    }
}

fn render_box_btn(
    frame: &mut Frame,
    rect: Rect,
    label: &str,
    border_type: BorderType,
    color: Color,
) {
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
}
