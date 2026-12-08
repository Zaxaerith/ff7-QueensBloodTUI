// SPDX-License-Identifier: GPL-3.0-only
//! World Tour challenger & Boss catalog (`challengers.v1.json`) and Boss opening constructors
//! aligned with `FF7QueensBloodClassic/src/boss-challengers.ts`.

use crate::card::CardId;
use crate::catalog::{CardCatalog, NUMBERED_CARD_MAX, NUMBERED_CARD_MIN};
use crate::engine::{
    EngineError, Game, Phase, Player, Position, PositionTile, RulesVersion,
    create_game_with_catalog, create_position_with_catalog, validate_deck,
};
use crate::i18n::Locale;
use crate::puzzle::{deserialize_flexible_phase, deserialize_flexible_position_tiles};
use crate::replay::RecordedGame;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;
use thiserror::Error;

pub const CHALLENGER_SCHEMA_VERSION: u32 = 1;
pub const FULL_REGION_COUNT: usize = 9;
pub const FULL_CHALLENGER_COUNT: usize = 33;
pub const FULL_BOSS_COUNT: usize = 1;
pub const SHADOWBLOOD_QUEEN_ID: &str = "shadowblood-queen";
pub const SHADOWBLOOD_QUEEN_CARD_ID: CardId = 145;
pub const SHADOWBLOOD_QUEEN_ROW: usize = 1;
pub const SHADOWBLOOD_QUEEN_COL: usize = 4;

const EMBEDDED_CHALLENGERS_JSON: &str = include_str!("../../../assets/data/challengers.v1.json");

static EMBEDDED_CHALLENGER_CATALOG: OnceLock<ChallengerCatalog> = OnceLock::new();

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ChallengerError {
    #[error("failed to parse challengers JSON: {0}")]
    Json(String),
    #[error("unsupported challengers schema_version {0} (expected {CHALLENGER_SCHEMA_VERSION})")]
    UnsupportedSchemaVersion(u32),
    #[error("invalid challenger catalog: {0}")]
    InvalidCatalog(String),
    #[error("invalid deck for '{npc_id}': {reason}")]
    InvalidDeck { npc_id: String, reason: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChallengerTier {
    Beginner,
    Intermediate,
    Advanced,
    Boss,
}

impl ChallengerTier {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Beginner => "beginner",
            Self::Intermediate => "intermediate",
            Self::Advanced => "advanced",
            Self::Boss => "boss",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChallengerDifficulty {
    Easy,
    Normal,
    Hard,
}

impl ChallengerDifficulty {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Easy => "easy",
            Self::Normal => "normal",
            Self::Hard => "hard",
        }
    }
}

/// World Tour region metadata (9 regions from Kalm to Nibel).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionInfo {
    pub id: String,
    pub name_en: String,
    pub name_zh: String,
    #[serde(default)]
    pub name_zh_tw: String,
    #[serde(default)]
    pub name_ja: String,
}

impl RegionInfo {
    pub fn name(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.name_zh,
            &self.name_zh_tw,
            &self.name_en,
            &self.name_ja,
        )
    }
}

/// Standard World Tour NPC challenger definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChallengerDef {
    pub npc_id: String,
    pub name_en: String,
    pub name_zh: String,
    #[serde(default)]
    pub name_zh_tw: String,
    #[serde(default)]
    pub name_ja: String,
    pub region: String,
    pub tier: ChallengerTier,
    pub strategy: String,
    pub difficulty_default: ChallengerDifficulty,
    pub reward_card_id: CardId,
    #[serde(default)]
    pub keeper: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub challenge_group_id: Option<String>,
    #[serde(default)]
    pub tactic_cards: Vec<CardId>,
    #[serde(default)]
    pub tactic_en: String,
    #[serde(default)]
    pub tactic_zh: String,
    #[serde(default)]
    pub tactic_zh_tw: String,
    #[serde(default)]
    pub tactic_ja: String,
    pub deck: Vec<CardId>,
}

impl ChallengerDef {
    pub fn name(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.name_zh,
            &self.name_zh_tw,
            &self.name_en,
            &self.name_ja,
        )
    }

    pub fn tactic(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.tactic_zh,
            &self.tactic_zh_tw,
            &self.tactic_en,
            &self.tactic_ja,
        )
    }
}

