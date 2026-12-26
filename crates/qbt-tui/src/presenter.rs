// SPDX-License-Identifier: GPL-3.0-only
//! Frame-driven match presentation timeline (`MatchPresenter`):
//! - Strictly read-only presentation pacing layered atop the authoritative `qbt-core` engine
//! - Driven deterministically by `tick(dt, speed)` (~30fps in `main.rs`, zero `thread::sleep` in tests)
//! - 5 core Rebirth presentation stages:
//!   1. `P1Commit` -> `P1Resolve` (placement & event-group highlights)
//!   2. `AutoPassNotice` (automatic no-legal-moves PASS detection & prominent banner)
//!   3. `OpponentThink` -> `OpponentScan` (red cursor stepping from `(0, 0)` cell-by-cell to target)
//!      -> `OpponentCommit` -> `OpponentResolve` (or `OpponentPassBanner`)
//!   4. `MatchEndBanner` -> `LaneScoring(L1 -> L2 -> L3)` -> `TotalTally` -> `ResultOverlay`
//!   5. `Normal` (1.0x) / `Fast` (0.45x) / `Instant` (0ms) speed presets + `SkipAnim` fast-forward.

use crate::input::AnimSpeed;
use crate::widgets::tr4;
use qbt_core::{EventType, Locale, Move, Player, ROWS, RuleEvent, ScoreBreakdown};
use ratatui::style::Color;
use std::time::Duration;

const OPENING_BANNER_MS: u64 = 280;
const COMMIT_MS: u64 = 180;
const RESOLVE_GROUP_MS: u64 = 180;
const MAX_RESOLVE_GROUPS: usize = 4;
const AUTO_PASS_MS: u64 = 550;
const OPPONENT_THINK_MS: u64 = 180;
const OPPONENT_SCAN_STEP_MS: u64 = 95;
const OPPONENT_SCAN_LOCK_MS: u64 = 200;
const OPPONENT_PASS_MS: u64 = 450;
const MATCH_END_BANNER_MS: u64 = 450;
const LANE_SCORE_MS: u64 = 380;
const TOTAL_TALLY_MS: u64 = 400;
const ERROR_FLASH_MS: u64 = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellHighlightKind {
    CommitP1,
    CommitP2,
    Claim,
    Enhance(i64),
    Enfeeble(i64),
    Destroy,
    Spawn,
    ErrorFlash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellHighlight {
    pub row: usize,
    pub col: usize,
    pub kind: CellHighlightKind,
}

/// Visual banner rendered cleanly over the center of the board (respecting Contract 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BannerSpec {
    pub title: String,
    pub subtitle: String,
    pub accent: Color,
}

/// Read-only view of lane-by-lane end-of-match scoring animation with ease-out rolling counters.
#[derive(Debug, Clone, PartialEq)]
pub struct LaneScoringView {
    pub active_lane: Option<usize>,
    pub revealed_lanes: usize,
    pub revealed_totals: [i64; 2],
    pub display_totals: [i64; 2],
    pub roll_progress: f64,
    pub breakdown: ScoreBreakdown,
}

/// Authoritative engine callbacks requested by `MatchPresenter` when a visual phase finishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresenterCommand {
    CheckNextTurn,
    CommitAutoPass(Player),
    ComputeOpponentDecision,
    CommitOpponentPlay(Move),
    CommitOpponentPass,
    RevealFinishedOverlay,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresentationPhase {
    Idle,
    OpeningBanner {
        first_player: Player,
        remaining_ms: u64,
    },
    P1Commit {
        row: usize,
        col: usize,
        remaining_ms: u64,
        event_groups: Vec<Vec<CellHighlight>>,
    },
    P1Resolve {
        groups: Vec<Vec<CellHighlight>>,
        idx: usize,
        remaining_ms: u64,
    },
    AutoPassNotice {
        player: Player,
        remaining_ms: u64,
    },
    OpponentThink {
        remaining_ms: u64,
    },
    OpponentScan {
        action: Move,
        path: Vec<(usize, usize)>,
        path_idx: usize,
        remaining_ms: u64,
        locked: bool,
    },
    OpponentPassBanner {
        remaining_ms: u64,
    },
    OpponentCommit {
        row: usize,
        col: usize,
        remaining_ms: u64,
        event_groups: Vec<Vec<CellHighlight>>,
    },
    OpponentResolve {
        groups: Vec<Vec<CellHighlight>>,
        idx: usize,
        remaining_ms: u64,
    },
    MatchEndBanner {
        breakdown: ScoreBreakdown,
        remaining_ms: u64,
    },
    LaneScoring {
        breakdown: ScoreBreakdown,
        lane: usize,
        prev_totals: [i64; 2],
        revealed_totals: [i64; 2],
        remaining_ms: u64,
        total_ms: u64,
    },
    TotalTally {
        breakdown: ScoreBreakdown,
        remaining_ms: u64,
        total_ms: u64,
    },
}

