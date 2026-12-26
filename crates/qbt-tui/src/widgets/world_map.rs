// SPDX-License-Identifier: GPL-3.0-only
//! Multi-projection 24-bit TrueColor `2×2` Quadrant (`U+2580..U+259F`) & `TextOnly` Gaia World Map
//! widget (`widgets/world_map.rs`, Contract 6 v2).
//!
//! Powered directly by `qbt_core::GaiaMapCatalog::embedded()` (480×240 RLE biomes + 4-level hillshade):
//! - 4 real GIS projections (`Mercator`, `Equirectangular`, `Robinson`, `OrthographicGlobe`)
//! - Physical terminal `cell_aspect` calibration (default `2.32`, auto-probed via `window_size()`)
//!   ensuring `OrthographicGlobe` renders as a 1:1 true circle on Windows Terminal
//! - `2×2` Quadrant 16-mask optimal 2-color cell quantizer (2× horizontal resolution vs Halfblock)
//! - 7 theme-specific 14-biome palettes with 4-level elevation hillshade & coastline accents
//! - Zoom (`1.0×..=4.0×`) + seamless pan / 360° globe rotation + `AnimSpeed`-gated route pulses
//! - 10 region nodes (`★` / `●` / `×` / crimson Boss) with anti-overlap labels & exact hitboxes.

use crate::input::AnimSpeed;
use crate::renderer::halfblock::GraphicsMode;
use crate::theme::{ThemeId, ThemePalette};
use crate::widgets::{tr4, truncate_ellipsis, truncate_width};
use qbt_core::{GaiaBiome, GaiaMapCatalog, GaiaRouteKind, Locale};
use ratatui::{
    Frame,
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    widgets::{Block, BorderType, Borders},
};
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};
use unicode_width::UnicodeWidthStr;

/// Calibrated default physical character aspect ratio (`cell_height_px / cell_width_px`)
/// for Windows Terminal Cascadia Mono / CJK fallback when ConPTY does not report pixel dimensions.
pub const DEFAULT_CELL_ASPECT: f64 = 2.32;
pub const MIN_CELL_ASPECT: f64 = 1.80;
pub const MAX_CELL_ASPECT: f64 = 2.70;
pub const MAP_ZOOM_MIN: f64 = 1.0;
pub const MAP_ZOOM_MAX: f64 = 4.0;

/// Probe live terminal pixel dimensions to compute exact `cell_height_px / cell_width_px`,
/// falling back gracefully to [`DEFAULT_CELL_ASPECT`] (`2.32`) when ConPTY reports zeros.
pub fn detect_terminal_cell_aspect() -> f64 {
    if let Ok(ws) = crossterm::terminal::window_size()
        && ws.width > 0
        && ws.height > 0
        && ws.columns > 0
        && ws.rows > 0
    {
        let cw = f64::from(ws.width) / f64::from(ws.columns);
        let ch = f64::from(ws.height) / f64::from(ws.rows);
        if cw > 0.0 && ch > 0.0 {
            return (ch / cw).clamp(MIN_CELL_ASPECT, MAX_CELL_ASPECT);
        }
    }
    DEFAULT_CELL_ASPECT
}

/// Wrap any longitude in degrees seamlessly into `[-180.0, 180.0)`.
#[inline]
pub fn wrap_lon(lon: f64) -> f64 {
    (lon + 180.0).rem_euclid(360.0) - 180.0
}

/// Four built-in real GIS projections for the Gaia World Map (persisted in `save.v1.json`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MapProjection {
    /// Classic FF7 world chart proportion (spherical Mercator clipped at `mercator_max_lat`).
    #[default]
    Mercator,
    /// Plate Carrée equirectangular lon/lat grid with subtle graticule lines.
    Equirectangular,
    /// Retro pseudocylindrical Robinson maritime atlas with antique oval rim.
    Robinson,
    /// True 3D spherical orthographic globe that smoothly rotates to center the focused region.
    OrthographicGlobe,
}

impl MapProjection {
    #[cfg_attr(not(test), allow(dead_code))]
    pub const ALL: [MapProjection; 4] = [
        MapProjection::Mercator,
        MapProjection::Equirectangular,
        MapProjection::Robinson,
        MapProjection::OrthographicGlobe,
    ];

    pub const fn next(self) -> Self {
        match self {
            MapProjection::Mercator => MapProjection::Equirectangular,
            MapProjection::Equirectangular => MapProjection::Robinson,
            MapProjection::Robinson => MapProjection::OrthographicGlobe,
            MapProjection::OrthographicGlobe => MapProjection::Mercator,
        }
    }

    #[allow(dead_code)]
    pub const fn prev(self) -> Self {
        match self {
            MapProjection::Mercator => MapProjection::OrthographicGlobe,
            MapProjection::Equirectangular => MapProjection::Mercator,
            MapProjection::Robinson => MapProjection::Equirectangular,
            MapProjection::OrthographicGlobe => MapProjection::Robinson,
        }
    }

    pub const fn label(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::ZhCn, MapProjection::Mercator) => "墨卡托海图",
            (Locale::ZhCn, MapProjection::Equirectangular) => "等距经纬平面",
            (Locale::ZhCn, MapProjection::Robinson) => "罗宾森古海图",
            (Locale::ZhCn, MapProjection::OrthographicGlobe) => "3D盖亚地球仪",
            (Locale::ZhTw, MapProjection::Mercator) => "墨卡托海圖",
            (Locale::ZhTw, MapProjection::Equirectangular) => "等距經緯平面",
            (Locale::ZhTw, MapProjection::Robinson) => "羅賓森古海圖",
            (Locale::ZhTw, MapProjection::OrthographicGlobe) => "3D蓋亞地球儀",
            (Locale::En, MapProjection::Mercator) => "Mercator Chart",
            (Locale::En, MapProjection::Equirectangular) => "Equirectangular",
            (Locale::En, MapProjection::Robinson) => "Robinson Atlas",
            (Locale::En, MapProjection::OrthographicGlobe) => "Gaia 3D Globe",
            (Locale::Ja, MapProjection::Mercator) => "メルカトル海図",
            (Locale::Ja, MapProjection::Equirectangular) => "正距円筒図法",
            (Locale::Ja, MapProjection::Robinson) => "ロビンソン海図",
            (Locale::Ja, MapProjection::OrthographicGlobe) => "3Dガイア地球儀",
        }
    }

    pub const fn short_label(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::ZhCn, MapProjection::Mercator) => "墨卡托",
            (Locale::ZhCn, MapProjection::Equirectangular) => "等距图",
            (Locale::ZhCn, MapProjection::Robinson) => "罗宾森",
            (Locale::ZhCn, MapProjection::OrthographicGlobe) => "地球仪",
            (Locale::ZhTw, MapProjection::Mercator) => "墨卡托",
            (Locale::ZhTw, MapProjection::Equirectangular) => "等距圖",
            (Locale::ZhTw, MapProjection::Robinson) => "羅賓森",
            (Locale::ZhTw, MapProjection::OrthographicGlobe) => "地球儀",
            (Locale::En, MapProjection::Mercator) => "Mercator",
            (Locale::En, MapProjection::Equirectangular) => "Equirect",
            (Locale::En, MapProjection::Robinson) => "Robinson",
            (Locale::En, MapProjection::OrthographicGlobe) => "3D Globe",
            (Locale::Ja, MapProjection::Mercator) => "メルカトル",
            (Locale::Ja, MapProjection::Equirectangular) => "正距円筒",
            (Locale::Ja, MapProjection::Robinson) => "ロビンソン",
            (Locale::Ja, MapProjection::OrthographicGlobe) => "地球儀",
        }
    }
}

/// Visual status of a World Map region node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldMapNodeState {
    Cleared,
    Available,
    Locked,
    Boss,
}

/// Per-node display state provided by `screens/tour.rs`.
#[derive(Debug, Clone)]
pub struct WorldMapNodeInfo {
    pub node_idx: usize,
    pub region_id: &'static str,
    pub short_label: String,
    pub state: WorldMapNodeState,
    pub unlocked: bool,
    pub has_landmark: bool,
}

/// Recorded screen-space geometry for one projected map node (mouse hover/click + 2D spatial nav).
#[derive(Debug, Clone)]
pub struct WorldMapNodeHit {
    pub node_idx: usize,
    #[allow(dead_code)]
    pub region_id: &'static str,
    /// Projected terminal cell coordinates `(col, row)` for optical 2D nearest-neighbor navigation.
    pub screen_pos: (f64, f64),
    /// Generous hitbox covering marker & label for mouse hover/click.
    pub hit_rect: Rect,
    /// Whether the node is visible on the front hemisphere & inside the current viewport.
    pub visible: bool,
}

