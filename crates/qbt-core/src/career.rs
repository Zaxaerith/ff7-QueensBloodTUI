// SPDX-License-Identifier: GPL-3.0-only
//! Career Mode progression catalog (`career.v1.json`), 12 Blood Hunter ranks, 9-region + Boss
//! sequential unlock ladder, deterministic 145-card collection derivation, reverse unlock-source
//! lookup, career deck validation, and post-match unlock diffing.

use crate::card::{CardId, Rarity};
use crate::catalog::{CardCatalog, NUMBERED_CARD_MAX, NUMBERED_CARD_MIN};
use crate::challengers::{ChallengerDifficulty, SHADOWBLOOD_QUEEN_ID, pick_4_locale};
use crate::i18n::Locale;
use crate::survival::{SurvivalMedal, SurvivalStatus};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;
use thiserror::Error;

pub const CAREER_SCHEMA_VERSION: u32 = 1;
pub const FULL_BLOOD_RANK_COUNT: usize = 12;
pub const FULL_WORLD_TOUR_REGION_COUNT: usize = 9;
pub const FULL_PROGRESSION_STAGE_COUNT: usize = 10;
pub const FULL_CAREER_NUMBERED_CARDS: usize = 145;
pub const FULL_CAREER_MAX_COPIES: usize = 230;
pub const BOSS_PROGRESSION_REGION_ID: &str = "boss";

const EMBEDDED_CAREER_JSON: &str = include_str!("../../../assets/data/career.v1.json");

static EMBEDDED_CAREER_CATALOG: OnceLock<CareerCatalog> = OnceLock::new();

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CareerError {
    #[error("failed to parse career JSON: {0}")]
    Json(String),
    #[error("unsupported career schema_version {0} (expected {CAREER_SCHEMA_VERSION})")]
    UnsupportedSchemaVersion(u32),
    #[error("invalid career catalog: {0}")]
    InvalidCatalog(String),
}

/// One tier on the 12-rank Blood Hunter ladder (`Rank 1 Bloodathalon` .. `Rank 12 Blood Grandmaster`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BloodRankDef {
    pub rank: u8,
    pub key: String,
    pub title_en: String,
    pub title_zh: String,
    #[serde(default)]
    pub title_zh_tw: String,
    #[serde(default)]
    pub title_ja: String,
    pub min_points: usize,
}

impl BloodRankDef {
    pub fn title(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.title_zh,
            &self.title_zh_tw,
            &self.title_en,
            &self.title_ja,
        )
    }
}

/// One stage on the sequential 9-region + Shadowblood Queen Boss unlock ladder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionProgressionDef {
    pub id: String,
    pub order: u8,
    pub name_en: String,
    pub name_zh: String,
    #[serde(default)]
    pub name_zh_tw: String,
    #[serde(default)]
    pub name_ja: String,
    pub min_rank: u8,
    pub min_defeated: usize,
    #[serde(default)]
    pub is_boss: bool,
    #[serde(default)]
    pub challenger_ids: Vec<String>,
}

impl RegionProgressionDef {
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

/// Source category for a deterministic Career Mode card unlock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CareerUnlockKind {
    Starter,
    Challenger,
    Boss,
    Tournament,
    Carnival,
    #[serde(alias = "gold-saucer")]
    GoldSaucer,
    Survival,
}

/// Single deterministic unlock grant entry from `career.v1.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnlockGrantDef {
    pub kind: CareerUnlockKind,
    pub target_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reward_card_id: Option<CardId>,
    #[serde(default)]
    pub booster_cards: Vec<CardId>,
    pub cards: Vec<CardId>,
}

/// Runtime-immutable Career Mode rules & unlock catalog loaded from `career.v1.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CareerCatalog {
    schema_version: u32,
    source_project: String,
    source_version: String,
    rules_version: String,
    total_numbered_cards: usize,
    total_max_copies: usize,
    free_play_unlocks_all: bool,
    blood_ranks: Vec<BloodRankDef>,
    region_progression: Vec<RegionProgressionDef>,
    region_index: BTreeMap<String, usize>,
    starter_deck: Vec<CardId>,
    starter_sideboard: Vec<CardId>,
    unlock_grants: Vec<UnlockGrantDef>,
}

