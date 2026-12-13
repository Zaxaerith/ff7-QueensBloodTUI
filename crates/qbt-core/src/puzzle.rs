// SPDX-License-Identifier: GPL-3.0-only
//! Card Carnival fixed-hand-solo puzzle session (`PuzzleSession`), JSON-deserializable
//! `PuzzleDefinition`, and bounded memoized DFS solvability solver (`verify_puzzle_solvable`)
//! aligned with `FF7QueensBloodClassic/src/puzzle-session.ts` and `src/puzzle-code.ts`.

use crate::card::CardId;
use crate::catalog::CardCatalog;
use crate::engine::{
    COLS, EngineError, EventType, Game, LEGACY_RULES_VERSION, Move, Phase, Player, Position,
    PositionTile, ROWS, RuleEvent, RulesVersion, ScoreBreakdown, TURN_DRAW_RULES_VERSION, Tile,
    create_position_with_catalog, legal_moves_with_catalog, pass_with_catalog, play_with_catalog,
    score_breakdown_with_catalog,
};
use crate::i18n::Locale;
use crate::replay::{RecordedGame, Replay};
use serde::{Deserialize, Deserializer, Serialize};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap, HashSet};
use std::fmt::Write as _;
use std::sync::OnceLock;
use thiserror::Error;

pub const DEFAULT_PUZZLE_SOLVER_MAX_STATES: usize = 4000;
pub const PUZZLE_SCHEMA_VERSION: u32 = 1;
pub const FULL_PUZZLE_COUNT: usize = 22;

const EMBEDDED_PUZZLES_JSON: &str = include_str!("../../../assets/data/puzzles.v1.json");
const EMBEDDED_PUZZLES_EN_JSON: &str = include_str!("../../../assets/i18n/puzzles.en.json");
const EMBEDDED_PUZZLES_ZH_CN_JSON: &str = include_str!("../../../assets/i18n/puzzles.zh-CN.json");

static EMBEDDED_PUZZLE_CATALOG: OnceLock<PuzzleCatalog> = OnceLock::new();

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PuzzleError {
    #[error("invalid puzzle identity or revision: {0}")]
    InvalidIdentity(String),
    #[error("unsupported puzzle mode or win condition: {0}")]
    UnsupportedMode(String),
    #[error(
        "fixed-hand puzzles require an explicit board, player turn, and empty decks and opponent hand: {0}"
    )]
    InvalidFixedHandPosition(String),
    #[error("puzzle is finished")]
    Finished,
    #[error("card #{expected} does not match puzzle hand slot {hand_index}")]
    CardMismatch { hand_index: usize, expected: CardId },
    #[error("failed to parse puzzle JSON: {0}")]
    Json(String),
    #[error("invalid puzzle catalog: {0}")]
    Catalog(String),
    #[error(transparent)]
    Engine(#[from] EngineError),
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum PuzzleCategory {
    #[default]
    #[serde(alias = "Easy")]
    Easy,
    #[serde(alias = "Advanced")]
    Advanced,
    #[serde(alias = "Collection")]
    Collection,
    #[serde(alias = "SkillDrill", alias = "skill_drill")]
    SkillDrill,
}

impl PuzzleCategory {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Easy => "easy",
            Self::Advanced => "advanced",
            Self::Collection => "collection",
            Self::SkillDrill => "skill-drill",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PuzzleActionMode {
    #[default]
    #[serde(alias = "FixedHandSolo", alias = "fixed_hand_solo")]
    FixedHandSolo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PuzzleWinCondition {
    #[default]
    #[serde(alias = "ScoreWin", alias = "score_win")]
    ScoreWin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PuzzleStatus {
    Passed,
    Failed,
    Draw,
}

/// Complete declarative definition of a Card Carnival fixed-hand-solo puzzle.
/// Supports deserializing both snake_case (`puzzles.v1.json`) and camelCase (`FF7QueensBloodClassic`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzleDefinition {
    pub id: String,
    #[serde(default = "default_revision")]
    pub revision: u32,
    #[serde(default = "default_chapter")]
    pub chapter: u8,
    #[serde(default)]
    pub category: PuzzleCategory,
    #[serde(
        default,
        alias = "englishTitle",
        skip_serializing_if = "Option::is_none"
    )]
    pub english_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_en: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_zh: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_zh_tw: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_ja: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint_en: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint_zh: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint_zh_tw: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint_ja: Option<String>,
    #[serde(
        default,
        alias = "originalRewardCardId",
        skip_serializing_if = "Option::is_none"
    )]
    pub original_reward_card_id: Option<CardId>,
    #[serde(default, alias = "titleKey", skip_serializing_if = "Option::is_none")]
    pub title_key: Option<String>,
    #[serde(
        default = "default_rules_version",
        alias = "rulesVersion",
        deserialize_with = "deserialize_flexible_rules_version"
    )]
    pub rules_version: RulesVersion,
    #[serde(default, alias = "actionMode")]
    pub action_mode: PuzzleActionMode,
    #[serde(default, alias = "winCondition")]
    pub win_condition: PuzzleWinCondition,
    #[serde(deserialize_with = "deserialize_flexible_position")]
    pub initial: Position,
}

fn default_revision() -> u32 {
    1
}

fn default_chapter() -> u8 {
    6
}

fn default_rules_version() -> RulesVersion {
    RulesVersion::TurnDrawV1
}

