// SPDX-License-Identifier: GPL-3.0-only
//! Pure deterministic offline Daily Challenge generator (`daily.rs`).
//! Given any calendar date `date_yyyymmdd: u32` (e.g. `20261208`), derives an identical
//! theme/terrain modifier, World Tour opponent, balanced 15-card shared deck, medal targets,
//! and opening `Position` / `RecordedGame` across all players worldwide without network access.

use crate::card::{CardId, Placement, Rarity};
use crate::catalog::{CardCatalog, NUMBERED_CARD_MAX, NUMBERED_CARD_MIN};
use crate::challengers::{ChallengerCatalog, ChallengerDifficulty, ChallengerTier, pick_4_locale};
use crate::engine::{
    COLS, DECK_SIZE, EngineError, Game, Phase, Player, Position, PositionTile, ROWS, RulesVersion,
    create_game_with_catalog, create_position_with_catalog,
};
use crate::i18n::Locale;
use crate::replay::RecordedGame;
use crate::rng::Mulberry32;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const DAILY_SCHEMA_VERSION: u32 = 1;
const DAILY_SEED_SALT: u32 = 0xD411_7B0D;
const DAILY_IRON_RATION_EXTRA_DRAWS: usize = 2;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DailyError {
    #[error("invalid calendar date YYYYMMDD: {0}")]
    InvalidDate(u32),
    #[error("challenger catalog has no challengers available for daily challenge")]
    EmptyChallengerCatalog,
    #[error("card catalog does not have enough valid cards to build a 15-card daily deck")]
    InsufficientCardPool,
    #[error(transparent)]
    Engine(#[from] EngineError),
}

/// Curated daily rule / board modifier themes (all built on native engine primitives).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DailyModifierKind {
    /// Center column (col 2) grants `+2` power to any card placed there.
    HighGround,
    /// Both sides start with rank-2 flank footholds and a `+3` center power tile.
    TwinFlanks,
    /// Center lane starts pre-elevated to rank 2 & rank 3 for immediate heavyweights.
    CentralAxis,
    /// Player starts with two extra support tokens (`#1010` Mandragora Minion & `#1092` Moogle).
    SupportHand,
    /// Both sides draw 7 opening cards with `no_turn_draw = true` (zero deck draws during play).
    IronRation,
    /// Classic balanced opening board with unified daily shared deck & challenger.
    StandardDuel,
}

impl DailyModifierKind {
    pub const ALL: [DailyModifierKind; 6] = [
        Self::HighGround,
        Self::TwinFlanks,
        Self::CentralAxis,
        Self::SupportHand,
        Self::IronRation,
        Self::StandardDuel,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::HighGround => "high-ground",
            Self::TwinFlanks => "twin-flanks",
            Self::CentralAxis => "central-axis",
            Self::SupportHand => "support-hand",
            Self::IronRation => "iron-ration",
            Self::StandardDuel => "standard-duel",
        }
    }
}

/// Score medal tier earned on a Daily Challenge victory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DailyMedal {
    Bronze,
    Silver,
    Gold,
}

impl DailyMedal {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bronze => "bronze",
            Self::Silver => "silver",
            Self::Gold => "gold",
        }
    }
}

/// Bronze / Silver / Gold victory score targets for a Daily Challenge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyTargets {
    pub bronze: i64,
    pub silver: i64,
    pub gold: i64,
}

/// Complete deterministic specification of a single day's offline Queen's Blood challenge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyChallengeSpec {
    pub date_yyyymmdd: u32,
    pub seed: u32,
    pub modifier: DailyModifierKind,
    pub title_zh: String,
    pub title_zh_tw: String,
    pub title_en: String,
    pub title_ja: String,
    pub summary_zh: String,
    pub summary_zh_tw: String,
    pub summary_en: String,
    pub summary_ja: String,
    pub opponent_npc_id: String,
    pub opponent_name_zh: String,
    pub opponent_name_zh_tw: String,
    pub opponent_name_en: String,
    pub opponent_name_ja: String,
    pub opponent_strategy: String,
    pub difficulty: ChallengerDifficulty,
    pub opponent_deck: Vec<CardId>,
    pub shared_deck: Vec<CardId>,
    pub opening_board: Vec<PositionTile>,
    pub bonus_player_hand: Vec<CardId>,
    pub extra_opening_draws: usize,
    pub no_turn_draw: bool,
    pub targets: DailyTargets,
}

