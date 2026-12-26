// SPDX-License-Identifier: GPL-3.0-only
//! Royal Booster Pack Opening Ceremony modal (`PackOpeningState` + `render_pack_opening_modal`):
//! - 280ms crimson-gold seal tear intro animation (skipped cleanly under `AnimSpeed::Instant`)
//! - Side-by-side 3-card flip table with automatic pagination (`1/2`, etc.) for packs > 3 cards
//! - Ornate royal card backs, 3D horizontal flip transition (220ms), truecolor `.px v2` Halfblock
//!   portraits, rarity-tinted double borders, and sparkling `★ NEW!` badges
//! - Contract 5 focusable bottom `ButtonBar` (`Flip Current` / `Reveal All` / `Collect Spoils`)
//!   fully driven by `InputAction` (keyboard / gamepad / mouse) with dynamic device icons.

use crate::app::App;
use crate::input::AnimSpeed;
use crate::renderer::halfblock::{SpriteSize, render_sprite_on_bg};
use crate::widgets::{
    button_bar::{ButtonOrientation, ButtonSpec, render_button_bar},
    cost_short, draw_centered_text, tr4, truncate_ellipsis,
};
use qbt_core::{CardId, CardUnlockDelta, Locale, Rarity, localized_rarity};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear},
};
use std::ops::Range;
use std::time::Duration;

pub const PACK_TEAR_MS: u64 = 280;
pub const PACK_FLIP_MS: u64 = 220;
pub const PACK_CARDS_PER_PAGE: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackCardEntry {
    pub card_id: CardId,
    pub is_new: bool,
    pub copies_gained: u8,
    pub revealed: bool,
    pub flip_elapsed_ms: u64,
    pub flip_duration_ms: u64,
}

#[derive(Debug, Clone)]
pub struct PackOpeningState {
    pub title: String,
    pub cards: Vec<PackCardEntry>,
    pub page: usize,
    pub card_cursor: usize,
    pub focus_bar: bool,
    /// Bottom ButtonBar index: 0 = Flip Current, 1 = Reveal All, 2 = Collect Spoils.
    pub btn_cursor: usize,
    pub tear_elapsed_ms: u64,
    pub tear_duration_ms: u64,
}

impl PackOpeningState {
    /// Construct a Royal Booster Pack ceremony from career `CardUnlockDelta` entries.
    /// Under `AnimSpeed::Instant`, skips tear/flip delays and reveals every card immediately
    /// with focus pre-placed on `Collect Spoils` for 1-confirm collection.
    pub fn from_unlocks(
        title: String,
        unlocks: &[CardUnlockDelta],
        speed: AnimSpeed,
    ) -> Option<Self> {
        if unlocks.is_empty() {
            return None;
        }
        let instant = speed == AnimSpeed::Instant;
        let cards: Vec<PackCardEntry> = unlocks
            .iter()
            .map(|d| PackCardEntry {
                card_id: d.card_id,
                is_new: d.is_new_card,
                copies_gained: d.after_copies.saturating_sub(d.before_copies).max(1),
                revealed: instant,
                flip_elapsed_ms: 0,
                flip_duration_ms: 0,
            })
            .collect();
        Some(Self {
            title,
            cards,
            page: 0,
            card_cursor: 0,
            focus_bar: instant,
            btn_cursor: if instant { 2 } else { 0 },
            tear_elapsed_ms: 0,
            tear_duration_ms: if instant {
                0
            } else {
                speed.scale_ms(PACK_TEAR_MS)
            },
        })
    }

    pub fn is_tearing(&self) -> bool {
        self.tear_elapsed_ms < self.tear_duration_ms
    }

    pub fn skip_tear(&mut self) {
        self.tear_elapsed_ms = self.tear_duration_ms;
    }

    pub fn page_count(&self) -> usize {
        self.cards.len().div_ceil(PACK_CARDS_PER_PAGE).max(1)
    }

