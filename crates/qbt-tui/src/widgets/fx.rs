// SPDX-License-Identifier: GPL-3.0-only
//! Pure-Rust Ratatui Buffer post-processing VFX & reactive battle chatter (`BattleFxState`):
//! - Floating power deltas (`+3↑` / `-2↓` / `✕`) drifting above impacted tiles (550ms)
//! - Card destroy dissolve/spark burst using safe width-1 block glyphs (`▀▄▖▗▘▝·`) (220ms)
//! - Legendary / Boss micro screen-shake (±1 col visual post-process) & gold/crimson border aura (140ms)
//! - Chain combo badge (`★ 连锁 ×N!` / `★ CHAIN ×N!`) when a single play triggers >= 3 chain events
//! - Ease-out rolling score helper (`ease_out_i64`) for end-of-match L1 -> L2 -> L3 tallying
//! - Non-blocking in-match opponent reactive banter bubble (2400ms) with 4-locale personality lines.
//!
//! Strictly visual and read-only: NEVER mutates `qbt-core` rules or `BoardGeometry` cell rects
//! (Contract 4 uniform 3x5 geometry preserved 100%).

use crate::input::AnimSpeed;
use crate::theme::ThemePalette;
use crate::widgets::{draw_centered_text, tr4, truncate_width};
use qbt_core::{
    BanterCatalog, COLS, CardDef, EventType, Locale, ROWS, Rarity, RuleEvent,
    SHADOWBLOOD_QUEEN_CARD_ID,
};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
};
use std::time::Duration;
use unicode_width::UnicodeWidthStr;

pub const FLOAT_DELTA_MS: u64 = 550;
pub const DESTROY_BURST_MS: u64 = 220;
pub const LEGENDARY_SHAKE_MS: u64 = 140;
pub const CHAIN_BADGE_MS: u64 = 900;
pub const REACTIVE_BANTER_MS: u64 = 2400;
pub const CHAIN_MIN_EVENTS: usize = 3;

