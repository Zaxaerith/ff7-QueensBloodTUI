// SPDX-License-Identifier: GPL-3.0-only
//! 35 NPC/Boss personality strategies and board feature extraction aligned with
//! FF7QueensBloodClassic `src/bot-strategy.ts`.
//!
//! All features are computed strictly from the resolved public board, public discard counts,
//! and the acting Bot's own known hand (never opposing hands or hidden decks).

use crate::search::simulation_game;
use qbt_core::{
    Ability, Action, Amount, BotView, COLS, CardCatalog, CardId, CardStatus, Game, Placement,
    Player, ROWS, Rarity, Selector, SelectorScope, Side, Trigger, card_status_with_catalog,
};
use serde::{Deserialize, Serialize};

/// All 35 supported AI strategic profiles (`Neutral`, `Queen`, and 33 World Tour challengers).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BotStrategy {
    #[default]
    Neutral,
    Nene,
    Zogan,
    Isabelle,
    Ned,
    Zahira,
    DevinMoore,
    DarrenMoore,
    Michaela,
    Neil,
    Cameron,
    Felix,
    Regina,
    Maurya,
    Biff,
    Lidrehl,
    Zhijun,
    ReginaRematch,
    Bernard,
    Turner,
    VincentGatekeeper,
    Rolf,
    Navalan,
    Mary,
    Pietro,
    Dax,
    #[serde(rename = "wize-3")]
    Wize3,
    Oscar,
    Robin,
    Kadina,
    Riana,
    Dokaccha,
    Maahir,
    Dale,
    Queen,
}

impl BotStrategy {
    /// Complete ordered list of all 35 strategies matching `BOT_STRATEGIES` in `bot-strategy.ts`.
    pub const ALL: [BotStrategy; 35] = [
        BotStrategy::Neutral,
        BotStrategy::Nene,
        BotStrategy::Zogan,
        BotStrategy::Isabelle,
        BotStrategy::Ned,
        BotStrategy::Zahira,
        BotStrategy::DevinMoore,
        BotStrategy::DarrenMoore,
        BotStrategy::Michaela,
        BotStrategy::Neil,
        BotStrategy::Cameron,
        BotStrategy::Felix,
        BotStrategy::Regina,
        BotStrategy::Maurya,
        BotStrategy::Biff,
        BotStrategy::Lidrehl,
        BotStrategy::Zhijun,
        BotStrategy::ReginaRematch,
        BotStrategy::Bernard,
        BotStrategy::Turner,
        BotStrategy::VincentGatekeeper,
        BotStrategy::Rolf,
        BotStrategy::Navalan,
        BotStrategy::Mary,
        BotStrategy::Pietro,
        BotStrategy::Dax,
        BotStrategy::Wize3,
        BotStrategy::Oscar,
        BotStrategy::Robin,
        BotStrategy::Kadina,
        BotStrategy::Riana,
        BotStrategy::Dokaccha,
        BotStrategy::Maahir,
        BotStrategy::Dale,
        BotStrategy::Queen,
    ];

