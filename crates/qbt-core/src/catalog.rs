// SPDX-License-Identifier: GPL-3.0-only
//! Contract 1 card catalog loader (`cards.v1.json`) supporting all 145 numbered cards,
//! 21 derived tokens, 8 official presets, and every FF7QueensBloodClassic ability primitive.

use crate::card::{
    Ability, Action, Amount, CardDef, CardId, CardStatus, Condition, Offset, Placement, Rarity,
    ScorePolicy, Selector, SelectorScope, Side, Trigger, all_sample_cards,
};
use crate::i18n::{Locale, describe_card_summary};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;
use thiserror::Error;

pub const CATALOG_SCHEMA_VERSION: u32 = 1;
pub const NUMBERED_CARD_MIN: CardId = 1;
pub const NUMBERED_CARD_MAX: CardId = 145;
pub const FULL_NUMBERED_COUNT: usize = 145;
pub const FULL_TOKEN_COUNT: usize = 21;
pub const FULL_CATALOG_COUNT: usize = FULL_NUMBERED_COUNT + FULL_TOKEN_COUNT;

#[derive(Debug, Error)]
pub enum CatalogError {
    #[error("failed to parse catalog JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported catalog schema_version {0} (expected {CATALOG_SCHEMA_VERSION})")]
    UnsupportedSchemaVersion(u32),
    #[error("duplicate card id #{0} in catalog")]
    DuplicateCardId(CardId),
    #[error("invalid card #{id}: {reason}")]
    InvalidCard { id: CardId, reason: String },
    #[error("card #{card_id} references missing card #{target}")]
    MissingReferencedCard { card_id: CardId, target: CardId },
    #[error("invalid preset '{preset_id}': {reason}")]
    InvalidPreset { preset_id: String, reason: String },
    #[error("invalid i18n card id key '{0}'")]
    InvalidI18nKey(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeckPreset {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub name_zh_tw: String,
    #[serde(default)]
    pub name_ja: String,
    pub cards: Vec<CardId>,
}

impl DeckPreset {
    /// Return the localized preset display name with graceful fallback.
    pub fn localized_name(&self, locale: Locale) -> &str {
        match locale {
            Locale::ZhCn => {
                if !self.name.is_empty() {
                    &self.name
                } else {
                    &self.name_en
                }
            }
            Locale::ZhTw => {
                if !self.name_zh_tw.is_empty() {
                    &self.name_zh_tw
                } else if !self.name.is_empty() {
                    &self.name
                } else {
                    &self.name_en
                }
            }
            Locale::En => {
                if !self.name_en.is_empty() {
                    &self.name_en
                } else {
                    &self.name
                }
            }
            Locale::Ja => {
                if !self.name_ja.is_empty() {
                    &self.name_ja
                } else if !self.name_en.is_empty() {
                    &self.name_en
                } else {
                    &self.name
                }
            }
        }
    }
}

/// Runtime-immutable card catalog loaded from Contract 1 JSON or constructed in memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardCatalog {
    schema_version: u32,
    source_project: String,
    source_version: String,
    rules_version: String,
    cards: BTreeMap<CardId, CardDef>,
    playable_ids: Vec<CardId>,
    token_ids: Vec<CardId>,
    generated_by: BTreeMap<CardId, Vec<CardId>>,
    presets: Vec<DeckPreset>,
}

const EMBEDDED_CARDS_JSON: &str = include_str!("../../../assets/data/cards.v1.json");
const EMBEDDED_NAMES_EN_JSON: &str = include_str!("../../../assets/i18n/cards.en.json");
const EMBEDDED_NAMES_ZH_CN_JSON: &str = include_str!("../../../assets/i18n/cards.zh-CN.json");

static SAMPLE_CATALOG: OnceLock<CardCatalog> = OnceLock::new();
static EMBEDDED_CATALOG: OnceLock<CardCatalog> = OnceLock::new();

impl CardCatalog {
    /// Compile-time embedded full 166-card catalog (145 numbered + 21 tokens + 8 official presets),
    /// overlaid with English and Simplified Chinese card names and AST-generated ability summaries.
    pub fn embedded() -> &'static Self {
        EMBEDDED_CATALOG.get_or_init(|| {
            let mut catalog = Self::from_json_str(EMBEDDED_CARDS_JSON)
                .expect("embedded assets/data/cards.v1.json must be valid Contract 1 JSON");
            catalog
                .apply_en_names_json(EMBEDDED_NAMES_EN_JSON)
                .expect("embedded assets/i18n/cards.en.json must be valid");
            catalog
                .apply_zh_names_json(EMBEDDED_NAMES_ZH_CN_JSON)
                .expect("embedded assets/i18n/cards.zh-CN.json must be valid");
            catalog
                .validate_full_166()
                .expect("embedded catalog must contain all 145 numbered + 21 token cards");
            catalog.refresh_descriptions();
            catalog
        })
    }