/// Input parameters for rendering the Gaia World Map panel.
pub struct WorldMapRenderConfig<'a> {
    pub catalog: &'a GaiaMapCatalog,
    pub projection: MapProjection,
    pub theme_id: ThemeId,
    pub theme: ThemePalette,
    pub graphics: GraphicsMode,
    pub locale: Locale,
    pub anim_speed: AnimSpeed,
    pub ambient_elapsed_ms: u64,
    pub focused_node_idx: usize,
    pub map_focused: bool,
    pub cell_aspect: f64,
    pub zoom: f64,
    pub pan_lon: f64,
    pub pan_lat: f64,
    pub globe_center_lon: f64,
    pub globe_center_lat: f64,
    pub nodes: &'a [WorldMapNodeInfo],
}

/// Output metadata returned after rendering the Gaia World Map.
#[derive(Debug, Clone, Default)]
pub struct WorldMapRenderOutput {
    pub node_hits: Vec<WorldMapNodeHit>,
    pub map_inner: Rect,
    pub globe_radii: (f64, f64),
    pub non_empty_terrain_cells: usize,
}

/// All 16 Unicode Block Quadrant glyphs (`U+2580..U+259F`, width 1, Windows Terminal GPU vector).
/// Bit layout: bit0 = TL, bit1 = TR, bit2 = BL, bit3 = BR.
const QUAD_GLYPHS: [&str; 16] = [
    " ", "▘", "▝", "▀", "▖", "▌", "▞", "▛", "▗", "▚", "▐", "▜", "▄", "▙", "▟", "█",
];

/// Seven non-redundant 2-cluster partitions of a `2×2` subpixel cell (bit 0 always in `fg`).
const QUAD_PARTITIONS: [usize; 7] = [
    0b0001, // {TL} vs {TR,BL,BR}
    0b0011, // {TL,TR} vs {BL,BR}
    0b0101, // {TL,BL} vs {TR,BR}
    0b0111, // {TL,TR,BL} vs {BR}
    0b1001, // {TL,BR} vs {TR,BL}
    0b1011, // {TL,TR,BR} vs {BL}
    0b1101, // {TL,BL,BR} vs {TR}
];

/// Four-level GaiaGIS elevation hillshade brightness multipliers (`0`=valley .. `3`=sunlit peak).
const LAND_HILLSHADE_MUL: [f64; 4] = [0.84, 1.00, 1.11, 1.22];
const SEA_HILLSHADE_MUL: [f64; 4] = [0.95, 1.00, 1.04, 1.08];

// Standard Arthur H. Robinson 19-row projection interpolation table (latitude 0..=90 deg, step 5 deg).
const ROBINSON_X: [f64; 19] = [
    1.0000, 0.9986, 0.9954, 0.9900, 0.9822, 0.9730, 0.9600, 0.9427, 0.9216, 0.8962, 0.8679, 0.8350,
    0.7986, 0.7597, 0.7186, 0.6732, 0.6213, 0.5722, 0.5322,
];
const ROBINSON_Y: [f64; 19] = [
    0.0000, 0.0620, 0.1240, 0.1860, 0.2480, 0.3100, 0.3720, 0.4340, 0.4958, 0.5571, 0.6176, 0.6769,
    0.7346, 0.7903, 0.8435, 0.8936, 0.9394, 0.9761, 1.0000,
];
const ROBINSON_X_SCALE: f64 = 0.8487;
const ROBINSON_Y_SCALE: f64 = 1.3523;
const ROBINSON_X_MAX: f64 = ROBINSON_X_SCALE * PI;

#[derive(Debug, Clone, Copy)]
struct SampledPixel {
    lon: f64,
    lat: f64,
    shade: f64,
    graticule: bool,
    equator: bool,
    rim: bool,
}

/// Optimal 2-color quantization of four `2×2` subpixel RGB values `[TL, TR, BL, BR]` into
/// a single Windows Terminal Quadrant glyph (`U+2580..U+259F`) + `(fg, bg)` pair.
#[inline]
pub fn quantize_quad_cell(px: [(u8, u8, u8); 4]) -> (&'static str, Color, Color) {
    if px[0] == px[1] && px[0] == px[2] && px[0] == px[3] {
        let c = Color::Rgb(px[0].0, px[0].1, px[0].2);
        return (" ", c, c);
    }

    let mut best_err: u64 = u64::MAX;
    let mut best_mask: usize = 0b0011;
    let mut best_fg = px[0];
    let mut best_bg = px[3];

    for &mask in &QUAD_PARTITIONS {
        let (mut fr, mut fg, mut fb, mut fn_cnt) = (0u32, 0u32, 0u32, 0u32);
        let (mut br, mut bg, mut bb, mut bn_cnt) = (0u32, 0u32, 0u32, 0u32);
        for (i, &(r, g, b)) in px.iter().enumerate() {
            if (mask & (1 << i)) != 0 {
                fr += u32::from(r);
                fg += u32::from(g);
                fb += u32::from(b);
                fn_cnt += 1;
            } else {
                br += u32::from(r);
                bg += u32::from(g);
                bb += u32::from(b);
                bn_cnt += 1;
            }
        }
        let mfg = (
            (fr / fn_cnt) as u8,
            (fg / fn_cnt) as u8,
            (fb / fn_cnt) as u8,
        );
        let mbg = (
            (br / bn_cnt) as u8,
            (bg / bn_cnt) as u8,
            (bb / bn_cnt) as u8,
        );

        let mut err: u64 = 0;
        for (i, &(r, g, b)) in px.iter().enumerate() {
            let (mr, mg, mb) = if (mask & (1 << i)) != 0 { mfg } else { mbg };
            let dr = i64::from(r) - i64::from(mr);
            let dg = i64::from(g) - i64::from(mg);
            let db = i64::from(b) - i64::from(mb);
            err += (dr * dr + dg * dg + db * db) as u64;
        }
        if err < best_err {
            best_err = err;
            best_mask = mask;
            best_fg = mfg;
            best_bg = mbg;
            if err == 0 {
                break;
            }
        }
    }

    (
        QUAD_GLYPHS[best_mask],
        Color::Rgb(best_fg.0, best_fg.1, best_fg.2),
        Color::Rgb(best_bg.0, best_bg.1, best_bg.2),
    )
}

/// Projection viewport mapping between `2×2` Quadrant subpixel coordinates `(px, py)` and
/// geographic `(lon, lat)` degrees, calibrated for physical terminal `cell_aspect`.
#[derive(Debug, Clone, Copy)]
pub struct MapViewport {
    pub projection: MapProjection,
    sub_w: f64,
    sub_h: f64,
    draw_w: f64,
    draw_h: f64,
    lon_min: f64,
    lon_max: f64,
    lat_min: f64,
    lat_max: f64,
    mercator_max_lat: f64,
    mercator_y_max: f64,
    pan_lon: f64,
    pan_lat: f64,
    pan_mercator_y: f64,
    pan_robinson_y: f64,
    globe_lon0: f64,
    globe_lat0: f64,
    globe_cx: f64,
    globe_cy: f64,
    globe_rx: f64,
    globe_ry: f64,
}

