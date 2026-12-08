// SPDX-License-Identifier: GPL-3.0-only
//! Full-match Replay Coach (`scan_replay_coach`, `scan_decisions_coach`) computing move accuracy
//! and grading top turning points (`Blunder`, `Inaccuracy`, `TurningPoint`) strictly via `&BotView`.
//!
//! Aligned with FF7QueensBloodClassic `src/replay-coach.ts`.

use crate::analysis::{
    ActionStudy, AnalysisOptions, AnalysisStatus, action_key, analyze_decision, historical_decision,
};
use crate::strategy::BotStrategy;
use crate::{BotAction, BotDifficulty, MAX_BOT_NODES, MIN_BOT_NODES};
use qbt_core::{BotView, CardCatalog, CardId, Command, Player, ROWS, ReplayTimeline};
use serde::{Deserialize, Serialize};

const MIN_SWING: f64 = 1.5;
const INACCURACY_SWING: f64 = 3.0;
const BLUNDER_SWING: f64 = 6.0;
const DEFAULT_COACH_NODES_PER_MOVE: usize = 96;
const DEFAULT_COACH_MAX_MOMENTS: usize = 3;

/// Severity grade for a Coach turning point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CoachMomentGrade {
    Blunder,
    Inaccuracy,
    TurningPoint,
}

/// A single key turning point surfaced by Replay Coach.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoachTurningPoint {
    pub step: usize,
    pub turn_number: usize,
    pub grade: CoachMomentGrade,
    pub actual_action: BotAction,
    pub actual_card_id: Option<CardId>,
    pub actual_score: f64,
    pub best_action: BotAction,
    pub best_card_id: Option<CardId>,
    pub best_score: f64,
    pub swing_delta: f64,
    pub lost_lane_count: usize,
    pub hints: Vec<String>,
}

/// Summary report returned by `scan_replay_coach` / `scan_decisions_coach`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReplayCoachReport {
    pub scanned_moves: usize,
    pub complete_moves: usize,
    pub accuracy_percent: f64,
    pub moments: Vec<CoachTurningPoint>,
    pub truncated: bool,
}

/// Configuration options for Replay Coach scanning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayCoachOptions {
    pub player: Player,
    pub difficulty: BotDifficulty,
    pub max_nodes_per_move: usize,
    pub max_moments: usize,
    pub strategy: BotStrategy,
}

impl Default for ReplayCoachOptions {
    fn default() -> Self {
        Self {
            player: Player::P1,
            difficulty: BotDifficulty::Normal,
            max_nodes_per_move: DEFAULT_COACH_NODES_PER_MOVE,
            max_moments: DEFAULT_COACH_MAX_MOMENTS,
            strategy: BotStrategy::Neutral,
        }
    }
}

impl ReplayCoachOptions {
    pub const fn new(player: Player) -> Self {
        Self {
            player,
            difficulty: BotDifficulty::Normal,
            max_nodes_per_move: DEFAULT_COACH_NODES_PER_MOVE,
            max_moments: DEFAULT_COACH_MAX_MOMENTS,
            strategy: BotStrategy::Neutral,
        }
    }

    pub const fn with_player(mut self, player: Player) -> Self {
        self.player = player;
        self
    }

    pub const fn with_difficulty(mut self, difficulty: BotDifficulty) -> Self {
        self.difficulty = difficulty;
        self
    }

    pub const fn with_max_nodes_per_move(mut self, max_nodes_per_move: usize) -> Self {
        self.max_nodes_per_move = max_nodes_per_move;
        self
    }

    pub const fn with_max_moments(mut self, max_moments: usize) -> Self {
        self.max_moments = max_moments;
        self
    }