    pub fn page_range(&self) -> Range<usize> {
        let start = (self.page * PACK_CARDS_PER_PAGE).min(self.cards.len());
        let end = (start + PACK_CARDS_PER_PAGE).min(self.cards.len());
        start..end
    }

    pub fn page_len(&self) -> usize {
        self.page_range().len()
    }

    pub fn active_global_index(&self) -> usize {
        let r = self.page_range();
        if r.is_empty() {
            0
        } else {
            (r.start + self.card_cursor).min(r.end - 1)
        }
    }

    pub fn revealed_count(&self) -> usize {
        self.cards.iter().filter(|c| c.revealed).count()
    }

    pub fn all_revealed(&self) -> bool {
        self.cards.iter().all(|c| c.revealed)
    }

    pub fn clamp_cursor(&mut self) {
        let pc = self.page_count();
        if self.page >= pc {
            self.page = pc - 1;
        }
        let plen = self.page_len();
        if plen == 0 {
            self.card_cursor = 0;
        } else if self.card_cursor >= plen {
            self.card_cursor = plen - 1;
        }
    }

    pub fn next_page(&mut self) {
        let pc = self.page_count();
        if pc > 1 {
            self.page = (self.page + 1) % pc;
            self.card_cursor = 0;
            self.clamp_cursor();
        }
    }

    pub fn prev_page(&mut self) {
        let pc = self.page_count();
        if pc > 1 {
            self.page = (self.page + pc - 1) % pc;
            self.card_cursor = 0;
            self.clamp_cursor();
        }
    }

    pub fn move_card_left(&mut self) {
        if self.card_cursor > 0 {
            self.card_cursor -= 1;
        } else if self.page > 0 {
            self.page -= 1;
            self.card_cursor = self.page_len().saturating_sub(1);
        } else if self.page_count() > 1 {
            self.page = self.page_count() - 1;
            self.card_cursor = self.page_len().saturating_sub(1);
        }
    }

    pub fn move_card_right(&mut self) {
        let plen = self.page_len();
        if self.card_cursor + 1 < plen {
            self.card_cursor += 1;
        } else if self.page + 1 < self.page_count() {
            self.page += 1;
            self.card_cursor = 0;
        } else if self.page_count() > 1 {
            self.page = 0;
            self.card_cursor = 0;
        }
    }

    /// Flip a single card by global index. Returns `true` if it transitioned from face-down to face-up.
    pub fn flip_card(&mut self, global_idx: usize, speed: AnimSpeed) -> bool {
        self.skip_tear();
        let Some(entry) = self.cards.get_mut(global_idx) else {
            return false;
        };
        if entry.revealed {
            return false;
        }
        entry.revealed = true;
        entry.flip_elapsed_ms = 0;
        entry.flip_duration_ms = if speed == AnimSpeed::Instant {
            0
        } else {
            speed.scale_ms(PACK_FLIP_MS)
        };
        if self.all_revealed() {
            self.btn_cursor = 2;
        }
        true
    }

    /// Flip the currently focused card (or advance to the next unrevealed card if current is already open).
    pub fn flip_current(&mut self, speed: AnimSpeed) -> bool {
        self.skip_tear();
        let idx = self.active_global_index();
        if self.flip_card(idx, speed) {
            return true;
        }
        if let Some(next_idx) = self.cards.iter().position(|c| !c.revealed) {
            self.page = next_idx / PACK_CARDS_PER_PAGE;
            self.card_cursor = next_idx % PACK_CARDS_PER_PAGE;
            return self.flip_card(next_idx, speed);
        }
        false
    }

    /// Reveal every card across all pages and focus `Collect Spoils`.
    pub fn reveal_all(&mut self, speed: AnimSpeed) {
        self.skip_tear();
        let dur = if speed == AnimSpeed::Instant {
            0
        } else {
            speed.scale_ms(PACK_FLIP_MS)
        };
        for c in &mut self.cards {
            if !c.revealed {
                c.revealed = true;
                c.flip_elapsed_ms = 0;
                c.flip_duration_ms = dur;
            }
        }
        self.btn_cursor = 2;
    }

