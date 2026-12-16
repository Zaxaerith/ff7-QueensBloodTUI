// SPDX-License-Identifier: GPL-3.0-only
//! Shared FF7 Rebirth "Left Full-Row List + Right 3-Section Dossier & Reward Card + Focusable ButtonBar"
//! scaffold (`widgets/rb_dossier.rs`, Wave 17).
//!
//! Unifies all 6 core game modes (World Tour, Gold Saucer, Card Carnival Select, Shinra-8 Tournament,
//! Daily Challenge, and Kalm Tutorial Select) under the royal crimson-gold visual language established
//! in Wave 16-Rework, while enforcing Contract 4 (zero banned symbols, CJK width safety) and
//! Contract 5 (every clickable button belongs to a focusable `ButtonBar` with hover sync).

use crate::app::App;
use crate::renderer::halfblock::{BackdropMode, SpriteSize, render_sprite_on_bg};
use crate::theme::ThemePalette;
use crate::widgets::{
    button_bar::{ButtonOrientation, ButtonSpec, render_button_bar},
    cost_short, draw_centered_text, tr4, truncate_ellipsis, truncate_width,
};
use qbt_ai::BotDifficulty;
use qbt_core::{CardId, DECK_SIZE, Locale, Placement, Rarity, analyze_deck_curve_with_catalog};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};
use std::collections::BTreeMap;
use unicode_width::UnicodeWidthStr;

/// Unified status indicator for left-pane list rows (Contract 4 safe glyphs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DossierRowStatus {
    Cleared,
    Available,
    Active,
    Locked,
    Boss,
}

impl DossierRowStatus {
    pub const fn glyph(self) -> &'static str {
        match self {
            DossierRowStatus::Cleared => "★",
            DossierRowStatus::Available => "●",
            DossierRowStatus::Active => "▶",
            DossierRowStatus::Locked => "×",
            DossierRowStatus::Boss => "★",
        }
    }

    pub const fn color(self, th: &ThemePalette) -> Color {
        match self {
            DossierRowStatus::Cleared => th.positive,
            DossierRowStatus::Available => th.accent_alt,
            DossierRowStatus::Active => th.border_focus,
            DossierRowStatus::Locked => th.text_muted,
            DossierRowStatus::Boss => th.crimson,
        }
    }
}

/// One tab chip in a mode header or list header.
#[derive(Debug, Clone)]
pub struct DossierTabItem {
    pub label: String,
    pub active: bool,
    pub locked: bool,
    pub danger: bool,
}

/// One selectable entry in a left-pane list.
#[derive(Debug, Clone)]
pub struct DossierListRow {
    pub title: String,
    pub subtitle: String,
    pub right_badge: String,
    pub status: DossierRowStatus,
    pub right_badge_color: Option<Color>,
    /// Optional separator banner printed above this row (e.g. Tournament Champion Exhibition).
    pub section_divider: Option<String>,
}

/// Header configuration for a mode screen.
pub struct DossierHeaderSpec<'a> {
    pub title: &'a str,
    pub frame_title: &'a str,
    pub progress_badge: String,
    pub progress_complete: bool,
    pub extra_spans: Vec<Span<'a>>,
    pub show_career_pill: bool,
}

/// Top section of the right-hand 3-section dossier (Portrait + Nameplate + Banter).
pub struct DossierIdentitySpec<'a> {
    pub portrait_card_id: Option<CardId>,
    pub title: String,
    pub status_badge: String,
    pub status_color: Color,
    pub meta_line: String,
    pub difficulty_stars: Option<&'a str>,
    pub style_tag: Option<String>,
    pub banter_quote: Option<String>,
    pub alert_line: Option<(String, Color)>,
    pub is_boss: bool,
}

/// Lower section of the right-hand 3-section dossier (First-Clear Reward Card OR Medal/Mastery Strip).
pub enum DossierRewardSpec {
    /// Signature RB reward card preview with mini pixel art + `#ID Name` + cost/power + unlock badge.
    Card {
        section_title: String,
        card_id: CardId,
        extra_note: String,
        obtained: bool,
        status_label: String,
    },
    /// Medal threshold bar / mastery summary for modes without a single reward card (Daily, Tutorial).
    Banner {
        section_title: String,
        headline: String,
        headline_color: Color,
        detail: String,
        progress_ratio: Option<(usize, usize)>,
    },
}

/// Optional loadout summary line above the bottom `ButtonBar`.
pub struct DossierDeckBarSpec {
    pub show_deck: bool,
    pub extra_right: String,
}

