// SPDX-License-Identifier: GPL-3.0-only
//! Lightweight deterministic Information-Set Monte Carlo Tree Search (Determinized IS-MCTS)
//! operating strictly on `&BotView`.
//!
//! Design goals:
//! - Zero hidden-information leakage: opponent hands and draws are sampled exclusively from
//!   public `BotView` deductions (catalog copy limits minus opponent's visible board & discard
//!   cards, weighted toward public threat archetypes `RESPONSE_POOL` and playable ranks);
//! - 100% deterministic given `(view, catalog, opts)` via `qbt_core::Mulberry32` and stable
//!   ordered containers (never iterating over `HashMap`/`HashSet`);
//! - Strictly respects `max_nodes` (`1..=512`) so single-turn terminal response stays crisp.

use crate::eval::{assess_root, evaluate_position, known_bot_hand, nene_placement_cost};
use crate::search::{
    deduplicated_play_actions, placeholder_card_id, simulate_step, simulation_game,
};
use crate::{
    BotAction, BotCandidate, BotDecision, BotDifficulty, BotOptions, BotStats, MAX_BOT_NODES,
    MIN_BOT_NODES, RESPONSE_POOL, public_seed_from_view,
};
use qbt_core::{
    Ability, Action, BotView, CardCatalog, CardDef, CardId, EventType, Game, Mulberry32, Phase,
    Placement, Player, Rarity, Trigger, outcome_with_catalog,
};
use std::collections::BTreeMap;

/// Exploration constant tuned for sigmoid-normalized `[0, 1]` leaf values.
const UCT_EXPLORE_C: f64 = 0.75;
/// Sigmoid temperature scaling raw heuristic scores into `(0, 1)`.
const VALUE_TEMP: f64 = 24.0;
/// Maximum number of root arms focused on during IS-MCTS rollout iterations.
const IS_MCTS_ROOT_BEAM: usize = 8;
/// Maximum root actions pre-evaluated before dedicating budget to belief rollouts.
const IS_MCTS_MAX_ROOT_PRIORS: usize = 24;

#[derive(Debug, Clone)]
pub(crate) struct IsMctsArmSummary {
    pub(crate) action: BotAction,
    pub(crate) after_root: Game,
    pub(crate) prior_score: f64,
    pub(crate) final_score: f64,
    pub(crate) sim_count: usize,
    pub(crate) expected_reply: Option<BotAction>,
    pub(crate) expected_reply_card_id: Option<CardId>,
    pub(crate) reason: String,
}

#[derive(Debug, Clone)]
pub(crate) struct IsMctsOutcome {
    pub(crate) decision: BotDecision,
    pub(crate) arms: Vec<IsMctsArmSummary>,
}

/// Public-only belief pool describing plausible unseen opponent cards inferred strictly
/// from `BotView` (`board`, `discard`, and `catalog` deck copy rules).
struct BeliefPool {
    /// Deterministic weighted urn of `(CardId, remaining_copy_limit)`.
    /// Each card appears `weight` times in `weighted_ids` for fast O(1) sampling.
    weighted_ids: Vec<CardId>,
    remaining_limits: BTreeMap<CardId, u8>,
    fallback_id: CardId,
}

impl BeliefPool {
    fn from_view(view: &BotView, catalog: &CardCatalog) -> Self {
        let enemy = view.player.opponent();
        let fallback_id = placeholder_card_id(catalog);

        // Count opponent's publicly visible cards (on board + in discard pile).
        let mut seen_counts: BTreeMap<CardId, u8> = BTreeMap::new();
        for row in &view.board {
            for tile in row {
                if let Some(card) = &tile.card
                    && card.owner == enemy
                {
                    *seen_counts.entry(card.id).or_insert(0) = seen_counts
                        .get(&card.id)
                        .copied()
                        .unwrap_or(0)
                        .saturating_add(1);
                }
            }
        }
        for &id in &view.discard[enemy.index()] {
            *seen_counts.entry(id).or_insert(0) =
                seen_counts.get(&id).copied().unwrap_or(0).saturating_add(1);
        }

        // Observe enemy's highest currently open pawn rank on the public board.
        let mut max_enemy_rank = 1_u8;
        let mut enemy_has_cards = false;
        for row in &view.board {
            for tile in row {
                if tile.owner == Some(enemy) {
                    if tile.card.is_some() {
                        enemy_has_cards = true;
                    } else {
                        max_enemy_rank = max_enemy_rank.max(tile.pawns);
                    }
                }
            }
        }

        let mut remaining_limits = BTreeMap::new();
        let mut weighted_ids = Vec::new();

        for &id in catalog.playable_ids() {
            let Some(def) = catalog.get(id) else {
                continue;
            };
            let max_copies = match def.rarity {
                Rarity::Legendary => 1_u8,
                Rarity::Standard => 2_u8,
                Rarity::Token => 0_u8,
            };
            let seen = seen_counts.get(&id).copied().unwrap_or(0);
            let remaining = max_copies.saturating_sub(seen);
            if remaining == 0 {
                continue;
            }
            remaining_limits.insert(id, remaining);

            // Weight plausible playable threats higher (still 100% public catalog knowledge).
            let mut weight = 1_usize;
            if RESPONSE_POOL.contains(&id) {
                weight += 3;
            }
            if def.placement == Placement::Replace {
                if enemy_has_cards {
                    weight += 1;
                }
            } else if def.cost <= max_enemy_rank {
                weight += 1;
            }
            for _ in 0..weight {
                weighted_ids.push(id);
            }
        }

        Self {
            weighted_ids,
            remaining_limits,
            fallback_id,
        }
    }

