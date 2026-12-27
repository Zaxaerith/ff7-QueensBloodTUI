// SPDX-License-Identifier: GPL-3.0-only
//! Lightweight local persistence (`std::fs` + `serde_json`) storing:
//! - User custom 15-card deck
//! - Cleared Card Carnival puzzle IDs
//! - Defeated World Tour challenger & Boss NPC IDs
//! - Recent 20 match replays for Replay History & AI Coach review.
//!
//! Defaults to `%APPDATA%\FF7QueensBloodTUI\save.v1.json` on Windows or
//! `$XDG_CONFIG_HOME/ff7-queens-blood-tui/save.v1.json` (`~/.config/...`) on Unix,
//! overridable via `--data-dir <DIR>`.

use crate::input::ControlConfig;
use crate::renderer::halfblock::{BackdropMode, GraphicsMode};
use crate::theme::ThemeId;
use crate::widgets::world_map::MapProjection;
use qbt_core::{
    CardId, CareerProgress, ChallengerDifficulty, DailyMedal, DraftSession, Locale, Player, Replay,
    SavedSurvival, SavedTournament, TUTORIAL_LESSON_COUNT, WorkshopDraft,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const SAVE_SCHEMA_VERSION: u32 = 1;
pub const SAVE_FILE_NAME: &str = "save.v1.json";
pub const MAX_SAVED_REPLAYS: usize = 20;
pub const CUSTOM_DECK_SLOTS: usize = 8;
pub const WORKSHOP_DRAFT_SLOTS: usize = 8;
pub const MAX_DECK_NAME_CHARS: usize = 24;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedDeck {
    pub name: String,
    #[serde(default)]
    pub cards: Vec<CardId>,
}

impl NamedDeck {
    pub fn default_slot(index: usize) -> Self {
        Self {
            name: format!("自建牌组 {}", index + 1),
            cards: Vec::new(),
        }
    }
}

/// Active battle deck selection shared globally across Free Battle, World Tour, and Main Lobby.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "index", rename_all = "snake_case")]
pub enum ActiveDeckRef {
    Preset(usize),
    Custom(usize),
}

impl Default for ActiveDeckRef {
    fn default() -> Self {
        ActiveDeckRef::Preset(0)
    }
}

pub fn default_custom_deck_slots() -> Vec<NamedDeck> {
    (0..CUSTOM_DECK_SLOTS)
        .map(NamedDeck::default_slot)
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedReplay {
    pub id: u64,
    pub title_zh: String,
    pub title_en: String,
    pub p1_score: i64,
    pub p2_score: i64,
    #[serde(default)]
    pub winner: Option<Player>,
    #[serde(default)]
    pub opponent_npc_id: Option<String>,
    pub step_count: usize,
    pub replay: Replay,
}

/// Local offline completion & best-score record for one Daily Challenge date (`YYYYMMDD`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyRecord {
    pub date_yyyymmdd: u32,
    pub attempts: u32,
    pub wins: u32,
    pub best_player_score: i64,
    pub best_opponent_score: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best_medal: Option<DailyMedal>,
    pub cleared: bool,
}

use qbt_core::expedition::{ExpeditionSession, MateriaRelicId};

// Core relic IDs have equality but no ordering. Keep the same wire representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CollectedRelic(pub MateriaRelicId);
impl Ord for CollectedRelic {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.0 as u8).cmp(&(other.0 as u8))
    }
}
impl PartialOrd for CollectedRelic {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpeditionStats {
    pub runs_started: u32,
    pub runs_cleared: u32,
    pub best_act: usize,
    pub best_wins: usize,
    pub best_score: i64,
    pub flawless_clears: u32,
    pub discovered_relics: BTreeSet<CollectedRelic>,
    #[serde(default)]
    pub lost_hp: bool,
    #[serde(default)]
    pub new_medals: [bool; 3],
}
impl ExpeditionStats {
    pub fn medals(&self) -> [bool; 3] {
        [
            self.runs_cleared > 0,
            self.discovered_relics.len() >= 10,
            self.flawless_clears > 0,
        ]
    }
}

/// Local aggregate stats across Mako Draft Arena runs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftStats {
    pub runs_started: u32,
    pub runs_cleared: u32,
    pub best_wins: usize,
    pub best_score: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveData {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Legacy single-slot custom deck field retained for lossless v1 -> multi-slot migration.
    #[serde(default)]
    pub custom_deck: Vec<CardId>,
    /// 8 named custom deck slots (Slot 1..Slot 8).
    #[serde(default)]
    pub custom_decks: Vec<NamedDeck>,
    /// Globally selected battle deck (`Preset(0..8)` or `Custom(0..8)`).
    #[serde(default)]
    pub active_deck: ActiveDeckRef,
    #[serde(default)]
    pub cleared_puzzles: BTreeSet<String>,
    #[serde(default)]
    pub defeated_challengers: BTreeSet<String>,
    #[serde(default)]
    pub recent_replays: Vec<SavedReplay>,
    #[serde(default)]
    pub controls: ControlConfig,
    /// Career Mode enabled (`true` = Blood Hunter Career progression + card collection locks;
    /// `false` = Free Play with all cards & regions open).
    #[serde(default = "default_career_mode")]
    pub career_mode: bool,
    /// Full FF7 Rebirth Career Mode progression (World Tour, Carnival, Gold Saucer, Survival, Tournament).
    #[serde(default)]
    pub career_progress: CareerProgress,
    /// Active Shinra-8 Cruise Tournament resume checkpoint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_tournament: Option<SavedTournament>,
    /// Active Gold Saucer Survival gauntlet resume checkpoint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_survival: Option<SavedSurvival>,
    /// Persisted UI / card description language preference (`[L]`).
    #[serde(default)]
    pub locale: Locale,
    /// Persisted sprite graphics renderer mode (`[M]`: Halfblock vs TextOnly).
    #[serde(default)]
    pub graphics: GraphicsMode,
    /// Persisted sprite backdrop matte preference (`[B]`: SubtleFrame vs TerminalNative).
    #[serde(default)]
    pub backdrop: BackdropMode,
    /// Persisted retro terminal color theme (`--theme` / `[K]` settings).
    #[serde(default)]
    pub theme: ThemeId,
    /// Persisted Gaia World Map GIS projection preference (`[J]` on World Tour map).
    #[serde(default)]
    pub map_projection: MapProjection,
    /// Local offline Daily Challenge completion records keyed by `YYYYMMDD`.
    #[serde(default)]
    pub daily_records: BTreeMap<u32, DailyRecord>,
    /// Active Mako Draft Arena resume checkpoint (`DraftSession`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_draft: Option<DraftSession>,
    /// Aggregate local Mako Draft Arena stats.
    #[serde(default)]
    pub draft_stats: DraftStats,
    #[serde(default)]
    pub active_expedition: Option<ExpeditionSession>,
    #[serde(default)]
    pub expedition_stats: ExpeditionStats,
    /// Local Puzzle Workshop editable draft slots (up to 8 slots, backward compatible).
    #[serde(default)]
    pub workshop_drafts: Vec<WorkshopDraft>,
    /// Persisted Kalm Town 5-lesson official tutorial completion flags (`0..5`).
    #[serde(default)]
    pub tutorial_completed_lessons: [bool; TUTORIAL_LESSON_COUNT],
}

fn default_schema_version() -> u32 {
    SAVE_SCHEMA_VERSION
}

fn default_career_mode() -> bool {
    true
}

impl SaveData {
    /// Ensure 8 valid named custom deck slots exist and losslessly migrate legacy `custom_deck`
    /// into Slot 1 when loading an older save file.
    pub fn normalize_decks(&mut self) {
        if self.custom_decks.is_empty() {
            self.custom_decks = default_custom_deck_slots();
            if !self.custom_deck.is_empty() {
                self.custom_decks[0].cards = self.custom_deck.clone();
            }
        }
        while self.custom_decks.len() < CUSTOM_DECK_SLOTS {
            let idx = self.custom_decks.len();
            self.custom_decks.push(NamedDeck::default_slot(idx));
        }
        if self.custom_decks.len() > CUSTOM_DECK_SLOTS {
            self.custom_decks.truncate(CUSTOM_DECK_SLOTS);
        }
        for (idx, slot) in self.custom_decks.iter_mut().enumerate() {
            let trimmed: String = slot.name.trim().chars().take(MAX_DECK_NAME_CHARS).collect();
            if trimmed.is_empty() {
                slot.name = format!("自建牌组 {}", idx + 1);
            } else {
                slot.name = trimmed;
            }
        }
        if let ActiveDeckRef::Custom(idx) = self.active_deck
            && idx >= CUSTOM_DECK_SLOTS
        {
            self.active_deck = ActiveDeckRef::Custom(CUSTOM_DECK_SLOTS - 1);
        }
        // Keep legacy field synchronized with slot 0
        self.custom_deck = self.custom_decks[0].cards.clone();
    }

