// SPDX-License-Identifier: GPL-3.0-only
//! Embedded Gaia World Map catalog (`gaia_map.v1.json`, Contract 6 v2) with zero-allocation
//! biome + hillshade elevation sampling and 2D spatial neighbor navigation.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;
use thiserror::Error;

pub const GAIA_MAP_MIN_SCHEMA_VERSION: u32 = 1;
pub const GAIA_MAP_SCHEMA_VERSION: u32 = 2;
pub const GAIA_MAP_DEFAULT_WIDTH: usize = 480;
pub const GAIA_MAP_DEFAULT_HEIGHT: usize = 240;
pub const GAIA_MAP_NODE_COUNT: usize = 10;
pub const GAIA_MAP_DEFAULT_SHADE: u8 = 1;
pub const GAIA_MAP_MAX_SHADE: u8 = 3;

/// Minimum cosine of the angle between the candidate displacement vector and the
/// requested navigation direction (`cos(60°) = 0.5`, i.e. a ±60° directional cone).
const NAV_MIN_CONE_COS: f64 = 0.5;

/// Lateral penalty multiplier applied to the perpendicular offset component when
/// ranking candidate neighbors inside the forward directional cone.
const NAV_LATERAL_PENALTY: f64 = 1.8;

const EMBEDDED_GAIA_MAP_JSON: &str = include_str!("../../../assets/data/gaia_map.v1.json");

static EMBEDDED_GAIA_MAP_CATALOG: OnceLock<GaiaMapCatalog> = OnceLock::new();

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum WorldMapError {
    #[error("failed to parse gaia map JSON: {0}")]
    Json(String),
    #[error(
        "unsupported gaia map schema_version {0} (expected {GAIA_MAP_MIN_SCHEMA_VERSION}..={GAIA_MAP_SCHEMA_VERSION})"
    )]
    UnsupportedSchemaVersion(u32),
    #[error("invalid gaia map catalog: {0}")]
    InvalidMap(String),
}

/// Fourteen Contract 6 Gaia world map terrain biomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GaiaBiome {
    DeepSea,
    ShallowSea,
    Grass,
    Forest,
    Jungle,
    Swamp,
    Desert,
    Canyon,
    Mountain,
    Snow,
    Wasteland,
    Beach,
    River,
    Midgar,
}

impl GaiaBiome {
    /// Decode a single Contract 6 ASCII terrain code into a [`GaiaBiome`].
    pub const fn from_ascii_char(ch: u8) -> Option<Self> {
        match ch {
            b'~' => Some(Self::DeepSea),
            b'.' => Some(Self::ShallowSea),
            b'g' => Some(Self::Grass),
            b'f' => Some(Self::Forest),
            b'j' => Some(Self::Jungle),
            b's' => Some(Self::Swamp),
            b'd' => Some(Self::Desert),
            b'c' => Some(Self::Canyon),
            b'm' => Some(Self::Mountain),
            b'i' => Some(Self::Snow),
            b'w' => Some(Self::Wasteland),
            b'b' => Some(Self::Beach),
            b'r' => Some(Self::River),
            b'M' => Some(Self::Midgar),
            _ => None,
        }
    }

    /// Encode this biome back into its Contract 6 ASCII terrain code.
    pub const fn to_ascii_char(self) -> u8 {
        match self {
            Self::DeepSea => b'~',
            Self::ShallowSea => b'.',
            Self::Grass => b'g',
            Self::Forest => b'f',
            Self::Jungle => b'j',
            Self::Swamp => b's',
            Self::Desert => b'd',
            Self::Canyon => b'c',
            Self::Mountain => b'm',
            Self::Snow => b'i',
            Self::Wasteland => b'w',
            Self::Beach => b'b',
            Self::River => b'r',
            Self::Midgar => b'M',
        }
    }

    /// Canonical snake_case biome identifier matching `gaia_map.v1.json`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DeepSea => "deep_sea",
            Self::ShallowSea => "shallow_sea",
            Self::Grass => "grass",
            Self::Forest => "forest",
            Self::Jungle => "jungle",
            Self::Swamp => "swamp",
            Self::Desert => "desert",
            Self::Canyon => "canyon",
            Self::Mountain => "mountain",
            Self::Snow => "snow",
            Self::Wasteland => "wasteland",
            Self::Beach => "beach",
            Self::River => "river",
            Self::Midgar => "midgar",
        }
    }

    /// Returns `true` for water biomes (`DeepSea`, `ShallowSea`, and `River`).
    pub const fn is_water(self) -> bool {
        matches!(self, Self::DeepSea | Self::ShallowSea | Self::River)
    }

    /// Returns `true` specifically for open/coastal sea tiles (`DeepSea` or `ShallowSea`).
    pub const fn is_sea(self) -> bool {
        matches!(self, Self::DeepSea | Self::ShallowSea)
    }
}

/// Optional landmark activity directly launchable from a world map node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GaiaLandmarkMode {
    Tutorial,
    Tournament,
    Carnival,
    GoldSaucer,
}

impl GaiaLandmarkMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Tutorial => "tutorial",
            Self::Tournament => "tournament",
            Self::Carnival => "carnival",
            Self::GoldSaucer => "gold_saucer",
        }
    }
}

/// Visual/semantic classification of a connecting route between two world map nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GaiaRouteKind {
    Land,
    Sea,
    Boss,
}

impl GaiaRouteKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Land => "land",
            Self::Sea => "sea",
            Self::Boss => "boss",
        }
    }
}

/// World Tour region node anchored at exact geographic `(lon, lat)` coordinates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GaiaMapNode {
    pub region_id: String,
    pub order: u8,
    pub lon: f64,
    pub lat: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked_mode: Option<GaiaLandmarkMode>,
    pub label_offset: [i8; 2],
}