/// Width-1 Windows-Terminal-safe spark glyphs (zero banned symbols).
const SPARK_GLYPHS: [&str; 7] = ["▀", "▄", "▖", "▗", "▘", "▝", "·"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatingDeltaKind {
    Enhance(i64),
    Enfeeble(i64),
    Destroy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FloatingDelta {
    pub row: usize,
    pub col: usize,
    pub kind: FloatingDeltaKind,
    pub elapsed_ms: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestroyBurst {
    pub row: usize,
    pub col: usize,
    pub elapsed_ms: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardShake {
    pub elapsed_ms: u64,
    pub duration_ms: u64,
    pub crimson_boss: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainBadge {
    pub count: usize,
    pub elapsed_ms: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BanterTrigger {
    PlayerBigChain(usize),
    OpponentAceDestroyed,
    OpponentAcePlayed,
    ClutchFinalTurns,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BanterAura {
    GoldConfidence,
    CrimsonShock,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReactiveBanter {
    pub speaker: String,
    pub text: String,
    pub trigger: BanterTrigger,
    pub aura: BanterAura,
    pub elapsed_ms: u64,
    pub duration_ms: u64,
}

/// Self-contained tabletop visual effects & reactive banter state.
#[derive(Debug, Clone, Default)]
pub struct BattleFxState {
    pub floats: Vec<FloatingDelta>,
    pub bursts: Vec<DestroyBurst>,
    pub shake: Option<BoardShake>,
    pub chain_badge: Option<ChainBadge>,
    pub banter: Option<ReactiveBanter>,
    pub last_chain_count: usize,
}

impl BattleFxState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.floats.clear();
        self.bursts.clear();
        self.shake = None;
        self.chain_badge = None;
        self.banter = None;
        self.last_chain_count = 0;
    }

    pub fn has_active_combat_fx(&self) -> bool {
        !self.floats.is_empty()
            || !self.bursts.is_empty()
            || self.shake.is_some()
            || self.chain_badge.is_some()
    }

    pub fn active_banter(&self) -> Option<&ReactiveBanter> {
        self.banter.as_ref()
    }

    /// Advance all active visual timers and prune expired effects deterministically.
    pub fn tick(&mut self, dt: Duration) {
        let dt_ms = dt.as_millis() as u64;
        if dt_ms == 0 {
            return;
        }
        for f in &mut self.floats {
            f.elapsed_ms = f.elapsed_ms.saturating_add(dt_ms);
        }
        self.floats.retain(|f| f.elapsed_ms < f.duration_ms);

        for b in &mut self.bursts {
            b.elapsed_ms = b.elapsed_ms.saturating_add(dt_ms);
        }
        self.bursts.retain(|b| b.elapsed_ms < b.duration_ms);

        if let Some(ref mut s) = self.shake {
            s.elapsed_ms = s.elapsed_ms.saturating_add(dt_ms);
            if s.elapsed_ms >= s.duration_ms {
                self.shake = None;
            }
        }

        if let Some(ref mut c) = self.chain_badge {
            c.elapsed_ms = c.elapsed_ms.saturating_add(dt_ms);
            if c.elapsed_ms >= c.duration_ms {
                self.chain_badge = None;
            }
        }

        if let Some(ref mut b) = self.banter {
            b.elapsed_ms = b.elapsed_ms.saturating_add(dt_ms);
            if b.elapsed_ms >= b.duration_ms {
                self.banter = None;
            }
        }
    }

    /// Ingest a single card play's `RuleEvent` slice and spawn visual FX (skipped cleanly under
    /// `AnimSpeed::Instant`). Always returns the computed chain event count for gameplay triggers.
    pub fn on_play_events(
        &mut self,
        events: &[RuleEvent],
        played_card: Option<&CardDef>,
        speed: AnimSpeed,
    ) -> usize {
        let mut chain_count = 0usize;
        let mut cell_deltas: [[i64; COLS]; ROWS] = [[0; COLS]; ROWS];
        let mut cell_destroyed: [[bool; COLS]; ROWS] = [[false; COLS]; ROWS];

        for ev in events {
            match ev.kind {
                EventType::PowerChanged | EventType::DerivedPowerChanged => {
                    let delta = ev.amount.unwrap_or(0);
                    if delta != 0 {
                        chain_count += 1;
                        if let (Some(r), Some(c)) = (ev.row, ev.col)
                            && r < ROWS
                            && c < COLS
                        {
                            cell_deltas[r][c] += delta;
                        }
                    }
                }
                EventType::CardEnhanced => {
                    let delta = ev.amount.unwrap_or(1).max(1);
                    chain_count += 1;
                    if let (Some(r), Some(c)) = (ev.row, ev.col)
                        && r < ROWS
                        && c < COLS
                    {
                        cell_deltas[r][c] += delta;
                    }
                }
                EventType::CardEnfeebled => {
                    let delta = ev.amount.unwrap_or(-1).min(-1);
                    chain_count += 1;
                    if let (Some(r), Some(c)) = (ev.row, ev.col)
                        && r < ROWS
                        && c < COLS
                    {
                        cell_deltas[r][c] += delta;
                    }
                }
                EventType::CardDestroyed => {
                    chain_count += 1;
                    if let (Some(r), Some(c)) = (ev.row, ev.col)
                        && r < ROWS
                        && c < COLS
                    {
                        cell_destroyed[r][c] = true;
                    }
                }
                EventType::CardSpawned => {
                    chain_count += 1;
                }
                _ => {}
            }
        }

        self.last_chain_count = chain_count;

        if speed == AnimSpeed::Instant {
            return chain_count;
        }

        let float_ms = speed.scale_ms(FLOAT_DELTA_MS);
        let burst_ms = speed.scale_ms(DESTROY_BURST_MS);

        for r in 0..ROWS {
            for c in 0..COLS {
                if cell_destroyed[r][c] {
                    if burst_ms > 0 {
                        self.bursts.push(DestroyBurst {
                            row: r,
                            col: c,
                            elapsed_ms: 0,
                            duration_ms: burst_ms,
                        });
                    }
                    if float_ms > 0 {
                        self.floats.push(FloatingDelta {
                            row: r,
                            col: c,
                            kind: FloatingDeltaKind::Destroy,
                            elapsed_ms: 0,
                            duration_ms: float_ms,
                        });
                    }
                } else if cell_deltas[r][c] != 0 && float_ms > 0 {
                    let delta = cell_deltas[r][c];
                    let kind = if delta > 0 {
                        FloatingDeltaKind::Enhance(delta)
                    } else {
                        FloatingDeltaKind::Enfeeble(delta)
                    };
                    self.floats.push(FloatingDelta {
                        row: r,
                        col: c,
                        kind,
                        elapsed_ms: 0,
                        duration_ms: float_ms,
                    });
                }
            }
        }

        if let Some(card) = played_card
            && (card.rarity == Rarity::Legendary || card.id == SHADOWBLOOD_QUEEN_CARD_ID)
        {
            let shake_ms = speed.scale_ms(LEGENDARY_SHAKE_MS);
            if shake_ms > 0 {
                self.shake = Some(BoardShake {
                    elapsed_ms: 0,
                    duration_ms: shake_ms,
                    crimson_boss: card.id == SHADOWBLOOD_QUEEN_CARD_ID,
                });
            }
        }

        if chain_count >= CHAIN_MIN_EVENTS {
            let badge_ms = speed.scale_ms(CHAIN_BADGE_MS);
            if badge_ms > 0 {
                self.chain_badge = Some(ChainBadge {
                    count: chain_count,
                    elapsed_ms: 0,
                    duration_ms: badge_ms,
                });
            }
        }

        chain_count
    }

    /// Spawn a non-blocking 2.4s in-match opponent reactive banter bubble.
    pub fn trigger_banter(
        &mut self,
        speaker: String,
        text: String,
        trigger: BanterTrigger,
        aura: BanterAura,
    ) {
        if text.trim().is_empty() {
            return;
        }
        self.banter = Some(ReactiveBanter {
            speaker,
            text,
            trigger,
            aura,
            elapsed_ms: 0,
            duration_ms: REACTIVE_BANTER_MS,
        });
    }

    /// Restrained micro screen-shake horizontal offset in terminal columns (`-1`, `0`, or `+1`).
    /// Strictly returns `0` once the shake window ends.
    pub fn shake_offset_x(&self) -> i16 {
        let Some(ref s) = self.shake else {
            return 0;
        };
        if s.duration_ms == 0 || s.elapsed_ms >= s.duration_ms {
            return 0;
        }
        let progress = (s.elapsed_ms as f64) / (s.duration_ms as f64);
        if progress < 0.28 {
            1
        } else if progress < 0.58 {
            -1
        } else if progress < 0.82 {
            1
        } else {
            0
        }
    }

    /// Pulsing outer board aura accent color during a Legendary or Boss card drop.
    pub fn shake_aura_color(&self, th: &ThemePalette) -> Option<Color> {
        let s = self.shake.as_ref()?;
        if s.duration_ms == 0 || s.elapsed_ms >= s.duration_ms {
            return None;
        }
        if s.crimson_boss {
            Some(th.crimson)
        } else {
            Some(th.border_focus)
        }
    }
}

/// Smooth cubic ease-out integer interpolation for end-of-match rolling lane & total scores.
/// Guarantees exact `from` at `progress <= 0.0` and exact `to` at `progress >= 1.0`.
pub fn ease_out_i64(from: i64, to: i64, progress: f64) -> i64 {
    if progress <= 0.0 {
        return from;
    }
    if progress >= 1.0 {
        return to;
    }
    let inv = 1.0 - progress;
    let eased = 1.0 - inv * inv * inv;
    let delta = (to - from) as f64 * eased;
    from + delta.round() as i64
}

/// Apply all active post-process battle VFX directly onto the Ratatui `Buffer` inside `board_area`.
/// Never alters `board_cells` geometry and strictly clips every cell write to `board_area`.
pub fn render_board_fx_postprocess(
    buf: &mut Buffer,
    board_area: Rect,
    board_cells: &[[Rect; COLS]; ROWS],
    fx: &BattleFxState,
    locale: Locale,
    th: &ThemePalette,
) {
    if !fx.has_active_combat_fx() {
        return;
    }
    let clip = board_area.intersection(*buf.area());
    if clip.width < 4 || clip.height < 4 {
        return;
    }

    // 1. Legendary / Boss micro screen-shake (±1 col visual inner shift) + golden/crimson border aura
    if let Some(aura_color) = fx.shake_aura_color(th) {
        let shift = fx.shake_offset_x();
        if shift != 0 && clip.width > 4 && clip.height > 2 {
            let x0 = clip.x + 1;
            let x1 = clip.x + clip.width - 1;
            let y0 = clip.y + 1;
            let y1 = clip.y + clip.height - 1;
            for y in y0..y1 {
                if shift > 0 {
                    for x in ((x0 + 1)..x1).rev() {
                        let prev = buf[(x - 1, y)].clone();
                        buf[(x, y)] = prev;
                    }
                    buf[(x0, y)]
                        .set_symbol(" ")
                        .set_style(Style::default().bg(th.panel_bg));
                } else {
                    for x in x0..(x1 - 1) {
                        let next = buf[(x + 1, y)].clone();
                        buf[(x, y)] = next;
                    }
                    buf[(x1 - 1, y)]
                        .set_symbol(" ")
                        .set_style(Style::default().bg(th.panel_bg));
                }
            }
        }
        // Paint shimmering gold/crimson pulse along outer border of board_area
        let pulse_style = Style::default().fg(aura_color).add_modifier(Modifier::BOLD);
        for x in clip.x..(clip.x + clip.width) {
            buf[(x, clip.y)].set_style(pulse_style);
            buf[(x, clip.y + clip.height - 1)].set_style(pulse_style);
        }
        for y in clip.y..(clip.y + clip.height) {
            buf[(clip.x, y)].set_style(pulse_style);
            buf[(clip.x + clip.width - 1, y)].set_style(pulse_style);
        }
    }

    // 2. Card destroy dissolve / spark bursts (safe width-1 block glyphs clipped to each tile)
    for burst in &fx.bursts {
        if burst.row >= ROWS || burst.col >= COLS || burst.duration_ms == 0 {
            continue;
        }
        let tile = board_cells[burst.row][burst.col].intersection(clip);
        if tile.width < 3 || tile.height < 2 {
            continue;
        }
        let t = (burst.elapsed_ms as f64 / burst.duration_ms as f64).clamp(0.0, 1.0);
        let cx = tile.x as f64 + (tile.width as f64 - 1.0) * 0.5;
        let cy = tile.y as f64 + (tile.height as f64 - 1.0) * 0.5;
        let max_rx = (tile.width as f64 * 0.45).max(1.0);
        let max_ry = (tile.height as f64 * 0.42).max(1.0);

        let dirs: [(f64, f64); 6] = [
            (-1.0, -0.8),
            (0.0, -1.0),
            (1.0, -0.8),
            (-1.0, 0.8),
            (0.0, 1.0),
            (1.0, 0.8),
        ];
        let spark_color = if t < 0.38 {
            th.border_focus
        } else if t < 0.72 {
            th.crimson
        } else {
            th.text_muted
        };
        let spark_style = Style::default()
            .fg(spark_color)
            .bg(th.panel_bg)
            .add_modifier(Modifier::BOLD);

        for (i, &(dx, dy)) in dirs.iter().enumerate() {
            let sx = (cx + dx * max_rx * t).round() as i32;
            let sy = (cy + dy * max_ry * t).round() as i32;
            if sx >= tile.x as i32
                && sx < (tile.x + tile.width) as i32
                && sy >= tile.y as i32
                && sy < (tile.y + tile.height) as i32
            {
                let glyph = if t > 0.78 {
                    "·"
                } else {
                    SPARK_GLYPHS[(i + (burst.elapsed_ms as usize / 45)) % SPARK_GLYPHS.len()]
                };
                buf[(sx as u16, sy as u16)]
                    .set_symbol(glyph)
                    .set_style(spark_style);
            }
        }
    }

    // 3. Floating power deltas drifting smoothly upward inside/above each impacted tile
    for fl in &fx.floats {
        if fl.row >= ROWS || fl.col >= COLS || fl.duration_ms == 0 {
            continue;
        }
        let tile = board_cells[fl.row][fl.col].intersection(clip);
        if tile.width < 3 || tile.height == 0 {
            continue;
        }
        let t = (fl.elapsed_ms as f64 / fl.duration_ms as f64).clamp(0.0, 1.0);
        let drift_up: u16 = if t > 0.45 { 1 } else { 0 };
        let base_y = tile.y.saturating_add(1).min(tile.y + tile.height - 1);
        let draw_y = base_y.saturating_sub(drift_up).max(clip.y);

        let (label, fg) = match fl.kind {
            FloatingDeltaKind::Enhance(d) if d >= 3 => (format!(" +{d}↑ "), th.positive),
            FloatingDeltaKind::Enhance(d) => (format!(" +{d}↑ "), th.p1),
            FloatingDeltaKind::Enfeeble(d) => (format!(" {d}↓ "), th.negative),
            FloatingDeltaKind::Destroy => {
                let flash = (fl.elapsed_ms / 80).is_multiple_of(2);
                (
                    " ✕ ".to_string(),
                    if flash { th.crimson } else { th.border_focus },
                )
            }
        };
        let clipped = truncate_width(&label, tile.width as usize);
        let lw = clipped.width() as u16;
        let draw_x = tile.x + tile.width.saturating_sub(lw) / 2;
        if draw_y >= clip.y && draw_y < clip.y + clip.height && draw_x + lw <= clip.x + clip.width {
            buf.set_string(
                draw_x,
                draw_y,
                &clipped,
                Style::default()
                    .fg(fg)
                    .bg(th.bg)
                    .add_modifier(Modifier::BOLD),
            );
        }
    }

    // 4. Chain combo badge centered near top of board (`★ 连锁 ×N!` / `★ CHAIN ×N!`)
    if let Some(ref chain) = fx.chain_badge {
        let label = match locale {
            Locale::ZhCn => format!(" ★ 连锁 ×{}! ", chain.count),
            Locale::ZhTw => format!(" ★ 連鎖 ×{}! ", chain.count),
            Locale::En => format!(" ★ CHAIN ×{}! ", chain.count),
            Locale::Ja => format!(" ★ チェイン ×{}! ", chain.count),
        };
        let badge_w = (label.width() as u16 + 4).min(clip.width.saturating_sub(2));
        if badge_w >= 10 && clip.height >= 5 {
            let bx = clip.x + clip.width.saturating_sub(badge_w) / 2;
            let by = clip.y + 1;
            let badge_rect = Rect::new(bx, by, badge_w, 3.min(clip.height - 2));
            let flash_gold = (chain.elapsed_ms / 110).is_multiple_of(2);
            let border_fg = if flash_gold {
                th.border_focus
            } else {
                th.crimson
            };
            // Paint crisp double-line pill without disturbing outer board layout
            let bg_style = Style::default().bg(th.bg).fg(border_fg);
            for y in badge_rect.y..(badge_rect.y + badge_rect.height) {
                for x in badge_rect.x..(badge_rect.x + badge_rect.width) {
                    buf[(x, y)].set_symbol(" ").set_style(bg_style);
                }
            }
            if badge_rect.height >= 3 {
                let top_x = badge_rect.x;
                let bot_y = badge_rect.y + 2;
                let right_x = badge_rect.x + badge_rect.width - 1;
                buf[(top_x, badge_rect.y)]
                    .set_symbol("╔")
                    .set_style(bg_style);
                buf[(right_x, badge_rect.y)]
                    .set_symbol("╗")
                    .set_style(bg_style);
                buf[(top_x, bot_y)].set_symbol("╚").set_style(bg_style);
                buf[(right_x, bot_y)].set_symbol("╝").set_style(bg_style);
                buf[(top_x, badge_rect.y + 1)]
                    .set_symbol("║")
                    .set_style(bg_style);
                buf[(right_x, badge_rect.y + 1)]
                    .set_symbol("║")
                    .set_style(bg_style);
                for x in (top_x + 1)..right_x {
                    buf[(x, badge_rect.y)].set_symbol("═").set_style(bg_style);
                    buf[(x, bot_y)].set_symbol("═").set_style(bg_style);
                }
                let inner_badge = Rect::new(top_x + 1, badge_rect.y + 1, badge_rect.width - 2, 1);
                draw_centered_text(
                    buf,
                    inner_badge,
                    inner_badge.y,
                    &label,
                    Style::default()
                        .fg(th.border_focus)
                        .bg(th.bg)
                        .add_modifier(Modifier::BOLD),
                );
            } else {
                draw_centered_text(
                    buf,
                    badge_rect,
                    badge_rect.y,
                    &label,
                    Style::default()
                        .fg(th.border_focus)
                        .bg(th.bg)
                        .add_modifier(Modifier::BOLD),
                );
            }
        }
    }
}

/// Generate a crisp 4-locale in-match reactive opponent quote tailored to the opponent identity
/// (reusing `BanterCatalog::embedded()` presence and distinct personality archetypes).
pub fn compose_reactive_banter(
    npc_id: Option<&str>,
    trigger: BanterTrigger,
    locale: Locale,
) -> (String, BanterAura) {
    let aura = match trigger {
        BanterTrigger::OpponentAcePlayed => BanterAura::GoldConfidence,
        BanterTrigger::PlayerBigChain(_)
        | BanterTrigger::OpponentAceDestroyed
        | BanterTrigger::ClutchFinalTurns => BanterAura::CrimsonShock,
    };

    // Signature iconic character lines first
    if let Some(id) = npc_id {
        let custom: Option<&str> = match (id, trigger) {
            ("shadowblood_queen", BanterTrigger::PlayerBigChain(_)) => Some(tr4(
                locale,
                "竟能在吾之血幕下掀起如此连锁……有点意思！",
                "竟能在吾之血幕下掀起如此連鎖……有點意思！",
                "A cascade beneath my crimson veil? Intriguing...",
                "我が紅の帳でこれほどの連鎖とは……面白い！",
            )),
            ("shadowblood_queen", BanterTrigger::OpponentAceDestroyed) => Some(tr4(
                locale,
                "区区棋子陨落，反倒令女王之血更加沸腾！",
                "區區棋子隕落，反倒令女王之血更加沸騰！",
                "Strike down one servant—my blood only burns hotter!",
                "駒が砕けたか……女王の血がさらに滾るわ！",
            )),
            ("shadowblood_queen", BanterTrigger::OpponentAcePlayed) => Some(tr4(
                locale,
                "跪拜吧，感受黑红女王真正的支配力！",
                "跪拜吧，感受黑紅女王真正的支配力！",
                "Kneel before the true dominion of the Shadowblood Queen!",
                "ひれ伏せ、紅黒の女王の真の支配を知るがいい！",
            )),
            ("shadowblood_queen", BanterTrigger::ClutchFinalTurns) => Some(tr4(
                locale,
                "终局将至……让我见识你最后的挣扎！",
                "終局將至……讓我見識你最後的掙扎！",
                "The final move draws near—show me your last defiance!",
                "終局は近い……最後の足掻きを見せてみよ！",
            )),
            ("cloud", BanterTrigger::PlayerBigChain(_)) => Some(tr4(
                locale,
                "……漂亮的连携。不能大意了。",
                "……漂亮的連攜。不能大意了。",
                "...Clean combo. I can't hold back.",
                "……見事な連鎖だ。気を引き締めないとな。",
            )),
            ("cloud", BanterTrigger::OpponentAcePlayed) => Some(tr4(
                locale,
                "接下来，轮到我反攻了。",
                "接下來，輪到我反攻了。",
                "My turn to push back.",
                "ここからは俺の反撃だ。",
            )),
            ("aerith", BanterTrigger::PlayerBigChain(_)) => Some(tr4(
                locale,
                "哇，好厉害的连锁！我也要加油才行呢！",
                "哇，好厲害的連鎖！我也要加油才行呢！",
                "Whoa, what a combo! Better step up my game!",
                "わあ、すごい連鎖！私も負けてられないね！",
            )),
            ("aerith", BanterTrigger::OpponentAcePlayed) => Some(tr4(
                locale,
                "看我的王牌登场——接招吧！",
                "看我的王牌登場——接招吧！",
                "Here comes my trump card—ready?",
                "とっておきの切り札、いくよー！",
            )),
            ("tifa", BanterTrigger::OpponentAceDestroyed) => Some(tr4(
                locale,
                "唔，主力被打掉了……但我还能扳回来！",
                "唔，主力被打掉了……但我還能扳回來！",
                "Oof, there goes my ace... I'm not done yet!",
                "くっ、主力が……でもまだ諦めないよ！",
            )),
            ("red_xiii", BanterTrigger::ClutchFinalTurns) => Some(tr4(
                locale,
                "最后的胜负手了……让我嗅出破绽吧。",
                "最後的勝負手了……讓我嗅出破綻吧。",
                "Final moves now... I can scent the turning point.",
                "いよいよ大詰めか……勝機は見逃さん。",
            )),
            ("regina", BanterTrigger::PlayerBigChain(_)) => Some(tr4(
                locale,
                "呵，这种程度的爆发还不足以撼动我！",
                "呵，這種程度的爆發還不足以撼動我！",
                "Heh, impressive spark—still not enough to shake me!",
                "フッ、その程度の連鎖で私が動じるとでも？",
            )),
            ("regina", BanterTrigger::OpponentAcePlayed) => Some(tr4(
                locale,
                "睁大眼睛看好了，这才是冠军的牌路！",
                "睜大眼睛看好了，這才是冠軍的牌路！",
                "Watch closely—this is how a champion plays!",
                "よく見ておきなさい、これが王者の打ち筋よ！",
            )),
            _ => None,
        };
        if let Some(line) = custom {
            return (line.to_string(), aura);
        }

        // Deterministic personality tone across all 34 named challengers
        let bucket = id.bytes().fold(0usize, |acc, b| {
            acc.wrapping_mul(31).wrapping_add(b as usize)
        }) % 3;
        let has_catalog_voice = BanterCatalog::embedded().intro(id, locale).is_some();
        if has_catalog_voice {
            let line = match (trigger, bucket) {
                (BanterTrigger::PlayerBigChain(n), 0) => match locale {
                    Locale::ZhCn => format!("竟然一口气触发 {n} 连击……小看你了！"),
                    Locale::ZhTw => format!("竟然一口氣觸發 {n} 連擊……小看你了！"),
                    Locale::En => format!("A ×{n} chain in one move?! I underestimated you!"),
                    Locale::Ja => format!("一手で {n} 連鎖だと……見くびっていたぞ！"),
                },
                (BanterTrigger::PlayerBigChain(n), 1) => match locale {
                    Locale::ZhCn => format!("哇！{n} 连锁太猛了，牌桌都要被掀翻了！"),
                    Locale::ZhTw => format!("哇！{n} 連鎖太猛了，牌桌都要被掀翻了！"),
                    Locale::En => format!("Whoa, ×{n} chain! You're flipping the whole board!"),
                    Locale::Ja => format!("うわっ、{n} チェイン！？盤面が一気に動いた！"),
                },
                (BanterTrigger::PlayerBigChain(n), _) => match locale {
                    Locale::ZhCn => format!("哼，{n} 连锁吗……接下来的回击可别眨眼！"),
                    Locale::ZhTw => format!("哼，{n} 連鎖嗎……接下來的回擊可別眨眼！"),
                    Locale::En => format!("Hmph, ×{n} chain... don't blink on my counter!"),
                    Locale::Ja => format!("ふん、{n} 連鎖か……次の一手で返してやる！"),
                },
                (BanterTrigger::OpponentAceDestroyed, 0) => tr4(
                    locale,
                    "糟了！我的王牌居然被当场摧毁了！？",
                    "糟了！我的王牌居然被當場摧毀了！？",
                    "No way! You wiped out my ace right off the lane?!",
                    "しまった！切り札が一瞬で砕かれただと！？",
                )
                .to_string(),
                (BanterTrigger::OpponentAceDestroyed, 1) => tr4(
                    locale,
                    "啧，好狠的解场……但我还有后手！",
                    "嘖，好狠的解場……但我還有後手！",
                    "Tch, brutal removal... good thing I have a backup!",
                    "チッ、手痛い除去だ……だがまだ手はある！",
                )
                .to_string(),
                (BanterTrigger::OpponentAceDestroyed, _) => tr4(
                    locale,
                    "竟然针对我的主力下手，真是老练的牌手！",
                    "竟然針對我的主力下手，真是老練的牌手！",
                    "Going straight for my powerhouse—sharp play!",
                    "主力を狙い撃ちとは、なかなかの手練れだな！",
                )
                .to_string(),
                (BanterTrigger::OpponentAcePlayed, 0) => tr4(
                    locale,
                    "看好了！这正是我压箱底的王牌！",
                    "看好了！這正是我壓箱底的王牌！",
                    "Behold my trump card—try breaking through this!",
                    "これぞ俺の切り札だ！突破してみせろ！",
                )
                .to_string(),
                (BanterTrigger::OpponentAcePlayed, 1) => tr4(
                    locale,
                    "局势就此逆转——王牌降临！",
                    "局勢就此逆轉——王牌降臨！",
                    "Turning the tide right now—ace incoming!",
                    "形勢逆転の一手——切り札を解き放つ！",
                )
                .to_string(),
                (BanterTrigger::OpponentAcePlayed, _) => tr4(
                    locale,
                    "呼呼，这张王牌落下去，胜负就明朗了！",
                    "呼呼，這張王牌落下去，勝負就明朗了！",
                    "Heh, once this ace hits the board, it's over!",
                    "ふふ、この一枚で勝負は決まったも同然だ！",
                )
                .to_string(),
                (BanterTrigger::ClutchFinalTurns, 0) => tr4(
                    locale,
                    "比分咬得太紧了……最后两手定胜负！",
                    "比分咬得太緊了……最後兩手定勝負！",
                    "Neck and neck... it all comes down to the final plays!",
                    "接戦だ……残りの数手で決着がつく！",
                )
                .to_string(),
                (BanterTrigger::ClutchFinalTurns, 1) => tr4(
                    locale,
                    "心脏都要跳出来了！决胜回合！",
                    "心臟都要跳出來了！決勝回合！",
                    "My heart's racing—this is match point!",
                    "息が詰まる展開だ……ここが正念場！",
                )
                .to_string(),
                (BanterTrigger::ClutchFinalTurns, _) => tr4(
                    locale,
                    "差一点点就能翻盘……千万别出错！",
                    "差一點點就能翻盤……千萬別出錯！",
                    "One tile can swing the whole match now!",
                    "わずか数点差……一手のミスも許されない！",
                )
                .to_string(),
            };
            return (line, aura);
        }
    }

    // Fallback for generic AI / Free Battle / Daily / Draft opponents
    let generic = match trigger {
        BanterTrigger::PlayerBigChain(n) => match locale {
            Locale::ZhCn => format!("惊人的 ×{n} 连锁！局面瞬间改写！"),
            Locale::ZhTw => format!("驚人的 ×{n} 連鎖！局面瞬間改寫！"),
            Locale::En => format!("Massive ×{n} chain! The board just erupted!"),
            Locale::Ja => format!("圧巻の ×{n} チェイン！盤面が一変した！"),
        },
        BanterTrigger::OpponentAceDestroyed => tr4(
            locale,
            "主力单位遭到摧毁！战线陷入危机！",
            "主力單位遭到摧毀！戰線陷入危機！",
            "My powerhouse is down! The lane is wide open!",
            "主力カードが撃破された！戦線が揺らいでいる！",
        )
        .to_string(),
        BanterTrigger::OpponentAcePlayed => tr4(
            locale,
            "王牌登场——准备迎接冲击吧！",
            "王牌登場——準備迎接衝擊吧！",
            "Ace deployed—brace for impact!",
            "切り札投入——この一撃を受け止めろ！",
        )
        .to_string(),
        BanterTrigger::ClutchFinalTurns => tr4(
            locale,
            "赛点激战！最后落子将决定全盘归属！",
            "賽點激戰！最後落子將決定全盤歸屬！",
            "Clutch finish! Every single point decides the match!",
            "最終局面！最後の一手が勝敗を分ける！",
        )
        .to_string(),
    };
    (generic, aura)
}
