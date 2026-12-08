// SPDX-License-Identifier: GPL-3.0-only
//! Gold Saucer special-rule single-match challenges (6) and multi-round survival challenge
//! definitions (3) loaded from `gold_saucer.v1.json`, plus opening position constructors.

use crate::card::CardId;
use crate::catalog::{CardCatalog, NUMBERED_CARD_MAX, NUMBERED_CARD_MIN};
use crate::challengers::{ChallengerDifficulty, pick_4_locale};
use crate::engine::{
    EngineError, Game, Phase, Player, Position, PositionTile, ROWS, RulesVersion,
    create_game_with_catalog, create_position_with_catalog, validate_deck,
};
use crate::i18n::Locale;
use crate::puzzle::{
    deserialize_flexible_optional_position_tiles, deserialize_flexible_position_tiles,
};
use crate::replay::RecordedGame;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;
use thiserror::Error;

pub const GOLD_SAUCER_SCHEMA_VERSION: u32 = 1;
pub const FULL_GOLD_SAUCER_CHALLENGE_COUNT: usize = 6;
pub const FULL_SURVIVAL_CHALLENGE_COUNT: usize = 3;

const EMBEDDED_GOLD_SAUCER_JSON: &str = include_str!("../../../assets/data/gold_saucer.v1.json");

static EMBEDDED_GOLD_SAUCER_CATALOG: OnceLock<GoldSaucerCatalog> = OnceLock::new();

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum GoldSaucerError {
    #[error("failed to parse gold_saucer JSON: {0}")]
    Json(String),
    #[error("unsupported gold_saucer schema_version {0} (expected {GOLD_SAUCER_SCHEMA_VERSION})")]
    UnsupportedSchemaVersion(u32),
    #[error("invalid gold_saucer catalog: {0}")]
    InvalidCatalog(String),
    #[error("invalid deck for '{target_id}': {reason}")]
    InvalidDeck { target_id: String, reason: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GoldSaucerGimmick {
    Terrain,
    Formation,
    SupportHand,
}

impl GoldSaucerGimmick {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Terrain => "terrain",
            Self::Formation => "formation",
            Self::SupportHand => "support-hand",
        }
    }
}

/// Single-match Gold Saucer special-rule challenge definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoldSaucerChallengeDef {
    pub id: String,
    pub name_en: String,
    pub name_zh: String,
    #[serde(default)]
    pub name_zh_tw: String,
    #[serde(default)]
    pub name_ja: String,
    #[serde(default)]
    pub summary_en: String,
    #[serde(default)]
    pub summary_zh: String,
    #[serde(default)]
    pub summary_zh_tw: String,
    #[serde(default)]
    pub summary_ja: String,
    pub gimmick: GoldSaucerGimmick,
    pub reward_card_id: CardId,
    pub opponent_name_en: String,
    pub opponent_name_zh: String,
    #[serde(default)]
    pub opponent_name_zh_tw: String,
    #[serde(default)]
    pub opponent_name_ja: String,
    pub opponent_strategy: String,
    pub default_difficulty: ChallengerDifficulty,
    pub opponent_deck: Vec<CardId>,
    #[serde(deserialize_with = "deserialize_flexible_position_tiles")]
    pub opening_board: Vec<PositionTile>,
    #[serde(default)]
    pub bonus_player_hand: Vec<CardId>,
    #[serde(default)]
    pub no_turn_draw: bool,
}

impl GoldSaucerChallengeDef {
    pub fn name(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.name_zh,
            &self.name_zh_tw,
            &self.name_en,
            &self.name_ja,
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
}

/// Cumulative score thresholds for Survival medals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurvivalTargets {
    pub bronze: i64,
    pub silver: i64,
    pub gold: i64,
}

/// A single round specification inside a multi-round Survival gauntlet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurvivalRoundSpec {
    pub round: usize,
    pub opponent_name_en: String,
    pub opponent_name_zh: String,
    #[serde(default)]
    pub opponent_name_zh_tw: String,
    #[serde(default)]
    pub opponent_name_ja: String,
    pub opponent_strategy: String,
    pub difficulty: ChallengerDifficulty,
    pub opponent_deck: Vec<CardId>,
    pub draw_at_start: usize,
    #[serde(default)]
    pub no_turn_draw: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bonus_draw_row: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boss_id: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_flexible_optional_position_tiles"
    )]
    pub opening_board: Option<Vec<PositionTile>>,
}