    /// Advance tear intro and per-card flip transitions deterministically.
    pub fn tick(&mut self, dt: Duration) {
        let dt_ms = dt.as_millis() as u64;
        if dt_ms == 0 {
            return;
        }
        if self.tear_elapsed_ms < self.tear_duration_ms {
            self.tear_elapsed_ms = (self.tear_elapsed_ms + dt_ms).min(self.tear_duration_ms);
        }
        for c in &mut self.cards {
            if c.revealed && c.flip_elapsed_ms < c.flip_duration_ms {
                c.flip_elapsed_ms = (c.flip_elapsed_ms + dt_ms).min(c.flip_duration_ms);
            }
        }
    }
}

pub fn render_pack_opening_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    app.hit_map.pack_cards.clear();
    app.hit_map.pack_btns.clear();

    let Some(pack) = app.pack_opening.clone() else {
        return;
    };
    let th = app.theme.palette();
    let g = app.glyphs();

    let modal_w = area.width.saturating_sub(2).clamp(52, 88).min(area.width);
    let modal_h = area.height.saturating_sub(2).clamp(18, 30).min(area.height);
    let mx = area.x + area.width.saturating_sub(modal_w) / 2;
    let my = area.y + area.height.saturating_sub(modal_h) / 2;
    let modal = Rect::new(mx, my, modal_w, modal_h);

    frame.render_widget(Clear, modal);
    let title = format!(" ★ {} ", pack.title);
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(th.border_focus))
        .title(truncate_ellipsis(
            &title,
            modal_w.saturating_sub(2) as usize,
        ));
    let inner = outer.inner(modal);
    frame.render_widget(outer, modal);

    if inner.width < 24 || inner.height < 10 {
        return;
    }

    let btn_h: u16 = if inner.height >= 18 { 3 } else { 1 };
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Min(8),
            Constraint::Length(btn_h),
        ])
        .split(inner);

    // Top Ceremony Header + Pagination Indicator
    let rev_n = pack.revealed_count();
    let total_n = pack.cards.len();
    let page_txt = if pack.page_count() > 1 {
        match app.locale {
            Locale::ZhCn => format!(
                "  │  第 {}/{} 页 ({})",
                pack.page + 1,
                pack.page_count(),
                g.prev_next_tab()
            ),
            Locale::ZhTw => format!(
                "  │  第 {}/{} 頁 ({})",
                pack.page + 1,
                pack.page_count(),
                g.prev_next_tab()
            ),
            Locale::En => format!(
                "  │  Page {}/{} ({})",
                pack.page + 1,
                pack.page_count(),
                g.prev_next_tab()
            ),
            Locale::Ja => format!(
                "  │  {}/{} ページ ({})",
                pack.page + 1,
                pack.page_count(),
                g.prev_next_tab()
            ),
        }
    } else {
        String::new()
    };
    let sub_hdr = match app.locale {
        Locale::ZhCn => format!("皇室战利品卡包 · 已翻开 {rev_n}/{total_n} 张{page_txt}"),
        Locale::ZhTw => format!("皇室戰利品卡包 · 已翻開 {rev_n}/{total_n} 張{page_txt}"),
        Locale::En => format!("Royal Booster Spoils · Revealed {rev_n}/{total_n}{page_txt}"),
        Locale::Ja => format!("王室戦利品パック · 開封済 {rev_n}/{total_n} 枚{page_txt}"),
    };
    draw_centered_text(
        frame.buffer_mut(),
        v[0],
        v[0].y,
        &truncate_ellipsis(&sub_hdr, v[0].width as usize),
        Style::default()
            .fg(th.border_focus)
            .add_modifier(Modifier::BOLD),
    );
    let hint_hdr = if pack.is_tearing() {
        tr4(
            app.locale,
            "正在撕开皇室红金封条...",
            "正在撕開皇室紅金封條...",
            "Tearing the royal crimson-gold seal...",
            "王室の紅金シールを開封中...",
        )
    } else if pack.all_revealed() {
        tr4(
            app.locale,
            "★ 全部卡牌已揭晓！按确认收下战利品",
            "★ 全部卡牌已揭曉！按確認收下戰利品",
            "★ All cards revealed! Collect your spoils below",
            "★ 全カード公開！戦利品を受け取ってください",
        )
    } else {
        tr4(
            app.locale,
            "方向键选卡 · 确认翻牌 · ↓/Tab 切底栏",
            "方向鍵選卡 · 確認翻牌 · ↓/Tab 切底欄",
            "Arrows pick card · Confirm flips · Down/Tab for bar",
            "方向キーで選択 · 決定で開封 · ↓/Tab で操作欄",
        )
    };
    draw_centered_text(
        frame.buffer_mut(),
        v[0],
        v[0].y + 1,
        &truncate_ellipsis(hint_hdr, v[0].width as usize),
        Style::default().fg(th.text_muted),
    );

    // Center Stage: Tear Intro OR 3-Card Pedestal
    if pack.is_tearing() {
        render_seal_tear_stage(frame, &pack, v[1], app.locale, &th);
    } else {
        render_card_pedestal(frame, app, &pack, v[1]);
    }

    // Bottom Contract-5 ButtonBar
    let lbl_flip = tr4(
        app.locale,
        "翻开当前卡",
        "翻開當前卡",
        "Flip Card",
        "カードを開く",
    );
    let lbl_all = tr4(
        app.locale,
        "一键全部翻开",
        "一鍵全部翻開",
        "Reveal All",
        "一括オープン",
    );
    let lbl_collect = tr4(
        app.locale,
        "收下战利品",
        "收下戰利品",
        "Collect Spoils",
        "戦利品を受取る",
    );
    let specs = [
        ButtonSpec::new(
            lbl_flip,
            if pack.all_revealed() {
                th.text_dim
            } else {
                th.accent
            },
        ),
        ButtonSpec::new(
            lbl_all,
            if pack.all_revealed() {
                th.text_dim
            } else {
                th.border_focus
            },
        ),
        ButtonSpec::new(
            lbl_collect,
            if pack.all_revealed() {
                th.positive
            } else {
                th.text
            },
        ),
    ];
    let rects = render_button_bar(
        frame,
        v[2],
        &specs,
        pack.btn_cursor.min(2),
        pack.focus_bar,
        ButtonOrientation::Horizontal,
        1,
        &th,
        &g,
    );
    app.hit_map.pack_btns = rects;
}