impl MapViewport {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        sub_w: usize,
        sub_h: usize,
        projection: MapProjection,
        catalog: &GaiaMapCatalog,
        cell_aspect: f64,
        zoom: f64,
        pan_lon: f64,
        pan_lat: f64,
        globe_center_lon: f64,
        globe_center_lat: f64,
    ) -> Self {
        let pw = (sub_w.max(2)) as f64;
        let ph = (sub_h.max(2)) as f64;
        let aspect = cell_aspect.clamp(MIN_CELL_ASPECT, MAX_CELL_ASPECT);
        let z = zoom.clamp(MAP_ZOOM_MIN, MAP_ZOOM_MAX);
        let (lon_min, lon_max) = catalog.lon_bounds();
        let (lat_min, lat_max) = catalog.lat_bounds();
        let mercator_max_lat = catalog.mercator_max_lat();
        let max_lat_rad = mercator_max_lat.to_radians();
        let mercator_y_max = (FRAC_PI_4 + max_lat_rad * 0.5).tan().ln();

        // Each 2×2 Quadrant subpixel has physical aspect H/W == `cell_aspect`.
        // To render a map with true physical aspect `geo_aspect = W_phys / H_phys`,
        // its subpixel aspect must equal `geo_aspect * cell_aspect`.
        let (base_w, base_h) = match projection {
            MapProjection::Mercator => {
                let target_sub_aspect = (PI / mercator_y_max) * aspect;
                let fit_w = pw.min(ph * target_sub_aspect);
                let fit_h = (fit_w / target_sub_aspect).min(ph);
                (fit_w, fit_h)
            }
            MapProjection::Equirectangular => {
                let target_sub_aspect =
                    ((lon_max - lon_min) / (lat_max - lat_min).max(1.0)) * aspect;
                let fit_w = pw.min(ph * target_sub_aspect);
                let fit_h = (fit_w / target_sub_aspect).min(ph);
                (fit_w, fit_h)
            }
            MapProjection::Robinson => {
                let pad_x = (pw * 0.025).clamp(2.0, 6.0);
                let pad_y = (ph * 0.035).clamp(1.0, 3.0);
                let avail_w = (pw - pad_x * 2.0).max(4.0);
                let avail_h = (ph - pad_y * 2.0).max(4.0);
                let target_sub_aspect = (ROBINSON_X_MAX / ROBINSON_Y_SCALE) * aspect;
                let fit_w = avail_w.min(avail_h * target_sub_aspect);
                let fit_h = (fit_w / target_sub_aspect).min(avail_h);
                (fit_w, fit_h)
            }
            MapProjection::OrthographicGlobe => (pw, ph),
        };

        // True-circle Orthographic globe calibration: globe_rx = globe_ry * cell_aspect
        let base_ry = (ph * 0.465).min((pw * 0.465) / aspect).max(3.0);
        let base_rx = base_ry * aspect;

        let clamped_pan_lat = pan_lat.clamp(-75.0, 75.0);
        let pan_lat_merc = clamped_pan_lat
            .clamp(-mercator_max_lat * 0.9, mercator_max_lat * 0.9)
            .to_radians();
        let pan_mercator_y = (FRAC_PI_4 + pan_lat_merc * 0.5).tan().ln();
        let (_, pan_robinson_y) = robinson_forward(0.0, clamped_pan_lat);

        Self {
            projection,
            sub_w: pw,
            sub_h: ph,
            draw_w: (base_w * z).max(2.0),
            draw_h: (base_h * z).max(2.0),
            lon_min,
            lon_max,
            lat_min,
            lat_max,
            mercator_max_lat,
            mercator_y_max,
            pan_lon: wrap_lon(pan_lon),
            pan_lat: clamped_pan_lat,
            pan_mercator_y,
            pan_robinson_y,
            globe_lon0: wrap_lon(globe_center_lon).to_radians(),
            globe_lat0: globe_center_lat.clamp(-85.0, 85.0).to_radians(),
            globe_cx: pw * 0.5,
            globe_cy: ph * 0.5,
            globe_rx: base_rx * z,
            globe_ry: base_ry * z,
        }
    }

    /// Calibrated `(globe_rx, globe_ry)` in `2×2` subpixel space (`globe_rx / globe_ry == cell_aspect`).
    pub const fn globe_radii(&self) -> (f64, f64) {
        (self.globe_rx, self.globe_ry)
    }

    /// Forward-project `(lon_deg, lat_deg)` into `2×2` Quadrant subpixel space `(px, py, visible)`.
    pub fn project_lonlat(&self, lon_deg: f64, lat_deg: f64) -> (f64, f64, bool) {
        let cx = self.sub_w * 0.5;
        let cy = self.sub_h * 0.5;
        match self.projection {
            MapProjection::Mercator => {
                let dlon = wrap_lon(lon_deg - self.pan_lon);
                let px = cx + (dlon / 360.0) * self.draw_w;
                let clamped = lat_deg
                    .clamp(-self.mercator_max_lat, self.mercator_max_lat)
                    .to_radians();
                let my = (FRAC_PI_4 + clamped * 0.5).tan().ln();
                let py =
                    cy - ((my - self.pan_mercator_y) / (2.0 * self.mercator_y_max)) * self.draw_h;
                let vis = px >= 0.0 && px < self.sub_w && py >= 0.0 && py < self.sub_h;
                (px, py, vis)
            }
            MapProjection::Equirectangular => {
                let dlon = wrap_lon(lon_deg - self.pan_lon);
                let px = cx + (dlon / (self.lon_max - self.lon_min)) * self.draw_w;
                let clamped_lat = lat_deg.clamp(self.lat_min, self.lat_max);
                let py = cy
                    - ((clamped_lat - self.pan_lat) / (self.lat_max - self.lat_min)) * self.draw_h;
                let vis = px >= 0.0 && px < self.sub_w && py >= 0.0 && py < self.sub_h;
                (px, py, vis)
            }
            MapProjection::Robinson => {
                let dlon = wrap_lon(lon_deg - self.pan_lon);
                let (rx, ry) = robinson_forward(dlon, lat_deg);
                let px = cx + (rx / (2.0 * ROBINSON_X_MAX)) * self.draw_w;
                let py = cy - ((ry - self.pan_robinson_y) / (2.0 * ROBINSON_Y_SCALE)) * self.draw_h;
                let vis = px >= 0.0 && px < self.sub_w && py >= 0.0 && py < self.sub_h;
                (px, py, vis)
            }
            MapProjection::OrthographicGlobe => {
                let lon = lon_deg.to_radians();
                let lat = lat_deg.clamp(-89.9, 89.9).to_radians();
                let dlon = lon - self.globe_lon0;
                let cos_c = self.globe_lat0.sin() * lat.sin()
                    + self.globe_lat0.cos() * lat.cos() * dlon.cos();
                let nx = lat.cos() * dlon.sin();
                let ny = self.globe_lat0.cos() * lat.sin()
                    - self.globe_lat0.sin() * lat.cos() * dlon.cos();
                let px = self.globe_cx + nx * self.globe_rx;
                let py = self.globe_cy - ny * self.globe_ry;
                let vis =
                    cos_c >= -0.02 && px >= 0.0 && px < self.sub_w && py >= 0.0 && py < self.sub_h;
                (px, py, vis)
            }
        }
    }

    /// Inverse-project `2×2` subpixel `(px, py)` into geographic `(lon, lat)` + shading flags.
    fn unproject_pixel(&self, px: f64, py: f64) -> Option<SampledPixel> {
        let cx = self.sub_w * 0.5;
        let cy = self.sub_h * 0.5;
        match self.projection {
            MapProjection::Mercator => {
                let u_rel = (px - cx) / self.draw_w;
                if u_rel < -0.5 || u_rel > 0.5 {
                    return None;
                }
                let my =
                    self.pan_mercator_y + ((cy - py) / self.draw_h) * (2.0 * self.mercator_y_max);
                if my.abs() > self.mercator_y_max {
                    return None;
                }
                let lon = wrap_lon(self.pan_lon + u_rel * 360.0);
                let lat = (2.0 * my.exp().atan() - FRAC_PI_2).to_degrees();
                let equator = lat.abs() < 0.9;
                let graticule = is_graticule_hit(lon, lat, 45.0, 30.0, 0.9, 0.85);
                let rim = (0.5 - u_rel.abs()) * self.draw_w <= 1.1
                    || (self.mercator_y_max - my.abs()) / (2.0 * self.mercator_y_max) * self.draw_h
                        <= 1.1;
                Some(SampledPixel {
                    lon,
                    lat,
                    shade: 1.0,
                    graticule,
                    equator,
                    rim,
                })
            }
            MapProjection::Equirectangular => {
                let u_rel = (px - cx) / self.draw_w;
                if u_rel < -0.5 || u_rel > 0.5 {
                    return None;
                }
                let lat = self.pan_lat + ((cy - py) / self.draw_h) * (self.lat_max - self.lat_min);
                if lat < self.lat_min || lat > self.lat_max {
                    return None;
                }
                let lon = wrap_lon(self.pan_lon + u_rel * (self.lon_max - self.lon_min));
                let equator = lat.abs() < 0.9;
                let graticule = is_graticule_hit(lon, lat, 45.0, 30.0, 0.95, 0.9);
                let rim = (0.5 - u_rel.abs()) * self.draw_w <= 1.2
                    || (lat - self.lat_min) / (self.lat_max - self.lat_min) * self.draw_h <= 1.1
                    || (self.lat_max - lat) / (self.lat_max - self.lat_min) * self.draw_h <= 1.1;
                Some(SampledPixel {
                    lon,
                    lat,
                    shade: 1.0,
                    graticule,
                    equator,
                    rim,
                })
            }
            MapProjection::Robinson => {
                let rx = ((px - cx) / self.draw_w) * (2.0 * ROBINSON_X_MAX);
                let ry = self.pan_robinson_y + ((cy - py) / self.draw_h) * (2.0 * ROBINSON_Y_SCALE);
                let (lon_rel, lat, x_half) = robinson_inverse(rx, ry)?;
                let lon = wrap_lon(self.pan_lon + lon_rel);
                let px_dx = (2.0 * ROBINSON_X_MAX) / self.draw_w;
                let px_dy = (2.0 * ROBINSON_Y_SCALE) / self.draw_h;
                let rim = (x_half - rx.abs()) <= px_dx * 1.4
                    || (ROBINSON_Y_SCALE - ry.abs()) <= px_dy * 1.2;
                let equator = lat.abs() < 0.95;
                let graticule = is_graticule_hit(lon, lat, 45.0, 30.0, 1.0, 0.95);
                let edge_dist = (1.0 - (rx.abs() / x_half.max(1e-6)).powi(2)).clamp(0.0, 1.0);
                let shade = 0.89 + 0.13 * edge_dist.sqrt();
                Some(SampledPixel {
                    lon,
                    lat,
                    shade,
                    graticule,
                    equator,
                    rim,
                })
            }
            MapProjection::OrthographicGlobe => {
                let nx = (px - self.globe_cx) / self.globe_rx;
                let ny = (self.globe_cy - py) / self.globe_ry;
                let rho2 = nx * nx + ny * ny;
                if rho2 > 1.0 {
                    return None;
                }
                let rho = rho2.sqrt();
                let z = (1.0 - rho2).max(0.0).sqrt();
                let (lon_rad, lat_rad) = if rho < 1e-9 {
                    (self.globe_lon0, self.globe_lat0)
                } else {
                    let sin_c = rho;
                    let cos_c = z;
                    let sin_lat = (cos_c * self.globe_lat0.sin()
                        + (ny * sin_c * self.globe_lat0.cos()) / rho)
                        .clamp(-1.0, 1.0);
                    let lat_r = sin_lat.asin();
                    let lon_r = self.globe_lon0
                        + (nx * sin_c).atan2(
                            rho * self.globe_lat0.cos() * cos_c
                                - ny * self.globe_lat0.sin() * sin_c,
                        );
                    (lon_r, lat_r)
                };
                let lon_deg = wrap_lon(lon_rad.to_degrees());
                let lat_deg = lat_rad.to_degrees();

                // 3D directional illumination (soft sun from upper-left-front) + limb darkening
                const LX: f64 = -0.34;
                const LY: f64 = 0.38;
                const LZ: f64 = 0.86;
                let ndotl = (nx * LX + ny * LY + z * LZ).clamp(0.0, 1.0);
                let limb = 0.78 + 0.22 * z.sqrt();
                let shade = (0.56 + 0.56 * ndotl) * limb;
                let rim_band = (1.35 / self.globe_ry).clamp(0.018, 0.065);
                let rim = rho >= 1.0 - rim_band;
                let equator = lat_deg.abs() < 1.1;
                let graticule = is_graticule_hit(lon_deg, lat_deg, 45.0, 30.0, 1.15, 1.05);
                Some(SampledPixel {
                    lon: lon_deg,
                    lat: lat_deg,
                    shade,
                    graticule,
                    equator,
                    rim,
                })
            }
        }
    }

    /// True if `(px, py)` lies in the thin atmospheric halo just outside the Orthographic globe.
    fn is_globe_halo(&self, px: f64, py: f64) -> bool {
        if self.projection != MapProjection::OrthographicGlobe {
            return false;
        }
        let nx = (px - self.globe_cx) / self.globe_rx;
        let ny = (self.globe_cy - py) / self.globe_ry;
        let rho = nx.hypot(ny);
        let band = (1.4 / self.globe_ry).clamp(0.022, 0.075);
        rho > 1.0 && rho <= 1.0 + band
    }
}