impl SurvivalRoundSpec {
    pub fn opponent_name(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.opponent_name_zh,
            &self.opponent_name_zh_tw,
            &self.opponent_name_en,
            &self.opponent_name_ja,
        )
    }
}

/// Multi-round Gold Saucer Survival gauntlet definition (Boot Camp, Extreme, Nightmare).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurvivalChallengeDef {
    pub id: String,
    pub name_en: String,
    pub name_zh: String,
    #[serde(default)]
    pub name_zh_tw: String,
    #[serde(default)]
    pub name_ja: String,
    #[serde(default)]
    pub summary_en: String,
    #[serde(default)]
    pub summary_zh: String,
    #[serde(default)]
    pub summary_zh_tw: String,
    #[serde(default)]
    pub summary_ja: String,
    pub reward_card_id: CardId,
    pub targets: SurvivalTargets,
    pub rounds: Vec<SurvivalRoundSpec>,
}

impl SurvivalChallengeDef {
    pub fn name(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.name_zh,
            &self.name_zh_tw,
            &self.name_en,
            &self.name_ja,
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

    pub fn round(&self, round_number: usize) -> Option<&SurvivalRoundSpec> {
        round_number
            .checked_sub(1)
            .and_then(|idx| self.rounds.get(idx))
    }
}

/// Runtime-immutable catalog of Gold Saucer challenges (6) and Survival gauntlets (3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoldSaucerCatalog {
    schema_version: u32,
    source_project: String,
    source_version: String,
    rules_version: String,
    challenges: Vec<GoldSaucerChallengeDef>,
    challenge_index: BTreeMap<String, usize>,
    survival: Vec<SurvivalChallengeDef>,
    survival_index: BTreeMap<String, usize>,
}

#[derive(Deserialize)]
struct RawGoldSaucerCatalog {
    schema_version: u32,
    #[serde(default)]
    source_project: Option<String>,
    #[serde(default)]
    source_version: Option<String>,
    #[serde(default)]
    rules_version: Option<String>,
    #[serde(default)]
    challenge_count: Option<usize>,
    #[serde(default)]
    survival_count: Option<usize>,
    challenges: Vec<GoldSaucerChallengeDef>,
    survival: Vec<SurvivalChallengeDef>,
}

