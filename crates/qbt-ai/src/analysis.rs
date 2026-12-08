// SPDX-License-Identifier: GPL-3.0-only
//! Single-step replay decision analysis (`analyze_decision`, `historical_decision`)
//! operating strictly through the `&BotView` fairness boundary.
//!
//! Aligned with FF7QueensBloodClassic `src/replay-analysis.ts`.

use crate::eval::{assess_root, evaluate_position, known_bot_hand, nene_placement_cost};
use crate::search::{
    apply_reply_hypothesis, bot_reply_hypotheses, placeholder_card_id, simulation_game,
};
use crate::strategy::BotStrategy;
use crate::{
    BotAction, BotDifficulty, BotOptions, MAX_BOT_NODES, MIN_BOT_NODES, decide_with_catalog,
    public_seed_from_view,
};
use qbt_core::{
    BotView, COLS, CardCatalog, CardId, Command, EngineError, Game, Move, Mulberry32, Outcome,
    Phase, Player, ROWS, ReplayTimeline, RuleEvent, Tile, legal_moves_with_catalog, observe_game,
    outcome_with_catalog, pass_with_catalog, play_with_catalog,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;

/// Errors returned when extracting an analyzable `(BotView, BotAction)` from a `ReplayTimeline`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalysisError {
    StepOutOfRange { step: usize, len: usize },
    MulliganNotAnalyzable,
    Engine(EngineError),
}

impl fmt::Display for AnalysisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnalysisError::StepOutOfRange { step, len } => {
                write!(
                    f,
                    "请先选择一项已记录的历史行动（step={step}，总步数={len}）"
                )
            }
            AnalysisError::MulliganNotAnalyzable => {
                write!(f, "换牌步骤不进行落子分析；仍可正常回放")
            }
            AnalysisError::Engine(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for AnalysisError {}

impl From<EngineError> for AnalysisError {
    fn from(err: EngineError) -> Self {
        AnalysisError::Engine(err)
    }
}

/// Options controlling `analyze_decision`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisOptions {
    #[serde(default)]
    pub difficulty: BotDifficulty,
    #[serde(default)]
    pub seed: Option<u32>,
    #[serde(default)]
    pub max_nodes: Option<usize>,
    #[serde(default)]
    pub strategy: BotStrategy,
}

impl AnalysisOptions {
    pub const fn new(difficulty: BotDifficulty) -> Self {
        Self {
            difficulty,
            seed: None,
            max_nodes: None,
            strategy: BotStrategy::Neutral,
        }
    }

    pub const fn with_seed(mut self, seed: u32) -> Self {
        self.seed = Some(seed);
        self
    }

    pub const fn with_max_nodes(mut self, max_nodes: usize) -> Self {
        self.max_nodes = Some(max_nodes);
        self
    }

    pub const fn with_strategy(mut self, strategy: BotStrategy) -> Self {
        self.strategy = strategy;
        self
    }
}

/// Whether a `ReplayAnalysis` completed all evaluations without truncation or rejection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnalysisStatus {
    Complete,
    Incomplete,
}

/// Strictly public board and event preview after applying an analyzed action
/// (never includes hands, decks, or placeholder draw events).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisPreview {
    pub board: [[Tile; COLS]; ROWS],
    pub result: Outcome,
    pub phase: Phase,
    pub turn: Player,
    pub events: Vec<RuleEvent>,
}

/// Detailed comparative study for one candidate (or the actual historical action).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionStudy {
    pub action: BotAction,
    pub card_id: Option<CardId>,
    pub score: Option<f64>,
    pub immediate: Option<f64>,
    pub complete: bool,
    pub replies: usize,
    pub reply_total: usize,
    pub reason: String,
    pub preview: Option<AnalysisPreview>,
    pub row_delta: [i64; ROWS],
    pub space_delta: isize,
}

/// Budget and accounting counters for `analyze_decision`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisStats {
    pub nodes: usize,
    pub max_nodes: usize,
    pub search_nodes: usize,
    pub search_truncated: bool,
    pub rejected: usize,
}

