// SPDX-License-Identifier: GPL-3.0-only
//! Shinra-8 Cruise Tournament screen (5 Main Elimination Rounds + Round 6 Red XIII Exhibition),
//! powered by the shared FF7 Rebirth `widgets/rb_dossier.rs` royal crimson-gold scaffold:
//! - Unified royal header with live tournament status & championship career counts
//! - Left 5+1 Elimination Bracket with full-row inverted crimson-gold highlight & round scores
//! - Right 3-section RB dossier: current round opponent signature portrait + 4-locale Banter,
//!   round rules & 15-card roster, Championship / Exhibition reward card mini pixel preview
//! - Bottom active deck strip + focusable 3-button `ButtonBar`.

use crate::app::{App, difficulty_label, from_challenger_difficulty};
use crate::ui::render_status_bar;
use crate::widgets::{
    button_bar::ButtonSpec,
    rb_dossier::{
        DossierDeckBarSpec, DossierHeaderSpec, DossierIdentitySpec, DossierListRow,
        DossierRewardSpec, DossierRowStatus, difficulty_stars, render_compact_card_roster,
        render_dossier_header, render_dossier_list, render_dossier_panel,
    },
    tr4,
};
use qbt_core::{
    BanterCatalog, BracketNodeStatus, Locale, Rarity, TournamentCatalog, TournamentSnapshot,
    TournamentStatus,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};

pub fn render_tournament(frame: &mut Frame, app: &mut App, area: Rect) {
    let compact = area.height < 28 || area.width < 100;
    let top_h: u16 = if compact { 1 } else { 3 };

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(top_h),
            Constraint::Min(14),
            Constraint::Length(1),
        ])
        .split(area);

    app.hit_map.tournament_rows.clear();
    app.hit_map.tournament_btn_primary = None;
    app.hit_map.tournament_btn_secondary = None;
    app.hit_map.tournament_btn_deck = None;

    let snap = app.tournament_session.as_ref().map(|s| s.snapshot());
    render_tournament_header(frame, app, root[0], snap.as_ref(), compact);

    let left_w: u16 = if area.width >= 134 {
        46
    } else if area.width >= 106 {
        38
    } else {
        31
    };
    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(left_w), Constraint::Min(44)])
        .split(root[1]);

    render_bracket_pane(frame, app, body[0], snap.as_ref());
    render_round_dossier(frame, app, body[1], snap.as_ref(), compact);
    render_status_bar(frame, app, root[2]);
}