fn robinson_forward(lon_deg: f64, lat_deg: f64) -> (f64, f64) {
    let abs_lat = lat_deg.abs().clamp(0.0, 90.0);
    let f = abs_lat / 5.0;
    let idx = (f.floor() as usize).min(17);
    let t = (f - idx as f64).clamp(0.0, 1.0);
    let x_coeff = ROBINSON_X[idx] + t * (ROBINSON_X[idx + 1] - ROBINSON_X[idx]);
    let y_coeff = ROBINSON_Y[idx] + t * (ROBINSON_Y[idx + 1] - ROBINSON_Y[idx]);
    let rx = ROBINSON_X_SCALE * x_coeff * lon_deg.clamp(-180.0, 180.0).to_radians();
    let ry = ROBINSON_Y_SCALE * y_coeff * if lat_deg < 0.0 { -1.0 } else { 1.0 };
    (rx, ry)
}

fn robinson_inverse(rx: f64, ry: f64) -> Option<(f64, f64, f64)> {
    let y_norm = ry.abs() / ROBINSON_Y_SCALE;
    if y_norm > 1.0 {
        return None;
    }
    let mut idx = 0usize;
    for i in 0..18 {
        if y_norm >= ROBINSON_Y[i] && y_norm <= ROBINSON_Y[i + 1] {
            idx = i;
            break;
        }
    }
    let span = (ROBINSON_Y[idx + 1] - ROBINSON_Y[idx]).max(1e-9);
    let t = ((y_norm - ROBINSON_Y[idx]) / span).clamp(0.0, 1.0);
    let abs_lat = (idx as f64 + t) * 5.0;
    let x_coeff = ROBINSON_X[idx] + t * (ROBINSON_X[idx + 1] - ROBINSON_X[idx]);
    let x_half = ROBINSON_X_SCALE * x_coeff * PI;
    if rx.abs() > x_half {
        return None;
    }
    let lon = (rx / x_half.max(1e-9)) * 180.0;
    let lat = if ry < 0.0 { -abs_lat } else { abs_lat };
    Some((lon, lat, x_half))
}

fn is_graticule_hit(
    lon: f64,
    lat: f64,
    lon_step: f64,
    lat_step: f64,
    lon_tol: f64,
    lat_tol: f64,
) -> bool {
    let lon_rem = (lon + 180.0).rem_euclid(lon_step);
    let lon_dist = lon_rem.min(lon_step - lon_rem);
    let lat_rem = (lat + 90.0).rem_euclid(lat_step);
    let lat_dist = lat_rem.min(lat_step - lat_rem);
    lon_dist < lon_tol || lat_dist < lat_tol
}