#[derive(Debug, Clone)]
pub struct MatchPresenter {
    pub phase: PresentationPhase,
    error_flash: Option<(usize, usize, u64)>,
}

impl Default for MatchPresenter {
    fn default() -> Self {
        Self::new()
    }
}

impl MatchPresenter {
    pub fn new() -> Self {
        Self {
            phase: PresentationPhase::Idle,
            error_flash: None,
        }
    }

    pub fn reset(&mut self) {
        self.phase = PresentationPhase::Idle;
        self.error_flash = None;
    }

    /// Whether the presentation timeline is currently animating a non-interactive beat.
    pub fn is_blocking(&self) -> bool {
        !matches!(self.phase, PresentationPhase::Idle)
    }

    pub fn flash_error(&mut self, row: usize, col: usize, speed: AnimSpeed) {
        let ms = speed.scale_ms(ERROR_FLASH_MS);
        if ms > 0 {
            self.error_flash = Some((row, col, ms));
        }
    }

    pub fn start_opening_banner(&mut self, first_player: Player, speed: AnimSpeed) {
        self.phase = PresentationPhase::OpeningBanner {
            first_player,
            remaining_ms: speed.scale_ms(OPENING_BANNER_MS),
        };
    }

    pub fn start_p1_commit(
        &mut self,
        row: usize,
        col: usize,
        event_groups: Vec<Vec<CellHighlight>>,
        speed: AnimSpeed,
    ) {
        self.phase = PresentationPhase::P1Commit {
            row,
            col,
            remaining_ms: speed.scale_ms(COMMIT_MS),
            event_groups,
        };
    }

    pub fn start_auto_pass(&mut self, player: Player, speed: AnimSpeed) {
        self.phase = PresentationPhase::AutoPassNotice {
            player,
            remaining_ms: speed.scale_ms(AUTO_PASS_MS),
        };
    }

    pub fn start_opponent_think(&mut self, speed: AnimSpeed) {
        self.phase = PresentationPhase::OpponentThink {
            remaining_ms: speed.scale_ms(OPPONENT_THINK_MS),
        };
    }

    /// Build the Rebirth-signature path starting from top-left `(0, 0)` (R1, C1)
    /// stepping cell-by-cell to `(action.row, action.col)`.
    pub fn start_opponent_scan(&mut self, action: Move, speed: AnimSpeed) {
        let path = build_scan_path(action.row, action.col);
        let single_tile = path.len() <= 1;
        let ms = if single_tile {
            speed.scale_ms(OPPONENT_SCAN_LOCK_MS)
        } else {
            speed.scale_ms(OPPONENT_SCAN_STEP_MS)
        };
        self.phase = PresentationPhase::OpponentScan {
            action,
            path,
            path_idx: 0,
            remaining_ms: ms,
            locked: single_tile,
        };
    }

    pub fn start_opponent_pass(&mut self, speed: AnimSpeed) {
        self.phase = PresentationPhase::OpponentPassBanner {
            remaining_ms: speed.scale_ms(OPPONENT_PASS_MS),
        };
    }