    /// Canonical kebab-case identifier matching FF7QueensBloodClassic.
    pub const fn as_str(self) -> &'static str {
        match self {
            BotStrategy::Neutral => "neutral",
            BotStrategy::Nene => "nene",
            BotStrategy::Zogan => "zogan",
            BotStrategy::Isabelle => "isabelle",
            BotStrategy::Ned => "ned",
            BotStrategy::Zahira => "zahira",
            BotStrategy::DevinMoore => "devin-moore",
            BotStrategy::DarrenMoore => "darren-moore",
            BotStrategy::Michaela => "michaela",
            BotStrategy::Neil => "neil",
            BotStrategy::Cameron => "cameron",
            BotStrategy::Felix => "felix",
            BotStrategy::Regina => "regina",
            BotStrategy::Maurya => "maurya",
            BotStrategy::Biff => "biff",
            BotStrategy::Lidrehl => "lidrehl",
            BotStrategy::Zhijun => "zhijun",
            BotStrategy::ReginaRematch => "regina-rematch",
            BotStrategy::Bernard => "bernard",
            BotStrategy::Turner => "turner",
            BotStrategy::VincentGatekeeper => "vincent-gatekeeper",
            BotStrategy::Rolf => "rolf",
            BotStrategy::Navalan => "navalan",
            BotStrategy::Mary => "mary",
            BotStrategy::Pietro => "pietro",
            BotStrategy::Dax => "dax",
            BotStrategy::Wize3 => "wize-3",
            BotStrategy::Oscar => "oscar",
            BotStrategy::Robin => "robin",
            BotStrategy::Kadina => "kadina",
            BotStrategy::Riana => "riana",
            BotStrategy::Dokaccha => "dokaccha",
            BotStrategy::Maahir => "maahir",
            BotStrategy::Dale => "dale",
            BotStrategy::Queen => "queen",
        }
    }

    /// Strictly parse a canonical strategy ID (`"neutral"` .. `"queen"`).
    pub fn parse_strict(id: &str) -> Option<Self> {
        match id {
            "neutral" => Some(BotStrategy::Neutral),
            "nene" => Some(BotStrategy::Nene),
            "zogan" => Some(BotStrategy::Zogan),
            "isabelle" => Some(BotStrategy::Isabelle),
            "ned" => Some(BotStrategy::Ned),
            "zahira" => Some(BotStrategy::Zahira),
            "devin-moore" => Some(BotStrategy::DevinMoore),
            "darren-moore" => Some(BotStrategy::DarrenMoore),
            "michaela" => Some(BotStrategy::Michaela),
            "neil" => Some(BotStrategy::Neil),
            "cameron" => Some(BotStrategy::Cameron),
            "felix" => Some(BotStrategy::Felix),
            "regina" => Some(BotStrategy::Regina),
            "maurya" => Some(BotStrategy::Maurya),
            "biff" => Some(BotStrategy::Biff),
            "lidrehl" => Some(BotStrategy::Lidrehl),
            "zhijun" => Some(BotStrategy::Zhijun),
            "regina-rematch" => Some(BotStrategy::ReginaRematch),
            "bernard" => Some(BotStrategy::Bernard),
            "turner" => Some(BotStrategy::Turner),
            "vincent-gatekeeper" => Some(BotStrategy::VincentGatekeeper),
            "rolf" => Some(BotStrategy::Rolf),
            "navalan" => Some(BotStrategy::Navalan),
            "mary" => Some(BotStrategy::Mary),
            "pietro" => Some(BotStrategy::Pietro),
            "dax" => Some(BotStrategy::Dax),
            "wize-3" => Some(BotStrategy::Wize3),
            "oscar" => Some(BotStrategy::Oscar),
            "robin" => Some(BotStrategy::Robin),
            "kadina" => Some(BotStrategy::Kadina),
            "riana" => Some(BotStrategy::Riana),
            "dokaccha" => Some(BotStrategy::Dokaccha),
            "maahir" => Some(BotStrategy::Maahir),
            "dale" => Some(BotStrategy::Dale),
            "queen" => Some(BotStrategy::Queen),
            _ => None,
        }
    }

    /// Resolve a challenger or boss NPC ID into its `BotStrategy` (defaulting unknown IDs
    /// to `BotStrategy::Neutral`), matching `strategyForOpponent` in `bot-strategy.ts`.
    pub fn from_npc_id(npc_id: &str) -> Self {
        if npc_id == "shadowblood-queen" {
            return BotStrategy::Queen;
        }
        Self::parse_strict(npc_id).unwrap_or(BotStrategy::Neutral)
    }
}

/// Public board and known-hand strategic features for one side.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoardFeatures {
    pub frontier: f64,
    pub ranks: f64,
    pub support: f64,
    pub vertical_support: f64,
    pub chains: f64,
    pub spawned: f64,
    pub spawn_potential: f64,
    pub enhanced_count: f64,
    pub enhanced_scaler_weight: f64,
    pub enfeebled: f64,
    pub enfeebled_severity: f64,
    pub enfeebled_scaler_board: f64,
    pub enfeebled_scaler_weight: f64,
    pub fragile: f64,
    pub debuff_aura: f64,
    pub destroy_watcher_active: f64,
    pub destroy_watcher_growth: f64,
    pub watch_ally: f64,
    pub watch_enemy: f64,
    pub destroyed: f64,
    pub deathrattle_position: f64,
    pub lane_spread: f64,
    pub row_power: [f64; ROWS],
    pub frontline_power: f64,
    pub rank3_prep: f64,
    pub cost3_cards: f64,
    pub known_hand_count: f64,
    pub generated_hand_count: f64,
}

/// Extract `BoardFeatures` for `view.player` strictly from `&BotView`.
pub fn board_features_from_view(view: &BotView, catalog: &CardCatalog) -> BoardFeatures {
    let sim = simulation_game(view, catalog);
    extract_features(&sim, view.player, &view.own_hand, catalog)
}

