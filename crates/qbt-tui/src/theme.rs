// SPDX-License-Identifier: GPL-3.0-only
//! Six lightweight retro terminal color themes (`ThemeId` + `ThemePalette`):
//! - Controls UI chrome only (borders, titles, selection accents, P1/P2 faction tint,
//!   panel background, status hints).
//! - NEVER modifies or tints the true-color RGB pixels of the 166 Halfblock card sprites.

use qbt_core::Locale;
use ratatui::style::Color;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeId {
    /// Minimalist terminal wireframe (original default, inherits terminal background).
    #[default]
    Wireframe,
    /// Iconic FF7 deep royal-blue dialog box with crisp white frame & gold accents.
    #[serde(alias = "ff7", alias = "ff7_classic", alias = "ff7classic")]
    FF7Classic,
    /// Shinra Mako phosphor green CRT terminal.
    Mako,
    /// Gold Saucer neon purple & gold arcade night.
    #[serde(alias = "goldsaucer", alias = "gs")]
    GoldSaucer,
    /// 1980s warm amber monochrome CRT display.
    #[serde(alias = "amber", alias = "amber_crt", alias = "ambercrt")]
    AmberCrt,
    /// High-contrast monochrome black & white (friendly to legacy terminals & accessibility).
    #[serde(alias = "monochrome", alias = "bw")]
    Mono,
}

impl ThemeId {
    pub const ALL: [ThemeId; 6] = [
        ThemeId::Wireframe,
        ThemeId::FF7Classic,
        ThemeId::Mako,
        ThemeId::GoldSaucer,
        ThemeId::AmberCrt,
        ThemeId::Mono,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            ThemeId::Wireframe => "wireframe",
            ThemeId::FF7Classic => "ff7",
            ThemeId::Mako => "mako",
            ThemeId::GoldSaucer => "gold-saucer",
            ThemeId::AmberCrt => "amber",
            ThemeId::Mono => "mono",
        }
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&t| t == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|&t| t == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    /// Tolerant CLI parser for `--theme <wireframe|ff7|mako|gold-saucer|amber|mono>`.
    pub fn from_code(raw: &str) -> Option<Self> {
        let norm = raw.trim().to_ascii_lowercase().replace('_', "-");
        match norm.as_str() {
            "wireframe" | "default" => Some(ThemeId::Wireframe),
            "ff7" | "ff7-classic" | "ff7classic" | "classic" | "blue" => Some(ThemeId::FF7Classic),
            "mako" | "shinra" | "green" => Some(ThemeId::Mako),
            "gold-saucer" | "goldsaucer" | "gs" | "saucer" | "neon" => Some(ThemeId::GoldSaucer),
            "amber" | "amber-crt" | "ambercrt" | "crt" => Some(ThemeId::AmberCrt),
            "mono" | "monochrome" | "bw" | "high-contrast" => Some(ThemeId::Mono),
            _ => None,
        }
    }

