// SPDX-License-Identifier: GPL-3.0-only
//! Royal FF7 Rebirth Queen's Blood Title Screen (`screens/title.rs`, Wave 16-Rework):
//! - Single unified antique-gold double-bordered royal crimson-velvet stage (zero floating boxes).
//! - Restrained 30fps crimson/gold velvet ember backdrop (frozen when `AnimSpeed::Instant`).
//! - Pixel gold crown with crimson ruby + 4-row vertical-gradient solid-block `QUEEN'S BLOOD` logo
//!   (3-row compact block logo on 80×24 — never degrades to a single plain text line).
//! - Golden-ratio unified split stage:
//!   - Left (~54%): spacious 5-item menu with full-row crimson-gold inverted highlight bar.
//!   - Right (~46%, wide terminals `>= 96×28`): mounted physical gold-bordered Queen's Blood
//!     showcase card (`#145 Shadowblood Queen`, active deck Ace, `#143 Sephiroth`, `#012 Cactuar`
//!     + live theme swatches, `#086 Cloud`) reacting live to menu focus on warm lifted card matte.
//! - Dedicated minimalist single-row footer (zero `status_line` debug logs, zero duplicate hints).

use crate::app::{App, TitleItem};
use crate::input::AnimSpeed;
use crate::renderer::halfblock::{BackdropMode, SpriteSize, render_sprite_on_bg};
use crate::screens::tour::{tour_entry, tour_total_entries};
use crate::theme::{ThemeId, ThemePalette};
use crate::widgets::{draw_centered_text, tr4, truncate_ellipsis, truncate_width};
use qbt_core::{
    CardId, DraftPhase, Locale, Placement, Rarity, SHADOWBLOOD_QUEEN_CARD_ID,
    TUTORIAL_LESSON_COUNT, TournamentStatus, analyze_deck_curve_with_catalog,
};
use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};
use unicode_width::UnicodeWidthStr;

const CLOUD_CARD_ID: CardId = 86;
const SEPHIROTH_CARD_ID: CardId = 143;
const CACTUAR_CARD_ID: CardId = 12;

/// 4-row solid halfblock `QUEEN'S BLOOD` logo (exact 65 display columns, width-1 safe glyphs only).
const LOGO_4ROW: [&str; 4] = [
    "▄███▄ █   █ ████ ████ █▄  █ ▀█ ▄███   ███▄ █    ▄███▄ ▄███▄ ████▄",
    "█   █ █   █ █▄▄  █▄▄  ██▄ █ ▀  █▄▄    █▄▄▀ █    █   █ █   █ █   █",
    "█ ▄ █ █   █ █▀▀  █▀▀  █ ▀██     ▀▀█   █▀▀▄ █    █   █ █   █ █   █",
    "▀██▀▄ ▀███▀ ████ ████ █  ▀█    ███▀   ███▀ ████ ▀███▀ ▀███▀ ████▀",
];

/// 3-row compact solid halfblock `QUEEN'S BLOOD` logo for 80×24 terminals (exact 65 display columns).
const LOGO_3ROW: [&str; 3] = [
    "▄███▄ █   █ ████ ████ █▄  █ ▀█ ▄███   ███▄ █    ▄███▄ ▄███▄ ████▄",
    "█ ▄ █ █   █ ███  ███  █▀█▄█     ▀▀█   ███▀ █    █   █ █   █ █   █",
    "▀██▀▄ ▀███▀ ████ ████ █  ▀█    ███▀   ███▀ ████ ▀███▀ ▀███▀ ████▀",
];

pub fn render_title(frame: &mut Frame, app: &mut App, area: Rect) {
    app.hit_map.title_items.clear();
    app.hit_map.title_btn_locale = None;

    if area.width < 20 || area.height < 10 {
        return;
    }

    let th = app.theme.palette();

    // Split off the dedicated 1-row clean footer (never uses debug `status_line`)
    let body_h = area.height.saturating_sub(1);
    let stage_viewport = Rect::new(area.x, area.y, area.width, body_h);
    let footer_rect = Rect::new(area.x, area.y + body_h, area.width, 1);

    // Center the unified royal tableau frame with tasteful margins on ultra-wide / tall displays
    let stage_w = stage_viewport.width.min(118);
    let stage_h = stage_viewport.height.min(42);
    let stage_x = stage_viewport.x + stage_viewport.width.saturating_sub(stage_w) / 2;
    let stage_y = stage_viewport.y + stage_viewport.height.saturating_sub(stage_h) / 2;
    let stage = Rect::new(stage_x, stage_y, stage_w, stage_h);

    // Paint the single unified royal antique-gold frame & rich velvet canvas
    let frame_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(th.border));
    let inner = frame_block.inner(stage);
    frame.render_widget(frame_block, stage);

    // Integrated subtle top-border emblem & clickable `[L]` language selector pill (zero extra boxes)
    render_stage_top_ornaments(frame, app, stage, &th);

    // Restrained 30fps velvet embers across empty background before drawing content
    draw_velvet_embers(frame.buffer_mut(), inner, app, &th);

    if inner.width < 24 || inner.height < 8 {
        render_title_footer(frame, app, footer_rect, &th);
        return;
    }

    let show_card = area.width >= 96 && area.height >= 28;
    let tall_hero = inner.height >= 26;
    let med_hero = inner.height >= 22;
    let hero_h: u16 = if tall_hero {
        9
    } else if med_hero {
        8
    } else {
        5
    };

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(hero_h), Constraint::Min(6)])
        .split(inner);

    render_hero_banner(frame, app, sections[0], tall_hero, med_hero, &th);

    if show_card {
        let mid_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(54),
                Constraint::Length(1),
                Constraint::Percentage(46),
            ])
            .split(sections[1]);

        render_title_menu_column(frame, app, mid_cols[0], &th);
        draw_vertical_hairline(frame.buffer_mut(), mid_cols[1], &th);
        render_showcase_card(frame, app, mid_cols[2], &th);
    } else {
        render_title_menu_column(frame, app, sections[1], &th);
    }

    render_title_footer(frame, app, footer_rect, &th);
}