impl DailyChallengeSpec {
    pub fn title(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.title_zh,
            &self.title_zh_tw,
            &self.title_en,
            &self.title_ja,
        )
    }

    pub fn summary(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.summary_zh,
            &self.summary_zh_tw,
            &self.summary_en,
            &self.summary_ja,
        )
    }

    pub fn opponent_name(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.opponent_name_zh,
            &self.opponent_name_zh_tw,
            &self.opponent_name_en,
            &self.opponent_name_ja,
        )
    }

    /// Format `date_yyyymmdd` as `"YYYY-MM-DD"`.
    pub fn formatted_date(&self) -> String {
        format_daily_date(self.date_yyyymmdd)
    }
}

/// Validate a Gregorian calendar date encoded as `YYYYMMDD` (years `1970..=9999`).
pub const fn validate_daily_date(date_yyyymmdd: u32) -> Result<(u32, u8, u8), DailyError> {
    let year = date_yyyymmdd / 10_000;
    let month = ((date_yyyymmdd / 100) % 100) as u8;
    let day = (date_yyyymmdd % 100) as u8;
    if year < 1970 || year > 9999 || month < 1 || month > 12 || day < 1 {
        return Err(DailyError::InvalidDate(date_yyyymmdd));
    }
    let max_day = days_in_month(year, month);
    if day > max_day {
        return Err(DailyError::InvalidDate(date_yyyymmdd));
    }
    Ok((year, month, day))
}

const fn is_leap_year(year: u32) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

