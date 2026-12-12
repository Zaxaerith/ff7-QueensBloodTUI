// SPDX-License-Identifier: GPL-3.0-only
//! Practical Top-N Multi-PV move evaluator (`analyze_top_moves`) operating strictly on `&BotView`.
//!
//! Evaluates all deduplicated legal placements and `PASS` on a unified basis, returning the
//! top `top_n` candidates in strictly descending advantage order along with immediate score
//! deltas, optional principal-variation reply preview, and concise tactical tags.

use crate::eval::{assess_root, evaluate_position, known_bot_hand, nene_placement_cost};
use crate::mcts::run_is_mcts;
use crate::search::{
    apply_reply_hypothesis, bot_reply_hypotheses, deduplicated_play_actions, placeholder_card_id,
    simulate_step, simulation_game,
};
use crate::{
    BotAction, BotDifficulty, BotOptions, BotStats, HARD_BEAM_WIDTH, MAX_BOT_NODES, MIN_BOT_NODES,
    SearchMode, public_seed_from_view,
};
use qbt_core::{
    BotView, CardCatalog, CardId, EventType, Game, Mulberry32, Outcome, Phase, Player, ROWS,
    outcome_with_catalog,
};
use serde::{Deserialize, Serialize};

/// Short tactical badge summarizing what a candidate move achieves on the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TacticalTag {
    Enhancement,
    Enfeeble,
    Destroy,
    LaneFlip,
    RankExpand,
    Replace,
    Spawn,
    Pass,
    WinLock,
}

impl TacticalTag {
    pub const fn as_str(self) -> &'static str {
        match self {
            TacticalTag::Enhancement => "Enhancement",
            TacticalTag::Enfeeble => "Enfeeble",
            TacticalTag::Destroy => "Destroy",
            TacticalTag::LaneFlip => "LaneFlip",
            TacticalTag::RankExpand => "RankExpand",
            TacticalTag::Replace => "Replace",
            TacticalTag::Spawn => "Spawn",
            TacticalTag::Pass => "Pass",
            TacticalTag::WinLock => "WinLock",
        }
    }
}

/// Evaluation entry for one candidate action in `TopMovesAnalysis`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CandidateMoveEval {
    pub action: BotAction,
    pub card_id: Option<CardId>,
    /// Comprehensive evaluation score (higher is better for `view.player`).
    pub score: f64,
    /// Advantage scaled to integer centipawn-like units (`round(score * 100)`).
    pub score_cp: i32,
    /// Immediate change in `view.player`'s effective match score after this action.
    pub own_score_delta: i64,
    /// Immediate change in the opponent's effective match score after this action.
    pub opp_score_delta: i64,
    /// Immediate per-row net power delta `[row0, row1, row2]` for `view.player`.
    pub row_deltas: [i64; ROWS],
    /// Optional principal-variation opponent reply preview from public hypotheses / IS-MCTS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_reply: Option<BotAction>,
    /// Optional public hypothesis card ID for `expected_reply` (if `Play`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_reply_card_id: Option<CardId>,
    /// Short tactical tags describing the move's immediate impact.
    pub tags: Vec<TacticalTag>,
    /// Human-readable evaluation summary.
    pub reason: String,
}

/// Multi-PV analysis output returned by `analyze_top_moves`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopMovesAnalysis {
    pub player: Player,
    pub difficulty: BotDifficulty,
    pub search_mode: SearchMode,
    pub seed: u32,
    pub top_n: usize,
    pub total_evaluated: usize,
    /// Top `top_n` candidate moves sorted strictly descending by `score` / `score_cp`.
    pub candidates: Vec<CandidateMoveEval>,
    /// Evaluation of `BotAction::Pass` (always computed when budget allows, for direct comparison).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass_eval: Option<CandidateMoveEval>,
    pub stats: BotStats,
}

fn score_to_cp(score: f64) -> i32 {
    if !score.is_finite() {
        return 0;
    }
    let scaled = (score * 100.0).round();
    scaled.clamp(-1_000_000_000.0, 1_000_000_000.0) as i32
}