    pub fn start_opponent_commit(
        &mut self,
        row: usize,
        col: usize,
        event_groups: Vec<Vec<CellHighlight>>,
        speed: AnimSpeed,
    ) {
        self.phase = PresentationPhase::OpponentCommit {
            row,
            col,
            remaining_ms: speed.scale_ms(COMMIT_MS),
            event_groups,
        };
    }

    pub fn start_match_end(&mut self, breakdown: ScoreBreakdown, speed: AnimSpeed) {
        self.phase = PresentationPhase::MatchEndBanner {
            breakdown,
            remaining_ms: speed.scale_ms(MATCH_END_BANNER_MS),
        };
    }

    /// Fast-forward the current animation beat (invoked by `SkipAnim` / `Confirm` / `Space`).
    pub fn skip_current(&mut self, speed: AnimSpeed) -> Option<PresenterCommand> {
        match &mut self.phase {
            PresentationPhase::Idle => None,
            PresentationPhase::OpponentScan {
                path,
                path_idx,
                locked,
                remaining_ms,
                ..
            } => {
                // Jump directly to target lock & commit
                *path_idx = path.len().saturating_sub(1);
                *locked = true;
                *remaining_ms = 0;
                self.tick(Duration::ZERO, speed)
            }
            PresentationPhase::P1Commit {
                remaining_ms,
                event_groups,
                ..
            }
            | PresentationPhase::OpponentCommit {
                remaining_ms,
                event_groups,
                ..
            } => {
                event_groups.clear();
                *remaining_ms = 0;
                self.tick(Duration::ZERO, speed)
            }
            PresentationPhase::P1Resolve {
                groups,
                idx,
                remaining_ms,
            }
            | PresentationPhase::OpponentResolve {
                groups,
                idx,
                remaining_ms,
            } => {
                *idx = groups.len();
                *remaining_ms = 0;
                self.tick(Duration::ZERO, speed)
            }
            PresentationPhase::MatchEndBanner {
                breakdown,
                remaining_ms,
            } => {
                let b = breakdown.clone();
                *remaining_ms = 0;
                self.phase = PresentationPhase::TotalTally {
                    breakdown: b,
                    remaining_ms: 0,
                    total_ms: 0,
                };
                self.tick(Duration::ZERO, speed)
            }
            PresentationPhase::LaneScoring {
                breakdown,
                lane,
                remaining_ms,
                ..
            } => {
                let b = breakdown.clone();
                *lane = ROWS;
                *remaining_ms = 0;
                self.phase = PresentationPhase::TotalTally {
                    breakdown: b,
                    remaining_ms: 0,
                    total_ms: 0,
                };
                self.tick(Duration::ZERO, speed)
            }
            _ => self.tick(Duration::from_secs(10), speed),
        }
    }