/// 7 theme-specific high-contrast RGB palettes for all 14 Contract 6 Gaia biomes.
pub const fn biome_rgb(theme: ThemeId, biome: GaiaBiome) -> (u8, u8, u8) {
    match theme {
        // Royal crimson-gold antique maritime atlas
        ThemeId::QueensBlood => match biome {
            GaiaBiome::DeepSea => (22, 24, 42),
            GaiaBiome::ShallowSea => (36, 48, 72),
            GaiaBiome::Grass => (96, 114, 72),
            GaiaBiome::Forest => (54, 78, 56),
            GaiaBiome::Jungle => (44, 92, 68),
            GaiaBiome::Swamp => (82, 74, 58),
            GaiaBiome::Desert => (196, 152, 86),
            GaiaBiome::Canyon => (162, 68, 56),
            GaiaBiome::Mountain => (124, 102, 92),
            GaiaBiome::Snow => (228, 218, 200),
            GaiaBiome::Wasteland => (98, 76, 72),
            GaiaBiome::Beach => (214, 182, 116),
            GaiaBiome::River => (72, 134, 156),
            GaiaBiome::Midgar => (108, 232, 172),
        },
        // Iconic FF7 cobalt ocean & lush emerald-ochre world map
        ThemeId::FF7Classic => match biome {
            GaiaBiome::DeepSea => (16, 46, 112),
            GaiaBiome::ShallowSea => (34, 98, 168),
            GaiaBiome::Grass => (72, 164, 82),
            GaiaBiome::Forest => (36, 112, 58),
            GaiaBiome::Jungle => (28, 132, 76),
            GaiaBiome::Swamp => (86, 108, 74),
            GaiaBiome::Desert => (218, 178, 96),
            GaiaBiome::Canyon => (196, 98, 58),
            GaiaBiome::Mountain => (134, 126, 122),
            GaiaBiome::Snow => (232, 242, 252),
            GaiaBiome::Wasteland => (114, 98, 84),
            GaiaBiome::Beach => (236, 214, 146),
            GaiaBiome::River => (68, 182, 236),
            GaiaBiome::Midgar => (92, 248, 198),
        },
        // Shinra Mako phosphor green tactical radar
        ThemeId::Mako => match biome {
            GaiaBiome::DeepSea => (6, 24, 20),
            GaiaBiome::ShallowSea => (14, 48, 40),
            GaiaBiome::Grass => (36, 122, 86),
            GaiaBiome::Forest => (22, 86, 62),
            GaiaBiome::Jungle => (28, 146, 98),
            GaiaBiome::Swamp => (42, 92, 74),
            GaiaBiome::Desert => (116, 172, 96),
            GaiaBiome::Canyon => (86, 138, 84),
            GaiaBiome::Mountain => (66, 132, 108),
            GaiaBiome::Snow => (176, 244, 216),
            GaiaBiome::Wasteland => (48, 86, 72),
            GaiaBiome::Beach => (108, 196, 148),
            GaiaBiome::River => (58, 198, 186),
            GaiaBiome::Midgar => (162, 255, 224),
        },
        // Gold Saucer neon purple & arcade gold night chart
        ThemeId::GoldSaucer => match biome {
            GaiaBiome::DeepSea => (24, 14, 48),
            GaiaBiome::ShallowSea => (48, 28, 88),
            GaiaBiome::Grass => (78, 146, 138),
            GaiaBiome::Forest => (52, 94, 124),
            GaiaBiome::Jungle => (44, 168, 156),
            GaiaBiome::Swamp => (96, 64, 126),
            GaiaBiome::Desert => (238, 182, 78),
            GaiaBiome::Canyon => (216, 82, 142),
            GaiaBiome::Mountain => (142, 106, 186),
            GaiaBiome::Snow => (238, 226, 255),
            GaiaBiome::Wasteland => (112, 74, 134),
            GaiaBiome::Beach => (252, 214, 114),
            GaiaBiome::River => (92, 214, 252),
            GaiaBiome::Midgar => (255, 224, 92),
        },
        // 1980s warm amber monochrome CRT radar
        ThemeId::AmberCrt => match biome {
            GaiaBiome::DeepSea => (24, 14, 4),
            GaiaBiome::ShallowSea => (48, 28, 8),
            GaiaBiome::Grass => (128, 82, 20),
            GaiaBiome::Forest => (92, 56, 14),
            GaiaBiome::Jungle => (110, 68, 16),
            GaiaBiome::Swamp => (78, 48, 14),
            GaiaBiome::Desert => (208, 142, 38),
            GaiaBiome::Canyon => (176, 104, 28),
            GaiaBiome::Mountain => (154, 104, 34),
            GaiaBiome::Snow => (248, 212, 116),
            GaiaBiome::Wasteland => (106, 68, 22),
            GaiaBiome::Beach => (224, 166, 56),
            GaiaBiome::River => (174, 128, 44),
            GaiaBiome::Midgar => (255, 234, 142),
        },
        // Crisp modern cartographic palette for Wireframe (transparent terminal bg)
        ThemeId::Wireframe => match biome {
            GaiaBiome::DeepSea => (20, 42, 74),
            GaiaBiome::ShallowSea => (38, 82, 126),
            GaiaBiome::Grass => (76, 152, 86),
            GaiaBiome::Forest => (42, 108, 64),
            GaiaBiome::Jungle => (34, 136, 88),
            GaiaBiome::Swamp => (84, 102, 78),
            GaiaBiome::Desert => (212, 174, 98),
            GaiaBiome::Canyon => (188, 96, 62),
            GaiaBiome::Mountain => (138, 134, 130),
            GaiaBiome::Snow => (230, 238, 246),
            GaiaBiome::Wasteland => (116, 104, 92),
            GaiaBiome::Beach => (228, 206, 142),
            GaiaBiome::River => (76, 172, 216),
            GaiaBiome::Midgar => (104, 240, 186),
        },
        // High-contrast monochrome topographic elevation contours
        ThemeId::Mono => match biome {
            GaiaBiome::DeepSea => (16, 16, 16),
            GaiaBiome::ShallowSea => (40, 40, 40),
            GaiaBiome::Grass => (116, 116, 116),
            GaiaBiome::Forest => (86, 86, 86),
            GaiaBiome::Jungle => (98, 98, 98),
            GaiaBiome::Swamp => (74, 74, 74),
            GaiaBiome::Desert => (168, 168, 168),
            GaiaBiome::Canyon => (144, 144, 144),
            GaiaBiome::Mountain => (192, 192, 192),
            GaiaBiome::Snow => (242, 242, 242),
            GaiaBiome::Wasteland => (104, 104, 104),
            GaiaBiome::Beach => (180, 180, 180),
            GaiaBiome::River => (62, 62, 62),
            GaiaBiome::Midgar => (255, 255, 255),
        },
    }
}

fn exterior_rgb(theme: ThemeId) -> (u8, u8, u8) {
    match theme {
        ThemeId::QueensBlood => (14, 9, 14),
        ThemeId::FF7Classic => (8, 16, 48),
        ThemeId::Mako => (4, 13, 10),
        ThemeId::GoldSaucer => (14, 7, 26),
        ThemeId::AmberCrt => (14, 9, 3),
        ThemeId::Wireframe => (14, 16, 22),
        ThemeId::Mono => (8, 8, 8),
    }
}

fn rim_rgb(theme: ThemeId) -> (u8, u8, u8) {
    match theme {
        ThemeId::QueensBlood => (196, 158, 84),
        ThemeId::FF7Classic => (148, 196, 242),
        ThemeId::Mako => (74, 214, 162),
        ThemeId::GoldSaucer => (226, 168, 255),
        ThemeId::AmberCrt => (224, 158, 52),
        ThemeId::Wireframe => (142, 162, 184),
        ThemeId::Mono => (196, 196, 196),
    }
}

fn equator_rgb(theme: ThemeId) -> (u8, u8, u8) {
    match theme {
        ThemeId::QueensBlood => (224, 182, 92),
        ThemeId::FF7Classic => (240, 210, 102),
        ThemeId::Mako => (116, 244, 188),
        ThemeId::GoldSaucer => (255, 206, 84),
        ThemeId::AmberCrt => (246, 192, 74),
        ThemeId::Wireframe => (216, 192, 108),
        ThemeId::Mono => (212, 212, 212),
    }
}

fn route_rgb(theme: ThemeId, kind: GaiaRouteKind, unlocked: bool) -> (u8, u8, u8) {
    if !unlocked {
        return match theme {
            ThemeId::Mono => (88, 88, 88),
            ThemeId::AmberCrt => (108, 72, 26),
            _ => (104, 96, 108),
        };
    }
    match (theme, kind) {
        (ThemeId::Mono, GaiaRouteKind::Boss) => (255, 255, 255),
        (ThemeId::Mono, _) => (220, 220, 220),
        (ThemeId::AmberCrt, GaiaRouteKind::Boss) => (255, 134, 48),
        (ThemeId::AmberCrt, _) => (255, 216, 98),
        (_, GaiaRouteKind::Land) => (248, 214, 112),
        (_, GaiaRouteKind::Sea) => (126, 232, 255),
        (_, GaiaRouteKind::Boss) => (244, 72, 94),
    }
}

#[inline]
fn scale_rgb(rgb: (u8, u8, u8), factor: f64) -> (u8, u8, u8) {
    (
        ((rgb.0 as f64) * factor).clamp(0.0, 255.0) as u8,
        ((rgb.1 as f64) * factor).clamp(0.0, 255.0) as u8,
        ((rgb.2 as f64) * factor).clamp(0.0, 255.0) as u8,
    )
}

#[inline]
fn blend_rgb(a: (u8, u8, u8), b: (u8, u8, u8), t: f64) -> (u8, u8, u8) {
    let inv = 1.0 - t;
    (
        (a.0 as f64 * inv + b.0 as f64 * t).clamp(0.0, 255.0) as u8,
        (a.1 as f64 * inv + b.1 as f64 * t).clamp(0.0, 255.0) as u8,
        (a.2 as f64 * inv + b.2 as f64 * t).clamp(0.0, 255.0) as u8,
    )
}

const fn textonly_biome_glyph(biome: GaiaBiome) -> &'static str {
    match biome {
        GaiaBiome::DeepSea => "~",
        GaiaBiome::ShallowSea => ".",
        GaiaBiome::Grass => "\"",
        GaiaBiome::Forest => "T",
        GaiaBiome::Jungle => "#",
        GaiaBiome::Swamp => "=",
        GaiaBiome::Desert => ":",
        GaiaBiome::Canyon => "/",
        GaiaBiome::Mountain => "^",
        GaiaBiome::Snow => "*",
        GaiaBiome::Wasteland => ";",
        GaiaBiome::Beach => ",",
        GaiaBiome::River => "~",
        GaiaBiome::Midgar => "M",
    }
}

/// Optical 2D spatial neighbor selection using projected screen cell coordinates.
/// Compensates for physical terminal cell aspect ratio so visual directions feel natural.
pub fn spatial_neighbor_on_screen(
    hits: &[WorldMapNodeHit],
    current_node_idx: usize,
    dx: f64,
    dy: f64,
    cell_aspect: f64,
) -> Option<usize> {
    let origin = hits
        .iter()
        .find(|h| h.node_idx == current_node_idx && h.visible)?;
    let dir_len = dx.hypot(dy);
    if !dir_len.is_finite() || dir_len <= 1e-9 {
        return None;
    }
    let ux = dx / dir_len;
    let uy = dy / dir_len;
    let aspect = cell_aspect.clamp(MIN_CELL_ASPECT, MAX_CELL_ASPECT);

    let mut best: Option<(f64, usize)> = None;
    for cand in hits {
        if !cand.visible || cand.node_idx == current_node_idx {
            continue;
        }
        let vx = cand.screen_pos.0 - origin.screen_pos.0;
        let vy = (cand.screen_pos.1 - origin.screen_pos.1) * aspect;
        let dist = vx.hypot(vy);
        if dist <= 1e-6 {
            continue;
        }
        let along = vx * ux + vy * uy;
        if along <= 1e-6 || (along / dist) < 0.45 {
            continue;
        }
        let perp = (vx * uy - vy * ux).abs();
        let score = along.hypot(1.75 * perp);
        match best {
            Some((best_score, _)) if score >= best_score => {}
            _ => best = Some((score, cand.node_idx)),
        }
    }
    best.map(|(_, idx)| idx)
}