/// Geographic polyline route connecting two world map nodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GaiaMapRoute {
    pub id: String,
    pub from: String,
    pub to: String,
    pub kind: GaiaRouteKind,
    pub waypoints: Vec<[f64; 2]>,
}

/// Decode a compact non-digit ASCII RLE row (`<ch>[<N>]`, e.g. `"~420.15~45"`).
///
/// A lone non-digit ASCII character counts as `1`; any immediately following ASCII digits
/// specify the positive repeat count `N`. Rejects leading digits, non-ASCII bytes, zero
/// counts, integer overflow, and any decoded length not strictly equal to `expected_len`.
pub fn decode_rle_row(encoded: &str, expected_len: usize) -> Result<Vec<u8>, String> {
    let bytes = encoded.as_bytes();
    let mut out = Vec::with_capacity(expected_len);
    let mut i = 0;

    while i < bytes.len() {
        let ch = bytes[i];
        if !ch.is_ascii() {
            return Err(format!("non-ASCII byte 0x{ch:02x} at offset {i}"));
        }
        if ch.is_ascii_digit() {
            return Err(format!(
                "unexpected leading digit '{}' at offset {i} in biome RLE",
                ch as char
            ));
        }
        i += 1;

        let count = if i < bytes.len() && bytes[i].is_ascii_digit() {
            let mut acc: usize = 0;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                let digit = (bytes[i] - b'0') as usize;
                acc = acc
                    .checked_mul(10)
                    .and_then(|v| v.checked_add(digit))
                    .ok_or_else(|| format!("RLE run length overflow near offset {i}"))?;
                i += 1;
            }
            if acc == 0 {
                return Err(format!(
                    "zero RLE run length for '{}' near offset {i}",
                    ch as char
                ));
            }
            acc
        } else {
            1
        };

        let next_len = out
            .len()
            .checked_add(count)
            .ok_or_else(|| "RLE decoded row length overflow".to_string())?;
        if next_len > expected_len {
            return Err(format!(
                "RLE row exceeds expected length {expected_len} (got at least {next_len})"
            ));
        }
        out.resize(next_len, ch);
    }

    if out.len() != expected_len {
        return Err(format!(
            "RLE decoded row length mismatch: expected {expected_len}, found {}",
            out.len()
        ));
    }

    Ok(out)
}

/// Decode a space-separated hillshade RLE row (`<0..3>[<N>]`, e.g. `"1420 215 145"`).
///
/// Each whitespace-separated token starts with a shade digit in `'0'..='3'` followed by
/// an optional positive ASCII repeat count `N` (omitted when `1`). Returns flat `0u8..=3u8`
/// elevation relief levels of exact length `expected_len`.
pub fn decode_shade_rle_row(encoded: &str, expected_len: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(expected_len);

    for token in encoded.split_ascii_whitespace() {
        let bytes = token.as_bytes();
        let ch = bytes[0];
        if !(b'0'..=b'3').contains(&ch) {
            return Err(format!(
                "invalid shade digit '{}' in token '{token}' (expected '0'..='3')",
                ch as char
            ));
        }
        let shade = ch - b'0';

        let count = if bytes.len() == 1 {
            1
        } else {
            let mut acc: usize = 0;
            for &b in &bytes[1..] {
                if !b.is_ascii_digit() {
                    return Err(format!(
                        "invalid run count character '{}' in shade token '{token}'",
                        b as char
                    ));
                }
                let digit = (b - b'0') as usize;
                acc = acc
                    .checked_mul(10)
                    .and_then(|v| v.checked_add(digit))
                    .ok_or_else(|| format!("shade RLE run length overflow in token '{token}'"))?;
            }
            if acc == 0 {
                return Err(format!("zero run length in shade token '{token}'"));
            }
            acc
        };

        let next_len = out
            .len()
            .checked_add(count)
            .ok_or_else(|| "shade RLE decoded row length overflow".to_string())?;
        if next_len > expected_len {
            return Err(format!(
                "shade RLE row exceeds expected length {expected_len} (got at least {next_len})"
            ));
        }
        out.resize(next_len, shade);
    }

    if out.len() != expected_len {
        return Err(format!(
            "shade RLE decoded row length mismatch: expected {expected_len}, found {}",
            out.len()
        ));
    }

    Ok(out)
}

/// Runtime-immutable Gaia world map catalog with pre-decoded flat biome & hillshade grids.
#[derive(Debug, Clone, PartialEq)]
pub struct GaiaMapCatalog {
    schema_version: u32,
    projection_source: String,
    width: usize,
    height: usize,
    lon_min: f64,
    lon_max: f64,
    lat_min: f64,
    lat_max: f64,
    mercator_max_lat: f64,
    biomes: Vec<GaiaBiome>,
    shades: Vec<u8>,
    nodes: Vec<GaiaMapNode>,
    node_index_by_region: BTreeMap<String, usize>,
    routes: Vec<GaiaMapRoute>,
}

#[derive(Deserialize)]
struct RawGaiaMapDocument {
    schema_version: u32,
    #[serde(default)]
    projection_source: Option<String>,
    width: usize,
    height: usize,
    lon_min: f64,
    lon_max: f64,
    lat_min: f64,
    lat_max: f64,
    mercator_max_lat: f64,
    #[serde(default)]
    biomes: BTreeMap<String, String>,
    #[serde(default)]
    rows_rle: Option<Vec<String>>,
    #[serde(default)]
    rows: Option<Vec<String>>,
    #[serde(default)]
    shade_rows_rle: Option<Vec<String>>,
    nodes: Vec<GaiaMapNode>,
    routes: Vec<GaiaMapRoute>,
}