#[derive(Deserialize)]
struct RawCareerCatalog {
    schema_version: u32,
    #[serde(default)]
    source_project: Option<String>,
    #[serde(default)]
    source_version: Option<String>,
    #[serde(default)]
    rules_version: Option<String>,
    #[serde(default = "default_total_numbered")]
    total_numbered_cards: usize,
    #[serde(default = "default_total_max_copies")]
    total_max_copies: usize,
    #[serde(default = "default_free_play_unlocks_all")]
    free_play_unlocks_all: bool,
    blood_ranks: Vec<BloodRankDef>,
    region_progression: Vec<RegionProgressionDef>,
    starter_deck: Vec<CardId>,
    starter_sideboard: Vec<CardId>,
    unlock_grants: Vec<UnlockGrantDef>,
}

fn default_total_numbered() -> usize {
    FULL_CAREER_NUMBERED_CARDS
}

fn default_total_max_copies() -> usize {
    FULL_CAREER_MAX_COPIES
}

fn default_free_play_unlocks_all() -> bool {
    true
}

impl CareerCatalog {
    /// Compile-time embedded Career Mode catalog (12 Blood Ranks, 9 regions + Boss progression,
    /// starter 15-card deck + 6 sideboard cards, and 66 deterministic unlock grants covering all
    /// 145 numbered cards / 230 max copies).
    pub fn embedded() -> &'static Self {
        EMBEDDED_CAREER_CATALOG.get_or_init(|| {
            let catalog = Self::from_json_str(EMBEDDED_CAREER_JSON)
                .expect("embedded assets/data/career.v1.json must be valid");
            assert_eq!(
                catalog.blood_ranks().len(),
                FULL_BLOOD_RANK_COUNT,
                "embedded career catalog must contain {FULL_BLOOD_RANK_COUNT} blood ranks"
            );
            assert_eq!(
                catalog.region_progression().len(),
                FULL_PROGRESSION_STAGE_COUNT,
                "embedded career catalog must contain {FULL_PROGRESSION_STAGE_COUNT} progression stages"
            );
            catalog
        })
    }

    /// Parse and validate a `career.v1.json` document.
    pub fn from_json_str(json: &str) -> Result<Self, CareerError> {
        let raw: RawCareerCatalog =
            serde_json::from_str(json).map_err(|e| CareerError::Json(e.to_string()))?;
        if raw.schema_version != CAREER_SCHEMA_VERSION {
            return Err(CareerError::UnsupportedSchemaVersion(raw.schema_version));
        }
        if raw.blood_ranks.is_empty() {
            return Err(CareerError::InvalidCatalog(
                "blood_ranks must not be empty".into(),
            ));
        }
        for (idx, rank) in raw.blood_ranks.iter().enumerate() {
            if usize::from(rank.rank) != idx + 1 {
                return Err(CareerError::InvalidCatalog(format!(
                    "blood_ranks entry {idx} has rank {} (expected {})",
                    rank.rank,
                    idx + 1
                )));
            }
            if idx > 0 && rank.min_points < raw.blood_ranks[idx - 1].min_points {
                return Err(CareerError::InvalidCatalog(format!(
                    "blood_ranks min_points must be non-decreasing at rank {}",
                    rank.rank
                )));
            }
        }

        let mut region_index = BTreeMap::new();
        for (idx, stage) in raw.region_progression.iter().enumerate() {
            if stage.id.trim().is_empty() {
                return Err(CareerError::InvalidCatalog(
                    "region_progression id must not be empty".into(),
                ));
            }
            if region_index.insert(stage.id.clone(), idx).is_some() {
                return Err(CareerError::InvalidCatalog(format!(
                    "duplicate region_progression id '{}'",
                    stage.id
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
            total_numbered_cards: raw.total_numbered_cards,
            total_max_copies: raw.total_max_copies,
            free_play_unlocks_all: raw.free_play_unlocks_all,
            blood_ranks: raw.blood_ranks,
            region_progression: raw.region_progression,
            region_index,
            starter_deck: raw.starter_deck,
            starter_sideboard: raw.starter_sideboard,
            unlock_grants: raw.unlock_grants,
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

    pub fn total_numbered_cards(&self) -> usize {
        self.total_numbered_cards
    }

    pub fn total_max_copies(&self) -> usize {
        self.total_max_copies
    }

    pub fn free_play_unlocks_all(&self) -> bool {
        self.free_play_unlocks_all
    }

    pub fn blood_ranks(&self) -> &[BloodRankDef] {
        &self.blood_ranks
    }

    pub fn region_progression(&self) -> &[RegionProgressionDef] {
        &self.region_progression
    }

    pub fn world_tour_regions(&self) -> Vec<&RegionProgressionDef> {
        self.region_progression
            .iter()
            .filter(|stage| !stage.is_boss)
            .collect()
    }

    pub fn region_stage(&self, region_id: &str) -> Option<&RegionProgressionDef> {
        self.region_index
            .get(region_id)
            .map(|&idx| &self.region_progression[idx])
    }

    pub fn starter_deck(&self) -> &[CardId] {
        &self.starter_deck
    }

    pub fn starter_sideboard(&self) -> &[CardId] {
        &self.starter_sideboard
    }

    pub fn unlock_grants(&self) -> &[UnlockGrantDef] {
        &self.unlock_grants
    }

    pub fn grant_for(&self, kind: CareerUnlockKind, target_id: &str) -> Option<&UnlockGrantDef> {
        self.unlock_grants
            .iter()
            .find(|g| g.kind == kind && g.target_id == target_id)
    }
}

/// Per-challenger (or Shadowblood Queen Boss) victory record in Career Mode.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChallengerRecord {
    pub wins: u32,
    pub best_score: i64,
    pub best_margin: i64,
    #[serde(default)]
    pub difficulties_cleared: Vec<ChallengerDifficulty>,
}

/// Per-puzzle Card Carnival clear record.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarnivalRecord {
    pub cleared: bool,
    pub best_score: i64,
    pub best_margin: i64,
}

/// Per-challenge Gold Saucer single-match record.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoldSaucerRecord {
    pub wins: u32,
    pub best_score: i64,
    pub best_margin: i64,
}

/// Per-gauntlet Gold Saucer Survival record.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurvivalRecord {
    pub clears: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best_medal: Option<SurvivalMedal>,
    pub best_cumulative_score: i64,
    pub best_rounds_cleared: usize,
}

/// Shinra-8 Cruise Tournament career honor record.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentRecord {
    pub championships: u32,
    pub exhibition_cleared: bool,
    pub best_run_wins: usize,
}