/// Special Boss challenger definition (e.g., Shadowblood Queen with `#145` pre-placed at B5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BossChallengerDef {
    pub npc_id: String,
    pub name_en: String,
    pub name_zh: String,
    #[serde(default)]
    pub name_zh_tw: String,
    #[serde(default)]
    pub name_ja: String,
    pub region: String,
    pub tier: ChallengerTier,
    pub strategy: String,
    pub difficulty_default: ChallengerDifficulty,
    pub reward_card_id: CardId,
    #[serde(default)]
    pub battle_background_id: String,
    #[serde(default)]
    pub tactic_cards: Vec<CardId>,
    #[serde(default)]
    pub rule_summary_en: String,
    #[serde(default)]
    pub rule_summary_zh: String,
    #[serde(default)]
    pub rule_summary_zh_tw: String,
    #[serde(default)]
    pub rule_summary_ja: String,
    #[serde(default)]
    pub tactic_en: String,
    #[serde(default)]
    pub tactic_zh: String,
    #[serde(default)]
    pub tactic_zh_tw: String,
    #[serde(default)]
    pub tactic_ja: String,
    pub deck: Vec<CardId>,
    #[serde(
        default = "default_boss_opening_phase",
        deserialize_with = "deserialize_flexible_phase"
    )]
    pub opening_phase: Phase,
    #[serde(deserialize_with = "deserialize_flexible_position_tiles")]
    pub opening_board: Vec<PositionTile>,
}

fn default_boss_opening_phase() -> Phase {
    Phase::Mulligan
}

pub(crate) fn pick_4_locale<'a>(
    locale: Locale,
    zh_cn: &'a str,
    zh_tw: &'a str,
    en: &'a str,
    ja: &'a str,
) -> &'a str {
    match locale {
        Locale::ZhCn => {
            if !zh_cn.is_empty() {
                zh_cn
            } else {
                en
            }
        }
        Locale::ZhTw => {
            if !zh_tw.is_empty() {
                zh_tw
            } else if !zh_cn.is_empty() {
                zh_cn
            } else {
                en
            }
        }
        Locale::En => {
            if !en.is_empty() {
                en
            } else {
                zh_cn
            }
        }
        Locale::Ja => {
            if !ja.is_empty() {
                ja
            } else {
                en
            }
        }
    }
}

impl BossChallengerDef {
    pub fn name(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.name_zh,
            &self.name_zh_tw,
            &self.name_en,
            &self.name_ja,
        )
    }

    pub fn tactic(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.tactic_zh,
            &self.tactic_zh_tw,
            &self.tactic_en,
            &self.tactic_ja,
        )
    }

    pub fn rule_summary(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.rule_summary_zh,
            &self.rule_summary_zh_tw,
            &self.rule_summary_en,
            &self.rule_summary_ja,
        )
    }
}

/// Runtime-immutable catalog of World Tour regions, 33 challengers, and Boss encounters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChallengerCatalog {
    schema_version: u32,
    source_project: String,
    source_version: String,
    rules_version: String,
    strategies: Vec<String>,
    regions: Vec<RegionInfo>,
    region_index: BTreeMap<String, usize>,
    challengers: Vec<ChallengerDef>,
    challenger_index: BTreeMap<String, usize>,
    bosses: Vec<BossChallengerDef>,
    boss_index: BTreeMap<String, usize>,
}

#[derive(Deserialize)]
struct RawChallengerCatalogDocument {
    schema_version: u32,
    #[serde(default)]
    source_project: Option<String>,
    #[serde(default)]
    source_version: Option<String>,
    #[serde(default)]
    rules_version: Option<String>,
    #[serde(default)]
    challenger_count: Option<usize>,
    #[serde(default)]
    boss_count: Option<usize>,
    #[serde(default)]
    strategies: Vec<String>,
    #[serde(default)]
    regions: Vec<RegionInfo>,
    #[serde(default)]
    challengers: Vec<ChallengerDef>,
    #[serde(default)]
    bosses: Vec<BossChallengerDef>,
}