fn render_stage_top_ornaments(frame: &mut Frame, app: &mut App, stage: Rect, th: &ThemePalette) {
    if stage.width < 32 {
        return;
    }
    let buf = frame.buffer_mut();
    let top_y = stage.y;

    // Left subtle title engraving on the top double rail
    let engrave = " ╡ QUEEN'S BLOOD TUI ╞ ";
    if stage.width >= 48 {
        buf.set_string(
            stage.x + 3,
            top_y,
            engrave,
            Style::default()
                .fg(th.border_focus)
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        );
    }

    // Right clickable Language pill engraved cleanly onto the top double rail
    let g = app.glyphs();
    let lang_pill = if g.is_gamepad() {
        format!(" {} ", app.locale.label())
    } else {
        format!(" [L] {} ", app.locale.label())
    };
    let pill_w = lang_pill.width() as u16;
    if pill_w + 6 < stage.width {
        let px = stage.x + stage.width - pill_w - 3;
        let pill_rect = Rect::new(px, top_y, pill_w, 1);
        app.hit_map.title_btn_locale = Some(pill_rect);
        let pill_style = if app.hovered_title_locale {
            Style::default()
                .fg(th.panel_bg)
                .bg(th.border_focus)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(th.accent)
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD)
        };
        buf.set_string(px, top_y, &lang_pill, pill_style);
    }
}

/// Restrained, ultra-subtle dark crimson & antique-gold drifting velvet embers.
/// Frozen at phase 0 when `AnimSpeed::Instant` is selected.
fn draw_velvet_embers(buf: &mut Buffer, area: Rect, app: &App, th: &ThemePalette) {
    if area.width < 20 || area.height < 10 {
        return;
    }
    // Skip ambient embers on transparent/wireframe/mono backgrounds to stay ultra-crisp
    if th.panel_bg == Color::Reset || app.theme == ThemeId::Mono {
        return;
    }

    let phase = if app.controls.anim_speed == AnimSpeed::Instant {
        0u64
    } else {
        app.ambient_elapsed_ms / 180
    };

    let (c_dim, c_mid, c_warm, c_gold) = match app.theme {
        ThemeId::QueensBlood => (
            Color::Rgb(54, 18, 28),
            Color::Rgb(88, 24, 38),
            Color::Rgb(138, 36, 52),
            Color::Rgb(126, 94, 48),
        ),
        ThemeId::FF7Classic => (
            Color::Rgb(28, 52, 124),
            Color::Rgb(46, 80, 166),
            Color::Rgb(78, 122, 206),
            Color::Rgb(152, 134, 72),
        ),
        ThemeId::Mako => (
            Color::Rgb(16, 54, 42),
            Color::Rgb(26, 86, 66),
            Color::Rgb(42, 126, 96),
            Color::Rgb(66, 152, 126),
        ),
        ThemeId::GoldSaucer => (
            Color::Rgb(56, 26, 92),
            Color::Rgb(88, 42, 140),
            Color::Rgb(132, 54, 148),
            Color::Rgb(156, 128, 52),
        ),
        ThemeId::AmberCrt => (
            Color::Rgb(56, 36, 10),
            Color::Rgb(86, 56, 16),
            Color::Rgb(126, 82, 24),
            Color::Rgb(152, 106, 36),
        ),
        _ => return,
    };

    for dy in 1..area.height.saturating_sub(1) {
        let y = area.y + dy;
        for dx in 2..area.width.saturating_sub(2) {
            let x = area.x + dx;
            let hash = (dx as u64)
                .wrapping_mul(37)
                .wrapping_add((dy as u64).wrapping_mul(91))
                .wrapping_add((dx as u64 ^ dy as u64).wrapping_mul(17));
            if !hash.is_multiple_of(83) {
                continue;
            }
            let wave = (phase.wrapping_add(hash / 83)) % 12;
            let (sym, color) = match wave {
                0 | 1 | 11 => continue,
                2 | 10 => ("·", c_dim),
                3 | 9 => ("·", c_mid),
                4 | 8 => ("∙", c_warm),
                5 | 7 => ("·", c_gold),
                _ => ("∙", c_mid),
            };
            buf[(x, y)]
                .set_symbol(sym)
                .set_style(Style::default().fg(color).bg(th.panel_bg));
        }
    }
}

fn logo_gradient_colors(theme: ThemeId, th: &ThemePalette) -> [Color; 4] {
    match theme {
        ThemeId::QueensBlood => [
            Color::Rgb(255, 232, 148), // Radiant bright gold
            Color::Rgb(228, 184, 92),  // Antique bronze gold
            Color::Rgb(218, 122, 68),  // Warm burnished copper
            Color::Rgb(196, 42, 62),   // Royal crimson
        ],
        ThemeId::FF7Classic => [
            Color::Rgb(255, 238, 140),
            Color::Rgb(255, 214, 92),
            Color::Rgb(146, 222, 255),
            Color::Rgb(92, 186, 255),
        ],
        ThemeId::Mako => [
            Color::Rgb(186, 255, 224),
            Color::Rgb(118, 255, 198),
            Color::Rgb(68, 222, 178),
            Color::Rgb(42, 168, 134),
        ],
        ThemeId::GoldSaucer => [
            Color::Rgb(255, 234, 128),
            Color::Rgb(255, 196, 78),
            Color::Rgb(236, 118, 255),
            Color::Rgb(196, 72, 228),
        ],
        ThemeId::AmberCrt => [
            Color::Rgb(255, 236, 152),
            Color::Rgb(255, 208, 92),
            Color::Rgb(236, 164, 52),
            Color::Rgb(196, 116, 32),
        ],
        ThemeId::Wireframe => [
            Color::LightYellow,
            Color::Yellow,
            Color::LightRed,
            Color::Red,
        ],
        ThemeId::Mono => [th.border_focus, th.text, th.text_muted, th.border],
    }
}