impl GoldSaucerCatalog {
    /// Compile-time embedded Gold Saucer catalog (6 special-rule challenges + 3 survival gauntlets).
    pub fn embedded() -> &'static Self {
        EMBEDDED_GOLD_SAUCER_CATALOG.get_or_init(|| {
            let catalog = Self::from_json_str(EMBEDDED_GOLD_SAUCER_JSON)
                .expect("embedded assets/data/gold_saucer.v1.json must be valid");
            assert_eq!(
                catalog.challenges().len(),
                FULL_GOLD_SAUCER_CHALLENGE_COUNT,
                "embedded gold_saucer catalog must contain {FULL_GOLD_SAUCER_CHALLENGE_COUNT} challenges"
            );
            assert_eq!(
                catalog.survival_challenges().len(),
                FULL_SURVIVAL_CHALLENGE_COUNT,
                "embedded gold_saucer catalog must contain {FULL_SURVIVAL_CHALLENGE_COUNT} survival gauntlets"
            );
            catalog
        })
    }

    /// Parse and validate a `gold_saucer.v1.json` document.
    pub fn from_json_str(json: &str) -> Result<Self, GoldSaucerError> {
        let raw: RawGoldSaucerCatalog =
            serde_json::from_str(json).map_err(|e| GoldSaucerError::Json(e.to_string()))?;
        if raw.schema_version != GOLD_SAUCER_SCHEMA_VERSION {
            return Err(GoldSaucerError::UnsupportedSchemaVersion(
                raw.schema_version,
            ));
        }
        if let Some(expected) = raw.challenge_count
            && expected != raw.challenges.len()
        {
            return Err(GoldSaucerError::InvalidCatalog(format!(
                "challenge_count mismatch: header declares {expected}, found {}",
                raw.challenges.len()
            )));
        }
        if let Some(expected) = raw.survival_count
            && expected != raw.survival.len()
        {
            return Err(GoldSaucerError::InvalidCatalog(format!(
                "survival_count mismatch: header declares {expected}, found {}",
                raw.survival.len()
            )));
        }

        let mut challenge_index = BTreeMap::new();
        for (idx, ch) in raw.challenges.iter().enumerate() {
            if ch.id.trim().is_empty() {
                return Err(GoldSaucerError::InvalidCatalog(
                    "challenge id must not be empty".into(),
                ));
            }
            if challenge_index.insert(ch.id.clone(), idx).is_some() {
                return Err(GoldSaucerError::InvalidCatalog(format!(
                    "duplicate challenge id '{}'",
                    ch.id
                )));
            }
            if ch.opening_board.is_empty() {
                return Err(GoldSaucerError::InvalidCatalog(format!(
                    "challenge '{}' opening_board must not be empty",
                    ch.id
                )));
            }
        }

        let mut survival_index = BTreeMap::new();
        for (idx, surv) in raw.survival.iter().enumerate() {
            if surv.id.trim().is_empty() {
                return Err(GoldSaucerError::InvalidCatalog(
                    "survival id must not be empty".into(),
                ));
            }
            if survival_index.insert(surv.id.clone(), idx).is_some() {
                return Err(GoldSaucerError::InvalidCatalog(format!(
                    "duplicate survival id '{}'",
                    surv.id
                )));
            }
            if surv.rounds.is_empty() {
                return Err(GoldSaucerError::InvalidCatalog(format!(
                    "survival '{}' must define at least one round",
                    surv.id
                )));
            }
            if !(surv.targets.bronze <= surv.targets.silver
                && surv.targets.silver <= surv.targets.gold)
            {
                return Err(GoldSaucerError::InvalidCatalog(format!(
                    "survival '{}' medal targets must be non-decreasing",
                    surv.id
                )));
            }
            for (r_idx, round) in surv.rounds.iter().enumerate() {
                if round.round != r_idx + 1 {
                    return Err(GoldSaucerError::InvalidCatalog(format!(
                        "survival '{}' round index mismatch: expected {}, found {}",
                        surv.id,
                        r_idx + 1,
                        round.round
                    )));
                }
                if let Some(bonus_row) = round.bonus_draw_row
                    && bonus_row >= ROWS
                {
                    return Err(GoldSaucerError::InvalidCatalog(format!(
                        "survival '{}' round {} bonus_draw_row {bonus_row} out of bounds",
                        surv.id, round.round
                    )));
                }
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
            challenges: raw.challenges,
            challenge_index,
            survival: raw.survival,
            survival_index,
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

    pub fn challenges(&self) -> &[GoldSaucerChallengeDef] {
        &self.challenges
    }

    pub fn challenge(&self, id: &str) -> Option<&GoldSaucerChallengeDef> {
        self.challenge_index
            .get(id)
            .map(|&idx| &self.challenges[idx])
    }

    pub fn survival_challenges(&self) -> &[SurvivalChallengeDef] {
        &self.survival
    }

    pub fn survival(&self, id: &str) -> Option<&SurvivalChallengeDef> {
        self.survival_index.get(id).map(|&idx| &self.survival[idx])
    }

    /// Validate that every Gold Saucer challenge and Survival round opponent deck passes
    /// 15-card Queen's Blood deck legality rules and every bonus hand card exists in `catalog`.
    pub fn validate_decks(&self, card_catalog: &CardCatalog) -> Result<(), GoldSaucerError> {
        for ch in &self.challenges {
            validate_opponent_deck(&ch.id, &ch.opponent_deck, card_catalog)?;
            for &bonus_id in &ch.bonus_player_hand {
                if card_catalog.get(bonus_id).is_none() {
                    return Err(GoldSaucerError::InvalidDeck {
                        target_id: ch.id.clone(),
                        reason: format!("bonus_player_hand card #{bonus_id} missing from catalog"),
                    });
                }
            }
        }
        for surv in &self.survival {
            for round in &surv.rounds {
                let target = format!("{}:round-{}", surv.id, round.round);
                validate_opponent_deck(&target, &round.opponent_deck, card_catalog)?;
            }
        }
        Ok(())
    }
}

fn validate_opponent_deck(
    target_id: &str,
    deck: &[CardId],
    card_catalog: &CardCatalog,
) -> Result<(), GoldSaucerError> {
    validate_deck(deck, card_catalog).map_err(|err| GoldSaucerError::InvalidDeck {
        target_id: target_id.to_string(),
        reason: err.to_string(),
    })?;
    for &card_id in deck {
        if !(NUMBERED_CARD_MIN..=NUMBERED_CARD_MAX).contains(&card_id) {
            return Err(GoldSaucerError::InvalidDeck {
                target_id: target_id.to_string(),
                reason: format!("card #{card_id} is outside numbered card range 1..=145"),
            });
        }
    }
    Ok(())
}

/// Construct the opening `Position` for a Gold Saucer special-rule single-match challenge:
/// - Validates both `player_deck` and `challenge.opponent_deck` via `create_game_with_catalog`
/// - Deterministically shuffles both decks with `Mulberry32(seed)` and deals 5 opening cards each
/// - Appends `challenge.bonus_player_hand` (if any) to P1's opening hand
/// - Applies `challenge.opening_board` (including `tile_bonus` terrain and preplaced cards/pawns)
///   and `challenge.no_turn_draw` in `Phase::Playing`.
pub fn create_gold_saucer_opening_position_with_catalog(
    challenge: &GoldSaucerChallengeDef,
    player_deck: &[CardId],
    seed: u32,
    first_player: Player,
    rules: RulesVersion,
    catalog: &CardCatalog,
) -> Result<Position, EngineError> {
    let dealt = create_game_with_catalog(
        [player_deck, &challenge.opponent_deck],
        seed,
        first_player,
        rules,
        catalog,
    )?;
    let [mut player_hand, opponent_hand] = dealt.hands;
    player_hand.extend_from_slice(&challenge.bonus_player_hand);
    Ok(Position {
        seed: Some(seed),
        phase: Some(Phase::Playing),
        turn: Some(first_player),
        passes: Some(0),
        board: Some(challenge.opening_board.clone()),
        hands: [player_hand, opponent_hand],
        decks: Some(dealt.decks),
        discard: Some([Vec::new(), Vec::new()]),
        no_turn_draw: if challenge.no_turn_draw {
            Some(true)
        } else {
            None
        },
    })
}

/// Construct a Gold Saucer challenge opening `Position` using the embedded 166-card catalog.
pub fn create_gold_saucer_opening_position(
    challenge: &GoldSaucerChallengeDef,
    player_deck: &[CardId],
    seed: u32,
    first_player: Player,
    rules: RulesVersion,
) -> Result<Position, EngineError> {
    create_gold_saucer_opening_position_with_catalog(
        challenge,
        player_deck,
        seed,
        first_player,
        rules,
        CardCatalog::embedded(),
    )
}

/// Start a stabilized Gold Saucer challenge `Game` using `catalog`.
pub fn create_gold_saucer_game_with_catalog(
    challenge: &GoldSaucerChallengeDef,
    player_deck: &[CardId],
    seed: u32,
    first_player: Player,
    rules: RulesVersion,
    catalog: &CardCatalog,
) -> Result<Game, EngineError> {
    let position = create_gold_saucer_opening_position_with_catalog(
        challenge,
        player_deck,
        seed,
        first_player,
        rules,
        catalog,
    )?;
    create_position_with_catalog(&position, rules, catalog)
}

/// Start a stabilized Gold Saucer challenge `Game` using the embedded 166-card catalog.
pub fn create_gold_saucer_game(
    challenge: &GoldSaucerChallengeDef,
    player_deck: &[CardId],
    seed: u32,
    first_player: Player,
    rules: RulesVersion,
) -> Result<Game, EngineError> {
    create_gold_saucer_game_with_catalog(
        challenge,
        player_deck,
        seed,
        first_player,
        rules,
        CardCatalog::embedded(),
    )
}

/// Start a replay-recordable Gold Saucer challenge (`RecordedGame`, exports Replay v2).
pub fn create_gold_saucer_recorded_game_with_catalog(
    challenge: &GoldSaucerChallengeDef,
    player_deck: &[CardId],
    seed: u32,
    first_player: Player,
    rules: RulesVersion,
    catalog: &CardCatalog,
) -> Result<RecordedGame, EngineError> {
    let position = create_gold_saucer_opening_position_with_catalog(
        challenge,
        player_deck,
        seed,
        first_player,
        rules,
        catalog,
    )?;
    RecordedGame::create_position_with_catalog(&position, rules, catalog)
}

/// Start a replay-recordable Gold Saucer challenge (`RecordedGame`) using the embedded catalog.
pub fn create_gold_saucer_recorded_game(
    challenge: &GoldSaucerChallengeDef,
    player_deck: &[CardId],
    seed: u32,
    first_player: Player,
    rules: RulesVersion,
) -> Result<RecordedGame, EngineError> {
    create_gold_saucer_recorded_game_with_catalog(
        challenge,
        player_deck,
        seed,
        first_player,
        rules,
        CardCatalog::embedded(),
    )
}
