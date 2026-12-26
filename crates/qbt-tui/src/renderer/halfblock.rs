// SPDX-License-Identifier: GPL-3.0-only
//! Pure-Rust 24-bit TrueColor Halfblock (▀/▄) pixel renderer with transparent compositing
//! and unicode-width-safe TextOnly fallback. Zero external image-protocol dependencies.

use crate::renderer::sprite_loader::{LoadedSprite, PixelGrid, Rgb};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
};
use serde::{Deserialize, Serialize};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphicsMode {
    #[default]
    Halfblock,
    TextOnly,
}

impl GraphicsMode {
    pub fn toggle(self) -> Self {
        match self {
            GraphicsMode::Halfblock => GraphicsMode::TextOnly,
            GraphicsMode::TextOnly => GraphicsMode::Halfblock,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            GraphicsMode::Halfblock => "Halfblock(24-bit)",
            GraphicsMode::TextOnly => "TextOnly(纯字符)",
        }
    }

    pub fn label_localized(self, locale: qbt_core::Locale) -> &'static str {
        match (locale, self) {
            (_, GraphicsMode::Halfblock) => "Halfblock(24-bit)",
            (qbt_core::Locale::ZhCn, GraphicsMode::TextOnly) => "TextOnly(纯字符)",
            (qbt_core::Locale::ZhTw, GraphicsMode::TextOnly) => "TextOnly(純字元)",
            (qbt_core::Locale::En, GraphicsMode::TextOnly) => "TextOnly",
            (qbt_core::Locale::Ja, GraphicsMode::TextOnly) => "TextOnly(文字)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackdropMode {
    /// Subtle charcoal matte so dark FFRK/FF6 ink outlines pop on black terminals.
    #[default]
    SubtleFrame,
    /// Inherit terminal default background (supports Windows Terminal Acrylic/transparency).
    TerminalNative,
}

impl BackdropMode {
    pub fn toggle(self) -> Self {
        match self {
            BackdropMode::SubtleFrame => BackdropMode::TerminalNative,
            BackdropMode::TerminalNative => BackdropMode::SubtleFrame,
        }
    }

    pub fn bg_color(self) -> Color {
        match self {
            BackdropMode::SubtleFrame => Color::Rgb(22, 24, 34),
            BackdropMode::TerminalNative => Color::Reset,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            BackdropMode::SubtleFrame => "暗灰衬底",
            BackdropMode::TerminalNative => "终端透明",
        }
    }