/// Serializable Career Mode player progression state (used to purely derive Blood Rank,
/// region unlocks, and owned copies of `#001..#145`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CareerProgress {
    #[serde(default)]
    pub challengers: BTreeMap<String, ChallengerRecord>,
    #[serde(default)]
    pub carnival: BTreeMap<String, CarnivalRecord>,
    #[serde(default)]
    pub gold_saucer: BTreeMap<String, GoldSaucerRecord>,
    #[serde(default)]
    pub survival: BTreeMap<String, SurvivalRecord>,
    #[serde(default)]
    pub tournament: TournamentRecord,
}

impl CareerProgress {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a player victory against a World Tour challenger or Shadowblood Queen Boss.
    pub fn record_challenger_win(
        &mut self,
        npc_id: &str,
        difficulty: ChallengerDifficulty,
        player_score: i64,
        opponent_score: i64,
    ) {
        let score = player_score.max(0);
        let margin = (player_score - opponent_score).max(0);
        let entry = self.challengers.entry(npc_id.to_string()).or_default();
        entry.wins = entry.wins.saturating_add(1);
        entry.best_score = entry.best_score.max(score);
        entry.best_margin = entry.best_margin.max(margin);
        if !entry.difficulties_cleared.contains(&difficulty) {
            entry.difficulties_cleared.push(difficulty);
            entry.difficulties_cleared.sort();
        }
    }