/// Format star rating string for opponent/stage difficulty (safe width-1 glyphs).
pub const fn difficulty_stars(diff: BotDifficulty, is_boss: bool) -> &'static str {
    if is_boss {
        "★★★★★"
    } else {
        match diff {
            BotDifficulty::Easy => "★★☆☆☆",
            BotDifficulty::Normal => "★★★☆☆",
            BotDifficulty::Hard => "★★★★☆",
        }
    }
}

/// Render unified royal crimson-gold top header bar + optional clickable tab strip.
/// Returns exact `Rect` hitboxes for `tabs` (in order).
pub fn render_dossier_header(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    spec: &DossierHeaderSpec<'_>,
    tabs: &[DossierTabItem],
    compact: bool,
) -> Vec<Rect> {
    let th = app.theme.palette();
    if area.width == 0 || area.height == 0 {
        return Vec::new();
    }

    let inner = if compact || area.height < 3 {
        let buf = frame.buffer_mut();
        for y in area.y..(area.y + area.height) {
            for x in area.x..(area.x + area.width) {
                buf[(x, y)]
                    .set_symbol(" ")
                    .set_style(Style::default().bg(th.panel_bg).fg(th.text));
            }
        }
        area
    } else {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Double)
            .style(Style::default().bg(th.panel_bg).fg(th.text))
            .border_style(Style::default().fg(th.border))
            .title(truncate_ellipsis(
                spec.frame_title,
                area.width.saturating_sub(2) as usize,
            ));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        inner
    };

    if inner.width == 0 || inner.height == 0 {
        return Vec::new();
    }

    let mut spans = vec![
        Span::styled(
            format!(" {} ", spec.title),
            Style::default()
                .fg(th.border_focus)
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("│ ", Style::default().fg(th.border_subtle).bg(th.panel_bg)),
    ];

    if spec.show_career_pill {
        let (pill, fg, bg) = if app.career_mode {
            let r = app.blood_rank();
            (
                match app.locale {
                    Locale::ZhCn | Locale::ZhTw => format!(" ★生涯 Lv.{} ", r.rank),
                    Locale::En => format!(" ★CAREER Lv.{} ", r.rank),
                    Locale::Ja => format!(" ★キャリア Lv.{} ", r.rank),
                },
                th.select_fg,
                th.select_bg,
            )
        } else {
            (
                tr4(
                    app.locale,
                    " 自由全卡 ",
                    " 自由全卡 ",
                    " FREE PLAY ",
                    " フリー全開 ",
                )
                .to_string(),
                th.p1,
                th.card_matte,
            )
        };
        spans.push(Span::styled(
            pill,
            Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            " │ ",
            Style::default().fg(th.border_subtle).bg(th.panel_bg),
        ));
    }

    if !spec.progress_badge.is_empty() {
        spans.push(Span::styled(
            spec.progress_badge.clone(),
            Style::default()
                .fg(if spec.progress_complete {
                    th.positive
                } else {
                    th.accent
                })
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        ));
    }

    for extra in &spec.extra_spans {
        spans.push(extra.clone());
    }

    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(th.panel_bg)),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );

    if !tabs.is_empty() && inner.height >= 2 {
        render_dossier_tab_strip(
            frame,
            Rect::new(inner.x, inner.y + 1, inner.width, 1),
            tabs,
            &th,
        )
    } else {
        Vec::new()
    }
}

