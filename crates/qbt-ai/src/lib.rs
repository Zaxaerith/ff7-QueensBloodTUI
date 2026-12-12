// SPDX-License-Identifier: GPL-3.0-only
//! Fair Bot AI, 35 NPC/Boss personality strategies, and Replay Analysis / Coach operating
//! strictly through the `&BotView` fairness boundary (zero access to hidden hands, decks,
//! or match RNG seeds).
//!
//! Aligned with FF7QueensBloodClassic:
//! - `src/bot.ts`: `Easy`, `Normal`, `Hard` (Beam=6 + 2-ply worst-case public reply minimax);
//! - `src/bot-strategy.ts`: 35 `BotStrategy` profiles (`Neutral`, `Queen`, and 33 challengers);
//! - `src/replay-analysis.ts`: single-step `analyze_decision` & `historical_decision`;
//! - `src/replay-coach.ts`: full-match `scan_replay_coach` accuracy & turning-point grading.

pub mod analysis;
pub mod coach;
mod eval;
mod mcts;
pub mod multipv;
mod search;
pub mod strategy;

pub use analysis::{
    ActionStudy, AnalysisError, AnalysisOptions, AnalysisPreview, AnalysisStats, AnalysisStatus,
    ReplayAnalysis, action_key, analyze_decision, historical_decision,
};
pub use coach::{
    CoachMomentGrade, CoachTurningPoint, ReplayCoachOptions, ReplayCoachReport,
    scan_decisions_coach, scan_replay_coach,
};
pub use multipv::{CandidateMoveEval, TacticalTag, TopMovesAnalysis, analyze_top_moves};
pub use strategy::{BoardFeatures, BotStrategy, board_features_from_view};

use qbt_core::{BotView, CardCatalog, CardId, Move, Player, RulesVersion, fnv1a_32};
use serde::{Deserialize, Serialize};

/// Default search-node budget for `BotDifficulty::Easy`.
pub const DEFAULT_EASY_NODES: usize = 64;
/// Default search-node budget for `BotDifficulty::Normal`.
pub const DEFAULT_NORMAL_NODES: usize = 256;
/// Default search-node budget for `BotDifficulty::Hard`.
pub const DEFAULT_HARD_NODES: usize = 256;
/// Minimum permitted search-node budget (`1..=512`).
pub const MIN_BOT_NODES: usize = 1;
/// Maximum permitted search-node budget (`1..=512`).
pub const MAX_BOT_NODES: usize = 512;
/// Beam width for `BotDifficulty::Hard` 2-ply reply search.
pub const HARD_BEAM_WIDTH: usize = 6;
/// Maximum number of root actions evaluated by `BotDifficulty::Hard` before 2-ply expansion.
pub const HARD_MAX_ROOT_NODES: usize = 32;

/// Public, fixed opposing response hypotheses used by `Hard` 2-ply search
/// (basics, entry damage, and replacement cards). Never reconstructed from hidden decks or hands.
pub const RESPONSE_POOL: [CardId; 8] = [1, 7, 8, 13, 20, 26, 39, 51];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BotDifficulty {
    Easy,
    #[default]
    Normal,
    Hard,
}

impl BotDifficulty {
    pub const fn default_max_nodes(self) -> usize {
        match self {
            BotDifficulty::Easy => DEFAULT_EASY_NODES,
            BotDifficulty::Normal => DEFAULT_NORMAL_NODES,
            BotDifficulty::Hard => DEFAULT_HARD_NODES,
        }
    }
}

/// Search backend selected via `BotOptions::search_mode`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SearchMode {
    /// Default FF7QueensBloodClassic-aligned heuristic search (`Easy` / `Normal` / `Hard` 2-ply).
    #[default]
    Heuristic,
    /// Lightweight deterministic Determinized IS-MCTS using public-only belief sampling.
    IsMcts,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotOptions {
    #[serde(default)]
    pub difficulty: BotDifficulty,
    #[serde(default)]
    pub seed: Option<u32>,
    #[serde(default)]
    pub max_nodes: Option<usize>,
    #[serde(default)]
    pub explain: bool,
    #[serde(default)]
    pub strategy: BotStrategy,
    #[serde(default)]
    pub search_mode: SearchMode,
}

impl BotOptions {
    pub const fn new(difficulty: BotDifficulty) -> Self {
        Self {
            difficulty,
            seed: None,
            max_nodes: None,
            explain: false,
            strategy: BotStrategy::Neutral,
            search_mode: SearchMode::Heuristic,
        }
    }