    /// Advance animation clocks by `dt`. Returns at most one `PresenterCommand` when a
    /// beat finishes and requires an engine state transition.
    pub fn tick(&mut self, dt: Duration, speed: AnimSpeed) -> Option<PresenterCommand> {
        let dt_ms = dt.as_millis() as u64;

        if let Some((r, c, rem)) = self.error_flash {
            if dt_ms >= rem {
                self.error_flash = None;
            } else {
                self.error_flash = Some((r, c, rem - dt_ms));
            }
        }

        match &mut self.phase {
            PresentationPhase::Idle => None,
            PresentationPhase::OpeningBanner { remaining_ms, .. } => {
                if consume(remaining_ms, dt_ms) {
                    self.phase = PresentationPhase::Idle;
                    Some(PresenterCommand::CheckNextTurn)
                } else {
                    None
                }
            }
            PresentationPhase::P1Commit {
                remaining_ms,
                event_groups,
                ..
            } => {
                if consume(remaining_ms, dt_ms) {
                    let groups = std::mem::take(event_groups);
                    if groups.is_empty() {
                        self.phase = PresentationPhase::Idle;
                        Some(PresenterCommand::CheckNextTurn)
                    } else {
                        self.phase = PresentationPhase::P1Resolve {
                            groups,
                            idx: 0,
                            remaining_ms: speed.scale_ms(RESOLVE_GROUP_MS),
                        };
                        None
                    }
                } else {
                    None
                }
            }
            PresentationPhase::P1Resolve {
                groups,
                idx,
                remaining_ms,
            } => {
                if consume(remaining_ms, dt_ms) {
                    *idx += 1;
                    if *idx >= groups.len() {
                        self.phase = PresentationPhase::Idle;
                        Some(PresenterCommand::CheckNextTurn)
                    } else {
                        *remaining_ms = speed.scale_ms(RESOLVE_GROUP_MS);
                        None
                    }
                } else {
                    None
                }
            }
            PresentationPhase::AutoPassNotice {
                player,
                remaining_ms,
            } => {
                let p = *player;
                if consume(remaining_ms, dt_ms) {
                    self.phase = PresentationPhase::Idle;
                    Some(PresenterCommand::CommitAutoPass(p))
                } else {
                    None
                }
            }
            PresentationPhase::OpponentThink { remaining_ms } => {
                if consume(remaining_ms, dt_ms) {
                    self.phase = PresentationPhase::Idle;
                    Some(PresenterCommand::ComputeOpponentDecision)
                } else {
                    None
                }
            }
            PresentationPhase::OpponentScan {
                action,
                path,
                path_idx,
                remaining_ms,
                locked,
            } => {
                let act = *action;
                if consume(remaining_ms, dt_ms) {
                    if *locked {
                        self.phase = PresentationPhase::Idle;
                        Some(PresenterCommand::CommitOpponentPlay(act))
                    } else if *path_idx + 1 < path.len() {
                        *path_idx += 1;
                        if *path_idx + 1 == path.len() {
                            *locked = true;
                            *remaining_ms = speed.scale_ms(OPPONENT_SCAN_LOCK_MS);
                        } else {
                            *remaining_ms = speed.scale_ms(OPPONENT_SCAN_STEP_MS);
                        }
                        None
                    } else {
                        *locked = true;
                        *remaining_ms = speed.scale_ms(OPPONENT_SCAN_LOCK_MS);
                        None
                    }
                } else {
                    None
                }
            }
            PresentationPhase::OpponentPassBanner { remaining_ms } => {
                if consume(remaining_ms, dt_ms) {
                    self.phase = PresentationPhase::Idle;
                    Some(PresenterCommand::CommitOpponentPass)
                } else {
                    None
                }
            }
            PresentationPhase::OpponentCommit {
                remaining_ms,
                event_groups,
                ..
            } => {
                if consume(remaining_ms, dt_ms) {
                    let groups = std::mem::take(event_groups);
                    if groups.is_empty() {
                        self.phase = PresentationPhase::Idle;
                        Some(PresenterCommand::CheckNextTurn)
                    } else {
                        self.phase = PresentationPhase::OpponentResolve {
                            groups,
                            idx: 0,
                            remaining_ms: speed.scale_ms(RESOLVE_GROUP_MS),
                        };
                        None
                    }
                } else {
                    None
                }
            }
            PresentationPhase::OpponentResolve {
                groups,
                idx,
                remaining_ms,
            } => {
                if consume(remaining_ms, dt_ms) {
                    *idx += 1;
                    if *idx >= groups.len() {
                        self.phase = PresentationPhase::Idle;
                        Some(PresenterCommand::CheckNextTurn)
                    } else {
                        *remaining_ms = speed.scale_ms(RESOLVE_GROUP_MS);
                        None
                    }
                } else {
                    None
                }
            }
            PresentationPhase::MatchEndBanner {
                breakdown,
                remaining_ms,
            } => {
                if consume(remaining_ms, dt_ms) {
                    let b = breakdown.clone();
                    let lane0 = lane_awarded_points(&b, 0);
                    let dur = speed.scale_ms(LANE_SCORE_MS);
                    self.phase = PresentationPhase::LaneScoring {
                        breakdown: b,
                        lane: 0,
                        prev_totals: [0, 0],
                        revealed_totals: lane0,
                        remaining_ms: dur,
                        total_ms: dur,
                    };
                }
                None
            }
            PresentationPhase::LaneScoring {
                breakdown,
                lane,
                prev_totals,
                revealed_totals,
                remaining_ms,
                total_ms,
            } => {
                if consume(remaining_ms, dt_ms) {
                    if *lane + 1 < ROWS {
                        *lane += 1;
                        *prev_totals = *revealed_totals;
                        let add = lane_awarded_points(breakdown, *lane);
                        revealed_totals[0] += add[0];
                        revealed_totals[1] += add[1];
                        let dur = speed.scale_ms(LANE_SCORE_MS);
                        *remaining_ms = dur;
                        *total_ms = dur;
                    } else {
                        let b = breakdown.clone();
                        let dur = speed.scale_ms(TOTAL_TALLY_MS);
                        self.phase = PresentationPhase::TotalTally {
                            breakdown: b,
                            remaining_ms: dur,
                            total_ms: dur,
                        };
                    }
                }
                None
            }
            PresentationPhase::TotalTally { remaining_ms, .. } => {
                if consume(remaining_ms, dt_ms) {
                    self.phase = PresentationPhase::Idle;
                    Some(PresenterCommand::RevealFinishedOverlay)
                } else {
                    None
                }
            }
        }
    }

