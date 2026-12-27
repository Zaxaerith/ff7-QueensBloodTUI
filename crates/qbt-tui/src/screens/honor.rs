// SPDX-License-Identifier: GPL-3.0-only
//! Honor & Stats Hall screen (`screens/honor.rs`):
//! - 12-tier Blood Hunter Rank ladder with current rank highlight, points, and progress bar
//! - All-mode medals & completion rates:
//!   * World Tour 9 regions (X/Y each) + Shadowblood Queen Boss medal
//!   * Shinra-8 Cruise Tournament championships + Red XIII exhibition medal
//!   * Gold Saucer 6 special challenges (X/6) + 3 Survival gauntlets (Bronze/Silver/Gold medals & best score)
//!   * Card Carnival 22 puzzles (X/22)
//!   * Career Collection (X/145 unique cards, Y/230 total copies, percentage bar)
//! - Match history summary (total / W-L-D / win rate / highest score) + persisted display prefs
//! - Safe Career Progress Reset with two-step confirmation modal preserving custom decks, replays & controls.

use crate::app::App;
use crate::theme::ThemePalette;
use crate::ui::render_status_bar;
use crate::widgets::{draw_centered_text, tr, tr4, truncate_ellipsis, truncate_width};
use qbt_core::{CareerCatalog, GoldSaucerCatalog, Locale, Player, PuzzleCatalog, SurvivalMedal};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
};
use unicode_width::UnicodeWidthStr;

fn ascii_progress_bar(cur: usize, max: usize, width: usize) -> String {
    let inner = width.max(4);
    let filled = (cur.min(max) * inner + max / 2)
        .checked_div(max)
        .unwrap_or(0);
    let empty = inner.saturating_sub(filled);
    format!("[{}{}]", "#".repeat(filled), "-".repeat(empty))
}

fn medal_badge(
    medal: Option<SurvivalMedal>,
    locale: Locale,
    th: &ThemePalette,
) -> (&'static str, Color) {
    match (locale, medal) {
        (Locale::ZhCn, Some(SurvivalMedal::Gold)) => ("[★金]", th.border_focus),
        (Locale::ZhCn, Some(SurvivalMedal::Silver)) => ("[●银]", th.text),
        (Locale::ZhCn, Some(SurvivalMedal::Bronze)) => ("[·铜]", th.accent_alt),
        (Locale::ZhTw | Locale::Ja, Some(SurvivalMedal::Gold)) => ("[★金]", th.border_focus),
        (Locale::ZhTw | Locale::Ja, Some(SurvivalMedal::Silver)) => ("[●銀]", th.text),
        (Locale::ZhTw | Locale::Ja, Some(SurvivalMedal::Bronze)) => ("[·銅]", th.accent_alt),
        (Locale::En, Some(SurvivalMedal::Gold)) => ("[★GLD]", th.border_focus),
        (Locale::En, Some(SurvivalMedal::Silver)) => ("[●SLV]", th.text),
        (Locale::En, Some(SurvivalMedal::Bronze)) => ("[·BRZ]", th.accent_alt),
        (_, None) => ("[ -- ]", th.text_dim),
    }
}

pub fn render_honor(frame: &mut Frame, app: &mut App, area: Rect) {
    let compact = area.height < 28 || area.width < 98;
    let top_h: u16 = if compact { 1 } else { 3 };

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(top_h),
            Constraint::Length(2),
            Constraint::Min(14),
            Constraint::Length(1),
        ])
        .split(area);

    app.hit_map.honor_btn_reset = None;
    app.hit_map.honor_reset_btn_cancel = None;
    app.hit_map.honor_reset_btn_confirm = None;

    render_honor_header(frame, app, root[0], compact);

    super::expedition::honor(frame, app, root[1]);
    let left_w: u16 = if area.width >= 134 {
        48
    } else if area.width >= 106 {
        38
    } else {
        30
    };
    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(left_w), Constraint::Min(44)])
        .split(root[2]);

    render_blood_rank_ladder(frame, app, body[0], compact);
    render_honor_right_column(frame, app, body[1], compact);

    if app.honor_reset_confirm_open {
        render_honor_reset_confirm_modal(frame, app, area);
    }

    render_status_bar(frame, app, root[3]);
}

