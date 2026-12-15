// SPDX-License-Identifier: GPL-3.0-only
//! Seven retro & royal terminal color themes (`ThemeId` + `ThemePalette`):
//! - Default signature theme: `ThemeId::QueensBlood` (FF7 Rebirth crimson velvet & antique gold).
//! - Controls UI chrome only (borders, titles, selection bars, P1/P2 faction tint,
//!   panel background, card matte, status hints).
//! - NEVER modifies or tints the true-color RGB pixels of the 166 Halfblock card sprites.

use qbt_core::Locale;
use ratatui::style::Color;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeId {
    /// Signature FF7 Rebirth Queen's Blood theme: deep crimson velvet & antique bronze gold.
    #[default]
    #[serde(
        alias = "qb",
        alias = "queensblood",
        alias = "queens_blood",
        alias = "crimson"
    )]
    QueensBlood,
    /// Minimalist terminal wireframe (inherits terminal background).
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
    pub const ALL: [ThemeId; 7] = [
        ThemeId::QueensBlood,
        ThemeId::Wireframe,
        ThemeId::FF7Classic,
        ThemeId::Mako,
        ThemeId::GoldSaucer,
        ThemeId::AmberCrt,
        ThemeId::Mono,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            ThemeId::QueensBlood => "queens-blood",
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

    /// Tolerant CLI parser for `--theme <queens-blood|wireframe|ff7|mako|gold-saucer|amber|mono>`.
    pub fn from_code(raw: &str) -> Option<Self> {
        let norm = raw.trim().to_ascii_lowercase().replace('_', "-");
        match norm.as_str() {
            "queens-blood" | "queensblood" | "qb" | "crimson" | "royal" | "rebirth" | "default" => {
                Some(ThemeId::QueensBlood)
            }
            "wireframe" | "wire" => Some(ThemeId::Wireframe),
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
            (Locale::ZhCn, ThemeId::QueensBlood) => "女王之血 红金 Queen's Blood",
            (Locale::ZhCn, ThemeId::Wireframe) => "终端线框 Wireframe",
            (Locale::ZhCn, ThemeId::FF7Classic) => "FF7 经典深蓝 FF7",
            (Locale::ZhCn, ThemeId::Mako) => "魔晄绿 CRT Mako",
            (Locale::ZhCn, ThemeId::GoldSaucer) => "金碟紫金 Gold Saucer",
            (Locale::ZhCn, ThemeId::AmberCrt) => "复古琥珀 Amber CRT",
            (Locale::ZhCn, ThemeId::Mono) => "高对比黑白 Mono",
            (Locale::ZhTw, ThemeId::QueensBlood) => "女王之血 紅金 Queen's Blood",
            (Locale::ZhTw, ThemeId::Wireframe) => "終端線框 Wireframe",
            (Locale::ZhTw, ThemeId::FF7Classic) => "FF7 經典深藍 FF7",
            (Locale::ZhTw, ThemeId::Mako) => "魔晄綠 CRT Mako",
            (Locale::ZhTw, ThemeId::GoldSaucer) => "金碟紫金 Gold Saucer",
            (Locale::ZhTw, ThemeId::AmberCrt) => "復古琥珀 Amber CRT",
            (Locale::ZhTw, ThemeId::Mono) => "高對比黑白 Mono",
            (Locale::En, ThemeId::QueensBlood) => "Queen's Blood (Crimson & Gold)",
            (Locale::En, ThemeId::Wireframe) => "Wireframe",
            (Locale::En, ThemeId::FF7Classic) => "FF7 Classic Blue",
            (Locale::En, ThemeId::Mako) => "Mako Green CRT",
            (Locale::En, ThemeId::GoldSaucer) => "Gold Saucer Neon",
            (Locale::En, ThemeId::AmberCrt) => "Amber CRT (1980s)",
            (Locale::En, ThemeId::Mono) => "High-Contrast Mono",
            (Locale::Ja, ThemeId::QueensBlood) => "クイーンズ・ブラッド (紅金)",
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
            ThemeId::QueensBlood => ThemePalette {
                bg: Color::Rgb(14, 10, 14),
                panel_bg: Color::Rgb(24, 14, 20),
                card_matte: Color::Rgb(38, 22, 30),
                border: Color::Rgb(218, 178, 92),
                border_focus: Color::Rgb(252, 220, 132),
                border_subtle: Color::Rgb(118, 86, 46),
                accent: Color::Rgb(252, 220, 132),
                accent_alt: Color::Rgb(218, 178, 92),
                crimson: Color::Rgb(196, 42, 62),
                select_bg: Color::Rgb(94, 22, 36),
                select_fg: Color::Rgb(252, 220, 132),
                text: Color::Rgb(245, 237, 224),
                text_muted: Color::Rgb(178, 158, 132),
                text_dim: Color::Rgb(126, 104, 88),
                p1: Color::Rgb(116, 224, 248),
                p2: Color::Rgb(238, 86, 104),
                positive: Color::Rgb(136, 232, 152),
                negative: Color::Rgb(242, 92, 108),
                warning: Color::Rgb(248, 206, 108),
                status_fg: Color::Rgb(245, 224, 168),
                replace_badge: Color::Rgb(236, 128, 255),
            },
            ThemeId::Wireframe => ThemePalette {
                bg: Color::Reset,
                panel_bg: Color::Reset,
                card_matte: Color::Rgb(30, 32, 44),
                border: Color::DarkGray,
                border_focus: Color::LightYellow,
                border_subtle: Color::DarkGray,
                accent: Color::LightYellow,
                accent_alt: Color::LightCyan,
                crimson: Color::LightRed,
                select_bg: Color::Rgb(54, 46, 24),
                select_fg: Color::LightYellow,
                text: Color::White,
                text_muted: Color::Gray,
                text_dim: Color::DarkGray,
                p1: Color::LightCyan,
                p2: Color::LightRed,
                positive: Color::LightGreen,
                negative: Color::LightRed,
                warning: Color::Yellow,
                status_fg: Color::Yellow,
                replace_badge: Color::LightMagenta,
            },
            ThemeId::FF7Classic => ThemePalette {
                bg: Color::Rgb(10, 22, 68),
                panel_bg: Color::Rgb(14, 32, 92),
                card_matte: Color::Rgb(24, 48, 124),
                border: Color::Rgb(218, 228, 245),
                border_focus: Color::Rgb(255, 224, 96),
                border_subtle: Color::Rgb(84, 118, 186),
                accent: Color::Rgb(255, 224, 96),
                accent_alt: Color::Rgb(120, 215, 255),
                crimson: Color::Rgb(230, 82, 106),
                select_bg: Color::Rgb(36, 74, 168),
                select_fg: Color::Rgb(255, 232, 128),
                text: Color::Rgb(240, 246, 255),
                text_muted: Color::Rgb(176, 206, 245),
                text_dim: Color::Rgb(126, 160, 212),
                p1: Color::Rgb(110, 232, 255),
                p2: Color::Rgb(255, 118, 128),
                positive: Color::Rgb(128, 245, 158),
                negative: Color::Rgb(255, 110, 120),
                warning: Color::Rgb(255, 224, 96),
                status_fg: Color::Rgb(255, 228, 118),
                replace_badge: Color::Rgb(240, 148, 255),
            },
            ThemeId::Mako => ThemePalette {
                bg: Color::Rgb(5, 18, 14),
                panel_bg: Color::Rgb(8, 28, 22),
                card_matte: Color::Rgb(16, 48, 38),
                border: Color::Rgb(42, 138, 108),
                border_focus: Color::Rgb(118, 255, 198),
                border_subtle: Color::Rgb(26, 84, 66),
                accent: Color::Rgb(118, 255, 198),
                accent_alt: Color::Rgb(76, 226, 208),
                crimson: Color::Rgb(62, 206, 156),
                select_bg: Color::Rgb(18, 74, 54),
                select_fg: Color::Rgb(158, 255, 216),
                text: Color::Rgb(210, 252, 234),
                text_muted: Color::Rgb(132, 206, 178),
                text_dim: Color::Rgb(74, 146, 120),
                p1: Color::Rgb(92, 255, 184),
                p2: Color::Rgb(255, 134, 110),
                positive: Color::Rgb(120, 255, 156),
                negative: Color::Rgb(255, 116, 102),
                warning: Color::Rgb(230, 246, 112),
                status_fg: Color::Rgb(118, 255, 198),
                replace_badge: Color::Rgb(224, 152, 255),
            },
            ThemeId::GoldSaucer => ThemePalette {
                bg: Color::Rgb(20, 10, 34),
                panel_bg: Color::Rgb(30, 14, 52),
                card_matte: Color::Rgb(46, 24, 76),
                border: Color::Rgb(152, 86, 214),
                border_focus: Color::Rgb(255, 214, 74),
                border_subtle: Color::Rgb(96, 52, 142),
                accent: Color::Rgb(255, 214, 74),
                accent_alt: Color::Rgb(236, 118, 255),
                crimson: Color::Rgb(226, 68, 148),
                select_bg: Color::Rgb(84, 30, 132),
                select_fg: Color::Rgb(255, 226, 112),
                text: Color::Rgb(252, 242, 255),
                text_muted: Color::Rgb(202, 172, 232),
                text_dim: Color::Rgb(142, 104, 184),
                p1: Color::Rgb(102, 236, 255),
                p2: Color::Rgb(255, 104, 168),
                positive: Color::Rgb(132, 248, 168),
                negative: Color::Rgb(255, 104, 140),
                warning: Color::Rgb(255, 214, 74),
                status_fg: Color::Rgb(255, 214, 74),
                replace_badge: Color::Rgb(248, 156, 255),
            },
            ThemeId::AmberCrt => ThemePalette {
                bg: Color::Rgb(20, 13, 4),
                panel_bg: Color::Rgb(30, 20, 6),
                card_matte: Color::Rgb(46, 30, 10),
                border: Color::Rgb(176, 118, 32),
                border_focus: Color::Rgb(255, 208, 92),
                border_subtle: Color::Rgb(112, 74, 20),
                accent: Color::Rgb(255, 208, 92),
                accent_alt: Color::Rgb(255, 176, 64),
                crimson: Color::Rgb(232, 128, 38),
                select_bg: Color::Rgb(86, 54, 14),
                select_fg: Color::Rgb(255, 224, 128),
                text: Color::Rgb(255, 226, 148),
                text_muted: Color::Rgb(214, 158, 66),
                text_dim: Color::Rgb(148, 102, 34),
                p1: Color::Rgb(255, 224, 118),
                p2: Color::Rgb(255, 128, 56),
                positive: Color::Rgb(255, 218, 102),
                negative: Color::Rgb(255, 112, 52),
                warning: Color::Rgb(255, 198, 72),
                status_fg: Color::Rgb(255, 208, 92),
                replace_badge: Color::Rgb(255, 192, 124),
            },
            ThemeId::Mono => ThemePalette {
                bg: Color::Reset,
                panel_bg: Color::Reset,
                card_matte: Color::Rgb(28, 28, 28),
                border: Color::Gray,
                border_focus: Color::White,
                border_subtle: Color::DarkGray,
                accent: Color::White,
                accent_alt: Color::Gray,
                crimson: Color::Gray,
                select_bg: Color::White,
                select_fg: Color::Black,
                text: Color::White,
                text_muted: Color::Gray,
                text_dim: Color::DarkGray,
                p1: Color::White,
                p2: Color::Gray,
                positive: Color::White,
                negative: Color::Gray,
                warning: Color::White,
                status_fg: Color::White,
                replace_badge: Color::White,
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
    /// Gently lifted inner card matte so dark pixel sprites (e.g. `#145 Shadowblood Queen`) pop clearly.
    pub card_matte: Color,
    pub border: Color,
    pub border_focus: Color,
    pub border_subtle: Color,
    pub accent: Color,
    pub accent_alt: Color,
    pub crimson: Color,
    /// Full-row inverted highlight strip background for focused menu & hub entries.
    pub select_bg: Color,
    /// Full-row inverted highlight strip foreground.
    pub select_fg: Color,
    pub text: Color,
    pub text_muted: Color,
    pub text_dim: Color,
    pub p1: Color,
    pub p2: Color,
    pub positive: Color,
    pub negative: Color,
    pub warning: Color,
    pub status_fg: Color,
    /// High-contrast accent for replacement card (`⇄`) badges across all themes.
    pub replace_badge: Color,
}
