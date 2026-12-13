// SPDX-License-Identifier: GPL-3.0-only
//! Lightweight optional Top-5 Multi-PV AI analysis widget shared by Tabletop practice mode
//! and the Replay screen. Strictly displays public-information `BotView` evaluations from
//! `qbt_ai::analyze_top_moves` (never peeks at opposing hidden hands or deck order).

use crate::app::App;
use crate::widgets::{tr4, truncate_ellipsis};
use qbt_ai::{BotAction, CandidateMoveEval, SearchMode, TacticalTag, TopMovesAnalysis};
use qbt_core::Locale;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};

pub const fn search_mode_label(mode: SearchMode, locale: Locale) -> &'static str {
    match (locale, mode) {
        (Locale::ZhCn, SearchMode::Heuristic) => "启发式",
        (Locale::ZhCn, SearchMode::IsMcts) => "IS-MCTS",
        (Locale::ZhTw, SearchMode::Heuristic) => "啟發式",
        (Locale::ZhTw, SearchMode::IsMcts) => "IS-MCTS",
        (Locale::En, SearchMode::Heuristic) => "Heuristic",
        (Locale::En, SearchMode::IsMcts) => "IS-MCTS",
        (Locale::Ja, SearchMode::Heuristic) => "評価関数",
        (Locale::Ja, SearchMode::IsMcts) => "IS-MCTS",
    }
}

pub const fn tactical_tag_short(tag: TacticalTag, locale: Locale) -> &'static str {
    match (locale, tag) {
        (Locale::ZhCn, TacticalTag::WinLock) => "胜势",
        (Locale::ZhCn, TacticalTag::LaneFlip) => "翻线",
        (Locale::ZhCn, TacticalTag::Destroy) => "摧毁",
        (Locale::ZhCn, TacticalTag::Enhancement) => "强化",
        (Locale::ZhCn, TacticalTag::Enfeeble) => "弱化",
        (Locale::ZhCn, TacticalTag::Replace) => "替换",
        (Locale::ZhCn, TacticalTag::Spawn) => "衍生",
        (Locale::ZhCn, TacticalTag::RankExpand) => "扩格",
        (Locale::ZhCn, TacticalTag::Pass) => "过牌",
        (Locale::ZhTw, TacticalTag::WinLock) => "勝勢",
        (Locale::ZhTw, TacticalTag::LaneFlip) => "翻線",
        (Locale::ZhTw, TacticalTag::Destroy) => "摧毀",
        (Locale::ZhTw, TacticalTag::Enhancement) => "強化",
        (Locale::ZhTw, TacticalTag::Enfeeble) => "弱化",
        (Locale::ZhTw, TacticalTag::Replace) => "替換",
        (Locale::ZhTw, TacticalTag::Spawn) => "衍生",
        (Locale::ZhTw, TacticalTag::RankExpand) => "擴格",
        (Locale::ZhTw, TacticalTag::Pass) => "過牌",
        (Locale::En, TacticalTag::WinLock) => "WIN",
        (Locale::En, TacticalTag::LaneFlip) => "FLIP",
        (Locale::En, TacticalTag::Destroy) => "KO",
        (Locale::En, TacticalTag::Enhancement) => "BUFF",
        (Locale::En, TacticalTag::Enfeeble) => "DEBUFF",
        (Locale::En, TacticalTag::Replace) => "REP",
        (Locale::En, TacticalTag::Spawn) => "SPWN",
        (Locale::En, TacticalTag::RankExpand) => "PAWN",
        (Locale::En, TacticalTag::Pass) => "PASS",
        (Locale::Ja, TacticalTag::WinLock) => "勝利",
        (Locale::Ja, TacticalTag::LaneFlip) => "逆転",
        (Locale::Ja, TacticalTag::Destroy) => "消滅",
        (Locale::Ja, TacticalTag::Enhancement) => "強化",
        (Locale::Ja, TacticalTag::Enfeeble) => "弱体",
        (Locale::Ja, TacticalTag::Replace) => "上書",
        (Locale::Ja, TacticalTag::Spawn) => "生成",
        (Locale::Ja, TacticalTag::RankExpand) => "拡張",
        (Locale::Ja, TacticalTag::Pass) => "パス",
    }
}

fn format_candidate_move(app: &App, cand: &CandidateMoveEval) -> String {
    match cand.action {
        BotAction::Pass => "PASS".into(),
        BotAction::Play(mv) => {
            let name = cand
                .card_id
                .map(|id| app.card_name(id))
                .unwrap_or_else(|| format!("[{}]", mv.hand_index + 1));
            format!("{name} (R{},C{})", mv.row + 1, mv.col + 1)
        }
    }
}