/// Result of comparing an actual decision against top public alternatives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReplayAnalysis {
    pub status: AnalysisStatus,
    pub difficulty: BotDifficulty,
    pub seed: u32,
    pub actual: ActionStudy,
    pub candidates: Vec<ActionStudy>,
    pub recommended: Option<ActionStudy>,
    pub hints: Vec<String>,
    pub stats: AnalysisStats,
}

/// Deduplication key identifying semantically identical actions (same player, card ID, and cell).
pub fn action_key(action: BotAction, view: &BotView) -> String {
    match action {
        BotAction::Pass => format!("pass:{}", view.player.index()),
        BotAction::Play(m) => {
            let card_id = view.own_hand.get(m.hand_index).copied().unwrap_or(0);
            format!("{}:{}:{}:{}", view.player.index(), card_id, m.row, m.col)
        }
    }
}

/// Reconstruct the strictly public `BotView` immediately *before* historical `step` (`1..=len`)
/// together with the actual `BotAction` played at `step`.
pub fn historical_decision(
    timeline: &ReplayTimeline<'_>,
    step: usize,
) -> Result<(BotView, BotAction), AnalysisError> {
    let len = timeline.len();
    if step == 0 || step > len {
        return Err(AnalysisError::StepOutOfRange { step, len });
    }
    let command = &timeline.replay().commands[step - 1];
    let (player, actual) = match *command {
        Command::Mulligan { .. } => return Err(AnalysisError::MulliganNotAnalyzable),
        Command::Pass { player } => (player, BotAction::Pass),
        Command::Play {
            player,
            hand_index,
            row,
            col,
        } => (
            player,
            BotAction::Play(Move {
                hand_index,
                row,
                col,
            }),
        ),
    };
    let before = timeline.at(step - 1)?;
    Ok((observe_game(&before.game, player), actual))
}

fn open_spaces(game: &Game, player: Player) -> usize {
    let mut count = 0;
    for row in &game.board {
        for tile in row {
            if tile.card.is_none() && tile.owner == Some(player) {
                count += 1;
            }
        }
    }
    count
}

fn simulate_analysis_action(
    game: &Game,
    action: BotAction,
    catalog: &CardCatalog,
) -> Result<Game, EngineError> {
    let mut trial = game.clone();
    let player = trial.turn;
    match action {
        BotAction::Pass => pass_with_catalog(&mut trial, player, catalog)?,
        BotAction::Play(m) => {
            play_with_catalog(&mut trial, player, m.hand_index, m.row, m.col, catalog)?
        }
    }
    Ok(trial)
}