impl PuzzleDefinition {
    /// Parse a single `PuzzleDefinition` from JSON (accepting camelCase or snake_case).
    pub fn from_json_str(json: &str) -> Result<Self, PuzzleError> {
        let def: Self = serde_json::from_str(json).map_err(|e| PuzzleError::Json(e.to_string()))?;
        validate_puzzle_definition(&def)?;
        Ok(def)
    }

    /// Parse a catalog of puzzles from either a bare JSON array `[...]` or a wrapped document
    /// `{ "schema_version": 1, "puzzles": [...] }`.
    pub fn catalog_from_json_str(json: &str) -> Result<Vec<Self>, PuzzleError> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum PuzzleCatalogWire {
            Wrapped { puzzles: Vec<PuzzleDefinition> },
            Array(Vec<PuzzleDefinition>),
        }
        let wire: PuzzleCatalogWire =
            serde_json::from_str(json).map_err(|e| PuzzleError::Json(e.to_string()))?;
        let defs = match wire {
            PuzzleCatalogWire::Wrapped { puzzles } | PuzzleCatalogWire::Array(puzzles) => puzzles,
        };
        for def in &defs {
            validate_puzzle_definition(def)?;
        }
        Ok(defs)
    }

    /// Effective i18n title key (`puzzle.<id>.title`).
    pub fn effective_title_key(&self) -> String {
        self.title_key
            .clone()
            .unwrap_or_else(|| format!("puzzle.{}.title", self.id))
    }
}

/// Localized title and gameplay hint for a Card Carnival puzzle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzleLocalizedText {
    pub title: String,
    #[serde(default)]
    pub hint: String,
}

/// Runtime-immutable catalog of Card Carnival puzzles with 4-locale
/// (`Locale::ZhCn` / `Locale::ZhTw` / `Locale::En` / `Locale::Ja`) titles, hints, category labels,
/// and UI strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PuzzleCatalog {
    schema_version: u32,
    source_project: String,
    source_version: String,
    rules_version: String,
    puzzles: Vec<PuzzleDefinition>,
    index_by_id: BTreeMap<String, usize>,
    en_puzzles: BTreeMap<String, PuzzleLocalizedText>,
    zh_puzzles: BTreeMap<String, PuzzleLocalizedText>,
    zh_tw_puzzles: BTreeMap<String, PuzzleLocalizedText>,
    ja_puzzles: BTreeMap<String, PuzzleLocalizedText>,
    en_categories: BTreeMap<PuzzleCategory, String>,
    zh_categories: BTreeMap<PuzzleCategory, String>,
    zh_tw_categories: BTreeMap<PuzzleCategory, String>,
    ja_categories: BTreeMap<PuzzleCategory, String>,
    en_ui: BTreeMap<String, String>,
    zh_ui: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct RawPuzzleCatalogDocument {
    #[serde(default = "default_puzzle_schema_version")]
    schema_version: u32,
    #[serde(default)]
    source_project: Option<String>,
    #[serde(default)]
    source_version: Option<String>,
    #[serde(default)]
    rules_version: Option<String>,
    #[serde(default)]
    puzzle_count: Option<usize>,
    #[serde(default)]
    category_labels: BTreeMap<PuzzleCategory, BTreeMap<String, String>>,
    puzzles: Vec<PuzzleDefinition>,
}

#[derive(Deserialize)]
struct RawPuzzleI18nDocument {
    #[serde(default = "default_puzzle_schema_version")]
    schema_version: u32,
    #[serde(default)]
    ui: BTreeMap<String, String>,
    #[serde(default)]
    categories: BTreeMap<PuzzleCategory, String>,
    #[serde(default)]
    puzzles: BTreeMap<String, PuzzleLocalizedText>,
}

fn default_puzzle_schema_version() -> u32 {
    PUZZLE_SCHEMA_VERSION
}