/// Render a single-row clickable horizontal tab strip with royal crimson-gold inverted active highlight.
pub fn render_dossier_tab_strip(
    frame: &mut Frame,
    area: Rect,
    tabs: &[DossierTabItem],
    th: &ThemePalette,
) -> Vec<Rect> {
    let mut rects = Vec::with_capacity(tabs.len());
    if area.width == 0 || area.height == 0 || tabs.is_empty() {
        return rects;
    }

    let buf = frame.buffer_mut();
    for x in area.x..(area.x + area.width) {
        buf[(x, area.y)]
            .set_symbol(" ")
            .set_style(Style::default().bg(th.panel_bg));
    }

    let mut tx = area.x + 1;
    let max_x = area.x + area.width;

    // Ensure the active tab is always visible by rotating start index when tabs overflow
    let active_pos = tabs.iter().position(|t| t.active).unwrap_or(0);
    let total_est: usize = tabs.iter().map(|t| t.label.width() + 5).sum();
    let start_idx = if total_est > area.width as usize {
        active_pos.saturating_sub(1)
    } else {
        0
    };

    // Keep output vector indexed by original tab index via temporary placeholders
    let mut mapped: Vec<(usize, Rect)> = Vec::new();
    for offset in 0..tabs.len() {
        let idx = (start_idx + offset) % tabs.len();
        let tab = &tabs[idx];
        let chip = if tab.active {
            if tab.locked {
                format!("▌ ×{} ", tab.label)
            } else {
                format!("▌ ▶ {} ", tab.label)
            }
        } else if tab.locked {
            format!(" ×{} ", tab.label)
        } else {
            format!(" {} ", tab.label)
        };
        let avail = max_x.saturating_sub(tx);
        if avail < 3 {
            break;
        }
        let cw = (chip.width() as u16).min(avail);
        let rect = Rect::new(tx, area.y, cw, 1);
        mapped.push((idx, rect));

        let style = if tab.active {
            let bg = if tab.locked {
                th.border_subtle
            } else if tab.danger {
                th.crimson
            } else {
                th.select_bg
            };
            let fg = if tab.danger { th.text } else { th.select_fg };
            Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD)
        } else if tab.locked {
            Style::default().fg(th.text_dim).bg(th.panel_bg)
        } else if tab.danger {
            Style::default().fg(th.p2).bg(th.panel_bg)
        } else {
            Style::default().fg(th.text_muted).bg(th.panel_bg)
        };

        buf.set_string(tx, area.y, truncate_width(&chip, cw as usize), style);
        if tab.active && cw >= 1 {
            let bg = if tab.locked {
                th.border_subtle
            } else if tab.danger {
                th.crimson
            } else {
                th.select_bg
            };
            buf.set_string(
                tx,
                area.y,
                "▌",
                Style::default()
                    .fg(th.border_focus)
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            );
        }

        tx = tx.saturating_add(cw + 1);
        if tx >= max_x {
            break;
        }
    }

    // Reconstruct ordered Vec<Rect> matching visible tabs; callers that need original index
    // can also use `render_dossier_tab_strip_indexed`.
    rects.resize(tabs.len(), Rect::default());
    for (idx, r) in mapped {
        if idx < rects.len() {
            rects[idx] = r;
        }
    }
    rects
}

