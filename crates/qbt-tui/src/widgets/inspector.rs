// SPDX-License-Identifier: GPL-3.0-only
//! Right-hand card inspector widget: 24x24 portrait + 5x5 range pattern with balanced spacing,
//! card nameplate & ability text, structured live MovePreview bar, and color-coded event log.

use crate::app::{App, PlayInputState};
use crate::renderer::halfblock::{SpriteSize, render_sprite_on_bg};
use crate::theme::ThemePalette;
use crate::widgets::{
    card_ability_inline, cost_label, multipv::render_multipv_panel, pattern5x5::render_pattern_5x5,
    tr4,
};
use qbt_core::{Locale, MovePreview, PlacedCard, Placement, Player, Rarity, localized_rarity};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
};

pub fn render_inspector(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    preview: Option<&MovePreview>,
    compact: bool,
) {
    let inspected_board_card = inspected_placed_card(app);
    let card = app.inspected_card_id().and_then(|id| app.card_def(id));
    let pattern_owner = inspected_board_card
        .map(|c| c.owner)
        .unwrap_or_else(|| app.active_human_player());
    let th = app.theme.palette();

    let title = match card {
        Some(c) => {
            let art_tag = if app.sprites.has_px(c.id) {
                ""
            } else {
                tr4(app.locale, " · 徽章", " · 徽章", " · Emb", " · 紋章")
            };
            format!(
                " {} #{:03}{art_tag} ",
                tr4(
                    app.locale,
                    "卡牌检视",
                    "卡牌檢視",
                    "Inspector",
                    "カード詳細"
                ),
                c.id
            )
        }
        None => tr4(
            app.locale,
            " 卡牌检视 ",
            " 卡牌檢視 ",
            " Inspector ",
            " カード詳細 ",
        )
        .into(),
    };
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(th.border))
        .style(Style::default().bg(th.panel_bg))
        .title(title);
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    // Choose balanced hero height based on available inspector dimensions & sprite resolution
    let is_v2_detail_32 = card
        .map(|c| app.sprites.resolve(c).detail.height > 24)
        .unwrap_or(false);
    let hero_mode = if !compact && is_v2_detail_32 && inner.width >= 46 && inner.height >= 32 {
        HeroMode::Detail32
    } else if !compact && inner.width >= 37 && inner.height >= 26 {
        HeroMode::Detail24
    } else if inner.width >= 26 && inner.height >= 19 {
        HeroMode::Mini12
    } else if inner.height >= 15 {
        HeroMode::PatternOnly
    } else {
        HeroMode::None
    };

    let hero_h = match hero_mode {
        HeroMode::Detail32 => 17, // 16 rows for 1:1 32x32 portrait + 1 row clean breathing space
        HeroMode::Detail24 => 13, // 12 rows for 24x24 portrait + 1 row clean breathing space
        HeroMode::Mini12 => 7,    // 6 rows for 12x12/16x16 mini + 1 row breathing space
        HeroMode::PatternOnly => 6,
        HeroMode::None => 0,
    };

    let meta_h = if inner.height >= 24 { 5 } else { 4 };
    let preview_h = if inner.height >= 24 { 5 } else { 4 };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(hero_h),
            Constraint::Length(meta_h),
            Constraint::Length(preview_h),
            Constraint::Min(0),
        ])
        .split(inner);

    if let Some(def) = card {
        render_hero(frame, app, chunks[0], def, pattern_owner, hero_mode);
        render_card_meta(frame, app, chunks[1], def, inspected_board_card);
    } else {
        frame.render_widget(
            Paragraph::new(tr4(
                app.locale,
                "移动光标至棋盘牌或手牌查看详情",
                "移動游標至棋盤牌或手牌檢視詳情",
                "Move cursor to a card to inspect details",
                "盤面や手札にカーソルを合わせて詳細確認",
            ))
            .style(Style::default().fg(th.text_dim))
            .wrap(Wrap { trim: true }),
            chunks[1],
        );
    }

    render_move_preview(frame, app, chunks[2], preview);
    if app.tabletop_multipv_open && app.tabletop_multipv_allowed() && chunks[3].height >= 3 {
        let mpv_h = chunks[3].height.min(7);
        let lower = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(mpv_h), Constraint::Min(0)])
            .split(chunks[3]);
        let hotkey_hint = tr4(
            app.locale,
            "X关·F引擎",
            "X關·F引擎",
            "X Off·F Mode",
            "X閉·F切替",
        );
        render_multipv_panel(
            frame,
            app,
            lower[0],
            app.tabletop_multipv_cache.as_ref(),
            hotkey_hint,
        );
        if lower[1].height >= 2 {
            render_event_log(frame, app, lower[1]);
        }
    } else if chunks[3].height >= 2 {
        render_event_log(frame, app, chunks[3]);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeroMode {
    Detail32,
    Detail24,
    Mini12,
    PatternOnly,
    None,
}

fn inspected_placed_card(app: &App) -> Option<&PlacedCard> {
    if app.hotseat_curtain.is_some() {
        return None;
    }
    if app.play_state == PlayInputState::InspectBoard && app.selected_hand.is_none() {
        app.game.board[app.board_row][app.board_col].card.as_ref()
    } else {
        None
    }
}

fn render_hero(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    def: &qbt_core::CardDef,
    pattern_owner: Player,
    mode: HeroMode,
) {
    if area.height == 0 || area.width == 0 {
        return;
    }

    let th = app.theme.palette();
    match mode {
        HeroMode::None => {}
        HeroMode::PatternOnly => {
            render_pattern_5x5(frame, area, def, pattern_owner, &th);
        }
        HeroMode::Detail32 | HeroMode::Detail24 | HeroMode::Mini12 => {
            let content_h = match mode {
                HeroMode::Detail32 => 16,
                HeroMode::Detail24 => 12,
                HeroMode::Mini12 => 6,
                _ => unreachable!(),
            };
            let hero_rect = Rect {
                x: area.x,
                y: area.y,
                width: area.width,
                height: area.height.min(content_h),
            };

            let (sprite_size, sprite_col_w) = match mode {
                HeroMode::Detail32 => (
                    SpriteSize::Detail24,
                    34.min(hero_rect.width.saturating_sub(12)),
                ),
                HeroMode::Detail24 => {
                    let w = if hero_rect.width >= 46 { 26 } else { 24 };
                    (SpriteSize::Detail24, w)
                }
                HeroMode::Mini12 => (SpriteSize::Mini12, 13),
                _ => unreachable!(),
            };

            let gap_w = if hero_rect.width >= sprite_col_w + 13 {
                1
            } else {
                0
            };

            let split = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([
                    Constraint::Length(sprite_col_w),
                    Constraint::Length(gap_w),
                    Constraint::Min(10),
                ])
                .split(hero_rect);

            let sprite = app.sprites.resolve(def);
            render_sprite_on_bg(
                frame.buffer_mut(),
                split[0],
                &sprite,
                sprite_size,
                app.graphics,
                app.backdrop,
                Some(th.card_matte),
                &def.short_name,
            );
            render_pattern_5x5(frame, split[2], def, pattern_owner, &th);
        }
    }
}

fn render_card_meta(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    def: &qbt_core::CardDef,
    placed: Option<&PlacedCard>,
) {
    if area.height == 0 || area.width == 0 {
        return;
    }

    let th = app.theme.palette();
    let rarity_color = match def.rarity {
        Rarity::Legendary => th.replace_badge,
        Rarity::Standard => th.text_muted,
        Rarity::Token => th.accent_alt,
    };
    let rarity_span = Span::styled(
        format!("[{}]", localized_rarity(def.rarity, app.locale)),
        Style::default()
            .fg(rarity_color)
            .add_modifier(if def.rarity == Rarity::Legendary {
                Modifier::BOLD
            } else {
                Modifier::empty()
            }),
    );

    let cost_txt = cost_label(def, app.locale);
    let cost_color = if def.placement == Placement::Replace {
        th.replace_badge
    } else {
        th.accent
    };
    let stats_line = if area.width >= 30 {
        Line::from(vec![
            rarity_span,
            Span::styled(" │ ", Style::default().fg(th.border_subtle)),
            Span::styled(
                format!(
                    "{} {cost_txt}",
                    tr4(app.locale, "等级", "等級", "Rank", "ランク")
                ),
                Style::default().fg(cost_color),
            ),
            Span::styled(" │ ", Style::default().fg(th.border_subtle)),
            Span::styled(
                format!(
                    "{} {}",
                    tr4(app.locale, "基础力量", "基礎力量", "Power", "パワー"),
                    def.power
                ),
                Style::default().fg(th.text).add_modifier(Modifier::BOLD),
            ),
        ])
    } else {
        Line::from(vec![
            rarity_span,
            Span::raw(" "),
            Span::styled(cost_txt, Style::default().fg(cost_color)),
            Span::styled(" · ", Style::default().fg(th.text_dim)),
            Span::styled(
                format!(
                    "{} {}",
                    tr4(app.locale, "力量", "力量", "PWR", "力"),
                    def.power
                ),
                Style::default().fg(th.text).add_modifier(Modifier::BOLD),
            ),
        ])
    };

    let secondary_name = match app.locale {
        Locale::ZhCn | Locale::ZhTw | Locale::Ja => def.name.as_str(),
        Locale::En => def.name_zh.as_str(),
    };
    let mut lines = vec![
        Line::from(vec![
            Span::styled(
                app.card_name(def.id),
                Style::default().fg(th.text).add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(secondary_name, Style::default().fg(th.text_muted)),
        ]),
        stats_line,
    ];

    if let Some(p) = placed
        && p.power != def.power
        && area.height >= 4
    {
        let diff = p.power - def.power;
        let diff_color = if diff > 0 { th.positive } else { th.negative };
        lines.push(Line::from(vec![
            Span::styled(
                tr4(
                    app.locale,
                    "场上战力: ",
                    "場上戰力: ",
                    "Board Power: ",
                    "盤面パワー: ",
                ),
                Style::default().fg(th.text_muted),
            ),
            Span::styled(
                format!("{} ({:+})", p.power, diff),
                Style::default().fg(diff_color).add_modifier(Modifier::BOLD),
            ),
        ]));
    }

    lines.push(Line::from(Span::styled(
        card_ability_inline(def, app.catalog, app.locale),
        Style::default().fg(th.p1),
    )));

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), area);
}

