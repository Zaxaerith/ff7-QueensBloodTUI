// SPDX-License-Identifier: GPL-3.0-only
//! Bilingual challenger/boss/tournament opponent banter catalog (`banter.v1.json`).

use crate::i18n::Locale;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;
use thiserror::Error;

pub const BANTER_SCHEMA_VERSION: u32 = 1;
pub const FULL_BANTER_COUNT: usize = 38;

const EMBEDDED_BANTER_JSON: &str = include_str!("../../../assets/data/banter.v1.json");

static EMBEDDED_BANTER_CATALOG: OnceLock<BanterCatalog> = OnceLock::new();

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum BanterError {
    #[error("failed to parse banter JSON: {0}")]
    Json(String),
    #[error("unsupported banter schema_version {0} (expected {BANTER_SCHEMA_VERSION})")]
    UnsupportedSchemaVersion(u32),
    #[error("invalid banter catalog: {0}")]
    InvalidCatalog(String),
}

/// Three-beat opponent banter lines (pre-match intro, player victory, player defeat).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BanterLines {
    pub intro: String,
    pub player_win: String,
    pub player_loss: String,
}

/// Four-locale banter bundle (`zh-CN`, `zh-TW`, `en`, `ja`) for a single opponent NPC ID.
/// `zh-TW` and `ja` are optional (`#[serde(default)]`) for backward compatibility with older JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BanterEntry {
    #[serde(rename = "zh-CN")]
    pub zh_cn: BanterLines,
    #[serde(rename = "zh-TW", default, skip_serializing_if = "Option::is_none")]
    pub zh_tw: Option<BanterLines>,
    pub en: BanterLines,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ja: Option<BanterLines>,
}

impl BanterEntry {
    pub fn lines(&self, locale: Locale) -> &BanterLines {
        match locale {
            Locale::ZhCn => &self.zh_cn,
            Locale::ZhTw => self.zh_tw.as_ref().unwrap_or(&self.zh_cn),
            Locale::En => &self.en,
            Locale::Ja => self.ja.as_ref().unwrap_or(&self.en),
        }
    }
}

/// Runtime-immutable catalog of bilingual opponent banter lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BanterCatalog {
    schema_version: u32,
    source_project: String,
    source_version: String,
    entries: BTreeMap<String, BanterEntry>,
}

#[derive(Deserialize)]
struct RawBanterCatalog {
    schema_version: u32,
    #[serde(default)]
    source_project: Option<String>,
    #[serde(default)]
    source_version: Option<String>,
    #[serde(default)]
    entry_count: Option<usize>,
    entries: BTreeMap<String, BanterEntry>,
}

impl BanterCatalog {
    /// Compile-time embedded bilingual banter catalog (38 World Tour, Boss & Tournament opponents).
    pub fn embedded() -> &'static Self {
        EMBEDDED_BANTER_CATALOG.get_or_init(|| {
            let catalog = Self::from_json_str(EMBEDDED_BANTER_JSON)
                .expect("embedded assets/data/banter.v1.json must be valid");
            assert_eq!(
                catalog.len(),
                FULL_BANTER_COUNT,
                "embedded banter catalog must contain {FULL_BANTER_COUNT} entries"
            );
            catalog
        })
    }

    /// Parse and validate a `banter.v1.json` document.
    pub fn from_json_str(json: &str) -> Result<Self, BanterError> {
        let raw: RawBanterCatalog =
            serde_json::from_str(json).map_err(|e| BanterError::Json(e.to_string()))?;
        if raw.schema_version != BANTER_SCHEMA_VERSION {
            return Err(BanterError::UnsupportedSchemaVersion(raw.schema_version));
        }
        if let Some(expected) = raw.entry_count
            && expected != raw.entries.len()
        {
            return Err(BanterError::InvalidCatalog(format!(
                "entry_count mismatch: header declares {expected}, found {}",
                raw.entries.len()
            )));
        }
        for (npc_id, entry) in &raw.entries {
            if npc_id.trim().is_empty() {
                return Err(BanterError::InvalidCatalog(
                    "banter npc_id must not be empty".into(),
                ));
            }
            for (lang, lines) in [
                ("zh-CN", Some(&entry.zh_cn)),
                ("zh-TW", entry.zh_tw.as_ref()),
                ("en", Some(&entry.en)),
                ("ja", entry.ja.as_ref()),
            ] {
                if let Some(lines) = lines
                    && (lines.intro.trim().is_empty()
                        || lines.player_win.trim().is_empty()
                        || lines.player_loss.trim().is_empty())
                {
                    return Err(BanterError::InvalidCatalog(format!(
                        "banter entry '{npc_id}' ({lang}) has empty dialogue line"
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
            entries: raw.entries,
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

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> &BTreeMap<String, BanterEntry> {
        &self.entries
    }

    pub fn npc_ids(&self) -> Vec<&str> {
        self.entries.keys().map(String::as_str).collect()
    }

    pub fn get(&self, npc_id: &str) -> Option<&BanterEntry> {
        self.entries.get(npc_id)
    }

    pub fn lines(&self, npc_id: &str, locale: Locale) -> Option<&BanterLines> {
        self.entries.get(npc_id).map(|entry| entry.lines(locale))
    }

    pub fn intro(&self, npc_id: &str, locale: Locale) -> Option<&str> {
        self.lines(npc_id, locale).map(|l| l.intro.as_str())
    }

    pub fn player_win(&self, npc_id: &str, locale: Locale) -> Option<&str> {
        self.lines(npc_id, locale).map(|l| l.player_win.as_str())
    }

    pub fn player_loss(&self, npc_id: &str, locale: Locale) -> Option<&str> {
        self.lines(npc_id, locale).map(|l| l.player_loss.as_str())
    }
}