fn render_seal_tear_stage(
    frame: &mut Frame,
    pack: &PackOpeningState,
    area: Rect,
    locale: Locale,
    th: &crate::theme::ThemePalette,
) {
    let t = if pack.tear_duration_ms == 0 {
        1.0
    } else {
        (pack.tear_elapsed_ms as f64 / pack.tear_duration_ms as f64).clamp(0.0, 1.0)
    };
    let pkt_w = area.width.saturating_sub(6).clamp(24, 38);
    let pkt_h = area.height.saturating_sub(2).clamp(7, 13);
    let px = area.x + area.width.saturating_sub(pkt_w) / 2;
    let py = area.y + area.height.saturating_sub(pkt_h) / 2;
    let pkt = Rect::new(px, py, pkt_w, pkt_h);

    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.card_matte).fg(th.border_focus))
        .border_style(Style::default().fg(th.crimson));
    let inner = blk.inner(pkt);
    frame.render_widget(blk, pkt);
    if inner.width < 10 || inner.height < 3 {
        return;
    }

    let mid_y = inner.y + inner.height / 2;
    let gap = ((inner.width as f64) * t * 0.72).round() as usize;
    let side = (inner.width as usize).saturating_sub(gap) / 2;
    let seal_line = format!(
        "{}{}{}",
        "═".repeat(side),
        " ".repeat(gap),
        "═".repeat(side)
    );
    draw_centered_text(
        frame.buffer_mut(),
        inner,
        mid_y.saturating_sub(1),
        tr4(
            locale,
            "★ QUEEN'S BLOOD BOOSTER ★",
            "★ QUEEN'S BLOOD BOOSTER ★",
            "★ QUEEN'S BLOOD BOOSTER ★",
            "★ QUEEN'S BLOOD BOOSTER ★",
        ),
        Style::default()
            .fg(th.border_focus)
            .add_modifier(Modifier::BOLD),
    );
    draw_centered_text(
        frame.buffer_mut(),
        inner,
        mid_y,
        &seal_line,
        Style::default().fg(th.crimson).add_modifier(Modifier::BOLD),
    );
    if inner.height >= 5 {
        draw_centered_text(
            frame.buffer_mut(),
            inner,
            mid_y + 1,
            tr4(
                locale,
                "封条开启中...",
                "封條開啟中...",
                "Breaking Seal...",
                "封印解除中...",
            ),
            Style::default().fg(th.text),
        );
    }
}