fn render_hero_banner(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    tall_hero: bool,
    med_hero: bool,
    th: &ThemePalette,
) {
    if area.width < 30 || area.height < 4 {
        return;
    }
    let grad = logo_gradient_colors(app.theme, th);
    let mut y = area.y;

    if tall_hero {
        y += 1; // Top velvet breathing row
    }

    // 1. Pixel Gold Crown with Crimson Ruby centerpiece (on medium & tall viewports)
    if (tall_hero || med_hero) && y + 1 < area.y + area.height {
        let crown_w: u16 = 11;
        let cx = area.x + area.width.saturating_sub(crown_w) / 2;
        // Row 0: ▄   ▄█▄   ▄
        let row0 = Line::from(vec![
            Span::styled("▄", Style::default().fg(grad[0]).bg(th.panel_bg)),
            Span::styled("   ", Style::default().bg(th.panel_bg)),
            Span::styled("▄", Style::default().fg(grad[1]).bg(th.panel_bg)),
            Span::styled(
                "█",
                Style::default()
                    .fg(th.crimson)
                    .bg(th.panel_bg)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("▄", Style::default().fg(grad[1]).bg(th.panel_bg)),
            Span::styled("   ", Style::default().bg(th.panel_bg)),
            Span::styled("▄", Style::default().fg(grad[0]).bg(th.panel_bg)),
        ]);
        // Row 1: ▀███▄█▄███▀
        let row1 = Line::from(vec![
            Span::styled("▀███", Style::default().fg(grad[1]).bg(th.panel_bg)),
            Span::styled("▄", Style::default().fg(grad[0]).bg(th.panel_bg)),
            Span::styled(
                "█",
                Style::default()
                    .fg(th.crimson)
                    .bg(th.panel_bg)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("▄", Style::default().fg(grad[0]).bg(th.panel_bg)),
            Span::styled("███▀", Style::default().fg(grad[1]).bg(th.panel_bg)),
        ]);
        frame.render_widget(Paragraph::new(row0), Rect::new(cx, y, crown_w, 1));
        frame.render_widget(Paragraph::new(row1), Rect::new(cx, y + 1, crown_w, 1));
        y += 2;
    }

    // 2. Vertical-gradient solid-block `QUEEN'S BLOOD` Logo (4-row full or 3-row compact)
    let buf = frame.buffer_mut();
    if tall_hero || med_hero {
        for (idx, &row) in LOGO_4ROW.iter().enumerate() {
            if y >= area.y + area.height {
                break;
            }
            draw_centered_text(
                buf,
                area,
                y,
                &truncate_width(row, area.width.saturating_sub(2) as usize),
                Style::default()
                    .fg(grad[idx])
                    .bg(th.panel_bg)
                    .add_modifier(Modifier::BOLD),
            );
            y += 1;
        }
    } else {
        let compact_grad = [grad[0], grad[1], grad[3]];
        for (idx, &row) in LOGO_3ROW.iter().enumerate() {
            if y >= area.y + area.height {
                break;
            }
            draw_centered_text(
                buf,
                area,
                y,
                &truncate_width(row, area.width.saturating_sub(2) as usize),
                Style::default()
                    .fg(compact_grad[idx])
                    .bg(th.panel_bg)
                    .add_modifier(Modifier::BOLD),
            );
            y += 1;
        }
    }

    // 3. Ornate localized subtitle: `━━━━  FINAL FANTASY VII · 女王之血  ━━━━`
    if y < area.y + area.height {
        let sub = tr4(
            app.locale,
            "━━━━  FINAL FANTASY VII · 女王之血  ━━━━",
            "━━━━  FINAL FANTASY VII · 女王之血  ━━━━",
            "━━━━  FINAL FANTASY VII · QUEEN'S BLOOD  ━━━━",
            "━━━━  FINAL FANTASY VII · クイーンズ・ブラッド  ━━━━",
        );
        draw_centered_text(
            buf,
            area,
            y,
            &truncate_ellipsis(sub, area.width.saturating_sub(2) as usize),
            Style::default().fg(th.text_muted).bg(th.panel_bg),
        );
        y += 1;
    }

    // 4. Full-width antique gold hairline divider separating hero from main stage
    if y < area.y + area.height {
        let rule_w = area.width.saturating_sub(4) as usize;
        if rule_w >= 8 {
            let half = rule_w.saturating_sub(3) / 2;
            let rule = format!("{} ★ {}", "─".repeat(half), "─".repeat(half));
            draw_centered_text(
                buf,
                area,
                y,
                &rule,
                Style::default().fg(th.border_subtle).bg(th.panel_bg),
            );
        }
    }
}

fn draw_vertical_hairline(buf: &mut Buffer, area: Rect, th: &ThemePalette) {
    if area.width == 0 || area.height < 4 {
        return;
    }
    for y in (area.y + 1)..(area.y + area.height.saturating_sub(1)) {
        buf[(area.x, y)]
            .set_symbol("│")
            .set_style(Style::default().fg(th.border_subtle).bg(th.panel_bg));
    }
}

fn render_title_menu_column(frame: &mut Frame, app: &mut App, area: Rect, th: &ThemePalette) {
    if area.width < 24 || area.height < 5 {
        return;
    }

    let items = TitleItem::ALL;
    let count = items.len();
    let stride: u16 = if area.height >= (count as u16) * 3 + 4 {
        3
    } else if area.height >= (count as u16) * 2 + 2 {
        2
    } else {
        1
    };

    // Total visual height occupied by the 5 menu rows (subtract trailing gap on the last row)
    let block_h = (count as u16) * stride;
    let start_y = area.y + area.height.saturating_sub(block_h) / 2;

    // Give spacious horizontal breathing room inside the unified velvet stage
    let row_w = area.width.saturating_sub(6).clamp(24, 54);
    let row_x = area.x + area.width.saturating_sub(row_w) / 2;

    let rank = app.blood_rank();
    let col = app.career_collection();
    let resume = resumable_badge(app);

    let buf = frame.buffer_mut();
    for (idx, item) in items.iter().copied().enumerate() {
        let y = start_y + (idx as u16) * stride;
        if y >= area.y + area.height {
            break;
        }
        let selected = idx == app.title_cursor;
        let hit_h = if stride >= 2 && y + 1 < area.y + area.height {
            2
        } else {
            1
        };
        let rect = Rect::new(row_x, y, row_w, hit_h);
        app.hit_map.title_items.push((item, rect));

        let (label, right_badge, sub_caption) = title_item_copy(app, item, &rank, &col, &resume);

        if selected {
            // Paint full-row royal crimson inverted highlight strip!
            for x in row_x..(row_x + row_w) {
                buf[(x, y)]
                    .set_symbol(" ")
                    .set_style(Style::default().bg(th.select_bg).fg(th.select_fg));
            }
            // Bright gold left bar `▌` + pointer `▶`
            buf.set_string(
                row_x,
                y,
                "▌",
                Style::default()
                    .fg(th.border_focus)
                    .bg(th.select_bg)
                    .add_modifier(Modifier::BOLD),
            );
            let title_str = format!(" ▶ {label}");
            let badge_w = right_badge.width();
            let max_title_w = (row_w as usize).saturating_sub(badge_w + 4);
            buf.set_string(
                row_x + 1,
                y,
                truncate_ellipsis(&title_str, max_title_w),
                Style::default()
                    .fg(th.select_fg)
                    .bg(th.select_bg)
                    .add_modifier(Modifier::BOLD),
            );
            if !right_badge.is_empty() && (row_w as usize) > badge_w + 10 {
                let bx = row_x + row_w - (badge_w as u16) - 2;
                let badge_fg = if item == TitleItem::Play && resume.is_some() {
                    th.positive
                } else {
                    th.text
                };
                buf.set_string(
                    bx,
                    y,
                    &right_badge,
                    Style::default()
                        .fg(badge_fg)
                        .bg(th.select_bg)
                        .add_modifier(Modifier::BOLD),
                );
            }
            if stride >= 2 && y + 1 < area.y + area.height && !sub_caption.is_empty() {
                buf.set_string(
                    row_x,
                    y + 1,
                    "│",
                    Style::default().fg(th.crimson).bg(th.panel_bg),
                );
                let cap_budget = (row_w as usize).saturating_sub(5);
                buf.set_string(
                    row_x + 4,
                    y + 1,
                    truncate_ellipsis(&sub_caption, cap_budget),
                    Style::default().fg(th.text_muted).bg(th.panel_bg),
                );
            }
        } else {
            let title_str = format!("   {label}");
            let badge_w = right_badge.width();
            let max_title_w = (row_w as usize).saturating_sub(badge_w + 4);
            buf.set_string(
                row_x + 1,
                y,
                truncate_ellipsis(&title_str, max_title_w),
                Style::default().fg(th.text).bg(th.panel_bg),
            );
            if !right_badge.is_empty() && (row_w as usize) > badge_w + 10 {
                let bx = row_x + row_w - (badge_w as u16) - 2;
                let badge_fg = if item == TitleItem::Play && resume.is_some() {
                    th.positive
                } else {
                    th.text_dim
                };
                buf.set_string(
                    bx,
                    y,
                    &right_badge,
                    Style::default().fg(badge_fg).bg(th.panel_bg),
                );
            }
        }
    }
}

fn title_item_copy(
    app: &App,
    item: TitleItem,
    rank: &qbt_core::BloodRankInfo,
    col: &qbt_core::CareerCollection,
    resume: &Option<String>,
) -> (&'static str, String, String) {
    match item {
        TitleItem::Play => {
            let label = tr4(
                app.locale,
                "开始游玩",
                "開始遊玩",
                "Play Queen's Blood",
                "ゲームを始める",
            );
            let badge = if let Some(res) = resume {
                format!("★ {res}")
            } else if app.career_mode {
                tr4(
                    app.locale,
                    format_career_tag(app.locale, rank.rank),
                    format_career_tag(app.locale, rank.rank),
                    format_career_tag(app.locale, rank.rank),
                    format_career_tag(app.locale, rank.rank),
                )
                .to_string()
            } else {
                tr4(
                    app.locale,
                    "自由全卡",
                    "自由全卡",
                    "Free Play",
                    "フリー対戦",
                )
                .to_string()
            };
            let sub = tr4(
                app.locale,
                "世界巡回 · 第八神罗丸锦标赛 · 金碟游乐场 · 嘉年华 · 自由/轮抽",
                "世界巡迴 · 第八神羅丸錦標賽 · 金碟遊樂場 · 嘉年華 · 自由/輪抽",
                "World Tour · Shinra-8 · Gold Saucer · Carnival · Free & Draft",
                "ワールドツアー・第八神羅丸大会・ゴールドソーサー・各種対戦",
            )
            .to_string();
            let sub = if app.storage.data.active_expedition.is_some() {
                format!(
                    "{} · {}",
                    super::expedition::title(app.locale),
                    super::expedition::record(app)
                )
            } else {
                sub
            };
            (label, badge, sub)
        }
        TitleItem::DecksAndCodex => {
            let label = tr4(
                app.locale,
                "牌组与图鉴",
                "牌組與圖鑑",
                "Decks & Codex",
                "デッキ・図鑑",
            );
            let badge = match app.locale {
                Locale::ZhCn => format!("图鉴 {}/{}", col.unlocked_unique, col.total_unique),
                Locale::ZhTw => format!("圖鑑 {}/{}", col.unlocked_unique, col.total_unique),
                Locale::En => format!("{}/{} Cards", col.unlocked_unique, col.total_unique),
                Locale::Ja => format!("収集 {}/{}", col.unlocked_unique, col.total_unique),
            };
            let sub = tr4(
                app.locale,
                "8 槽自建构筑 · QBC1- 分享码 · 166 卡像素立绘鉴赏台",
                "8 槽自建構築 · QBC1- 分享碼 · 166 卡像素立繪鑑賞台",
                "8 Custom Slots · QBC1- Share Codes · 166 HD Pixel Art Gallery",
                "自作デッキ8枠・QBC1コード共有・166枚ドット絵鑑賞台",
            )
            .to_string();
            (label, badge, sub)
        }
        TitleItem::HonorAndStats => {
            let label = tr4(
                app.locale,
                "荣誉与战绩",
                "榮譽與戰績",
                "Honor & Stats",
                "戦績と栄誉",
            );
            let badge = format!("Lv.{} {}", rank.rank, rank.title(app.locale));
            let sub = tr4(
                app.locale,
                "战血 12 段位阶梯 · 九大区域征服进度 · 金碟奖牌墙",
                "戰血 12 段位階梯 · 九大區域征服進度 · 金碟獎牌牆",
                "12 Blood Hunter Ranks · 9 Regions · Gold Saucer Trophy Hall",
                "バウター12階級・全9エリア制覇状況・サバイバルメダル",
            )
            .to_string();
            (label, badge, sub)
        }
        TitleItem::Settings => {
            let label = tr4(
                app.locale,
                "系统设置",
                "系統設定",
                "System Settings",
                "システム設定",
            );
            let badge = app.theme.code().to_string();
            let sub = tr4(
                app.locale,
                "7 套主题配色 · 四语切换 · 动画速度 · 键鼠与多协议手柄",
                "7 套主題配色 · 四語切換 · 動畫速度 · 鍵鼠與多協議手把",
                "7 Themes · 4 Languages · Speed · Keyboard & Multi-Gamepad",
                "7種のテーマ・4言語・演出速度・キー＆コントローラー設定",
            )
            .to_string();
            (label, badge, sub)
        }
        TitleItem::Exit => {
            let label = tr4(
                app.locale,
                "退出游戏",
                "退出遊戲",
                "Exit Game",
                "ゲーム終了",
            );
            let badge = tr4(
                app.locale,
                "安全保存",
                "安全儲存",
                "Save & Quit",
                "保存終了",
            )
            .into();
            let sub = tr4(
                app.locale,
                "保存全部牌组、生涯进度与系统偏好并离开牌桌",
                "儲存全部牌組、生涯進度與系統偏好並離開牌桌",
                "Save all decks, career progress, and preferences",
                "デッキ・進捗・設定を保存して終了します",
            )
            .to_string();
            (label, badge, sub)
        }
    }
}

fn format_career_tag(locale: Locale, rank: u8) -> &'static str {
    match (locale, rank) {
        (Locale::ZhCn | Locale::ZhTw, 1) => "生涯 · Lv.1",
        (Locale::ZhCn | Locale::ZhTw, 2) => "生涯 · Lv.2",
        (Locale::ZhCn | Locale::ZhTw, 3) => "生涯 · Lv.3",
        (Locale::ZhCn | Locale::ZhTw, 4) => "生涯 · Lv.4",
        (Locale::ZhCn | Locale::ZhTw, 5) => "生涯 · Lv.5",
        (Locale::ZhCn | Locale::ZhTw, 6) => "生涯 · Lv.6",
        (Locale::ZhCn | Locale::ZhTw, 7) => "生涯 · Lv.7",
        (Locale::ZhCn | Locale::ZhTw, 8) => "生涯 · Lv.8",
        (Locale::ZhCn | Locale::ZhTw, 9) => "生涯 · Lv.9",
        (Locale::ZhCn | Locale::ZhTw, 10) => "生涯 · Lv.10",
        (Locale::ZhCn | Locale::ZhTw, 11) => "生涯 · Lv.11",
        (Locale::ZhCn | Locale::ZhTw, _) => "生涯 · Lv.12",
        (Locale::En, 1) => "Career · Lv.1",
        (Locale::En, 2) => "Career · Lv.2",
        (Locale::En, 3) => "Career · Lv.3",
        (Locale::En, 4) => "Career · Lv.4",
        (Locale::En, 5) => "Career · Lv.5",
        (Locale::En, 6) => "Career · Lv.6",
        (Locale::En, 7) => "Career · Lv.7",
        (Locale::En, 8) => "Career · Lv.8",
        (Locale::En, 9) => "Career · Lv.9",
        (Locale::En, 10) => "Career · Lv.10",
        (Locale::En, 11) => "Career · Lv.11",
        (Locale::En, _) => "Career · Lv.12",
        (Locale::Ja, 1) => "キャリア Lv.1",
        (Locale::Ja, 2) => "キャリア Lv.2",
        (Locale::Ja, 3) => "キャリア Lv.3",
        (Locale::Ja, 4) => "キャリア Lv.4",
        (Locale::Ja, 5) => "キャリア Lv.5",
        (Locale::Ja, 6) => "キャリア Lv.6",
        (Locale::Ja, 7) => "キャリア Lv.7",
        (Locale::Ja, 8) => "キャリア Lv.8",
        (Locale::Ja, 9) => "キャリア Lv.9",
        (Locale::Ja, 10) => "キャリア Lv.10",
        (Locale::Ja, 11) => "キャリア Lv.11",
        (Locale::Ja, _) => "キャリア Lv.12",
    }
}

/// Pick the ace / centerpiece card of the player's currently equipped Active Battle Deck.
fn active_deck_ace_card_id(app: &App) -> CardId {
    let cards = app.active_deck_cards();
    cards
        .iter()
        .copied()
        .filter_map(|id| app.card_def(id))
        .max_by_key(|def| {
            let rarity_bonus = match def.rarity {
                Rarity::Legendary => 100,
                Rarity::Standard | Rarity::Token => 0,
            };
            (rarity_bonus, def.power, def.id)
        })
        .map(|def| def.id)
        .unwrap_or(CLOUD_CARD_ID)
}

/// Render the mounted physical gold-bordered Queen's Blood showcase card on the right half-stage,
/// reacting dynamically to the currently highlighted menu item!
fn render_showcase_card(frame: &mut Frame, app: &App, area: Rect, th: &ThemePalette) {
    if area.width < 28 || area.height < 14 {
        return;
    }

    let focused = TitleItem::ALL[app.title_cursor.min(TitleItem::ALL.len() - 1)];
    let (card_id, flavor, show_swatches) = match focused {
        TitleItem::Play => {
            let rank = app.blood_rank();
            let flavor = if let Some(res) = resumable_badge(app) {
                format!("★ {res}")
            } else {
                match app.locale {
                    Locale::ZhCn => {
                        format!("血之誓约 · Lv.{} {}", rank.rank, rank.title(app.locale))
                    }
                    Locale::ZhTw => {
                        format!("血之誓約 · Lv.{} {}", rank.rank, rank.title(app.locale))
                    }
                    Locale::En => format!(
                        "Oath of Blood · Lv.{} {}",
                        rank.rank,
                        rank.title(app.locale)
                    ),
                    Locale::Ja => format!("血の誓約 · Lv.{} {}", rank.rank, rank.title(app.locale)),
                }
            };
            (SHADOWBLOOD_QUEEN_CARD_ID, flavor, false)
        }
        TitleItem::DecksAndCodex => {
            let ace_id = active_deck_ace_card_id(app);
            let deck = app.active_deck_cards();
            let curve = analyze_deck_curve_with_catalog(&deck, app.catalog);
            let flavor = format!(
                "{} · R1:{} R2:{} R3:{} ⇄:{}",
                truncate_ellipsis(&app.active_deck_label(), 12),
                curve.ranks.rank1,
                curve.ranks.rank2,
                curve.ranks.rank3,
                curve.ranks.replace
            );
            (ace_id, flavor, false)
        }
        TitleItem::HonorAndStats => {
            let col = app.career_collection();
            let tour_total = tour_total_entries();
            let tour_done = (0..tour_total)
                .filter_map(tour_entry)
                .filter(|c| app.storage.is_challenger_defeated(c.npc_id()))
                .count();
            let flavor = match app.locale {
                Locale::ZhCn => {
                    format!(
                        "巡回 {tour_done}/{tour_total} · 图鉴 {}/{}",
                        col.unlocked_unique, col.total_unique
                    )
                }
                Locale::ZhTw => {
                    format!(
                        "巡迴 {tour_done}/{tour_total} · 圖鑑 {}/{}",
                        col.unlocked_unique, col.total_unique
                    )
                }
                Locale::En => {
                    format!(
                        "Tour {tour_done}/{tour_total} · Cards {}/{}",
                        col.unlocked_unique, col.total_unique
                    )
                }
                Locale::Ja => {
                    format!(
                        "ツアー {tour_done}/{tour_total} · 収集 {}/{}",
                        col.unlocked_unique, col.total_unique
                    )
                }
            };
            (SEPHIROTH_CARD_ID, flavor, false)
        }
        TitleItem::Settings => {
            let flavor = app.theme.label(app.locale).to_string();
            (CACTUAR_CARD_ID, flavor, true)
        }
        TitleItem::Exit => {
            let flavor = tr4(
                app.locale,
                "牌局暂歇 · 静候再赴血之誓约",
                "牌局暫歇 · 靜候再赴血之誓約",
                "Until the next Queen's Blood duel...",
                "また次なる紅の盤面で相見えよう",
            )
            .to_string();
            (CLOUD_CARD_ID, flavor, false)
        }
    };

    let Some(def) = app.card_def(card_id) else {
        return;
    };

    // Physical card proportions: ~36-40 cols wide × ~17-23 rows tall, centered in right stage
    let card_w = area.width.saturating_sub(4).clamp(28, 40);
    let card_h = area.height.saturating_sub(2).clamp(15, 23);
    let cx = area.x + area.width.saturating_sub(card_w) / 2;
    let cy = area.y + area.height.saturating_sub(card_h) / 2;
    let card_rect = Rect::new(cx, cy, card_w, card_h);

    let card_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(th.border_focus));
    let inner = card_block.inner(card_rect);
    frame.render_widget(card_block, card_rect);

    if inner.width < 18 || inner.height < 10 {
        return;
    }

    // Card Top Header Row: Left cost pawns (`● ● ●` or `⇄`), center `#ID`, right `[ P ]` power crest
    let buf = frame.buffer_mut();
    let header_y = inner.y;
    let (cost_str, cost_fg) = match def.placement {
        Placement::Replace => ("⇄ REP", th.replace_badge),
        Placement::Normal => match def.cost {
            1 => ("●", th.accent),
            2 => ("● ●", th.accent),
            3 => ("● ● ●", th.accent),
            _ => ("●", th.accent),
        },
    };
    buf.set_string(
        inner.x + 1,
        header_y,
        cost_str,
        Style::default()
            .fg(cost_fg)
            .bg(th.panel_bg)
            .add_modifier(Modifier::BOLD),
    );
    let id_tag = format!("#{:03}", def.id);
    draw_centered_text(
        buf,
        inner,
        header_y,
        &id_tag,
        Style::default().fg(th.text_dim).bg(th.panel_bg),
    );
    let power_badge = format!(" {} ", def.power);
    let pw = power_badge.width() as u16;
    if inner.width > pw + 2 {
        let px = inner.x + inner.width - pw - 1;
        buf.set_string(
            px,
            header_y,
            &power_badge,
            Style::default()
                .fg(th.select_fg)
                .bg(th.select_bg)
                .add_modifier(Modifier::BOLD),
        );
    }

    // Reserve bottom 3 rows for hairline + card nameplate + flavor/swatches
    let footer_rows: u16 = if show_swatches && inner.height >= 16 {
        4
    } else {
        3
    };
    let art_top = inner.y + 1;
    let art_h = inner.height.saturating_sub(1 + footer_rows);

    // Warm wine-velvet inner card matte (`th.card_matte`) so dark silhouettes pop cleanly!
    if art_h >= 5 {
        let matte_rect = Rect::new(inner.x + 1, art_top, inner.width.saturating_sub(2), art_h);
        let matte_bg = if app.backdrop == BackdropMode::SubtleFrame {
            th.card_matte
        } else {
            th.panel_bg
        };
        for my in matte_rect.y..(matte_rect.y + matte_rect.height) {
            for mx in matte_rect.x..(matte_rect.x + matte_rect.width) {
                buf[(mx, my)]
                    .set_symbol(" ")
                    .set_style(Style::default().bg(matte_bg));
            }
        }
        let spr = app.sprites.resolve(def);
        render_sprite_on_bg(
            buf,
            matte_rect,
            &spr,
            SpriteSize::Detail24,
            app.graphics,
            app.backdrop,
            Some(th.card_matte),
            &def.short_name,
        );
    }

    // Bottom nameplate inside physical gold card
    let rule_y = art_top + art_h;
    if rule_y < inner.y + inner.height {
        let rule = "─".repeat(inner.width.saturating_sub(2) as usize);
        buf.set_string(
            inner.x + 1,
            rule_y,
            rule,
            Style::default().fg(th.border_subtle).bg(th.panel_bg),
        );
    }

    let name_y = rule_y + 1;
    if name_y < inner.y + inner.height {
        let card_name = app.card_name(def.id);
        let rarity_mark = match def.rarity {
            Rarity::Legendary => "★ ",
            Rarity::Standard | Rarity::Token => "",
        };
        let title_line = format!("{rarity_mark}{card_name}");
        draw_centered_text(
            buf,
            inner,
            name_y,
            &truncate_ellipsis(&title_line, inner.width.saturating_sub(2) as usize),
            Style::default()
                .fg(th.border_focus)
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        );
    }

    let flavor_y = name_y + 1;
    if flavor_y < inner.y + inner.height {
        draw_centered_text(
            buf,
            inner,
            flavor_y,
            &truncate_ellipsis(&flavor, inner.width.saturating_sub(2) as usize),
            Style::default().fg(th.text_muted).bg(th.panel_bg),
        );
    }

    // Live theme swatch strip when hovering "System Settings"
    let swatch_y = flavor_y + 1;
    if show_swatches && swatch_y < inner.y + inner.height {
        let swatches = [
            th.panel_bg,
            th.card_matte,
            th.select_bg,
            th.crimson,
            th.border,
            th.border_focus,
            th.p1,
            th.replace_badge,
        ];
        let total_sw_w = (swatches.len() as u16) * 3 - 1;
        let sx = inner.x + inner.width.saturating_sub(total_sw_w) / 2;
        for (i, &c) in swatches.iter().enumerate() {
            let x = sx + (i as u16) * 3;
            if x + 1 < inner.x + inner.width {
                let display = if c == Color::Reset {
                    Color::DarkGray
                } else {
                    c
                };
                buf.set_string(
                    x,
                    swatch_y,
                    "██",
                    Style::default().fg(display).bg(th.panel_bg),
                );
            }
        }
    }
}