    pub const fn with_strategy(mut self, strategy: BotStrategy) -> Self {
        self.strategy = strategy;
        self
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn grade_swing(swing: f64) -> CoachMomentGrade {
    if swing >= BLUNDER_SWING {
        CoachMomentGrade::Blunder
    } else if swing >= INACCURACY_SWING {
        CoachMomentGrade::Inaccuracy
    } else {
        CoachMomentGrade::TurningPoint
    }
}

fn won_lanes(study: &ActionStudy, player: Player) -> [bool; ROWS] {
    let mut won = [false; ROWS];
    let Some(preview) = &study.preview else {
        return won;
    };
    let p_idx = player.index();
    let e_idx = player.opponent().index();
    for (r, slot) in won.iter_mut().enumerate() {
        *slot = preview.result.rows[r][p_idx] > preview.result.rows[r][e_idx];
    }
    won
}

/// Evaluate a sequence of `(step, BotView, BotAction)` decision snapshots strictly from `BotView`.
pub fn scan_decisions_coach(
    decisions: &[(usize, BotView, BotAction)],
    catalog: &CardCatalog,
    opts: ReplayCoachOptions,
) -> ReplayCoachReport {
    let difficulty = match opts.difficulty {
        BotDifficulty::Hard => BotDifficulty::Hard,
        BotDifficulty::Normal | BotDifficulty::Easy => BotDifficulty::Normal,
    };
    let max_nodes = opts.max_nodes_per_move.clamp(MIN_BOT_NODES, MAX_BOT_NODES);
    let max_moments = opts.max_moments.clamp(1, DEFAULT_COACH_MAX_MOMENTS);

    let mut scanned = 0_usize;
    let mut complete = 0_usize;
    let mut quality = 0.0_f64;
    let mut truncated = false;
    let mut found = Vec::new();

    for (step, view, actual) in decisions {
        if view.player != opts.player {
            continue;
        }
        scanned += 1;
        let analysis = analyze_decision(
            view,
            *actual,
            catalog,
            AnalysisOptions::new(difficulty)
                .with_max_nodes(max_nodes)
                .with_strategy(opts.strategy),
        );
        let Some(best) = analysis.recommended else {
            truncated = true;
            continue;
        };
        let (Some(actual_score), Some(best_score)) = (analysis.actual.score, best.score) else {
            truncated = true;
            continue;
        };
        if analysis.status != AnalysisStatus::Complete {
            truncated = true;
            continue;
        }

        complete += 1;
        let same = action_key(best.action, view) == action_key(*actual, view);
        let swing = if same {
            0.0
        } else {
            round1(best_score - actual_score).max(0.0)
        };
        quality += (100.0 - swing * 8.0).max(0.0);

        if same || swing < MIN_SWING {
            continue;
        }

        let actual_lanes = won_lanes(&analysis.actual, opts.player);
        let best_lanes = won_lanes(&best, opts.player);
        let lost_lane_count = (0..ROWS)
            .filter(|&r| best_lanes[r] && !actual_lanes[r])
            .count();

        found.push(CoachTurningPoint {
            step: *step,
            turn_number: scanned,
            grade: grade_swing(swing),
            actual_action: *actual,
            actual_card_id: analysis.actual.card_id,
            actual_score,
            best_action: best.action,
            best_card_id: best.card_id,
            best_score,
            swing_delta: swing,
            lost_lane_count,
            hints: analysis.hints,
        });
    }

    found.sort_by(|a, b| {
        b.swing_delta
            .total_cmp(&a.swing_delta)
            .then_with(|| a.step.cmp(&b.step))
    });
    found.truncate(max_moments);

    let accuracy_percent = if complete > 0 {
        round1(quality / (complete as f64)).clamp(0.0, 100.0)
    } else {
        100.0
    };

    ReplayCoachReport {
        scanned_moves: scanned,
        complete_moves: complete,
        accuracy_percent,
        moments: found,
        truncated,
    }
}

/// Bounded full-match Coach scan across every `Play` / `Pass` move made by `opts.player`.
///
/// Every step is observed strictly through `historical_decision` (`&BotView` only) before
/// entering `analyze_decision`, ensuring zero leakage of future draws or hidden hands.
pub fn scan_replay_coach(
    timeline: &ReplayTimeline<'_>,
    catalog: &CardCatalog,
    opts: ReplayCoachOptions,
) -> ReplayCoachReport {
    let mut decisions = Vec::new();
    let mut failed_steps = 0_usize;

    for step in 1..=timeline.len() {
        let cmd = &timeline.replay().commands[step - 1];
        let matches_player = match *cmd {
            Command::Play { player, .. } | Command::Pass { player } => player == opts.player,
            Command::Mulligan { .. } => false,
        };
        if !matches_player {
            continue;
        }
        match historical_decision(timeline, step) {
            Ok((view, actual)) => decisions.push((step, view, actual)),
            Err(_) => failed_steps += 1,
        }
    }

    let mut report = scan_decisions_coach(&decisions, catalog, opts);
    if failed_steps > 0 {
        report.scanned_moves += failed_steps;
        report.truncated = true;
    }
    report
}