fn render_tournament_header(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    snap: Option<&TournamentSnapshot>,
    compact: bool,
) {
    let th = app.theme.palette();
    let cat = TournamentCatalog::embedded();
    let rec = &app.career_progress.tournament;

    let (status_txt, status_col) = match snap {
        None => (
            tr4(app.locale, "[未开赛]", "[未開賽]", "[READY]", "[開催前]").to_string(),
            th.text_muted,
        ),
        Some(s) => match s.status {
            TournamentStatus::InProgress => (
                match app.locale {
                    Locale::ZhCn => format!(
                        "[进行中 R{}/{} · 剩{}次重赛]",
                        s.current_round, s.main_rounds, s.retries_remaining
                    ),
                    Locale::ZhTw => format!(
                        "[進行中 R{}/{} · 剩{}次重賽]",
                        s.current_round, s.main_rounds, s.retries_remaining
                    ),
                    Locale::En => format!(
                        "[LIVE R{}/{} · {} Retry]",
                        s.current_round, s.main_rounds, s.retries_remaining
                    ),
                    Locale::Ja => format!(
                        "[開催中 R{}/{} · 残リトライ{}]",
                        s.current_round, s.main_rounds, s.retries_remaining
                    ),
                },
                th.border_focus,
            ),
            TournamentStatus::Champion => (
                tr4(
                    app.locale,
                    "[★ 锦标赛冠军!]",
                    "[★ 錦標賽冠軍!]",
                    "[★ CHAMPION!]",
                    "[★ 優勝!]",
                )
                .to_string(),
                th.positive,
            ),
            TournamentStatus::ExhibitionCleared => (
                tr4(
                    app.locale,
                    "[★ 全制霸 (含红十三)]",
                    "[★ 全制霸 (含紅十三)]",
                    "[★ ALL CLEARED]",
                    "[★ 完全制覇]",
                )
                .to_string(),
                th.p1,
            ),
            TournamentStatus::Eliminated => (
                tr4(
                    app.locale,
                    "[✕ 已淘汰]",
                    "[✕ 已淘汰]",
                    "[✕ ELIMINATED]",
                    "[✕ 敗退]",
                )
                .to_string(),
                th.negative,
            ),
        },
    };

    let career_stat = match app.locale {
        Locale::ZhCn => format!(
            "夺冠 {} 次 · 最佳 {} 胜{}",
            rec.championships,
            rec.best_run_wins,
            if rec.exhibition_cleared {
                " · ★EX"
            } else {
                ""
            }
        ),
        Locale::ZhTw => format!(
            "奪冠 {} 次 · 最佳 {} 勝{}",
            rec.championships,
            rec.best_run_wins,
            if rec.exhibition_cleared {
                " · ★EX"
            } else {
                ""
            }
        ),
        Locale::En => format!(
            "Titles {} · Best {}W{}",
            rec.championships,
            rec.best_run_wins,
            if rec.exhibition_cleared {
                " · ★EX"
            } else {
                ""
            }
        ),
        Locale::Ja => format!(
            "優勝 {} 回 · 最高 {} 勝{}",
            rec.championships,
            rec.best_run_wins,
            if rec.exhibition_cleared {
                " · ★EX"
            } else {
                ""
            }
        ),
    };

    let spec = DossierHeaderSpec {
        title: cat.name(app.locale),
        frame_title: tr4(
            app.locale,
            " QUEEN'S BLOOD · 第八神罗号锦标赛 (5+1) · [↑/↓]选轮 [Enter]出战 [D]牌组 [Esc]返回 ",
            " QUEEN'S BLOOD · 第八神羅號錦標賽 (5+1) · [↑/↓]選輪 [Enter]出戰 [D]牌組 [Esc]返回 ",
            " QUEEN'S BLOOD · Shinra-8 Tournament (5+1) · [Up/Dn]Round [Enter]Play [D]Deck [Esc]Back ",
            " QUEEN'S BLOOD · 第八神羅丸大会 (5+1) · [↑/↓]回戦 [Enter]開始 [D]デッキ [Esc]戻る ",
        ),
        progress_badge: status_txt,
        progress_complete: matches!(
            snap.map(|s| s.status),
            Some(TournamentStatus::Champion | TournamentStatus::ExhibitionCleared)
        ),
        extra_spans: vec![
            Span::styled(" │ ", Style::default().fg(th.border_subtle).bg(th.panel_bg)),
            Span::styled(
                career_stat,
                Style::default()
                    .fg(status_col)
                    .bg(th.panel_bg)
                    .add_modifier(Modifier::BOLD),
            ),
        ],
        show_career_pill: true,
    };

    render_dossier_header(frame, app, area, &spec, &[], compact);
}