    pub const fn label(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::ZhCn, ThemeId::Wireframe) => "终端线框 Wireframe",
            (Locale::ZhCn, ThemeId::FF7Classic) => "FF7 经典深蓝 FF7",
            (Locale::ZhCn, ThemeId::Mako) => "魔晄绿 CRT Mako",
            (Locale::ZhCn, ThemeId::GoldSaucer) => "金碟紫金 Gold Saucer",
            (Locale::ZhCn, ThemeId::AmberCrt) => "复古琥珀 Amber CRT",
            (Locale::ZhCn, ThemeId::Mono) => "高对比黑白 Mono",
            (Locale::ZhTw, ThemeId::Wireframe) => "終端線框 Wireframe",
            (Locale::ZhTw, ThemeId::FF7Classic) => "FF7 經典深藍 FF7",
            (Locale::ZhTw, ThemeId::Mako) => "魔晄綠 CRT Mako",
            (Locale::ZhTw, ThemeId::GoldSaucer) => "金碟紫金 Gold Saucer",
            (Locale::ZhTw, ThemeId::AmberCrt) => "復古琥珀 Amber CRT",
            (Locale::ZhTw, ThemeId::Mono) => "高對比黑白 Mono",
            (Locale::En, ThemeId::Wireframe) => "Wireframe (Default)",
            (Locale::En, ThemeId::FF7Classic) => "FF7 Classic Blue",
            (Locale::En, ThemeId::Mako) => "Mako Green CRT",
            (Locale::En, ThemeId::GoldSaucer) => "Gold Saucer Neon",
            (Locale::En, ThemeId::AmberCrt) => "Amber CRT (1980s)",
            (Locale::En, ThemeId::Mono) => "High-Contrast Mono",
            (Locale::Ja, ThemeId::Wireframe) => "ワイヤーフレーム",
            (Locale::Ja, ThemeId::FF7Classic) => "FF7 クラシック青",
            (Locale::Ja, ThemeId::Mako) => "魔晄グリーン CRT",
            (Locale::Ja, ThemeId::GoldSaucer) => "ゴールドソーサー紫金",
            (Locale::Ja, ThemeId::AmberCrt) => "アンバー CRT",
            (Locale::Ja, ThemeId::Mono) => "高コントラスト白黒",
        }
    }

    pub const fn palette(self) -> ThemePalette {
        match self {
            ThemeId::Wireframe => ThemePalette {
                bg: Color::Reset,
                panel_bg: Color::Reset,
                border: Color::DarkGray,
                border_focus: Color::LightYellow,
                accent: Color::LightYellow,
                accent_alt: Color::LightCyan,
                text: Color::White,
                text_muted: Color::Gray,
                text_dim: Color::DarkGray,
                p1: Color::LightCyan,
                p2: Color::LightRed,
                positive: Color::LightGreen,
                negative: Color::LightRed,
                warning: Color::Yellow,
                status_fg: Color::Yellow,
            },
            ThemeId::FF7Classic => ThemePalette {
                bg: Color::Rgb(10, 22, 68),
                panel_bg: Color::Rgb(14, 32, 92),
                border: Color::Rgb(218, 228, 245),
                border_focus: Color::Rgb(255, 224, 96),
                accent: Color::Rgb(255, 224, 96),
                accent_alt: Color::Rgb(120, 215, 255),
                text: Color::Rgb(240, 246, 255),
                text_muted: Color::Rgb(176, 206, 245),
                text_dim: Color::Rgb(126, 160, 212),
                p1: Color::Rgb(110, 232, 255),
                p2: Color::Rgb(255, 118, 128),
                positive: Color::Rgb(128, 245, 158),
                negative: Color::Rgb(255, 110, 120),
                warning: Color::Rgb(255, 224, 96),
                status_fg: Color::Rgb(255, 228, 118),
            },
            ThemeId::Mako => ThemePalette {
                bg: Color::Rgb(5, 18, 14),
                panel_bg: Color::Rgb(8, 28, 22),
                border: Color::Rgb(42, 138, 108),
                border_focus: Color::Rgb(118, 255, 198),
                accent: Color::Rgb(118, 255, 198),
                accent_alt: Color::Rgb(76, 226, 208),
                text: Color::Rgb(210, 252, 234),
                text_muted: Color::Rgb(132, 206, 178),
                text_dim: Color::Rgb(74, 146, 120),
                p1: Color::Rgb(92, 255, 184),
                p2: Color::Rgb(255, 134, 110),
                positive: Color::Rgb(120, 255, 156),
                negative: Color::Rgb(255, 116, 102),
                warning: Color::Rgb(230, 246, 112),
                status_fg: Color::Rgb(118, 255, 198),
            },
            ThemeId::GoldSaucer => ThemePalette {
                bg: Color::Rgb(20, 10, 34),
                panel_bg: Color::Rgb(30, 14, 52),
                border: Color::Rgb(152, 86, 214),
                border_focus: Color::Rgb(255, 214, 74),
                accent: Color::Rgb(255, 214, 74),
                accent_alt: Color::Rgb(236, 118, 255),
                text: Color::Rgb(252, 242, 255),
                text_muted: Color::Rgb(202, 172, 232),
                text_dim: Color::Rgb(142, 104, 184),
                p1: Color::Rgb(102, 236, 255),
                p2: Color::Rgb(255, 104, 168),
                positive: Color::Rgb(132, 248, 168),
                negative: Color::Rgb(255, 104, 140),
                warning: Color::Rgb(255, 214, 74),
                status_fg: Color::Rgb(255, 214, 74),
            },
            ThemeId::AmberCrt => ThemePalette {
                bg: Color::Rgb(20, 13, 4),
                panel_bg: Color::Rgb(30, 20, 6),
                border: Color::Rgb(176, 118, 32),
                border_focus: Color::Rgb(255, 208, 92),
                accent: Color::Rgb(255, 208, 92),
                accent_alt: Color::Rgb(255, 176, 64),
                text: Color::Rgb(255, 226, 148),
                text_muted: Color::Rgb(214, 158, 66),
                text_dim: Color::Rgb(148, 102, 34),
                p1: Color::Rgb(255, 224, 118),
                p2: Color::Rgb(255, 128, 56),
                positive: Color::Rgb(255, 218, 102),
                negative: Color::Rgb(255, 112, 52),
                warning: Color::Rgb(255, 198, 72),
                status_fg: Color::Rgb(255, 208, 92),
            },
            ThemeId::Mono => ThemePalette {
                bg: Color::Reset,
                panel_bg: Color::Reset,
                border: Color::Gray,
                border_focus: Color::White,
                accent: Color::White,
                accent_alt: Color::Gray,
                text: Color::White,
                text_muted: Color::Gray,
                text_dim: Color::DarkGray,
                p1: Color::White,
                p2: Color::Gray,
                positive: Color::White,
                negative: Color::Gray,
                warning: Color::White,
                status_fg: Color::White,
            },
        }
    }
}

/// Semantic color tokens for TUI chrome (borders, titles, selection, P1/P2 factions, panels).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub struct ThemePalette {
    pub bg: Color,
    pub panel_bg: Color,
    pub border: Color,
    pub border_focus: Color,
    pub accent: Color,
    pub accent_alt: Color,
    pub text: Color,
    pub text_muted: Color,
    pub text_dim: Color,
    pub p1: Color,
    pub p2: Color,
    pub positive: Color,
    pub negative: Color,
    pub warning: Color,
    pub status_fg: Color,
}