impl ChallengerCatalog {
    /// Compile-time embedded World Tour & Boss challenger catalog (9 regions, 33 challengers,
    /// 1 Boss `shadowblood-queen`).
    pub fn embedded() -> &'static Self {
        EMBEDDED_CHALLENGER_CATALOG.get_or_init(|| {
            let catalog = Self::from_json_str(EMBEDDED_CHALLENGERS_JSON)
                .expect("embedded assets/data/challengers.v1.json must be valid");
            assert_eq!(
                catalog.regions().len(),
                FULL_REGION_COUNT,
                "embedded challenger catalog must contain {FULL_REGION_COUNT} regions"
            );
            assert_eq!(
                catalog.challengers().len(),
                FULL_CHALLENGER_COUNT,
                "embedded challenger catalog must contain {FULL_CHALLENGER_COUNT} challengers"
            );
            assert_eq!(
                catalog.bosses().len(),
                FULL_BOSS_COUNT,
                "embedded challenger catalog must contain {FULL_BOSS_COUNT} boss"
            );
            assert!(
                catalog.boss(SHADOWBLOOD_QUEEN_ID).is_some(),
                "embedded challenger catalog must contain '{SHADOWBLOOD_QUEEN_ID}'"
            );
            catalog
        })
    }

    /// Parse and validate a `challengers.v1.json` document.
    pub fn from_json_str(json: &str) -> Result<Self, ChallengerError> {
        let raw: RawChallengerCatalogDocument =
            serde_json::from_str(json).map_err(|e| ChallengerError::Json(e.to_string()))?;
        if raw.schema_version != CHALLENGER_SCHEMA_VERSION {
            return Err(ChallengerError::UnsupportedSchemaVersion(
                raw.schema_version,
            ));
        }
        if let Some(expected) = raw.challenger_count
            && expected != raw.challengers.len()
        {
            return Err(ChallengerError::InvalidCatalog(format!(
                "challenger_count mismatch: header declares {expected}, found {}",
                raw.challengers.len()
            )));
        }
        if let Some(expected) = raw.boss_count
            && expected != raw.bosses.len()
        {
            return Err(ChallengerError::InvalidCatalog(format!(
                "boss_count mismatch: header declares {expected}, found {}",
                raw.bosses.len()
            )));
        }

        let strategy_set: BTreeSet<&str> = raw.strategies.iter().map(String::as_str).collect();

        let mut region_index = BTreeMap::new();
        for (idx, region) in raw.regions.iter().enumerate() {
            if region.id.trim().is_empty() {
                return Err(ChallengerError::InvalidCatalog(
                    "region id must not be empty".into(),
                ));
            }
            if region_index.insert(region.id.clone(), idx).is_some() {
                return Err(ChallengerError::InvalidCatalog(format!(
                    "duplicate region id '{}'",
                    region.id
                )));
            }
        }

        let mut challenger_index = BTreeMap::new();
        for (idx, npc) in raw.challengers.iter().enumerate() {
            if npc.npc_id.trim().is_empty() {
                return Err(ChallengerError::InvalidCatalog(
                    "challenger npc_id must not be empty".into(),
                ));
            }
            if challenger_index.insert(npc.npc_id.clone(), idx).is_some() {
                return Err(ChallengerError::InvalidCatalog(format!(
                    "duplicate challenger npc_id '{}'",
                    npc.npc_id
                )));
            }
            if !region_index.contains_key(&npc.region) {
                return Err(ChallengerError::InvalidCatalog(format!(
                    "challenger '{}' references unknown region '{}'",
                    npc.npc_id, npc.region
                )));
            }
            if !strategy_set.is_empty() && !strategy_set.contains(npc.strategy.as_str()) {
                return Err(ChallengerError::InvalidCatalog(format!(
                    "challenger '{}' references undeclared strategy '{}'",
                    npc.npc_id, npc.strategy
                )));
            }
        }

        let mut boss_index = BTreeMap::new();
        for (idx, boss) in raw.bosses.iter().enumerate() {
            if boss.npc_id.trim().is_empty() {
                return Err(ChallengerError::InvalidCatalog(
                    "boss npc_id must not be empty".into(),
                ));
            }
            if boss_index.insert(boss.npc_id.clone(), idx).is_some() {
                return Err(ChallengerError::InvalidCatalog(format!(
                    "duplicate boss npc_id '{}'",
                    boss.npc_id
                )));
            }
            if challenger_index.contains_key(&boss.npc_id) {
                return Err(ChallengerError::InvalidCatalog(format!(
                    "boss npc_id '{}' collides with standard challenger",
                    boss.npc_id
                )));
            }
            if !strategy_set.is_empty() && !strategy_set.contains(boss.strategy.as_str()) {
                return Err(ChallengerError::InvalidCatalog(format!(
                    "boss '{}' references undeclared strategy '{}'",
                    boss.npc_id, boss.strategy
                )));
            }
            if boss.opening_board.is_empty() {
                return Err(ChallengerError::InvalidCatalog(format!(
                    "boss '{}' opening_board must not be empty",
                    boss.npc_id
                )));
            }
        }

        Ok(Self {
            schema_version: raw.schema_version,
            source_project: raw
                .source_project
                .unwrap_or_else(|| "FF7QueensBloodClassic".into()),
            source_version: raw.source_version.unwrap_or_default(),
            rules_version: raw
                .rules_version
                .unwrap_or_else(|| "qb-classic-turn-draw-v1".into()),
            strategies: raw.strategies,
            regions: raw.regions,
            region_index,
            challengers: raw.challengers,
            challenger_index,
            bosses: raw.bosses,
            boss_index,
        })
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub fn source_project(&self) -> &str {
        &self.source_project
    }

    pub fn source_version(&self) -> &str {
        &self.source_version
    }

    pub fn rules_version(&self) -> &str {
        &self.rules_version
    }

    pub fn strategies(&self) -> &[String] {
        &self.strategies
    }

    pub fn regions(&self) -> &[RegionInfo] {
        &self.regions
    }

    pub fn region(&self, id: &str) -> Option<&RegionInfo> {
        self.region_index.get(id).map(|&idx| &self.regions[idx])
    }

    pub fn challengers(&self) -> &[ChallengerDef] {
        &self.challengers
    }

    pub fn challenger(&self, npc_id: &str) -> Option<&ChallengerDef> {
        self.challenger_index
            .get(npc_id)
            .map(|&idx| &self.challengers[idx])
    }

    pub fn challengers_in_region(&self, region_id: &str) -> Vec<&ChallengerDef> {
        self.challengers
            .iter()
            .filter(|npc| npc.region == region_id)
            .collect()
    }

    pub fn bosses(&self) -> &[BossChallengerDef] {
        &self.bosses
    }

    pub fn boss(&self, npc_id: &str) -> Option<&BossChallengerDef> {
        self.boss_index.get(npc_id).map(|&idx| &self.bosses[idx])
    }

    /// Convenience accessor for the Shadowblood Queen final Boss encounter.
    pub fn shadowblood_queen(&self) -> Option<&BossChallengerDef> {
        self.boss(SHADOWBLOOD_QUEEN_ID)
    }

    /// Validate that every challenger and Boss deck passes Queen's Blood 15-card deck legality
    /// rules against `card_catalog` and uses only numbered cards (`1..=145`).
    pub fn validate_decks(&self, card_catalog: &CardCatalog) -> Result<(), ChallengerError> {
        for npc in &self.challengers {
            validate_npc_deck(&npc.npc_id, &npc.deck, card_catalog)?;
        }
        for boss in &self.bosses {
            validate_npc_deck(&boss.npc_id, &boss.deck, card_catalog)?;
        }
        Ok(())
    }
}

