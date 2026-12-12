// SPDX-License-Identifier: GPL-3.0-only
//! Fair search engine (`Easy`, `Normal`, `Hard` 2-ply worst-case public reply minimax)
//! operating exclusively on `&BotView`.

use crate::eval::{assess_root, evaluate_position, known_bot_hand, nene_placement_cost};
use crate::strategy::BotStrategy;
use crate::{
    BotAction, BotCandidate, BotDecision, BotDifficulty, BotOptions, BotStats, HARD_BEAM_WIDTH,
    HARD_MAX_ROOT_NODES, MAX_BOT_NODES, MIN_BOT_NODES, RESPONSE_POOL, public_seed_from_view,
};
use qbt_core::{
    BotView, CardCatalog, CardId, EngineError, EventType, Game, Mulberry32, Phase, Player,
    legal_moves_with_catalog, outcome_with_catalog, pass_with_catalog, play_with_catalog,
};
use std::collections::HashSet;

pub(crate) fn placeholder_card_id(catalog: &CardCatalog) -> CardId {
    if catalog.contains(1) {
        1
    } else {
        catalog.playable_ids().first().copied().unwrap_or(1)
    }
}

/// Construct a sandboxed simulation `Game` from strictly public `BotView` state.
/// Opposing hand cards and non-empty decks use inert placeholders solely to preserve
/// card counts and turn-draw eligibility.
pub(crate) fn simulation_game(view: &BotView, catalog: &CardCatalog) -> Game {
    let placeholder = placeholder_card_id(catalog);
    let mut hands = [Vec::new(), Vec::new()];
    hands[view.player.index()] = view.own_hand.clone();
    hands[view.player.opponent().index()] = vec![placeholder; view.enemy_hand_count];
    let decks: [Vec<CardId>; 2] = [
        if view.deck_counts[0] > 0 {
            vec![placeholder]
        } else {
            Vec::new()
        },
        if view.deck_counts[1] > 0 {
            vec![placeholder]
        } else {
            Vec::new()
        },
    ];
    Game {
        rules_version: view.rules_version,
        board: view.board.clone(),
        hands,
        decks,
        discard: view.discard.clone(),
        mulligan_done: [true, true],
        phase: Phase::Playing,
        turn: view.player,
        passes: view.passes,
        history: Vec::new(),
        events: Vec::new(),
        next_instance_id: view.next_instance_id,
        seed: 0,
        no_turn_draw: view.no_turn_draw,
    }
}

pub(crate) fn is_resolution_failure(err: &EngineError) -> bool {
    matches!(
        err,
        EngineError::UnstableAura
            | EngineError::StabilizationFailed
            | EngineError::ResolutionLimitExceeded
            | EngineError::PowerOverflow
    )
}