impl GaiaMapCatalog {
    /// Compile-time embedded Gaia world map (`assets/data/gaia_map.v1.json`).
    ///
    /// Decodes the RLE biome and hillshade rows once into compact flat `Vec<GaiaBiome>` and
    /// `Vec<u8>` buffers cached behind `OnceLock`, enabling zero-allocation runtime sampling.
    pub fn embedded() -> &'static Self {
        EMBEDDED_GAIA_MAP_CATALOG.get_or_init(|| {
            let catalog = Self::from_json_str(EMBEDDED_GAIA_MAP_JSON)
                .expect("embedded assets/data/gaia_map.v1.json must be valid");
            assert_eq!(
                catalog.width(),
                GAIA_MAP_DEFAULT_WIDTH,
                "embedded gaia map width must be {GAIA_MAP_DEFAULT_WIDTH}"
            );
            assert_eq!(
                catalog.height(),
                GAIA_MAP_DEFAULT_HEIGHT,
                "embedded gaia map height must be {GAIA_MAP_DEFAULT_HEIGHT}"
            );
            assert_eq!(
                catalog.nodes().len(),
                GAIA_MAP_NODE_COUNT,
                "embedded gaia map must contain {GAIA_MAP_NODE_COUNT} nodes"
            );
            catalog
        })
    }

    /// Parse and validate a Contract 6 (`v1` or `v2`) `gaia_map.v1.json` document into a
    /// pre-decoded flat-grid [`GaiaMapCatalog`].
    pub fn from_json_str(json: &str) -> Result<Self, WorldMapError> {
        let raw: RawGaiaMapDocument =
            serde_json::from_str(json).map_err(|e| WorldMapError::Json(e.to_string()))?;

        if !(GAIA_MAP_MIN_SCHEMA_VERSION..=GAIA_MAP_SCHEMA_VERSION).contains(&raw.schema_version) {
            return Err(WorldMapError::UnsupportedSchemaVersion(raw.schema_version));
        }

        if raw.width == 0 || raw.height == 0 {
            return Err(WorldMapError::InvalidMap(format!(
                "grid dimensions must be positive, got {}x{}",
                raw.width, raw.height
            )));
        }

        if !raw.lon_min.is_finite() || !raw.lon_max.is_finite() || raw.lon_min >= raw.lon_max {
            return Err(WorldMapError::InvalidMap(format!(
                "invalid longitude bounds: [{}, {}]",
                raw.lon_min, raw.lon_max
            )));
        }
        if !raw.lat_min.is_finite()
            || !raw.lat_max.is_finite()
            || raw.lat_min >= raw.lat_max
            || raw.lat_min < -90.0
            || raw.lat_max > 90.0
        {
            return Err(WorldMapError::InvalidMap(format!(
                "invalid latitude bounds: [{}, {}]",
                raw.lat_min, raw.lat_max
            )));
        }
        if !raw.mercator_max_lat.is_finite()
            || raw.mercator_max_lat <= 0.0
            || raw.mercator_max_lat >= 90.0
        {
            return Err(WorldMapError::InvalidMap(format!(
                "invalid mercator_max_lat: {}",
                raw.mercator_max_lat
            )));
        }

        for (code, name) in &raw.biomes {
            let bytes = code.as_bytes();
            if bytes.len() != 1 {
                return Err(WorldMapError::InvalidMap(format!(
                    "biome legend key '{code}' must be a single ASCII character"
                )));
            }
            let Some(biome) = GaiaBiome::from_ascii_char(bytes[0]) else {
                return Err(WorldMapError::InvalidMap(format!(
                    "unknown biome legend character '{code}'"
                )));
            };
            if biome.as_str() != name {
                return Err(WorldMapError::InvalidMap(format!(
                    "biome legend mismatch for '{code}': expected '{}', got '{name}'",
                    biome.as_str()
                )));
            }
        }

        let total_cells = raw
            .width
            .checked_mul(raw.height)
            .ok_or_else(|| WorldMapError::InvalidMap("grid dimensions overflow usize".into()))?;
        let mut biomes = Vec::with_capacity(total_cells);

        if let Some(ref rle_rows) = raw.rows_rle {
            if rle_rows.len() != raw.height {
                return Err(WorldMapError::InvalidMap(format!(
                    "rows_rle count mismatch: header declares {}, found {}",
                    raw.height,
                    rle_rows.len()
                )));
            }
            for (row_idx, encoded) in rle_rows.iter().enumerate() {
                let decoded = decode_rle_row(encoded, raw.width).map_err(|reason| {
                    WorldMapError::InvalidMap(format!("rows_rle[{row_idx}]: {reason}"))
                })?;
                for (col_idx, byte) in decoded.into_iter().enumerate() {
                    let biome = GaiaBiome::from_ascii_char(byte).ok_or_else(|| {
                        WorldMapError::InvalidMap(format!(
                            "unknown biome character '{}' (0x{byte:02x}) at row {row_idx}, col {col_idx}",
                            byte as char
                        ))
                    })?;
                    biomes.push(biome);
                }
            }
        } else if let Some(ref raw_rows) = raw.rows {
            if raw_rows.len() != raw.height {
                return Err(WorldMapError::InvalidMap(format!(
                    "row count mismatch: header declares {}, found {}",
                    raw.height,
                    raw_rows.len()
                )));
            }
            for (row_idx, row) in raw_rows.iter().enumerate() {
                let bytes = row.as_bytes();
                if bytes.len() != raw.width {
                    return Err(WorldMapError::InvalidMap(format!(
                        "row {row_idx} byte length mismatch: expected {}, found {}",
                        raw.width,
                        bytes.len()
                    )));
                }
                for (col_idx, &byte) in bytes.iter().enumerate() {
                    let biome = GaiaBiome::from_ascii_char(byte).ok_or_else(|| {
                        WorldMapError::InvalidMap(format!(
                            "unknown biome character '{}' (0x{byte:02x}) at row {row_idx}, col {col_idx}",
                            byte as char
                        ))
                    })?;
                    biomes.push(biome);
                }
            }
        } else {
            return Err(WorldMapError::InvalidMap(
                "world map JSON must provide either 'rows_rle' (v2) or 'rows' (v1)".into(),
            ));
        }

        let shades = if let Some(ref shade_rows) = raw.shade_rows_rle {
            if shade_rows.len() != raw.height {
                return Err(WorldMapError::InvalidMap(format!(
                    "shade_rows_rle count mismatch: header declares {}, found {}",
                    raw.height,
                    shade_rows.len()
                )));
            }
            let mut decoded_shades = Vec::with_capacity(total_cells);
            for (row_idx, encoded) in shade_rows.iter().enumerate() {
                let row_shades = decode_shade_rle_row(encoded, raw.width).map_err(|reason| {
                    WorldMapError::InvalidMap(format!("shade_rows_rle[{row_idx}]: {reason}"))
                })?;
                decoded_shades.extend_from_slice(&row_shades);
            }
            decoded_shades
        } else {
            vec![GAIA_MAP_DEFAULT_SHADE; total_cells]
        };

        if raw.nodes.is_empty() {
            return Err(WorldMapError::InvalidMap(
                "world map must contain at least one node".into(),
            ));
        }

        let mut node_index_by_region = BTreeMap::new();
        for (idx, node) in raw.nodes.iter().enumerate() {
            if node.region_id.trim().is_empty() {
                return Err(WorldMapError::InvalidMap(format!(
                    "node at index {idx} has empty region_id"
                )));
            }
            if !node.lon.is_finite() || !node.lat.is_finite() {
                return Err(WorldMapError::InvalidMap(format!(
                    "node '{}' has non-finite coordinates ({}, {})",
                    node.region_id, node.lon, node.lat
                )));
            }
            if node.lon < raw.lon_min
                || node.lon > raw.lon_max
                || node.lat < raw.lat_min
                || node.lat > raw.lat_max
            {
                return Err(WorldMapError::InvalidMap(format!(
                    "node '{}' coordinates ({}, {}) outside map bounds",
                    node.region_id, node.lon, node.lat
                )));
            }
            if node_index_by_region
                .insert(node.region_id.clone(), idx)
                .is_some()
            {
                return Err(WorldMapError::InvalidMap(format!(
                    "duplicate node region_id '{}'",
                    node.region_id
                )));
            }
        }

        let mut route_ids = BTreeSet::new();
        for (idx, route) in raw.routes.iter().enumerate() {
            if route.id.trim().is_empty() {
                return Err(WorldMapError::InvalidMap(format!(
                    "route at index {idx} has empty id"
                )));
            }
            if !route_ids.insert(route.id.clone()) {
                return Err(WorldMapError::InvalidMap(format!(
                    "duplicate route id '{}'",
                    route.id
                )));
            }
            if !node_index_by_region.contains_key(&route.from) {
                return Err(WorldMapError::InvalidMap(format!(
                    "route '{}' references unknown 'from' region '{}'",
                    route.id, route.from
                )));
            }
            if !node_index_by_region.contains_key(&route.to) {
                return Err(WorldMapError::InvalidMap(format!(
                    "route '{}' references unknown 'to' region '{}'",
                    route.id, route.to
                )));
            }
            if route.waypoints.len() < 2 {
                return Err(WorldMapError::InvalidMap(format!(
                    "route '{}' must have at least 2 waypoints, found {}",
                    route.id,
                    route.waypoints.len()
                )));
            }
            for (wp_idx, &[lon, lat]) in route.waypoints.iter().enumerate() {
                if !lon.is_finite() || !lat.is_finite() {
                    return Err(WorldMapError::InvalidMap(format!(
                        "route '{}' waypoint {wp_idx} has non-finite coordinates ({lon}, {lat})",
                        route.id
                    )));
                }
            }
        }

        Ok(Self {
            schema_version: raw.schema_version,
            projection_source: raw
                .projection_source
                .unwrap_or_else(|| "geographic-lonlat-wgs-style".into()),
            width: raw.width,
            height: raw.height,
            lon_min: raw.lon_min,
            lon_max: raw.lon_max,
            lat_min: raw.lat_min,
            lat_max: raw.lat_max,
            mercator_max_lat: raw.mercator_max_lat,
            biomes,
            shades,
            nodes: raw.nodes,
            node_index_by_region,
            routes: raw.routes,
        })
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub fn projection_source(&self) -> &str {
        &self.projection_source
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn lon_bounds(&self) -> (f64, f64) {
        (self.lon_min, self.lon_max)
    }

    pub fn lat_bounds(&self) -> (f64, f64) {
        (self.lat_min, self.lat_max)
    }

    pub fn mercator_max_lat(&self) -> f64 {
        self.mercator_max_lat
    }

    /// Pre-decoded row-major biome grid of length `width() * height()`.
    pub fn grid(&self) -> &[GaiaBiome] {
        &self.biomes
    }

    /// Pre-decoded row-major elevation hillshade grid of length `width() * height()`
    /// with values in `0..=3` (`0`=valley/deep, `1`=flat/neutral, `2`=ridge/sunlit, `3`=high peak).
    pub fn shades(&self) -> &[u8] {
        &self.shades
    }

    #[inline]
    fn grid_index(&self, col: usize, row: usize) -> usize {
        let c = col.min(self.width - 1);
        let r = row.min(self.height - 1);
        r * self.width + c
    }

    #[inline]
    fn lonlat_to_index(&self, lon: f64, lat: f64) -> Option<usize> {
        if !lon.is_finite() || !lat.is_finite() {
            return None;
        }
        let lon_span = self.lon_max - self.lon_min;
        let wrapped_lon = (lon - self.lon_min).rem_euclid(lon_span);
        let u = wrapped_lon / lon_span;
        let col = ((u * self.width as f64).floor() as usize).min(self.width - 1);

        let clamped_lat = lat.clamp(self.lat_min, self.lat_max);
        let lat_span = self.lat_max - self.lat_min;
        let v = (self.lat_max - clamped_lat) / lat_span;
        let row = ((v * self.height as f64).floor() as usize).min(self.height - 1);

        Some(row * self.width + col)
    }

    /// Direct grid lookup (`row 0 = lat_max` North, `col 0 = lon_min` West).
    /// Out-of-bounds indices are clamped to the nearest edge cell.
    pub fn biome_at_grid(&self, col: usize, row: usize) -> GaiaBiome {
        self.biomes[self.grid_index(col, row)]
    }

    /// Direct hillshade relief lookup (`0..=3`) at grid cell `(col, row)`.
    /// Out-of-bounds indices are clamped to the nearest edge cell.
    pub fn shade_at_grid(&self, col: usize, row: usize) -> u8 {
        self.shades[self.grid_index(col, row)]
    }

    /// Sample the biome at geographic `(lon, lat)` degrees with zero heap allocations.
    ///
    /// - Longitude wraps periodically across `[lon_min, lon_max)` (typically `[-180°, 180°)`).
    /// - Latitude clamps to `[lat_min, lat_max]` (typically `[-85°, 85°]`).
    /// - Non-finite inputs safely fall back to [`GaiaBiome::DeepSea`].
    pub fn sample_lonlat(&self, lon: f64, lat: f64) -> GaiaBiome {
        match self.lonlat_to_index(lon, lat) {
            Some(idx) => self.biomes[idx],
            None => GaiaBiome::DeepSea,
        }
    }

    /// Sample both biome and hillshade relief (`0..=3`) at geographic `(lon, lat)` degrees
    /// with zero heap allocations.
    ///
    /// Non-finite inputs safely fall back to `(GaiaBiome::DeepSea, 1)`.
    pub fn sample_lonlat_with_shade(&self, lon: f64, lat: f64) -> (GaiaBiome, u8) {
        match self.lonlat_to_index(lon, lat) {
            Some(idx) => (self.biomes[idx], self.shades[idx]),
            None => (GaiaBiome::DeepSea, GAIA_MAP_DEFAULT_SHADE),
        }
    }

    pub fn nodes(&self) -> &[GaiaMapNode] {
        &self.nodes
    }

    pub fn node_by_region(&self, region_id: &str) -> Option<&GaiaMapNode> {
        self.node_index_by_region
            .get(region_id)
            .map(|&idx| &self.nodes[idx])
    }

    pub fn node_index_by_region(&self, region_id: &str) -> Option<usize> {
        self.node_index_by_region.get(region_id).copied()
    }

    pub fn routes(&self) -> &[GaiaMapRoute] {
        &self.routes
    }

    /// Find the most intuitive spatial neighbor from `from_idx` along geographic direction `(dx, dy)`.
    ///
    /// Direction convention matches geographic `(dlon, dlat)`:
    /// - `dx > 0.0`: East (Right), `dx < 0.0`: West (Left)
    /// - `dy > 0.0`: North (Up), `dy < 0.0`: South (Down)
    ///
    /// Only candidates inside the forward directional cone (`dot > 0`, `cos(angle) >= 0.5`,
    /// i.e. ±60° around `(dx, dy)`) are considered, ranked by lateral-penalized elliptical
    /// distance `hypot(along, 1.8 * perp)`. Returns `None` if `from_idx` is invalid, `(dx, dy)`
    /// is degenerate/non-finite, or no node exists in that directional cone (allowing the UI to
    /// wrap or shift focus to the bottom button bar).
    pub fn nearest_neighbor_index(&self, from_idx: usize, dx: f64, dy: f64) -> Option<usize> {
        let origin = self.nodes.get(from_idx)?;
        let dir_len = dx.hypot(dy);
        if !dir_len.is_finite() || dir_len <= 1e-12 {
            return None;
        }
        let ux = dx / dir_len;
        let uy = dy / dir_len;

        let mut best: Option<(f64, usize)> = None;
        for (idx, candidate) in self.nodes.iter().enumerate() {
            if idx == from_idx {
                continue;
            }
            let vx = candidate.lon - origin.lon;
            let vy = candidate.lat - origin.lat;
            let dist = vx.hypot(vy);
            if dist <= 1e-9 {
                continue;
            }
            let along = vx * ux + vy * uy;
            if along <= 1e-6 || (along / dist) < NAV_MIN_CONE_COS {
                continue;
            }
            let perp = (vx * uy - vy * ux).abs();
            let score = along.hypot(NAV_LATERAL_PENALTY * perp);

            match best {
                Some((best_score, _)) if score >= best_score => {}
                _ => best = Some((score, idx)),
            }
        }

        best.map(|(_, idx)| idx)
    }

    /// Convenience wrapper around [`Self::nearest_neighbor_index`] returning `&GaiaMapNode`.
    pub fn nearest_neighbor(&self, from_idx: usize, dx: f64, dy: f64) -> Option<&GaiaMapNode> {
        self.nearest_neighbor_index(from_idx, dx, dy)
            .map(|idx| &self.nodes[idx])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::BOSS_PROGRESSION_REGION_ID;
    use crate::challengers::ChallengerCatalog;
    use std::collections::VecDeque;

    #[test]
    fn embedded_map_loads_and_has_expected_dimensions_biomes_and_shades() {
        let map = GaiaMapCatalog::embedded();
        assert_eq!(map.schema_version(), GAIA_MAP_SCHEMA_VERSION);
        assert_eq!(map.width(), 480);
        assert_eq!(map.height(), 240);
        assert_eq!(map.grid().len(), 480 * 240);
        assert_eq!(map.shades().len(), 480 * 240);
        assert_eq!(map.lon_bounds(), (-180.0, 180.0));
        assert_eq!(map.lat_bounds(), (-85.0, 85.0));
        assert!(map.mercator_max_lat() > 75.0 && map.mercator_max_lat() < 85.0);

        let mut present_biomes = BTreeSet::new();
        let mut present_shades = BTreeSet::new();
        for row in 0..map.height() {
            for col in 0..map.width() {
                let biome = map.biome_at_grid(col, row);
                assert_eq!(
                    GaiaBiome::from_ascii_char(biome.to_ascii_char()),
                    Some(biome)
                );
                present_biomes.insert(biome);

                let shade = map.shade_at_grid(col, row);
                assert!(shade <= GAIA_MAP_MAX_SHADE);
                present_shades.insert(shade);
            }
        }

        assert!(present_biomes.contains(&GaiaBiome::DeepSea));
        assert!(present_biomes.contains(&GaiaBiome::ShallowSea));
        assert!(present_biomes.contains(&GaiaBiome::Grass));
        assert!(present_biomes.contains(&GaiaBiome::Desert));
        assert!(present_biomes.contains(&GaiaBiome::Snow));
        assert!(present_biomes.contains(&GaiaBiome::Midgar));

        // Verify GaiaGIS elevation hillshade spans all 4 relief levels (0..=3).
        assert_eq!(present_shades, BTreeSet::from([0, 1, 2, 3]));

        assert!(GaiaBiome::DeepSea.is_water());
        assert!(GaiaBiome::ShallowSea.is_water());
        assert!(GaiaBiome::River.is_water());
        assert!(GaiaBiome::DeepSea.is_sea());
        assert!(GaiaBiome::ShallowSea.is_sea());
        assert!(!GaiaBiome::River.is_sea());
        assert!(!GaiaBiome::Grass.is_water());
        assert!(!GaiaBiome::Midgar.is_water());
        assert_eq!(GaiaBiome::from_ascii_char(b'?'), None);
    }

    #[test]
    fn embedded_nodes_align_one_to_one_with_challenger_regions_and_boss() {
        let map = GaiaMapCatalog::embedded();
        let challengers = ChallengerCatalog::embedded();

        assert_eq!(map.nodes().len(), 10);

        let mut expected_ids: Vec<&str> = challengers
            .regions()
            .iter()
            .map(|r| r.id.as_str())
            .collect();
        expected_ids.push(BOSS_PROGRESSION_REGION_ID);
        assert_eq!(expected_ids.len(), 10);

        let actual_ids: Vec<&str> = map.nodes().iter().map(|n| n.region_id.as_str()).collect();
        assert_eq!(actual_ids, expected_ids);

        let unique: BTreeSet<&str> = actual_ids.iter().copied().collect();
        assert_eq!(unique.len(), 10);

        for (idx, node) in map.nodes().iter().enumerate() {
            assert_eq!(node.order as usize, idx + 1);
            assert_eq!(map.node_index_by_region(&node.region_id), Some(idx));
            assert_eq!(map.node_by_region(&node.region_id), Some(node));
        }
    }

    #[test]
    fn embedded_landmarks_match_contract_six() {
        let map = GaiaMapCatalog::embedded();
        let expected_landmarks: BTreeMap<&str, GaiaLandmarkMode> = BTreeMap::from([
            ("kalm", GaiaLandmarkMode::Tutorial),
            ("shinra-8", GaiaLandmarkMode::Tournament),
            ("costa-del-sol", GaiaLandmarkMode::Carnival),
            ("corel", GaiaLandmarkMode::GoldSaucer),
        ]);

        for node in map.nodes() {
            assert_eq!(
                node.linked_mode,
                expected_landmarks.get(node.region_id.as_str()).copied(),
                "unexpected linked_mode for node '{}'",
                node.region_id
            );
        }
    }

    #[test]
    fn embedded_routes_reference_valid_nodes_and_waypoints() {
        let map = GaiaMapCatalog::embedded();
        assert!(!map.routes().is_empty());

        let mut kinds = BTreeSet::new();
        for route in map.routes() {
            assert!(
                map.node_by_region(&route.from).is_some(),
                "route '{}' has invalid 'from' '{}'",
                route.id,
                route.from
            );
            assert!(
                map.node_by_region(&route.to).is_some(),
                "route '{}' has invalid 'to' '{}'",
                route.id,
                route.to
            );
            assert!(
                route.waypoints.len() >= 2,
                "route '{}' must have at least 2 waypoints",
                route.id
            );
            for &[lon, lat] in &route.waypoints {
                assert!(lon.is_finite() && lat.is_finite());
            }
            kinds.insert(route.kind);
        }

        assert!(kinds.contains(&GaiaRouteKind::Land));
        assert!(kinds.contains(&GaiaRouteKind::Sea));
        assert!(kinds.contains(&GaiaRouteKind::Boss));
    }

    #[test]
    fn sample_lonlat_and_shade_wrap_longitude_clamp_latitude_and_hit_landmarks() {
        let map = GaiaMapCatalog::embedded();

        // Longitude periodic wrapping (+/- 360 deg) for both biome and shade.
        for &(lon, lat) in &[
            (66.2, 3.27),
            (-73.69, -55.80),
            (44.53, -8.55),
            (0.0, 0.0),
            (-179.5, 45.0),
        ] {
            let base = map.sample_lonlat_with_shade(lon, lat);
            assert_eq!(base.0, map.sample_lonlat(lon, lat));
            assert!(base.1 <= GAIA_MAP_MAX_SHADE);
            assert_eq!(map.sample_lonlat_with_shade(lon + 360.0, lat), base);
            assert_eq!(map.sample_lonlat_with_shade(lon - 360.0, lat), base);
            assert_eq!(map.sample_lonlat_with_shade(lon + 720.0, lat), base);
        }

        // Antimeridian continuity: +180 and -180 resolve to column 0.
        assert_eq!(
            map.sample_lonlat_with_shade(-180.0, 0.0),
            map.sample_lonlat_with_shade(180.0, 0.0)
        );
        assert_eq!(
            map.sample_lonlat_with_shade(-180.0, 85.0),
            (map.biome_at_grid(0, 0), map.shade_at_grid(0, 0))
        );

        // Latitude clamping beyond [-85, 85].
        assert_eq!(
            map.sample_lonlat_with_shade(20.0, 90.0),
            map.sample_lonlat_with_shade(20.0, 85.0)
        );
        assert_eq!(
            map.sample_lonlat_with_shade(20.0, -90.0),
            map.sample_lonlat_with_shade(20.0, -85.0)
        );
        assert_eq!(map.sample_lonlat(0.0, 90.0), GaiaBiome::DeepSea);
        assert_eq!(map.sample_lonlat(0.0, -90.0), GaiaBiome::DeepSea);

        // Midgar metropolitan marker sits near (44.53, -8.55).
        assert_eq!(map.sample_lonlat(44.53, -8.55), GaiaBiome::Midgar);

        // Non-finite coordinates safely fall back to (DeepSea, 1) without panicking.
        assert_eq!(
            map.sample_lonlat_with_shade(f64::NAN, 0.0),
            (GaiaBiome::DeepSea, GAIA_MAP_DEFAULT_SHADE)
        );
        assert_eq!(
            map.sample_lonlat_with_shade(0.0, f64::INFINITY),
            (GaiaBiome::DeepSea, GAIA_MAP_DEFAULT_SHADE)
        );
    }

    #[test]
    fn nearest_neighbor_navigation_is_intuitive_and_strongly_connected() {
        let map = GaiaMapCatalog::embedded();
        let idx = |id: &str| map.node_index_by_region(id).expect("known node");
        let step = |from: &str, dx: f64, dy: f64| -> Option<&str> {
            map.nearest_neighbor_index(idx(from), dx, dy)
                .map(|i| map.nodes()[i].region_id.as_str())
        };

        // Kalm (northeast corner): West moves toward Under Junon / Shinra-8,
        // South moves to Crow's Nest, North & East are empty map borders.
        let kalm_west = step("kalm", -1.0, 0.0);
        assert!(
            matches!(kalm_west, Some("under-junon" | "shinra-8")),
            "expected Kalm West -> under-junon or shinra-8, got {kalm_west:?}"
        );
        assert_eq!(step("kalm", 0.0, -1.0), Some("crows-nest"));
        assert_eq!(step("kalm", 0.0, 1.0), None);
        assert_eq!(step("kalm", 1.0, 0.0), None);

        // Costa del Sol -> West goes to Corel; East/South goes to Shinra-8.
        assert_eq!(step("costa-del-sol", -1.0, 0.0), Some("corel"));
        assert_eq!(step("costa-del-sol", 1.0, 0.0), Some("shinra-8"));
        assert_eq!(step("costa-del-sol", 0.0, -1.0), Some("shinra-8"));

        // Gongaga <-> Boss east/west symmetry, southern border yields None.
        assert_eq!(step("gongaga", 1.0, 0.0), Some("boss"));
        assert_eq!(step("boss", -1.0, 0.0), Some("gongaga"));
        assert_eq!(step("gongaga", 0.0, -1.0), None);
        assert_eq!(step("boss", 0.0, -1.0), None);

        // Cosmo Canyon & Nibel western border.
        assert_eq!(step("cosmo-canyon", -1.0, 0.0), None);
        assert_eq!(step("cosmo-canyon", 0.0, 1.0), Some("nibel"));
        assert_eq!(step("nibel", 0.0, -1.0), Some("cosmo-canyon"));
        assert_eq!(step("nibel", -1.0, 0.0), None);
        assert_eq!(step("nibel", 0.0, 1.0), None);

        // Degenerate / invalid queries safely return None.
        assert_eq!(map.nearest_neighbor_index(999, 1.0, 0.0), None);
        assert_eq!(map.nearest_neighbor_index(0, 0.0, 0.0), None);
        assert_eq!(map.nearest_neighbor_index(0, f64::NAN, 1.0), None);

        // Cardinal N/S/E/W navigation forms a strongly connected graph over all 10 nodes
        // so players can reach every region purely with D-pad / arrow keys.
        let dirs = [(0.0, 1.0), (0.0, -1.0), (1.0, 0.0), (-1.0, 0.0)];
        for start in 0..map.nodes().len() {
            let mut visited = BTreeSet::from([start]);
            let mut queue = VecDeque::from([start]);
            while let Some(curr) = queue.pop_front() {
                for &(dx, dy) in &dirs {
                    if let Some(next) = map.nearest_neighbor_index(curr, dx, dy)
                        && visited.insert(next)
                    {
                        queue.push_back(next);
                    }
                }
            }
            assert_eq!(
                visited.len(),
                map.nodes().len(),
                "node '{}' cannot reach all regions via cardinal navigation",
                map.nodes()[start].region_id
            );
        }
    }

    #[test]
    fn rle_decoders_handle_valid_and_edge_cases() {
        assert_eq!(decode_rle_row("", 0).unwrap(), Vec::<u8>::new());
        assert_eq!(decode_rle_row("~g.M", 4).unwrap(), b"~g.M");
        assert_eq!(decode_rle_row("~3.2gM2", 8).unwrap(), b"~~~..gMM");
        assert_eq!(decode_rle_row("~480", 480).unwrap(), vec![b'~'; 480]);

        assert!(decode_rle_row("3~", 3).is_err());
        assert!(decode_rle_row("~0", 0).is_err());
        assert!(decode_rle_row("~3", 4).is_err());
        assert!(decode_rle_row("~5", 4).is_err());
        assert!(decode_rle_row("~99999999999999999999999", 480).is_err());
        assert!(decode_rle_row("é2", 2).is_err());

        assert_eq!(decode_shade_rle_row("", 0).unwrap(), Vec::<u8>::new());
        assert_eq!(decode_shade_rle_row("1480", 480).unwrap(), vec![1u8; 480]);
        assert_eq!(
            decode_shade_rle_row("0 12 23 3", 7).unwrap(),
            vec![0, 1, 1, 2, 2, 2, 3]
        );

        assert!(decode_shade_rle_row("42", 2).is_err());
        assert!(decode_shade_rle_row("1a", 2).is_err());
        assert!(decode_shade_rle_row("10", 0).is_err());
        assert!(decode_shade_rle_row("13 22", 6).is_err());
        assert!(decode_shade_rle_row("13 22", 4).is_err());
    }

    #[test]
    fn parser_supports_v1_and_v2_and_rejects_malformed_documents() {
        // Legacy v1 document with plain `rows` and omitted `shade_rows_rle` (defaults to 1).
        let v1_valid = r#"{
            "schema_version": 1,
            "width": 2,
            "height": 2,
            "lon_min": -180.0,
            "lon_max": 180.0,
            "lat_min": -85.0,
            "lat_max": 85.0,
            "mercator_max_lat": 80.0,
            "rows": ["~g", ".M"],
            "nodes": [
                {"region_id": "a", "order": 1, "lon": -10.0, "lat": 10.0, "linked_mode": null, "label_offset": [1, 0]},
                {"region_id": "b", "order": 2, "lon": 10.0, "lat": -10.0, "linked_mode": "tutorial", "label_offset": [1, 0]}
            ],
            "routes": [
                {"id": "a-b", "from": "a", "to": "b", "kind": "land", "waypoints": [[-10.0, 10.0], [10.0, -10.0]]}
            ]
        }"#;
        let parsed_v1 = GaiaMapCatalog::from_json_str(v1_valid).expect("v1 map must remain valid");
        assert_eq!(parsed_v1.schema_version(), 1);
        assert_eq!(parsed_v1.biome_at_grid(1, 1), GaiaBiome::Midgar);
        assert_eq!(parsed_v1.shade_at_grid(0, 0), 1);
        assert_eq!(parsed_v1.shade_at_grid(1, 1), 1);
        assert_eq!(
            parsed_v1
                .nearest_neighbor(0, 1.0, -1.0)
                .map(|n| n.region_id.as_str()),
            Some("b")
        );

        // Contract 6 v2 document with `rows_rle` + `shade_rows_rle`.
        let v2_valid = r#"{
            "schema_version": 2,
            "width": 4,
            "height": 2,
            "lon_min": -180.0,
            "lon_max": 180.0,
            "lat_min": -85.0,
            "lat_max": 85.0,
            "mercator_max_lat": 80.0,
            "rows_rle": ["~2g2", ".mM2"],
            "shade_rows_rle": ["12 22", "0 3 22"],
            "nodes": [
                {"region_id": "a", "order": 1, "lon": -10.0, "lat": 10.0, "linked_mode": null, "label_offset": [1, 0]},
                {"region_id": "b", "order": 2, "lon": 10.0, "lat": -10.0, "linked_mode": "tutorial", "label_offset": [1, 0]}
            ],
            "routes": [
                {"id": "a-b", "from": "a", "to": "b", "kind": "land", "waypoints": [[-10.0, 10.0], [10.0, -10.0]]}
            ]
        }"#;
        let parsed_v2 = GaiaMapCatalog::from_json_str(v2_valid).expect("v2 RLE map must be valid");
        assert_eq!(parsed_v2.schema_version(), 2);
        assert_eq!(parsed_v2.biome_at_grid(0, 0), GaiaBiome::DeepSea);
        assert_eq!(parsed_v2.biome_at_grid(2, 0), GaiaBiome::Grass);
        assert_eq!(parsed_v2.biome_at_grid(1, 1), GaiaBiome::Mountain);
        assert_eq!(parsed_v2.biome_at_grid(3, 1), GaiaBiome::Midgar);
        assert_eq!(parsed_v2.shade_at_grid(0, 1), 0);
        assert_eq!(parsed_v2.shade_at_grid(1, 1), 3);
        assert_eq!(parsed_v2.shade_at_grid(3, 1), 2);

        let bad_schema = v2_valid.replace("\"schema_version\": 2", "\"schema_version\": 99");
        assert!(matches!(
            GaiaMapCatalog::from_json_str(&bad_schema),
            Err(WorldMapError::UnsupportedSchemaVersion(99))
        ));

        let bad_biome = v2_valid.replace(".mM2", ".?M2");
        assert!(matches!(
            GaiaMapCatalog::from_json_str(&bad_biome),
            Err(WorldMapError::InvalidMap(_))
        ));

        let bad_shade = v2_valid.replace("0 3 22", "0 4 22");
        assert!(matches!(
            GaiaMapCatalog::from_json_str(&bad_shade),
            Err(WorldMapError::InvalidMap(_))
        ));

        let missing_rows = v1_valid.replace("\"rows\": [\"~g\", \".M\"],", "");
        assert!(matches!(
            GaiaMapCatalog::from_json_str(&missing_rows),
            Err(WorldMapError::InvalidMap(_))
        ));

        let bad_route = v2_valid.replace("\"to\": \"b\"", "\"to\": \"missing\"");
        assert!(matches!(
            GaiaMapCatalog::from_json_str(&bad_route),
            Err(WorldMapError::InvalidMap(_))
        ));

        let short_route = v2_valid.replace("[[-10.0, 10.0], [10.0, -10.0]]", "[[-10.0, 10.0]]");
        assert!(matches!(
            GaiaMapCatalog::from_json_str(&short_route),
            Err(WorldMapError::InvalidMap(_))
        ));
    }
}
