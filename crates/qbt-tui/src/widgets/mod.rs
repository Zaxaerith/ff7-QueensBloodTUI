// SPDX-License-Identifier: GPL-3.0-only
//! Modular TUI widgets, CJK-safe formatting helpers, bilingual text helpers, and OSC 52 clipboard.

pub mod board;
pub mod button_bar;
pub mod fx;
pub mod hand;
pub mod inspector;
pub mod multipv;
pub mod pack_opening;
pub mod pattern5x5;
pub mod rb_dossier;
pub mod world_map;

use qbt_core::{
    CardCatalog, CardDef, Locale, Placement, describe_abilities, localized_placement_help,
};
use ratatui::{buffer::Buffer, layout::Rect, style::Style};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Characters banned by Contract 4 Red Line 3 due to inconsistent width/overlap in Windows Terminal.
#[cfg(test)]
pub const BANNED_SYMBOLS: [char; 6] = ['♦', '♠', '♥', '♣', '❖', '✦'];

/// Pick localized UI string across all 4 supported locales (`zh-CN` / `zh-TW` / `en` / `ja`).
pub const fn tr4<'a>(
    locale: Locale,
    zh_cn: &'a str,
    zh_tw: &'a str,
    en: &'a str,
    ja: &'a str,
) -> &'a str {
    match locale {
        Locale::ZhCn => zh_cn,
        Locale::ZhTw => zh_tw,
        Locale::En => en,
        Locale::Ja => ja,
    }
}

/// Legacy two-branch helper kept for compact fallbacks (`zh-CN`/`zh-TW` -> `zh`, `en`/`ja` -> `en`).
pub const fn tr<'a>(locale: Locale, zh: &'a str, en: &'a str) -> &'a str {
    match locale {
        Locale::ZhCn | Locale::ZhTw => zh,
        Locale::En | Locale::Ja => en,
    }
}

/// Truncate a UTF-8 string so its terminal display width never exceeds `max_width` columns.
pub fn truncate_width(s: &str, max_width: usize) -> String {
    if max_width == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut width = 0;
    for ch in s.chars() {
        let cw = ch.width().unwrap_or(0);
        if width + cw > max_width {
            break;
        }
        out.push(ch);
        width += cw;
    }
    out
}

/// Truncate a UTF-8 string with a trailing `…` if it exceeds `max_width` display columns.
pub fn truncate_ellipsis(s: &str, max_width: usize) -> String {
    if s.width() <= max_width {
        return s.to_string();
    }
    if max_width <= 1 {
        return truncate_width(s, max_width);
    }
    let mut out = truncate_width(s, max_width - 1);
    out.push('…');
    out
}

/// Draw a single line of text horizontally centered inside `area` at row `y`,
/// strictly clipped to `area.width` using `unicode-width`.
pub fn draw_centered_text(buf: &mut Buffer, area: Rect, y: u16, text: &str, style: Style) {
    if area.width == 0 || y < area.y || y >= area.y + area.height {
        return;
    }
    let clipped = truncate_width(text, area.width as usize);
    let text_w = clipped.width() as u16;
    let x = area.x + area.width.saturating_sub(text_w) / 2;
    buf.set_string(x, y, clipped, style);
}

/// Short Windows-Terminal-safe cost/rank badge (`R1`/`R2`/`R3` or `⇄` for replacement cards).
pub fn cost_short(card: &CardDef) -> String {
    match card.placement {
        Placement::Replace => "⇄".into(),
        Placement::Normal => format!("R{}", card.cost),
    }
}

/// Detailed Windows-Terminal-safe localized cost/rank badge.
pub fn cost_label(card: &CardDef, locale: Locale) -> String {
    match card.placement {
        Placement::Replace => tr4(locale, "替换[⇄]", "替換[⇄]", "REP[⇄]", "上書[⇄]").into(),
        Placement::Normal => format!("R{}", card.cost),
    }
}

/// Return localized card ability lines generated dynamically from `qbt_core::describe_abilities`
/// (with `localized_placement_help` fallback for vanilla replacement/token cards).
pub fn card_ability_lines(card: &CardDef, catalog: &CardCatalog, locale: Locale) -> Vec<String> {
    let lines = describe_abilities(card, catalog, locale);
    if lines.is_empty() {
        vec![localized_placement_help(card, locale)]
    } else {
        lines
    }
}

/// Single-line joined localized card ability summary for compact card slots.
pub fn card_ability_inline(card: &CardDef, catalog: &CardCatalog, locale: Locale) -> String {
    let sep = match locale {
        Locale::ZhCn | Locale::ZhTw => "；",
        Locale::Ja => "／",
        Locale::En => " ",
    };
    card_ability_lines(card, catalog, locale).join(sep)
}

/// Pure-Rust standard Base64 encoder (RFC 4648) for OSC 52 terminal clipboard copy.
pub fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };
        let n = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Format an ANSI OSC 52 clipboard write sequence (`\x1b]52;c;<base64>\x07`).
pub fn format_osc52_clipboard(text: &str) -> String {
    format!("\x1b]52;c;{}\x07", encode_base64(text.as_bytes()))
}