/// Deduplicated legal play actions for `game.turn` (deduplicated by `(card_id, row, col)`).
pub(crate) fn deduplicated_play_actions(
    game: &Game,
    catalog: &CardCatalog,
    only_first: bool,
) -> Vec<BotAction> {
    let mut seen = HashSet::new();
    let mut actions = Vec::new();
    let hand = &game.hands[game.turn.index()];
    for m in legal_moves_with_catalog(game, game.turn, catalog) {
        if only_first && m.hand_index != 0 {
            continue;
        }
        let Some(&card_id) = hand.get(m.hand_index) else {
            continue;
        };
        if seen.insert((card_id, m.row, m.col)) {
            actions.push(BotAction::Play(m));
        }
    }
    actions
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ReplyHypothesis {
    /// `None` represents a `Pass` reply on `root.game`; `Some(id)` puts `id` at
    /// `enemy` hand index `0` with placeholders filling the remaining slots.
    pub(crate) enemy_card: Option<CardId>,
    pub(crate) action: BotAction,
}

/// Materialize the sandboxed `Game` state for a single `ReplyHypothesis`.
pub(crate) fn apply_reply_hypothesis(
    root_game: &Game,
    reply: ReplyHypothesis,
    enemy: Player,
    placeholder: CardId,
) -> Game {
    match reply.enemy_card {
        Some(card_id) => {
            let mut hyp = root_game.clone();
            let len = hyp.hands[enemy.index()].len();
            let mut hyp_hand = vec![placeholder; len];
            if !hyp_hand.is_empty() {
                hyp_hand[0] = card_id;
            }
            hyp.hands[enemy.index()] = hyp_hand;
            hyp
        }
        None => root_game.clone(),
    }
}

/// Build the public opponent reply queue for 2-ply Hard search and replay analysis:
/// - Always keeps opponent `Pass` at index 0;
/// - Uses `RESPONSE_POOL` whenever the opponent had >=1 card or drew a card after our move;
/// - Always adds publicly observable `generated` cards added to the opponent's hand by our move;
/// - Deterministically shuffles the play hypotheses with `Mulberry32(reply_seed)`.
pub(crate) fn bot_reply_hypotheses(
    after_root: &Game,
    view: &BotView,
    catalog: &CardCatalog,
    reply_seed: u32,
) -> Vec<ReplyHypothesis> {
    let enemy = view.player.opponent();
    let mut replies = vec![ReplyHypothesis {
        enemy_card: None,
        action: BotAction::Pass,
    }];

    let enemy_hand_len = after_root.hands[enemy.index()].len();
    if enemy_hand_len == 0 {
        return replies;
    }

    let mut drew = false;
    let mut generated = Vec::new();
    for ev in &after_root.events {
        if ev.kind == EventType::CardAddedToHand && ev.player == Some(enemy) {
            match ev.reason.as_deref() {
                Some("draw") => drew = true,
                Some("generated") => {
                    if let Some(card_id) = ev.card_id {
                        generated.push(card_id);
                    }
                }
                _ => {}
            }
        }
    }

    let mut pool = Vec::new();
    let mut seen_pool = HashSet::new();
    if view.enemy_hand_count > 0 || drew {
        for id in RESPONSE_POOL {
            if catalog.contains(id) && seen_pool.insert(id) {
                pool.push(id);
            }
        }
    }
    for id in generated {
        if catalog.contains(id) && seen_pool.insert(id) {
            pool.push(id);
        }
    }

    let placeholder = placeholder_card_id(catalog);
    for id in pool {
        let mut hypothesis = after_root.clone();
        let mut hyp_hand = vec![placeholder; enemy_hand_len];
        hyp_hand[0] = id;
        hypothesis.hands[enemy.index()] = hyp_hand;
        for action in deduplicated_play_actions(&hypothesis, catalog, true) {
            replies.push(ReplyHypothesis {
                enemy_card: Some(id),
                action,
            });
        }
    }

    if replies.len() > 2 {
        let mut reply_rng = Mulberry32::new(reply_seed);
        reply_rng.shuffle(&mut replies[1..]);
    }
    replies
}

pub(crate) fn simulate_step(
    game: &Game,
    action: BotAction,
    catalog: &CardCatalog,
    stats: &mut BotStats,
) -> Option<Game> {
    if stats.nodes >= stats.max_nodes {
        stats.budget_reached = true;
        return None;
    }
    stats.nodes += 1;

    let mut trial = game.clone();
    let player = trial.turn;
    let res = match action {
        BotAction::Pass => pass_with_catalog(&mut trial, player, catalog),
        BotAction::Play(m) => {
            play_with_catalog(&mut trial, player, m.hand_index, m.row, m.col, catalog)
        }
    };
    match res {
        Ok(()) => Some(trial),
        Err(err) => {
            stats.rejected += 1;
            if is_resolution_failure(&err) {
                stats.resolution_failures += 1;
            }
            None
        }
    }
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

struct SearchContext {
    difficulty: BotDifficulty,
    seed: u32,
    strategy: BotStrategy,
    explain: bool,
    placements_empty: bool,
    closes_win: bool,
    stats: BotStats,
    candidates: Vec<BotCandidate>,
}

impl SearchContext {
    fn finish(mut self, chosen: BotCandidate) -> BotDecision {
        let has_play_candidate = self
            .candidates
            .iter()
            .any(|c| matches!(c.action, BotAction::Play(_)));
        self.stats.exhausted = matches!(chosen.action, BotAction::Pass)
            && !self.placements_empty
            && !self.closes_win
            && !has_play_candidate;

        let reason = match chosen.action {
            BotAction::Play(_) => chosen.reason,
            BotAction::Pass => {
                if self.placements_empty {
                    "当前手牌无合法出牌，PASS".into()
                } else if self.closes_win {
                    "连续 PASS 可以锁定胜局".into()
                } else if has_play_candidate {
                    format!("评估选择 PASS · {}", chosen.reason)
                } else if self.stats.budget_reached {
                    "预算内未找到可结算出牌，PASS".into()
                } else {
                    "候选出牌无法结算，PASS".into()
                }
            }
        };

        let explained = if self.explain {
            Some(
                self.candidates
                    .into_iter()
                    .map(|mut c| {
                        c.score = round3(c.score);
                        c
                    })
                    .collect(),
            )
        } else {
            None
        };

        BotDecision {
            action: chosen.action,
            score: chosen.score,
            reason,
            difficulty: self.difficulty,
            seed: self.seed,
            strategy: self.strategy,
            stats: self.stats,
            candidates: explained,
        }
    }
}

struct RootEntry {
    game: Game,
    candidate_idx: usize,
}

/// Core fair search routine executing `Easy`, `Normal`, or `Hard` strictly from `&BotView`.
pub(crate) fn search_with_catalog(
    view: &BotView,
    catalog: &CardCatalog,
    opts: BotOptions,
) -> BotDecision {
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

    let mut ctx = SearchContext {
        difficulty,
        seed,
        strategy,
        explain: opts.explain,
        placements_empty,
        closes_win,
        stats: BotStats {
            nodes: 0,
            max_nodes,
            rejected: 0,
            depth: 0,
            budget_reached: false,
            resolution_failures: 0,
            exhausted: false,
        },
        candidates: Vec::new(),
    };

    if difficulty == BotDifficulty::Easy {
        let mut ordered = if closes_win {
            vec![BotAction::Pass]
        } else {
            let mut shuffled = placements;
            rng.shuffle(&mut shuffled);
            shuffled.push(BotAction::Pass);
            shuffled
        };

        let sample_limit = if strategy == BotStrategy::Neutral || closes_win {
            ordered.len()
        } else {
            4.min(max_nodes).min(ordered.len())
        };

        for action in ordered.drain(..sample_limit) {
            let Some(trial) = simulate_step(&initial, action, catalog, &mut ctx.stats) else {
                if ctx.stats.budget_reached {
                    break;
                }
                continue;
            };
            ctx.stats.depth = 1;
            let (score, reason) = if strategy == BotStrategy::Neutral {
                (
                    0.0,
                    "固定种子随机合法行动（已通过共享引擎模拟）".to_string(),
                )
            } else {
                assess_root(&trial, view, action, strategy, catalog)
            };
            let candidate = BotCandidate {
                action,
                score,
                immediate: score,
                replies: 0,
                reason,
            };
            ctx.candidates.push(candidate.clone());
            if strategy == BotStrategy::Neutral || closes_win {
                return ctx.finish(candidate);
            }
        }

        if !ctx.candidates.is_empty() {
            ctx.candidates.sort_by(|a, b| b.score.total_cmp(&a.score));
            let chosen = ctx.candidates[0].clone();
            return ctx.finish(chosen);
        }

        let fallback = BotCandidate {
            action: BotAction::Pass,
            score: 0.0,
            immediate: 0.0,
            replies: 0,
            reason: "预算内未找到可结算落子，PASS".into(),
        };
        return ctx.finish(fallback);
    }

    let root_limit = match difficulty {
        BotDifficulty::Hard => (max_nodes / 3).clamp(1, HARD_MAX_ROOT_NODES),
        BotDifficulty::Normal | BotDifficulty::Easy => max_nodes,
    };

    let mut moves = placements;
    rng.shuffle(&mut moves);
    let mut ordered = Vec::with_capacity(moves.len() + 1);
    if root_limit == 1 && !closes_win {
        ordered.extend(moves);
        ordered.push(BotAction::Pass);
    } else {
        ordered.push(BotAction::Pass);
        ordered.extend(moves);
    }

    let mut roots: Vec<RootEntry> = Vec::new();
    for &action in ordered.iter().take(root_limit) {
        let Some(trial) = simulate_step(&initial, action, catalog, &mut ctx.stats) else {
            continue;
        };
        let (score, reason) = assess_root(&trial, view, action, strategy, catalog);
        let candidate_idx = ctx.candidates.len();
        ctx.candidates.push(BotCandidate {
            action,
            score,
            immediate: score,
            replies: 0,
            reason,
        });
        roots.push(RootEntry {
            game: trial,
            candidate_idx,
        });
        ctx.stats.depth = 1;
    }
    if ordered.len() > root_limit {
        ctx.stats.budget_reached = true;
    }

    roots.sort_by(|a, b| {
        ctx.candidates[b.candidate_idx]
            .score
            .total_cmp(&ctx.candidates[a.candidate_idx].score)
    });

    if difficulty == BotDifficulty::Hard {
        let beam_len = roots.len().min(HARD_BEAM_WIDTH);
        let quota = max_nodes.saturating_sub(ctx.stats.nodes) / beam_len.max(1);
        let mut explored: Vec<usize> = Vec::new();
        let enemy = view.player.opponent();
        let placeholder = placeholder_card_id(catalog);

        for root in roots.iter().take(beam_len) {
            if root.game.phase == Phase::Finished {
                explored.push(root.candidate_idx);
                continue;
            }
            if quota < 1 {
                break;
            }
            let reply_seed = rng.next_u32();
            let queue = bot_reply_hypotheses(&root.game, view, catalog, reply_seed);
            let mut worst = f64::INFINITY;
            let cand_action = ctx.candidates[root.candidate_idx].action;

            for (used, reply) in queue.into_iter().enumerate() {
                if used >= quota {
                    ctx.stats.budget_reached = true;
                    break;
                }

                let reply_game = apply_reply_hypothesis(&root.game, reply, enemy, placeholder);

                let Some(trial) = simulate_step(&reply_game, reply.action, catalog, &mut ctx.stats)
                else {
                    continue;
                };
                let known = known_bot_hand(&trial, view, cand_action);
                let (base_score, _) =
                    evaluate_position(&trial, view.player, strategy, &known, catalog);
                let penalty = if trial.phase == Phase::Finished {
                    0.0
                } else {
                    nene_placement_cost(view, cand_action, strategy, catalog)
                };
                worst = worst.min(base_score - penalty);
                ctx.candidates[root.candidate_idx].replies += 1;
                ctx.stats.depth = 2;
            }

            let cand = &mut ctx.candidates[root.candidate_idx];
            if cand.replies > 0 {
                cand.score = worst;
                cand.reason.push_str(&format!(
                    "；公开假设回应最差评分 {worst:.1}（{} 项）",
                    cand.replies
                ));
                explored.push(root.candidate_idx);
            }
        }

        if !explored.is_empty() {
            explored.sort_by(|&a, &b| ctx.candidates[b].score.total_cmp(&ctx.candidates[a].score));
            let chosen = ctx.candidates[explored[0]].clone();
            return ctx.finish(chosen);
        }
    }

    let chosen = roots
        .first()
        .map(|r| ctx.candidates[r.candidate_idx].clone())
        .unwrap_or_else(|| BotCandidate {
            action: BotAction::Pass,
            score: 0.0,
            immediate: 0.0,
            replies: 0,
            reason: "没有可结算落子，PASS".into(),
        });

    ctx.finish(chosen)
}