    /// Losslessly synchronize legacy `defeated_challengers` / `cleared_puzzles` sets into
    /// `career_progress` (and mirror back) so older save files never lose progress.
    pub fn normalize_career(&mut self) {
        for npc_id in &self.defeated_challengers {
            if !self.career_progress.is_challenger_defeated(npc_id) {
                self.career_progress.record_challenger_win(
                    npc_id,
                    ChallengerDifficulty::Normal,
                    0,
                    0,
                );
            }
        }
        for puzzle_id in &self.cleared_puzzles {
            let already = self
                .career_progress
                .carnival
                .get(puzzle_id)
                .is_some_and(|r| r.cleared);
            if !already {
                self.career_progress.record_carnival_clear(puzzle_id, 0, 0);
            }
        }
        for (npc_id, rec) in &self.career_progress.challengers {
            if rec.wins > 0 {
                self.defeated_challengers.insert(npc_id.clone());
            }
        }
        for (puzzle_id, rec) in &self.career_progress.carnival {
            if rec.cleared {
                self.cleared_puzzles.insert(puzzle_id.clone());
            }
        }
    }
}

impl Default for SaveData {
    fn default() -> Self {
        Self {
            schema_version: SAVE_SCHEMA_VERSION,
            custom_deck: Vec::new(),
            custom_decks: default_custom_deck_slots(),
            active_deck: ActiveDeckRef::default(),
            cleared_puzzles: BTreeSet::new(),
            defeated_challengers: BTreeSet::new(),
            recent_replays: Vec::new(),
            controls: ControlConfig::default(),
            career_mode: default_career_mode(),
            career_progress: CareerProgress::default(),
            active_tournament: None,
            active_survival: None,
            locale: Locale::default(),
            graphics: GraphicsMode::default(),
            backdrop: BackdropMode::default(),
            theme: ThemeId::default(),
            map_projection: MapProjection::default(),
            daily_records: BTreeMap::new(),
            active_draft: None,
            draft_stats: DraftStats::default(),
            active_expedition: None,
            expedition_stats: ExpeditionStats::default(),
            workshop_drafts: Vec::new(),
            tutorial_completed_lessons: [false; TUTORIAL_LESSON_COUNT],
        }
    }
}

#[derive(Debug, Clone)]
pub struct SaveStore {
    file_path: Option<PathBuf>,
    pub data: SaveData,
    pub last_error: Option<String>,
}

impl SaveStore {
    /// Resolve the default OS config directory (`%APPDATA%\FF7QueensBloodTUI` on Windows,
    /// `$XDG_CONFIG_HOME/ff7-queens-blood-tui` or `$HOME/.config/ff7-queens-blood-tui` on Unix).
    pub fn default_data_dir() -> Option<PathBuf> {
        #[cfg(windows)]
        {
            if let Ok(appdata) = env::var("APPDATA")
                && !appdata.trim().is_empty()
            {
                return Some(PathBuf::from(appdata).join("FF7QueensBloodTUI"));
            }
            if let Ok(profile) = env::var("USERPROFILE")
                && !profile.trim().is_empty()
            {
                return Some(
                    PathBuf::from(profile)
                        .join(".config")
                        .join("FF7QueensBloodTUI"),
                );
            }
            None
        }
        #[cfg(not(windows))]
        {
            if let Ok(xdg) = env::var("XDG_CONFIG_HOME")
                && !xdg.trim().is_empty()
            {
                return Some(PathBuf::from(xdg).join("ff7-queens-blood-tui"));
            }
            if let Ok(home) = env::var("HOME")
                && !home.trim().is_empty()
            {
                return Some(
                    PathBuf::from(home)
                        .join(".config")
                        .join("ff7-queens-blood-tui"),
                );
            }
            None
        }
    }