/// Title-exclusive single-row minimalist footer:
/// - NEVER renders `app.status_line` (no "已加载 166 卡" debug log clutter!).
/// - Cleanly shows controls on the left and version + GPLv3 license on the right with zero overlap.
fn render_title_footer(frame: &mut Frame, app: &App, area: Rect, th: &ThemePalette) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let buf = frame.buffer_mut();
    for x in area.x..(area.x + area.width) {
        buf[(x, area.y)]
            .set_symbol(" ")
            .set_style(Style::default().bg(th.bg).fg(th.text_dim));
    }

    let g = app.glyphs();
    let left: String = if g.is_gamepad() {
        match app.locale {
            Locale::ZhCn => format!(
                " {} 选择   {} 确认   {} 设置",
                g.dir_ud(),
                g.confirm(),
                g.controls()
            ),
            Locale::ZhTw => format!(
                " {} 選擇   {} 確認   {} 設定",
                g.dir_ud(),
                g.confirm(),
                g.controls()
            ),
            Locale::En => format!(
                " {} Select   {} Confirm   {} Settings",
                g.dir_ud(),
                g.confirm(),
                g.controls()
            ),
            Locale::Ja => format!(
                " {} 選択   {} 決定   {} 設定",
                g.dir_ud(),
                g.confirm(),
                g.controls()
            ),
        }
    } else if area.width >= 96 {
        match app.locale {
            Locale::ZhCn => format!(
                " {} 选择   {} 确认   [T] 主题   [M] 图形   [L] 语言   {} 设置   [Q] 退出",
                g.dir_ud(),
                g.confirm(),
                g.controls()
            ),
            Locale::ZhTw => format!(
                " {} 選擇   {} 確認   [T] 主題   [M] 圖形   [L] 語言   {} 設定   [Q] 退出",
                g.dir_ud(),
                g.confirm(),
                g.controls()
            ),
            Locale::En => format!(
                " {} Select   {} Confirm   [T] Theme   [M] Mode   [L] Lang   {} Settings   [Q] Quit",
                g.dir_ud(),
                g.confirm(),
                g.controls()
            ),
            Locale::Ja => format!(
                " {} 選択   {} 決定   [T] テーマ   [M] 描画   [L] 言語   {} 設定   [Q] 終了",
                g.dir_ud(),
                g.confirm(),
                g.controls()
            ),
        }
    } else {
        match app.locale {
            Locale::ZhCn => format!(
                " {}选 {}确认 [L]语言 {}设置 [Q]退出",
                g.dir_ud(),
                g.confirm(),
                g.controls()
            ),
            Locale::ZhTw => format!(
                " {}選 {}確認 [L]語言 {}設定 [Q]退出",
                g.dir_ud(),
                g.confirm(),
                g.controls()
            ),
            Locale::En => format!(
                " {}Move {}OK [L]Lang {}Set [Q]Quit",
                g.dir_ud(),
                g.confirm(),
                g.controls()
            ),
            Locale::Ja => format!(
                " {}選 {}決定 [L]言語 {}設定 [Q]終了",
                g.dir_ud(),
                g.confirm(),
                g.controls()
            ),
        }
    };

    let right = if area.width >= 88 {
        format!("v{} · GPL-3.0-only ", env!("CARGO_PKG_VERSION"))
    } else {
        format!("v{} ", env!("CARGO_PKG_VERSION"))
    };

    let right_w = right.width() as u16;
    let total_w = area.width;
    let left_budget = total_w.saturating_sub(right_w + 2) as usize;
    let mut left_trimmed = truncate_width(&left, left_budget);
    if let Some(open_idx) = left_trimmed.rfind('[')
        && !left_trimmed[open_idx..].contains(']')
    {
        left_trimmed.truncate(open_idx);
        left_trimmed = left_trimmed.trim_end().to_string();
    }

    buf.set_string(
        area.x,
        area.y,
        left_trimmed,
        Style::default().fg(th.text_muted).bg(th.bg),
    );
    if right_w > 0 && total_w > right_w + 1 {
        buf.set_string(
            area.x + total_w - right_w,
            area.y,
            &right,
            Style::default().fg(th.text_dim).bg(th.bg),
        );
    }
}

