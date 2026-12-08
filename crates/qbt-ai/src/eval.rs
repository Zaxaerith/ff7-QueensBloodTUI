// SPDX-License-Identifier: GPL-3.0-only
//! Heuristic position evaluation aligned with FF7QueensBloodClassic `bot.ts` and `bot-strategy.ts`.

use crate::BotAction;
use crate::strategy::{BotStrategy, strategy_score};
use qbt_core::{
    BotView, CardCatalog, CardId, EventType, Game, Phase, Player, outcome_with_catalog,
};

/// Reconstruct the Bot's known hand after applying `action` during search:
/// starts from `view.own_hand` (removing the played card if any) and appends only
/// publicly observable `generated` cards added to the Bot's hand, ignoring placeholder draws.
pub(crate) fn known_bot_hand(game: &Game, view: &BotView, action: BotAction) -> Vec<CardId> {
    let mut hand = view.own_hand.clone();
    if let BotAction::Play(m) = action
        && m.hand_index < hand.len()
    {
        hand.remove(m.hand_index);
    }
    for ev in &game.events {
        if ev.kind == EventType::CardAddedToHand
            && ev.player == Some(view.player)
            && ev.reason.as_deref() == Some("generated")
            && let Some(card_id) = ev.card_id
        {
            hand.push(card_id);
        }
    }
    hand
}

/// Rank-cost preference penalty for `BotStrategy::Nene` matching `nenePlacementCost` in `bot.ts`.
pub(crate) fn nene_placement_cost(
    view: &BotView,
    action: BotAction,
    strategy: BotStrategy,
    catalog: &CardCatalog,
) -> f64 {
    if strategy != BotStrategy::Nene {
        return 0.0;
    }
    match action {
        BotAction::Play(m) => {
            let cost = view
                .own_hand
                .get(m.hand_index)
                .and_then(|&id| catalog.get(id))
                .map(|def| def.cost)
                .unwrap_or(1);
            f64::from(cost.saturating_sub(1)) * 0.6
        }
        BotAction::Pass => 0.0,
    }
}

/// Evaluate a simulated `Game` position from `player`'s perspective using only
/// public board, score, hand-count, and `known_hand` strategy information.
pub(crate) fn evaluate_position(
    game: &Game,
    player: Player,
    strategy: BotStrategy,
    known_hand: &[CardId],
    catalog: &CardCatalog,
) -> (f64, String) {
    let enemy = player.opponent();
    let res = outcome_with_catalog(game, catalog);
    let margin_i64 = res.scores[player.index()] - res.scores[enemy.index()];
    let margin = margin_i64 as f64;

    if game.phase == Phase::Finished {
        let sign = if margin_i64 > 0 {
            1.0
        } else if margin_i64 < 0 {
            -1.0
        } else {
            0.0
        };
        return (
            sign * 1_000_000.0 + margin,
            format!("终局有效分差 {margin_i64}"),
        );
    }

    let mut territory = 0.0;
    for row in &game.board {
        for (col, tile) in row.iter().enumerate() {
            let Some(owner) = tile.owner else {
                continue;
            };
            let advance = if owner == Player::P1 { col } else { 4 - col } as f64;
            // A placed card still controls its tile. Extra pawn ranks only help on open tiles.
            let val = 1.0 + (tile.pawns.max(1) as f64) * 0.4 + advance * 0.25;
            if owner == player {
                territory += val;
            } else {
                territory -= val;
            }
        }
    }

    let power_i64: i64 = res
        .rows
        .iter()
        .map(|r| r[player.index()] - r[enemy.index()])
        .sum();
    let power = power_i64 as f64;
    let resources = (game.hands[player.index()].len() as isize
        - game.hands[enemy.index()].len() as isize) as f64;
    let tactic = strategy_score(game, player, strategy, known_hand, catalog);

    let score = margin * 5.0 + power * 0.8 + territory * 2.0 + resources * 0.35 + tactic;
    let mut reason =
        format!("有效分差 {margin_i64}，行力量差 {power_i64}，领地/空格等级/纵深差 {territory:.1}");
    if strategy != BotStrategy::Neutral {
        reason.push_str(&format!("; strategy={} {tactic:.1}", strategy.as_str()));
    }
    (score, reason)
}

/// Evaluate a root action, subtracting the small card-conservation cost (`card.power * 0.12`)
/// and Nene's rank cost when the match is not yet finished.
pub(crate) fn assess_root(
    game: &Game,
    view: &BotView,
    action: BotAction,
    strategy: BotStrategy,
    catalog: &CardCatalog,
) -> (f64, String) {
    let known = known_bot_hand(game, view, action);
    let (base_score, reason) = evaluate_position(game, view.player, strategy, &known, catalog);
    if game.phase == Phase::Finished {
        return (base_score, reason);
    }
    let power_cost = match action {
        BotAction::Play(m) => view
            .own_hand
            .get(m.hand_index)
            .and_then(|&id| catalog.get(id))
            .map(|def| (def.power as f64) * 0.12)
            .unwrap_or(0.0),
        BotAction::Pass => 0.0,
    };
    let cost = power_cost + nene_placement_cost(view, action, strategy, catalog);
    (base_score - cost, reason)
}