/// Render the multi-projection Gaia World Map into `area`, returning node hitboxes and camera geometry.
pub fn render_world_map(
    frame: &mut Frame,
    area: Rect,
    cfg: &WorldMapRenderConfig<'_>,
) -> WorldMapRenderOutput {
    let mut out = WorldMapRenderOutput::default();
    if area.width < 8 || area.height < 6 {
        return out;
    }

    let th = cfg.theme;
    let zoom_tag = if (cfg.zoom - 1.0).abs() >= 0.05 {
        format!(" · {:.1}×", cfg.zoom)
    } else {
        String::new()
    };
    let title = format!(
        " {} · {}{} ",
        tr4(
            cfg.locale,
            "盖亚世界地图",
            "蓋亞世界地圖",
            "GAIA WORLD MAP",
            "ガイア世界地図",
        ),
        cfg.projection.label(cfg.locale),
        zoom_tag,
    );
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(if cfg.map_focused {
            BorderType::Double
        } else {
            BorderType::Rounded
        })
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(if cfg.map_focused {
            th.border_focus
        } else {
            th.border
        }))
        .title(truncate_ellipsis(
            &title,
            area.width.saturating_sub(2) as usize,
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    out.map_inner = inner;

    if inner.width < 6 || inner.height < 4 {
        return out;
    }

    let cw = inner.width as usize;
    let ch = inner.height as usize;
    let sub_w = cw * 2;
    let sub_h = ch * 2;
    let viewport = MapViewport::new(
        sub_w,
        sub_h,
        cfg.projection,
        cfg.catalog,
        cfg.cell_aspect,
        cfg.zoom,
        cfg.pan_lon,
        cfg.pan_lat,
        cfg.globe_center_lon,
        cfg.globe_center_lat,
    );
    out.globe_radii = viewport.globe_radii();

    let anim_ms = if cfg.anim_speed == AnimSpeed::Instant {
        0
    } else {
        cfg.ambient_elapsed_ms
    };
    let shimmer_tick = (anim_ms / 420) as usize;
    let route_phase = if cfg.anim_speed == AnimSpeed::Instant {
        None
    } else {
        Some(((anim_ms % 2600) as f64) / 2600.0)
    };
    let beacon_bright = cfg.anim_speed == AnimSpeed::Instant || (anim_ms / 480).is_multiple_of(2);

    let unlocked_by_region = |region_id: &str| -> bool {
        cfg.nodes
            .iter()
            .find(|n| n.region_id == region_id)
            .is_some_and(|n| n.unlocked)
    };

    if cfg.graphics == GraphicsMode::TextOnly {
        out.non_empty_terrain_cells = render_textonly_terrain(
            frame.buffer_mut(),
            inner,
            &viewport,
            cfg,
            &unlocked_by_region,
        );
    } else {
        out.non_empty_terrain_cells = render_quadrant_terrain(
            frame.buffer_mut(),
            inner,
            &viewport,
            cfg,
            shimmer_tick,
            route_phase,
            &unlocked_by_region,
        );
    }

    // Overlay 10 region nodes + smart anti-overlap labels + collect exact hitboxes
    out.node_hits =
        render_nodes_and_labels(frame.buffer_mut(), inner, &viewport, cfg, beacon_bright);

    // Subtle bottom-left interaction hint & bottom-right legend chip inside map canvas
    if inner.width >= 34 && inner.height >= 8 {
        render_map_overlay_chips(frame.buffer_mut(), inner, cfg);
    }

    out
}

fn render_quadrant_terrain<F>(
    buf: &mut Buffer,
    inner: Rect,
    viewport: &MapViewport,
    cfg: &WorldMapRenderConfig<'_>,
    shimmer_tick: usize,
    route_phase: Option<f64>,
    is_region_unlocked: &F,
) -> usize
where
    F: Fn(&str) -> bool,
{
    let cw = inner.width as usize;
    let ch = inner.height as usize;
    let sub_w = cw * 2;
    let sub_h = ch * 2;
    let ext_col = exterior_rgb(cfg.theme_id);
    let rim_col = rim_rgb(cfg.theme_id);
    let eq_col = equator_rgb(cfg.theme_id);
    let (lon_min, lon_max) = cfg.catalog.lon_bounds();
    let (lat_min, lat_max) = cfg.catalog.lat_bounds();
    let coast_dlon = (lon_max - lon_min) / (cfg.catalog.width().max(1) as f64);
    let coast_dlat = (lat_max - lat_min) / (cfg.catalog.height().max(1) as f64);

    let mut pixels = vec![ext_col; sub_w * sub_h];
    let mut terrain_subpixels = 0usize;

    for py in 0..sub_h {
        let fy = py as f64 + 0.5;
        for px in 0..sub_w {
            let fx = px as f64 + 0.5;
            let idx = py * sub_w + px;
            if let Some(sample) = viewport.unproject_pixel(fx, fy) {
                terrain_subpixels += 1;
                let (biome, shade_lvl) =
                    cfg.catalog.sample_lonlat_with_shade(sample.lon, sample.lat);
                let base_rgb = biome_rgb(cfg.theme_id, biome);
                let s_idx = (shade_lvl as usize).min(3);
                let relief_mul = if biome.is_sea() {
                    SEA_HILLSHADE_MUL[s_idx]
                } else {
                    LAND_HILLSHADE_MUL[s_idx]
                };
                let mut rgb = scale_rgb(base_rgb, relief_mul);

                // Crisp coastline accent on land bordering sea (1 grid step at 480x240)
                if !biome.is_sea() {
                    let near_sea = cfg
                        .catalog
                        .sample_lonlat(sample.lon + coast_dlon, sample.lat)
                        .is_sea()
                        || cfg
                            .catalog
                            .sample_lonlat(sample.lon - coast_dlon, sample.lat)
                            .is_sea()
                        || cfg
                            .catalog
                            .sample_lonlat(sample.lon, sample.lat + coast_dlat)
                            .is_sea()
                        || cfg
                            .catalog
                            .sample_lonlat(sample.lon, sample.lat - coast_dlat)
                            .is_sea();
                    if near_sea {
                        rgb = blend_rgb(rgb, rim_col, 0.22);
                    }
                } else if cfg.anim_speed != AnimSpeed::Instant {
                    let h = (px.wrapping_mul(37) ^ py.wrapping_mul(91)).wrapping_add(shimmer_tick);
                    if h.is_multiple_of(79) {
                        rgb = scale_rgb(rgb, 1.20);
                    }
                }

                // Subtle graticule / golden equator
                if sample.equator
                    && matches!(
                        cfg.projection,
                        MapProjection::Equirectangular
                            | MapProjection::Robinson
                            | MapProjection::OrthographicGlobe
                    )
                {
                    rgb = blend_rgb(rgb, eq_col, if biome.is_sea() { 0.24 } else { 0.10 });
                } else if sample.graticule && biome.is_sea() {
                    let weight = match cfg.projection {
                        MapProjection::Mercator => 0.08,
                        MapProjection::Equirectangular => 0.16,
                        MapProjection::Robinson => 0.13,
                        MapProjection::OrthographicGlobe => 0.15,
                    };
                    rgb = blend_rgb(rgb, rim_col, weight);
                }

                rgb = scale_rgb(rgb, sample.shade);

                if sample.rim
                    && matches!(
                        cfg.projection,
                        MapProjection::Robinson | MapProjection::OrthographicGlobe
                    )
                {
                    rgb = blend_rgb(rgb, rim_col, 0.72);
                }
                pixels[idx] = rgb;
            } else if viewport.is_globe_halo(fx, fy) {
                pixels[idx] = blend_rgb(ext_col, rim_col, 0.34);
            } else if cfg.projection == MapProjection::OrthographicGlobe {
                // Subtle starfield outside the 3D globe
                let star_hash = (px.wrapping_mul(73856093)) ^ (py.wrapping_mul(19349663));
                if star_hash.is_multiple_of(131) {
                    let twinkle = if cfg.anim_speed != AnimSpeed::Instant
                        && (star_hash + shimmer_tick).is_multiple_of(3)
                    {
                        0.55
                    } else {
                        0.32
                    };
                    pixels[idx] = blend_rgb(ext_col, rim_col, twinkle);
                }
            }
        }
    }

    // Rasterize Land / Sea / Boss routes at full 2×2 Quadrant subpixel resolution
    for route in cfg.catalog.routes() {
        let unlocked = is_region_unlocked(&route.from) && is_region_unlocked(&route.to);
        let base_col = route_rgb(cfg.theme_id, route.kind, unlocked);
        let pulse_col = (255, 252, 224);

        let mut samples: Vec<(usize, usize)> = Vec::new();
        for pair in route.waypoints.windows(2) {
            let [lon0, lat0] = pair[0];
            let [lon1, lat1] = pair[1];
            let steps = 28usize;
            for s in 0..=steps {
                let t = (s as f64) / (steps as f64);
                let lon = lon0 + (lon1 - lon0) * t;
                let lat = lat0 + (lat1 - lat0) * t;
                let (fpx, fpy, vis) = viewport.project_lonlat(lon, lat);
                if !vis {
                    continue;
                }
                let ix = fpx.round() as isize;
                let iy = fpy.round() as isize;
                if ix >= 0 && iy >= 0 && (ix as usize) < sub_w && (iy as usize) < sub_h {
                    let pt = (ix as usize, iy as usize);
                    if samples.last() != Some(&pt) {
                        samples.push(pt);
                    }
                }
            }
        }

        let total = samples.len();
        if total == 0 {
            continue;
        }
        let pulse_idx = route_phase.map(|p| ((p * total as f64) as usize) % total);
        for (i, &(sx, sy)) in samples.iter().enumerate() {
            let draw = if !unlocked {
                i % 3 == 0
            } else if route.kind == GaiaRouteKind::Sea {
                i % 2 == 0
            } else {
                true
            };
            if !draw {
                continue;
            }
            let p_idx = sy * sub_w + sx;
            let is_pulse = unlocked && pulse_idx.is_some_and(|pi| i == pi || (i + 1) % total == pi);
            if is_pulse {
                pixels[p_idx] = blend_rgb(pixels[p_idx], pulse_col, 0.90);
            } else {
                let alpha = if unlocked { 0.76 } else { 0.36 };
                pixels[p_idx] = blend_rgb(pixels[p_idx], base_col, alpha);
            }
        }
    }

    // Optimal 2×2 Quadrant quantization into terminal cells
    for cy in 0..ch {
        let top_row = cy * 2;
        let bot_row = top_row + 1;
        for cx in 0..cw {
            let left_col = cx * 2;
            let right_col = left_col + 1;
            let quad = [
                pixels[top_row * sub_w + left_col],
                pixels[top_row * sub_w + right_col],
                pixels[bot_row * sub_w + left_col],
                pixels[bot_row * sub_w + right_col],
            ];
            let (glyph, fg, bg) = quantize_quad_cell(quad);
            buf[(inner.x + cx as u16, inner.y + cy as u16)]
                .set_symbol(glyph)
                .set_style(Style::default().fg(fg).bg(bg));
        }
    }

    terrain_subpixels / 4
}

fn render_textonly_terrain<F>(
    buf: &mut Buffer,
    inner: Rect,
    viewport: &MapViewport,
    cfg: &WorldMapRenderConfig<'_>,
    is_region_unlocked: &F,
) -> usize
where
    F: Fn(&str) -> bool,
{
    let th = cfg.theme;
    let cw = inner.width as usize;
    let ch = inner.height as usize;
    let mut non_empty = 0usize;

    for cy in 0..ch {
        let fy = (cy * 2 + 1) as f64;
        for cx in 0..cw {
            let fx = (cx * 2 + 1) as f64;
            let cell = &mut buf[(inner.x + cx as u16, inner.y + cy as u16)];
            if let Some(sample) = viewport.unproject_pixel(fx, fy) {
                non_empty += 1;
                let biome = cfg.catalog.sample_lonlat(sample.lon, sample.lat);
                let glyph = if sample.rim
                    && matches!(
                        cfg.projection,
                        MapProjection::Robinson | MapProjection::OrthographicGlobe
                    ) {
                    "·"
                } else {
                    textonly_biome_glyph(biome)
                };
                let fg = if biome == GaiaBiome::Midgar {
                    th.positive
                } else if biome.is_sea() {
                    th.text_dim
                } else if matches!(
                    biome,
                    GaiaBiome::Snow | GaiaBiome::Desert | GaiaBiome::Beach
                ) {
                    th.accent
                } else if matches!(biome, GaiaBiome::Canyon) {
                    th.p2
                } else {
                    th.text_muted
                };
                cell.set_symbol(glyph)
                    .set_style(Style::default().fg(fg).bg(th.panel_bg));
            } else {
                cell.set_symbol(" ")
                    .set_style(Style::default().bg(th.panel_bg).fg(th.text_dim));
            }
        }
    }

    for route in cfg.catalog.routes() {
        let unlocked = is_region_unlocked(&route.from) && is_region_unlocked(&route.to);
        let glyph = match (unlocked, route.kind) {
            (false, _) => "·",
            (true, GaiaRouteKind::Sea) => "-",
            (true, GaiaRouteKind::Boss) => "+",
            (true, GaiaRouteKind::Land) => "·",
        };
        let fg = if !unlocked {
            th.text_dim
        } else if route.kind == GaiaRouteKind::Boss {
            th.crimson
        } else if route.kind == GaiaRouteKind::Sea {
            th.p1
        } else {
            th.accent
        };
        for pair in route.waypoints.windows(2) {
            let [lon0, lat0] = pair[0];
            let [lon1, lat1] = pair[1];
            for s in 0..=12 {
                let t = (s as f64) / 12.0;
                let (fpx, fpy, vis) =
                    viewport.project_lonlat(lon0 + (lon1 - lon0) * t, lat0 + (lat1 - lat0) * t);
                if !vis {
                    continue;
                }
                let cx = (fpx * 0.5).floor() as isize;
                let cy = (fpy * 0.5).floor() as isize;
                if cx >= 0 && cy >= 0 && (cx as usize) < cw && (cy as usize) < ch {
                    buf[(inner.x + cx as u16, inner.y + cy as u16)]
                        .set_symbol(glyph)
                        .set_style(Style::default().fg(fg).bg(th.panel_bg));
                }
            }
        }
    }

    non_empty
}

fn render_nodes_and_labels(
    buf: &mut Buffer,
    inner: Rect,
    viewport: &MapViewport,
    cfg: &WorldMapRenderConfig<'_>,
    beacon_bright: bool,
) -> Vec<WorldMapNodeHit> {
    let th = cfg.theme;
    let cw = inner.width as usize;
    let ch = inner.height as usize;

    struct ProjectedNode<'a> {
        info: &'a WorldMapNodeInfo,
        map_node: &'a qbt_core::GaiaMapNode,
        cx: u16,
        cy: u16,
        sx: f64,
        sy: f64,
        visible: bool,
        focused: bool,
    }

    let mut projected: Vec<ProjectedNode<'_>> = Vec::with_capacity(cfg.nodes.len());
    for info in cfg.nodes {
        let Some(map_node) = cfg.catalog.nodes().get(info.node_idx) else {
            continue;
        };
        let (fpx, fpy, vis) = viewport.project_lonlat(map_node.lon, map_node.lat);
        let sx = (fpx * 0.5).clamp(0.0, (cw.saturating_sub(1)) as f64);
        let sy = (fpy * 0.5).clamp(0.0, (ch.saturating_sub(1)) as f64);
        let cx = inner.x + (sx.round() as u16).min(inner.width.saturating_sub(1));
        let cy = inner.y + (sy.round() as u16).min(inner.height.saturating_sub(1));
        projected.push(ProjectedNode {
            info,
            map_node,
            cx,
            cy,
            sx,
            sy,
            visible: vis,
            focused: info.node_idx == cfg.focused_node_idx,
        });
    }

    let mut occupied: Vec<Rect> = projected
        .iter()
        .filter(|p| p.visible)
        .map(|p| {
            let lx = p.cx.saturating_sub(1).max(inner.x);
            let rx = (p.cx + 2).min(inner.x + inner.width);
            Rect::new(lx, p.cy, rx.saturating_sub(lx).max(1), 1)
        })
        .collect();

    let mut hits: Vec<WorldMapNodeHit> = Vec::with_capacity(projected.len());

    // Pass 1: unfocused visible nodes & non-overlapping labels
    for p in &projected {
        if !p.visible {
            hits.push(WorldMapNodeHit {
                node_idx: p.info.node_idx,
                region_id: p.info.region_id,
                screen_pos: (p.sx, p.sy),
                hit_rect: Rect::default(),
                visible: false,
            });
            continue;
        }
        if p.focused {
            continue;
        }

        let (glyph, fg, bg) = node_marker_style(p.info.state, false, beacon_bright, &th);
        buf[(p.cx, p.cy)]
            .set_symbol(glyph)
            .set_style(Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD));

        let mut hit = Rect::new(
            p.cx.saturating_sub(1).max(inner.x),
            p.cy,
            3.min((inner.x + inner.width).saturating_sub(p.cx.saturating_sub(1).max(inner.x))),
            1,
        );

        if inner.width >= 44 && inner.height >= 12 {
            let label =
                truncate_ellipsis(&p.info.short_label, if inner.width >= 68 { 12 } else { 8 });
            let lw = label.width() as u16;
            if lw > 0
                && let Some(lrect) =
                    pick_label_rect(inner, p.cx, p.cy, lw, p.map_node.label_offset, &occupied)
            {
                let lbl_fg = match p.info.state {
                    WorldMapNodeState::Locked => th.text_muted,
                    WorldMapNodeState::Boss => th.p2,
                    WorldMapNodeState::Cleared => th.positive,
                    WorldMapNodeState::Available => th.text,
                };
                buf.set_string(
                    lrect.x,
                    lrect.y,
                    &label,
                    Style::default().fg(lbl_fg).bg(th.panel_bg),
                );
                occupied.push(lrect);
                hit = union_rect(hit, lrect);
            }
        }

        hits.push(WorldMapNodeHit {
            node_idx: p.info.node_idx,
            region_id: p.info.region_id,
            screen_pos: (p.sx, p.sy),
            hit_rect: hit,
            visible: true,
        });
    }

    // Pass 2: Focused node rendered LAST (highest z-order!) with unmistakable royal highlight pill
    if let Some(p) = projected.iter().find(|p| p.focused && p.visible) {
        let (glyph, _fg, _bg) = node_marker_style(p.info.state, true, beacon_bright, &th);
        let pill_bg = if p.info.state == WorldMapNodeState::Boss {
            th.crimson
        } else {
            th.select_bg
        };
        let pill_fg = if p.info.state == WorldMapNodeState::Boss {
            th.text
        } else {
            th.select_fg
        };

        let marker_str = format!("▶{glyph}◀");
        let mw = marker_str.width() as u16;
        let mx =
            p.cx.saturating_sub(mw / 2)
                .clamp(inner.x, (inner.x + inner.width).saturating_sub(mw.max(1)));
        buf.set_string(
            mx,
            p.cy,
            truncate_width(&marker_str, (inner.x + inner.width - mx) as usize),
            Style::default()
                .fg(th.border_focus)
                .bg(pill_bg)
                .add_modifier(Modifier::BOLD),
        );
        let mut hit = Rect::new(mx, p.cy, mw.min(inner.x + inner.width - mx), 1);

        let star_tag = if p.info.has_landmark { "★" } else { "" };
        let label_text = format!(" {}{} ", p.info.short_label, star_tag);
        let clipped =
            truncate_ellipsis(&label_text, inner.width.saturating_sub(2).min(20) as usize);
        let lw = clipped.width() as u16;
        if lw > 0 {
            let prefer_y = if p.cy > inner.y {
                p.cy - 1
            } else if p.cy + 1 < inner.y + inner.height {
                p.cy + 1
            } else {
                p.cy
            };
            let lx =
                p.cx.saturating_sub(lw / 2)
                    .clamp(inner.x, (inner.x + inner.width).saturating_sub(lw));
            let lrect = Rect::new(lx, prefer_y, lw, 1);
            buf.set_string(
                lrect.x,
                lrect.y,
                &clipped,
                Style::default()
                    .fg(pill_fg)
                    .bg(pill_bg)
                    .add_modifier(Modifier::BOLD),
            );
            hit = union_rect(hit, lrect);
        }

        hits.push(WorldMapNodeHit {
            node_idx: p.info.node_idx,
            region_id: p.info.region_id,
            screen_pos: (p.sx, p.sy),
            hit_rect: hit,
            visible: true,
        });
    }

    hits.sort_by_key(|h| h.node_idx);
    hits
}