fn render_honor_header(frame: &mut Frame, app: &App, area: Rect, compact: bool) {
    let th = app.theme.palette();
    let rank = app.blood_rank();
    let col = app.career_collection();
    let mode_tag = if app.career_mode {
        tr(app.locale, "[★ 生涯模式]", "[★ CAREER]")
    } else {
        tr(app.locale, "[自由模式]", "[FREE PLAY]")
    };
    let line = Line::from(vec![
        Span::styled(
            tr(app.locale, " ★ 荣誉战绩室 ", " ★ Honor & Stats Hall "),
            Style::default()
                .fg(th.border_focus)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            mode_tag,
            if app.career_mode {
                Style::default()
                    .fg(th.select_fg)
                    .bg(th.select_bg)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
                    .fg(th.p1)
                    .bg(th.card_matte)
                    .add_modifier(Modifier::BOLD)
            },
        ),
        Span::styled(" │ ", Style::default().fg(th.text_dim)),
        Span::styled(
            format!(
                "Lv.{}/{} {}",
                rank.rank,
                rank.max_rank,
                rank.title(app.locale)
            ),
            Style::default()
                .fg(th.positive)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ ", Style::default().fg(th.text_dim)),
        Span::styled(
            format!(
                "{} {}/{}",
                tr(app.locale, "图鉴", "Cards"),
                col.unlocked_unique,
                col.total_unique
            ),
            Style::default().fg(th.p1),
        ),
        Span::styled(
            format!(
                " │ [L]{} [M]{} [B]{}",
                app.locale.code(),
                match app.graphics {
                    crate::renderer::halfblock::GraphicsMode::Halfblock => "HB",
                    crate::renderer::halfblock::GraphicsMode::TextOnly => "TXT",
                },
                match app.backdrop {
                    crate::renderer::halfblock::BackdropMode::SubtleFrame => {
                        tr(app.locale, "衬底", "Matte")
                    }
                    crate::renderer::halfblock::BackdropMode::TerminalNative => {
                        tr(app.locale, "透明", "Clear")
                    }
                }
            ),
            Style::default().fg(th.text_muted),
        ),
    ]);

    if compact {
        frame.render_widget(Paragraph::new(line), area);
    } else {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(th.border))
            .style(Style::default().bg(th.panel_bg))
            .title(tr4(
                app.locale,
                " 战血荣誉殿堂 · 勋章、图鉴收集与战绩总览 ",
                " 戰血榮譽殿堂 · 勳章、圖鑑收集與戰績總覽 ",
                " Blood Hunter Honor Hall · Medals, Collection & Stats ",
                " ブラッドハンター栄誉室 · 勲章・図鑑・戦績一覧 ",
            ));
        frame.render_widget(Paragraph::new(line).block(block), area);
    }
}

fn render_blood_rank_ladder(frame: &mut Frame, app: &App, area: Rect, compact: bool) {
    let th = app.theme.palette();
    let rank_info = app.blood_rank();
    let career_cat = CareerCatalog::embedded();
    let ranks = career_cat.blood_ranks();

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(th.border_focus))
        .style(Style::default().bg(th.panel_bg))
        .title(tr(
            app.locale,
            " 战血 12 段位阶梯墙 ",
            " Blood Hunter 12-Rank Ladder ",
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width < 12 || inner.height < 6 {
        return;
    }

    let buf = frame.buffer_mut();
    let mut y = inner.y;
    let max_y = inner.y + inner.height;

    // Summary line 1: Current rank & title
    let cur_title = format!(
        "★ Lv.{}/{} {}",
        rank_info.rank,
        rank_info.max_rank,
        rank_info.title(app.locale)
    );
    buf.set_string(
        inner.x,
        y,
        truncate_ellipsis(&cur_title, inner.width as usize),
        Style::default()
            .fg(th.border_focus)
            .add_modifier(Modifier::BOLD),
    );
    y += 1;

    // Summary line 2: Points & remaining to next rank
    if y < max_y {
        let pts_line = if let Some(next_th) = rank_info.next_threshold {
            match app.locale {
                Locale::ZhCn => format!(
                    "积分 {} / {} pt (距下段 +{})",
                    rank_info.points, next_th, rank_info.wins_to_next_rank
                ),
                Locale::ZhTw => format!(
                    "積分 {} / {} pt (距下段 +{})",
                    rank_info.points, next_th, rank_info.wins_to_next_rank
                ),
                Locale::En => format!(
                    "Pts {} / {} (+{} to next)",
                    rank_info.points, next_th, rank_info.wins_to_next_rank
                ),
                Locale::Ja => format!(
                    "{} / {} pt (次まで +{})",
                    rank_info.points, next_th, rank_info.wins_to_next_rank
                ),
            }
        } else {
            match app.locale {
                Locale::ZhCn => format!("积分 {} pt · 已达最高血色大宗师!", rank_info.points),
                Locale::ZhTw => format!("積分 {} pt · 已達最高血色大宗師!", rank_info.points),
                Locale::En => format!("Pts {} · Max Blood Grandmaster!", rank_info.points),
                Locale::Ja => format!("{} pt · 最高位グランドマスター!", rank_info.points),
            }
        };
        buf.set_string(
            inner.x,
            y,
            truncate_ellipsis(&pts_line, inner.width as usize),
            Style::default().fg(if rank_info.is_max_rank {
                th.positive
            } else {
                th.p1
            }),
        );
        y += 1;
    }

    // Summary line 3: Progress bar to next rank (or overall max threshold)
    if y < max_y {
        let (bar_cur, bar_max) = if let Some(next_th) = rank_info.next_threshold {
            let span = next_th.saturating_sub(rank_info.current_threshold).max(1);
            let prog = rank_info.points.saturating_sub(rank_info.current_threshold);
            (prog.min(span), span)
        } else {
            (1, 1)
        };
        let pct = (bar_cur * 100) / bar_max.max(1);
        let pct_str = format!(" {:>3}%", pct);
        let bar_w = (inner.width as usize)
            .saturating_sub(pct_str.width() + 2)
            .clamp(6, 26);
        let bar_line = format!("{}{pct_str}", ascii_progress_bar(bar_cur, bar_max, bar_w));
        buf.set_string(
            inner.x,
            y,
            truncate_width(&bar_line, inner.width as usize),
            Style::default().fg(if rank_info.is_max_rank {
                th.positive
            } else {
                th.accent
            }),
        );
        y += 1;
    }

    // Optional divider when enough height remains for all 12 ranks
    if y + (ranks.len() as u16) < max_y {
        buf.set_string(
            inner.x,
            y,
            "─".repeat(inner.width as usize),
            Style::default().fg(th.border_subtle),
        );
        y += 1;
    }

    // Render all 12 Blood Hunter ranks
    let extra_space = !compact && inner.height >= 28;
    for spec in ranks {
        if y >= max_y {
            break;
        }
        let is_current = spec.rank == rank_info.rank;
        let achieved = spec.rank < rank_info.rank;
        let mark = if is_current {
            "▶"
        } else if achieved {
            "★"
        } else {
            "·"
        };
        let pt_tag = format!("{:>2}pt", spec.min_points);
        let prefix = if inner.width >= 34 {
            format!("{mark} Lv.{:02} ", spec.rank)
        } else {
            format!("{mark}L{:02} ", spec.rank)
        };
        let name_budget = (inner.width as usize)
            .saturating_sub(prefix.width() + pt_tag.width() + 1)
            .max(4);
        let name = truncate_ellipsis(spec.title(app.locale), name_budget);
        let pad =
            (inner.width as usize).saturating_sub(prefix.width() + name.width() + pt_tag.width());
        let row_str = format!("{prefix}{name}{}{pt_tag}", " ".repeat(pad));

        let style = if is_current {
            Style::default()
                .fg(th.select_fg)
                .bg(th.select_bg)
                .add_modifier(Modifier::BOLD)
        } else if achieved {
            Style::default().fg(th.positive).bg(th.panel_bg)
        } else {
            Style::default().fg(th.text_dim).bg(th.panel_bg)
        };
        buf.set_string(
            inner.x,
            y,
            truncate_width(&row_str, inner.width as usize),
            style,
        );
        y += 1;
        if extra_space && y < max_y {
            y += 1;
        }
    }

    // Bottom hint if room remains
    if y < max_y {
        let foot = tr(
            app.locale,
            "积分来源：首次击败巡回对手/女王 + 神罗丸夺冠",
            "Points: First-time Tour/Boss wins + Shinra-8 Title",
        );
        buf.set_string(
            inner.x,
            max_y - 1,
            truncate_ellipsis(foot, inner.width as usize),
            Style::default().fg(th.text_dim),
        );
    }
}

fn render_honor_right_column(frame: &mut Frame, app: &mut App, area: Rect, compact: bool) {
    let history_h: u16 = if compact { 4 } else { 7 };
    let reset_h: u16 = if compact { 4 } else { 5 };
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(11),
            Constraint::Length(history_h),
            Constraint::Length(reset_h),
        ])
        .split(area);

    render_medals_and_completion(frame, app, v[0], compact);
    render_history_and_prefs(frame, app, v[1]);
    render_career_reset_panel(frame, app, v[2]);
}