    /// Deterministically draw `count` cards without exceeding remaining public copy limits.
    fn sample_cards(&self, count: usize, rng: &mut Mulberry32) -> Vec<CardId> {
        if count == 0 {
            return Vec::new();
        }
        if self.weighted_ids.is_empty() {
            return vec![self.fallback_id; count];
        }

        let mut used: BTreeMap<CardId, u8> = BTreeMap::new();
        let mut out = Vec::with_capacity(count);
        let max_attempts = count.saturating_mul(6).max(16);

        for _ in 0..max_attempts {
            if out.len() >= count {
                break;
            }
            let idx = (rng.next_u32() as usize) % self.weighted_ids.len();
            let id = self.weighted_ids[idx];
            let limit = self.remaining_limits.get(&id).copied().unwrap_or(0);
            let already = used.get(&id).copied().unwrap_or(0);
            if already < limit {
                used.insert(id, already + 1);
                out.push(id);
            }
        }

        // Deterministic fill if urn collisions didn't finish `count`.
        if out.len() < count {
            for (&id, &limit) in &self.remaining_limits {
                let mut already = used.get(&id).copied().unwrap_or(0);
                while already < limit && out.len() < count {
                    already += 1;
                    used.insert(id, already);
                    out.push(id);
                }
                if out.len() >= count {
                    break;
                }
            }
        }
        while out.len() < count {
            out.push(self.fallback_id);
        }
        out
    }
}