fn validate_npc_deck(
    npc_id: &str,
    deck: &[CardId],
    card_catalog: &CardCatalog,
) -> Result<(), ChallengerError> {
    validate_deck(deck, card_catalog).map_err(|err| ChallengerError::InvalidDeck {
        npc_id: npc_id.to_string(),
        reason: err.to_string(),
    })?;
    for &card_id in deck {
        if !(NUMBERED_CARD_MIN..=NUMBERED_CARD_MAX).contains(&card_id) {
            return Err(ChallengerError::InvalidDeck {
                npc_id: npc_id.to_string(),
                reason: format!("card #{card_id} is outside numbered card range 1..=145"),
            });
        }
    }
    Ok(())
}

/// Construct the Boss opening `Position` (aligned with `FF7QueensBloodClassic/src/boss-challengers.ts`):
/// - Validates both `player_deck` and `boss.deck` via `create_game_with_catalog`
/// - Deterministically shuffles both decks with `Mulberry32(seed)` and deals 5 opening cards each
/// - Applies `boss.opening_phase` (`Phase::Mulligan`) and `boss.opening_board` (for Shadowblood
///   Queen, pre-placing `#145 Shadowblood Queen` on B5 `(row 1, col 4)` with flanked P2 pawns).
pub fn create_boss_opening_position_with_catalog(
    boss: &BossChallengerDef,
    player_deck: &[CardId],
    seed: u32,
    first_player: Player,
    rules: RulesVersion,
    catalog: &CardCatalog,
) -> Result<Position, EngineError> {
    let dealt = create_game_with_catalog(
        [player_deck, &boss.deck],
        seed,
        first_player,
        rules,
        catalog,
    )?;
    Ok(Position {
        seed: Some(seed),
        phase: Some(boss.opening_phase),
        turn: Some(first_player),
        passes: Some(0),
        board: Some(boss.opening_board.clone()),
        hands: dealt.hands,
        decks: Some(dealt.decks),
        discard: Some([Vec::new(), Vec::new()]),
        no_turn_draw: None,
    })
}