fn own_pawn_rank_sum(game: &Game, player: Player) -> u32 {
    let mut sum = 0_u32;
    for row in &game.board {
        for tile in row {
            if tile.owner == Some(player) && tile.card.is_none() {
                sum += u32::from(tile.pawns);
            }
        }
    }
    sum
}

fn own_territory_count(game: &Game, player: Player) -> usize {
    let mut count = 0;
    for row in &game.board {
        for tile in row {
            if tile.owner == Some(player) {
                count += 1;
            }
        }
    }
    count
}

fn derive_tactical_tags(
    action: BotAction,
    player: Player,
    before_outcome: &Outcome,
    before_ranks: u32,
    before_tiles: usize,
    after: &Game,
    after_outcome: &Outcome,
) -> Vec<TacticalTag> {
    let mut tags = Vec::new();
    let p_idx = player.index();
    let e_idx = player.opponent().index();

    if matches!(action, BotAction::Pass) {
        tags.push(TacticalTag::Pass);
        if after.phase == Phase::Finished && after_outcome.winner == Some(player) {
            tags.push(TacticalTag::WinLock);
        }
        return tags;
    }

    let mut replaced = false;
    let mut destroyed = false;
    let mut enhanced = false;
    let mut enfeebled = false;
    let mut spawned = false;

    for ev in &after.events {
        match ev.kind {
            EventType::CardReplaced => replaced = true,
            EventType::CardDestroyed => {
                // Only flag Destroy for enemy casualties or non-replacement destructions.
                if ev.player != Some(player) || !replaced {
                    destroyed = true;
                }
            }
            EventType::CardEnhanced if ev.player == Some(player) => enhanced = true,
            EventType::CardEnfeebled if ev.player != Some(player) => enfeebled = true,
            EventType::CardSpawned => spawned = true,
            EventType::CardAddedToHand
                if ev.player == Some(player) && ev.reason.as_deref() == Some("generated") =>
            {
                spawned = true;
            }
            _ => {}
        }
    }

    let lane_flip = (0..ROWS).any(|r| {
        before_outcome.rows[r][p_idx] <= before_outcome.rows[r][e_idx]
            && after_outcome.rows[r][p_idx] > after_outcome.rows[r][e_idx]
    });
    let rank_expand = own_pawn_rank_sum(after, player) > before_ranks
        || own_territory_count(after, player) > before_tiles;

    if lane_flip {
        tags.push(TacticalTag::LaneFlip);
    }
    if destroyed {
        tags.push(TacticalTag::Destroy);
    }
    if enhanced {
        tags.push(TacticalTag::Enhancement);
    }
    if enfeebled {
        tags.push(TacticalTag::Enfeeble);
    }
    if replaced {
        tags.push(TacticalTag::Replace);
    }
    if spawned {
        tags.push(TacticalTag::Spawn);
    }
    if rank_expand {
        tags.push(TacticalTag::RankExpand);
    }

    tags
}

#[allow(clippy::too_many_arguments)]
fn build_candidate_eval(
    action: BotAction,
    view: &BotView,
    catalog: &CardCatalog,
    before_outcome: &Outcome,
    before_ranks: u32,
    before_tiles: usize,
    after: &Game,
    score: f64,
    expected_reply: Option<BotAction>,
    expected_reply_card_id: Option<CardId>,
    reason: String,
) -> CandidateMoveEval {
    let after_outcome = outcome_with_catalog(after, catalog);
    let p_idx = view.player.index();
    let e_idx = view.player.opponent().index();

    let own_score_delta = after_outcome.scores[p_idx] - before_outcome.scores[p_idx];
    let opp_score_delta = after_outcome.scores[e_idx] - before_outcome.scores[e_idx];
    let mut row_deltas = [0_i64; ROWS];
    for (r, slot) in row_deltas.iter_mut().enumerate() {
        *slot = (after_outcome.rows[r][p_idx] - after_outcome.rows[r][e_idx])
            - (before_outcome.rows[r][p_idx] - before_outcome.rows[r][e_idx]);
    }
    let tags = derive_tactical_tags(
        action,
        view.player,
        before_outcome,
        before_ranks,
        before_tiles,
        after,
        &after_outcome,
    );
    let card_id = match action {
        BotAction::Play(m) => view.own_hand.get(m.hand_index).copied(),
        BotAction::Pass => None,
    };

    CandidateMoveEval {
        action,
        card_id,
        score,
        score_cp: score_to_cp(score),
        own_score_delta,
        opp_score_delta,
        row_deltas,
        expected_reply,
        expected_reply_card_id,
        tags,
        reason,
    }
}