    /// Create an isolated in-memory store that never touches disk (used by unit tests).
    #[cfg(test)]
    pub fn in_memory() -> Self {
        Self {
            file_path: None,
            data: SaveData::default(),
            last_error: None,
        }
    }

    /// Load persisted state from `<data_dir>/save.v1.json` (or default OS directory).
    /// Missing or corrupt save files gracefully recover to an empty default state.
    pub fn load(data_dir_override: Option<PathBuf>) -> Self {
        let dir = data_dir_override.or_else(Self::default_data_dir);
        let file_path = dir.map(|d| d.join(SAVE_FILE_NAME));
        let mut store = Self {
            file_path,
            data: SaveData::default(),
            last_error: None,
        };

        let Some(ref path) = store.file_path else {
            return store;
        };
        if !path.exists() {
            return store;
        }
        match fs::read_to_string(path) {
            Ok(raw) => match serde_json::from_str::<SaveData>(&raw) {
                Ok(mut parsed) => {
                    parsed.schema_version = SAVE_SCHEMA_VERSION;
                    parsed.controls.ensure_complete();
                    parsed.normalize_decks();
                    parsed.normalize_career();
                    if parsed.recent_replays.len() > MAX_SAVED_REPLAYS {
                        parsed.recent_replays.truncate(MAX_SAVED_REPLAYS);
                    }
                    store.data = parsed;
                }
                Err(err) => {
                    store.last_error = Some(format!("save parse fallback: {err}"));
                }
            },
            Err(err) => {
                store.last_error = Some(format!("save read fallback: {err}"));
            }
        }
        store
    }

    #[cfg(test)]
    pub fn file_path(&self) -> Option<&Path> {
        self.file_path.as_deref()
    }

    pub fn save(&mut self) -> Result<(), String> {
        let Some(ref path) = self.file_path else {
            return Ok(());
        };
        if let Some(parent) = path.parent()
            && let Err(err) = fs::create_dir_all(parent)
        {
            let msg = format!("create save dir failed: {err}");
            self.last_error = Some(msg.clone());
            return Err(msg);
        }
        let payload = serde_json::to_string_pretty(&self.data).map_err(|e| {
            let msg = format!("serialize save failed: {e}");
            self.last_error = Some(msg.clone());
            msg
        })?;

        let tmp = path.with_extension("json.tmp");
        if let Err(err) = fs::write(&tmp, &payload) {
            // Direct write fallback if temp file fails
            fs::write(path, &payload).map_err(|e2| {
                let msg = format!("write save failed ({err}; {e2})");
                self.last_error = Some(msg.clone());
                msg
            })?;
            self.last_error = None;
            return Ok(());
        }

        // On Windows `fs::rename` fails if destination exists; remove or fall back to direct write.
        if path.exists() {
            let _ = fs::remove_file(path);
        }
        if let Err(err) = fs::rename(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            fs::write(path, &payload).map_err(|e2| {
                let msg = format!("persist save failed ({err}; {e2})");
                self.last_error = Some(msg.clone());
                msg
            })?;
        }
        self.last_error = None;
        Ok(())
    }