    /// Record a Card Carnival puzzle clear.
    pub fn record_carnival_clear(
        &mut self,
        puzzle_id: &str,
        player_score: i64,
        opponent_score: i64,
    ) {
        let score = player_score.max(0);
        let margin = (player_score - opponent_score).max(0);
        let entry = self.carnival.entry(puzzle_id.to_string()).or_default();
        entry.cleared = true;
        entry.best_score = entry.best_score.max(score);
        entry.best_margin = entry.best_margin.max(margin);
    }

    /// Record a Gold Saucer special-rule challenge victory.
    pub fn record_gold_saucer_win(
        &mut self,
        challenge_id: &str,
        player_score: i64,
        opponent_score: i64,
    ) {
        let score = player_score.max(0);
        let margin = (player_score - opponent_score).max(0);
        let entry = self
            .gold_saucer
            .entry(challenge_id.to_string())
            .or_default();
        entry.wins = entry.wins.saturating_add(1);
        entry.best_score = entry.best_score.max(score);
        entry.best_margin = entry.best_margin.max(margin);
    }

    /// Record a finalized Gold Saucer Survival run. Failed runs still preserve best score/rounds.
    pub fn record_survival_run(
        &mut self,
        challenge_id: &str,
        status: SurvivalStatus,
        cumulative_score: i64,
        rounds_cleared: usize,
    ) {
        if !status.is_finished() {
            return;
        }
        let medal = status.medal();
        let entry = self.survival.entry(challenge_id.to_string()).or_default();
        if medal.is_some() {
            entry.clears = entry.clears.saturating_add(1);
        }
        entry.best_medal = match (entry.best_medal, medal) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        entry.best_cumulative_score = entry.best_cumulative_score.max(cumulative_score.max(0));
        entry.best_rounds_cleared = entry.best_rounds_cleared.max(rounds_cleared);
    }

    /// Record a finalized Shinra-8 Cruise Tournament run.
    pub fn record_tournament_run(
        &mut self,
        wins: usize,
        championship_won: bool,
        exhibition_cleared: bool,
    ) {
        if championship_won {
            self.tournament.championships = self.tournament.championships.saturating_add(1);
        }
        self.tournament.exhibition_cleared |= exhibition_cleared;
        self.tournament.best_run_wins = self.tournament.best_run_wins.max(wins);
    }

    pub fn defeated_challenger_count(&self) -> usize {
        self.challengers.values().filter(|r| r.wins > 0).count()
    }

    pub fn is_challenger_defeated(&self, npc_id: &str) -> bool {
        self.challengers.get(npc_id).is_some_and(|r| r.wins > 0)
    }

    pub fn is_boss_defeated(&self) -> bool {
        self.is_challenger_defeated(SHADOWBLOOD_QUEEN_ID)
    }
}

/// Computed Blood Hunter Rank status derived from `CareerProgress`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BloodRankInfo {
    pub rank: u8,
    pub max_rank: u8,
    pub key: String,
    pub title_en: String,
    pub title_zh: String,
    #[serde(default)]
    pub title_zh_tw: String,
    #[serde(default)]
    pub title_ja: String,
    pub points: usize,
    pub current_threshold: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_threshold: Option<usize>,
    pub wins_to_next_rank: usize,
    pub is_max_rank: bool,
}

impl BloodRankInfo {
    pub fn title(&self, locale: Locale) -> &str {
        pick_4_locale(
            locale,
            &self.title_zh,
            &self.title_zh_tw,
            &self.title_en,
            &self.title_ja,
        )
    }
}