    pub fn label_localized(self, locale: qbt_core::Locale) -> &'static str {
        match (locale, self) {
            (qbt_core::Locale::ZhCn, BackdropMode::SubtleFrame) => "暗灰衬底",
            (qbt_core::Locale::ZhCn, BackdropMode::TerminalNative) => "终端透明",
            (qbt_core::Locale::ZhTw, BackdropMode::SubtleFrame) => "暗灰襯底",
            (qbt_core::Locale::ZhTw, BackdropMode::TerminalNative) => "終端透明",
            (qbt_core::Locale::En, BackdropMode::SubtleFrame) => "Charcoal Matte",
            (qbt_core::Locale::En, BackdropMode::TerminalNative) => "Transparent",
            (qbt_core::Locale::Ja, BackdropMode::SubtleFrame) => "暗灰マット",
            (qbt_core::Locale::Ja, BackdropMode::TerminalNative) => "透過背景",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpriteSize {
    /// Detail portrait slot (`sprite.detail`: `32×32` in `.px v2` or `24×24` in `.px v1`).
    Detail24,
    /// Mini / tabletop slot (`sprite.mini`: `16×16` in `.px v2` or `12×12` in `.px v1`).
    Mini12,
}

/// Minimum cell box (`width >= 10 && height >= 5`) where aspect-preserving nearest-neighbor
/// halfblock rendering is preferred over text fallback.
const MIN_SCALED_W: u16 = 10;
const MIN_SCALED_H: u16 = 5;

fn to_color(rgb: Rgb) -> Color {
    Color::Rgb(rgb.0, rgb.1, rgb.2)
}

/// Render a decoded `LoadedSprite` centered within `area` directly into Ratatui's `Buffer`.
/// - Uses 1:1 native pixel blitting whenever `area` fits the sprite's native resolution
///   (`32×16` cells for `32×32`, `24×12` for `24×24`, `16×8` for `16×16`, `12×6` for `12×12`).
/// - Otherwise uses crisp aspect-ratio-preserving nearest-neighbor downscaling whenever
///   `area.width >= 10 && area.height >= 5`.
/// - Smoothly falls back to unicode-width-safe text on ultra-compact areas (e.g., `80×24`).
#[allow(dead_code)]
pub fn render_sprite(
    buf: &mut Buffer,
    area: Rect,
    sprite: &LoadedSprite,
    size: SpriteSize,
    mode: GraphicsMode,
    backdrop: BackdropMode,
    fallback_label: &str,
) {
    render_sprite_on_bg(
        buf,
        area,
        sprite,
        size,
        mode,
        backdrop,
        None,
        fallback_label,
    );
}

/// Like [`render_sprite`], but allows mounting a sprite over an explicit themed card matte
/// (e.g. royal burgundy velvet `Rgb(38, 22, 30)`) so dark silhouettes pop cleanly without tinting
/// any opaque sprite pixels.
#[allow(clippy::too_many_arguments)]
pub fn render_sprite_on_bg(
    buf: &mut Buffer,
    area: Rect,
    sprite: &LoadedSprite,
    size: SpriteSize,
    mode: GraphicsMode,
    backdrop: BackdropMode,
    matte_override: Option<Color>,
    fallback_label: &str,
) {
    let clip = area.intersection(*buf.area());
    if clip.width == 0 || clip.height == 0 {
        return;
    }

    let grid = match size {
        SpriteSize::Detail24 => &sprite.detail,
        SpriteSize::Mini12 => &sprite.mini,
    };

    if mode == GraphicsMode::TextOnly || grid.is_empty() {
        render_text_fallback(buf, clip, sprite, fallback_label);
        return;
    }

    let native_cw = grid.width as u16;
    let native_ch = grid.height.div_ceil(2) as u16;
    let (eff_backdrop, bg_matte) = match matte_override {
        Some(c) if backdrop == BackdropMode::SubtleFrame => (BackdropMode::SubtleFrame, c),
        _ => (backdrop, backdrop.bg_color()),
    };

    if clip.width >= native_cw && clip.height >= native_ch {
        let ox = clip.x + (clip.width - native_cw) / 2;
        let oy = clip.y + (clip.height - native_ch) / 2;
        blit_halfblock_native(buf, clip, ox, oy, grid, eff_backdrop, bg_matte);
        return;
    }

    if clip.width < MIN_SCALED_W || clip.height < MIN_SCALED_H {
        render_text_fallback(buf, clip, sprite, fallback_label);
        return;
    }

    let (dst_px_w, dst_px_h) = compute_scaled_pixel_dims(grid.width, grid.height, clip);
    if dst_px_w < 2 || dst_px_h < 2 {
        render_text_fallback(buf, clip, sprite, fallback_label);
        return;
    }

    let dst_cw = (dst_px_w as u16).min(clip.width);
    let dst_ch = (dst_px_h.div_ceil(2) as u16).min(clip.height);
    let ox = clip.x + clip.width.saturating_sub(dst_cw) / 2;
    let oy = clip.y + clip.height.saturating_sub(dst_ch) / 2;
    blit_halfblock_scaled(
        buf,
        clip,
        ox,
        oy,
        grid,
        dst_cw as usize,
        dst_px_h.min((clip.height as usize) * 2),
        eff_backdrop,
        bg_matte,
    );
}

fn compute_scaled_pixel_dims(src_w: usize, src_h: usize, area: Rect) -> (usize, usize) {
    let avail_w = area.width as usize;
    let avail_h = (area.height as usize) * 2;
    if src_w == 0 || src_h == 0 || avail_w == 0 || avail_h == 0 {
        return (0, 0);
    }

    if src_w == src_h {
        let side = (avail_w.min(avail_h).min(src_w)) & !1;
        return (side, side);
    }

    let (mut dst_w, mut dst_h) = if avail_w * src_h <= avail_h * src_w {
        let w = avail_w.min(src_w);
        let h = (w * src_h) / src_w;
        (w, h)
    } else {
        let h = avail_h.min(src_h);
        let w = (h * src_w) / src_h;
        (w, h)
    };
    dst_h = dst_h.min(avail_h);
    dst_w = dst_w.min(avail_w);
    (dst_w, dst_h)
}

#[allow(clippy::too_many_arguments)]
fn write_halfblock_cell(
    buf: &mut Buffer,
    clip: Rect,
    x: u16,
    y: u16,
    top: Option<Rgb>,
    bot: Option<Rgb>,
    backdrop: BackdropMode,
    bg_matte: Color,
) {
    if x < clip.x
        || x >= clip.x.saturating_add(clip.width)
        || y < clip.y
        || y >= clip.y.saturating_add(clip.height)
    {
        return;
    }
    let cell = &mut buf[(x, y)];
    match (top, bot) {
        (Some(t), Some(b)) => {
            cell.set_symbol("▀")
                .set_style(Style::default().fg(to_color(t)).bg(to_color(b)));
        }
        (Some(t), None) => {
            cell.set_symbol("▀")
                .set_style(Style::default().fg(to_color(t)).bg(bg_matte));
        }
        (None, Some(b)) => {
            cell.set_symbol("▄")
                .set_style(Style::default().fg(to_color(b)).bg(bg_matte));
        }
        (None, None) => {
            if backdrop == BackdropMode::SubtleFrame {
                cell.set_symbol(" ")
                    .set_style(Style::default().bg(bg_matte));
            }
        }
    }
}

fn blit_halfblock_native(
    buf: &mut Buffer,
    clip: Rect,
    ox: u16,
    oy: u16,
    grid: &PixelGrid,
    backdrop: BackdropMode,
    bg_matte: Color,
) {
    let cell_h = grid.height.div_ceil(2);
    for cy in 0..cell_h {
        let py_top = cy * 2;
        let py_bot = py_top + 1;
        for cx in 0..grid.width {
            let top = grid.get(cx, py_top);
            let bot = grid.get(cx, py_bot);
            write_halfblock_cell(
                buf,
                clip,
                ox + cx as u16,
                oy + cy as u16,
                top,
                bot,
                backdrop,
                bg_matte,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn blit_halfblock_scaled(
    buf: &mut Buffer,
    clip: Rect,
    ox: u16,
    oy: u16,
    grid: &PixelGrid,
    dst_px_w: usize,
    dst_px_h: usize,
    backdrop: BackdropMode,
    bg_matte: Color,
) {
    let cell_h = dst_px_h.div_ceil(2);
    for cy in 0..cell_h {
        let py_top = cy * 2;
        let py_bot = py_top + 1;
        let sy_top = (((py_top * 2 + 1) * grid.height) / (2 * dst_px_h)).min(grid.height - 1);
        let sy_bot = if py_bot < dst_px_h {
            Some((((py_bot * 2 + 1) * grid.height) / (2 * dst_px_h)).min(grid.height - 1))
        } else {
            None
        };
        for cx in 0..dst_px_w {
            let sx = (((cx * 2 + 1) * grid.width) / (2 * dst_px_w)).min(grid.width - 1);
            let top = grid.get(sx, sy_top);
            let bot = sy_bot.and_then(|sy| grid.get(sx, sy));
            write_halfblock_cell(
                buf,
                clip,
                ox + cx as u16,
                oy + cy as u16,
                top,
                bot,
                backdrop,
                bg_matte,
            );
        }
    }
}

fn clip_to_width(text: &str, max_width: usize) -> String {
    let mut out = String::new();
    let mut width = 0;
    for ch in text.chars() {
        let cw = ch.width().unwrap_or(0);
        if width + cw > max_width {
            break;
        }
        out.push(ch);
        width += cw;
    }
    out
}

fn render_text_fallback(buf: &mut Buffer, area: Rect, sprite: &LoadedSprite, label: &str) {
    let mid_y = area.y + area.height / 2;
    let line1 = format!("#{:03}", sprite.id);
    let line2 = label;

    let draw_centered = |buf: &mut Buffer, y: u16, text: &str, style: Style| {
        if y < area.y || y >= area.y + area.height {
            return;
        }
        let clipped = clip_to_width(text, area.width as usize);
        let w = clipped.width() as u16;
        let x = area.x + area.width.saturating_sub(w) / 2;
        buf.set_string(x, y, clipped, style);
    };

    if area.height >= 2 {
        draw_centered(
            buf,
            mid_y.saturating_sub(1),
            &line1,
            Style::default().fg(Color::DarkGray),
        );
        draw_centered(
            buf,
            mid_y,
            line2,
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        );
    } else {
        draw_centered(buf, mid_y, line2, Style::default().fg(Color::White));
    }
}