fn node_marker_style(
    state: WorldMapNodeState,
    focused: bool,
    beacon_bright: bool,
    th: &ThemePalette,
) -> (&'static str, Color, Color) {
    match state {
        WorldMapNodeState::Cleared => (
            "★",
            if focused {
                th.border_focus
            } else {
                th.positive
            },
            if focused { th.select_bg } else { th.panel_bg },
        ),
        WorldMapNodeState::Available => (
            "●",
            if focused || beacon_bright {
                th.border_focus
            } else {
                th.accent_alt
            },
            if focused { th.select_bg } else { th.panel_bg },
        ),
        WorldMapNodeState::Locked => ("×", th.text_muted, th.panel_bg),
        WorldMapNodeState::Boss => (
            "★",
            if beacon_bright || focused {
                th.border_focus
            } else {
                th.p2
            },
            th.crimson,
        ),
    }
}

fn pick_label_rect(
    inner: Rect,
    cx: u16,
    cy: u16,
    lw: u16,
    preferred_offset: [i8; 2],
    occupied: &[Rect],
) -> Option<Rect> {
    if lw == 0 || lw > inner.width {
        return None;
    }
    let ox = i32::from(preferred_offset[0]);
    let oy = i32::from(preferred_offset[1]);
    let candidates: [(i32, i32); 7] = [
        (ox, oy),
        (2, 0),
        (-(lw as i32) - 1, 0),
        (-(lw as i32) / 2, -1),
        (-(lw as i32) / 2, 1),
        (2, -1),
        (2, 1),
    ];
    let min_x = i32::from(inner.x);
    let max_x = i32::from(inner.x + inner.width) - i32::from(lw);
    let min_y = i32::from(inner.y);
    let max_y = i32::from(inner.y + inner.height) - 1;

    for (dx, dy) in candidates {
        let rx = (i32::from(cx) + dx).clamp(min_x, max_x) as u16;
        let ry = (i32::from(cy) + dy).clamp(min_y, max_y) as u16;
        let cand = Rect::new(rx, ry, lw, 1);
        if !occupied.iter().any(|o| rects_overlap(*o, cand)) {
            return Some(cand);
        }
    }
    None
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y
}