fn render_move_preview(frame: &mut Frame, app: &App, area: Rect, preview: Option<&MovePreview>) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    let th = app.theme.palette();

    let title = if preview.is_some() {
        format!(
            " {} (R{},C{}) ",
            tr4(
                app.locale,
                "实时落牌预测",
                "即時落牌預測",
                "Move Preview",
                "配置プレビュー"
            ),
            app.board_row + 1,
            app.board_col + 1
        )
    } else {
        tr4(
            app.locale,
            " 实时落牌预测 ",
            " 即時落牌預測 ",
            " Move Preview ",
            " 配置プレビュー ",
        )
        .into()
    };

    let preview_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(if preview.is_some() {
            th.accent
        } else {
            th.border_subtle
        }))
        .title(title);
    let p_inner = preview_block.inner(area);
    frame.render_widget(preview_block, area);

    if p_inner.height == 0 || p_inner.width == 0 {
        return;
    }

    if let Some(p) = preview {
        let mut lines = vec![
            Line::from(vec![
                Span::styled(
                    tr4(app.locale, "总分 ", "總分 ", "Total ", "合計 "),
                    Style::default().fg(th.text_muted),
                ),
                Span::styled(
                    format!("{}→{}", p.scores_before[0], p.scores_after[0]),
                    Style::default().fg(th.p1).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("({:+})", p.score_delta[0]),
                    Style::default().fg(if p.score_delta[0] >= 0 {
                        th.positive
                    } else {
                        th.negative
                    }),
                ),
                Span::styled(" vs ", Style::default().fg(th.text_muted)),
                Span::styled(
                    format!("{}→{}", p.scores_before[1], p.scores_after[1]),
                    Style::default().fg(th.p2).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("({:+})", p.score_delta[1]),
                    Style::default().fg(if p.score_delta[1] <= 0 {
                        th.positive
                    } else {
                        th.negative
                    }),
                ),
            ]),
            build_lane_delta_line(p, &th),
        ];

        let mut note_spans: Vec<Span> = Vec::new();
        if !p.destroyed_cells.is_empty() {
            note_spans.push(Span::styled(
                format!(
                    "✕{} {}",
                    tr4(app.locale, "摧毁", "摧毀", "Destroy", "消滅"),
                    p.destroyed_cells.len()
                ),
                Style::default()
                    .fg(th.negative)
                    .add_modifier(Modifier::BOLD),
            ));
        }
        if p.spawned_count > 0 {
            if !note_spans.is_empty() {
                note_spans.push(Span::styled(" · ", Style::default().fg(th.text_dim)));
            }
            note_spans.push(Span::styled(
                format!(
                    "+{} {}",
                    tr4(app.locale, "衍生", "衍生", "Spawn", "生成"),
                    p.spawned_count
                ),
                Style::default().fg(th.p1),
            ));
        }
        if !p.changed_cells.is_empty() {
            if !note_spans.is_empty() {
                note_spans.push(Span::styled(" · ", Style::default().fg(th.text_dim)));
            }
            note_spans.push(Span::styled(
                format!(
                    "↑↓{} {}",
                    tr4(app.locale, "变动", "變動", "Shift", "変動"),
                    p.changed_cells.len()
                ),
                Style::default().fg(th.accent),
            ));
        }
        if !note_spans.is_empty() {
            lines.push(Line::from(note_spans));
        }
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), p_inner);
    } else {
        frame.render_widget(
            Paragraph::new(tr4(
                app.locale,
                "选牌并移至黄色高亮合法格查看战力/摧毁预览",
                "選牌並移至黃色高亮合法格檢視戰力/摧毀預測",
                "Lock a card & aim at a yellow legal tile for preview",
                "カードを選び黄色の配置可能マスで効果プレビュー",
            ))
            .style(Style::default().fg(th.text_dim))
            .wrap(Wrap { trim: true }),
            p_inner,
        );
    }
}