/// Render left-pane selectable list with full-row crimson-gold inverted highlight bar,
/// scroll indicators (`▲`/`▼` + `cur/total`), and clean CJK truncation.
/// Returns `Vec<(row_index, Rect)>` for exact mouse hit-testing & hover sync.
#[allow(clippy::too_many_arguments)]
pub fn render_dossier_list(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    rows: &[DossierListRow],
    cursor: usize,
    list_focused: bool,
    preferred_stride: u16,
    th: &ThemePalette,
    footer_note: Option<&str>,
) -> Vec<(usize, Rect)> {
    let mut hits = Vec::new();
    let total = rows.len();
    let cur = if total == 0 { 0 } else { cursor.min(total - 1) };

    let counter = if total > 0 {
        format!(" {title} ({}/{total}) ", cur + 1)
    } else {
        format!(" {title} (0) ")
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(if list_focused {
            BorderType::Double
        } else {
            BorderType::Rounded
        })
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(if list_focused {
            th.border_focus
        } else {
            th.border
        }))
        .title(truncate_ellipsis(
            &counter,
            area.width.saturating_sub(2) as usize,
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width < 8 || inner.height < 1 || rows.is_empty() {
        return hits;
    }

    let reserve_footer = if footer_note.is_some() && inner.height >= 6 {
        1u16
    } else {
        0u16
    };
    let list_h = inner.height.saturating_sub(reserve_footer);
    let divider_count = rows.iter().filter(|r| r.section_divider.is_some()).count() as u16;

    // Choose stride cleanly so small screens show plenty of rows while wide screens breathe
    let stride: u16 =
        if preferred_stride >= 2 && list_h >= (total as u16) * 2 + divider_count && total <= 10 {
            2
        } else {
            1
        };

    let visible_slots = (list_h.saturating_sub(divider_count) / stride.max(1)).max(1) as usize;
    let scroll = if cur >= visible_slots {
        cur + 1 - visible_slots
    } else {
        0
    };
    let has_above = scroll > 0;
    let has_below = scroll + visible_slots < total;

    let buf = frame.buffer_mut();
    let mut y = inner.y;
    let max_y = inner.y + list_h;

    for (idx, row) in rows.iter().enumerate().skip(scroll).take(visible_slots) {
        if let Some(ref sep) = row.section_divider
            && y + 1 < max_y
        {
            buf.set_string(
                inner.x,
                y,
                truncate_width(sep, inner.width as usize),
                Style::default()
                    .fg(th.replace_badge)
                    .bg(th.panel_bg)
                    .add_modifier(Modifier::BOLD),
            );
            y += 1;
        }
        if y >= max_y {
            break;
        }

        let item_h = stride.min(max_y - y);
        let row_rect = Rect::new(inner.x, y, inner.width, item_h);
        hits.push((idx, row_rect));

        let selected = idx == cur && list_focused;
        let soft_selected = idx == cur && !list_focused;
        let glyph = row.status.glyph();

        let badge_w = row.right_badge.width();
        let show_badge = badge_w > 0 && (inner.width as usize) > badge_w + 8;

        if selected {
            for x in inner.x..(inner.x + inner.width) {
                buf[(x, y)]
                    .set_symbol(" ")
                    .set_style(Style::default().bg(th.select_bg).fg(th.select_fg));
            }
            buf.set_string(
                inner.x,
                y,
                "▌",
                Style::default()
                    .fg(th.border_focus)
                    .bg(th.select_bg)
                    .add_modifier(Modifier::BOLD),
            );
            let title_str = format!("▶ {glyph} {}", row.title);
            let budget =
                (inner.width as usize).saturating_sub(if show_badge { badge_w + 3 } else { 2 });
            buf.set_string(
                inner.x + 1,
                y,
                truncate_ellipsis(&title_str, budget),
                Style::default()
                    .fg(if row.status == DossierRowStatus::Locked {
                        th.text_muted
                    } else {
                        th.select_fg
                    })
                    .bg(th.select_bg)
                    .add_modifier(Modifier::BOLD),
            );
            if show_badge {
                let bx = inner.x + inner.width - (badge_w as u16) - 1;
                buf.set_string(
                    bx,
                    y,
                    &row.right_badge,
                    Style::default()
                        .fg(row.right_badge_color.unwrap_or(th.text))
                        .bg(th.select_bg)
                        .add_modifier(Modifier::BOLD),
                );
            }
            if stride >= 2 && y + 1 < max_y && !row.subtitle.is_empty() {
                buf.set_string(
                    inner.x,
                    y + 1,
                    "│",
                    Style::default().fg(th.crimson).bg(th.panel_bg),
                );
                buf.set_string(
                    inner.x + 2,
                    y + 1,
                    truncate_ellipsis(&row.subtitle, inner.width.saturating_sub(3) as usize),
                    Style::default().fg(th.accent_alt).bg(th.panel_bg),
                );
            }
        } else {
            let prefix = if soft_selected { "▸ " } else { "  " };
            let title_str = format!("{prefix}{glyph} {}", row.title);
            let budget =
                (inner.width as usize).saturating_sub(if show_badge { badge_w + 2 } else { 1 });
            let fg = if soft_selected {
                th.accent
            } else if row.status == DossierRowStatus::Locked {
                th.text_muted
            } else if row.status == DossierRowStatus::Boss {
                th.p2
            } else if row.status == DossierRowStatus::Cleared {
                th.positive
            } else {
                th.text
            };
            buf.set_string(
                inner.x,
                y,
                truncate_ellipsis(&title_str, budget),
                Style::default()
                    .fg(fg)
                    .bg(th.panel_bg)
                    .add_modifier(if soft_selected {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            );
            if show_badge {
                let bx = inner.x + inner.width - (badge_w as u16) - 1;
                buf.set_string(
                    bx,
                    y,
                    &row.right_badge,
                    Style::default()
                        .fg(row
                            .right_badge_color
                            .unwrap_or_else(|| row.status.color(th)))
                        .bg(th.panel_bg),
                );
            }
            if stride >= 2 && y + 1 < max_y && !row.subtitle.is_empty() {
                buf.set_string(
                    inner.x + 2,
                    y + 1,
                    truncate_ellipsis(&row.subtitle, inner.width.saturating_sub(3) as usize),
                    Style::default().fg(th.text_dim).bg(th.panel_bg),
                );
            }
        }

        y += item_h;
    }

    // Subtle scroll arrows on right border edge when list overflows
    if has_above && area.width >= 4 {
        buf.set_string(
            area.x + area.width - 2,
            area.y,
            "▲",
            Style::default()
                .fg(th.border_focus)
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        );
    }
    if has_below && area.width >= 4 && area.height >= 2 {
        buf.set_string(
            area.x + area.width - 2,
            area.y + area.height - 1,
            "▼",
            Style::default()
                .fg(th.border_focus)
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        );
    }

    if let Some(note) = footer_note
        && reserve_footer > 0
    {
        let foot_y = inner.y + inner.height - 1;
        draw_centered_text(
            buf,
            inner,
            foot_y,
            &truncate_ellipsis(note, inner.width.saturating_sub(2) as usize),
            Style::default().fg(th.text_dim).bg(th.panel_bg),
        );
    }

    hits
}

/// Render the full FF7 Rebirth right-hand 3-Section Dossier + Loadout & Focusable `ButtonBar`.
/// Returns exact button hitboxes from `render_button_bar` for `UiHitMap` wiring.
#[allow(clippy::too_many_arguments)]
pub fn render_dossier_panel<F>(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    panel_title: &str,
    identity: &DossierIdentitySpec<'_>,
    middle_title: &str,
    render_middle: F,
    reward: &DossierRewardSpec,
    deck_bar: Option<&DossierDeckBarSpec>,
    buttons: &[ButtonSpec<'_>],
    btn_cursor: usize,
    btn_focused: bool,
    compact: bool,
) -> Vec<Rect>
where
    F: FnOnce(&mut Frame, Rect, &ThemePalette),
{
    let th = app.theme.palette();
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_type(if identity.is_boss {
            BorderType::Double
        } else {
            BorderType::Rounded
        })
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(if identity.is_boss {
            th.crimson
        } else if btn_focused {
            th.border_focus
        } else {
            th.border
        }))
        .title(truncate_ellipsis(
            &format!(" {panel_title} "),
            area.width.saturating_sub(2) as usize,
        ));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    if inner.height < 6 || inner.width < 20 {
        return Vec::new();
    }

    // Responsive 4-band vertical layout:
    // [0] Identity + Portrait + Banter
    // [1] Middle Rules / Tactical Brief / Roster
    // [2] Signature RB First-Clear Reward Card / Medal Strip
    // [3] Active Deck Line + Focusable ButtonBar
    let has_deck_line = deck_bar.is_some_and(|d| d.show_deck);
    let footer_h: u16 = if compact {
        if has_deck_line { 2 } else { 1 }
    } else if has_deck_line {
        4
    } else {
        3
    };
    let reward_h: u16 = match reward {
        DossierRewardSpec::Card { .. } => {
            if compact || inner.height < 22 {
                3
            } else if inner.height >= 30 {
                7
            } else {
                6
            }
        }
        DossierRewardSpec::Banner { .. } => {
            if compact || inner.height < 22 {
                3
            } else {
                4
            }
        }
    };
    let top_h: u16 = if compact || inner.height < 20 {
        4
    } else if inner.height >= 32 {
        9
    } else {
        7
    };

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(top_h),
            Constraint::Min(3),
            Constraint::Length(reward_h),
            Constraint::Length(footer_h),
        ])
        .split(inner);

    // 1. Top Identity + Framed Pixel Portrait + Banter
    render_identity_section(frame, app, sections[0], identity, compact, &th);

    // 2. Middle Rules / Tactical Brief / Deck Roster
    let mid_block = Block::default()
        .borders(Borders::TOP)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(th.border_subtle))
        .title(Span::styled(
            format!(" {middle_title} "),
            Style::default()
                .fg(th.accent_alt)
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        ));
    let mid_inner = mid_block.inner(sections[1]);
    frame.render_widget(mid_block, sections[1]);
    if mid_inner.width > 0 && mid_inner.height > 0 {
        render_middle(frame, mid_inner, &th);
    }

    // 3. Lower Signature RB Reward Strip (Card preview w/ pixel art OR Medal/Mastery banner)
    render_reward_section(frame, app, sections[2], reward, compact, &th);

    // 4. Bottom Loadout Bar + Focusable ButtonBar
    render_footer_bar(
        frame,
        app,
        sections[3],
        deck_bar,
        buttons,
        btn_cursor,
        btn_focused,
        &th,
    )
}

fn render_identity_section(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    spec: &DossierIdentitySpec<'_>,
    compact: bool,
    th: &ThemePalette,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let show_portrait =
        !compact && area.width >= 44 && area.height >= 6 && spec.portrait_card_id.is_some();
    let (portrait_rect, text_rect) = if show_portrait {
        let p_w: u16 = if area.width >= 76 && area.height >= 9 {
            20
        } else {
            16
        };
        let split = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(p_w), Constraint::Min(24)])
            .split(area);
        (Some(split[0]), split[1])
    } else {
        (None, area)
    };

    if let (Some(p_rect), Some(card_id)) = (portrait_rect, spec.portrait_card_id)
        && let Some(def) = app.card_def(card_id)
    {
        render_framed_card_portrait(
            frame,
            app,
            p_rect,
            def,
            if p_rect.width >= 18 && p_rect.height >= 9 {
                SpriteSize::Detail24
            } else {
                SpriteSize::Mini12
            },
            if spec.is_boss { th.crimson } else { th.border },
            th,
        );
    }

    let mut lines = vec![Line::from(vec![
        Span::styled(
            spec.title.clone(),
            Style::default()
                .fg(if spec.is_boss { th.p2 } else { th.border_focus })
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled(
            spec.status_badge.clone(),
            Style::default()
                .fg(spec.status_color)
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        ),
    ])];

    let mut meta_spans = Vec::new();
    if !spec.meta_line.is_empty() {
        meta_spans.push(Span::styled(
            spec.meta_line.clone(),
            Style::default().fg(th.p1).bg(th.panel_bg),
        ));
    }
    if let Some(stars) = spec.difficulty_stars {
        if !meta_spans.is_empty() {
            meta_spans.push(Span::styled(
                " │ ",
                Style::default().fg(th.border_subtle).bg(th.panel_bg),
            ));
        }
        meta_spans.push(Span::styled(
            stars,
            Style::default()
                .fg(if spec.is_boss { th.p2 } else { th.accent })
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        ));
    }
    if let Some(ref tag) = spec.style_tag {
        if !meta_spans.is_empty() {
            meta_spans.push(Span::styled(
                " · ",
                Style::default().fg(th.border_subtle).bg(th.panel_bg),
            ));
        }
        meta_spans.push(Span::styled(
            tag.clone(),
            Style::default().fg(th.warning).bg(th.panel_bg),
        ));
    }
    if !meta_spans.is_empty() {
        lines.push(Line::from(meta_spans));
    }

    if let Some(ref quote) = spec.banter_quote {
        lines.push(Line::from(Span::styled(
            format!("「{quote}」"),
            Style::default().fg(th.text).bg(th.panel_bg),
        )));
    }
    if let Some((ref alert, col)) = spec.alert_line {
        lines.push(Line::from(Span::styled(
            alert.clone(),
            Style::default()
                .fg(col)
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        )));
    }

    let padded = Rect::new(
        text_rect.x.saturating_add(1),
        text_rect.y,
        text_rect.width.saturating_sub(1),
        text_rect.height,
    );
    frame.render_widget(
        Paragraph::new(lines)
            .style(Style::default().bg(th.panel_bg))
            .wrap(Wrap { trim: true }),
        padded,
    );
}

