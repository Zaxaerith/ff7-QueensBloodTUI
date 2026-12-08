// SPDX-License-Identifier: GPL-3.0-only
//! Strict AI observation boundary: physically excludes opposing hand IDs, deck order, and RNG seed.

use crate::card::CardId;
use crate::engine::{COLS, Game, InstanceId, Player, ROWS, RulesVersion, Tile};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotView {
    pub player: Player,
    pub board: [[Tile; COLS]; ROWS],
    pub own_hand: Vec<CardId>,
    pub enemy_hand_count: usize,
    pub deck_counts: [usize; 2],
    pub discard: [Vec<CardId>; 2],
    pub passes: u8,
    pub next_instance_id: InstanceId,
    pub rules_version: RulesVersion,
    pub no_turn_draw: bool,
}

pub fn observe_game(game: &Game, player: Player) -> BotView {
    let idx = player.index();
    let enemy = player.opponent().index();
    BotView {
        player,
        board: game.board.clone(),
        own_hand: game.hands[idx].clone(),
        enemy_hand_count: game.hands[enemy].len(),
        deck_counts: [game.decks[0].len(), game.decks[1].len()],
        discard: game.discard.clone(),
        passes: game.passes,
        next_instance_id: game.next_instance_id,
        rules_version: game.rules_version,
        no_turn_draw: game.no_turn_draw,
    }
}