fn render_medals_and_completion(frame: &mut Frame, app: &App, area: Rect, compact: bool) {
    let th = app.theme.palette();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(th.border))
        .style(Style::default().bg(th.panel_bg))
        .title(tr(
            app.locale,
            " 全模式勋章与完成率 (巡回 · 锦标赛 · 金碟 · 嘉年华 · 图鉴) ",
            " All-Mode Medals & Completion (Tour · Trny · GS · Carnival · Codex) ",
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width < 20 || inner.height < 6 {
        return;
    }

    let career_cat = CareerCatalog::embedded();
    let gs_cat = GoldSaucerCatalog::embedded();
    let puz_cat = PuzzleCatalog::embedded();
    let progress = &app.career_progress;
    let col = app.career_collection();

    let regions = career_cat.world_tour_regions();
    let wt_challengers_total: usize = regions.iter().map(|r| r.challenger_ids.len()).sum();
    let wt_total = wt_challengers_total + 1; // 33 + Shadowblood Queen Boss
    let wt_done = progress.defeated_challenger_count().min(wt_total);
    let boss_defeated = progress.is_boss_defeated();

    let trny = &progress.tournament;
    let gs_ch_done = gs_cat
        .challenges()
        .iter()
        .filter(|c| progress.gold_saucer.get(&c.id).is_some_and(|r| r.wins > 0))
        .count();
    let gs_ch_total = gs_cat.challenges().len();

    let puz_total = puz_cat.len();
    let puz_done = puz_cat
        .all()
        .iter()
        .filter(|p| {
            progress.carnival.get(&p.id).is_some_and(|r| r.cleared)
                || app.storage.is_puzzle_cleared(&p.id)
        })
        .count();

    let mut y = inner.y;
    let max_y = inner.y + inner.height;
    let w = inner.width as usize;

    // Row 0: World Tour + Shadowblood Queen Boss medal
    if y < max_y {
        let boss_badge = if boss_defeated {
            tr4(
                app.locale,
                "[★ 黑红女王已破]",
                "[★ 黑紅女王已破]",
                "[★ QUEEN DEFEATED]",
                "[★ 女王撃破済]",
            )
        } else {
            tr4(
                app.locale,
                "[黑红女王 未击败]",
                "[黑紅女王 未擊敗]",
                "[Queen Undefeated]",
                "[女王 未撃破]",
            )
        };
        let line = Line::from(vec![
            Span::styled(
                match app.locale {
                    Locale::ZhCn => format!("世界巡回 {wt_done}/{wt_total} "),
                    Locale::ZhTw => format!("世界巡迴 {wt_done}/{wt_total} "),
                    Locale::En => format!("World Tour {wt_done}/{wt_total} "),
                    Locale::Ja => format!("ツアー {wt_done}/{wt_total} "),
                },
                Style::default().fg(th.p2).add_modifier(Modifier::BOLD),
            ),
            Span::styled("│ ", Style::default().fg(th.text_dim)),
            Span::styled(
                boss_badge,
                Style::default()
                    .fg(if boss_defeated {
                        th.border_focus
                    } else {
                        th.text_dim
                    })
                    .add_modifier(if boss_defeated {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
        ]);
        frame.render_widget(Paragraph::new(line), Rect::new(inner.x, y, inner.width, 1));
        y += 1;
    }

    // Rows 1..=3: 9 World Tour Regions arranged cleanly in 3x3 cells (zero overflow even at 80x24)
    let cell_w = (inner.width / 3).max(12);
    for chunk in regions.chunks(3) {
        if y >= max_y {
            break;
        }
        for (col_idx, stage) in chunk.iter().enumerate() {
            let cx = inner.x + (col_idx as u16) * cell_w;
            let avail = if col_idx == 2 {
                inner.width.saturating_sub(cell_w * 2) as usize
            } else {
                cell_w as usize
            };
            let done = stage
                .challenger_ids
                .iter()
                .filter(|id| progress.is_challenger_defeated(id))
                .count();
            let total = stage.challenger_ids.len();
            let cleared = total > 0 && done >= total;
            let mark = if cleared { "★" } else { "·" };
            let ratio = format!(" {done}/{total}");
            let name_budget = avail
                .saturating_sub(mark.width() + ratio.width() + 1)
                .max(3);
            let rname = truncate_width(stage.name(app.locale), name_budget);
            let txt = format!("{mark}{rname}{ratio}");
            let color = if cleared {
                th.positive
            } else if done > 0 {
                th.p1
            } else {
                th.text_muted
            };
            frame.buffer_mut().set_string(
                cx,
                y,
                truncate_width(&txt, avail),
                Style::default().fg(color),
            );
        }
        y += 1;
    }

    // Optional spacer on tall screens
    if !compact && inner.height >= 16 && y < max_y {
        frame.buffer_mut().set_string(
            inner.x,
            y,
            "─".repeat(w),
            Style::default().fg(th.border_subtle),
        );
        y += 1;
    }

    // Shinra-8 Cruise Tournament championships + Red XIII exhibition medal
    if y < max_y {
        let wide_line = w >= 54;
        let exh_badge = match (app.locale, trny.exhibition_cleared, wide_line) {
            (Locale::ZhCn, true, true) => "[★ 赤牙表演赛通关]",
            (Locale::ZhCn, true, false) => "[★赤牙通关]",
            (Locale::ZhCn, false, true) => "[赤牙表演赛 未通关]",
            (Locale::ZhCn, false, false) => "[赤牙未破]",
            (Locale::ZhTw, true, true) => "[★ 赤牙表演賽通關]",
            (Locale::ZhTw, true, false) => "[★赤牙通關]",
            (Locale::ZhTw, false, true) => "[赤牙表演賽 未通關]",
            (Locale::ZhTw, false, false) => "[赤牙未破]",
            (Locale::En, true, true) => "[★ Red XIII Cleared]",
            (Locale::En, true, false) => "[★Red XIII OK]",
            (Locale::En, false, true) => "[Red XIII Pending]",
            (Locale::En, false, false) => "[Red XIII --]",
            (Locale::Ja, true, true) => "[★ レッドXIII突破]",
            (Locale::Ja, true, false) => "[★EX突破]",
            (Locale::Ja, false, true) => "[EX 未突破]",
            (Locale::Ja, false, false) => "[EX --]",
        };
        let trny_prefix = match (app.locale, wide_line) {
            (Locale::ZhCn, true) => format!(
                "神罗丸锦标赛: 夺冠 {} 次 (最佳{}/5) ",
                trny.championships, trny.best_run_wins
            ),
            (Locale::ZhCn, false) => format!(
                "神罗丸: 夺冠{}次 ({}/5) ",
                trny.championships, trny.best_run_wins
            ),
            (Locale::ZhTw, true) => format!(
                "神羅丸錦標賽: 奪冠 {} 次 (最佳{}/5) ",
                trny.championships, trny.best_run_wins
            ),
            (Locale::ZhTw, false) => format!(
                "神羅丸: 奪冠{}次 ({}/5) ",
                trny.championships, trny.best_run_wins
            ),
            (Locale::En, true) => format!(
                "Shinra-8 Trny: {} Titles (Best {}/5) ",
                trny.championships, trny.best_run_wins
            ),
            (Locale::En, false) => format!(
                "Shinra-8: {}T ({}/5) ",
                trny.championships, trny.best_run_wins
            ),
            (Locale::Ja, true) => format!(
                "第八神羅丸: 優勝 {} 回 (最高{}/5) ",
                trny.championships, trny.best_run_wins
            ),
            (Locale::Ja, false) => format!(
                "神羅丸: 優勝{} ({}/5) ",
                trny.championships, trny.best_run_wins
            ),
        };
        let line = Line::from(vec![
            Span::styled(
                trny_prefix,
                Style::default()
                    .fg(th.border_focus)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                exh_badge,
                Style::default().fg(if trny.exhibition_cleared {
                    th.positive
                } else {
                    th.text_dim
                }),
            ),
        ]);
        frame.render_widget(Paragraph::new(line), Rect::new(inner.x, y, inner.width, 1));
        y += 1;
    }

    // Gold Saucer 6 Special Challenges + Card Carnival 22 Puzzles
    if !compact && inner.height >= 15 {
        if y < max_y {
            let gs_str = match app.locale {
                Locale::ZhCn => format!(
                    "金碟 6 特殊挑战: {gs_ch_done}/{gs_ch_total}  {}",
                    if gs_ch_done >= gs_ch_total {
                        "[★ 全破]"
                    } else {
                        "[进行中]"
                    }
                ),
                Locale::ZhTw => format!(
                    "金碟 6 特殊挑戰: {gs_ch_done}/{gs_ch_total}  {}",
                    if gs_ch_done >= gs_ch_total {
                        "[★ 全破]"
                    } else {
                        "[進行中]"
                    }
                ),
                Locale::En => format!(
                    "Gold Saucer Challenges: {gs_ch_done}/{gs_ch_total}  {}",
                    if gs_ch_done >= gs_ch_total {
                        "[★ ALL CLEAR]"
                    } else {
                        "[In Progress]"
                    }
                ),
                Locale::Ja => format!(
                    "ゴールドソーサー挑戦: {gs_ch_done}/{gs_ch_total}  {}",
                    if gs_ch_done >= gs_ch_total {
                        "[★ 全制覇]"
                    } else {
                        "[挑戦中]"
                    }
                ),
            };
            frame.buffer_mut().set_string(
                inner.x,
                y,
                truncate_ellipsis(&gs_str, w),
                Style::default().fg(if gs_ch_done >= gs_ch_total {
                    th.positive
                } else {
                    th.replace_badge
                }),
            );
            y += 1;
        }
        if y < max_y {
            let puz_pct = (puz_done * 100).checked_div(puz_total).unwrap_or(0);
            let puz_str = match app.locale {
                Locale::ZhCn => format!(
                    "卡牌嘉年华残局: {puz_done}/{puz_total} ({puz_pct}%)  {}",
                    ascii_progress_bar(puz_done, puz_total, 12)
                ),
                Locale::ZhTw => format!(
                    "卡牌嘉年華殘局: {puz_done}/{puz_total} ({puz_pct}%)  {}",
                    ascii_progress_bar(puz_done, puz_total, 12)
                ),
                Locale::En => format!(
                    "Card Carnival: {puz_done}/{puz_total} ({puz_pct}%)  {}",
                    ascii_progress_bar(puz_done, puz_total, 12)
                ),
                Locale::Ja => format!(
                    "カードカーニバル: {puz_done}/{puz_total} ({puz_pct}%)  {}",
                    ascii_progress_bar(puz_done, puz_total, 12)
                ),
            };
            frame.buffer_mut().set_string(
                inner.x,
                y,
                truncate_ellipsis(&puz_str, w),
                Style::default().fg(if puz_done >= puz_total {
                    th.positive
                } else {
                    th.p1
                }),
            );
            y += 1;
        }
    } else if y < max_y {
        let combined = match app.locale {
            Locale::ZhCn => {
                format!("金碟挑战: {gs_ch_done}/{gs_ch_total} │ 卡牌嘉年华: {puz_done}/{puz_total}")
            }
            Locale::ZhTw => {
                format!("金碟挑戰: {gs_ch_done}/{gs_ch_total} │ 卡牌嘉年華: {puz_done}/{puz_total}")
            }
            Locale::En => {
                format!(
                    "GS Challenges: {gs_ch_done}/{gs_ch_total} │ Carnival: {puz_done}/{puz_total}"
                )
            }
            Locale::Ja => {
                format!("GS挑戦: {gs_ch_done}/{gs_ch_total} │ パズル: {puz_done}/{puz_total}")
            }
        };
        frame.buffer_mut().set_string(
            inner.x,
            y,
            truncate_ellipsis(&combined, w),
            Style::default().fg(th.replace_badge),
        );
        y += 1;
    }

    // 3 Gold Saucer Survival Gauntlets (Boot Camp / Extreme / Nightmare)
    for surv in gs_cat.survival_challenges() {
        if y >= max_y {
            break;
        }
        let rec = progress.survival.get(&surv.id);
        let best_medal = rec.and_then(|r| r.best_medal);
        let best_score = rec.map_or(0, |r| r.best_cumulative_score);
        let clears = rec.map_or(0, |r| r.clears);
        let (mbadge, mcolor) = medal_badge(best_medal, app.locale, &th);

        let score_part = match app.locale {
            Locale::ZhCn => {
                if w >= 56 {
                    format!(
                        " 最佳 {:>3}分 · 过关{}次 (铜{}/银{}/金{})",
                        best_score,
                        clears,
                        surv.targets.bronze,
                        surv.targets.silver,
                        surv.targets.gold
                    )
                } else {
                    format!(" 最佳{:>3}分 ({}次)", best_score, clears)
                }
            }
            Locale::ZhTw => {
                if w >= 56 {
                    format!(
                        " 最佳 {:>3}分 · 過關{}次 (銅{}/銀{}/金{})",
                        best_score,
                        clears,
                        surv.targets.bronze,
                        surv.targets.silver,
                        surv.targets.gold
                    )
                } else {
                    format!(" 最佳{:>3}分 ({}次)", best_score, clears)
                }
            }
            Locale::En => {
                if w >= 56 {
                    format!(
                        " Best {:>3} · {}x (B{}/S{}/G{})",
                        best_score,
                        clears,
                        surv.targets.bronze,
                        surv.targets.silver,
                        surv.targets.gold
                    )
                } else {
                    format!(" Best {:>3} ({}x)", best_score, clears)
                }
            }
            Locale::Ja => {
                if w >= 56 {
                    format!(
                        " 最高 {:>3}点 · {}回 (銅{}/銀{}/金{})",
                        best_score,
                        clears,
                        surv.targets.bronze,
                        surv.targets.silver,
                        surv.targets.gold
                    )
                } else {
                    format!(" 最高{:>3}点 ({}回)", best_score, clears)
                }
            }
        };
        let label_prefix = tr(app.locale, "生存·", "Surv ");
        let name_budget = w
            .saturating_sub(label_prefix.width() + mbadge.width() + score_part.width() + 1)
            .max(6);
        let sname = truncate_width(surv.name(app.locale), name_budget);
        let line = Line::from(vec![
            Span::styled(label_prefix, Style::default().fg(th.text_dim)),
            Span::styled(
                format!("{sname} "),
                Style::default().fg(th.text).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                mbadge,
                Style::default().fg(mcolor).add_modifier(Modifier::BOLD),
            ),
            Span::styled(score_part, Style::default().fg(th.text_muted)),
        ]);
        frame.render_widget(Paragraph::new(line), Rect::new(inner.x, y, inner.width, 1));
        y += 1;
    }

    // Optional spacer before Career Collection on spacious screens
    if !compact && inner.height >= 17 && y + 2 < max_y {
        frame.buffer_mut().set_string(
            inner.x,
            y,
            "─".repeat(w),
            Style::default().fg(th.border_subtle),
        );
        y += 1;
    }

    // Career Card Collection: Unique X/145, Total copies Y/230, percentage + bar
    let col_pct = (col.unlocked_unique * 100)
        .checked_div(col.total_unique)
        .unwrap_or(0);
    if y < max_y {
        let col_line = match app.locale {
            Locale::ZhCn => format!(
                "生涯图鉴收集: 唯一编号 {}/{} ({col_pct}%) │ 总张数 {}/{}",
                col.unlocked_unique, col.total_unique, col.unlocked_copies, col.total_copies
            ),
            Locale::ZhTw => format!(
                "生涯圖鑑收集: 唯一編號 {}/{} ({col_pct}%) │ 總張數 {}/{}",
                col.unlocked_unique, col.total_unique, col.unlocked_copies, col.total_copies
            ),
            Locale::En => format!(
                "Career Collection: {}/{} unique ({col_pct}%) │ {}/{} copies",
                col.unlocked_unique, col.total_unique, col.unlocked_copies, col.total_copies
            ),
            Locale::Ja => format!(
                "収集進捗: {}/{} 種 ({col_pct}%) │ 計 {}/{} 枚",
                col.unlocked_unique, col.total_unique, col.unlocked_copies, col.total_copies
            ),
        };
        frame.buffer_mut().set_string(
            inner.x,
            y,
            truncate_ellipsis(&col_line, w),
            Style::default()
                .fg(if col.unlocked_unique >= col.total_unique {
                    th.border_focus
                } else {
                    th.p1
                })
                .add_modifier(Modifier::BOLD),
        );
        y += 1;
    }
    if y < max_y {
        let bar_w = w.saturating_sub(14).clamp(10, 38);
        let bar = ascii_progress_bar(col.unlocked_unique, col.total_unique, bar_w);
        let txt = format!("{bar} {col_pct:>3}%");
        frame.buffer_mut().set_string(
            inner.x,
            y,
            truncate_width(&txt, w),
            Style::default().fg(th.positive),
        );
    }
}

fn render_history_and_prefs(frame: &mut Frame, app: &App, area: Rect) {
    let th = app.theme.palette();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(th.border))
        .style(Style::default().bg(th.panel_bg))
        .title(tr(
            app.locale,
            " 历史对局战绩摘要 & 已保存偏好 ",
            " Match History Summary & Saved Preferences ",
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width < 16 || inner.height < 2 {
        return;
    }

    let replays = &app.storage.data.recent_replays;
    let total = replays.len();
    let wins = replays
        .iter()
        .filter(|r| r.winner == Some(Player::P1))
        .count();
    let losses = replays
        .iter()
        .filter(|r| r.winner == Some(Player::P2))
        .count();
    let draws = total.saturating_sub(wins + losses);
    let win_rate = (wins * 100).checked_div(total).unwrap_or(0);
    let replay_best = replays.iter().map(|r| r.p1_score).max().unwrap_or(0);
    let career_best = app
        .career_progress
        .challengers
        .values()
        .map(|r| r.best_score)
        .chain(
            app.career_progress
                .gold_saucer
                .values()
                .map(|r| r.best_score),
        )
        .chain(app.career_progress.carnival.values().map(|r| r.best_score))
        .max()
        .unwrap_or(0);
    let best_single = replay_best.max(career_best);

    let wt_wins: u32 = app
        .career_progress
        .challengers
        .values()
        .map(|r| r.wins)
        .sum();
    let gs_wins: u32 = app
        .career_progress
        .gold_saucer
        .values()
        .map(|r| r.wins)
        .sum();
    let surv_clears: u32 = app
        .career_progress
        .survival
        .values()
        .map(|r| r.clears)
        .sum();

    let lines = vec![
        Line::from(vec![
            Span::styled(
                tr(app.locale, "回放记录: ", "Replays: "),
                Style::default().fg(th.text_dim),
            ),
            Span::styled(
                match app.locale {
                    Locale::ZhCn => {
                        format!("{total} 局 ({wins}胜 / {losses}负 / {draws}平 · 胜率 {win_rate}%)")
                    }
                    Locale::ZhTw => {
                        format!("{total} 局 ({wins}勝 / {losses}負 / {draws}平 · 勝率 {win_rate}%)")
                    }
                    Locale::En => {
                        format!("{total} matches ({wins}W / {losses}L / {draws}D · {win_rate}%)")
                    }
                    Locale::Ja => {
                        format!("{total} 戦 ({wins}勝 / {losses}敗 / {draws}分 · 勝率 {win_rate}%)")
                    }
                },
                Style::default().fg(th.text).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled(
                match app.locale {
                    Locale::ZhCn => format!("单局最高分: {best_single} 分"),
                    Locale::ZhTw => format!("單局最高分: {best_single} 分"),
                    Locale::En => format!("Best Score: {best_single} pts"),
                    Locale::Ja => format!("最高スコア: {best_single} 点"),
                },
                Style::default()
                    .fg(th.border_focus)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" │ ", Style::default().fg(th.text_dim)),
            Span::styled(
                match app.locale {
                    Locale::ZhCn => {
                        format!(
                            "生涯累计胜场: 巡回 {wt_wins} · 金碟 {gs_wins} · 生存 {surv_clears}"
                        )
                    }
                    Locale::ZhTw => {
                        format!(
                            "生涯累計勝場: 巡迴 {wt_wins} · 金碟 {gs_wins} · 生存 {surv_clears}"
                        )
                    }
                    Locale::En => {
                        format!("Career Wins: Tour {wt_wins} · GS {gs_wins} · Surv {surv_clears}")
                    }
                    Locale::Ja => {
                        format!("通算勝利: ツアー {wt_wins} · GS {gs_wins} · 生存 {surv_clears}")
                    }
                },
                Style::default().fg(th.p1),
            ),
        ]),
        Line::from(vec![
            Span::styled(
                tr4(
                    app.locale,
                    "偏好自动保存: ",
                    "偏好自動儲存: ",
                    "Saved Prefs: ",
                    "保存設定: ",
                ),
                Style::default().fg(th.text_dim),
            ),
            Span::styled(
                format!(
                    "[L]{} │ [M]{} │ [B]{} │ [K]{}",
                    app.locale.label(),
                    app.graphics.label_localized(app.locale),
                    app.backdrop.label_localized(app.locale),
                    app.controls.anim_speed.label(app.locale)
                ),
                Style::default().fg(th.positive),
            ),
        ]),
    ];

    for (idx, line) in lines.into_iter().enumerate() {
        let y = inner.y + idx as u16;
        if y >= inner.y + inner.height {
            break;
        }
        frame.render_widget(Paragraph::new(line), Rect::new(inner.x, y, inner.width, 1));
    }
    if inner.height >= 5 {
        frame.buffer_mut().set_string(
            inner.x,
            inner.y + inner.height - 1,
            truncate_ellipsis(
                tr(
                    app.locale,
                    "提示：按 [L]切语言 / [M]切图形 / [B]切衬底 / [K]操控设置 均会自动写入 save.v1.json",
                    "Tip: [L]Lang / [M]Graphics / [B]Backdrop / [K]Controls auto-save to save.v1.json",
                ),
                inner.width as usize,
            ),
            Style::default().fg(th.text_dim),
        );
    }
}

fn render_career_reset_panel(frame: &mut Frame, app: &mut App, area: Rect) {
    let th = app.theme.palette();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(th.crimson))
        .style(Style::default().bg(th.panel_bg))
        .title(tr(
            app.locale,
            " 生涯档案安全重置 (双步确认保护) ",
            " Career Safe Reset (Two-Step Guard) ",
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width < 16 || inner.height < 2 {
        return;
    }

    let note = tr(
        app.locale,
        "清空生涯段位/击败/通关与锦标赛·生存断点；严格保留 8 个自建牌组、历史回放与操控/显示设置。",
        "Clears Career rank/wins/clears & active runs; KEEPS all 8 custom decks, replays & controls/prefs.",
    );
    frame.buffer_mut().set_string(
        inner.x,
        inner.y,
        truncate_ellipsis(note, inner.width as usize),
        Style::default().fg(th.text_muted),
    );

    let g = app.glyphs();
    let btn_y = inner.y + inner.height - 1;
    let btns = [
        crate::widgets::button_bar::ButtonSpec::new(
            tr4(
                app.locale,
                "[Esc] 返回大厅",
                "[Esc] 返回大廳",
                "[Esc] Back to Lobby",
                "[Esc] ロビーへ",
            ),
            th.accent,
        ),
        crate::widgets::button_bar::ButtonSpec::new(
            tr4(
                app.locale,
                "[Shift+R] 重置生涯进度",
                "[Shift+R] 重置生涯進度",
                "[Shift+R] Reset Career",
                "[Shift+R] キャリア初期化",
            ),
            th.negative,
        ),
    ];
    let rects = crate::widgets::button_bar::render_button_bar(
        frame,
        Rect::new(inner.x, btn_y, inner.width, 1),
        &btns,
        app.honor_btn_cursor,
        !app.honor_reset_confirm_open,
        crate::widgets::button_bar::ButtonOrientation::Horizontal,
        2,
        &th,
        &g,
    );
    app.hit_map.honor_btn_back = rects.first().copied();
    app.hit_map.honor_btn_reset = rects.get(1).copied();
}

fn render_honor_reset_confirm_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    let th = app.theme.palette();
    let w = area.width.saturating_sub(6).min(64).max(40.min(area.width));
    let h = area
        .height
        .saturating_sub(4)
        .min(12)
        .max(9.min(area.height));
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    let modal = Rect::new(x, y, w, h);

    frame.render_widget(Clear, modal);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(th.negative))
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .title(tr(
            app.locale,
            " 二次确认：重置生涯进度？ ",
            " Confirm: Reset Career Progress? ",
        ));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);

    if inner.height < 5 || inner.width < 24 {
        return;
    }

    let body_h = inner.height.saturating_sub(3);
    let body_area = Rect::new(inner.x, inner.y, inner.width, body_h);
    let lines = vec![
        Line::from(Span::styled(
            tr(
                app.locale,
                "警告：确认后将清空以下生涯数据（不可撤销）：",
                "Warning: This will permanently clear:",
            ),
            Style::default()
                .fg(th.negative)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            tr(
                app.locale,
                "• 战血段位、巡回/Boss/锦标赛/金碟/生存/嘉年华进度与断点",
                "• Blood Rank, Tour/Boss/Trny/GS/Survival/Carnival progress & checkpoints",
            ),
            Style::default().fg(th.text),
        )),
        Line::from(Span::styled(
            tr(
                app.locale,
                "严格保留：8 个自建牌组槽位、历史对局回放与 [K]/[L]/[M]/[B] 设置。",
                "PRESERVED: All 8 custom deck slots, replays, and [K]/[L]/[M]/[B] settings.",
            ),
            Style::default()
                .fg(th.positive)
                .add_modifier(Modifier::BOLD),
        )),
    ];
    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Left)
            .wrap(Wrap { trim: true }),
        body_area,
    );

    let g = app.glyphs();
    let btn_y = inner.y + inner.height - 2;
    let cancel_txt = tr4(
        app.locale,
        "[Esc] 取消 · 保留进度",
        "[Esc] 取消 · 保留進度",
        "[Esc] Cancel (Keep)",
        "[Esc] キャンセル",
    );
    let confirm_txt = tr4(
        app.locale,
        "[Y] 确认重置生涯",
        "[Y] 確認重置生涯",
        "[Y] Confirm Reset",
        "[Y] リセット実行",
    );
    let modal_btns = [
        crate::widgets::button_bar::ButtonSpec::new(cancel_txt, th.positive),
        crate::widgets::button_bar::ButtonSpec::new(confirm_txt, th.negative),
    ];
    let rects = crate::widgets::button_bar::render_button_bar(
        frame,
        Rect::new(inner.x, btn_y, inner.width, 1),
        &modal_btns,
        app.honor_reset_confirm_cursor,
        true,
        crate::widgets::button_bar::ButtonOrientation::Horizontal,
        2,
        &th,
        &g,
    );
    app.hit_map.honor_reset_btn_cancel = rects.first().copied();
    app.hit_map.honor_reset_btn_confirm = rects.get(1).copied();

    let confirm_hint = match app.locale {
        Locale::ZhCn => format!(
            "{}切换选项  {}执行  {}取消",
            g.dir_lr(),
            g.confirm(),
            g.cancel()
        ),
        Locale::ZhTw => format!(
            "{}切換選項  {}執行  {}取消",
            g.dir_lr(),
            g.confirm(),
            g.cancel()
        ),
        Locale::En => format!(
            "{}Select  {}Apply  {}Cancel",
            g.dir_lr(),
            g.confirm(),
            g.cancel()
        ),
        Locale::Ja => format!(
            "{}選択  {}決定  {}キャンセル",
            g.dir_lr(),
            g.confirm(),
            g.cancel()
        ),
    };
    draw_centered_text(
        frame.buffer_mut(),
        inner,
        inner.y + inner.height - 1,
        &confirm_hint,
        Style::default().fg(th.text_dim),
    );
}