fn render_framed_card_portrait(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    def: &qbt_core::CardDef,
    size: SpriteSize,
    border_col: Color,
    th: &ThemePalette,
) {
    if area.width < 6 || area.height < 4 {
        return;
    }
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .style(Style::default().bg(th.card_matte))
        .border_style(Style::default().fg(border_col));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    let matte = if app.backdrop == BackdropMode::SubtleFrame {
        th.card_matte
    } else {
        th.panel_bg
    };
    let buf = frame.buffer_mut();
    for y in inner.y..(inner.y + inner.height) {
        for x in inner.x..(inner.x + inner.width) {
            buf[(x, y)]
                .set_symbol(" ")
                .set_style(Style::default().bg(matte));
        }
    }
    let spr = app.sprites.resolve(def);
    render_sprite_on_bg(
        buf,
        inner,
        &spr,
        size,
        app.graphics,
        app.backdrop,
        Some(th.card_matte),
        &def.short_name,
    );
}

fn render_reward_section(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    spec: &DossierRewardSpec,
    compact: bool,
    th: &ThemePalette,
) {
    if area.width == 0 || area.height < 2 {
        return;
    }

    let title = match spec {
        DossierRewardSpec::Card { section_title, .. }
        | DossierRewardSpec::Banner { section_title, .. } => section_title.as_str(),
    };

    let block = Block::default()
        .borders(Borders::TOP)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(th.border_subtle))
        .title(Span::styled(
            format!(" ★ {title} "),
            Style::default()
                .fg(th.border_focus)
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    match spec {
        DossierRewardSpec::Card {
            card_id,
            extra_note,
            obtained,
            status_label,
            ..
        } => {
            let def = app.card_def(*card_id);
            let show_thumb = !compact && inner.width >= 42 && inner.height >= 5 && def.is_some();
            let text_area = if show_thumb {
                let split = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([Constraint::Length(14), Constraint::Min(24)])
                    .split(inner);
                if let Some(card) = def {
                    render_framed_card_portrait(
                        frame,
                        app,
                        split[0],
                        card,
                        SpriteSize::Mini12,
                        if *obtained {
                            th.positive
                        } else {
                            th.border_focus
                        },
                        th,
                    );
                }
                split[1]
            } else {
                inner
            };

            let card_name = app.card_name(*card_id);
            let (cost_str, cost_col, power_str) = match def {
                Some(c) => {
                    let cs = cost_short(c);
                    let cc = if c.placement == Placement::Replace {
                        th.replace_badge
                    } else {
                        th.accent
                    };
                    (cs, cc, format!("P:{}", c.power))
                }
                None => ("R?".into(), th.accent, "P:?".into()),
            };
            let status_col = if *obtained { th.positive } else { th.warning };

            let mut lines = vec![Line::from(vec![
                Span::styled(
                    format!("#{card_id:03} {card_name} "),
                    Style::default()
                        .fg(th.border_focus)
                        .bg(th.panel_bg)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("[{cost_str} "),
                    Style::default()
                        .fg(cost_col)
                        .bg(th.panel_bg)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{power_str}] "),
                    Style::default()
                        .fg(th.p1)
                        .bg(th.panel_bg)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    status_label.clone(),
                    Style::default()
                        .fg(status_col)
                        .bg(th.panel_bg)
                        .add_modifier(Modifier::BOLD),
                ),
            ])];

            if !extra_note.is_empty() && text_area.height >= 2 {
                lines.push(Line::from(Span::styled(
                    extra_note.clone(),
                    Style::default().fg(th.text_muted).bg(th.panel_bg),
                )));
            }

            let padded = Rect::new(
                text_area.x.saturating_add(1),
                text_area.y,
                text_area.width.saturating_sub(1),
                text_area.height,
            );
            frame.render_widget(
                Paragraph::new(lines)
                    .style(Style::default().bg(th.panel_bg))
                    .wrap(Wrap { trim: true }),
                padded,
            );
        }
        DossierRewardSpec::Banner {
            headline,
            headline_color,
            detail,
            progress_ratio,
            ..
        } => {
            let mut lines = vec![Line::from(Span::styled(
                headline.clone(),
                Style::default()
                    .fg(*headline_color)
                    .bg(th.panel_bg)
                    .add_modifier(Modifier::BOLD),
            ))];
            if let Some((cur, max)) = *progress_ratio
                && max > 0
                && inner.height >= 2
            {
                let done = cur.min(max);
                let pct = (done * 100) / max;
                let mut bar_spans: Vec<Span<'static>> = Vec::new();
                if max <= 10 {
                    for i in 0..max {
                        let filled = i < done;
                        bar_spans.push(Span::styled(
                            "[",
                            Style::default().fg(th.border_subtle).bg(th.panel_bg),
                        ));
                        bar_spans.push(Span::styled(
                            if filled { "■" } else { "·" },
                            Style::default()
                                .fg(if filled {
                                    if done == max { th.positive } else { th.accent }
                                } else {
                                    th.text_dim
                                })
                                .bg(th.panel_bg)
                                .add_modifier(Modifier::BOLD),
                        ));
                        bar_spans.push(Span::styled(
                            "]",
                            Style::default().fg(th.border_subtle).bg(th.panel_bg),
                        ));
                    }
                    bar_spans.push(Span::styled(
                        format!(" {done}/{max} ({pct}%)"),
                        Style::default()
                            .fg(if done == max { th.positive } else { th.p1 })
                            .bg(th.panel_bg)
                            .add_modifier(Modifier::BOLD),
                    ));
                } else {
                    let bar_w = (inner.width as usize).saturating_sub(24).clamp(10, 20);
                    let filled = (done * bar_w) / max;
                    bar_spans.push(Span::styled(
                        "[",
                        Style::default().fg(th.border).bg(th.panel_bg),
                    ));
                    bar_spans.push(Span::styled(
                        "▓".repeat(filled),
                        Style::default()
                            .fg(if done == max { th.positive } else { th.accent })
                            .bg(th.panel_bg),
                    ));
                    bar_spans.push(Span::styled(
                        "░".repeat(bar_w - filled),
                        Style::default().fg(th.text_dim).bg(th.panel_bg),
                    ));
                    bar_spans.push(Span::styled(
                        "]",
                        Style::default().fg(th.border).bg(th.panel_bg),
                    ));
                    bar_spans.push(Span::styled(
                        format!(" {done}/{max} ({pct}%)"),
                        Style::default()
                            .fg(th.p1)
                            .bg(th.panel_bg)
                            .add_modifier(Modifier::BOLD),
                    ));
                }
                if !detail.is_empty() {
                    bar_spans.push(Span::styled(
                        format!("  {detail}"),
                        Style::default().fg(th.text_muted).bg(th.panel_bg),
                    ));
                }
                lines.push(Line::from(bar_spans));
            } else if !detail.is_empty() && inner.height >= 2 {
                lines.push(Line::from(Span::styled(
                    detail.clone(),
                    Style::default().fg(th.text_muted).bg(th.panel_bg),
                )));
            }
            let padded = Rect::new(
                inner.x.saturating_add(1),
                inner.y,
                inner.width.saturating_sub(1),
                inner.height,
            );
            frame.render_widget(
                Paragraph::new(lines)
                    .style(Style::default().bg(th.panel_bg))
                    .wrap(Wrap { trim: true }),
                padded,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_footer_bar(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    deck_bar: Option<&DossierDeckBarSpec>,
    buttons: &[ButtonSpec<'_>],
    btn_cursor: usize,
    btn_focused: bool,
    th: &ThemePalette,
) -> Vec<Rect> {
    if area.width == 0 || area.height == 0 {
        return Vec::new();
    }

    let has_deck = deck_bar.is_some_and(|d| d.show_deck);
    let btn_area = if has_deck && area.height >= 2 {
        let deck_rect = Rect::new(area.x, area.y, area.width, 1);
        let extra = deck_bar.map(|d| d.extra_right.as_str()).unwrap_or("");
        render_active_deck_strip(frame, app, deck_rect, extra, th);
        Rect::new(area.x, area.y + 1, area.width, area.height - 1)
    } else {
        area
    };

    let glyphs = app.glyphs();
    render_button_bar(
        frame,
        btn_area,
        buttons,
        btn_cursor,
        btn_focused,
        ButtonOrientation::Horizontal,
        1,
        th,
        &glyphs,
    )
}

/// Compact 1-row active battle deck summary with high-contrast `replace_badge` for `⇄`.
pub fn render_active_deck_strip(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    extra_right: &str,
    th: &ThemePalette,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let cards = app.active_deck_cards();
    let deck_ok = app.validate_active_deck_for_battle().is_ok();
    let curve = analyze_deck_curve_with_catalog(&cards, app.catalog);
    let show_curve = deck_ok && area.width >= 66;
    let name_budget = if show_curve {
        (area.width as usize).saturating_sub(42).clamp(20, 32)
    } else {
        (area.width as usize).saturating_sub(16).clamp(18, 32)
    };
    let deck_name = truncate_ellipsis(&app.active_deck_label(), name_budget);

    let glyphs = app.glyphs();
    let deck_prefix = if glyphs.is_gamepad() {
        " ★ "
    } else {
        " [D] "
    };
    let mut spans = vec![
        Span::styled(
            deck_prefix,
            Style::default().fg(th.text_dim).bg(th.panel_bg),
        ),
        Span::styled(
            format!("{deck_name} ({}/{DECK_SIZE})", cards.len()),
            Style::default()
                .fg(if deck_ok { th.p1 } else { th.negative })
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        ),
    ];

    if !deck_ok {
        spans.push(Span::styled(
            tr4(
                app.locale,
                " [缺卡!按Z]",
                " [缺卡!按Z]",
                " [LOCKED·Z]",
                " [未所持·Z]",
            ),
            Style::default()
                .fg(th.negative)
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        ));
    } else if show_curve {
        spans.push(Span::styled(
            " │ ",
            Style::default().fg(th.border_subtle).bg(th.panel_bg),
        ));
        spans.push(Span::styled(
            format!(
                "R1:{} R2:{} R3:{} ",
                curve.ranks.rank1, curve.ranks.rank2, curve.ranks.rank3
            ),
            Style::default().fg(th.text_muted).bg(th.panel_bg),
        ));
        spans.push(Span::styled(
            format!("⇄:{}", curve.ranks.replace),
            Style::default()
                .fg(th.replace_badge)
                .bg(th.panel_bg)
                .add_modifier(Modifier::BOLD),
        ));
    }

    if !extra_right.is_empty() && area.width >= 44 {
        spans.push(Span::styled(
            " │ ",
            Style::default().fg(th.border_subtle).bg(th.panel_bg),
        ));
        spans.push(Span::styled(
            extra_right.to_string(),
            Style::default().fg(th.warning).bg(th.panel_bg),
        ));
    }

    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(th.panel_bg)),
        area,
    );
}

/// Shared 1- or 2-column compact card roster with high-contrast `replace_badge` for `⇄` cards
/// and themed accent colors (eliminates dark ANSI Magenta across all 6 screens).
pub fn render_compact_card_roster(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    deck: &[CardId],
    highlight_ids: &[CardId],
    th: &ThemePalette,
) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    let mut counts: BTreeMap<CardId, usize> = BTreeMap::new();
    for &id in deck {
        *counts.entry(id).or_insert(0) += 1;
    }
    let entries: Vec<(CardId, usize)> = counts.into_iter().collect();
    let cols = if area.width >= 48 { 2 } else { 1 };
    let rows_avail = area.height as usize;
    let col_w = area.width / cols as u16;
    let buf = frame.buffer_mut();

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
        let x = area.x + (col as u16) * col_w;
        let y = area.y + row as u16;
        let is_key = highlight_ids.contains(&id);
        let mark = if is_key { "★" } else { "●" };
        let cost = cost_short(def);
        let text = format!(
            "{mark} ×{count} {:<2} P:{:<2} {}",
            cost,
            def.power,
            app.card_name(id)
        );
        let fg = if def.placement == Placement::Replace {
            th.replace_badge
        } else if is_key || def.rarity == Rarity::Legendary {
            th.accent
        } else {
            th.text
        };
        buf.set_string(
            x,
            y,
            truncate_ellipsis(&text, col_w.saturating_sub(1) as usize),
            Style::default().fg(fg).bg(th.panel_bg),
        );
    }
}