    /// Built-in 8 sample cards + 3 Diamond Dust tokens (Contract 3 backward-compatible sample pool).
    pub fn sample_default() -> &'static Self {
        SAMPLE_CATALOG.get_or_init(|| {
            Self::from_cards(all_sample_cards().to_vec())
                .expect("built-in sample catalog must always be valid")
        })
    }

    /// Construct a catalog directly from an in-memory list of `CardDef`s (validating references).
    pub fn from_cards(defs: Vec<CardDef>) -> Result<Self, CatalogError> {
        let mut cards = BTreeMap::new();
        let mut playable_ids = Vec::new();
        let mut token_ids = Vec::new();
        for def in defs {
            validate_card_def(&def)?;
            if cards.contains_key(&def.id) {
                return Err(CatalogError::DuplicateCardId(def.id));
            }
            if def.rarity == Rarity::Token {
                token_ids.push(def.id);
            } else {
                playable_ids.push(def.id);
            }
            cards.insert(def.id, def);
        }
        playable_ids.sort_unstable();
        token_ids.sort_unstable();

        let catalog = Self {
            schema_version: CATALOG_SCHEMA_VERSION,
            source_project: "FF7QueensBloodClassic".into(),
            source_version: "1.7.0".into(),
            rules_version: "qb-classic-turn-draw-v1".into(),
            cards,
            playable_ids,
            token_ids,
            generated_by: BTreeMap::new(),
            presets: Vec::new(),
        };
        catalog.validate_references()?;
        Ok(catalog)
    }

    /// Parse and validate a Contract 1 `cards.v1.json` document.
    pub fn from_json_str(json: &str) -> Result<Self, CatalogError> {
        let raw: RawCatalogDocument = serde_json::from_str(json)?;
        if raw.schema_version != CATALOG_SCHEMA_VERSION {
            return Err(CatalogError::UnsupportedSchemaVersion(raw.schema_version));
        }

        let mut cards = BTreeMap::new();
        let mut playable_ids = Vec::new();
        let mut token_ids = Vec::new();
        let mut generated_by = BTreeMap::new();

        for raw_card in raw.cards {
            let def = raw_card.into_card_def(false)?;
            if def.rarity == Rarity::Token {
                return Err(CatalogError::InvalidCard {
                    id: def.id,
                    reason: "token cards must be placed under 'tokens', not 'cards'".into(),
                });
            }
            validate_card_def(&def)?;
            if cards.contains_key(&def.id) {
                return Err(CatalogError::DuplicateCardId(def.id));
            }
            playable_ids.push(def.id);
            cards.insert(def.id, def);
        }

        for raw_token in raw.tokens {
            let parents = raw_token.generated_by.clone();
            let def = raw_token.into_card_def(true)?;
            if def.rarity != Rarity::Token {
                return Err(CatalogError::InvalidCard {
                    id: def.id,
                    reason: "entries under 'tokens' must have rarity 'token'".into(),
                });
            }
            validate_card_def(&def)?;
            if cards.contains_key(&def.id) {
                return Err(CatalogError::DuplicateCardId(def.id));
            }
            if !parents.is_empty() {
                generated_by.insert(def.id, parents);
            }
            token_ids.push(def.id);
            cards.insert(def.id, def);
        }

        playable_ids.sort_unstable();
        token_ids.sort_unstable();

        let mut presets = Vec::with_capacity(raw.presets.len());
        for (idx, mut preset) in raw.presets.into_iter().enumerate() {
            if preset.id.is_empty() {
                preset.id = format!("preset-{}", idx + 1);
            }
            for &id in &preset.cards {
                if !cards.contains_key(&id) {
                    return Err(CatalogError::InvalidPreset {
                        preset_id: preset.id.clone(),
                        reason: format!("references missing card #{id}"),
                    });
                }
            }
            presets.push(preset);
        }

        let mut catalog = Self {
            schema_version: raw.schema_version,
            source_project: raw
                .source_project
                .unwrap_or_else(|| "FF7QueensBloodClassic".into()),
            source_version: raw.source_version.unwrap_or_default(),
            rules_version: raw
                .rules_version
                .unwrap_or_else(|| "qb-classic-turn-draw-v1".into()),
            cards,
            playable_ids,
            token_ids,
            generated_by,
            presets,
        };
        catalog.validate_references()?;
        catalog.fill_missing_descriptions();
        Ok(catalog)
    }

    /// Recompute `description_zh` and `description_en` for every card from its `Ability` AST
    /// using the catalog's current localized card names.
    pub fn refresh_descriptions(&mut self) {
        let updates: Vec<(CardId, String, String)> = self
            .cards
            .values()
            .map(|card| {
                (
                    card.id,
                    describe_card_summary(card, self, Locale::ZhCn),
                    describe_card_summary(card, self, Locale::En),
                )
            })
            .collect();
        for (id, zh, en) in updates {
            if let Some(card) = self.cards.get_mut(&id) {
                card.description_zh = zh;
                card.description_en = en;
            }
        }
    }

    fn fill_missing_descriptions(&mut self) {
        let updates: Vec<(CardId, Option<String>, Option<String>)> = self
            .cards
            .values()
            .filter(|c| c.description_zh.is_empty() || c.description_en.is_empty())
            .map(|card| {
                let zh = card
                    .description_zh
                    .is_empty()
                    .then(|| describe_card_summary(card, self, Locale::ZhCn));
                let en = card
                    .description_en
                    .is_empty()
                    .then(|| describe_card_summary(card, self, Locale::En));
                (card.id, zh, en)
            })
            .collect();
        for (id, zh, en) in updates {
            if let Some(card) = self.cards.get_mut(&id) {
                if let Some(text) = zh {
                    card.description_zh = text;
                }
                if let Some(text) = en {
                    card.description_en = text;
                }
            }
        }
    }

    /// Overlay localized Chinese card names from Contract 1 `assets/i18n/cards.zh-CN.json`.
    pub fn apply_zh_names_json(&mut self, json: &str) -> Result<(), CatalogError> {
        let map: HashMap<String, String> = serde_json::from_str(json)?;
        for (k, v) in map {
            let id: CardId = k.parse().map_err(|_| CatalogError::InvalidI18nKey(k))?;
            if let Some(card) = self.cards.get_mut(&id) {
                card.name_zh = v;
            }
        }
        Ok(())
    }

    /// Overlay localized English card names from Contract 1 `assets/i18n/cards.en.json`.
    pub fn apply_en_names_json(&mut self, json: &str) -> Result<(), CatalogError> {
        let map: HashMap<String, String> = serde_json::from_str(json)?;
        for (k, v) in map {
            let id: CardId = k.parse().map_err(|_| CatalogError::InvalidI18nKey(k))?;
            if let Some(card) = self.cards.get_mut(&id) {
                card.name = v;
            }
        }
        Ok(())
    }

    /// Verify that this catalog contains the complete 145 numbered cards + 21 tokens = 166 cards.
    pub fn validate_full_166(&self) -> Result<(), CatalogError> {
        for id in NUMBERED_CARD_MIN..=NUMBERED_CARD_MAX {
            if !self.cards.contains_key(&id) {
                return Err(CatalogError::InvalidCard {
                    id,
                    reason: "missing numbered card from full 1..=145 catalog".into(),
                });
            }
        }
        if self.playable_ids.len() != FULL_NUMBERED_COUNT {
            return Err(CatalogError::InvalidCard {
                id: 0,
                reason: format!(
                    "expected {FULL_NUMBERED_COUNT} playable cards, found {}",
                    self.playable_ids.len()
                ),
            });
        }
        if self.token_ids.len() != FULL_TOKEN_COUNT {
            return Err(CatalogError::InvalidCard {
                id: 0,
                reason: format!(
                    "expected {FULL_TOKEN_COUNT} token cards, found {}",
                    self.token_ids.len()
                ),
            });
        }
        Ok(())
    }

    fn validate_references(&self) -> Result<(), CatalogError> {
        for (&source_id, card) in &self.cards {
            for ability in &card.abilities {
                let actions = match ability {
                    Ability::Threshold { actions, .. } | Ability::Triggered { actions, .. } => {
                        actions.as_slice()
                    }
                    Ability::Aura { .. } | Ability::Dynamic { .. } => &[],
                };
                for action in actions {
                    match action {
                        Action::AddToHand { cards } => {
                            for &target in cards {
                                if !self.cards.contains_key(&target) {
                                    return Err(CatalogError::MissingReferencedCard {
                                        card_id: source_id,
                                        target,
                                    });
                                }
                            }
                        }
                        Action::Spawn { cards_by_rank } => {
                            for &target in cards_by_rank {
                                if !self.cards.contains_key(&target) {
                                    return Err(CatalogError::MissingReferencedCard {
                                        card_id: source_id,
                                        target,
                                    });
                                }
                            }
                        }
                        Action::Power { .. } | Action::Destroy { .. } => {}
                    }
                }
            }
        }
        for (&token_id, parents) in &self.generated_by {
            for &parent in parents {
                if !self.cards.contains_key(&parent) {
                    return Err(CatalogError::MissingReferencedCard {
                        card_id: token_id,
                        target: parent,
                    });
                }
            }
        }
        Ok(())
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

    pub fn get(&self, id: CardId) -> Option<&CardDef> {
        self.cards.get(&id)
    }

    pub fn contains(&self, id: CardId) -> bool {
        self.cards.contains_key(&id)
    }

    pub fn len(&self) -> usize {
        self.cards.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    pub fn all_cards(&self) -> impl Iterator<Item = &CardDef> {
        self.cards.values()
    }

    pub fn playable_ids(&self) -> &[CardId] {
        &self.playable_ids
    }

    pub fn token_ids(&self) -> &[CardId] {
        &self.token_ids
    }

    pub fn playable_cards(&self) -> impl Iterator<Item = &CardDef> {
        self.playable_ids.iter().filter_map(|id| self.cards.get(id))
    }

    pub fn token_cards(&self) -> impl Iterator<Item = &CardDef> {
        self.token_ids.iter().filter_map(|id| self.cards.get(id))
    }

    pub fn generated_by(&self, token_id: CardId) -> &[CardId] {
        self.generated_by
            .get(&token_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn presets(&self) -> &[DeckPreset] {
        &self.presets
    }
}

fn validate_card_def(def: &CardDef) -> Result<(), CatalogError> {
    if def.cost > 3 {
        return Err(CatalogError::InvalidCard {
            id: def.id,
            reason: format!("cost {} exceeds maximum rank 3", def.cost),
        });
    }
    if def.pawn_boost == 0 || def.pawn_boost > 3 {
        return Err(CatalogError::InvalidCard {
            id: def.id,
            reason: format!("pawn_boost {} must be within 1..=3", def.pawn_boost),
        });
    }
    if def.name.trim().is_empty() {
        return Err(CatalogError::InvalidCard {
            id: def.id,
            reason: "card name must not be empty".into(),
        });
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Contract 1 JSON wire representations
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct RawCatalogDocument {
    schema_version: u32,
    #[serde(default)]
    source_project: Option<String>,
    #[serde(default)]
    source_version: Option<String>,
    #[serde(default)]
    rules_version: Option<String>,
    cards: Vec<RawCard>,
    #[serde(default)]
    tokens: Vec<RawCard>,
    #[serde(default)]
    presets: Vec<DeckPreset>,
}

#[derive(Debug, Deserialize)]
struct RawCard {
    id: CardId,
    name: String,
    #[serde(default)]
    name_zh: Option<String>,
    #[serde(default)]
    name_zh_tw: Option<String>,
    #[serde(default)]
    name_ja: Option<String>,
    #[serde(default)]
    short_name: Option<String>,
    cost: u8,
    power: i64,
    #[serde(default)]
    influence: Vec<RawOffset>,
    #[serde(default)]
    abilities: Vec<RawAbility>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    description_zh: Option<String>,
    #[serde(default)]
    description_en: Option<String>,
    #[serde(default)]
    rarity: Option<RawRarity>,
    #[serde(default)]
    placement: Option<RawPlacement>,
    #[serde(default, alias = "pawnBoost")]
    pawn_boost: Option<u8>,
    #[serde(default, alias = "laneBonus")]
    lane_bonus: i64,
    #[serde(default, alias = "scorePolicy")]
    score_policy: Option<RawScorePolicy>,
    #[serde(default, alias = "generatedBy")]
    generated_by: Vec<CardId>,
}

impl RawCard {
    fn into_card_def(self, is_token_section: bool) -> Result<CardDef, CatalogError> {
        let rarity = match self.rarity {
            Some(r) => r.into(),
            None if is_token_section => Rarity::Token,
            None => {
                return Err(CatalogError::InvalidCard {
                    id: self.id,
                    reason: "missing required field 'rarity'".into(),
                });
            }
        };
        let placement = self
            .placement
            .map(Placement::from)
            .unwrap_or(Placement::Normal);
        let score_policy = self
            .score_policy
            .map(ScorePolicy::from)
            .unwrap_or(ScorePolicy::Normal);
        let pawn_boost = match self.pawn_boost {
            None | Some(0) => 1,
            Some(n) => n,
        };
        let influence: Vec<Offset> = self.influence.into_iter().map(Offset::from).collect();
        let abilities: Vec<Ability> = self
            .abilities
            .into_iter()
            .map(|a| a.into_ability(self.id))
            .collect::<Result<Vec<_>, _>>()?;

        let short_name = self
            .short_name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| derive_short_name(&self.name));
        let name_zh = self
            .name_zh
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| self.name.clone());
        let name_zh_tw = self
            .name_zh_tw
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_default();
        let name_ja = self
            .name_ja
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_default();
        let description_zh = self
            .description_zh
            .or(self.description)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_default();
        let description_en = self
            .description_en
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_default();

        Ok(CardDef {
            id: self.id,
            name: self.name,
            name_zh,
            name_zh_tw,
            name_ja,
            short_name,
            cost: self.cost,
            power: self.power,
            influence,
            abilities,
            description_zh,
            description_en,
            rarity,
            placement,
            pawn_boost,
            lane_bonus: self.lane_bonus,
            score_policy,
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RawOffset {
    Tuple([i8; 2]),
    Object { dx: i8, dy: i8 },
}

impl From<RawOffset> for Offset {
    fn from(raw: RawOffset) -> Self {
        match raw {
            RawOffset::Tuple([dx, dy]) => Offset { dx, dy },
            RawOffset::Object { dx, dy } => Offset { dx, dy },
        }
    }
}

#[derive(Debug, Deserialize)]
enum RawRarity {
    #[serde(rename = "standard", alias = "Standard")]
    Standard,
    #[serde(rename = "legendary", alias = "Legendary")]
    Legendary,
    #[serde(rename = "token", alias = "Token")]
    Token,
}

impl From<RawRarity> for Rarity {
    fn from(r: RawRarity) -> Self {
        match r {
            RawRarity::Standard => Rarity::Standard,
            RawRarity::Legendary => Rarity::Legendary,
            RawRarity::Token => Rarity::Token,
        }
    }
}

#[derive(Debug, Deserialize)]
enum RawPlacement {
    #[serde(rename = "normal", alias = "Normal")]
    Normal,
    #[serde(rename = "replace", alias = "Replace")]
    Replace,
}

impl From<RawPlacement> for Placement {
    fn from(p: RawPlacement) -> Self {
        match p {
            RawPlacement::Normal => Placement::Normal,
            RawPlacement::Replace => Placement::Replace,
        }
    }
}

#[derive(Debug, Deserialize)]
enum RawScorePolicy {
    #[serde(rename = "normal", alias = "Normal")]
    Normal,
    #[serde(
        rename = "winnerTakesBoth",
        alias = "winner_takes_both",
        alias = "WinnerTakesBoth"
    )]
    WinnerTakesBoth,
}

impl From<RawScorePolicy> for ScorePolicy {
    fn from(s: RawScorePolicy) -> Self {
        match s {
            RawScorePolicy::Normal => ScorePolicy::Normal,
            RawScorePolicy::WinnerTakesBoth => ScorePolicy::WinnerTakesBoth,
        }
    }
}

#[derive(Debug, Deserialize)]
enum RawSide {
    #[serde(rename = "ally", alias = "Ally")]
    Ally,
    #[serde(rename = "enemy", alias = "Enemy")]
    Enemy,
    #[serde(rename = "both", alias = "Both")]
    Both,
}

impl From<RawSide> for Side {
    fn from(s: RawSide) -> Self {
        match s {
            RawSide::Ally => Side::Ally,
            RawSide::Enemy => Side::Enemy,
            RawSide::Both => Side::Both,
        }
    }
}

#[derive(Debug, Deserialize)]
enum RawCardStatus {
    #[serde(rename = "enhanced", alias = "Enhanced")]
    Enhanced,
    #[serde(rename = "enfeebled", alias = "Enfeebled")]
    Enfeebled,
    #[serde(rename = "neutral", alias = "Neutral")]
    Neutral,
}

impl From<RawCardStatus> for CardStatus {
    fn from(s: RawCardStatus) -> Self {
        match s {
            RawCardStatus::Enhanced => CardStatus::Enhanced,
            RawCardStatus::Enfeebled => CardStatus::Enfeebled,
            RawCardStatus::Neutral => CardStatus::Neutral,
        }
    }
}

#[derive(Debug, Deserialize)]
enum RawSelectorScope {
    #[serde(
        rename = "self",
        alias = "Self",
        alias = "SelfCard",
        alias = "self_card"
    )]
    SelfCard,
    #[serde(rename = "cells", alias = "Cells")]
    Cells,
    #[serde(rename = "board", alias = "Board")]
    Board,
}

impl From<RawSelectorScope> for SelectorScope {
    fn from(s: RawSelectorScope) -> Self {
        match s {
            RawSelectorScope::SelfCard => SelectorScope::SelfCard,
            RawSelectorScope::Cells => SelectorScope::Cells,
            RawSelectorScope::Board => SelectorScope::Board,
        }
    }
}

#[derive(Debug, Deserialize)]
struct RawSelector {
    scope: RawSelectorScope,
    side: RawSide,
    #[serde(default)]
    cells: Vec<RawOffset>,
    #[serde(default)]
    status: Option<RawCardStatus>,
    #[serde(default, alias = "excludeSelf")]
    exclude_self: bool,
}

impl From<RawSelector> for Selector {
    fn from(s: RawSelector) -> Self {
        Selector {
            scope: s.scope.into(),
            side: s.side.into(),
            cells: s.cells.into_iter().map(Offset::from).collect(),
            status: s.status.map(CardStatus::from),
            exclude_self: s.exclude_self,
        }
    }
}

#[derive(Debug, Deserialize)]
struct RawCondition {
    status: RawCardStatus,
}

impl From<RawCondition> for Condition {
    fn from(c: RawCondition) -> Self {
        Condition {
            status: c.status.into(),
        }
    }
}

#[derive(Debug, Deserialize)]
enum RawAmountKind {
    #[serde(rename = "replacedPower", alias = "replaced_power")]
    ReplacedPower,
    #[serde(rename = "sourcePower", alias = "source_power")]
    SourcePower,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RawAmount {
    Fixed(i64),
    Named(RawAmountKind),
    Scaled {
        value: RawAmountKind,
        #[serde(default = "default_factor")]
        factor: i64,
    },
}

fn default_factor() -> i64 {
    1
}

impl From<RawAmount> for Amount {
    fn from(a: RawAmount) -> Self {
        match a {
            RawAmount::Fixed(n) => Amount::Fixed(n),
            RawAmount::Named(RawAmountKind::ReplacedPower) => Amount::ReplacedPower { factor: 1 },
            RawAmount::Named(RawAmountKind::SourcePower) => Amount::SourcePower { factor: 1 },
            RawAmount::Scaled {
                value: RawAmountKind::ReplacedPower,
                factor,
            } => Amount::ReplacedPower { factor },
            RawAmount::Scaled {
                value: RawAmountKind::SourcePower,
                factor,
            } => Amount::SourcePower { factor },
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind")]
enum RawAction {
    #[serde(rename = "power")]
    Power {
        target: RawSelector,
        amount: RawAmount,
    },
    #[serde(rename = "destroy")]
    Destroy { target: RawSelector },
    #[serde(rename = "addToHand", alias = "add_to_hand")]
    AddToHand { cards: Vec<CardId> },
    #[serde(rename = "spawn")]
    Spawn {
        #[serde(rename = "cardsByRank", alias = "cards_by_rank")]
        cards_by_rank: [CardId; 3],
    },
}

impl From<RawAction> for Action {
    fn from(a: RawAction) -> Self {
        match a {
            RawAction::Power { target, amount } => Action::Power {
                target: target.into(),
                amount: amount.into(),
            },
            RawAction::Destroy { target } => Action::Destroy {
                target: target.into(),
            },
            RawAction::AddToHand { cards } => Action::AddToHand { cards },
            RawAction::Spawn { cards_by_rank } => Action::Spawn { cards_by_rank },
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "timing")]
enum RawAbility {
    #[serde(rename = "aura")]
    Aura {
        target: RawSelector,
        amount: i64,
        #[serde(default)]
        condition: Option<RawCondition>,
    },
    #[serde(rename = "dynamic")]
    Dynamic { count: RawSelector, amount: i64 },
    #[serde(rename = "threshold")]
    Threshold { power: i64, actions: Vec<RawAction> },
    #[serde(rename = "onPlay")]
    OnPlay {
        #[serde(default)]
        watch: Option<RawSide>,
        actions: Vec<RawAction>,
    },
    #[serde(rename = "onDestroy")]
    OnDestroy {
        #[serde(default)]
        watch: Option<RawSide>,
        actions: Vec<RawAction>,
    },
    #[serde(rename = "onReplace")]
    OnReplace {
        #[serde(default)]
        watch: Option<RawSide>,
        actions: Vec<RawAction>,
    },
    #[serde(rename = "firstEnhanced")]
    FirstEnhanced {
        #[serde(default)]
        watch: Option<RawSide>,
        actions: Vec<RawAction>,
    },
    #[serde(rename = "firstEnfeebled")]
    FirstEnfeebled {
        #[serde(default)]
        watch: Option<RawSide>,
        actions: Vec<RawAction>,
    },
    #[serde(rename = "onCardPlayed")]
    OnCardPlayed {
        #[serde(default)]
        watch: Option<RawSide>,
        actions: Vec<RawAction>,
    },
    #[serde(rename = "onCardDestroyed")]
    OnCardDestroyed {
        #[serde(default)]
        watch: Option<RawSide>,
        actions: Vec<RawAction>,
    },
    #[serde(rename = "onCardAddedToHand")]
    OnCardAddedToHand {
        #[serde(default)]
        watch: Option<RawSide>,
        actions: Vec<RawAction>,
    },
}

impl RawAbility {
    fn into_ability(self, card_id: CardId) -> Result<Ability, CatalogError> {
        let converted = match self {
            RawAbility::Aura {
                target,
                amount,
                condition,
            } => Ability::Aura {
                target: target.into(),
                amount,
                condition: condition.map(Condition::from),
            },
            RawAbility::Dynamic { count, amount } => Ability::Dynamic {
                count: count.into(),
                amount,
            },
            RawAbility::Threshold { power, actions } => Ability::Threshold {
                power,
                actions: actions.into_iter().map(Action::from).collect(),
            },
            RawAbility::OnPlay { watch, actions } => Ability::Triggered {
                timing: Trigger::OnPlay,
                watch: watch.map(Side::from),
                actions: actions.into_iter().map(Action::from).collect(),
            },
            RawAbility::OnDestroy { watch, actions } => Ability::Triggered {
                timing: Trigger::OnDestroy,
                watch: watch.map(Side::from),
                actions: actions.into_iter().map(Action::from).collect(),
            },
            RawAbility::OnReplace { watch, actions } => Ability::Triggered {
                timing: Trigger::OnReplace,
                watch: watch.map(Side::from),
                actions: actions.into_iter().map(Action::from).collect(),
            },
            RawAbility::FirstEnhanced { watch, actions } => Ability::Triggered {
                timing: Trigger::FirstEnhanced,
                watch: watch.map(Side::from),
                actions: actions.into_iter().map(Action::from).collect(),
            },
            RawAbility::FirstEnfeebled { watch, actions } => Ability::Triggered {
                timing: Trigger::FirstEnfeebled,
                watch: watch.map(Side::from),
                actions: actions.into_iter().map(Action::from).collect(),
            },
            RawAbility::OnCardPlayed { watch, actions } => Ability::Triggered {
                timing: Trigger::OnCardPlayed,
                watch: watch.map(Side::from),
                actions: actions.into_iter().map(Action::from).collect(),
            },
            RawAbility::OnCardDestroyed { watch, actions } => Ability::Triggered {
                timing: Trigger::OnCardDestroyed,
                watch: watch.map(Side::from),
                actions: actions.into_iter().map(Action::from).collect(),
            },
            RawAbility::OnCardAddedToHand { watch, actions } => Ability::Triggered {
                timing: Trigger::OnCardAddedToHand,
                watch: watch.map(Side::from),
                actions: actions.into_iter().map(Action::from).collect(),
            },
        };
        if let Ability::Threshold { actions, .. } | Ability::Triggered { actions, .. } = &converted
            && actions.is_empty()
        {
            return Err(CatalogError::InvalidCard {
                id: card_id,
                reason: "triggered/threshold ability must have at least one action".into(),
            });
        }
        Ok(converted)
    }
}

fn derive_short_name(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.chars().count() <= 8 {
        return trimmed.to_string();
    }
    trimmed.chars().take(7).collect::<String>() + "."
}