fn render_card_pedestal(frame: &mut Frame, app: &mut App, pack: &PackOpeningState, area: Rect) {
    let range = pack.page_range();
    let count = range.len();
    if count == 0 || area.width < 18 || area.height < 7 {
        return;
    }
    let gap: u16 = if area.width >= 60 { 2 } else { 1 };
    let card_w =
        ((area.width.saturating_sub(gap * (count as u16 - 1))) / count as u16).clamp(14, 26);
    let total_w = card_w * count as u16 + gap * (count as u16 - 1);
    let start_x = area.x + area.width.saturating_sub(total_w) / 2;
    let card_h = area.height.min(18);
    let start_y = area.y + area.height.saturating_sub(card_h) / 2;

    let th = app.theme.palette();

    for (local_i, global_i) in range.enumerate() {
        let entry = &pack.cards[global_i];
        let full_rect = Rect::new(
            start_x + (local_i as u16) * (card_w + gap),
            start_y,
            card_w,
            card_h,
        );
        app.hit_map.pack_cards.push((global_i, full_rect));

        let focused = !pack.focus_bar && pack.card_cursor == local_i;

        // 3D horizontal narrow -> expand flip transition while flipping
        let draw_rect = if entry.revealed
            && entry.flip_duration_ms > 0
            && entry.flip_elapsed_ms < entry.flip_duration_ms
        {
            let p = (entry.flip_elapsed_ms as f64 / entry.flip_duration_ms as f64).clamp(0.0, 1.0);
            let scale = ((p - 0.5).abs() * 2.0).max(0.28);
            let w = ((full_rect.width as f64 * scale).round() as u16).clamp(6, full_rect.width);
            let x = full_rect.x + full_rect.width.saturating_sub(w) / 2;
            Rect::new(x, full_rect.y, w, full_rect.height)
        } else {
            full_rect
        };

        let show_front = entry.revealed
            && (entry.flip_duration_ms == 0 || entry.flip_elapsed_ms * 2 >= entry.flip_duration_ms);

        if !show_front {
            render_royal_card_back(frame, draw_rect, focused, local_i, app.locale, &th);
            continue;
        }

        let Some(def) = app.card_def(entry.card_id) else {
            continue;
        };
        let border_col = if focused {
            th.border_focus
        } else {
            match def.rarity {
                Rarity::Legendary => th.border_focus,
                Rarity::Standard => th.p1,
                Rarity::Token => th.accent_alt,
            }
        };
        let title_tag = if entry.is_new {
            " ★ NEW! "
        } else {
            " ★ SPOIL "
        };
        let blk = Block::default()
            .borders(Borders::ALL)
            .border_type(if focused || def.rarity == Rarity::Legendary {
                BorderType::Double
            } else {
                BorderType::Rounded
            })
            .style(Style::default().bg(th.card_matte).fg(th.text))
            .border_style(Style::default().fg(border_col))
            .title(truncate_ellipsis(
                title_tag,
                draw_rect.width.saturating_sub(2) as usize,
            ));
        let inner = blk.inner(draw_rect);
        frame.render_widget(blk, draw_rect);
        if inner.width < 4 || inner.height < 4 {
            continue;
        }

        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Min(3),
                Constraint::Length(2.min(inner.height.saturating_sub(4))),
            ])
            .split(inner);

        // Top stats line: cost badge + power + copies
        let top_line = Line::from(vec![
            Span::styled(
                format!("{} ", cost_short(def)),
                Style::default()
                    .fg(th.border_focus)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("PWR {}", def.power),
                Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" ×{}", entry.copies_gained),
                Style::default().fg(th.positive),
            ),
        ]);
        frame
            .buffer_mut()
            .set_line(rows[0].x, rows[0].y, &top_line, rows[0].width);

        // Center pixel portrait (strictly clipped by Wave 21A halfblock guard!)
        let spr = app.sprites.resolve(def);
        let sprite_size = if rows[1].width >= 18 && rows[1].height >= 9 {
            SpriteSize::Detail24
        } else {
            SpriteSize::Mini12
        };
        render_sprite_on_bg(
            frame.buffer_mut(),
            rows[1],
            &spr,
            sprite_size,
            app.graphics,
            app.backdrop,
            Some(th.card_matte),
            &def.name,
        );

        // Bottom nameplate + rarity
        if rows[2].height >= 1 {
            let cname = app.card_name(def.id);
            draw_centered_text(
                frame.buffer_mut(),
                rows[2],
                rows[2].y,
                &truncate_ellipsis(&cname, rows[2].width as usize),
                Style::default()
                    .fg(if def.rarity == Rarity::Legendary {
                        th.border_focus
                    } else {
                        th.text
                    })
                    .add_modifier(Modifier::BOLD),
            );
        }
        if rows[2].height >= 2 {
            let rar = format!(
                "#{:03} · {}",
                def.id,
                localized_rarity(def.rarity, app.locale)
            );
            draw_centered_text(
                frame.buffer_mut(),
                rows[2],
                rows[2].y + 1,
                &truncate_ellipsis(&rar, rows[2].width as usize),
                Style::default().fg(th.text_muted),
            );
        }
    }
}