    pub fn set_controls(&mut self, controls: ControlConfig) {
        self.data.controls = controls;
        let _ = self.save();
    }

    #[cfg(test)]
    pub fn set_custom_deck(&mut self, deck: Vec<CardId>) {
        self.set_custom_deck_slot(0, deck);
    }

    pub fn set_custom_deck_slot(&mut self, slot: usize, cards: Vec<CardId>) {
        self.data.normalize_decks();
        if let Some(entry) = self.data.custom_decks.get_mut(slot) {
            entry.cards = cards;
            if slot == 0 {
                self.data.custom_deck = entry.cards.clone();
            }
            let _ = self.save();
        }
    }

    pub fn rename_custom_deck_slot(&mut self, slot: usize, new_name: String) {
        self.data.normalize_decks();
        if let Some(entry) = self.data.custom_decks.get_mut(slot) {
            let trimmed: String = new_name.trim().chars().take(MAX_DECK_NAME_CHARS).collect();
            entry.name = if trimmed.is_empty() {
                format!("自建牌组 {}", slot + 1)
            } else {
                trimmed
            };
            let _ = self.save();
        }
    }

    pub fn set_active_deck(&mut self, active: ActiveDeckRef) {
        self.data.active_deck = active;
        let _ = self.save();
    }

    pub fn set_career_mode(&mut self, enabled: bool) {
        self.data.career_mode = enabled;
        let _ = self.save();
    }

    pub fn save_career_progress(&mut self, progress: CareerProgress) {
        self.data.career_progress = progress;
        self.data.normalize_career();
        let _ = self.save();
    }

    pub fn set_active_tournament(&mut self, saved: Option<SavedTournament>) {
        self.data.active_tournament = saved;
        let _ = self.save();
    }

    pub fn set_active_survival(&mut self, saved: Option<SavedSurvival>) {
        self.data.active_survival = saved;
        let _ = self.save();
    }

    pub fn set_locale(&mut self, locale: Locale) {
        self.data.locale = locale;
        let _ = self.save();
    }

    pub fn set_graphics(&mut self, graphics: GraphicsMode) {
        self.data.graphics = graphics;
        let _ = self.save();
    }

    pub fn set_backdrop(&mut self, backdrop: BackdropMode) {
        self.data.backdrop = backdrop;
        let _ = self.save();
    }

    pub fn set_theme(&mut self, theme: ThemeId) {
        self.data.theme = theme;
        let _ = self.save();
    }

    pub fn set_map_projection(&mut self, projection: MapProjection) {
        self.data.map_projection = projection;
        let _ = self.save();
    }

    pub fn daily_record(&self, date_yyyymmdd: u32) -> Option<&DailyRecord> {
        self.data.daily_records.get(&date_yyyymmdd)
    }

    /// Record a completed offline Daily Challenge match and return `(record, is_new_best_score)`.
    pub fn record_daily_attempt(
        &mut self,
        date_yyyymmdd: u32,
        player_won: bool,
        player_score: i64,
        opponent_score: i64,
        medal: Option<DailyMedal>,
    ) -> (DailyRecord, bool) {
        let entry = self
            .data
            .daily_records
            .entry(date_yyyymmdd)
            .or_insert(DailyRecord {
                date_yyyymmdd,
                attempts: 0,
                wins: 0,
                best_player_score: 0,
                best_opponent_score: 0,
                best_medal: None,
                cleared: false,
            });
        entry.attempts = entry.attempts.saturating_add(1);
        let mut is_new_best = false;
        if player_won {
            entry.wins = entry.wins.saturating_add(1);
            entry.cleared = true;
            if entry.wins == 1 || player_score > entry.best_player_score {
                entry.best_player_score = player_score;
                entry.best_opponent_score = opponent_score;
                is_new_best = true;
            }
            if let Some(m) = medal
                && entry.best_medal.is_none_or(|prev| m > prev)
            {
                entry.best_medal = Some(m);
            }
        } else if !entry.cleared && (entry.attempts == 1 || player_score > entry.best_player_score)
        {
            entry.best_player_score = player_score;
            entry.best_opponent_score = opponent_score;
        }
        let snapshot = entry.clone();
        let _ = self.save();
        (snapshot, is_new_best)
    }

    pub fn set_active_draft(&mut self, session: Option<DraftSession>) {
        self.data.active_draft = session;
        let _ = self.save();
    }

    pub fn record_draft_run_started(&mut self) {
        self.data.draft_stats.runs_started = self.data.draft_stats.runs_started.saturating_add(1);
        let _ = self.save();
    }

    pub fn record_draft_run_finished(&mut self, cleared: bool, wins: usize, best_score: i64) {
        if cleared {
            self.data.draft_stats.runs_cleared =
                self.data.draft_stats.runs_cleared.saturating_add(1);
        }
        self.data.draft_stats.best_wins = self.data.draft_stats.best_wins.max(wins);
        self.data.draft_stats.best_score = self.data.draft_stats.best_score.max(best_score);
        let _ = self.save();
    }