    /// Current opponent red scan cursor `(row, col, locked)` during `OpponentScan`.
    pub fn opponent_scan_cursor(&self) -> Option<(usize, usize, bool)> {
        if let PresentationPhase::OpponentScan {
            path,
            path_idx,
            locked,
            ..
        } = &self.phase
        {
            path.get(*path_idx).map(|&(r, c)| (r, c, *locked))
        } else {
            None
        }
    }

    /// Active highlight effect on tile `(row, col)`, if any.
    pub fn cell_highlight(&self, row: usize, col: usize) -> Option<CellHighlightKind> {
        if let Some((er, ec, _)) = self.error_flash
            && er == row
            && ec == col
        {
            return Some(CellHighlightKind::ErrorFlash);
        }
        match &self.phase {
            PresentationPhase::P1Commit { row: r, col: c, .. } if *r == row && *c == col => {
                Some(CellHighlightKind::CommitP1)
            }
            PresentationPhase::OpponentCommit { row: r, col: c, .. } if *r == row && *c == col => {
                Some(CellHighlightKind::CommitP2)
            }
            PresentationPhase::P1Resolve { groups, idx, .. }
            | PresentationPhase::OpponentResolve { groups, idx, .. } => groups
                .get(*idx)
                .and_then(|g| g.iter().find(|h| h.row == row && h.col == col))
                .map(|h| h.kind),
            _ => None,
        }
    }

    /// Active lane-by-lane end-of-match scoring view during `LaneScoring` or `TotalTally`.
    pub fn lane_scoring_view(&self) -> Option<LaneScoringView> {
        match &self.phase {
            PresentationPhase::LaneScoring {
                breakdown,
                lane,
                prev_totals,
                revealed_totals,
                remaining_ms,
                total_ms,
            } => {
                let progress = if *total_ms == 0 {
                    1.0
                } else {
                    1.0 - (*remaining_ms as f64 / *total_ms as f64).clamp(0.0, 1.0)
                };
                let display_totals = [
                    crate::widgets::fx::ease_out_i64(prev_totals[0], revealed_totals[0], progress),
                    crate::widgets::fx::ease_out_i64(prev_totals[1], revealed_totals[1], progress),
                ];
                Some(LaneScoringView {
                    active_lane: Some(*lane),
                    revealed_lanes: *lane + 1,
                    revealed_totals: *revealed_totals,
                    display_totals,
                    roll_progress: progress,
                    breakdown: breakdown.clone(),
                })
            }
            PresentationPhase::TotalTally {
                breakdown,
                remaining_ms,
                total_ms,
            } => {
                let progress = if *total_ms == 0 {
                    1.0
                } else {
                    1.0 - (*remaining_ms as f64 / *total_ms as f64).clamp(0.0, 1.0)
                };
                Some(LaneScoringView {
                    active_lane: None,
                    revealed_lanes: ROWS,
                    revealed_totals: breakdown.scores,
                    display_totals: breakdown.scores,
                    roll_progress: progress,
                    breakdown: breakdown.clone(),
                })
            }
            _ => None,
        }
    }