const fn days_in_month(year: u32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Format a `YYYYMMDD` integer as `"YYYY-MM-DD"`.
pub fn format_daily_date(date_yyyymmdd: u32) -> String {
    let year = date_yyyymmdd / 10_000;
    let month = (date_yyyymmdd / 100) % 100;
    let day = date_yyyymmdd % 100;
    format!("{year:04}-{month:02}-{day:02}")
}

/// Deterministically derive a well-avalanched 32-bit seed from `date_yyyymmdd`.
pub const fn daily_seed(date_yyyymmdd: u32) -> u32 {
    let mut x = date_yyyymmdd.wrapping_mul(0x9E37_79B1) ^ DAILY_SEED_SALT;
    x ^= x >> 16;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    if x == 0 { 1 } else { x }
}

/// Evaluate Daily Challenge medal earned from a match outcome (victory required).
pub const fn evaluate_daily_medal(
    player_won: bool,
    player_score: i64,
    targets: DailyTargets,
) -> Option<DailyMedal> {
    if !player_won {
        return None;
    }
    if player_score >= targets.gold {
        Some(DailyMedal::Gold)
    } else if player_score >= targets.silver {
        Some(DailyMedal::Silver)
    } else if player_score >= targets.bronze {
        Some(DailyMedal::Bronze)
    } else {
        None
    }
}

/// Generate the deterministic Daily Challenge for `date_yyyymmdd` using embedded catalogs.
pub fn generate_daily_challenge(date_yyyymmdd: u32) -> Result<DailyChallengeSpec, DailyError> {
    generate_daily_challenge_with_catalog(
        date_yyyymmdd,
        CardCatalog::embedded(),
        ChallengerCatalog::embedded(),
    )
}

/// Generate the deterministic Daily Challenge for `date_yyyymmdd` using explicit catalogs.
pub fn generate_daily_challenge_with_catalog(
    date_yyyymmdd: u32,
    card_catalog: &CardCatalog,
    challenger_catalog: &ChallengerCatalog,
) -> Result<DailyChallengeSpec, DailyError> {
    validate_daily_date(date_yyyymmdd)?;
    let challengers = challenger_catalog.challengers();
    if challengers.is_empty() {
        return Err(DailyError::EmptyChallengerCatalog);
    }

    let seed = daily_seed(date_yyyymmdd);
    let mut rng = Mulberry32::new(seed);

    let mod_idx = (rng.next_u32() as usize) % DailyModifierKind::ALL.len();
    let modifier = DailyModifierKind::ALL[mod_idx];

    let npc_idx = (rng.next_u32() as usize) % challengers.len();
    let npc = &challengers[npc_idx];

    let shared_deck = build_balanced_daily_deck(&mut rng, card_catalog)?;
    let (opening_board, bonus_player_hand, extra_opening_draws, no_turn_draw) =
        modifier_board_and_rules(modifier, card_catalog);
    let (
        title_zh,
        title_zh_tw,
        title_en,
        title_ja,
        summary_zh,
        summary_zh_tw,
        summary_en,
        summary_ja,
    ) = modifier_localized_meta(modifier);
    let targets = daily_targets_for(modifier, npc.tier);

    Ok(DailyChallengeSpec {
        date_yyyymmdd,
        seed,
        modifier,
        title_zh: title_zh.into(),
        title_zh_tw: title_zh_tw.into(),
        title_en: title_en.into(),
        title_ja: title_ja.into(),
        summary_zh: summary_zh.into(),
        summary_zh_tw: summary_zh_tw.into(),
        summary_en: summary_en.into(),
        summary_ja: summary_ja.into(),
        opponent_npc_id: npc.npc_id.clone(),
        opponent_name_zh: npc.name_zh.clone(),
        opponent_name_zh_tw: npc.name_zh_tw.clone(),
        opponent_name_en: npc.name_en.clone(),
        opponent_name_ja: npc.name_ja.clone(),
        opponent_strategy: npc.strategy.clone(),
        difficulty: npc.difficulty_default,
        opponent_deck: npc.deck.clone(),
        shared_deck,
        opening_board,
        bonus_player_hand,
        extra_opening_draws,
        no_turn_draw,
        targets,
    })
}

fn daily_targets_for(modifier: DailyModifierKind, tier: ChallengerTier) -> DailyTargets {
    let base = match modifier {
        DailyModifierKind::HighGround | DailyModifierKind::TwinFlanks => (16, 26, 38),
        DailyModifierKind::CentralAxis | DailyModifierKind::SupportHand => (18, 28, 40),
        DailyModifierKind::IronRation => (12, 20, 30),
        DailyModifierKind::StandardDuel => (14, 24, 36),
    };
    let tier_bonus = match tier {
        ChallengerTier::Beginner => 2,
        ChallengerTier::Intermediate => 0,
        ChallengerTier::Advanced | ChallengerTier::Boss => -2,
    };
    DailyTargets {
        bronze: (base.0 + tier_bonus).max(10),
        silver: (base.1 + tier_bonus).max(18),
        gold: (base.2 + tier_bonus).max(26),
    }
}

fn pawn_tile(row: usize, col: usize, owner: Player, pawns: u8) -> PositionTile {
    PositionTile {
        row,
        col,
        owner: Some(owner),
        pawns: Some(pawns),
        card_id: None,
        permanent_delta: None,
        enhanced_once: None,
        enfeebled_once: None,
        thresholds: None,
        tile_bonus: None,
    }
}

fn bonus_tile(row: usize, col: usize, bonus: i16) -> PositionTile {
    PositionTile {
        row,
        col,
        owner: None,
        pawns: None,
        card_id: None,
        permanent_delta: None,
        enhanced_once: None,
        enfeebled_once: None,
        thresholds: None,
        tile_bonus: Some(bonus),
    }
}

fn standard_daily_board() -> Vec<PositionTile> {
    let mut tiles = Vec::with_capacity(ROWS * 2);
    for row in 0..ROWS {
        tiles.push(pawn_tile(row, 0, Player::P1, 1));
    }
    for row in 0..ROWS {
        tiles.push(pawn_tile(row, COLS - 1, Player::P2, 1));
    }
    tiles
}

fn modifier_board_and_rules(
    modifier: DailyModifierKind,
    card_catalog: &CardCatalog,
) -> (Vec<PositionTile>, Vec<CardId>, usize, bool) {
    match modifier {
        DailyModifierKind::HighGround => {
            let mut board = standard_daily_board();
            for row in 0..ROWS {
                board.push(bonus_tile(row, 2, 2));
            }
            (board, Vec::new(), 0, false)
        }
        DailyModifierKind::TwinFlanks => {
            let mut board = standard_daily_board();
            board.push(pawn_tile(0, 1, Player::P1, 2));
            board.push(pawn_tile(2, 1, Player::P1, 2));
            board.push(bonus_tile(1, 2, 3));
            board.push(pawn_tile(0, 3, Player::P2, 2));
            board.push(pawn_tile(2, 3, Player::P2, 2));
            (board, Vec::new(), 0, false)
        }
        DailyModifierKind::CentralAxis => {
            let board = vec![
                pawn_tile(0, 0, Player::P1, 1),
                pawn_tile(1, 0, Player::P1, 2),
                pawn_tile(1, 1, Player::P1, 3),
                pawn_tile(2, 0, Player::P1, 1),
                pawn_tile(0, 4, Player::P2, 1),
                pawn_tile(1, 3, Player::P2, 3),
                pawn_tile(1, 4, Player::P2, 2),
                pawn_tile(2, 4, Player::P2, 1),
            ];
            (board, Vec::new(), 0, false)
        }
        DailyModifierKind::SupportHand => {
            let mut bonus = Vec::new();
            for candidate in [1010_u16, 1092_u16] {
                if card_catalog.get(candidate).is_some() {
                    bonus.push(candidate);
                }
            }
            (standard_daily_board(), bonus, 0, false)
        }
        DailyModifierKind::IronRation => (
            standard_daily_board(),
            Vec::new(),
            DAILY_IRON_RATION_EXTRA_DRAWS,
            true,
        ),
        DailyModifierKind::StandardDuel => (standard_daily_board(), Vec::new(), 0, false),
    }
}

#[allow(clippy::type_complexity)]
const fn modifier_localized_meta(
    modifier: DailyModifierKind,
) -> (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
) {
    match modifier {
        DailyModifierKind::HighGround => (
            "高地争夺",
            "高地爭奪",
            "Center High Ground",
            "中央高台戦",
            "中列三格为 +2 高地，站立其上的双方卡牌力量额外 +2。",
            "中列三格為 +2 高地，站立其上的雙方卡牌威力額外 +2。",
            "Center column tiles grant +2 power to any card placed on them.",
            "中央列3マスは高台(+2)。配置された両陣営のカードにパワー+2。",
        ),
        DailyModifierKind::TwinFlanks => (
            "双翼争锋",
            "雙翼爭鋒",
            "Twin Flanks",
            "両翼攻防",
            "上下两翼预置 2 阶棋子格，中央 B3 格为 +3 核心高地。",
            "上下兩翼預置 2 階棋子格，中央 B3 格為 +3 核心高地。",
            "Both wings start with rank-2 footholds around a +3 center nexus tile.",
            "上下レーンにランク2陣地、中央B3にパワー+3の要衝を初期配置。",
        ),
        DailyModifierKind::CentralAxis => (
            "高阶中轴",
            "高階中軸",
            "Royal Axis",
            "王の中軸",
            "中行预置 2–3 阶棋子格，开局即可围绕高费核心卡正面交锋。",
            "中列預置 2–3 階棋子格，開局即可圍繞高費核心卡正面交鋒。",
            "Center lane starts with rank 2–3 tiles for immediate heavyweight plays.",
            "中段にランク2〜3陣地を初期配置。開幕から高ランクカードが激突。",
        ),
        DailyModifierKind::SupportHand => (
            "魔晄援手",
            "魔晄援手",
            "Mako Reinforcements",
            "魔晄の援軍",
            "开局额外获得 2 张支援衍生手牌，利用手牌优势展开连携。",
            "開局額外獲得 2 張支援衍生手牌，利用手牌優勢展開連攜。",
            "Start with two extra support token cards in your opening hand.",
            "開始時に支援用の派生カード2枚が手札へ追加される特別ルール。",
        ),
        DailyModifierKind::IronRation => (
            "背水定量",
            "背水定量",
            "Iron Ration",
            "ドロー禁止の背水戦",
            "双方以 7 张起手牌开战，但对局期间禁用回合抽牌，每张手牌都至关重要。",
            "雙方以 7 張起手牌開戰，但對局期間禁用回合抽牌，每張手牌都至關重要。",
            "Both players begin with 7 cards in hand and turn draws are disabled.",
            "両者7枚の手札で開始し、ターン開始時のドローが無効となる極限戦。",
        ),
        DailyModifierKind::StandardDuel => (
            "每日正统对决",
            "每日正統對決",
            "Classic Daily Skirmish",
            "デイリー・クラシック戦",
            "标准 3×5 棋盘，所有玩家共享当日统一种子与统一公共牌组一决高下。",
            "標準 3×5 棋盤，所有玩家共享當日統一種子與統一公共牌組一決高下。",
            "Standard 3×5 board with today's unified seed, shared deck, and challenger.",
            "標準3×5盤面。世界中のプレイヤーと同一シード・共通デッキで腕試し。",
        ),
    }
}

fn build_balanced_daily_deck(
    rng: &mut Mulberry32,
    card_catalog: &CardCatalog,
) -> Result<Vec<CardId>, DailyError> {
    let mut r1 = Vec::new();
    let mut r2 = Vec::new();
    let mut r3 = Vec::new();
    let mut flex = Vec::new();
    let mut all_valid = Vec::new();

    for id in NUMBERED_CARD_MIN..=NUMBERED_CARD_MAX {
        let Some(card) = card_catalog.get(id) else {
            continue;
        };
        if card.rarity == Rarity::Token {
            continue;
        }
        all_valid.push(id);
        if card.placement == Placement::Replace || card.rarity == Rarity::Legendary {
            flex.push(id);
        } else {
            match card.cost {
                1 => r1.push(id),
                2 => r2.push(id),
                _ => r3.push(id),
            }
        }
    }

    if all_valid.is_empty() {
        return Err(DailyError::InsufficientCardPool);
    }

    let mut counts: BTreeMap<CardId, u8> = BTreeMap::new();
    let mut deck = Vec::with_capacity(DECK_SIZE);

    let mut pick_from = |pool: &[CardId], target: usize, rng: &mut Mulberry32| {
        if pool.is_empty() {
            return;
        }
        let mut shuffled = pool.to_vec();
        rng.shuffle(&mut shuffled);
        let mut added = 0usize;
        // Pass 1: prefer distinct cards; Pass 2: allow 2nd copy of Standard cards if needed.
        for pass in 0..2 {
            for &id in &shuffled {
                if added >= target || deck.len() >= DECK_SIZE {
                    return;
                }
                let cap = match card_catalog.get(id).map(|c| c.rarity) {
                    Some(Rarity::Legendary) => 1u8,
                    Some(Rarity::Standard) => 2u8,
                    _ => 0u8,
                };
                let cur = counts.get(&id).copied().unwrap_or(0);
                let allowed = if pass == 0 { 1.min(cap) } else { cap };
                if cur < allowed {
                    counts.insert(id, cur + 1);
                    deck.push(id);
                    added += 1;
                }
            }
        }
    };

    // Balanced 15-card curve: 6 R1 + 5 R2 + 2 R3 + 2 Flex (Replace / Legendary),
    // then fill any remaining slots if a custom test catalog has fewer cards in a tier.
    pick_from(&r1, 6, rng);
    pick_from(&r2, 5, rng);
    pick_from(&r3, 2, rng);
    pick_from(&flex, 2, rng);
    pick_from(&all_valid, DECK_SIZE, rng);
    drop(pick_from);
    if deck.len() != DECK_SIZE {
        return Err(DailyError::InsufficientCardPool);
    }

    deck.sort_unstable();
    Ok(deck)
}

/// Construct the deterministic opening `Position` for a Daily Challenge.
/// When `player_deck` is `None`, uses `spec.shared_deck` so every player receives the exact same
/// opening hand and draw sequence for that date. Pass `Some(custom_deck)` to practice with a
/// custom 15-card deck under today's rules and seed.
pub fn create_daily_opening_position_with_catalog(
    spec: &DailyChallengeSpec,
    player_deck: Option<&[CardId]>,
    first_player: Player,
    rules: RulesVersion,
    catalog: &CardCatalog,
) -> Result<Position, EngineError> {
    let p_deck = player_deck.unwrap_or(&spec.shared_deck);
    let dealt = create_game_with_catalog(
        [p_deck, &spec.opponent_deck],
        spec.seed,
        first_player,
        rules,
        catalog,
    )?;

    let [mut p1_hand, mut p2_hand] = dealt.hands;
    let [mut p1_deck, mut p2_deck] = dealt.decks;

    // For IronRation (no_turn_draw), draw extra opening cards from the top of both decks first.
    let extra_p1 = spec.extra_opening_draws.min(p1_deck.len());
    p1_hand.extend(p1_deck.drain(0..extra_p1));
    let extra_p2 = spec.extra_opening_draws.min(p2_deck.len());
    p2_hand.extend(p2_deck.drain(0..extra_p2));

    // Append any theme support tokens to P1's hand.
    p1_hand.extend_from_slice(&spec.bonus_player_hand);

    Ok(Position {
        seed: Some(spec.seed),
        phase: Some(Phase::Playing),
        turn: Some(first_player),
        passes: Some(0),
        board: Some(spec.opening_board.clone()),
        hands: [p1_hand, p2_hand],
        decks: Some([p1_deck, p2_deck]),
        discard: Some([Vec::new(), Vec::new()]),
        no_turn_draw: if spec.no_turn_draw { Some(true) } else { None },
    })
}

/// Construct a Daily Challenge opening `Position` using the embedded 166-card catalog.
pub fn create_daily_opening_position(
    spec: &DailyChallengeSpec,
    player_deck: Option<&[CardId]>,
    first_player: Player,
    rules: RulesVersion,
) -> Result<Position, EngineError> {
    create_daily_opening_position_with_catalog(
        spec,
        player_deck,
        first_player,
        rules,
        CardCatalog::embedded(),
    )
}

/// Start a stabilized Daily Challenge `Game` using `catalog`.
pub fn create_daily_game_with_catalog(
    spec: &DailyChallengeSpec,
    player_deck: Option<&[CardId]>,
    first_player: Player,
    rules: RulesVersion,
    catalog: &CardCatalog,
) -> Result<Game, EngineError> {
    let position = create_daily_opening_position_with_catalog(
        spec,
        player_deck,
        first_player,
        rules,
        catalog,
    )?;
    create_position_with_catalog(&position, rules, catalog)
}

/// Start a stabilized Daily Challenge `Game` using the embedded 166-card catalog.
pub fn create_daily_game(
    spec: &DailyChallengeSpec,
    player_deck: Option<&[CardId]>,
    first_player: Player,
    rules: RulesVersion,
) -> Result<Game, EngineError> {
    create_daily_game_with_catalog(
        spec,
        player_deck,
        first_player,
        rules,
        CardCatalog::embedded(),
    )
}

/// Start a replay-recordable Daily Challenge (`RecordedGame`, exports Replay v2) using `catalog`.
pub fn create_daily_recorded_game_with_catalog(
    spec: &DailyChallengeSpec,
    player_deck: Option<&[CardId]>,
    first_player: Player,
    rules: RulesVersion,
    catalog: &CardCatalog,
) -> Result<RecordedGame, EngineError> {
    let position = create_daily_opening_position_with_catalog(
        spec,
        player_deck,
        first_player,
        rules,
        catalog,
    )?;
    RecordedGame::create_position_with_catalog(&position, rules, catalog)
}

/// Start a replay-recordable Daily Challenge (`RecordedGame`) using the embedded 166-card catalog.
pub fn create_daily_recorded_game(
    spec: &DailyChallengeSpec,
    player_deck: Option<&[CardId]>,
    first_player: Player,
    rules: RulesVersion,
) -> Result<RecordedGame, EngineError> {
    create_daily_recorded_game_with_catalog(
        spec,
        player_deck,
        first_player,
        rules,
        CardCatalog::embedded(),
    )
}