fn render_royal_card_back(
    frame: &mut Frame,
    rect: Rect,
    focused: bool,
    slot_idx: usize,
    locale: Locale,
    th: &crate::theme::ThemePalette,
) {
    let border_col = if focused { th.border_focus } else { th.crimson };
    let title = if focused {
        format!(" ▸ #{} ", slot_idx + 1)
    } else {
        format!(" #{} ", slot_idx + 1)
    };
    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(if focused {
            BorderType::Double
        } else {
            BorderType::Rounded
        })
        .style(Style::default().bg(th.card_matte).fg(th.crimson))
        .border_style(Style::default().fg(border_col))
        .title(title);
    let inner = blk.inner(rect);
    frame.render_widget(blk, rect);
    if inner.width < 4 || inner.height < 3 {
        return;
    }
    let mid_y = inner.y + inner.height / 2;
    let ornament = "═".repeat((inner.width as usize).saturating_sub(2).min(10));
    if inner.height >= 5 {
        draw_centered_text(
            frame.buffer_mut(),
            inner,
            mid_y.saturating_sub(2),
            &ornament,
            Style::default().fg(th.crimson),
        );
    }
    draw_centered_text(
        frame.buffer_mut(),
        inner,
        mid_y.saturating_sub(1),
        "★ Q · B ★",
        Style::default()
            .fg(if focused { th.border_focus } else { th.accent })
            .add_modifier(Modifier::BOLD),
    );
    draw_centered_text(
        frame.buffer_mut(),
        inner,
        mid_y,
        tr4(locale, "点击翻牌", "點擊翻牌", "FLIP CARD", "カード開封"),
        Style::default().fg(if focused { th.text } else { th.text_muted }),
    );
    if inner.height >= 5 {
        draw_centered_text(
            frame.buffer_mut(),
            inner,
            mid_y + 1,
            &ornament,
            Style::default().fg(th.crimson),
        );
    }
}