    /// Optional prominent board banner for major presentation beats.
    pub fn banner(&self, locale: Locale, opponent_name: &str) -> Option<BannerSpec> {
        match &self.phase {
            PresentationPhase::OpeningBanner { first_player, .. } => {
                let (title, color) = if *first_player == Player::P1 {
                    (
                        tr4(
                            locale,
                            "★ 先手：P1 你先行动",
                            "★ 先手：P1 你先行動",
                            "★ FIRST TURN: P1 YOU",
                            "★ 先攻：あなた (P1)",
                        ),
                        Color::LightCyan,
                    )
                } else {
                    (
                        tr4(
                            locale,
                            "★ 先手：对手先行动",
                            "★ 先手：對手先行動",
                            "★ FIRST TURN: OPPONENT",
                            "★ 先攻：対戦相手",
                        ),
                        Color::LightRed,
                    )
                };
                Some(BannerSpec {
                    title: title.into(),
                    subtitle: tr4(
                        locale,
                        "按 [Space/Enter] 可快进演出",
                        "按 [Space/Enter] 可快轉演出",
                        "Press [Space/Enter] to skip",
                        "[Space/Enter] で演出スキップ",
                    )
                    .into(),
                    accent: color,
                })
            }
            PresentationPhase::AutoPassNotice { player, .. } => {
                let side = if *player == Player::P1 {
                    tr4(locale, "P1 你", "P1 你", "P1 YOU", "あなた (P1)")
                } else {
                    opponent_name
                };
                Some(BannerSpec {
                    title: tr4(
                        locale,
                        "无可用落点 · 自动 PASS",
                        "無可用落點 · 自動 PASS",
                        "NO LEGAL MOVES · AUTO PASS",
                        "配置不可 · 自動パス",
                    )
                    .into(),
                    subtitle: match locale {
                        Locale::ZhCn => format!("{side} 无合法棋格，自动跳过本回合"),
                        Locale::ZhTw => format!("{side} 無合法棋格，自動跳過本回合"),
                        Locale::En => format!("{side} has no legal tiles — passing turn"),
                        Locale::Ja => format!("{side} は配置可能なマスがなく自動パス"),
                    },
                    accent: Color::LightYellow,
                })
            }
            PresentationPhase::OpponentThink { .. } => Some(BannerSpec {
                title: match locale {
                    Locale::ZhCn => format!("对手回合 · {opponent_name} 思考中..."),
                    Locale::ZhTw => format!("對手回合 · {opponent_name} 思考中..."),
                    Locale::En => format!("OPPONENT TURN · {opponent_name} thinking..."),
                    Locale::Ja => format!("相手のターン · {opponent_name} 思考中..."),
                },
                subtitle: tr4(
                    locale,
                    "观察棋局态势...",
                    "觀察棋局態勢...",
                    "Evaluating board...",
                    "盤面を確認中...",
                )
                .into(),
                accent: Color::LightRed,
            }),
            PresentationPhase::OpponentPassBanner { .. } => Some(BannerSpec {
                title: match locale {
                    Locale::ZhCn => format!("{opponent_name} 选择 PASS"),
                    Locale::ZhTw => format!("{opponent_name} 選擇 PASS"),
                    Locale::En => format!("{opponent_name} PASSED"),
                    Locale::Ja => format!("{opponent_name} はパスを選択"),
                },
                subtitle: tr4(
                    locale,
                    "对手跳过本回合",
                    "對手跳過本回合",
                    "Opponent passed their turn",
                    "相手がターンをパスしました",
                )
                .into(),
                accent: Color::Yellow,
            }),
            PresentationPhase::MatchEndBanner { .. } => Some(BannerSpec {
                title: tr4(
                    locale,
                    "★ MATCH OVER · 终局结算 ★",
                    "★ MATCH OVER · 終局結算 ★",
                    "★ MATCH OVER · FINAL SCORING ★",
                    "★ MATCH OVER · 最終集計 ★",
                )
                .into(),
                subtitle: tr4(
                    locale,
                    "双方连续 PASS — 开始 L1 → L2 → L3 逐行计分",
                    "雙方連續 PASS — 開始 L1 → L2 → L3 逐行計分",
                    "Consecutive PASS — Scoring lanes L1 -> L2 -> L3",
                    "連続パス — L1 → L2 → L3 ライン集計開始",
                )
                .into(),
                accent: Color::LightYellow,
            }),
            PresentationPhase::LaneScoring {
                breakdown,
                lane,
                prev_totals,
                revealed_totals,
                remaining_ms,
                total_ms,
            } => {
                let progress = if *total_ms == 0 {
                    1.0
                } else {
                    1.0 - (*remaining_ms as f64 / *total_ms as f64).clamp(0.0, 1.0)
                };
                let roll_p1 =
                    crate::widgets::fx::ease_out_i64(prev_totals[0], revealed_totals[0], progress);
                let roll_p2 =
                    crate::widgets::fx::ease_out_i64(prev_totals[1], revealed_totals[1], progress);
                let r = *lane;
                let p1 = breakdown.rows[r][0];
                let p2 = breakdown.rows[r][1];
                let verdict = if p1 > p2 {
                    let disp = crate::widgets::fx::ease_out_i64(0, p1, progress);
                    match locale {
                        Locale::ZhCn => format!("L{} 结算：P1 +{disp} 获胜！（对手 → 0）", r + 1),
                        Locale::ZhTw => format!("L{} 結算：P1 +{disp} 獲勝！（對手 → 0）", r + 1),
                        Locale::En => format!("Lane {}: P1 +{disp} WINS! (Opp -> 0)", r + 1),
                        Locale::Ja => format!("L{} 集計：P1 +{disp} 勝利！（相手 → 0）", r + 1),
                    }
                } else if p2 > p1 {
                    let disp = crate::widgets::fx::ease_out_i64(0, p2, progress);
                    match locale {
                        Locale::ZhCn => format!("L{} 结算：对手 +{disp} 获胜！（P1 → 0）", r + 1),
                        Locale::ZhTw => format!("L{} 結算：對手 +{disp} 獲勝！（P1 → 0）", r + 1),
                        Locale::En => format!("Lane {}: OPP +{disp} WINS! (P1 -> 0)", r + 1),
                        Locale::Ja => format!("L{} 集計：相手 +{disp} 勝利！（P1 → 0）", r + 1),
                    }
                } else {
                    match locale {
                        Locale::ZhCn => format!("L{} 结算：平局（双方 → 0）", r + 1),
                        Locale::ZhTw => format!("L{} 結算：平局（雙方 → 0）", r + 1),
                        Locale::En => format!("Lane {}: TIED (Both -> 0)", r + 1),
                        Locale::Ja => format!("L{} 集計：引き分け（両方 → 0）", r + 1),
                    }
                };
                Some(BannerSpec {
                    title: verdict,
                    subtitle: format!(
                        "{}: P1 {}  vs  {} AI",
                        tr4(
                            locale,
                            "累计得分",
                            "累計得分",
                            "Running Total",
                            "累計スコア"
                        ),
                        roll_p1,
                        roll_p2
                    ),
                    accent: if p1 > p2 {
                        Color::LightGreen
                    } else if p2 > p1 {
                        Color::LightRed
                    } else {
                        Color::Yellow
                    },
                })
            }
            PresentationPhase::TotalTally { breakdown, .. } => {
                let (title, accent) = match breakdown.winner {
                    Some(Player::P1) => (
                        tr4(
                            locale,
                            "★ FINAL SCORE · P1 胜利 ★",
                            "★ FINAL SCORE · P1 勝利 ★",
                            "★ FINAL SCORE · P1 VICTORY ★",
                            "★ FINAL SCORE · P1 勝利 ★",
                        ),
                        Color::LightGreen,
                    ),
                    Some(Player::P2) => (
                        tr4(
                            locale,
                            "✕ FINAL SCORE · 落败",
                            "✕ FINAL SCORE · 落敗",
                            "✕ FINAL SCORE · DEFEAT",
                            "✕ FINAL SCORE · 敗北",
                        ),
                        Color::LightRed,
                    ),
                    None => (
                        tr4(
                            locale,
                            "= FINAL SCORE · 平局",
                            "= FINAL SCORE · 平局",
                            "= FINAL SCORE · DRAW",
                            "= FINAL SCORE · 引き分け",
                        ),
                        Color::Yellow,
                    ),
                };
                Some(BannerSpec {
                    title: title.into(),
                    subtitle: format!("P1 {}  vs  {} AI", breakdown.scores[0], breakdown.scores[1]),
                    accent,
                })
            }
            _ => None,
        }
    }
}