    pub fn for_view(view: &BotView, difficulty: BotDifficulty) -> Self {
        Self {
            difficulty,
            seed: Some(public_seed_from_view(view)),
            max_nodes: Some(difficulty.default_max_nodes()),
            explain: false,
            strategy: BotStrategy::Neutral,
            search_mode: SearchMode::Heuristic,
        }
    }

    pub fn for_opponent(view: &BotView, difficulty: BotDifficulty, npc_id: &str) -> Self {
        Self {
            difficulty,
            seed: Some(public_seed_from_view(view)),
            max_nodes: Some(difficulty.default_max_nodes()),
            explain: false,
            strategy: BotStrategy::from_npc_id(npc_id),
            search_mode: SearchMode::Heuristic,
        }
    }

    pub const fn with_difficulty(mut self, difficulty: BotDifficulty) -> Self {
        self.difficulty = difficulty;
        self
    }

    pub const fn with_seed(mut self, seed: u32) -> Self {
        self.seed = Some(seed);
        self
    }

    pub const fn with_max_nodes(mut self, max_nodes: usize) -> Self {
        self.max_nodes = Some(max_nodes);
        self
    }

    pub const fn with_explain(mut self, explain: bool) -> Self {
        self.explain = explain;
        self
    }

    pub const fn with_strategy(mut self, strategy: BotStrategy) -> Self {
        self.strategy = strategy;
        self
    }