/// Derived Career Mode card ownership across `#001..#145`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CareerCollection {
    pub owned_copies: BTreeMap<CardId, u8>,
    pub unlocked_unique: usize,
    pub total_unique: usize,
    pub unlocked_copies: usize,
    pub total_copies: usize,
}

impl CareerCollection {
    pub fn owned(&self, card_id: CardId) -> u8 {
        self.owned_copies.get(&card_id).copied().unwrap_or(0)
    }

    pub fn is_unlocked(&self, card_id: CardId) -> bool {
        self.owned(card_id) > 0
    }
}

/// Reverse-lookup provenance describing where a numbered card can be unlocked in Career Mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardUnlockSource {
    pub kind: CareerUnlockKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_id: Option<String>,
    pub is_primary_reward: bool,
}

/// A single card copy deficit preventing a deck from being played in Career Mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CareerLockedCard {
    pub card_id: CardId,
    pub needed: u8,
    pub owned: u8,
}

/// Result of validating a deck against a player's Career Mode owned card collection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CareerDeckValidation {
    pub ok: bool,
    pub locked_cards: Vec<CareerLockedCard>,
}

/// Diff entry highlighting a newly unlocked card or upgraded copy count after a match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardUnlockDelta {
    pub card_id: CardId,
    pub before_copies: u8,
    pub after_copies: u8,
    pub is_new_card: bool,
}

fn max_copies_for_card(card_id: CardId, card_catalog: &CardCatalog) -> u8 {
    match card_catalog.get(card_id).map(|c| c.rarity) {
        Some(Rarity::Legendary) => 1,
        Some(Rarity::Standard) => 2,
        Some(Rarity::Token) | None => 0,
    }
}

fn is_grant_unlocked(grant: &UnlockGrantDef, progress: &CareerProgress) -> bool {
    match grant.kind {
        CareerUnlockKind::Starter => true,
        CareerUnlockKind::Challenger | CareerUnlockKind::Boss => progress
            .challengers
            .get(&grant.target_id)
            .is_some_and(|r| r.wins > 0),
        CareerUnlockKind::Tournament => progress.tournament.championships > 0,
        CareerUnlockKind::Carnival => progress
            .carnival
            .get(&grant.target_id)
            .is_some_and(|r| r.cleared),
        CareerUnlockKind::GoldSaucer => progress
            .gold_saucer
            .get(&grant.target_id)
            .is_some_and(|r| r.wins > 0),
        CareerUnlockKind::Survival => progress
            .survival
            .get(&grant.target_id)
            .is_some_and(|r| r.clears > 0 || r.best_medal.is_some()),
    }
}

/// Compute Blood Hunter Rank (Lv.1..Lv.12) using the embedded `CareerCatalog`.
/// Points = distinct defeated challengers/Boss + 1 point for winning the Shinra-8 Tournament.
pub fn blood_rank_info(progress: &CareerProgress) -> BloodRankInfo {
    blood_rank_info_with_catalog(progress, CareerCatalog::embedded())
}

pub fn blood_rank_info_with_catalog(
    progress: &CareerProgress,
    career_catalog: &CareerCatalog,
) -> BloodRankInfo {
    let defeated = progress.defeated_challenger_count();
    let tournament_point = usize::from(progress.tournament.championships > 0);
    let points = defeated + tournament_point;

    let ranks = career_catalog.blood_ranks();
    let mut current_idx = 0usize;
    for (idx, spec) in ranks.iter().enumerate() {
        if points >= spec.min_points {
            current_idx = idx;
        }
    }
    let current = &ranks[current_idx];
    let next = ranks.get(current_idx + 1);
    let next_threshold = next.map(|n| n.min_points);
    let wins_to_next_rank = next_threshold.map_or(0, |th| th.saturating_sub(points));

    BloodRankInfo {
        rank: current.rank,
        max_rank: ranks.len() as u8,
        key: current.key.clone(),
        title_en: current.title_en.clone(),
        title_zh: current.title_zh.clone(),
        title_zh_tw: current.title_zh_tw.clone(),
        title_ja: current.title_ja.clone(),
        points,
        current_threshold: current.min_points,
        next_threshold,
        wins_to_next_rank,
        is_max_rank: next.is_none(),
    }
}