fn union_rect(a: Rect, b: Rect) -> Rect {
    if a.width == 0 || a.height == 0 {
        return b;
    }
    if b.width == 0 || b.height == 0 {
        return a;
    }
    let x1 = a.x.min(b.x);
    let y1 = a.y.min(b.y);
    let x2 = (a.x + a.width).max(b.x + b.width);
    let y2 = (a.y + a.height).max(b.y + b.height);
    Rect::new(x1, y1, x2 - x1, y2 - y1)
}

fn render_map_overlay_chips(buf: &mut Buffer, inner: Rect, cfg: &WorldMapRenderConfig<'_>) {
    let th = cfg.theme;
    let y = inner.y + inner.height - 1;
    let legend = tr4(
        cfg.locale,
        " ★全通 ●可战 ×未解 ",
        " ★全通 ●可戰 ×未解 ",
        " ★Clear ●Open ×Lock ",
        " ★制覇 ●可 ×未解放 ",
    );
    let lw = legend.width() as u16;
    if lw + 2 < inner.width {
        let x = inner.x + inner.width - lw;
        buf.set_string(
            x,
            y,
            legend,
            Style::default().fg(th.text_muted).bg(th.panel_bg),
        );
    }

    // Bottom-left camera hint chip (drag + wheel zoom + reset) when wide enough not to collide
    let hint = match cfg.projection {
        MapProjection::OrthographicGlobe => match cfg.locale {
            Locale::ZhCn => format!(" {:.1}× · 拖拽转球 · 滚轮缩放 · [0]复位 ", cfg.zoom),
            Locale::ZhTw => format!(" {:.1}× · 拖曳轉球 · 滾輪縮放 · [0]復位 ", cfg.zoom),
            Locale::En => format!(" {:.1}× · Drag Globe · Scroll Zoom · [0]Reset ", cfg.zoom),
            Locale::Ja => format!(" {:.1}× · ドラッグ回転 · 拡大縮小 · [0]戻す ", cfg.zoom),
        },
        _ => match cfg.locale {
            Locale::ZhCn => format!(" {:.1}× · 拖拽平移 · 滚轮缩放 · [0]复位 ", cfg.zoom),
            Locale::ZhTw => format!(" {:.1}× · 拖曳平移 · 滾輪縮放 · [0]復位 ", cfg.zoom),
            Locale::En => format!(" {:.1}× · Drag Pan · Scroll Zoom · [0]Reset ", cfg.zoom),
            Locale::Ja => format!(" {:.1}× · ドラッグ移動 · 拡大縮小 · [0]戻す ", cfg.zoom),
        },
    };
    let hw = hint.width() as u16;
    if hw + lw + 3 <= inner.width {
        buf.set_string(
            inner.x,
            y,
            &hint,
            Style::default().fg(th.text_dim).bg(th.panel_bg),
        );
    } else if (cfg.zoom - 1.0).abs() >= 0.05 {
        let zchip = format!(" {:.1}× ", cfg.zoom);
        if (zchip.width() as u16) + lw + 2 <= inner.width {
            buf.set_string(
                inner.x,
                y,
                &zchip,
                Style::default().fg(th.accent).bg(th.panel_bg),
            );
        }
    }
}