/// Evaluate all deduplicated legal placements and `PASS` strictly from `&BotView`,
/// returning the top `top_n` candidate moves sorted descending by advantage score.
pub fn analyze_top_moves(
    view: &BotView,
    catalog: &CardCatalog,
    opts: BotOptions,
    top_n: usize,
) -> TopMovesAnalysis {
    let difficulty = opts.difficulty;
    let search_mode = opts.search_mode;
    let seed = opts.seed.unwrap_or_else(|| public_seed_from_view(view));
    let max_nodes = opts
        .max_nodes
        .unwrap_or_else(|| difficulty.default_max_nodes())
        .clamp(MIN_BOT_NODES, MAX_BOT_NODES);

    let initial = simulation_game(view, catalog);
    let before_outcome = outcome_with_catalog(&initial, catalog);
    let before_ranks = own_pawn_rank_sum(&initial, view.player);
    let before_tiles = own_territory_count(&initial, view.player);

    if search_mode == SearchMode::IsMcts {
        let mcts_opts = opts.with_seed(seed).with_max_nodes(max_nodes);
        let outcome = run_is_mcts(view, catalog, mcts_opts, top_n.max(1));
        let mut all_evals: Vec<CandidateMoveEval> = outcome
            .arms
            .into_iter()
            .map(|arm| {
                build_candidate_eval(
                    arm.action,
                    view,
                    catalog,
                    &before_outcome,
                    before_ranks,
                    before_tiles,
                    &arm.after_root,
                    arm.final_score,
                    arm.expected_reply,
                    arm.expected_reply_card_id,
                    arm.reason,
                )
            })
            .collect();

        all_evals.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| b.score_cp.cmp(&a.score_cp))
                .then_with(|| {
                    (b.own_score_delta - b.opp_score_delta)
                        .cmp(&(a.own_score_delta - a.opp_score_delta))
                })
        });

        let pass_eval = all_evals
            .iter()
            .find(|c| matches!(c.action, BotAction::Pass))
            .cloned();
        let total_evaluated = all_evals.len();
        all_evals.truncate(top_n);

        return TopMovesAnalysis {
            player: view.player,
            difficulty,
            search_mode,
            seed,
            top_n,
            total_evaluated,
            candidates: all_evals,
            pass_eval,
            stats: outcome.decision.stats,
        };
    }

    // Heuristic Multi-PV path (Normal/Easy: unified 1-ply; Hard: 1-ply + 2-ply beam reply preview).
    let strategy = opts.strategy;
    let mut rng = Mulberry32::new(seed);
    let mut placements = deduplicated_play_actions(&initial, catalog, false);
    rng.shuffle(&mut placements);

    let mut stats = BotStats {
        nodes: 0,
        max_nodes,
        rejected: 0,
        depth: 0,
        budget_reached: false,
        resolution_failures: 0,
        exhausted: false,
    };

    // Always place PASS first so PASS comparison is preserved even under tight budgets.
    let mut ordered = Vec::with_capacity(placements.len() + 1);
    ordered.push(BotAction::Pass);
    ordered.extend(placements);

    let root_limit = match difficulty {
        BotDifficulty::Hard => (max_nodes / 3).max(top_n.saturating_add(1)).min(max_nodes),
        BotDifficulty::Normal | BotDifficulty::Easy => max_nodes,
    };

    struct RootItem {
        action: BotAction,
        after_root: Game,
        score: f64,
        reason: String,
        expected_reply: Option<BotAction>,
        expected_reply_card_id: Option<CardId>,
    }

    let mut roots = Vec::new();
    for &action in ordered.iter().take(root_limit) {
        let Some(trial) = simulate_step(&initial, action, catalog, &mut stats) else {
            if stats.budget_reached {
                break;
            }
            continue;
        };
        let (score, reason) = assess_root(&trial, view, action, strategy, catalog);
        stats.depth = stats.depth.max(1);
        roots.push(RootItem {
            action,
            after_root: trial,
            score,
            reason,
            expected_reply: None,
            expected_reply_card_id: None,
        });
    }
    if ordered.len() > root_limit {
        stats.budget_reached = true;
    }

    roots.sort_by(|a, b| b.score.total_cmp(&a.score));

    // On Hard, expand top `max(HARD_BEAM_WIDTH, top_n)` candidates with 2-ply public reply preview.
    if difficulty == BotDifficulty::Hard && !roots.is_empty() && stats.nodes < max_nodes {
        let beam_len = roots.len().min(HARD_BEAM_WIDTH.max(top_n));
        let quota = max_nodes.saturating_sub(stats.nodes) / beam_len.max(1);
        let enemy = view.player.opponent();
        let placeholder = placeholder_card_id(catalog);

        if quota >= 1 {
            for root in roots.iter_mut().take(beam_len) {
                if root.after_root.phase == Phase::Finished {
                    continue;
                }
                let reply_seed = rng.next_u32();
                let queue = bot_reply_hypotheses(&root.after_root, view, catalog, reply_seed);
                let mut worst = f64::INFINITY;
                let mut worst_reply: Option<(BotAction, Option<CardId>)> = None;
                let mut replies_done = 0_usize;

                for (used, reply) in queue.into_iter().enumerate() {
                    if used >= quota {
                        stats.budget_reached = true;
                        break;
                    }
                    let reply_game =
                        apply_reply_hypothesis(&root.after_root, reply, enemy, placeholder);
                    let Some(trial) = simulate_step(&reply_game, reply.action, catalog, &mut stats)
                    else {
                        if stats.budget_reached {
                            break;
                        }
                        continue;
                    };
                    let known = known_bot_hand(&trial, view, root.action);
                    let (base_score, _) =
                        evaluate_position(&trial, view.player, strategy, &known, catalog);
                    let penalty = if trial.phase == Phase::Finished {
                        0.0
                    } else {
                        nene_placement_cost(view, root.action, strategy, catalog)
                    };
                    let s = base_score - penalty;
                    if s < worst {
                        worst = s;
                        worst_reply = Some((reply.action, reply.enemy_card));
                    }
                    replies_done += 1;
                    stats.depth = 2;
                }

                if replies_done > 0 {
                    root.score = worst;
                    if let Some((rep_act, rep_cid)) = worst_reply {
                        root.expected_reply = Some(rep_act);
                        root.expected_reply_card_id = rep_cid;
                    }
                    root.reason.push_str(&format!(
                        "；公开假设回应最差评分 {worst:.1}（{replies_done} 项）"
                    ));
                }
            }
        }
    }

    let mut all_evals: Vec<CandidateMoveEval> = roots
        .into_iter()
        .map(|item| {
            build_candidate_eval(
                item.action,
                view,
                catalog,
                &before_outcome,
                before_ranks,
                before_tiles,
                &item.after_root,
                item.score,
                item.expected_reply,
                item.expected_reply_card_id,
                item.reason,
            )
        })
        .collect();

    all_evals.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| b.score_cp.cmp(&a.score_cp))
            .then_with(|| {
                (b.own_score_delta - b.opp_score_delta)
                    .cmp(&(a.own_score_delta - a.opp_score_delta))
            })
    });

    let pass_eval = all_evals
        .iter()
        .find(|c| matches!(c.action, BotAction::Pass))
        .cloned();
    let total_evaluated = all_evals.len();
    all_evals.truncate(top_n);

    TopMovesAnalysis {
        player: view.player,
        difficulty,
        search_mode,
        seed,
        top_n,
        total_evaluated,
        candidates: all_evals,
        pass_eval,
        stats,
    }
}