/// Construct the Boss opening `Position` using the embedded 166-card catalog.
pub fn create_boss_opening_position(
    boss: &BossChallengerDef,
    player_deck: &[CardId],
    seed: u32,
    first_player: Player,
    rules: RulesVersion,
) -> Result<Position, EngineError> {
    create_boss_opening_position_with_catalog(
        boss,
        player_deck,
        seed,
        first_player,
        rules,
        CardCatalog::embedded(),
    )
}

/// Start a stabilized Boss `Game` directly from `boss` and `player_deck` using `catalog`.
pub fn create_boss_game_with_catalog(
    boss: &BossChallengerDef,
    player_deck: &[CardId],
    seed: u32,
    first_player: Player,
    rules: RulesVersion,
    catalog: &CardCatalog,
) -> Result<Game, EngineError> {
    let position = create_boss_opening_position_with_catalog(
        boss,
        player_deck,
        seed,
        first_player,
        rules,
        catalog,
    )?;
    create_position_with_catalog(&position, rules, catalog)
}

/// Start a stabilized Boss `Game` using the embedded 166-card catalog.
pub fn create_boss_game(
    boss: &BossChallengerDef,
    player_deck: &[CardId],
    seed: u32,
    first_player: Player,
    rules: RulesVersion,
) -> Result<Game, EngineError> {
    create_boss_game_with_catalog(
        boss,
        player_deck,
        seed,
        first_player,
        rules,
        CardCatalog::embedded(),
    )
}

/// Start a replay-recordable Boss match (`RecordedGame`) using `catalog` (exports Replay v2).
pub fn create_boss_recorded_game_with_catalog(
    boss: &BossChallengerDef,
    player_deck: &[CardId],
    seed: u32,
    first_player: Player,
    rules: RulesVersion,
    catalog: &CardCatalog,
) -> Result<RecordedGame, EngineError> {
    let position = create_boss_opening_position_with_catalog(
        boss,
        player_deck,
        seed,
        first_player,
        rules,
        catalog,
    )?;
    RecordedGame::create_position_with_catalog(&position, rules, catalog)
}

/// Start a replay-recordable Boss match (`RecordedGame`) using the embedded 166-card catalog.
pub fn create_boss_recorded_game(
    boss: &BossChallengerDef,
    player_deck: &[CardId],
    seed: u32,
    first_player: Player,
    rules: RulesVersion,
) -> Result<RecordedGame, EngineError> {
    create_boss_recorded_game_with_catalog(
        boss,
        player_deck,
        seed,
        first_player,
        rules,
        CardCatalog::embedded(),
    )
}