fn render_bracket_pane(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    snap: Option<&TournamentSnapshot>,
) {
    let th = app.theme.palette();
    let cat = TournamentCatalog::embedded();
    let rounds = cat.rounds();

    let rows: Vec<DossierListRow> = rounds
        .iter()
        .enumerate()
        .map(|(idx, round)| {
            let bracket_node = snap.and_then(|s| s.bracket.get(idx));
            let node_status = bracket_node
                .map(|b| b.status)
                .unwrap_or(if round.is_exhibition {
                    BracketNodeStatus::Locked
                } else {
                    BracketNodeStatus::Pending
                });
            let (status, badge_col) = match node_status {
                BracketNodeStatus::Won => (DossierRowStatus::Cleared, th.positive),
                BracketNodeStatus::Active => (DossierRowStatus::Active, th.border_focus),
                BracketNodeStatus::Lost => (DossierRowStatus::Boss, th.negative),
                BracketNodeStatus::Locked => (DossierRowStatus::Locked, th.text_muted),
                BracketNodeStatus::Pending => (DossierRowStatus::Available, th.accent_alt),
            };
            let connector = if round.is_exhibition {
                "EX"
            } else {
                match idx {
                    0 => "R1",
                    1 => "R2",
                    2 => "R3",
                    3 => "SF",
                    _ => "FN",
                }
            };
            let right_badge = match bracket_node.and_then(|b| b.player_score.zip(b.opponent_score))
            {
                Some((p1, p2)) => format!("[{connector}] {p1}:{p2}"),
                None => format!("[{connector}]"),
            };
            let section_divider = if round.is_exhibition {
                Some(
                    tr4(
                        app.locale,
                        " ── 冠军解锁 · 特别表演赛 ──",
                        " ── 冠軍解鎖 · 特別表演賽 ──",
                        " -- Champion Bonus Exhibition --",
                        " ── 優勝解放 · エキシビション ──",
                    )
                    .to_string(),
                )
            } else {
                None
            };
            DossierListRow {
                title: round.opponent_name(app.locale).to_string(),
                subtitle: format!(
                    "{} · {} ({})",
                    round.stage_name(app.locale),
                    round.opponent_strategy,
                    difficulty_label(from_challenger_difficulty(round.difficulty), app.locale)
                ),
                right_badge,
                status,
                right_badge_color: Some(badge_col),
                section_divider,
            }
        })
        .collect();

    let foot = tr4(
        app.locale,
        "每轮享 1 次重赛机会 · 自动断点存档",
        "每輪享 1 次重賽機會 · 自動斷點存檔",
        "1 Retry/Round · Auto-Checkpoint",
        "各回戦リトライ1回・自動中断保存",
    );
    let hits = render_dossier_list(
        frame,
        area,
        tr4(
            app.locale,
            "5+1 晋级对阵树",
            "5+1 晉級對陣樹",
            "5+1 Bracket",
            "5+1 トーナメント",
        ),
        &rows,
        app.tournament_cursor,
        !app.tournament_focus_bar,
        2,
        &th,
        Some(foot),
    );
    app.hit_map.tournament_rows = hits;
}