    /// Save a `WorkshopDraft` into local slot `slot` (`0..WORKSHOP_DRAFT_SLOTS`).
    pub fn save_workshop_draft_slot(&mut self, slot: usize, draft: WorkshopDraft) {
        if slot >= WORKSHOP_DRAFT_SLOTS {
            return;
        }
        while self.data.workshop_drafts.len() <= slot {
            let idx = self.data.workshop_drafts.len();
            self.data
                .workshop_drafts
                .push(WorkshopDraft::new(format!("Draft {}", idx + 1)));
        }
        self.data.workshop_drafts[slot] = draft;
        let _ = self.save();
    }

    pub fn workshop_draft_slot(&self, slot: usize) -> Option<&WorkshopDraft> {
        self.data.workshop_drafts.get(slot)
    }

    /// Reset Career progression, legacy defeat/clear flags, and active Tournament/Survival
    /// resume checkpoints while strictly preserving the user's 8 custom deck slots,
    /// replay history, controls config, and display/language preferences.
    pub fn reset_career_progress(&mut self) {
        self.data.career_progress = CareerProgress::default();
        self.data.defeated_challengers.clear();
        self.data.cleared_puzzles.clear();
        self.data.active_tournament = None;
        self.data.active_survival = None;
        let _ = self.save();
    }

    pub fn mark_puzzle_cleared(&mut self, puzzle_id: &str) -> bool {
        let newly_cleared = self.data.cleared_puzzles.insert(puzzle_id.to_string());
        if newly_cleared {
            let _ = self.save();
        }
        newly_cleared
    }

    pub fn is_puzzle_cleared(&self, puzzle_id: &str) -> bool {
        self.data.cleared_puzzles.contains(puzzle_id)
    }

    pub fn is_tutorial_lesson_completed(&self, lesson_index: usize) -> bool {
        self.data
            .tutorial_completed_lessons
            .get(lesson_index)
            .copied()
            .unwrap_or(false)
    }

    pub fn tutorial_completed_count(&self) -> usize {
        self.data
            .tutorial_completed_lessons
            .iter()
            .filter(|&&done| done)
            .count()
    }

    pub fn is_tutorial_all_completed(&self) -> bool {
        self.data
            .tutorial_completed_lessons
            .iter()
            .all(|&done| done)
    }

    /// Record completion of a Kalm Town tutorial lesson (`0..5`) and persist to disk.
    /// Returns `true` on first-time completion of this lesson.
    pub fn mark_tutorial_lesson_completed(&mut self, lesson_index: usize) -> bool {
        let Some(slot) = self.data.tutorial_completed_lessons.get_mut(lesson_index) else {
            return false;
        };
        if *slot {
            return false;
        }
        *slot = true;
        let _ = self.save();
        true
    }

    pub fn mark_challenger_defeated(&mut self, npc_id: &str) -> bool {
        let newly_defeated = self.data.defeated_challengers.insert(npc_id.to_string());
        if newly_defeated {
            let _ = self.save();
        }
        newly_defeated
    }

    pub fn is_challenger_defeated(&self, npc_id: &str) -> bool {
        self.data.defeated_challengers.contains(npc_id)
    }