fn resumable_badge(app: &App) -> Option<String> {
    if app.storage.data.active_expedition.is_some() {
        return Some(super::expedition::badge(app));
    }
    if app
        .tournament_session
        .as_ref()
        .is_some_and(|s| s.status() == TournamentStatus::InProgress)
    {
        return Some(
            tr4(
                app.locale,
                "可续打：神罗丸",
                "可續打：神羅丸",
                "Resume: Shinra-8",
                "再開可：神羅丸",
            )
            .to_string(),
        );
    }
    if app
        .survival_session
        .as_ref()
        .is_some_and(|s| !s.status().is_finished())
    {
        return Some(
            tr4(
                app.locale,
                "可续打：生存战",
                "可續打：生存戰",
                "Resume: Survival",
                "再開可：生存戦",
            )
            .to_string(),
        );
    }
    if app
        .draft_session
        .as_ref()
        .is_some_and(|s| !matches!(s.phase(), DraftPhase::Finished))
    {
        return Some(
            tr4(
                app.locale,
                "可续打：轮抽",
                "可續打：輪抽",
                "Resume: Draft",
                "再開可：ドラフト",
            )
            .to_string(),
        );
    }
    if app.storage.tutorial_completed_count() == 0 {
        let done = app.storage.tutorial_completed_count();
        return Some(match app.locale {
            Locale::ZhCn => format!("新手教学 {done}/{TUTORIAL_LESSON_COUNT}"),
            Locale::ZhTw => format!("新手教學 {done}/{TUTORIAL_LESSON_COUNT}"),
            Locale::En => format!("Tutorial {done}/{TUTORIAL_LESSON_COUNT}"),
            Locale::Ja => format!("入門 {done}/{TUTORIAL_LESSON_COUNT}"),
        });
    }
    None
}