fn consume(remaining_ms: &mut u64, dt_ms: u64) -> bool {
    if *remaining_ms <= dt_ms {
        *remaining_ms = 0;
        true
    } else {
        *remaining_ms -= dt_ms;
        false
    }
}

/// Build Manhattan step-by-step path starting at `(0, 0)` (top-left R1, C1) to `(target_row, target_col)`.
pub fn build_scan_path(target_row: usize, target_col: usize) -> Vec<(usize, usize)> {
    let mut path = Vec::with_capacity(target_row + target_col + 1);
    let mut r = 0usize;
    let mut c = 0usize;
    path.push((r, c));
    while c < target_col {
        c += 1;
        path.push((r, c));
    }
    while r < target_row {
        r += 1;
        path.push((r, c));
    }
    path
}

fn lane_awarded_points(breakdown: &ScoreBreakdown, lane: usize) -> [i64; 2] {
    let p1 = breakdown.rows[lane][0];
    let p2 = breakdown.rows[lane][1];
    let b1 = breakdown.bonuses[lane][0];
    let b2 = breakdown.bonuses[lane][1];
    if p1 > p2 {
        [p1 + b1, b2]
    } else if p2 > p1 {
        [b1, p2 + b2]
    } else {
        [b1, b2]
    }
}

/// Group newly recorded `RuleEvent`s into up to `MAX_RESOLVE_GROUPS` concise visual highlight waves
/// (Claims -> Buffs/Debuffs -> Spawns -> Destroys).
pub fn extract_event_groups(events: &[RuleEvent]) -> Vec<Vec<CellHighlight>> {
    let mut claims = Vec::new();
    let mut buffs = Vec::new();
    let mut spawns = Vec::new();
    let mut destroys = Vec::new();

    for ev in events {
        let (Some(r), Some(c)) = (ev.row, ev.col) else {
            continue;
        };
        match ev.kind {
            EventType::PawnsClaimed => claims.push(CellHighlight {
                row: r,
                col: c,
                kind: CellHighlightKind::Claim,
            }),
            EventType::PowerChanged | EventType::DerivedPowerChanged => {
                let delta = ev.amount.unwrap_or(0);
                if delta > 0 {
                    buffs.push(CellHighlight {
                        row: r,
                        col: c,
                        kind: CellHighlightKind::Enhance(delta),
                    });
                } else if delta < 0 {
                    buffs.push(CellHighlight {
                        row: r,
                        col: c,
                        kind: CellHighlightKind::Enfeeble(delta),
                    });
                }
            }
            EventType::CardEnhanced => buffs.push(CellHighlight {
                row: r,
                col: c,
                kind: CellHighlightKind::Enhance(ev.amount.unwrap_or(1).max(1)),
            }),
            EventType::CardEnfeebled => buffs.push(CellHighlight {
                row: r,
                col: c,
                kind: CellHighlightKind::Enfeeble(ev.amount.unwrap_or(-1).min(-1)),
            }),
            EventType::CardSpawned => spawns.push(CellHighlight {
                row: r,
                col: c,
                kind: CellHighlightKind::Spawn,
            }),
            EventType::CardDestroyed => destroys.push(CellHighlight {
                row: r,
                col: c,
                kind: CellHighlightKind::Destroy,
            }),
            _ => {}
        }
    }

    let mut groups = Vec::new();
    for g in [claims, buffs, spawns, destroys] {
        if !g.is_empty() && groups.len() < MAX_RESOLVE_GROUPS {
            groups.push(g);
        }
    }
    groups
}