    /// Prepend a finished match replay, capping history to `MAX_SAVED_REPLAYS` (20) newest entries.
    pub fn record_replay(&mut self, mut entry: SavedReplay) {
        if entry.id == 0 {
            let now_ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(1);
            let max_existing = self
                .data
                .recent_replays
                .iter()
                .map(|r| r.id)
                .max()
                .unwrap_or(0);
            entry.id = now_ms.max(max_existing.saturating_add(1));
        }
        self.data.recent_replays.insert(0, entry);
        if self.data.recent_replays.len() > MAX_SAVED_REPLAYS {
            self.data.recent_replays.truncate(MAX_SAVED_REPLAYS);
        }
        let _ = self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qbt_core::{CardCatalog, RulesVersion};

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "qbt_storage_{label}_{}_{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn storage_roundtrip_custom_deck_progress_and_20_replay_cap() {
        let dir = unique_temp_dir("roundtrip");
        let _ = fs::remove_dir_all(&dir);

        let catalog = CardCatalog::embedded();
        let starter = catalog.presets()[0].cards.clone();
        let opp = catalog.presets()[1].cards.clone();

        let mut store = SaveStore::load(Some(dir.clone()));
        assert!(
            store
                .file_path()
                .is_some_and(|p| p.ends_with(SAVE_FILE_NAME))
        );
        store.set_custom_deck(starter.clone());
        assert!(store.mark_puzzle_cleared("ch6-1-1"));
        assert!(!store.mark_puzzle_cleared("ch6-1-1"));
        assert!(store.mark_challenger_defeated("shadowblood-queen"));

        for i in 1..=25u32 {
            let replay = Replay::v1([&starter, &opp], i, Player::P1, RulesVersion::TurnDrawV1);
            store.record_replay(SavedReplay {
                id: u64::from(i),
                title_zh: format!("对局 #{i}"),
                title_en: format!("Match #{i}"),
                p1_score: i64::from(i),
                p2_score: 5,
                winner: Some(Player::P1),
                opponent_npc_id: None,
                step_count: 4,
                replay,
            });
        }
        assert_eq!(store.data.recent_replays.len(), MAX_SAVED_REPLAYS);
        assert_eq!(store.data.recent_replays[0].id, 25);
        assert_eq!(store.data.recent_replays[MAX_SAVED_REPLAYS - 1].id, 6);

        // Reload from disk and verify exact persistence
        let reloaded = SaveStore::load(Some(dir.clone()));
        assert!(reloaded.last_error.is_none());
        assert_eq!(reloaded.data.schema_version, SAVE_SCHEMA_VERSION);
        assert_eq!(reloaded.data.custom_deck, starter);
        assert!(reloaded.is_puzzle_cleared("ch6-1-1"));
        assert!(reloaded.is_challenger_defeated("shadowblood-queen"));
        assert_eq!(reloaded.data.recent_replays.len(), MAX_SAVED_REPLAYS);
        assert_eq!(reloaded.data.recent_replays[0].title_en, "Match #25");
        assert_eq!(
            reloaded.data.recent_replays[MAX_SAVED_REPLAYS - 1].title_en,
            "Match #6"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn storage_recovers_gracefully_from_corrupt_json() {
        let dir = unique_temp_dir("corrupt");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(SAVE_FILE_NAME), "{not valid json!!!").unwrap();

        let mut store = SaveStore::load(Some(dir.clone()));
        assert!(store.last_error.is_some());
        assert!(store.data.cleared_puzzles.is_empty());

        // Subsequent save heals the file
        store.mark_puzzle_cleared("ch6-1-2");
        assert!(store.last_error.is_none());
        let healed = SaveStore::load(Some(dir.clone()));
        assert!(healed.last_error.is_none());
        assert!(healed.is_puzzle_cleared("ch6-1-2"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn storage_migrates_legacy_v1_single_deck_into_8_named_slots_losslessly() {
        let dir = unique_temp_dir("legacy_migration");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let catalog = CardCatalog::embedded();
        let starter = catalog.presets()[0].cards.clone();
        let chain = catalog.presets()[1].cards.clone();

        // Write a Wave 6 legacy save.v1.json without `custom_decks` or `active_deck`
        let legacy_json = serde_json::json!({
            "schema_version": 1,
            "custom_deck": starter,
            "cleared_puzzles": ["cc-three-card-stud"],
            "defeated_challengers": ["kalm-ned", "shadowblood-queen"],
            "recent_replays": [],
            "controls": {
                "anim_speed": "fast",
                "swap_confirm_cancel": true
            }
        });
        fs::write(
            dir.join(SAVE_FILE_NAME),
            serde_json::to_string_pretty(&legacy_json).unwrap(),
        )
        .unwrap();

        let mut store = SaveStore::load(Some(dir.clone()));
        assert!(store.last_error.is_none());
        assert_eq!(store.data.custom_decks.len(), CUSTOM_DECK_SLOTS);
        assert_eq!(store.data.custom_decks[0].cards, starter);
        assert!(store.data.custom_decks[1].cards.is_empty());
        assert_eq!(store.data.active_deck, ActiveDeckRef::Preset(0));
        assert!(store.is_puzzle_cleared("cc-three-card-stud"));
        assert!(store.is_challenger_defeated("shadowblood-queen"));
        assert!(store.data.controls.swap_confirm_cancel);

        // Edit & rename slot 2 (index 1), set active_deck = Custom(1), persist and reload
        store.rename_custom_deck_slot(1, "连锁爆破二号机".into());
        store.set_custom_deck_slot(1, chain.clone());
        store.set_active_deck(ActiveDeckRef::Custom(1));

        let reloaded = SaveStore::load(Some(dir.clone()));
        assert!(reloaded.last_error.is_none());
        assert_eq!(reloaded.data.custom_decks.len(), CUSTOM_DECK_SLOTS);
        assert_eq!(reloaded.data.custom_decks[0].cards, starter);
        assert_eq!(reloaded.data.custom_decks[1].name, "连锁爆破二号机");
        assert_eq!(reloaded.data.custom_decks[1].cards, chain);
        assert_eq!(reloaded.data.active_deck, ActiveDeckRef::Custom(1));
        assert!(reloaded.is_puzzle_cleared("cc-three-card-stud"));
        assert!(reloaded.is_challenger_defeated("shadowblood-queen"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn storage_migrates_legacy_progress_into_career_and_persists_active_runs() {
        use qbt_core::{SurvivalSession, TournamentSession};

        let dir = unique_temp_dir("career_migration");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let catalog = CardCatalog::embedded();
        let starter = catalog.presets()[0].cards.clone();

        // Legacy save with defeated challengers & cleared puzzles but NO `career_progress`
        let legacy_json = serde_json::json!({
            "schema_version": 1,
            "custom_deck": starter,
            "cleared_puzzles": ["cc-three-card-stud", "cc-one-shot-wonder"],
            "defeated_challengers": ["nene", "zogan"],
            "recent_replays": []
        });
        fs::write(
            dir.join(SAVE_FILE_NAME),
            serde_json::to_string_pretty(&legacy_json).unwrap(),
        )
        .unwrap();

        let mut store = SaveStore::load(Some(dir.clone()));
        assert!(store.last_error.is_none());
        assert!(store.data.career_mode);
        assert!(store.data.career_progress.is_challenger_defeated("nene"));
        assert!(store.data.career_progress.is_challenger_defeated("zogan"));
        assert!(
            store
                .data
                .career_progress
                .carnival
                .get("cc-three-card-stud")
                .is_some_and(|r| r.cleared)
        );
        assert!(
            store
                .data
                .career_progress
                .carnival
                .get("cc-one-shot-wonder")
                .is_some_and(|r| r.cleared)
        );

        // Save active Tournament & Survival resume checkpoints and reload from disk
        let tour_session = TournamentSession::start(&starter, 777).unwrap();
        let surv_session = SurvivalSession::start("survival-boot-camp", &starter, 888).unwrap();
        store.set_active_tournament(Some(tour_session.to_saved()));
        store.set_active_survival(Some(surv_session.to_saved()));
        store.set_career_mode(false);

        let reloaded = SaveStore::load(Some(dir.clone()));
        assert!(reloaded.last_error.is_none());
        assert!(!reloaded.data.career_mode);
        assert!(reloaded.data.active_tournament.is_some());
        assert!(reloaded.data.active_survival.is_some());
        let restored_tour =
            TournamentSession::from_saved(reloaded.data.active_tournament.as_ref().unwrap())
                .unwrap();
        let restored_surv =
            SurvivalSession::from_saved(reloaded.data.active_survival.as_ref().unwrap()).unwrap();
        assert_eq!(restored_tour.current_round(), 1);
        assert_eq!(restored_surv.current_round(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn storage_persists_display_preferences_and_compat_with_legacy_save() {
        let dir = unique_temp_dir("display_prefs");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        // 1. Legacy save.v1.json lacking `locale`, `graphics`, `backdrop` loads with safe defaults
        let legacy_json = serde_json::json!({
            "schema_version": 1,
            "custom_deck": [],
            "cleared_puzzles": [],
            "defeated_challengers": [],
            "recent_replays": []
        });
        fs::write(
            dir.join(SAVE_FILE_NAME),
            serde_json::to_string_pretty(&legacy_json).unwrap(),
        )
        .unwrap();

        let mut store = SaveStore::load(Some(dir.clone()));
        assert!(store.last_error.is_none());
        assert_eq!(store.data.locale, Locale::ZhCn);
        assert_eq!(store.data.graphics, GraphicsMode::Halfblock);
        assert_eq!(store.data.backdrop, BackdropMode::SubtleFrame);

        // 2. Mutate & persist all three preferences, then reload from disk
        store.set_locale(Locale::En);
        store.set_graphics(GraphicsMode::TextOnly);
        store.set_backdrop(BackdropMode::TerminalNative);

        let reloaded = SaveStore::load(Some(dir.clone()));
        assert!(reloaded.last_error.is_none());
        assert_eq!(reloaded.data.locale, Locale::En);
        assert_eq!(reloaded.data.graphics, GraphicsMode::TextOnly);
        assert_eq!(reloaded.data.backdrop, BackdropMode::TerminalNative);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn storage_persists_theme_and_compat_with_legacy_save() {
        let dir = unique_temp_dir("theme_prefs");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        // 1. Legacy save without `theme` loads cleanly as QueensBlood (new signature default)
        let legacy_json = serde_json::json!({
            "schema_version": 1,
            "custom_deck": [],
            "cleared_puzzles": [],
            "defeated_challengers": [],
            "recent_replays": []
        });
        fs::write(
            dir.join(SAVE_FILE_NAME),
            serde_json::to_string_pretty(&legacy_json).unwrap(),
        )
        .unwrap();

        let mut store = SaveStore::load(Some(dir.clone()));
        assert!(store.last_error.is_none());
        assert_eq!(store.data.theme, ThemeId::QueensBlood);

        // 2. Roundtrip all 7 themes cleanly through save.v1.json
        assert_eq!(ThemeId::ALL.len(), 7);
        for theme in ThemeId::ALL {
            store.set_theme(theme);
            let reloaded = SaveStore::load(Some(dir.clone()));
            assert!(reloaded.last_error.is_none());
            assert_eq!(reloaded.data.theme, theme);
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn storage_persists_daily_and_draft_compat_with_legacy_save() {
        let dir = unique_temp_dir("daily_draft");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let legacy_json = serde_json::json!({
            "schema_version": 1,
            "custom_deck": [],
            "cleared_puzzles": [],
            "defeated_challengers": [],
            "recent_replays": []
        });
        fs::write(
            dir.join(SAVE_FILE_NAME),
            serde_json::to_string_pretty(&legacy_json).unwrap(),
        )
        .unwrap();

        let mut store = SaveStore::load(Some(dir.clone()));
        assert!(store.last_error.is_none());
        assert!(store.data.daily_records.is_empty());
        assert!(store.data.active_draft.is_none());
        assert_eq!(store.data.draft_stats, DraftStats::default());

        let (rec, new_best) =
            store.record_daily_attempt(20261212, true, 32, 14, Some(DailyMedal::Silver));
        assert!(new_best);
        assert!(rec.cleared);
        assert_eq!(rec.best_medal, Some(DailyMedal::Silver));

        let mut sess = DraftSession::start(20261212).unwrap();
        sess.pick(0).unwrap();
        store.record_draft_run_started();
        store.set_active_draft(Some(sess.clone()));
        store.record_draft_run_finished(true, 5, 42);

        let reloaded = SaveStore::load(Some(dir.clone()));
        assert!(reloaded.last_error.is_none());
        let daily = reloaded.daily_record(20261212).unwrap();
        assert_eq!(daily.best_player_score, 32);
        assert_eq!(daily.best_medal, Some(DailyMedal::Silver));
        assert_eq!(
            reloaded.data.active_draft.as_ref().unwrap().seed(),
            20261212
        );
        assert_eq!(
            reloaded
                .data
                .active_draft
                .as_ref()
                .unwrap()
                .drafted_deck()
                .len(),
            1
        );
        assert_eq!(reloaded.data.draft_stats.runs_started, 1);
        assert_eq!(reloaded.data.draft_stats.runs_cleared, 1);
        assert_eq!(reloaded.data.draft_stats.best_wins, 5);
        assert_eq!(reloaded.data.draft_stats.best_score, 42);

        // Puzzle Workshop draft slot persistence + legacy save backward compatibility
        let mut draft = WorkshopDraft::new("My Custom Stage");
        draft.set_pawn(0, 0, Player::P1, 2).unwrap();
        draft.set_tile_bonus(1, 2, 3).unwrap();
        draft.add_hand_card(Player::P1, 1).unwrap();
        store.save_workshop_draft_slot(0, draft.clone());

        let reloaded2 = SaveStore::load(Some(dir.clone()));
        assert!(reloaded2.last_error.is_none());
        assert_eq!(reloaded2.workshop_draft_slot(0), Some(&draft));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn storage_persists_tutorial_progress_and_compat_with_legacy_save() {
        let dir = unique_temp_dir("tutorial_progress");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        // 1. Legacy save.v1.json without `tutorial_completed_lessons` loads cleanly as all-false
        let legacy_json = serde_json::json!({
            "schema_version": 1,
            "custom_deck": [],
            "cleared_puzzles": [],
            "defeated_challengers": [],
            "recent_replays": []
        });
        fs::write(
            dir.join(SAVE_FILE_NAME),
            serde_json::to_string_pretty(&legacy_json).unwrap(),
        )
        .unwrap();

        let mut store = SaveStore::load(Some(dir.clone()));
        assert!(store.last_error.is_none());
        assert_eq!(store.tutorial_completed_count(), 0);
        assert!(!store.is_tutorial_all_completed());

        // 2. Mark individual lessons completed and verify idempotent first-clear flag + reload
        assert!(store.mark_tutorial_lesson_completed(0));
        assert!(!store.mark_tutorial_lesson_completed(0));
        assert!(store.mark_tutorial_lesson_completed(2));
        assert_eq!(store.tutorial_completed_count(), 2);
        assert!(store.is_tutorial_lesson_completed(0));
        assert!(!store.is_tutorial_lesson_completed(1));
        assert!(store.is_tutorial_lesson_completed(2));

        let mut reloaded = SaveStore::load(Some(dir.clone()));
        assert!(reloaded.last_error.is_none());
        assert_eq!(reloaded.tutorial_completed_count(), 2);
        assert!(reloaded.is_tutorial_lesson_completed(0));
        assert!(reloaded.is_tutorial_lesson_completed(2));
        assert!(!reloaded.is_tutorial_all_completed());

        // 3. Complete all remaining lessons and verify graduation persists
        for idx in 0..TUTORIAL_LESSON_COUNT {
            reloaded.mark_tutorial_lesson_completed(idx);
        }
        assert_eq!(reloaded.tutorial_completed_count(), TUTORIAL_LESSON_COUNT);
        assert!(reloaded.is_tutorial_all_completed());

        let reloaded2 = SaveStore::load(Some(dir.clone()));
        assert!(reloaded2.last_error.is_none());
        assert_eq!(reloaded2.tutorial_completed_count(), TUTORIAL_LESSON_COUNT);
        assert!(reloaded2.is_tutorial_all_completed());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn storage_persists_map_projection_and_compat_with_legacy_save() {
        let dir = unique_temp_dir("map_projection");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        // 1. Legacy save.v1.json without `map_projection` defaults cleanly to Mercator
        let legacy_json = serde_json::json!({
            "schema_version": 1,
            "custom_deck": [],
            "cleared_puzzles": [],
            "defeated_challengers": [],
            "recent_replays": []
        });
        fs::write(
            dir.join(SAVE_FILE_NAME),
            serde_json::to_string_pretty(&legacy_json).unwrap(),
        )
        .unwrap();

        let mut store = SaveStore::load(Some(dir.clone()));
        assert!(store.last_error.is_none());
        assert_eq!(store.data.map_projection, MapProjection::Mercator);

        // 2. Round-trip every projection variant to disk
        for proj in MapProjection::ALL {
            store.set_map_projection(proj);
            let reloaded = SaveStore::load(Some(dir.clone()));
            assert!(reloaded.last_error.is_none());
            assert_eq!(reloaded.data.map_projection, proj);
        }

        let _ = fs::remove_dir_all(&dir);
    }
}