fn sigmoid(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

fn static_ability_threat(def: &CardDef) -> f64 {
    let mut bonus = 0.0_f64;
    if def.placement == Placement::Replace {
        bonus += 1.5;
    }
    for ability in &def.abilities {
        match ability {
            Ability::Aura { amount, .. } => bonus += (*amount).abs() as f64 * 0.8,
            Ability::Dynamic { amount, .. } => bonus += (*amount).abs() as f64 * 0.9,
            Ability::Threshold { actions, .. } => bonus += (actions.len() as f64) * 0.5,
            Ability::Triggered {
                timing, actions, ..
            } => {
                let mult = if *timing == Trigger::OnPlay { 1.1 } else { 0.5 };
                for action in actions {
                    match action {
                        Action::Destroy { .. } => bonus += 3.0 * mult,
                        Action::Power { .. } => bonus += 1.4 * mult,
                        Action::Spawn { .. } => bonus += 2.2 * mult,
                        Action::AddToHand { cards } => bonus += (cards.len() as f64) * 0.7 * mult,
                    }
                }
            }
        }
    }
    bonus
}

/// Fast zero-simulation rollout policy choosing one legal action in a determinized world.
/// Uses static card/position priors plus deterministic ε-greedy exploration (`15%` random).
fn pick_rollout_action(
    game: &Game,
    catalog: &CardCatalog,
    rng: &mut Mulberry32,
) -> (BotAction, Option<CardId>) {
    let player = game.turn;
    // If consecutive PASS immediately wins the match in this world, always lock it.
    if game.passes == 1 && outcome_with_catalog(game, catalog).winner == Some(player) {
        return (BotAction::Pass, None);
    }

    let plays = deduplicated_play_actions(game, catalog, false);
    if plays.is_empty() {
        return (BotAction::Pass, None);
    }

    let hand = &game.hands[player.index()];
    // 15% uniform exploration across legal plays + PASS.
    if rng.next_f64() < 0.15 {
        let pick_idx = (rng.next_u32() as usize) % plays.len();
        let act = plays[pick_idx];
        let card_id = match act {
            BotAction::Play(m) => hand.get(m.hand_index).copied(),
            BotAction::Pass => None,
        };
        return (act, card_id);
    }

    let mut best_action = plays[0];
    let mut best_card_id = None;
    let mut best_prio = f64::NEG_INFINITY;

    for &act in &plays {
        let BotAction::Play(m) = act else {
            continue;
        };
        let Some(&card_id) = hand.get(m.hand_index) else {
            continue;
        };
        let Some(def) = catalog.get(card_id) else {
            continue;
        };
        let advance = if player == Player::P1 {
            m.col
        } else {
            4 - m.col
        } as f64;
        let jitter = rng.next_f64() * 0.6;
        let prio = (def.power as f64) * 1.8
            + (def.influence.len() as f64) * 0.55
            + advance * 0.35
            + static_ability_threat(def)
            + jitter;
        if prio > best_prio {
            best_prio = prio;
            best_action = act;
            best_card_id = Some(card_id);
        }
    }

    (best_action, best_card_id)
}

/// Extract publicly observable generated card IDs added to `enemy`'s hand during root simulation.
fn publicly_generated_enemy_cards(after_root: &Game, enemy: Player) -> Vec<CardId> {
    let mut out = Vec::new();
    for ev in &after_root.events {
        if ev.kind == EventType::CardAddedToHand
            && ev.player == Some(enemy)
            && ev.reason.as_deref() == Some("generated")
            && let Some(id) = ev.card_id
        {
            out.push(id);
        }
    }
    out
}

/// Build a determinized simulation world for `after_root` by sampling unknown enemy cards
/// from `belief` while preserving any publicly generated enemy cards.
fn determinize_after_root(
    after_root: &Game,
    view: &BotView,
    belief: &BeliefPool,
    rng: &mut Mulberry32,
) -> Game {
    let enemy = view.player.opponent();
    let mut world = after_root.clone();

    let total_enemy_hand = world.hands[enemy.index()].len();
    let generated = publicly_generated_enemy_cards(after_root, enemy);
    let unknown_count = total_enemy_hand.saturating_sub(generated.len());
    let mut sampled_hand = belief.sample_cards(unknown_count, rng);
    sampled_hand.extend(generated);
    sampled_hand.truncate(total_enemy_hand);
    world.hands[enemy.index()] = sampled_hand;

    if view.deck_counts[enemy.index()] > 0 {
        let draw_slots = view.deck_counts[enemy.index()].min(2);
        world.decks[enemy.index()] = belief.sample_cards(draw_slots, rng);
    }

    world
}

struct RootArm {
    action: BotAction,
    after_root: Game,
    prior_score: f64,
    prior_reason: String,
    visits: u32,
    value_sum: f64,
    sim_count: usize,
    raw_score_sum: f64,
    worst_score: f64,
    /// Worst (lowest for us) observed opponent ply-2 reply across determinized worlds.
    worst_reply: Option<(BotAction, Option<CardId>, f64)>,
}

impl RootArm {
    fn final_score(&self) -> f64 {
        if self.sim_count == 0 {
            self.prior_score
        } else {
            let mean = self.raw_score_sum / (self.sim_count as f64);
            // Blend expected value across belief worlds (80%) with worst-world safety (20%).
            0.80 * mean + 0.20 * self.worst_score
        }
    }

    fn mean_score(&self) -> f64 {
        if self.sim_count == 0 {
            self.prior_score
        } else {
            self.raw_score_sum / (self.sim_count as f64)
        }
    }
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// Core Determinized IS-MCTS search returning both the final `BotDecision` and full
/// per-root arm summaries (reused by `analyze_top_moves` under `SearchMode::IsMcts`).
pub(crate) fn run_is_mcts(
    view: &BotView,
    catalog: &CardCatalog,
    opts: BotOptions,
    min_beam_width: usize,
) -> IsMctsOutcome {
    let difficulty = opts.difficulty;
    let strategy = opts.strategy;
    let seed = opts.seed.unwrap_or_else(|| public_seed_from_view(view));
    let max_nodes = opts
        .max_nodes
        .unwrap_or_else(|| difficulty.default_max_nodes())
        .clamp(MIN_BOT_NODES, MAX_BOT_NODES);

    let initial = simulation_game(view, catalog);
    let mut rng = Mulberry32::new(seed);
    let placements = deduplicated_play_actions(&initial, catalog, false);
    let placements_empty = placements.is_empty();
    let closes_win =
        view.passes == 1 && outcome_with_catalog(&initial, catalog).winner == Some(view.player);

    let mut stats = BotStats {
        nodes: 0,
        max_nodes,
        rejected: 0,
        depth: 0,
        budget_reached: false,
        resolution_failures: 0,
        exhausted: false,
    };

    // Fast path: if consecutive PASS immediately locks a win and we only need the decision
    // (min_beam_width == 0), return right away cleanly.
    let mut moves = placements;
    rng.shuffle(&mut moves);

    let root_cap = if min_beam_width > 0 {
        (max_nodes / 2)
            .max(min_beam_width.saturating_add(1))
            .min(max_nodes)
    } else {
        (max_nodes / 3).clamp(1, IS_MCTS_MAX_ROOT_PRIORS)
    };

    let mut ordered = Vec::with_capacity(moves.len() + 1);
    if root_cap == 1 && !closes_win {
        ordered.extend(moves);
        ordered.push(BotAction::Pass);
    } else {
        ordered.push(BotAction::Pass);
        ordered.extend(moves);
    }

    let mut arms: Vec<RootArm> = Vec::new();
    for &action in ordered.iter().take(root_cap) {
        let Some(trial) = simulate_step(&initial, action, catalog, &mut stats) else {
            if stats.budget_reached {
                break;
            }
            continue;
        };
        let (prior_score, prior_reason) = assess_root(&trial, view, action, strategy, catalog);
        stats.depth = stats.depth.max(1);
        arms.push(RootArm {
            action,
            after_root: trial,
            prior_score,
            prior_reason,
            visits: 1,
            value_sum: sigmoid(prior_score / VALUE_TEMP),
            sim_count: 0,
            raw_score_sum: 0.0,
            worst_score: f64::INFINITY,
            worst_reply: None,
        });
    }
    if ordered.len() > root_cap {
        stats.budget_reached = true;
    }

    // Sort root arms descending by 1-ply prior so UCT focuses on the strongest beam.
    arms.sort_by(|a, b| b.prior_score.total_cmp(&a.prior_score));

    // Only run determinized belief rollouts when budget remains and the top arm didn't
    // already close a guaranteed win (unless caller requested multi-PV expansion).
    let run_rollouts =
        !arms.is_empty() && stats.nodes < max_nodes && !(closes_win && min_beam_width == 0);

    if run_rollouts {
        let belief = BeliefPool::from_view(view, catalog);
        let beam_len = arms.len().min(IS_MCTS_ROOT_BEAM.max(min_beam_width));
        let ply3_enabled = difficulty == BotDifficulty::Hard;
        let mut total_visits: u32 = arms.iter().take(beam_len).map(|a| a.visits).sum();

        // Cap total iterations cleanly even if finished arms consume 0 nodes.
        let max_iters = max_nodes.saturating_mul(2);
        for _ in 0..max_iters {
            if stats.nodes >= max_nodes {
                stats.budget_reached = true;
                break;
            }

            // Pick best non-finished arm by UCB1 (or stop if every arm in beam is terminal).
            let mut chosen_idx: Option<usize> = None;
            let mut best_ucb = f64::NEG_INFINITY;
            let ln_total = (total_visits.max(1) as f64).ln();

            for (idx, arm) in arms.iter().enumerate().take(beam_len) {
                if arm.after_root.phase == Phase::Finished {
                    continue;
                }
                let q = arm.value_sum / (arm.visits as f64);
                let explore = UCT_EXPLORE_C * (ln_total / (arm.visits as f64)).sqrt();
                let ucb = q + explore;
                if ucb > best_ucb {
                    best_ucb = ucb;
                    chosen_idx = Some(idx);
                }
            }

            let Some(arm_idx) = chosen_idx else {
                break;
            };

            let arm_action = arms[arm_idx].action;
            let world = determinize_after_root(&arms[arm_idx].after_root, view, &belief, &mut rng);

            // Ply 2: opponent response in this determinized world.
            let (enemy_action, enemy_card_id) = pick_rollout_action(&world, catalog, &mut rng);
            let Some(after_enemy) = simulate_step(&world, enemy_action, catalog, &mut stats) else {
                if stats.budget_reached {
                    break;
                }
                // Rejected reply (e.g. unstable aura) — skip this sample cleanly.
                continue;
            };
            stats.depth = stats.depth.max(2);

            // Ply 3 (optional on Hard when budget permits): our follow-up using our known hand.
            let leaf =
                if ply3_enabled && after_enemy.phase == Phase::Playing && stats.nodes < max_nodes {
                    let mut own_world = after_enemy.clone();
                    // Ensure we only play from our known hand + publicly generated cards, never placeholder draw.
                    own_world.hands[view.player.index()] =
                        known_bot_hand(&after_enemy, view, arm_action);
                    let (own_reply, _) = pick_rollout_action(&own_world, catalog, &mut rng);
                    match simulate_step(&own_world, own_reply, catalog, &mut stats) {
                        Some(after_own) => {
                            stats.depth = stats.depth.max(3);
                            after_own
                        }
                        None => after_enemy,
                    }
                } else {
                    after_enemy
                };

            let known = known_bot_hand(&leaf, view, arm_action);
            let (base_score, _) = evaluate_position(&leaf, view.player, strategy, &known, catalog);
            let penalty = if leaf.phase == Phase::Finished {
                0.0
            } else {
                nene_placement_cost(view, arm_action, strategy, catalog)
            };
            let leaf_score = base_score - penalty;

            let arm = &mut arms[arm_idx];
            arm.visits += 1;
            arm.value_sum += sigmoid(leaf_score / VALUE_TEMP);
            arm.sim_count += 1;
            arm.raw_score_sum += leaf_score;
            if leaf_score < arm.worst_score {
                arm.worst_score = leaf_score;
                arm.worst_reply = Some((enemy_action, enemy_card_id, leaf_score));
            }
            total_visits += 1;
        }
    }

    // Build summaries sorted by final robust IS-MCTS score descending.
    let mut summaries: Vec<IsMctsArmSummary> = arms
        .into_iter()
        .map(|arm| {
            let final_score = arm.final_score();
            let mean_score = arm.mean_score();
            let worst_score = if arm.sim_count > 0 {
                arm.worst_score
            } else {
                arm.prior_score
            };
            let (expected_reply, expected_reply_card_id) = match arm.worst_reply {
                Some((act, cid, _)) => (Some(act), cid),
                None => (None, None),
            };
            let reason = if arm.sim_count > 0 {
                format!(
                    "IS-MCTS({} 组信念采样) 均值 {mean_score:.1} / 保底 {worst_score:.1} · {}",
                    arm.sim_count, arm.prior_reason
                )
            } else {
                arm.prior_reason
            };
            IsMctsArmSummary {
                action: arm.action,
                after_root: arm.after_root,
                prior_score: arm.prior_score,
                final_score,
                sim_count: arm.sim_count,
                expected_reply,
                expected_reply_card_id,
                reason,
            }
        })
        .collect();

    summaries.sort_by(|a, b| {
        b.final_score
            .total_cmp(&a.final_score)
            .then_with(|| b.sim_count.cmp(&a.sim_count))
            .then_with(|| b.prior_score.total_cmp(&a.prior_score))
    });

    let has_play_candidate = summaries
        .iter()
        .any(|s| matches!(s.action, BotAction::Play(_)));

    let (chosen_action, chosen_score, chosen_reason) = summaries
        .first()
        .map(|s| (s.action, s.final_score, s.reason.clone()))
        .unwrap_or_else(|| (BotAction::Pass, 0.0, "没有可结算落子，PASS".into()));

    stats.exhausted = matches!(chosen_action, BotAction::Pass)
        && !placements_empty
        && !closes_win
        && !has_play_candidate;

    let final_reason = match chosen_action {
        BotAction::Play(_) => chosen_reason,
        BotAction::Pass => {
            if placements_empty {
                "当前手牌无合法出牌，PASS".into()
            } else if closes_win {
                "连续 PASS 可以锁定胜局".into()
            } else if has_play_candidate {
                format!("评估选择 PASS · {chosen_reason}")
            } else if stats.budget_reached {
                "预算内未找到可结算出牌，PASS".into()
            } else {
                "候选出牌无法结算，PASS".into()
            }
        }
    };

    let candidates = if opts.explain {
        Some(
            summaries
                .iter()
                .map(|s| BotCandidate {
                    action: s.action,
                    score: round3(s.final_score),
                    immediate: s.prior_score,
                    replies: s.sim_count,
                    reason: s.reason.clone(),
                })
                .collect(),
        )
    } else {
        None
    };

    let decision = BotDecision {
        action: chosen_action,
        score: chosen_score,
        reason: final_reason,
        difficulty,
        seed,
        strategy,
        stats,
        candidates,
    };

    IsMctsOutcome {
        decision,
        arms: summaries,
    }
}

/// Entry point invoked by `decide_with_catalog` when `opts.search_mode == SearchMode::IsMcts`.
pub(crate) fn search_is_mcts(
    view: &BotView,
    catalog: &CardCatalog,
    opts: BotOptions,
) -> BotDecision {
    run_is_mcts(view, catalog, opts, 0).decision
}