fn build_lane_delta_line(p: &MovePreview, th: &ThemePalette) -> Line<'static> {
    let mut spans = Vec::with_capacity(9);
    for (r, &[d0, d1]) in p.row_deltas.iter().enumerate() {
        if r > 0 {
            spans.push(Span::raw("  "));
        }
        spans.push(Span::styled(
            format!("L{}:", r + 1),
            Style::default().fg(th.text_muted),
        ));
        spans.push(Span::styled(
            format!("{:+}", d0),
            Style::default().fg(if d0 > 0 {
                th.positive
            } else if d0 < 0 {
                th.negative
            } else {
                th.text_dim
            }),
        ));
        spans.push(Span::styled("/", Style::default().fg(th.text_dim)));
        spans.push(Span::styled(
            format!("{:+}", d1),
            Style::default().fg(if d1 < 0 {
                th.positive
            } else if d1 > 0 {
                th.negative
            } else {
                th.text_dim
            }),
        ));
    }
    Line::from(spans)
}

fn render_event_log(frame: &mut Frame, app: &App, area: Rect) {
    let th = app.theme.palette();
    let log_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(th.border_subtle))
        .title(tr4(
            app.locale,
            " 事件日志 ",
            " 事件日誌 ",
            " Event Log ",
            " イベントログ ",
        ));
    let l_inner = log_block.inner(area);
    frame.render_widget(log_block, area);

    if l_inner.height == 0 || l_inner.width == 0 {
        return;
    }

    let max_lines = l_inner.height as usize;
    let recent: Vec<Line> = app
        .game
        .history
        .iter()
        .rev()
        .take(max_lines.max(1))
        .rev()
        .map(|entry| {
            let color = if entry.contains("摧毁") {
                th.negative
            } else if entry.starts_with("P1") {
                th.p1
            } else if entry.starts_with("AI") || entry.starts_with("P2") {
                th.p2
            } else {
                th.text_muted
            };
            Line::from(Span::styled(
                format!("· {entry}"),
                Style::default().fg(color),
            ))
        })
        .collect();
    frame.render_widget(Paragraph::new(recent).wrap(Wrap { trim: true }), l_inner);
}
