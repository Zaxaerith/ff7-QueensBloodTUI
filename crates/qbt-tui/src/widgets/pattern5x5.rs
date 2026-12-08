// SPDX-License-Identifier: GPL-3.0-only
//! 5x5 relative influence and ability-effect range diagram with fixed 2-column pitch
//! and player-side horizontal mirroring.

use qbt_core::{Ability, Action, CardDef, Offset, Player};
use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternCell {
    Center,
    Both,
    Influence,
    Effect,
    Empty,
}

/// Compute the 5x5 relative pattern matrix (row 0 = dy +2 top, col 0 = left) for `card`
/// oriented from `player`'s facing direction (`Player::P2` mirrors horizontally).
pub fn build_pattern_grid(card: &CardDef, player: Player) -> [[PatternCell; 5]; 5] {
    let mut eff_offsets: Vec<Offset> = Vec::new();
    for ability in &card.abilities {
        match ability {
            Ability::Aura { target, .. } => eff_offsets.extend_from_slice(&target.cells),
            Ability::Threshold { actions, .. } | Ability::Triggered { actions, .. } => {
                for action in actions {
                    if let Action::Power { target, .. } | Action::Destroy { target } = action {
                        eff_offsets.extend_from_slice(&target.cells);
                    }
                }
            }
            Ability::Dynamic { .. } => {}
        }
    }

    let mut grid = [[PatternCell::Empty; 5]; 5];
    for (gy, row) in grid.iter_mut().enumerate() {
        let dy = 2 - gy as i8;
        for (gx, slot) in row.iter_mut().enumerate() {
            let dx = match player {
                Player::P1 => gx as i8 - 2,
                Player::P2 => 2 - gx as i8,
            };
            if dx == 0 && dy == 0 {
                *slot = PatternCell::Center;
                continue;
            }
            let has_inf = card.influence.iter().any(|o| o.dx == dx && o.dy == dy);
            let has_eff = eff_offsets.iter().any(|o| o.dx == dx && o.dy == dy);
            *slot = match (has_inf, has_eff) {
                (true, true) => PatternCell::Both,
                (true, false) => PatternCell::Influence,
                (false, true) => PatternCell::Effect,
                (false, false) => PatternCell::Empty,
            };
        }
    }
    grid
}

/// Render a cleanly centered 5x5 influence & effect grid inside `area`.
/// Uses strict 1-column safe glyphs with trailing spaces (2-column pitch).
pub fn render_pattern_5x5(frame: &mut Frame, area: Rect, card: &CardDef, player: Player) {
    if area.width < 9 || area.height < 5 {
        return;
    }

    let grid = build_pattern_grid(card, player);
    let mut lines: Vec<Line> = Vec::with_capacity(9);

    let show_title = area.height >= 6;
    if show_title {
        let dir_tag = match player {
            Player::P1 => "5×5 范围",
            Player::P2 => "5×5 范围(P2)",
        };
        let title = if area.width >= 12 { dir_tag } else { "5×5" };
        lines.push(Line::from(Span::styled(
            title,
            Style::default().fg(Color::DarkGray),
        )));
    }

    for row in &grid {
        let mut spans: Vec<Span> = Vec::with_capacity(5);
        for (idx, cell) in row.iter().enumerate() {
            let trail = if idx + 1 < 5 { " " } else { "" };
            let (sym, style) = match cell {
                PatternCell::Center => (
                    "C",
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                ),
                PatternCell::Both => (
                    "#",
                    Style::default()
                        .fg(Color::Rgb(255, 165, 40))
                        .add_modifier(Modifier::BOLD),
                ),
                PatternCell::Influence => ("■", Style::default().fg(Color::Yellow)),
                PatternCell::Effect => ("◆", Style::default().fg(Color::LightRed)),
                PatternCell::Empty => ("·", Style::default().fg(Color::DarkGray)),
            };
            spans.push(Span::styled(format!("{sym}{trail}"), style));
        }
        lines.push(Line::from(spans));
    }

    // Legend with breathing room when vertical space allows
    if area.height >= 9 && area.width >= 16 {
        lines.push(Line::from(""));
        lines.push(Line::from(vec![
            Span::styled("■", Style::default().fg(Color::Yellow)),
            Span::styled(" 占格  ", Style::default().fg(Color::Gray)),
            Span::styled("◆", Style::default().fg(Color::LightRed)),
            Span::styled(" 效果", Style::default().fg(Color::Gray)),
        ]));
        lines.push(Line::from(vec![
            Span::styled(
                "#",
                Style::default()
                    .fg(Color::Rgb(255, 165, 40))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" 重叠  ", Style::default().fg(Color::Gray)),
            Span::styled(
                "C",
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" 自身", Style::default().fg(Color::Gray)),
        ]));
    } else if area.height >= 9 && area.width >= 14 {
        lines.push(Line::from(""));
        lines.push(Line::from(vec![
            Span::styled("■", Style::default().fg(Color::Yellow)),
            Span::styled("占格 ", Style::default().fg(Color::Gray)),
            Span::styled("◆", Style::default().fg(Color::LightRed)),
            Span::styled("效果", Style::default().fg(Color::Gray)),
        ]));
        lines.push(Line::from(vec![
            Span::styled(
                "#",
                Style::default()
                    .fg(Color::Rgb(255, 165, 40))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("重叠 ", Style::default().fg(Color::Gray)),
            Span::styled(
                "C",
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("自身", Style::default().fg(Color::Gray)),
        ]));
    } else if area.height >= 8 && area.width >= 12 {
        lines.push(Line::from(vec![
            Span::styled("■", Style::default().fg(Color::Yellow)),
            Span::styled("占 ", Style::default().fg(Color::Gray)),
            Span::styled("◆", Style::default().fg(Color::LightRed)),
            Span::styled("效 ", Style::default().fg(Color::Gray)),
            Span::styled(
                "#",
                Style::default()
                    .fg(Color::Rgb(255, 165, 40))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("重", Style::default().fg(Color::Gray)),
        ]));
    } else if area.height >= 7 && area.width >= 9 {
        lines.push(Line::from(vec![
            Span::styled("■", Style::default().fg(Color::Yellow)),
            Span::styled("占 ", Style::default().fg(Color::Gray)),
            Span::styled("◆", Style::default().fg(Color::LightRed)),
            Span::styled("效", Style::default().fg(Color::Gray)),
        ]));
    }

    let y_pad = area.height.saturating_sub(lines.len() as u16) / 2;
    let draw_rect = Rect {
        x: area.x,
        y: area.y + y_pad,
        width: area.width,
        height: area.height.saturating_sub(y_pad),
    };
    frame.render_widget(
        Paragraph::new(lines).alignment(Alignment::Center),
        draw_rect,
    );
}