/// Analyze an actual decision against top public alternatives on one fair common basis.
///
/// Physically accepts only `&BotView` — unknown draws and opposing cards remain fixed
/// public hypotheses (`RESPONSE_POOL` + publicly generated cards), and previews strip
/// private draw events.
pub fn analyze_decision(
    view: &BotView,
    actual: BotAction,
    catalog: &CardCatalog,
    opts: AnalysisOptions,
) -> ReplayAnalysis {
    let difficulty = match opts.difficulty {
        BotDifficulty::Hard => BotDifficulty::Hard,
        BotDifficulty::Normal | BotDifficulty::Easy => BotDifficulty::Normal,
    };
    let seed = opts.seed.unwrap_or_else(|| public_seed_from_view(view));
    let max_nodes = opts
        .max_nodes
        .unwrap_or(if difficulty == BotDifficulty::Hard {
            MAX_BOT_NODES
        } else {
            256
        })
        .clamp(MIN_BOT_NODES, MAX_BOT_NODES);

    let initial = simulation_game(view, catalog);
    let actual_card_id = match actual {
        BotAction::Play(m) => view.own_hand.get(m.hand_index).copied(),
        BotAction::Pass => None,
    };

    // Validate against raw engine legal moves so playing the second identical copy remains legal.
    let actual_is_legal = match actual {
        BotAction::Pass => true,
        BotAction::Play(m) => legal_moves_with_catalog(&initial, view.player, catalog).contains(&m),
    };
    if !actual_is_legal {
        let invalid_study = ActionStudy {
            action: actual,
            card_id: actual_card_id,
            score: None,
            immediate: None,
            complete: false,
            replies: 0,
            reply_total: 0,
            reason: "实际行动不属于行动前局面的合法操作".into(),
            preview: None,
            row_delta: [0; ROWS],
            space_delta: 0,
        };
        return ReplayAnalysis {
            status: AnalysisStatus::Incomplete,
            difficulty,
            seed,
            actual: invalid_study,
            candidates: Vec::new(),
            recommended: None,
            hints: vec!["分析不完整：实际行动不属于行动前局面的合法操作；不作优劣结论".into()],
            stats: AnalysisStats {
                nodes: 0,
                max_nodes,
                search_nodes: 0,
                search_truncated: false,
                rejected: 1,
            },
        };
    }

    let search_budget = (max_nodes / 2).max(1);
    let search = decide_with_catalog(
        view,
        catalog,
        BotOptions::new(difficulty)
            .with_seed(seed)
            .with_max_nodes(search_budget)
            .with_explain(true)
            .with_strategy(opts.strategy),
    );
    let mut stats = AnalysisStats {
        nodes: search.stats.nodes,
        max_nodes,
        search_nodes: search.stats.nodes,
        search_truncated: search.stats.budget_reached,
        rejected: search.stats.rejected,
    };

    // Select up to 4 unique actions: `actual` + `search.action` + top immediate alternatives.
    let mut targets = vec![actual];
    let mut seen = HashSet::new();
    seen.insert(action_key(actual, view));

    let mut ranked_actions = vec![search.action];
    if let Some(mut cands) = search.candidates {
        cands.sort_by(|a, b| b.immediate.total_cmp(&a.immediate));
        ranked_actions.extend(cands.into_iter().map(|c| c.action));
    }
    for action in ranked_actions {
        if targets.len() >= 4 {
            break;
        }
        let key = action_key(action, view);
        if seen.insert(key) {
            targets.push(action);
        }
    }

    let quota = max_nodes.saturating_sub(stats.nodes) / targets.len();
    let before = outcome_with_catalog(&initial, catalog);
    let before_spaces = open_spaces(&initial, view.player);
    let enemy = view.player.opponent();
    let placeholder = placeholder_card_id(catalog);
    let reply_seed = Mulberry32::new(seed).next_u32();

    let mut results = Vec::with_capacity(targets.len());
    for action in targets {
        let card_id = match action {
            BotAction::Play(m) => view.own_hand.get(m.hand_index).copied(),
            BotAction::Pass => None,
        };
        let mut study = ActionStudy {
            action,
            card_id,
            score: None,
            immediate: None,
            complete: false,
            replies: 0,
            reply_total: 0,
            reason: "预算不足，未评估".into(),
            preview: None,
            row_delta: [0; ROWS],
            space_delta: 0,
        };

        let mut used = 0_usize;
        let root = if used >= quota || stats.nodes >= max_nodes {
            None
        } else {
            used += 1;
            stats.nodes += 1;
            match simulate_analysis_action(&initial, action, catalog) {
                Ok(g) => Some(g),
                Err(err) => {
                    stats.rejected += 1;
                    study.reason = format!("共享引擎无法稳定结算：{err}");
                    None
                }
            }
        };

        let Some(root) = root else {
            results.push(study);
            continue;
        };

        let (assessed_score, assessed_reason) =
            assess_root(&root, view, action, opts.strategy, catalog);
        let result = outcome_with_catalog(&root, catalog);
        study.immediate = Some(assessed_score);
        study.reason = assessed_reason;

        let p_idx = view.player.index();
        let e_idx = enemy.index();
        for r in 0..ROWS {
            study.row_delta[r] = (result.rows[r][p_idx] - result.rows[r][e_idx])
                - (before.rows[r][p_idx] - before.rows[r][e_idx]);
        }
        study.space_delta = open_spaces(&root, view.player) as isize - before_spaces as isize;
        study.preview = Some(AnalysisPreview {
            board: root.board.clone(),
            result,
            phase: root.phase,
            turn: root.turn,
            events: root
                .events
                .iter()
                .filter(|ev| ev.reason.as_deref() != Some("draw"))
                .cloned()
                .collect(),
        });

        if difficulty == BotDifficulty::Normal || root.phase == Phase::Finished {
            study.score = Some(assessed_score);
            study.complete = true;
            results.push(study);
            continue;
        }

        let replies = bot_reply_hypotheses(&root, view, catalog, reply_seed);
        study.reply_total = replies.len();
        let mut worst = f64::INFINITY;
        let mut failed = false;

        for reply in replies {
            if used >= quota || stats.nodes >= max_nodes {
                failed = true;
                break;
            }
            used += 1;
            stats.nodes += 1;

            let reply_game = apply_reply_hypothesis(&root, reply, enemy, placeholder);
            let trial = match simulate_analysis_action(&reply_game, reply.action, catalog) {
                Ok(g) => g,
                Err(_) => {
                    stats.rejected += 1;
                    failed = true;
                    continue;
                }
            };
            study.replies += 1;
            let known = known_bot_hand(&trial, view, action);
            let (base_score, _) =
                evaluate_position(&trial, view.player, opts.strategy, &known, catalog);
            let penalty = if trial.phase == Phase::Finished {
                0.0
            } else {
                nene_placement_cost(view, action, opts.strategy, catalog)
            };
            worst = worst.min(base_score - penalty);
        }

        study.complete = !failed && study.replies == study.reply_total;
        if study.replies > 0 {
            study.score = Some(worst);
        }
        study.reason.push_str(&format!(
            "；固定公开假设回应 {}/{}，不代表对手真实手牌",
            study.replies, study.reply_total
        ));
        results.push(study);
    }

    let comparable =
        results.iter().all(|r| r.complete) && !stats.search_truncated && stats.rejected == 0;

    let recommended = results
        .iter()
        .filter(|r| r.complete && r.score.is_some())
        .max_by(|a, b| {
            a.score
                .unwrap_or(f64::NEG_INFINITY)
                .total_cmp(&b.score.unwrap_or(f64::NEG_INFINITY))
        })
        .cloned();

    let mut iter = results.into_iter();
    let actual_study = iter.next().expect("targets always contains actual");
    let mut candidates: Vec<ActionStudy> = iter.collect();
    candidates.sort_by(|a, b| {
        b.score
            .unwrap_or(f64::NEG_INFINITY)
            .total_cmp(&a.score.unwrap_or(f64::NEG_INFINITY))
    });

    let mut hints = Vec::new();
    if !comparable {
        hints.push("分析不完整：搜索截断、回应预算不足或结算失败；不作优劣结论".into());
    } else if let (Some(best), Some(actual_score)) = (&recommended, actual_study.score)
        && let Some(best_score) = best.score
    {
        if best_score - actual_score <= 1.0 {
            hints.push("推荐与实际行动接近（本局面启发式评价）".into());
        } else {
            hints.push("存在值得比较的替代行动".into());
            let p_idx = view.player.index();
            let e_idx = enemy.index();
            if let (Some(best_prev), Some(actual_prev)) = (&best.preview, &actual_study.preview) {
                let lost_key_lane = (0..ROWS).any(|i| {
                    best_prev.result.rows[i][p_idx] > best_prev.result.rows[i][e_idx]
                        && actual_prev.result.rows[i][p_idx] <= actual_prev.result.rows[i][e_idx]
                });
                if lost_key_lane {
                    hints.push("可能损失关键行优势".into());
                }
            }
            if best.space_delta > actual_study.space_delta {
                hints.push("可能错过重要占格机会".into());
            }
        }
    }

    ReplayAnalysis {
        status: if comparable {
            AnalysisStatus::Complete
        } else {
            AnalysisStatus::Incomplete
        },
        difficulty,
        seed,
        actual: actual_study,
        candidates,
        recommended,
        hints,
        stats,
    }
}