pub fn render_multipv_panel(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    analysis: Option<&TopMovesAnalysis>,
    hotkey_hint: &str,
) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    let th = app.theme.palette();
    let mode_txt = analysis
        .map(|a| search_mode_label(a.search_mode, app.locale))
        .unwrap_or_else(|| search_mode_label(app.multipv_search_mode, app.locale));
    let title = format!(
        " {} Top-5 [{} · {}] ",
        tr4(app.locale, "AI分析", "AI分析", "AI Multi-PV", "AI解析"),
        mode_txt,
        hotkey_hint,
    );
    let block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(th.accent_alt))
        .title(truncate_ellipsis(&title, area.width as usize));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height == 0 || inner.width == 0 {
        return;
    }

    let Some(report) = analysis else {
        let msg = tr4(
            app.locale,
            "当前阶段无可用公共信息候选（仅在 P1 行动或历史回合评估）",
            "目前階段無可用公開資訊候選（僅在 P1 行動或歷史回合評估）",
            "No public-view candidates right now (active turn or replay step only)",
            "現在評価可能な公開候補はありません（手番中またはリプレイ手で表示）",
        );
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                truncate_ellipsis(msg, inner.width as usize),
                Style::default().fg(th.text_dim),
            ))),
            inner,
        );
        return;
    };

    if report.candidates.is_empty() {
        let msg = tr4(
            app.locale,
            "无可评估的合法行动。",
            "無可評估的合法行動。",
            "No legal actions available to evaluate.",
            "評価可能な合法手がありません。",
        );
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                truncate_ellipsis(msg, inner.width as usize),
                Style::default().fg(th.text_dim),
            ))),
            inner,
        );
        return;
    }

    let mut lines: Vec<Line> = Vec::new();
    let max_rows = inner.height as usize;

    // Optional compact header line when enough vertical space exists
    let show_meta = max_rows >= 6;
    if show_meta {
        let meta = match app.locale {
            Locale::ZhCn => format!(
                "BotView 公平视角 · {}节点/{}候选",
                report.stats.nodes, report.total_evaluated
            ),
            Locale::ZhTw => format!(
                "BotView 公平視角 · {}節點/{}候選",
                report.stats.nodes, report.total_evaluated
            ),
            Locale::En => format!(
                "Fair BotView · {} nodes / {} moves",
                report.stats.nodes, report.total_evaluated
            ),
            Locale::Ja => format!(
                "公正BotView · {}ノード/{}候補",
                report.stats.nodes, report.total_evaluated
            ),
        };
        lines.push(Line::from(Span::styled(
            truncate_ellipsis(&meta, inner.width as usize),
            Style::default().fg(th.text_dim),
        )));
    }

    let cand_budget = max_rows.saturating_sub(lines.len());
    for (idx, cand) in report
        .candidates
        .iter()
        .take(5.min(cand_budget))
        .enumerate()
    {
        let rank_style = if idx == 0 {
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(th.text_muted)
        };
        let score_str = format!("{:+.1}", cand.score);
        let score_color = if cand.score > 0.5 {
            th.positive
        } else if cand.score < -0.5 {
            th.negative
        } else {
            th.text
        };

        let tags_str = if inner.width >= 34 && !cand.tags.is_empty() {
            let joined: Vec<&str> = cand
                .tags
                .iter()
                .take(2)
                .map(|&t| tactical_tag_short(t, app.locale))
                .collect();
            format!(" [{}]", joined.join("/"))
        } else {
            String::new()
        };

        let delta_str = if inner.width >= 28 {
            format!(" ({:+}/{:+})", cand.own_score_delta, cand.opp_score_delta)
        } else {
            String::new()
        };

        let reserved = 4 + score_str.len() + delta_str.len() + tags_str.len();
        let name_budget = (inner.width as usize).saturating_sub(reserved).max(6);
        let move_txt = truncate_ellipsis(&format_candidate_move(app, cand), name_budget);

        lines.push(Line::from(vec![
            Span::styled(format!("#{} ", idx + 1), rank_style),
            Span::styled(
                format!("{score_str} "),
                Style::default()
                    .fg(score_color)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                move_txt,
                Style::default().fg(if idx == 0 { th.text } else { th.text_muted }),
            ),
            Span::styled(delta_str, Style::default().fg(th.text_dim)),
            Span::styled(tags_str, Style::default().fg(th.accent_alt)),
        ]));
    }

    frame.render_widget(Paragraph::new(lines), inner);
}
