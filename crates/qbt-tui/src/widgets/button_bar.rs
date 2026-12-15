// SPDX-License-Identifier: GPL-3.0-only
//! Reusable focusable button bar widget (`widgets/button_bar.rs`, Contract 5 Red Line 1).
//!
//! Every clickable button on screen belongs to a focusable `ButtonBar` or `FocusRegion`:
//! - Clearly distinguishes the focused item (`BorderType::Double` + `▸` indicator + bold accent)
//!   from unfocused items (`BorderType::Rounded` + muted border/text), eliminating "fake buttons".
//! - Supports keyboard directional navigation, multi-protocol gamepad navigation, and mouse hover
//!   cursor synchronization (`hover_index`).

use crate::theme::ThemePalette;
use crate::widgets::{draw_centered_text, truncate_ellipsis};
use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, BorderType, Borders},
};

/// Layout direction for a group of focusable buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonOrientation {
    Horizontal,
    #[allow(dead_code)]
    Vertical,
}

/// Declarative descriptor for one button inside a `ButtonBar`.
#[derive(Debug, Clone, Copy)]
pub struct ButtonSpec<'a> {
    pub label: &'a str,
    pub accent: Color,
    pub enabled: bool,
}

impl<'a> ButtonSpec<'a> {
    pub const fn new(label: &'a str, accent: Color) -> Self {
        Self {
            label,
            accent,
            enabled: true,
        }
    }

    #[allow(dead_code)]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// Move focus backward with clean wrap-around.
pub const fn step_prev(cursor: usize, count: usize) -> usize {
    if count == 0 {
        0
    } else {
        (cursor % count + count - 1) % count
    }
}

/// Move focus forward with clean wrap-around.
pub const fn step_next(cursor: usize, count: usize) -> usize {
    if count == 0 { 0 } else { (cursor + 1) % count }
}

/// Return the index of the button rectangle containing `pos` (for mouse hover & click sync).
pub fn hover_index(rects: &[Rect], pos: Position) -> Option<usize> {
    rects.iter().position(|r| r.contains(pos))
}

/// Render a single button inside a caller-chosen `rect` using the unified Contract 5 visual style:
/// - Focused (`is_selected == true`): `BorderType::Double`, bright accent border + `▸ ` prefix + bold.
/// - Unfocused (`is_selected == false`): `BorderType::Rounded`, muted border, no `▸ ` prefix.
pub fn render_button_in_rect(
    frame: &mut Frame,
    rect: Rect,
    spec: &ButtonSpec<'_>,
    is_selected: bool,
    theme: &ThemePalette,
) {
    if rect.width == 0 || rect.height == 0 {
        return;
    }

    let bg_fill = if is_selected && spec.enabled {
        theme.select_bg
    } else {
        theme.panel_bg
    };
    let (border_color, text_style) = if !spec.enabled {
        (
            theme.text_dim,
            Style::default().fg(theme.text_dim).bg(theme.panel_bg),
        )
    } else if is_selected {
        (
            spec.accent,
            Style::default()
                .fg(theme.select_fg)
                .bg(bg_fill)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        (theme.border, Style::default().fg(theme.text).bg(bg_fill))
    };

    let display = if is_selected && spec.enabled {
        format!("▸ {}", spec.label)
    } else {
        spec.label.to_string()
    };

    if rect.height >= 3 && rect.width >= 4 {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(if is_selected && spec.enabled {
                BorderType::Double
            } else {
                BorderType::Rounded
            })
            .style(Style::default().bg(bg_fill))
            .border_style(Style::default().fg(border_color));
        let inner = block.inner(rect);
        frame.render_widget(block, rect);
        if inner.width > 0 && inner.height > 0 {
            let text_y = inner.y + inner.height / 2;
            draw_centered_text(
                frame.buffer_mut(),
                inner,
                text_y,
                &truncate_ellipsis(&display, inner.width as usize),
                text_style,
            );
        }
    } else {
        let compact = if is_selected && spec.enabled {
            format!("[▸ {}]", spec.label)
        } else {
            format!(" {} ", spec.label)
        };
        let style = if is_selected && spec.enabled {
            Style::default()
                .fg(theme.select_fg)
                .bg(theme.select_bg)
                .add_modifier(Modifier::BOLD)
        } else if !spec.enabled {
            Style::default().fg(theme.text_dim).bg(theme.panel_bg)
        } else {
            Style::default().fg(theme.text).bg(theme.panel_bg)
        };
        let buf = frame.buffer_mut();
        for x in rect.x..(rect.x + rect.width) {
            buf[(x, rect.y + rect.height / 2)]
                .set_symbol(" ")
                .set_style(style);
        }
        draw_centered_text(
            buf,
            rect,
            rect.y + rect.height / 2,
            &truncate_ellipsis(&compact, rect.width as usize),
            style,
        );
    }
}

/// Render a horizontal or vertical `ButtonBar` inside `area`, returning the exact `Rect` of each button
/// for storing into `UiHitMap` (enabling click + hover cursor synchronization).
#[allow(clippy::too_many_arguments)]
pub fn render_button_bar(
    frame: &mut Frame,
    area: Rect,
    buttons: &[ButtonSpec<'_>],
    cursor: usize,
    focused: bool,
    orientation: ButtonOrientation,
    gap: u16,
    theme: &ThemePalette,
) -> Vec<Rect> {
    let n = buttons.len();
    if n == 0 || area.width == 0 || area.height == 0 {
        return Vec::new();
    }

    let clamped = cursor.min(n - 1);
    let mut rects = Vec::with_capacity(n);

    match orientation {
        ButtonOrientation::Horizontal => {
            let total_gap = gap.saturating_mul((n - 1) as u16);
            let avail_w = area.width.saturating_sub(total_gap);
            let btn_w = (avail_w / (n as u16)).max(1);
            let total_w = btn_w.saturating_mul(n as u16).saturating_add(total_gap);
            let start_x = area.x + area.width.saturating_sub(total_w) / 2;
            let btn_h = area.height.min(3);
            let start_y = area.y + area.height.saturating_sub(btn_h) / 2;

            for (idx, spec) in buttons.iter().enumerate() {
                let x = start_x + (idx as u16) * (btn_w + gap);
                let w = btn_w.min(area.x + area.width - x);
                let rect = Rect::new(x, start_y, w, btn_h);
                render_button_in_rect(frame, rect, spec, focused && idx == clamped, theme);
                rects.push(rect);
            }
        }
        ButtonOrientation::Vertical => {
            let total_gap = gap.saturating_mul((n - 1) as u16);
            let avail_h = area.height.saturating_sub(total_gap);
            let btn_h = (avail_h / (n as u16)).clamp(1, 3);
            let total_h = btn_h.saturating_mul(n as u16).saturating_add(total_gap);
            let start_y = area.y + area.height.saturating_sub(total_h) / 2;

            for (idx, spec) in buttons.iter().enumerate() {
                let y = start_y + (idx as u16) * (btn_h + gap);
                if y >= area.y + area.height {
                    break;
                }
                let h = btn_h.min(area.y + area.height - y);
                let rect = Rect::new(area.x, y, area.width, h);
                render_button_in_rect(frame, rect, spec, focused && idx == clamped, theme);
                rects.push(rect);
            }
        }
    }

    rects
}