impl PuzzleCatalog {
    /// Compile-time embedded full 22-stage Card Carnival puzzle catalog with English and
    /// Simplified Chinese titles, hints, and category labels.
    pub fn embedded() -> &'static Self {
        EMBEDDED_PUZZLE_CATALOG.get_or_init(|| {
            let catalog = Self::from_json_strs(
                EMBEDDED_PUZZLES_JSON,
                EMBEDDED_PUZZLES_EN_JSON,
                EMBEDDED_PUZZLES_ZH_CN_JSON,
            )
            .expect("embedded assets/data/puzzles.v1.json and i18n bundles must be valid");
            assert_eq!(
                catalog.len(),
                FULL_PUZZLE_COUNT,
                "embedded puzzle catalog must contain all {FULL_PUZZLE_COUNT} Card Carnival stages"
            );
            catalog
        })
    }

    /// Parse and validate a `PuzzleCatalog` from `puzzles.v1.json` and bilingual i18n JSON bundles.
    pub fn from_json_strs(
        puzzles_json: &str,
        en_json: &str,
        zh_cn_json: &str,
    ) -> Result<Self, PuzzleError> {
        let raw: RawPuzzleCatalogDocument =
            serde_json::from_str(puzzles_json).map_err(|e| PuzzleError::Json(e.to_string()))?;
        if raw.schema_version != PUZZLE_SCHEMA_VERSION {
            return Err(PuzzleError::Catalog(format!(
                "unsupported puzzle catalog schema_version {} (expected {PUZZLE_SCHEMA_VERSION})",
                raw.schema_version
            )));
        }
        if let Some(expected_count) = raw.puzzle_count
            && expected_count != raw.puzzles.len()
        {
            return Err(PuzzleError::Catalog(format!(
                "puzzle_count mismatch: header declares {expected_count}, found {}",
                raw.puzzles.len()
            )));
        }

        let en_doc: RawPuzzleI18nDocument =
            serde_json::from_str(en_json).map_err(|e| PuzzleError::Json(e.to_string()))?;
        let zh_doc: RawPuzzleI18nDocument =
            serde_json::from_str(zh_cn_json).map_err(|e| PuzzleError::Json(e.to_string()))?;
        if en_doc.schema_version != PUZZLE_SCHEMA_VERSION
            || zh_doc.schema_version != PUZZLE_SCHEMA_VERSION
        {
            return Err(PuzzleError::Catalog(format!(
                "unsupported puzzle i18n schema_version (expected {PUZZLE_SCHEMA_VERSION})"
            )));
        }

        let mut index_by_id = BTreeMap::new();
        let mut en_puzzles = en_doc.puzzles;
        let mut zh_puzzles = zh_doc.puzzles;
        let mut zh_tw_puzzles = BTreeMap::new();
        let mut ja_puzzles = BTreeMap::new();

        for (idx, def) in raw.puzzles.iter().enumerate() {
            validate_puzzle_definition(def)?;
            if index_by_id.insert(def.id.clone(), idx).is_some() {
                return Err(PuzzleError::Catalog(format!(
                    "duplicate puzzle id '{}'",
                    def.id
                )));
            }
            if !en_puzzles.contains_key(&def.id)
                && let Some(title) = def
                    .title_en
                    .as_deref()
                    .or(def.english_title.as_deref())
                    .filter(|s| !s.is_empty())
            {
                en_puzzles.insert(
                    def.id.clone(),
                    PuzzleLocalizedText {
                        title: title.to_string(),
                        hint: def.hint_en.clone().unwrap_or_default(),
                    },
                );
            }
            if !zh_puzzles.contains_key(&def.id)
                && let Some(title) = def.title_zh.as_deref().filter(|s| !s.is_empty())
            {
                zh_puzzles.insert(
                    def.id.clone(),
                    PuzzleLocalizedText {
                        title: title.to_string(),
                        hint: def.hint_zh.clone().unwrap_or_default(),
                    },
                );
            }
            if let Some(title) = def.title_zh_tw.as_deref().filter(|s| !s.is_empty()) {
                zh_tw_puzzles.insert(
                    def.id.clone(),
                    PuzzleLocalizedText {
                        title: title.to_string(),
                        hint: def.hint_zh_tw.clone().unwrap_or_default(),
                    },
                );
            }
            if let Some(title) = def.title_ja.as_deref().filter(|s| !s.is_empty()) {
                ja_puzzles.insert(
                    def.id.clone(),
                    PuzzleLocalizedText {
                        title: title.to_string(),
                        hint: def.hint_ja.clone().unwrap_or_default(),
                    },
                );
            }
        }

        let mut en_categories = en_doc.categories;
        let mut zh_categories = zh_doc.categories;
        let mut zh_tw_categories = BTreeMap::new();
        let mut ja_categories = BTreeMap::new();
        for (cat, labels) in raw.category_labels {
            if let Some(v) = labels.get("en").filter(|s| !s.is_empty()) {
                en_categories.entry(cat).or_insert_with(|| v.clone());
            }
            if let Some(v) = labels.get("zh-CN").filter(|s| !s.is_empty()) {
                zh_categories.entry(cat).or_insert_with(|| v.clone());
            }
            if let Some(v) = labels.get("zh-TW").filter(|s| !s.is_empty()) {
                zh_tw_categories.insert(cat, v.clone());
            }
            if let Some(v) = labels.get("ja").filter(|s| !s.is_empty()) {
                ja_categories.insert(cat, v.clone());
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
                .unwrap_or_else(|| TURN_DRAW_RULES_VERSION.into()),
            puzzles: raw.puzzles,
            index_by_id,
            en_puzzles,
            zh_puzzles,
            zh_tw_puzzles,
            ja_puzzles,
            en_categories,
            zh_categories,
            zh_tw_categories,
            ja_categories,
            en_ui: en_doc.ui,
            zh_ui: zh_doc.ui,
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

    pub fn all(&self) -> &[PuzzleDefinition] {
        &self.puzzles
    }

    pub fn len(&self) -> usize {
        self.puzzles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.puzzles.is_empty()
    }

    pub fn get(&self, id: &str) -> Option<&PuzzleDefinition> {
        self.index_by_id.get(id).map(|&idx| &self.puzzles[idx])
    }

    pub fn by_chapter(&self, chapter: u8) -> Vec<&PuzzleDefinition> {
        self.puzzles
            .iter()
            .filter(|def| def.chapter == chapter)
            .collect()
    }

    pub fn by_category(&self, category: PuzzleCategory) -> Vec<&PuzzleDefinition> {
        self.puzzles
            .iter()
            .filter(|def| def.category == category)
            .collect()
    }

    pub fn localized_text(&self, id: &str, locale: Locale) -> Option<&PuzzleLocalizedText> {
        match locale {
            Locale::ZhCn => self.zh_puzzles.get(id).or_else(|| self.en_puzzles.get(id)),
            Locale::ZhTw => self
                .zh_tw_puzzles
                .get(id)
                .or_else(|| self.zh_puzzles.get(id))
                .or_else(|| self.en_puzzles.get(id)),
            Locale::En => self.en_puzzles.get(id),
            Locale::Ja => self.ja_puzzles.get(id).or_else(|| self.en_puzzles.get(id)),
        }
    }

    /// Localized puzzle title with graceful fallback (`locale` -> `En` -> `english_title` -> `id`).
    pub fn title<'a>(&'a self, id: &'a str, locale: Locale) -> &'a str {
        if let Some(entry) = self.localized_text(id, locale)
            && !entry.title.is_empty()
        {
            return &entry.title;
        }
        if let Some(def) = self.get(id)
            && let Some(en) = def.english_title.as_deref()
            && !en.is_empty()
        {
            return en;
        }
        id
    }

    /// Localized gameplay hint for a puzzle (`locale` -> graceful fallback -> `En`).
    pub fn hint(&self, id: &str, locale: Locale) -> Option<&str> {
        if let Some(entry) = self.localized_text(id, locale)
            && !entry.hint.is_empty()
        {
            return Some(&entry.hint);
        }
        self.en_puzzles
            .get(id)
            .filter(|entry| !entry.hint.is_empty())
            .map(|entry| entry.hint.as_str())
    }

    /// Localized label for a Card Carnival puzzle category.
    pub fn category_label(&self, category: PuzzleCategory, locale: Locale) -> &str {
        let primary = match locale {
            Locale::ZhCn => self.zh_categories.get(&category),
            Locale::ZhTw => self
                .zh_tw_categories
                .get(&category)
                .or_else(|| self.zh_categories.get(&category)),
            Locale::En => self.en_categories.get(&category),
            Locale::Ja => self.ja_categories.get(&category),
        };
        primary
            .or_else(|| self.en_categories.get(&category))
            .map(String::as_str)
            .unwrap_or_else(|| category.as_str())
    }

    /// Localized UI string from `puzzles.{en,zh-CN}.json`'s `ui` table.
    pub fn ui_text(&self, key: &str, locale: Locale) -> Option<&str> {
        let primary = match locale {
            Locale::ZhCn | Locale::ZhTw => self.zh_ui.get(key),
            Locale::En | Locale::Ja => self.en_ui.get(key),
        };
        primary.or_else(|| self.en_ui.get(key)).map(String::as_str)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PuzzleMove {
    pub hand_index: usize,
    pub card_id: CardId,
    pub row: usize,
    pub col: usize,
}

impl PuzzleMove {
    pub const fn new(hand_index: usize, card_id: CardId, row: usize, col: usize) -> Self {
        Self {
            hand_index,
            card_id,
            row,
            col,
        }
    }

    pub const fn into_move(self) -> Move {
        Move {
            hand_index: self.hand_index,
            row: self.row,
            col: self.col,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzleResult {
    pub status: PuzzleStatus,
    pub score: ScoreBreakdown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzleState {
    pub id: String,
    pub revision: u32,
    pub phase: Phase,
    pub board: [[Tile; COLS]; ROWS],
    pub hand: Vec<CardId>,
    pub events: Vec<RuleEvent>,
    pub score: ScoreBreakdown,
    pub result: Option<PuzzleResult>,
}

/// A single winning placement returned by `verify_puzzle_solvable`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PuzzleWinningMove {
    pub hand_index: usize,
    pub card_id: CardId,
    pub row: usize,
    pub col: usize,
}

impl From<PuzzleWinningMove> for PuzzleMove {
    fn from(m: PuzzleWinningMove) -> Self {
        Self {
            hand_index: m.hand_index,
            card_id: m.card_id,
            row: m.row,
            col: m.col,
        }
    }
}

impl From<PuzzleMove> for PuzzleWinningMove {
    fn from(m: PuzzleMove) -> Self {
        Self {
            hand_index: m.hand_index,
            card_id: m.card_id,
            row: m.row,
            col: m.col,
        }
    }
}

/// Output of the bounded memoized DFS puzzle solvability verifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzleSolvabilityResult {
    pub solvable: bool,
    #[serde(default)]
    pub budget_exhausted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub winning_moves: Option<Vec<PuzzleWinningMove>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_scores: Option<[i64; 2]>,
    pub explored_states: usize,
}

fn is_valid_puzzle_id(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("cc-") else {
        return false;
    };
    if rest.is_empty() {
        return false;
    }
    rest.split('-').all(|seg| {
        !seg.is_empty()
            && seg
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    })
}

/// Validate a `PuzzleDefinition` against fixed-hand-solo Card Carnival invariants.
pub fn validate_puzzle_definition(definition: &PuzzleDefinition) -> Result<(), PuzzleError> {
    if !is_valid_puzzle_id(&definition.id) || definition.revision < 1 {
        return Err(PuzzleError::InvalidIdentity(format!(
            "id='{}', revision={}",
            definition.id, definition.revision
        )));
    }
    if let Some(ref tk) = definition.title_key {
        let expected = format!("puzzle.{}.title", definition.id);
        if tk != &expected {
            return Err(PuzzleError::InvalidIdentity(format!(
                "title_key '{tk}' must equal '{expected}'"
            )));
        }
    }
    if definition.action_mode != PuzzleActionMode::FixedHandSolo
        || definition.win_condition != PuzzleWinCondition::ScoreWin
    {
        return Err(PuzzleError::UnsupportedMode(format!(
            "{:?}/{:?}",
            definition.action_mode, definition.win_condition
        )));
    }

    let initial = &definition.initial;
    if initial.board.is_none() {
        return Err(PuzzleError::InvalidFixedHandPosition(
            "initial.board must be explicitly provided".into(),
        ));
    }
    if initial.phase.unwrap_or(Phase::Playing) != Phase::Playing {
        return Err(PuzzleError::InvalidFixedHandPosition(
            "initial.phase must be Playing".into(),
        ));
    }
    if initial.turn.unwrap_or(Player::P1) != Player::P1 {
        return Err(PuzzleError::InvalidFixedHandPosition(
            "initial.turn must be Player::P1".into(),
        ));
    }
    if initial.passes.unwrap_or(0) != 0 {
        return Err(PuzzleError::InvalidFixedHandPosition(
            "initial.passes must be 0".into(),
        ));
    }
    if !initial.hands[1].is_empty() {
        return Err(PuzzleError::InvalidFixedHandPosition(
            "opponent hand must be empty".into(),
        ));
    }
    if let Some(ref decks) = initial.decks
        && (!decks[0].is_empty() || !decks[1].is_empty())
    {
        return Err(PuzzleError::InvalidFixedHandPosition(
            "both decks must be empty".into(),
        ));
    }
    Ok(())
}

/// Isolated `fixed-hand-solo` puzzle session that automatically hands off opponent passes,
/// preserves atomic rollback on illegal/unstable moves, and supports clean `retry()` + `debug_replay()`.
#[derive(Debug, Clone)]
pub struct PuzzleSession {
    id: String,
    revision: u32,
    initial: RecordedGame,
    current: RecordedGame,
}

impl PuzzleSession {
    /// Start a puzzle session using the compile-time embedded 166-card catalog.
    pub fn new(definition: &PuzzleDefinition) -> Result<Self, PuzzleError> {
        Self::new_with_catalog(definition, CardCatalog::embedded())
    }

    /// Start a puzzle session using an explicit `CardCatalog`.
    pub fn new_with_catalog(
        definition: &PuzzleDefinition,
        catalog: &CardCatalog,
    ) -> Result<Self, PuzzleError> {
        validate_puzzle_definition(definition)?;
        let initial = RecordedGame::create_position_with_catalog(
            &definition.initial,
            definition.rules_version,
            catalog,
        )?;
        let current = initial.clone();
        Ok(Self {
            id: definition.id.clone(),
            revision: definition.revision,
            initial,
            current,
        })
    }

    pub fn snapshot(&self) -> PuzzleState {
        self.snapshot_with_catalog(CardCatalog::embedded())
    }

    pub fn snapshot_with_catalog(&self, catalog: &CardCatalog) -> PuzzleState {
        let game = self.current.game();
        let score = score_breakdown_with_catalog(game, catalog);
        let result = if game.phase == Phase::Finished {
            let status = match score.winner {
                None => PuzzleStatus::Draw,
                Some(Player::P1) => PuzzleStatus::Passed,
                Some(Player::P2) => PuzzleStatus::Failed,
            };
            Some(PuzzleResult {
                status,
                score: score.clone(),
            })
        } else {
            None
        };
        let events = game
            .events
            .iter()
            .filter(|e| !matches!(e.kind, EventType::TurnPassed | EventType::TurnEnded))
            .cloned()
            .collect();
        PuzzleState {
            id: self.id.clone(),
            revision: self.revision,
            phase: if result.is_some() {
                Phase::Finished
            } else {
                Phase::Playing
            },
            board: game.board.clone(),
            hand: game.hands[0].clone(),
            events,
            score,
            result,
        }
    }

    pub fn moves(&self) -> Vec<PuzzleMove> {
        self.moves_with_catalog(CardCatalog::embedded())
    }

    pub fn moves_with_catalog(&self, catalog: &CardCatalog) -> Vec<PuzzleMove> {
        let game = self.current.game();
        legal_moves_with_catalog(game, Player::P1, catalog)
            .into_iter()
            .map(|m| PuzzleMove {
                hand_index: m.hand_index,
                card_id: game.hands[0][m.hand_index],
                row: m.row,
                col: m.col,
            })
            .collect()
    }

    pub fn play(&mut self, mv: PuzzleMove) -> Result<PuzzleState, PuzzleError> {
        self.play_with_catalog(mv, CardCatalog::embedded())
    }

    /// Play a card from P1's hand and automatically pass for the silent opponent (atomic on error).
    pub fn play_with_catalog(
        &mut self,
        mv: PuzzleMove,
        catalog: &CardCatalog,
    ) -> Result<PuzzleState, PuzzleError> {
        if self.current.game().phase == Phase::Finished {
            return Err(PuzzleError::Finished);
        }
        if self.current.game().hands[0].get(mv.hand_index) != Some(&mv.card_id) {
            return Err(PuzzleError::CardMismatch {
                hand_index: mv.hand_index,
                expected: mv.card_id,
            });
        }

        let mut next = self.current.clone();
        next.play_with_catalog(Player::P1, mv.hand_index, mv.row, mv.col, catalog)?;
        // A real placement clears any prior pass; empty decks make this handoff draw-free.
        next.pass_with_catalog(Player::P2, catalog)?;
        self.current = next;
        Ok(self.snapshot_with_catalog(catalog))
    }

    pub fn finish(&mut self) -> Result<PuzzleState, PuzzleError> {
        self.finish_with_catalog(CardCatalog::embedded())
    }

    /// End the puzzle early or after exhausting moves, locking in `Passed` / `Failed` / `Draw`.
    pub fn finish_with_catalog(
        &mut self,
        catalog: &CardCatalog,
    ) -> Result<PuzzleState, PuzzleError> {
        if self.current.game().phase != Phase::Finished {
            let mut next = self.current.clone();
            next.pass_with_catalog(Player::P1, catalog)?;
            if next.game().phase != Phase::Finished {
                next.pass_with_catalog(Player::P2, catalog)?;
            }
            self.current = next;
        }
        Ok(self.snapshot_with_catalog(catalog))
    }

    pub fn retry(&mut self) -> PuzzleState {
        self.retry_with_catalog(CardCatalog::embedded())
    }

    /// Reset the puzzle cleanly back to its initial stabilized position.
    pub fn retry_with_catalog(&mut self, catalog: &CardCatalog) -> PuzzleState {
        self.current = self.initial.clone();
        self.snapshot_with_catalog(catalog)
    }

    /// Raw Replay v2 for diagnostics, including internal opponent handoff passes.
    pub fn debug_replay(&self) -> Replay {
        self.current.export_replay()
    }

    /// Read-only access to the underlying engine `Game` state.
    pub fn game(&self) -> &Game {
        self.current.game()
    }
}

// ---------------------------------------------------------------------------
// Bounded Memoized DFS Solvability Solver (aligned with puzzle-code.ts)
// ---------------------------------------------------------------------------

fn clone_search_game(game: &Game) -> Game {
    let mut cloned = game.clone();
    cloned.events.clear();
    cloned.history.clear();
    cloned
}

/// Canonical board + sorted hand transposition key matching `puzzle-code.ts::stateKey`.
pub(crate) fn puzzle_state_key(game: &Game) -> String {
    let mut sorted_hand = game.hands[0].clone();
    sorted_hand.sort_unstable();

    let mut out = String::with_capacity(256);
    for (i, id) in sorted_hand.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{id}");
    }
    out.push('#');

    for row in &game.board {
        for tile in row {
            if let Some(card) = &tile.card {
                let _ = write!(
                    out,
                    "|C{}:{}:{}:{}:{}{}",
                    card.owner as u8,
                    card.id,
                    card.permanent_delta,
                    card.power,
                    u8::from(card.enhanced_once),
                    u8::from(card.enfeebled_once),
                );
                if !card.thresholds.is_empty() {
                    out.push('t');
                    for (i, th) in card.thresholds.iter().enumerate() {
                        if i > 0 {
                            out.push('.');
                        }
                        let _ = write!(out, "{th}");
                    }
                }
                if tile.tile_bonus != 0 {
                    let _ = write!(out, "b{}", tile.tile_bonus);
                }
            } else if let Some(owner) = tile.owner
                && tile.pawns > 0
            {
                let _ = write!(out, "|P{}:{}", owner as u8, tile.pawns);
                if tile.tile_bonus != 0 {
                    let _ = write!(out, "b{}", tile.tile_bonus);
                }
            } else if tile.tile_bonus != 0 {
                let _ = write!(out, "|Eb{}", tile.tile_bonus);
            } else {
                out.push_str("|.");
            }
        }
    }
    out
}

/// Bounded memoized heuristic best-first solver for fixed-hand-solo Card Carnival puzzles.
/// Explores up to `max_states` unique transposition states prioritized by lane-award margin,
/// net row power, peak allied card power, and board footprint, returning a verified winning
/// move sequence if found.
pub fn verify_puzzle_solvable(
    def: &PuzzleDefinition,
    catalog: &CardCatalog,
    max_states: usize,
) -> Result<PuzzleSolvabilityResult, PuzzleError> {
    validate_puzzle_definition(def)?;
    if max_states == 0 {
        return Ok(PuzzleSolvabilityResult {
            solvable: false,
            budget_exhausted: true,
            winning_moves: None,
            final_scores: None,
            explored_states: 0,
        });
    }

    let root = clone_search_game(&create_position_with_catalog(
        &def.initial,
        def.rules_version,
        catalog,
    )?);

    let root_score = score_breakdown_with_catalog(&root, catalog);
    if root_score.winner == Some(Player::P1) {
        return Ok(PuzzleSolvabilityResult {
            solvable: true,
            budget_exhausted: false,
            winning_moves: Some(Vec::new()),
            final_scores: Some(root_score.scores),
            explored_states: 1,
        });
    }

    fn state_priority(game: &Game, score: &ScoreBreakdown, catalog: &CardCatalog) -> i64 {
        let margin = score.scores[0] - score.scores[1];
        let row_delta: i64 = score.rows.iter().map(|r| r[0] - r[1]).sum();
        let remaining_hand_power: i64 = game.hands[0]
            .iter()
            .filter_map(|&id| catalog.get(id))
            .map(|c| c.power)
            .sum();
        let mut footprint = 0_i64;
        let mut max_p1_power = 0_i64;
        for row in &game.board {
            for tile in row {
                if let Some(card) = &tile.card {
                    if card.owner == Player::P1 {
                        footprint += 2;
                        max_p1_power = max_p1_power.max(card.power);
                    }
                } else if tile.owner == Some(Player::P1) {
                    footprint += i64::from(tile.pawns);
                }
            }
        }
        let remaining_hand_cards = game.hands[0].len() as i64;
        // Conservation-of-power A* heuristic: `row_delta + remaining_hand_power` is invariant
        // under vanilla placements, negative under wasted replacements/self-enfeebles, and
        // strictly positive when abilities trigger buffs, auras, or enemy destruction;
        // `remaining_hand_cards * 14` prevents deep dead-end lines from starving shallow setups.
        margin * 8
            + (row_delta + remaining_hand_power) * 4
            + max_p1_power * 2
            + remaining_hand_cards * 14
            + footprint
    }

    struct SearchNode {
        priority: i64,
        seq: usize,
        game: Game,
        path: Vec<PuzzleWinningMove>,
    }

    impl PartialEq for SearchNode {
        fn eq(&self, other: &Self) -> bool {
            self.priority == other.priority && self.seq == other.seq
        }
    }

    impl Eq for SearchNode {}

    impl PartialOrd for SearchNode {
        fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
            Some(self.cmp(other))
        }
    }

    impl Ord for SearchNode {
        fn cmp(&self, other: &Self) -> Ordering {
            self.priority
                .cmp(&other.priority)
                .then_with(|| other.seq.cmp(&self.seq))
        }
    }

    let mut visited: HashSet<String> = HashSet::new();
    let mut heap: BinaryHeap<SearchNode> = BinaryHeap::new();
    let mut next_seq = 0usize;

    visited.insert(puzzle_state_key(&root));
    heap.push(SearchNode {
        priority: state_priority(&root, &root_score, catalog),
        seq: next_seq,
        game: root,
        path: Vec::new(),
    });
    next_seq += 1;

    let mut explored_states = 0usize;
    let mut budget_exhausted = false;

    while let Some(node) = heap.pop() {
        if explored_states >= max_states {
            budget_exhausted = true;
            break;
        }
        explored_states += 1;

        if node.game.phase == Phase::Finished || node.game.hands[0].is_empty() {
            continue;
        }

        let raw_moves = legal_moves_with_catalog(&node.game, Player::P1, catalog);
        if raw_moves.is_empty() {
            continue;
        }

        // Deduplicate identical card_id -> (row, col) branches when hand holds multiple copies.
        let mut seen_move: HashSet<(CardId, usize, usize)> = HashSet::new();

        for m in raw_moves {
            let card_id = node.game.hands[0][m.hand_index];
            if !seen_move.insert((card_id, m.row, m.col)) {
                continue;
            }

            let mut next = clone_search_game(&node.game);
            if play_with_catalog(&mut next, Player::P1, m.hand_index, m.row, m.col, catalog)
                .is_err()
            {
                continue;
            }
            if next.phase != Phase::Finished
                && pass_with_catalog(&mut next, Player::P2, catalog).is_err()
            {
                continue;
            }

            let next_score = score_breakdown_with_catalog(&next, catalog);
            let wmove = PuzzleWinningMove {
                hand_index: m.hand_index,
                card_id,
                row: m.row,
                col: m.col,
            };

            if next_score.winner == Some(Player::P1) {
                if explored_states < max_states {
                    explored_states += 1;
                    let mut line = node.path.clone();
                    line.push(wmove);
                    return Ok(PuzzleSolvabilityResult {
                        solvable: true,
                        budget_exhausted: false,
                        winning_moves: Some(line),
                        final_scores: Some(next_score.scores),
                        explored_states,
                    });
                }
                return Ok(PuzzleSolvabilityResult {
                    solvable: false,
                    budget_exhausted: true,
                    winning_moves: None,
                    final_scores: None,
                    explored_states,
                });
            }

            if next.phase == Phase::Finished || next.hands[0].is_empty() {
                continue;
            }

            let key = puzzle_state_key(&next);
            if !visited.insert(key) {
                continue;
            }

            let priority = state_priority(&next, &next_score, catalog);
            let mut path = node.path.clone();
            path.push(wmove);
            heap.push(SearchNode {
                priority,
                seq: next_seq,
                game: next,
                path,
            });
            next_seq += 1;
        }
    }

    Ok(PuzzleSolvabilityResult {
        solvable: false,
        budget_exhausted,
        winning_moves: None,
        final_scores: None,
        explored_states,
    })
}

// ---------------------------------------------------------------------------
// Flexible JSON deserializers (support both FF7QBC camelCase/numeric & Rust serde)
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(untagged)]
enum FlexPlayer {
    Num(u8),
    Enum(Player),
}

impl FlexPlayer {
    fn into_player<E: serde::de::Error>(self) -> Result<Player, E> {
        match self {
            FlexPlayer::Num(v) => {
                Player::from_u8(v).ok_or_else(|| E::custom(format!("invalid player index {v}")))
            }
            FlexPlayer::Enum(p) => Ok(p),
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum FlexPhase {
    Str(String),
    Enum(Phase),
}

impl FlexPhase {
    fn into_phase<E: serde::de::Error>(self) -> Result<Phase, E> {
        match self {
            FlexPhase::Enum(p) => Ok(p),
            FlexPhase::Str(s) => match s.as_str() {
                "mulligan" | "Mulligan" => Ok(Phase::Mulligan),
                "playing" | "Playing" => Ok(Phase::Playing),
                "finished" | "Finished" => Ok(Phase::Finished),
                other => Err(E::custom(format!("invalid phase '{other}'"))),
            },
        }
    }
}

fn deserialize_flexible_rules_version<'de, D>(deserializer: D) -> Result<RulesVersion, D::Error>
where
    D: Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;
    match s.as_str() {
        TURN_DRAW_RULES_VERSION | "TurnDrawV1" => Ok(RulesVersion::TurnDrawV1),
        LEGACY_RULES_VERSION | "LegacyM3V1" => Ok(RulesVersion::LegacyM3V1),
        other => Err(serde::de::Error::custom(format!(
            "unsupported rules_version '{other}'"
        ))),
    }
}

#[derive(Deserialize)]
struct FlexPositionTile {
    row: usize,
    col: usize,
    #[serde(default)]
    owner: Option<FlexPlayer>,
    #[serde(default)]
    pawns: Option<u8>,
    #[serde(default, alias = "cardId")]
    card_id: Option<CardId>,
    #[serde(default, alias = "permanentDelta")]
    permanent_delta: Option<i64>,
    #[serde(default, alias = "enhancedOnce")]
    enhanced_once: Option<bool>,
    #[serde(default, alias = "enfeebledOnce")]
    enfeebled_once: Option<bool>,
    #[serde(default)]
    thresholds: Option<Vec<usize>>,
    #[serde(default, alias = "tileBonus")]
    tile_bonus: Option<i16>,
}

#[derive(Deserialize)]
struct FlexPosition {
    #[serde(default)]
    seed: Option<u32>,
    #[serde(default)]
    phase: Option<FlexPhase>,
    #[serde(default)]
    turn: Option<FlexPlayer>,
    #[serde(default)]
    passes: Option<u8>,
    #[serde(default)]
    board: Option<Vec<FlexPositionTile>>,
    hands: [Vec<CardId>; 2],
    #[serde(default)]
    decks: Option<[Vec<CardId>; 2]>,
    #[serde(default)]
    discard: Option<[Vec<CardId>; 2]>,
    #[serde(default, alias = "noTurnDraw")]
    no_turn_draw: Option<bool>,
}

pub(crate) fn deserialize_flexible_phase<'de, D>(deserializer: D) -> Result<Phase, D::Error>
where
    D: Deserializer<'de>,
{
    FlexPhase::deserialize(deserializer)?.into_phase()
}

pub(crate) fn deserialize_flexible_position_tiles<'de, D>(
    deserializer: D,
) -> Result<Vec<PositionTile>, D::Error>
where
    D: Deserializer<'de>,
{
    let tiles = Vec::<FlexPositionTile>::deserialize(deserializer)?;
    convert_flex_tiles(tiles)
}

pub(crate) fn deserialize_flexible_optional_position_tiles<'de, D>(
    deserializer: D,
) -> Result<Option<Vec<PositionTile>>, D::Error>
where
    D: Deserializer<'de>,
{
    let tiles = Option::<Vec<FlexPositionTile>>::deserialize(deserializer)?;
    match tiles {
        Some(list) => Ok(Some(convert_flex_tiles(list)?)),
        None => Ok(None),
    }
}

fn convert_flex_tiles<E: serde::de::Error>(
    tiles: Vec<FlexPositionTile>,
) -> Result<Vec<PositionTile>, E> {
    let mut out = Vec::with_capacity(tiles.len());
    for t in tiles {
        let owner = match t.owner {
            Some(o) => Some(o.into_player()?),
            None => None,
        };
        out.push(PositionTile {
            row: t.row,
            col: t.col,
            owner,
            pawns: t.pawns,
            card_id: t.card_id,
            permanent_delta: t.permanent_delta,
            enhanced_once: t.enhanced_once,
            enfeebled_once: t.enfeebled_once,
            thresholds: t.thresholds,
            tile_bonus: t.tile_bonus,
        });
    }
    Ok(out)
}

fn deserialize_flexible_position<'de, D>(deserializer: D) -> Result<Position, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = FlexPosition::deserialize(deserializer)?;
    let phase = match raw.phase {
        Some(p) => Some(p.into_phase()?),
        None => None,
    };
    let turn = match raw.turn {
        Some(t) => Some(t.into_player()?),
        None => None,
    };
    let board = match raw.board {
        Some(tiles) => {
            let mut out = Vec::with_capacity(tiles.len());
            for t in tiles {
                let owner = match t.owner {
                    Some(o) => Some(o.into_player()?),
                    None => None,
                };
                out.push(PositionTile {
                    row: t.row,
                    col: t.col,
                    owner,
                    pawns: t.pawns,
                    card_id: t.card_id,
                    permanent_delta: t.permanent_delta,
                    enhanced_once: t.enhanced_once,
                    enfeebled_once: t.enfeebled_once,
                    thresholds: t.thresholds,
                    tile_bonus: t.tile_bonus,
                });
            }
            Some(out)
        }
        None => None,
    };
    Ok(Position {
        seed: raw.seed,
        phase,
        turn,
        passes: raw.passes,
        board,
        hands: raw.hands,
        decks: raw.decks,
        discard: raw.discard,
        no_turn_draw: raw.no_turn_draw,
    })
}