fn render_round_dossier(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    snap: Option<&TournamentSnapshot>,
    compact: bool,
) {
    let th = app.theme.palette();
    let cat = TournamentCatalog::embedded();
    let rounds = cat.rounds();
    let round_idx = app.tournament_cursor.min(rounds.len().saturating_sub(1));
    let Some(round) = rounds.get(round_idx) else {
        return;
    };

    let diff = from_challenger_difficulty(round.difficulty);
    let banter = BanterCatalog::embedded()
        .intro(&round.opponent_id, app.locale)
        .map(str::to_string);
    let sig_id = round
        .opponent_deck
        .iter()
        .copied()
        .rev()
        .find(|&id| {
            app.card_def(id)
                .is_some_and(|c| c.rarity == Rarity::Legendary)
        })
        .or_else(|| round.opponent_deck.last().copied());

    let bracket_node = snap.and_then(|s| s.bracket.get(round_idx));
    let (status_badge, status_color) = match bracket_node.map(|b| b.status) {
        Some(BracketNodeStatus::Won) => (
            tr4(app.locale, "[★ 已胜]", "[★ 已勝]", "[★ WON]", "[★ 勝利]").to_string(),
            th.positive,
        ),
        Some(BracketNodeStatus::Active) => (
            tr4(
                app.locale,
                "[▶ 当前对局]",
                "[▶ 當前對局]",
                "[▶ ACTIVE]",
                "[▶ 現在対戦]",
            )
            .to_string(),
            th.border_focus,
        ),
        Some(BracketNodeStatus::Lost) => (
            tr4(app.locale, "[✕ 落败]", "[✕ 落敗]", "[✕ LOST]", "[✕ 敗北]").to_string(),
            th.negative,
        ),
        _ if round.is_exhibition => (
            tr4(
                app.locale,
                "[★ 特别表演赛]",
                "[★ 特別表演賽]",
                "[★ EXHIBITION]",
                "[★ 特別戦]",
            )
            .to_string(),
            th.replace_badge,
        ),
        _ => (format!("[{}]", round.stage_name(app.locale)), th.accent_alt),
    };

    let alert_line = if round.is_exhibition {
        Some((
            tr4(
                app.locale,
                "★ 赢得第 5 轮决赛（雷吉娜）夺冠后解锁本场特别表演赛！",
                "★ 贏得第 5 輪決賽（雷吉娜）奪冠後解鎖本場特別表演賽！",
                "★ Unlocked after defeating Regina in Round 5 Final!",
                "★ 第5回戦（レジーナ）優勝後に解放される特別エキシビション！",
            )
            .to_string(),
            th.replace_badge,
        ))
    } else if let Some(s) = snap
        && s.current_round == round_idx + 1
        && s.status == TournamentStatus::InProgress
    {
        Some((
            match app.locale {
                Locale::ZhCn => format!(
                    "本轮剩余重赛次数：{} 次 · 胜者晋级下一轮",
                    s.retries_remaining
                ),
                Locale::ZhTw => format!(
                    "本輪剩餘重賽次數：{} 次 · 勝者晉級下一輪",
                    s.retries_remaining
                ),
                Locale::En => format!(
                    "Retries left this round: {} · Win to advance",
                    s.retries_remaining
                ),
                Locale::Ja => format!("残りリトライ：{} 回・勝利で次戦進出", s.retries_remaining),
            },
            th.warning,
        ))
    } else {
        None
    };

    let identity = DossierIdentitySpec {
        portrait_card_id: sig_id,
        title: round.opponent_name(app.locale).to_string(),
        status_badge,
        status_color,
        meta_line: format!(
            "{} · {} ({})",
            round.stage_name(app.locale),
            round.opponent_strategy,
            difficulty_label(diff, app.locale)
        ),
        difficulty_stars: Some(difficulty_stars(diff, round.is_exhibition)),
        style_tag: None,
        banter_quote: banter,
        alert_line,
        is_boss: round.is_exhibition,
    };

    let reward_cards = cat.championship_reward_cards();
    let main_reward_id = reward_cards.first().copied().or(sig_id).unwrap_or(86);
    let rec = &app.career_progress.tournament;
    let won_reward = if round.is_exhibition {
        rec.exhibition_cleared
    } else {
        rec.championships > 0
    };
    let other_rewards: Vec<String> = reward_cards
        .iter()
        .skip(1)
        .take(2)
        .map(|&id| format!("#{id:03} {}", app.card_name(id)))
        .collect();
    let extra_note = if other_rewards.is_empty() {
        tr4(
            app.locale,
            "第八神罗号 5 轮淘汰赛夺冠限定奖励 · 夺冠解锁红十三特别表演赛",
            "第八神羅號 5 輪淘汰賽奪冠限定獎勵 · 奪冠解鎖紅十三特別表演賽",
            "Shinra-8 Championship Reward · Unlocks Red XIII Exhibition",
            "第八神羅丸トーナメント優勝報酬・レッドXIII特別戦解放",
        )
        .to_string()
    } else {
        format!(
            "{} {}",
            tr4(app.locale, "同获:", "同獲:", "Also:", "併獲:"),
            other_rewards.join(" · ")
        )
    };

    let reward = DossierRewardSpec::Card {
        section_title: tr4(
            app.locale,
            "锦标赛夺冠战利品",
            "錦標賽奪冠戰利品",
            "Championship Reward",
            "大会優勝報酬",
        )
        .to_string(),
        card_id: main_reward_id,
        extra_note,
        obtained: won_reward,
        status_label: if won_reward {
            tr4(
                app.locale,
                "[已获得 ✓]",
                "[已獲得 ✓]",
                "[OBTAINED ✓]",
                "[獲得済 ✓]",
            )
            .to_string()
        } else {
            tr4(
                app.locale,
                "[夺冠解锁 ★]",
                "[奪冠解鎖 ★]",
                "[CHAMPION UNLOCK ★]",
                "[優勝で解放 ★]",
            )
            .to_string()
        },
    };

    let (pri_lbl, pri_col, sec_lbl) = match snap {
        None => (
            tr4(
                app.locale,
                "[Enter] 开启锦标赛",
                "[Enter] 開啟錦標賽",
                "[Enter] Start Tourney",
                "[Enter] 大会開始",
            ),
            th.accent,
            tr4(app.locale, "[N] 新开", "[N] 新開", "[N] New", "[N] 新規"),
        ),
        Some(s) if s.can_advance => (
            tr4(
                app.locale,
                "[Enter] 晋级下一轮!",
                "[Enter] 晉級下一輪!",
                "[Enter] Next Round!",
                "[Enter] 次戦進出!",
            ),
            th.positive,
            tr4(
                app.locale,
                "[X] 重开",
                "[X] 重開",
                "[X] Reset",
                "[X] 初期化",
            ),
        ),
        Some(s) if s.can_start_exhibition => (
            tr4(
                app.locale,
                "[Enter] 挑战红十三EX!",
                "[Enter] 挑戰紅十三EX!",
                "[Enter] Red XIII EX!",
                "[Enter] レッドXIII戦!",
            ),
            th.replace_badge,
            tr4(app.locale, "[N] 新开", "[N] 新開", "[N] New", "[N] 新規"),
        ),
        Some(s) if s.can_retry => (
            tr4(
                app.locale,
                "[Enter] 重赛本轮",
                "[Enter] 重賽本輪",
                "[Enter] Retry Round",
                "[Enter] リトライ",
            ),
            th.warning,
            tr4(
                app.locale,
                "[X] 认输",
                "[X] 認輸",
                "[X] Concede",
                "[X] 棄権",
            ),
        ),
        Some(s) if !s.round_settled && s.status == TournamentStatus::InProgress => (
            tr4(
                app.locale,
                "[Enter] 继续本轮对局",
                "[Enter] 繼續本輪對局",
                "[Enter] Resume Match",
                "[Enter] 対局再開",
            ),
            th.p1,
            tr4(
                app.locale,
                "[X] 放弃",
                "[X] 放棄",
                "[X] Abandon",
                "[X] 放棄",
            ),
        ),
        Some(_) => (
            tr4(
                app.locale,
                "[Enter] 开启新届",
                "[Enter] 開啟新屆",
                "[Enter] New Run",
                "[Enter] 新規開催",
            ),
            th.accent,
            tr4(app.locale, "[X] 清空", "[X] 清空", "[X] Clear", "[X] 消去"),
        ),
    };

    let btns = [
        ButtonSpec::new(pri_lbl, pri_col),
        ButtonSpec::new(sec_lbl, th.text),
        ButtonSpec::new(
            tr4(app.locale, "[D] 牌组", "[D] 牌組", "[D] Deck", "[D] デッキ"),
            th.accent_alt,
        ),
    ];
    let deck_bar = DossierDeckBarSpec {
        show_deck: true,
        extra_right: String::new(),
    };

    let opp_deck = &round.opponent_deck;
    let rects = render_dossier_panel(
        frame,
        app,
        area,
        &format!(
            "{} · {}",
            round.stage_name(app.locale),
            round.opponent_name(app.locale)
        ),
        &identity,
        tr4(
            app.locale,
            "对手专属 15 张卡组",
            "對手專屬 15 張卡組",
            "Opponent 15-Card Deck",
            "相手15枚デッキ構成",
        ),
        |frame, mid_area, th| {
            let show_rule = mid_area.height >= 4;
            let roster_area = if show_rule {
                let split = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([Constraint::Length(1), Constraint::Min(2)])
                    .split(mid_area);
                let rule_line = Line::from(Span::styled(
                    tr4(
                        app.locale,
                        "赛制：标准 3×5 单败淘汰 · 绑定 15 张出战卡组 · 每轮 1 次重赛机会",
                        "賽制：標準 3×5 單敗淘汰 · 綁定 15 張出戰卡組 · 每輪 1 次重賽機會",
                        "Format: Standard 3x5 Elimination · Locked 15-Card Deck · 1 Retry/Round",
                        "形式：標準3×5ノックアウト・15枚デッキ固定・各回戦リトライ1回",
                    ),
                    Style::default().fg(th.text_muted).bg(th.panel_bg),
                ));
                frame.render_widget(
                    Paragraph::new(rule_line)
                        .style(Style::default().bg(th.panel_bg))
                        .wrap(Wrap { trim: true }),
                    split[0],
                );
                split[1]
            } else {
                mid_area
            };
            render_compact_card_roster(frame, app, roster_area, opp_deck, &[], th);
        },
        &reward,
        Some(&deck_bar),
        &btns,
        app.tournament_btn_cursor.min(2),
        app.tournament_focus_bar,
        compact,
    );

    app.hit_map.tournament_btn_primary = rects.first().copied();
    app.hit_map.tournament_btn_secondary = rects.get(1).copied();
    app.hit_map.tournament_btn_deck = rects.get(2).copied();
}