fn selector_targets(
    selector: &Selector,
    row: usize,
    col: usize,
    player: Player,
) -> Vec<(usize, usize)> {
    match selector.scope {
        SelectorScope::SelfCard => vec![(row, col)],
        SelectorScope::Board => {
            let mut out = Vec::with_capacity(ROWS * COLS);
            for r in 0..ROWS {
                for c in 0..COLS {
                    out.push((r, c));
                }
            }
            out
        }
        SelectorScope::Cells => {
            let mut out = Vec::with_capacity(selector.cells.len());
            for off in &selector.cells {
                let r = row as isize - off.dy as isize;
                let c = col as isize
                    + match player {
                        Player::P1 => off.dx as isize,
                        Player::P2 => -(off.dx as isize),
                    };
                if r >= 0 && (r as usize) < ROWS && c >= 0 && (c as usize) < COLS {
                    out.push((r as usize, c as usize));
                }
            }
            out
        }
    }
}

/// Extract strategic features from a simulated `Game` using only the public board,
/// public discard counts, and the explicitly supplied `known_hand`.
pub(crate) fn extract_features(
    game: &Game,
    player: Player,
    known_hand: &[CardId],
    catalog: &CardCatalog,
) -> BoardFeatures {
    let mut f = BoardFeatures {
        destroyed: game.discard[player.index()].len() as f64,
        ..Default::default()
    };

    let mut rank2_tiles = 0.0_f64;
    let mut rank3_tiles = 0.0_f64;
    let mut row_tiles = [0_usize; ROWS];
    let mut row_cards = [0_usize; ROWS];

    let hand: Vec<_> = known_hand
        .iter()
        .filter_map(|&id| catalog.get(id))
        .collect();
    let has_cost3_in_hand = hand
        .iter()
        .any(|d| d.placement != Placement::Replace && d.cost >= 3);
    f.known_hand_count = hand.len() as f64;
    f.generated_hand_count = hand
        .iter()
        .filter(|d| d.rarity == Rarity::Token && d.cost > 0)
        .count() as f64;

    for def in &hand {
        for ability in &def.abilities {
            if let Ability::Dynamic { count, amount } = ability {
                if count.status == Some(CardStatus::Enhanced) && count.side != Side::Enemy {
                    f.enhanced_scaler_weight += (*amount as f64) * 0.6;
                }
                if count.status == Some(CardStatus::Enfeebled) {
                    f.enfeebled_scaler_weight += (*amount as f64) * 0.5;
                }
            }
        }
    }

    for (row, tiles) in game.board.iter().enumerate() {
        for (col, tile) in tiles.iter().enumerate() {
            if tile.owner != Some(player) {
                continue;
            }
            let advance = if player == Player::P1 { col } else { 4 - col } as f64;
            row_tiles[row] += 1;
            // Occupying our frontier does not destroy it; reward usable openings only modestly.
            f.frontier += 1.0 + advance * 0.25;

            let Some(card) = &tile.card else {
                if hand
                    .iter()
                    .any(|d| d.placement != Placement::Replace && d.cost <= tile.pawns)
                {
                    f.frontier += 0.1;
                }
                f.ranks += f64::from(tile.pawns.saturating_sub(1));
                if tile.pawns == 2 {
                    rank2_tiles += 1.0;
                } else if tile.pawns >= 3 {
                    rank3_tiles += 1.0;
                }
                continue;
            };

            let Some(definition) = catalog.get(card.id) else {
                continue;
            };
            let status = card_status_with_catalog(card, catalog);
            row_cards[row] += 1;
            f.row_power[row] += card.power as f64;
            f.frontline_power += (card.power as f64) * advance * 0.25;
            if definition.cost >= 3 {
                f.cost3_cards += 1.0;
            }
            if definition.rarity == Rarity::Token && definition.cost == 0 {
                f.spawned += card.power.max(0) as f64;
            }
            f.chains += (card.permanent_delta.max(0) as f64) * 0.35;

            match status {
                CardStatus::Enhanced => f.enhanced_count += 1.0,
                CardStatus::Enfeebled => {
                    f.enfeebled += 1.0;
                    f.enfeebled_severity += (definition.power - card.power).max(0) as f64;
                }
                CardStatus::Neutral => {}
            }

            if card.power <= 1 {
                f.fragile += 1.5;
            } else if card.power == 2 {
                f.fragile += 0.75;
            }

            for ability in &definition.abilities {
                match ability {
                    Ability::Dynamic { count, amount } => {
                        if count.status == Some(CardStatus::Enhanced) && count.side != Side::Enemy {
                            f.enhanced_scaler_weight += *amount as f64;
                        }
                        if count.status == Some(CardStatus::Enfeebled) {
                            f.enfeebled_scaler_board += *amount as f64;
                            f.enfeebled_scaler_weight += *amount as f64;
                        }
                    }
                    Ability::Triggered {
                        timing: Trigger::OnCardDestroyed,
                        watch,
                        actions,
                    } => {
                        let mut gain = 0.0_f64;
                        for action in actions {
                            if let Action::Power {
                                target,
                                amount: Amount::Fixed(amt),
                            } = action
                                && target.scope == SelectorScope::SelfCard
                                && *amt > 0
                            {
                                gain += *amt as f64;
                            }
                        }
                        if gain > 0.0 {
                            f.destroy_watcher_active += gain;
                            f.destroy_watcher_growth += (card.permanent_delta.max(0) as f64) * 0.5;
                            let w = watch.unwrap_or(Side::Both);
                            if matches!(w, Side::Ally | Side::Both) {
                                f.watch_ally += gain;
                            }
                            if matches!(w, Side::Enemy | Side::Both) {
                                f.watch_enemy += gain;
                            }
                        }
                    }
                    Ability::Aura {
                        target,
                        amount,
                        condition,
                    } => {
                        if let Some(cond) = condition
                            && status != cond.status
                        {
                            continue;
                        }
                        if *amount > 0 && target.side != Side::Enemy {
                            let amt = *amount as f64;
                            for (r, c) in selector_targets(target, row, col, player) {
                                let tgt = &game.board[r][c];
                                if tgt.owner != Some(player)
                                    || (target.exclude_self && r == row && c == col)
                                {
                                    continue;
                                }
                                let is_vertical = c == col && r != row;
                                if let Some(tc) = &tgt.card {
                                    if target.status.is_none()
                                        || target.status
                                            == Some(card_status_with_catalog(tc, catalog))
                                    {
                                        f.support += amt;
                                        if is_vertical {
                                            f.vertical_support += amt;
                                        }
                                    }
                                } else if target.status.is_none()
                                    && hand.iter().any(|d| {
                                        d.placement != Placement::Replace && d.cost <= tgt.pawns
                                    })
                                {
                                    f.support += amt * 0.35;
                                    if is_vertical {
                                        f.vertical_support += amt * 0.35;
                                    }
                                }
                            }
                        } else if *amount < 0 && target.side != Side::Ally {
                            let mag = (-*amount) as f64;
                            for (r, c) in selector_targets(target, row, col, player) {
                                if target.exclude_self && r == row && c == col {
                                    continue;
                                }
                                let tgt = &game.board[r][c];
                                if let Some(tc) = &tgt.card {
                                    if target
                                        .status
                                        .is_some_and(|s| card_status_with_catalog(tc, catalog) != s)
                                    {
                                        continue;
                                    }
                                    if tc.owner != player {
                                        f.debuff_aura += mag;
                                    } else if target.side == Side::Both {
                                        f.debuff_aura -= mag * 1.1;
                                    }
                                } else if target.status.is_none() {
                                    match tgt.owner {
                                        Some(o) if o != player => f.debuff_aura += mag * 0.45,
                                        None => f.debuff_aura += mag * 0.15,
                                        Some(_) if target.side == Side::Both => {
                                            f.debuff_aura -= mag * 0.1;
                                        }
                                        Some(_) => {}
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    // Evaluate deathrattle positioning after scanning board watchers so ally-sacrifice synergy is known.
    for (row, tiles) in game.board.iter().enumerate() {
        for (col, tile) in tiles.iter().enumerate() {
            let Some(card) = &tile.card else {
                continue;
            };
            if card.owner != player {
                continue;
            }
            let Some(definition) = catalog.get(card.id) else {
                continue;
            };
            for ability in &definition.abilities {
                let Ability::Triggered {
                    timing: Trigger::OnDestroy,
                    actions,
                    ..
                } = ability
                else {
                    continue;
                };
                for action in actions {
                    match action {
                        Action::AddToHand { cards } => {
                            f.deathrattle_position += (cards.len() as f64) * 0.6;
                        }
                        Action::Power {
                            target,
                            amount: Amount::Fixed(amt),
                        } => {
                            for (r, c) in selector_targets(target, row, col, player) {
                                if target.exclude_self && r == row && c == col {
                                    continue;
                                }
                                let tgt = &game.board[r][c];
                                if *amt < 0 {
                                    let dmg = (-*amt) as f64;
                                    if let Some(tc) = &tgt.card {
                                        let tc_power = (tc.power as f64).max(1.0);
                                        let lethal = (tc.power as f64) <= dmg;
                                        if tc.owner != player && target.side != Side::Ally {
                                            f.deathrattle_position += dmg.min(tc_power) * 0.45
                                                + if lethal { 0.5 } else { 0.0 };
                                        } else if tc.owner == player && target.side != Side::Enemy {
                                            let penalty = dmg.min(tc_power) * 0.4
                                                + if lethal { 0.4 } else { 0.0 };
                                            f.deathrattle_position -= if f.watch_ally > 0.0 {
                                                penalty * 0.35
                                            } else {
                                                penalty
                                            };
                                        }
                                    } else if tgt.owner.is_some_and(|o| o != player)
                                        && target.side != Side::Ally
                                    {
                                        f.deathrattle_position += dmg * 0.1;
                                    }
                                } else if *amt > 0
                                    && let Some(tc) = &tgt.card
                                    && tc.owner == player
                                    && target.side != Side::Enemy
                                {
                                    f.deathrattle_position += (*amt as f64) * 0.3;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    // Forecast only a spawn ability actually held, using its rank-to-token data.
    for card in &hand {
        for ability in &card.abilities {
            let Ability::Triggered {
                timing: Trigger::OnPlay,
                actions,
                ..
            } = ability
            else {
                continue;
            };
            for action in actions {
                let Action::Spawn { cards_by_rank } = action else {
                    continue;
                };
                let mut open_ranks = Vec::new();
                for tiles in &game.board {
                    for tile in tiles {
                        if tile.owner == Some(player) && tile.card.is_none() {
                            open_ranks.push(tile.pawns);
                        }
                    }
                }
                if !open_ranks.iter().any(|&p| p >= card.cost) {
                    continue;
                }
                let mut total_power = 0_i64;
                let mut min_consumed = i64::MAX;
                for rank in open_ranks {
                    let idx = usize::from(rank.clamp(1, 3) - 1);
                    let pwr = catalog
                        .get(cards_by_rank[idx])
                        .map(|d| d.power)
                        .unwrap_or(0);
                    total_power += pwr;
                    if rank >= card.cost {
                        min_consumed = min_consumed.min(pwr);
                    }
                }
                if min_consumed != i64::MAX {
                    f.spawn_potential = f.spawn_potential.max((total_power - min_consumed) as f64);
                }
            }
        }
    }

    let occupied_rows = row_tiles.iter().filter(|&&c| c > 0).count() as f64;
    let card_rows = row_cards.iter().filter(|&&c| c > 0).count() as f64;
    let wing_presence = f64::from(u8::from(row_tiles[0] > 0) + u8::from(row_tiles[2] > 0))
        + (row_tiles[0].min(row_tiles[2]) as f64) * 0.5;
    let max_row_cards = row_cards[0].max(row_cards[1]).max(row_cards[2]);
    let min_row_cards = row_cards[0].min(row_cards[1]).min(row_cards[2]);
    f.lane_spread = card_rows * 1.1 + occupied_rows * 0.5 + wing_presence * 0.8
        - (max_row_cards
            .saturating_sub(min_row_cards)
            .saturating_sub(1) as f64)
            * 0.6;
    f.rank3_prep = rank3_tiles * if has_cost3_in_hand { 1.4 } else { 0.45 }
        + rank2_tiles * if has_cost3_in_hand { 0.4 } else { 0.15 };

    f
}

/// Evaluate the strategic preference bonus for `strategy` on a simulated `Game`.
/// Enemy features always use an empty `known_hand` so hidden enemy cards are never read.
pub(crate) fn strategy_score(
    game: &Game,
    player: Player,
    strategy: BotStrategy,
    known_hand: &[CardId],
    catalog: &CardCatalog,
) -> f64 {
    if strategy == BotStrategy::Neutral || game.phase == qbt_core::Phase::Finished {
        return 0.0;
    }
    let own = extract_features(game, player, known_hand, catalog);
    let enemy = extract_features(game, player.opponent(), &[], catalog);

    match strategy {
        BotStrategy::Neutral => 0.0,
        BotStrategy::Nene => (own.frontier - enemy.frontier) * 1.6,
        BotStrategy::Zogan => {
            (own.support - enemy.support) * 0.9 + (own.chains - enemy.chains) * 0.7
        }
        BotStrategy::Isabelle => {
            (own.ranks - enemy.ranks) * 0.8
                + (own.spawned - enemy.spawned) * 0.4
                + own.spawn_potential * 0.25
        }
        BotStrategy::Ned => {
            (own.support - enemy.support) * 0.75
                + (own.vertical_support - enemy.vertical_support) * 0.55
                + (own.enhanced_count - enemy.enhanced_count) * 0.65
                + (own.frontier - enemy.frontier) * 0.45
        }
        BotStrategy::Zahira => {
            own.known_hand_count * 0.55
                + own.generated_hand_count * 0.65
                + (own.ranks - enemy.ranks) * 0.75
                + own.rank3_prep * 0.95
                + (own.cost3_cards - enemy.cost3_cards) * 1.4
                + (own.frontier - enemy.frontier) * 0.5
        }
        BotStrategy::DevinMoore => {
            (own.lane_spread - enemy.lane_spread) * 1.15
                + (own.frontier - enemy.frontier) * 0.85
                + (own.ranks - enemy.ranks) * 0.4
        }
        BotStrategy::DarrenMoore => {
            let mut strongest_lead = 0.0_f64;
            let mut enemy_strongest_lead = 0.0_f64;
            let mut max_row_power = 0.0_f64;
            let mut contested_wins = 0.0_f64;
            for r in 0..ROWS {
                let diff = own.row_power[r] - enemy.row_power[r];
                if diff > strongest_lead {
                    strongest_lead = diff;
                }
                if -diff > enemy_strongest_lead {
                    enemy_strongest_lead = -diff;
                }
                if own.row_power[r] > max_row_power {
                    max_row_power = own.row_power[r];
                }
                if enemy.row_power[r] > 0.0 && diff > 0.0 {
                    contested_wins += 1.0;
                }
            }
            let lane_dominance =
                strongest_lead * 0.45 + max_row_power * 0.35 + contested_wins * 1.1
                    - enemy_strongest_lead * 0.25;
            (enemy.enfeebled - own.enfeebled) * 1.1
                + (enemy.enfeebled_severity - own.enfeebled_severity) * 0.35
                + (enemy.fragile - own.fragile) * 0.55
                + (enemy.destroyed - own.destroyed) * 0.8
                + lane_dominance
        }
        BotStrategy::Michaela => {
            (own.debuff_aura - enemy.debuff_aura) * 1.35
                + (enemy.enfeebled - own.enfeebled) * 1.25
                + (enemy.enfeebled_severity - own.enfeebled_severity) * 0.45
                + (enemy.fragile - own.fragile) * 0.5
                + (enemy.destroyed - own.destroyed) * 0.75
                + (own.deathrattle_position - enemy.deathrattle_position) * 0.65
        }
        BotStrategy::Neil => {
            (own.enhanced_count - enemy.enhanced_count) * (1.15 + own.enhanced_scaler_weight * 0.45)
                + (own.support - enemy.support) * 0.65
                + (own.deathrattle_position - enemy.deathrattle_position) * 0.95
                + (own.frontline_power - enemy.frontline_power) * 0.25
        }
        BotStrategy::Felix => {
            (own.frontier - enemy.frontier) * 1.15
                + (own.vertical_support - enemy.vertical_support) * 0.7
                + (own.support - enemy.support) * 0.55
                + (own.enhanced_count - enemy.enhanced_count) * 0.45
        }
        BotStrategy::Regina => {
            (own.enhanced_count - enemy.enhanced_count) * (1.25 + own.enhanced_scaler_weight * 0.5)
                + (own.support - enemy.support) * 0.95
                + (own.chains - enemy.chains) * 0.75
                + (own.frontier - enemy.frontier) * 0.45
        }
        BotStrategy::Maurya => {
            own.known_hand_count * 0.5
                + own.generated_hand_count * 0.8
                + (own.lane_spread - enemy.lane_spread) * 0.85
                + (own.deathrattle_position - enemy.deathrattle_position) * 0.75
                + (own.frontier - enemy.frontier) * 0.65
        }
        BotStrategy::Biff => {
            (own.deathrattle_position - enemy.deathrattle_position) * 1.15
                + own.destroy_watcher_active * 1.2
                + own.destroy_watcher_growth * 1.1
                - enemy.destroy_watcher_active * 0.6
                - enemy.destroy_watcher_growth * 0.5
                + (enemy.destroyed - own.destroyed * 0.35) * 1.15
                + (own.frontline_power - enemy.frontline_power) * 0.45
        }
        BotStrategy::Lidrehl => {
            (own.support - enemy.support) * 0.85
                + (own.chains - enemy.chains) * 0.95
                + own.destroy_watcher_active * 1.1
                + own.destroy_watcher_growth
                + (own.enhanced_count - enemy.enhanced_count) * 0.7
                + (own.ranks - enemy.ranks) * 0.4
        }
        BotStrategy::Zhijun => {
            (own.debuff_aura - enemy.debuff_aura) * 1.15
                + (enemy.enfeebled - own.enfeebled) * 0.95
                + own.destroy_watcher_active * 1.1
                + own.destroy_watcher_growth * 0.9
                + own.generated_hand_count * 0.65
                + (own.deathrattle_position - enemy.deathrattle_position) * 0.6
        }
        BotStrategy::ReginaRematch => {
            (own.support - enemy.support) * 0.95
                + (own.enhanced_count - enemy.enhanced_count) * 0.9
                + (enemy.destroyed - own.destroyed * 0.5) * 1.1
                + (enemy.enfeebled - own.enfeebled) * 0.8
                + (own.frontline_power - enemy.frontline_power) * 0.4
        }
        BotStrategy::Bernard => {
            let mut strongest_lead = 0.0_f64;
            let mut max_row_power = 0.0_f64;
            for r in 0..ROWS {
                let diff = own.row_power[r] - enemy.row_power[r];
                if diff > strongest_lead {
                    strongest_lead = diff;
                }
                if own.row_power[r] > max_row_power {
                    max_row_power = own.row_power[r];
                }
            }
            (own.ranks - enemy.ranks) * 0.75
                + own.rank3_prep * 0.85
                + (own.cost3_cards - enemy.cost3_cards) * 1.35
                + (own.support - enemy.support) * 0.7
                + strongest_lead * 0.4
                + max_row_power * 0.45
        }
        BotStrategy::Turner => {
            (own.enhanced_count + own.enfeebled + enemy.enfeebled) * 0.85
                + (own.support - enemy.support) * 0.75
                + (own.debuff_aura - enemy.debuff_aura) * 0.9
                + (enemy.enfeebled - own.enfeebled) * 0.8
        }
        BotStrategy::VincentGatekeeper => {
            own.destroy_watcher_active * 1.5 + own.destroy_watcher_growth * 1.35
                - enemy.destroy_watcher_active * 0.7
                - enemy.destroy_watcher_growth * 0.6
                + (own.deathrattle_position - enemy.deathrattle_position) * 1.2
                + (enemy.destroyed - own.destroyed * 0.2) * 1.2
                + own.generated_hand_count * 0.75
                + (own.frontline_power - enemy.frontline_power) * 0.35
        }
        BotStrategy::Rolf => {
            (own.frontier - enemy.frontier) * 1.05
                + (own.frontline_power - enemy.frontline_power) * 0.5
                + (own.enhanced_count - enemy.enhanced_count)
                    * (0.75 + own.enhanced_scaler_weight * 0.35)
                + (own.deathrattle_position - enemy.deathrattle_position) * 0.55
                + (own.lane_spread - enemy.lane_spread) * 0.45
        }
        BotStrategy::Navalan => {
            (own.debuff_aura - enemy.debuff_aura) * 1.2
                + (enemy.enfeebled - own.enfeebled) * (1.2 + own.enfeebled_scaler_board * 0.45)
                + (enemy.enfeebled_severity - own.enfeebled_severity) * 0.4
                + (own.deathrattle_position - enemy.deathrattle_position) * 1.05
                + (enemy.destroyed - own.destroyed * 0.5) * 0.8
        }
        BotStrategy::Mary => {
            own.destroy_watcher_active * 1.45 + own.destroy_watcher_growth * 1.3
                - enemy.destroy_watcher_active * 0.7
                - enemy.destroy_watcher_growth * 0.6
                + (own.deathrattle_position - enemy.deathrattle_position) * 0.95
                + (enemy.destroyed - own.destroyed * 0.2) * 1.15
                + own.generated_hand_count * 0.65
        }
        BotStrategy::Pietro => {
            let total_enfeebled = own.enfeebled + enemy.enfeebled;
            total_enfeebled * (1.05 + own.enfeebled_scaler_board * 0.45)
                + (enemy.enfeebled - own.enfeebled) * 0.75
                + own.enfeebled_scaler_board * 1.15
                + (enemy.enfeebled_severity - own.enfeebled_severity) * 0.35
                + (own.frontier - enemy.frontier) * 0.4
        }
        BotStrategy::Dax => {
            (own.frontier - enemy.frontier) * 1.1
                + (own.frontline_power - enemy.frontline_power) * 0.65
                + (enemy.destroyed - own.destroyed * 0.6) * 1.1
                + own.destroy_watcher_active * 0.95
                + own.destroy_watcher_growth * 0.9
                + (enemy.fragile - own.fragile) * 0.55
        }
        BotStrategy::Wize3 => {
            own.generated_hand_count * 1.05
                + own.known_hand_count * 0.45
                + (own.ranks - enemy.ranks) * 0.85
                + own.rank3_prep * 1.1
                + (own.cost3_cards - enemy.cost3_cards) * 1.35
                + own.destroy_watcher_active * 1.15
                + own.destroy_watcher_growth * 1.05
                + (own.deathrattle_position - enemy.deathrattle_position) * 0.7
        }
        BotStrategy::Oscar => {
            (own.support - enemy.support) * 1.05
                + (own.chains - enemy.chains) * 0.95
                + (own.enhanced_count - enemy.enhanced_count) * 0.85
                + (own.vertical_support - enemy.vertical_support) * 0.45
                + (enemy.enfeebled - own.enfeebled) * 0.45
        }
        BotStrategy::Robin => {
            (own.deathrattle_position - enemy.deathrattle_position) * 1.25
                + own.generated_hand_count * 0.9
                + own.known_hand_count * 0.4
                + own.destroy_watcher_active * 1.1
                + own.destroy_watcher_growth * 0.95
                + (own.lane_spread - enemy.lane_spread) * 0.65
        }
        BotStrategy::Kadina => {
            (own.enhanced_count + own.enfeebled + enemy.enfeebled) * 0.95
                + (own.support - enemy.support) * 0.85
                + (own.debuff_aura - enemy.debuff_aura) * 1.05
                + (own.chains - enemy.chains) * 0.7
        }
        BotStrategy::Riana => {
            let mut winning_lanes = 0.0_f64;
            for r in 0..ROWS {
                if own.row_power[r] > enemy.row_power[r] {
                    winning_lanes += 1.0;
                }
            }
            (own.support - enemy.support)
                + (own.chains - enemy.chains) * 0.85
                + (own.enhanced_count - enemy.enhanced_count) * 0.8
                + (own.ranks - enemy.ranks) * 0.6
                + own.rank3_prep * 0.7
                + winning_lanes * 0.95
        }
        BotStrategy::Dokaccha => {
            (own.chains - enemy.chains) * 1.1
                + (own.support - enemy.support) * 0.65
                + (enemy.enfeebled - own.enfeebled) * 0.85
                + (own.frontline_power - enemy.frontline_power) * 0.55
                + (enemy.destroyed - own.destroyed * 0.35) * 0.8
        }
        BotStrategy::Maahir => {
            (own.debuff_aura - enemy.debuff_aura) * 1.15
                + (own.enfeebled + enemy.enfeebled) * (0.95 + own.enfeebled_scaler_board * 0.45)
                + own.enfeebled_scaler_board * 1.25
                + (own.chains - enemy.chains) * 0.85
                + (own.ranks - enemy.ranks) * 0.55
                + own.rank3_prep * 0.65
        }
        BotStrategy::Dale => {
            (own.ranks - enemy.ranks) * 0.95
                + own.rank3_prep * 1.15
                + (own.cost3_cards - enemy.cost3_cards) * 1.4
                + (own.enfeebled + enemy.enfeebled) * (0.8 + own.enfeebled_scaler_board * 0.4)
                + (own.frontier - enemy.frontier) * 0.75
        }
        BotStrategy::Queen => {
            let total_enfeebled = own.enfeebled + enemy.enfeebled;
            let mid_diff = own.row_power[1] - enemy.row_power[1];
            let mid_control = if mid_diff > 0.0 {
                1.5 + mid_diff.min(12.0) * 0.45
            } else {
                mid_diff * 0.6 - 1.5
            };
            let wing_contest = if own.row_power[0] > enemy.row_power[0] {
                1.1
            } else {
                0.0
            } + if own.row_power[2] > enemy.row_power[2] {
                1.1
            } else {
                0.0
            };
            own.enfeebled_scaler_board * 2.0
                + total_enfeebled * (1.8 + own.enfeebled_scaler_board * 0.65)
                + enemy.enfeebled * 0.9
                + (own.debuff_aura - enemy.debuff_aura) * 1.25
                + mid_control
                + wing_contest
                + (own.ranks - enemy.ranks) * 0.75
                + (own.lane_spread - enemy.lane_spread) * 0.65
                + (own.frontier - enemy.frontier) * 0.55
        }
        BotStrategy::Cameron => {
            let watcher_bonus = own.destroy_watcher_active * 1.6 + own.destroy_watcher_growth * 1.4
                - enemy.destroy_watcher_active * 0.8
                - enemy.destroy_watcher_growth * 0.7;
            let kill_momentum = (enemy.destroyed
                - own.destroyed * if own.watch_ally > 0.0 { 0.25 } else { 0.65 })
                * 1.45;
            watcher_bonus
                + kill_momentum
                + (enemy.enfeebled - own.enfeebled) * 0.9
                + (enemy.fragile - own.fragile) * 0.85
                + (own.deathrattle_position - enemy.deathrattle_position) * 0.75
                + own.rank3_prep * 0.75
        }
    }
}