/// Return all currently unlocked World Tour regions (ordered Kalm -> Nibel, excluding the Boss
/// stage, which is queried via `is_boss_unlocked`).
pub fn unlocked_regions(progress: &CareerProgress) -> Vec<&'static RegionProgressionDef> {
    unlocked_regions_with_catalog(progress, CareerCatalog::embedded())
}

pub fn unlocked_regions_with_catalog<'a>(
    progress: &CareerProgress,
    career_catalog: &'a CareerCatalog,
) -> Vec<&'a RegionProgressionDef> {
    let rank_info = blood_rank_info_with_catalog(progress, career_catalog);
    let defeated = progress.defeated_challenger_count();
    career_catalog
        .region_progression()
        .iter()
        .filter(|stage| {
            !stage.is_boss && rank_info.rank >= stage.min_rank && defeated >= stage.min_defeated
        })
        .collect()
}

/// Check whether a specific progression region (including `"boss"`) is unlocked in Career Mode.
pub fn is_region_unlocked(progress: &CareerProgress, region_id: &str) -> bool {
    is_region_unlocked_with_catalog(progress, region_id, CareerCatalog::embedded())
}

pub fn is_region_unlocked_with_catalog(
    progress: &CareerProgress,
    region_id: &str,
    career_catalog: &CareerCatalog,
) -> bool {
    let Some(stage) = career_catalog.region_stage(region_id) else {
        return false;
    };
    let rank_info = blood_rank_info_with_catalog(progress, career_catalog);
    let defeated = progress.defeated_challenger_count();
    rank_info.rank >= stage.min_rank && defeated >= stage.min_defeated
}

/// Check whether the Shadowblood Queen final Boss encounter is unlocked in Career Mode.
pub fn is_boss_unlocked(progress: &CareerProgress) -> bool {
    is_boss_unlocked_with_catalog(progress, CareerCatalog::embedded())
}

pub fn is_boss_unlocked_with_catalog(
    progress: &CareerProgress,
    career_catalog: &CareerCatalog,
) -> bool {
    is_region_unlocked_with_catalog(progress, BOSS_PROGRESSION_REGION_ID, career_catalog)
}

/// Purely derive the player's Career Mode card collection (`#001..#145` -> owned copies `0|1|2`)
/// using the embedded catalogs.
pub fn compute_career_collection(progress: &CareerProgress) -> CareerCollection {
    compute_career_collection_with_catalog(
        progress,
        CareerCatalog::embedded(),
        CardCatalog::embedded(),
    )
}

pub fn compute_career_collection_with_catalog(
    progress: &CareerProgress,
    career_catalog: &CareerCatalog,
    card_catalog: &CardCatalog,
) -> CareerCollection {
    let mut owned_copies = BTreeMap::new();
    let mut total_copies = 0usize;
    let mut total_unique = 0usize;

    for card_id in NUMBERED_CARD_MIN..=NUMBERED_CARD_MAX {
        let cap = max_copies_for_card(card_id, card_catalog);
        if cap == 0 {
            continue;
        }
        owned_copies.insert(card_id, 0u8);
        total_unique += 1;
        total_copies += usize::from(cap);
    }

    // 1. Starter 15-card deck (increment per copy up to rarity cap).
    for &card_id in career_catalog.starter_deck() {
        let cap = max_copies_for_card(card_id, card_catalog);
        if cap > 0
            && let Some(slot) = owned_copies.get_mut(&card_id)
        {
            *slot = (*slot + 1).min(cap);
        }
    }

    // 2. Starter 6-card sideboard (granted at full rarity cap for early deck tinkering).
    for &card_id in career_catalog.starter_sideboard() {
        let cap = max_copies_for_card(card_id, card_catalog);
        if cap > 0
            && let Some(slot) = owned_copies.get_mut(&card_id)
        {
            *slot = cap;
        }
    }

    // 3. Deterministic grants from defeated challengers, Boss, Tournament, Carnival, Gold Saucer & Survival.
    for grant in career_catalog.unlock_grants() {
        if !is_grant_unlocked(grant, progress) {
            continue;
        }
        for &card_id in &grant.cards {
            let cap = max_copies_for_card(card_id, card_catalog);
            if cap > 0
                && let Some(slot) = owned_copies.get_mut(&card_id)
            {
                *slot = cap;
            }
        }
    }

    let mut unlocked_unique = 0usize;
    let mut unlocked_copies = 0usize;
    for &count in owned_copies.values() {
        if count > 0 {
            unlocked_unique += 1;
            unlocked_copies += usize::from(count);
        }
    }

    CareerCollection {
        owned_copies,
        unlocked_unique,
        total_unique,
        unlocked_copies,
        total_copies,
    }
}