    pub const fn with_search_mode(mut self, search_mode: SearchMode) -> Self {
        self.search_mode = search_mode;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BotAction {
    Play(Move),
    Pass,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotStats {
    pub nodes: usize,
    pub max_nodes: usize,
    pub rejected: usize,
    pub depth: u8,
    pub budget_reached: bool,
    pub resolution_failures: usize,
    pub exhausted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BotCandidate {
    pub action: BotAction,
    pub score: f64,
    pub immediate: f64,
    pub replies: usize,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BotDecision {
    pub action: BotAction,
    pub score: f64,
    pub reason: String,
    pub difficulty: BotDifficulty,
    pub seed: u32,
    #[serde(default)]
    pub strategy: BotStrategy,
    pub stats: BotStats,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidates: Option<Vec<BotCandidate>>,
}

/// Derive a deterministic 32-bit FNV-1a seed strictly from public `BotView` state.
/// Never accesses hidden opposing hands, deck order, or the match shuffle seed.
pub fn public_seed_from_view(view: &BotView) -> u32 {
    let mut buf = Vec::with_capacity(256);
    buf.push(view.player as u8);

    for row in &view.board {
        for tile in row {
            buf.push(match tile.owner {
                None => 0,
                Some(Player::P1) => 1,
                Some(Player::P2) => 2,
            });
            buf.push(tile.pawns);
            buf.extend_from_slice(&tile.tile_bonus.to_le_bytes());
            match &tile.card {
                None => buf.push(0),
                Some(card) => {
                    buf.push(1);
                    buf.extend_from_slice(&card.id.to_le_bytes());
                    buf.extend_from_slice(&card.instance_id.to_le_bytes());
                    buf.push(card.owner as u8);
                    buf.extend_from_slice(&card.permanent_delta.to_le_bytes());
                    buf.extend_from_slice(&card.power.to_le_bytes());
                    buf.extend_from_slice(&card.status_power.to_le_bytes());
                    buf.extend_from_slice(&card.dynamic_delta.to_le_bytes());
                    buf.push(u8::from(card.enhanced_once));
                    buf.push(u8::from(card.enfeebled_once));
                    buf.extend_from_slice(&(card.thresholds.len() as u32).to_le_bytes());
                    for &t in &card.thresholds {
                        buf.extend_from_slice(&(t as u32).to_le_bytes());
                    }
                }
            }
        }
    }

    buf.extend_from_slice(&(view.own_hand.len() as u32).to_le_bytes());
    for &id in &view.own_hand {
        buf.extend_from_slice(&id.to_le_bytes());
    }
    buf.extend_from_slice(&(view.enemy_hand_count as u32).to_le_bytes());
    for count in view.deck_counts {
        buf.extend_from_slice(&(count as u32).to_le_bytes());
    }
    for pile in &view.discard {
        buf.extend_from_slice(&(pile.len() as u32).to_le_bytes());
        for &id in pile {
            buf.extend_from_slice(&id.to_le_bytes());
        }
    }
    buf.push(view.passes);
    buf.extend_from_slice(&view.next_instance_id.to_le_bytes());
    buf.push(match view.rules_version {
        RulesVersion::LegacyM3V1 => 0,
        RulesVersion::TurnDrawV1 => 1,
    });
    buf.push(u8::from(view.no_turn_draw));

    fnv1a_32(&buf)
}

/// Choose a legal move using strictly public `BotView` information against an explicit `CardCatalog`.
pub fn decide_with_catalog(view: &BotView, catalog: &CardCatalog, opts: BotOptions) -> BotDecision {
    match opts.search_mode {
        SearchMode::Heuristic => search::search_with_catalog(view, catalog, opts),
        SearchMode::IsMcts => mcts::search_is_mcts(view, catalog, opts),
    }
}

/// Backward-compatible Contract 3 entry point using the built-in sample catalog and `Normal` difficulty.
pub fn decide(view: &BotView) -> BotDecision {
    decide_with_catalog(
        view,
        CardCatalog::sample_default(),
        BotOptions::for_view(view, BotDifficulty::Normal),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use qbt_core::{Game, legal_moves, observe_game, pass};

    #[test]
    fn ai_returns_legal_decision_from_bot_view_only() {
        let mut game = Game::demo_showcase();
        pass(&mut game, Player::P1).unwrap();
        let view = observe_game(&game, Player::P2);
        let decision = decide(&view);
        assert_eq!(decision.difficulty, BotDifficulty::Normal);
        assert_eq!(decision.strategy, BotStrategy::Neutral);
        assert!(decision.stats.nodes >= 1);
        assert!(decision.stats.nodes <= decision.stats.max_nodes);
        match decision.action {
            BotAction::Pass => {}
            BotAction::Play(m) => {
                assert!(legal_moves(&game, Player::P2).contains(&m));
            }
        }
    }

    #[test]
    fn public_seed_is_deterministic_and_sensitive_to_public_state() {
        let mut game = Game::demo_showcase();
        let view_a = observe_game(&game, Player::P1);
        let view_b = observe_game(&game, Player::P1);
        assert_eq!(
            public_seed_from_view(&view_a),
            public_seed_from_view(&view_b)
        );

        // Mutating hidden enemy hand IDs or deck order must not alter public seed.
        if !game.hands[1].is_empty() {
            game.hands[1][0] = 96;
        }
        game.decks[1].reverse();
        game.seed = 999_999;
        let view_secret_changed = observe_game(&game, Player::P1);
        assert_eq!(
            public_seed_from_view(&view_a),
            public_seed_from_view(&view_secret_changed)
        );

        // Mutating a public field (e.g. passes) must change the seed.
        let mut view_public_changed = view_a.clone();
        view_public_changed.passes = 1;
        assert_ne!(
            public_seed_from_view(&view_a),
            public_seed_from_view(&view_public_changed)
        );
    }

    #[test]
    fn options_max_nodes_clamped_to_valid_range() {
        let game = Game::demo_showcase();
        let view = observe_game(&game, Player::P1);

        let d_zero = decide_with_catalog(
            &view,
            CardCatalog::sample_default(),
            BotOptions::new(BotDifficulty::Normal).with_max_nodes(0),
        );
        assert_eq!(d_zero.stats.max_nodes, MIN_BOT_NODES);
        assert!(d_zero.stats.nodes <= MIN_BOT_NODES);

        let d_huge = decide_with_catalog(
            &view,
            CardCatalog::sample_default(),
            BotOptions::new(BotDifficulty::Hard).with_max_nodes(9999),
        );
        assert_eq!(d_huge.stats.max_nodes, MAX_BOT_NODES);
        assert!(d_huge.stats.nodes <= MAX_BOT_NODES);
    }

    #[test]
    fn draw_finished_position_scores_zero_not_win() {
        let mut game = Game::demo_showcase();
        game.board = Default::default();
        game.phase = qbt_core::Phase::Finished;
        let (score, _) = eval::evaluate_position(
            &game,
            Player::P1,
            BotStrategy::Neutral,
            &[],
            CardCatalog::sample_default(),
        );
        assert_eq!(score, 0.0);
    }

    #[test]
    fn strategy_enum_covers_all_35_ids_and_boss_alias() {
        assert_eq!(BotStrategy::ALL.len(), 35);
        let mut seen = std::collections::HashSet::new();
        for strategy in BotStrategy::ALL {
            let id = strategy.as_str();
            assert!(seen.insert(id), "duplicate strategy id {id}");
            assert_eq!(BotStrategy::parse_strict(id), Some(strategy));
            assert_eq!(BotStrategy::from_npc_id(id), strategy);
        }
        assert_eq!(
            BotStrategy::from_npc_id("shadowblood-queen"),
            BotStrategy::Queen
        );
        assert_eq!(BotStrategy::from_npc_id("Nene"), BotStrategy::Neutral);
        assert_eq!(
            BotStrategy::from_npc_id("unknown-npc"),
            BotStrategy::Neutral
        );
    }
}
