// SPDX-License-Identifier: GPL-3.0-only
//! Pure-Rust 24-bit TrueColor Halfblock (▀/▄) pixel renderer with transparent compositing
//! and unicode-width-safe TextOnly fallback. Zero external image-protocol dependencies.

use crate::renderer::sprite_loader::{LoadedSprite, Rgb};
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
    Detail24,
    Mini12,
}

impl SpriteSize {
    pub const fn cell_dimensions(self) -> (u16, u16) {
        match self {
            SpriteSize::Detail24 => (24, 12),
            SpriteSize::Mini12 => (12, 6),
        }
    }
}

fn to_color(rgb: Rgb) -> Color {
    Color::Rgb(rgb.0, rgb.1, rgb.2)
}

/// Render a decoded `LoadedSprite` centered within `area` directly into Ratatui's `Buffer`.
pub fn render_sprite(
    buf: &mut Buffer,
    area: Rect,
    sprite: &LoadedSprite,
    size: SpriteSize,
    mode: GraphicsMode,
    backdrop: BackdropMode,
    fallback_label: &str,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let (target_w, target_h) = size.cell_dimensions();
    if mode == GraphicsMode::TextOnly || area.width < target_w || area.height < target_h {
        render_text_fallback(buf, area, sprite, fallback_label);
        return;
    }

    let ox = area.x + (area.width - target_w) / 2;
    let oy = area.y + (area.height - target_h) / 2;
    let bg_matte = backdrop.bg_color();

    match size {
        SpriteSize::Detail24 => {
            blit_halfblock::<24>(buf, ox, oy, &sprite.pixels_24, backdrop, bg_matte);
        }
        SpriteSize::Mini12 => {
            blit_halfblock::<12>(buf, ox, oy, &sprite.pixels_12, backdrop, bg_matte);
        }
    }
}

fn blit_halfblock<const N: usize>(
    buf: &mut Buffer,
    ox: u16,
    oy: u16,
    pixels: &[[Option<Rgb>; N]; N],
    backdrop: BackdropMode,
    bg_matte: Color,
) {
    let cell_h = N / 2;
    for cy in 0..cell_h {
        let top_row = &pixels[cy * 2];
        let bot_row = &pixels[cy * 2 + 1];
        for cx in 0..N {
            let top = top_row[cx];
            let bot = bot_row[cx];
            let cell = &mut buf[(ox + cx as u16, oy + cy as u16)];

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