/// Reverse-lookup every deterministic Career Mode unlock source for a numbered card (`#001..#145`).
/// Unknown or token IDs return an empty vector.
pub fn card_unlock_sources(card_id: CardId) -> Vec<CardUnlockSource> {
    card_unlock_sources_with_catalog(card_id, CareerCatalog::embedded())
}

pub fn card_unlock_sources_with_catalog(
    card_id: CardId,
    career_catalog: &CareerCatalog,
) -> Vec<CardUnlockSource> {
    if !(NUMBERED_CARD_MIN..=NUMBERED_CARD_MAX).contains(&card_id) {
        return Vec::new();
    }
    let mut sources = Vec::new();
    let in_starter = career_catalog.starter_deck().contains(&card_id)
        || career_catalog.starter_sideboard().contains(&card_id);
    if in_starter {
        sources.push(CardUnlockSource {
            kind: CareerUnlockKind::Starter,
            target_id: None,
            is_primary_reward: false,
        });
    }

    let mut seen: BTreeSet<(CareerUnlockKind, String)> = BTreeSet::new();
    for grant in career_catalog.unlock_grants() {
        if !grant.cards.contains(&card_id) {
            continue;
        }
        if !seen.insert((grant.kind, grant.target_id.clone())) {
            continue;
        }
        sources.push(CardUnlockSource {
            kind: grant.kind,
            target_id: Some(grant.target_id.clone()),
            is_primary_reward: grant.reward_card_id == Some(card_id),
        });
    }
    sources
}

/// Validate that every card copy in `cards` is owned in the player's Career Mode `collection`.
pub fn validate_career_deck(
    cards: &[CardId],
    collection: &CareerCollection,
) -> CareerDeckValidation {
    let mut needed_by_card: BTreeMap<CardId, u8> = BTreeMap::new();
    for &card_id in cards {
        let entry = needed_by_card.entry(card_id).or_insert(0);
        *entry = entry.saturating_add(1);
    }

    let mut locked_cards = Vec::new();
    for (card_id, needed) in needed_by_card {
        let owned = collection.owned(card_id);
        if needed > owned {
            locked_cards.push(CareerLockedCard {
                card_id,
                needed,
                owned,
            });
        }
    }

    CareerDeckValidation {
        ok: locked_cards.is_empty(),
        locked_cards,
    }
}

/// Diff two `CareerCollection` snapshots to list every newly unlocked card or copy increase
/// (sorted by `card_id`), powering post-match "★ New Card Unlocked" banners.
pub fn diff_newly_unlocked_cards(
    before: &CareerCollection,
    after: &CareerCollection,
) -> Vec<CardUnlockDelta> {
    let mut deltas = Vec::new();
    for (&card_id, &after_copies) in &after.owned_copies {
        let before_copies = before.owned(card_id);
        if after_copies > before_copies {
            deltas.push(CardUnlockDelta {
                card_id,
                before_copies,
                after_copies,
                is_new_card: before_copies == 0,
            });
        }
    }
    deltas
}
