#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""High-precision concept-image to .px v2 pixel sprite converter & 4-panel visual QA generator.

Pipeline (Contract 2 v2 · SNES 4bpp standard):
  1. Smart background removal: uses alpha if transparent, or 4-border BFS flood-fill on solid
     chroma-key backgrounds (magenta/green/etc.) with anti-aliased fringe & chroma-spill cleanup.
  2. Tight aspect-preserving crop + centered placement with 1px breathing margin.
  3. Crisp feature-preserving sampling to 32x32 and 16x16 (modes: auto | nearest | box | dominant),
     protecting eye glints, sharp silhouettes, and thin weapons without bilinear blur.
  4. Perceptual CIE Lab K-Means++ quantization to <=16 colors (preserving darkest outline and
     brightest highlight anchors) with semantic readable ASCII keys (K, W, Y, R, B, ...).
  5. Optional exterior-only silhouette outline darkening (--outline) that strictly NEVER inserts
     dark lines inside faces, hair, or clothing interiors.
  6. Exports a 4-panel HD visual QA comparison PNG to target/art_preview/
     (Original | 32x32 @ 8x | 16x16 @ 8x | Dark Windows Terminal Halfblock + Palette Bar).
"""

from __future__ import annotations

import argparse
import math
import random
import sys
import tempfile
from collections import Counter, deque
from pathlib import Path
from typing import Dict, List, Optional, Sequence, Set, Tuple

from PIL import Image, ImageDraw

# Allow sibling import of sprite_qa when run as `python tools/img2px.py`
_TOOLS_DIR = Path(__file__).resolve().parent
if str(_TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(_TOOLS_DIR))

import sprite_qa  # noqa: E402

SPDX_LINE = "# SPDX-License-Identifier: GPL-3.0-only"
TRANSPARENT_KEY = "."
Rgb = Tuple[int, int, int]
Rgba = Tuple[int, int, int, int]
Lab = Tuple[float, float, float]


# ---------------------------------------------------------------------------
# Color Math: sRGB <-> CIE Lab (D65) & Chroma-Key Helpers
# ---------------------------------------------------------------------------


def rgb_to_lab(rgb: Rgb) -> Lab:
    """Convert 8-bit sRGB (0..255) to perceptual CIE L*a*b* (D65)."""
    r = rgb[0] / 255.0
    g = rgb[1] / 255.0
    b = rgb[2] / 255.0

    r = ((r + 0.055) / 1.055) ** 2.4 if r > 0.04045 else r / 12.92
    g = ((g + 0.055) / 1.055) ** 2.4 if g > 0.04045 else g / 12.92
    b = ((b + 0.055) / 1.055) ** 2.4 if b > 0.04045 else b / 12.92

    x = (r * 0.4124564 + g * 0.3575761 + b * 0.1804375) / 0.95047
    y = (r * 0.2126729 + g * 0.7151522 + b * 0.0721750) / 1.00000
    z = (r * 0.0193339 + g * 0.1191920 + b * 0.9503041) / 1.08883

    def f(t: float) -> float:
        return t ** (1.0 / 3.0) if t > 0.008856 else (7.787 * t) + (16.0 / 116.0)

    fx, fy, fz = f(x), f(y), f(z)
    l_star = (116.0 * fy) - 16.0
    a_star = 500.0 * (fx - fy)
    b_star = 200.0 * (fy - fz)
    return (l_star, a_star, b_star)


def lab_dist_sq(c1: Lab, c2: Lab) -> float:
    dl = c1[0] - c2[0]
    da = c1[1] - c2[1]
    db = c1[2] - c2[2]
    # Slightly higher lightness sensitivity preserves crisp pixel shading steps
    return (dl * dl * 1.15) + (da * da) + (db * db)


def weighted_rgb_dist(c1: Rgb, c2: Rgb) -> float:
    """Fast perceptual redmean RGB distance (range ~0..765, normalized ~0..441)."""
    rmean = (c1[0] + c2[0]) * 0.5
    dr = c1[0] - c2[0]
    dg = c1[1] - c2[1]
    db = c1[2] - c2[2]
    w_r = 2.0 + rmean / 256.0
    w_g = 4.0
    w_b = 2.0 + (255.0 - rmean) / 256.0
    return math.sqrt((w_r * dr * dr + w_g * dg * dg + w_b * db * db) / 3.0)


def rgb_luma(rgb: Rgb) -> float:
    return 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]


def rgb_hsv(rgb: Rgb) -> Tuple[float, float, float]:
    """Return (hue_deg 0..360, sat 0..1, val 0..1)."""
    r, g, b = rgb[0] / 255.0, rgb[1] / 255.0, rgb[2] / 255.0
    mx = max(r, g, b)
    mn = min(r, g, b)
    df = mx - mn
    if df == 0:
        h = 0.0
    elif mx == r:
        h = (60.0 * ((g - b) / df) + 360.0) % 360.0
    elif mx == g:
        h = (60.0 * ((b - r) / df) + 120.0) % 360.0
    else:
        h = (60.0 * ((r - g) / df) + 240.0) % 360.0
    s = 0.0 if mx == 0 else df / mx
    return (h, s, mx)


def is_chroma_key_color(rgb: Rgb) -> bool:
    """Detect vivid green-screen / magenta-screen / neon-cyan chroma-key colors."""
    h, s, v = rgb_hsv(rgb)
    if s < 0.65 or v < 0.55:
        return False
    # Green screen (~90..155), Cyan key (~165..195), Magenta key (~280..330)
    return (85.0 <= h <= 160.0) or (280.0 <= h <= 335.0) or (165.0 <= h <= 195.0)


def parse_hex_color(text: str) -> Rgb:
    rgb = sprite_qa.parse_hex_rgb(text)
    if rgb is None:
        raise ValueError(f"Invalid hex color '{text}' (expected #RRGGBB)")
    return rgb


def format_hex(rgb: Rgb) -> str:
    return f"#{rgb[0]:02X}{rgb[1]:02X}{rgb[2]:02X}"


# ---------------------------------------------------------------------------
# Stage 1: Background Removal & Anti-Aliased Fringe Cleanup
# ---------------------------------------------------------------------------


def detect_border_bg_color(img: Image.Image) -> Tuple[bool, Rgb]:
    """Inspect corners & border pixels. Returns (has_transparent_bg, dominant_border_rgb)."""
    w, h = img.size
    px = img.load()
    corners = [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)]
    transparent_corners = sum(1 for cx, cy in corners if px[cx, cy][3] < 128)
    if transparent_corners >= 3:
        return True, (0, 0, 0)

    border_samples: List[Rgb] = []
    step_x = max(1, w // 32)
    step_y = max(1, h // 32)
    for x in range(0, w, step_x):
        for y in (0, h - 1):
            r, g, b, a = px[x, y]
            if a >= 128:
                border_samples.append((r, g, b))
    for y in range(0, h, step_y):
        for x in (0, w - 1):
            r, g, b, a = px[x, y]
            if a >= 128:
                border_samples.append((r, g, b))

    if not border_samples:
        return True, (0, 0, 0)

    # Quantize border colors to 8-step bins to find dominant solid backdrop color
    bins: Counter[Rgb] = Counter(((r // 8) * 8, (g // 8) * 8, (b // 8) * 8) for r, g, b in border_samples)
    top_bin, _ = bins.most_common(1)[0]
    cluster = [
        c
        for c in border_samples
        if abs(c[0] - top_bin[0]) <= 12 and abs(c[1] - top_bin[1]) <= 12 and abs(c[2] - top_bin[2]) <= 12
    ]
    avg_r = round(sum(c[0] for c in cluster) / len(cluster))
    avg_g = round(sum(c[1] for c in cluster) / len(cluster))
    avg_b = round(sum(c[2] for c in cluster) / len(cluster))
    return False, (avg_r, avg_g, avg_b)


def remove_background(
    img: Image.Image,
    bg_mode: str = "auto",
    bg_color_override: Optional[Rgb] = None,
    bg_tol: float = 38.0,
    interior_bg: str = "auto",
    defringe: bool = True,
) -> Tuple[Image.Image, Optional[Rgb]]:
    """Remove solid background via 4-border BFS flood-fill and clean 1px halo fringes."""
    rgba = img.convert("RGBA")
    w, h = rgba.size
    has_alpha_bg, detected_bg = detect_border_bg_color(rgba)

    if bg_mode == "alpha" or (bg_mode == "auto" and has_alpha_bg and bg_color_override is None):
        # Clean weak semi-transparent fringe pixels on native-alpha PNGs
        out = rgba.copy()
        if defringe:
            data = bytearray(out.tobytes())
            for i in range(0, len(data), 4):
                if data[i + 3] < 140:
                    data[i] = 0
                    data[i + 1] = 0
                    data[i + 2] = 0
                    data[i + 3] = 0
                else:
                    data[i + 3] = 255
            out = Image.frombytes("RGBA", (w, h), bytes(data))
        return out, None

    bg_rgb = bg_color_override if bg_color_override is not None else detected_bg
    raw = bytearray(rgba.tobytes())
    n = w * h
    bg_mask = bytearray(n)  # 1 = removed background
    visited = bytearray(n)
    queue: deque[int] = deque()

    def matches_bg(idx: int, tol: float) -> bool:
        off = idx * 4
        if raw[off + 3] < 128:
            return True
        c = (raw[off], raw[off + 1], raw[off + 2])
        return weighted_rgb_dist(c, bg_rgb) <= tol

    # Seed BFS from all 4 image edges
    for x in range(w):
        for y in (0, h - 1):
            idx = y * w + x
            if not visited[idx] and matches_bg(idx, bg_tol):
                visited[idx] = 1
                bg_mask[idx] = 1
                queue.append(idx)
    for y in range(h):
        for x in (0, w - 1):
            idx = y * w + x
            if not visited[idx] and matches_bg(idx, bg_tol):
                visited[idx] = 1
                bg_mask[idx] = 1
                queue.append(idx)

    # 4-connected flood-fill
    while queue:
        idx = queue.popleft()
        x = idx % w
        y = idx // w
        if x > 0:
            ni = idx - 1
            if not visited[ni] and matches_bg(ni, bg_tol):
                visited[ni] = 1
                bg_mask[ni] = 1
                queue.append(ni)
        if x + 1 < w:
            ni = idx + 1
            if not visited[ni] and matches_bg(ni, bg_tol):
                visited[ni] = 1
                bg_mask[ni] = 1
                queue.append(ni)
        if y > 0:
            ni = idx - w
            if not visited[ni] and matches_bg(ni, bg_tol):
                visited[ni] = 1
                bg_mask[ni] = 1
                queue.append(ni)
        if y + 1 < h:
            ni = idx + w
            if not visited[ni] and matches_bg(ni, bg_tol):
                visited[ni] = 1
                bg_mask[ni] = 1
                queue.append(ni)

    # Optional enclosed interior chroma-key removal (e.g. gap between legs on green/magenta screen)
    do_interior = interior_bg == "on" or (interior_bg == "auto" and is_chroma_key_color(bg_rgb))
    if do_interior:
        tight_tol = bg_tol * 0.60
        for idx in range(n):
            if not bg_mask[idx] and matches_bg(idx, tight_tol):
                bg_mask[idx] = 1

    # 1px anti-aliased fringe / chroma-spill cleanup around boundary
    if defringe:
        is_chroma = is_chroma_key_color(bg_rgb)
        fringe_tol = bg_tol * (1.75 if is_chroma else 1.25)
        fringe_remove: List[int] = []

        for idx in range(n):
            if bg_mask[idx]:
                continue
            x = idx % w
            y = idx // w
            # Check if 4-adjacent to removed background
            touches_bg = (
                (x > 0 and bg_mask[idx - 1])
                or (x + 1 < w and bg_mask[idx + 1])
                or (y > 0 and bg_mask[idx - w])
                or (y + 1 < h and bg_mask[idx + w])
            )
            if not touches_bg:
                continue

            off = idx * 4
            c = (raw[off], raw[off + 1], raw[off + 2])
            if raw[off + 3] < 160:
                fringe_remove.append(idx)
                continue

            d_bg = weighted_rgb_dist(c, bg_rgb)
            if d_bg <= fringe_tol:
                fringe_remove.append(idx)
                continue

            # For strong chroma keys (green/magenta), also catch mixed edge pixels
            if is_chroma:
                bg_h, _, _ = rgb_hsv(bg_rgb)
                ch, cs, cv = rgb_hsv(c)
                h_diff = min(abs(ch - bg_h), 360.0 - abs(ch - bg_h))
                if h_diff < 22.0 and cs > 0.45 and cv > 0.40 and d_bg <= bg_tol * 2.4:
                    fringe_remove.append(idx)

        for idx in fringe_remove:
            bg_mask[idx] = 1

        # Second pass: de-spill remaining 1px chroma boundary pixels by snapping to clean interior neighbor
        if is_chroma:
            bg_h, _, _ = rgb_hsv(bg_rgb)
            repairs: List[Tuple[int, Rgb]] = []
            for idx in range(n):
                if bg_mask[idx]:
                    continue
                x = idx % w
                y = idx // w
                touches_bg = (
                    (x > 0 and bg_mask[idx - 1])
                    or (x + 1 < w and bg_mask[idx + 1])
                    or (y > 0 and bg_mask[idx - w])
                    or (y + 1 < h and bg_mask[idx + w])
                )
                if not touches_bg:
                    continue
                off = idx * 4
                c = (raw[off], raw[off + 1], raw[off + 2])
                ch, cs, _ = rgb_hsv(c)
                h_diff = min(abs(ch - bg_h), 360.0 - abs(ch - bg_h))
                if h_diff < 28.0 and cs > 0.35:
                    # Find cleanest interior neighbor
                    best_nb: Optional[Rgb] = None
                    best_score = -1.0
                    for dx, dy in ((-1, 0), (1, 0), (0, -1), (0, 1)):
                        nx, ny = x + dx, y + dy
                        if 0 <= nx < w and 0 <= ny < h:
                            nidx = ny * w + nx
                            if not bg_mask[nidx]:
                                noff = nidx * 4
                                nc = (raw[noff], raw[noff + 1], raw[noff + 2])
                                nd = weighted_rgb_dist(nc, bg_rgb)
                                if nd > best_score:
                                    best_score = nd
                                    best_nb = nc
                    if best_nb is not None and best_score > weighted_rgb_dist(c, bg_rgb) + 25.0:
                        repairs.append((idx, best_nb))
            for idx, nc in repairs:
                off = idx * 4
                raw[off] = nc[0]
                raw[off + 1] = nc[1]
                raw[off + 2] = nc[2]

    # Write clean binary alpha
    for idx in range(n):
        off = idx * 4
        if bg_mask[idx]:
            raw[off] = 0
            raw[off + 1] = 0
            raw[off + 2] = 0
            raw[off + 3] = 0
        else:
            raw[off + 3] = 255

    return Image.frombytes("RGBA", (w, h), bytes(raw)), bg_rgb


# ---------------------------------------------------------------------------
# Stage 2: Tight Crop & Aspect-Preserving Margin Mapping
# ---------------------------------------------------------------------------


def tight_crop_rgba(img: Image.Image) -> Image.Image:
    """Crop RGBA image tightly to non-transparent bounding box."""
    alpha = img.getchannel("A")
    bbox = alpha.getbbox()
    if bbox is None:
        raise ValueError("Image became completely transparent after background removal; try lowering --bg-tol")
    return img.crop(bbox)


def map_source_to_target_grid(
    cropped: Image.Image,
    target_size: int,
    margin: int = 1,
    align: str = "center",
    mode: str = "auto",
) -> List[List[Optional[Rgb]]]:
    """Sample cropped RGBA foreground onto a target_size x target_size grid without bilinear blur."""
    cw, ch = cropped.size
    eff_margin = max(0, min(margin, target_size // 4))
    inner = target_size - 2 * eff_margin
    if inner <= 0:
        eff_margin = 0
        inner = target_size

    # Aspect-preserving fit inside inner x inner
    scale = min(inner / cw, inner / ch)
    fit_w = max(1, min(inner, round(cw * scale)))
    fit_h = max(1, min(inner, round(ch * scale)))

    off_x = (target_size - fit_w) // 2
    if align == "bottom":
        off_y = target_size - eff_margin - fit_h
    else:
        off_y = (target_size - fit_h) // 2

    grid: List[List[Optional[Rgb]]] = [[None for _ in range(target_size)] for _ in range(target_size)]
    px = cropped.load()

    # Exact center-point nearest mode
    if mode == "nearest":
        for ty in range(fit_h):
            sy = min(ch - 1, int((ty + 0.5) * ch / fit_h))
            for tx in range(fit_w):
                sx = min(cw - 1, int((tx + 0.5) * cw / fit_w))
                r, g, b, a = px[sx, sy]
                if a >= 128:
                    grid[off_y + ty][off_x + tx] = (r, g, b)
        return grid

    # Block-based crisp sampling (box / dominant / auto)
    for ty in range(fit_h):
        sy0 = int(math.floor(ty * ch / fit_h))
        sy1 = max(sy0 + 1, int(math.ceil((ty + 1) * ch / fit_h)))
        sy1 = min(ch, sy1)
        for tx in range(fit_w):
            sx0 = int(math.floor(tx * cw / fit_w))
            sx1 = max(sx0 + 1, int(math.ceil((tx + 1) * cw / fit_w)))
            sx1 = min(cw, sx1)

            opaque: List[Rgb] = []
            total = (sx1 - sx0) * (sy1 - sy0)
            for sy in range(sy0, sy1):
                for sx in range(sx0, sx1):
                    r, g, b, a = px[sx, sy]
                    if a >= 128:
                        opaque.append((r, g, b))

            cov = len(opaque) / total if total > 0 else 0.0
            # Keep silhouettes sharp; slightly lower threshold for 16x16 so thin swords survive
            cov_thresh = 0.34 if target_size >= 32 else 0.30
            if not opaque or cov < cov_thresh:
                continue

            if mode == "box":
                n_op = len(opaque)
                grid[off_y + ty][off_x + tx] = (
                    round(sum(c[0] for c in opaque) / n_op),
                    round(sum(c[1] for c in opaque) / n_op),
                    round(sum(c[2] for c in opaque) / n_op),
                )
            elif mode == "dominant":
                grid[off_y + ty][off_x + tx] = _pick_dominant_color(opaque)
            else:  # auto: feature-preserving dominant + highlight/eye protection
                grid[off_y + ty][off_x + tx] = _pick_feature_preserving_color(opaque)

    return grid


def _pick_dominant_color(pixels: Sequence[Rgb]) -> Rgb:
    """Cluster cell pixels into 16-step bins and return the crisp medoid/mean of the largest cluster."""
    if len(pixels) == 1:
        return pixels[0]
    bins: Dict[Rgb, List[Rgb]] = {}
    for c in pixels:
        key = (c[0] >> 4, c[1] >> 4, c[2] >> 4)
        bins.setdefault(key, []).append(c)
    top_cluster = max(bins.values(), key=len)
    n = len(top_cluster)
    mr = round(sum(c[0] for c in top_cluster) / n)
    mg = round(sum(c[1] for c in top_cluster) / n)
    mb = round(sum(c[2] for c in top_cluster) / n)
    # Snap to nearest actual pixel in top cluster so we never invent muddy intermediate tones
    target = (mr, mg, mb)
    return min(top_cluster, key=lambda c: (c[0] - target[0]) ** 2 + (c[1] - target[1]) ** 2 + (c[2] - target[2]) ** 2)


def _pick_feature_preserving_color(pixels: Sequence[Rgb]) -> Rgb:
    """Pick dominant crisp color while protecting small high-contrast specular glints / eye pupils."""
    if len(pixels) <= 2:
        return pixels[0]

    bins: Dict[Rgb, List[Rgb]] = {}
    for c in pixels:
        key = (c[0] >> 4, c[1] >> 4, c[2] >> 4)
        bins.setdefault(key, []).append(c)

    ranked = sorted(bins.values(), key=len, reverse=True)
    dom_cluster = ranked[0]
    n_total = len(pixels)
    dom_rgb = _cluster_medoid(dom_cluster)

    # If dominant color covers >= 70% of cell, use it directly
    if len(dom_cluster) / n_total >= 0.70 or len(ranked) < 2:
        return dom_rgb

    # Check if a bright specular highlight (e.g. eye white glint / blade edge) is present
    dom_luma = rgb_luma(dom_rgb)
    for sec in ranked[1:4]:
        frac = len(sec) / n_total
        if frac < 0.16:
            continue
        sec_rgb = _cluster_medoid(sec)
        sec_luma = rgb_luma(sec_rgb)
        # Preserve crisp white/bright highlight glint against darker eye/iris
        if sec_luma >= 215.0 and (sec_luma - dom_luma) >= 75.0 and frac >= 0.20:
            return sec_rgb
        # Preserve crisp dark eye pupil inside lighter skin/white sclera
        if sec_luma <= 48.0 and (dom_luma - sec_luma) >= 95.0 and frac >= 0.24:
            return sec_rgb

    return dom_rgb


def _cluster_medoid(cluster: Sequence[Rgb]) -> Rgb:
    n = len(cluster)
    mr = sum(c[0] for c in cluster) / n
    mg = sum(c[1] for c in cluster) / n
    mb = sum(c[2] for c in cluster) / n
    return min(cluster, key=lambda c: (c[0] - mr) ** 2 + (c[1] - mg) ** 2 + (c[2] - mb) ** 2)


# ---------------------------------------------------------------------------
# Stage 4: Perceptual CIE Lab K-Means++ Quantization (<= 16 Colors)
# ---------------------------------------------------------------------------


def quantize_grids_perceptual(
    grid_large: List[List[Optional[Rgb]]],
    grid_small: List[List[Optional[Rgb]]],
    max_colors: int = 16,
) -> Tuple[List[Rgb], List[List[Optional[int]]], List[List[Optional[int]]]]:
    """Jointly quantize 32x32 and 16x16 grids to <= max_colors in CIE Lab space.

    Protects darkest outline color and brightest highlight color as anchors, and uses
    sqrt-frequency weighting so small salient features (eyes, gems, blade glints) keep
    dedicated palette slots instead of being drowned out by large background/cape areas.
    """
    max_colors = max(2, min(16, max_colors))
    counts: Counter[Rgb] = Counter()
    for row in grid_large:
        for c in row:
            if c is not None:
                counts[c] += 1
    for row in grid_small:
        for c in row:
            if c is not None:
                counts[c] += 2  # Ensure 16x16 board colors are well-represented

    unique_colors = list(counts.keys())
    if not unique_colors:
        raise ValueError("No opaque pixels survived sampling")

    lab_cache: Dict[Rgb, Lab] = {c: rgb_to_lab(c) for c in unique_colors}

    if len(unique_colors) <= max_colors:
        palette_rgbs = sorted(unique_colors, key=lambda c: (lab_cache[c][0], c))
    else:
        palette_rgbs = _kmeans_lab_anchored(counts, lab_cache, max_colors)

    pal_labs = [rgb_to_lab(c) for c in palette_rgbs]

    def map_grid(grid: List[List[Optional[Rgb]]]) -> List[List[Optional[int]]]:
        mapped_cache: Dict[Rgb, int] = {}
        out: List[List[Optional[int]]] = []
        for row in grid:
            mrow: List[Optional[int]] = []
            for c in row:
                if c is None:
                    mrow.append(None)
                else:
                    idx = mapped_cache.get(c)
                    if idx is None:
                        clab = lab_cache[c]
                        idx = min(range(len(pal_labs)), key=lambda i: lab_dist_sq(clab, pal_labs[i]))
                        mapped_cache[c] = idx
                    mrow.append(idx)
            out.append(mrow)
        return out

    idx_large = map_grid(grid_large)
    idx_small = map_grid(grid_small)

    # Compact away any unused palette slots
    used_indices: Set[int] = set()
    for g in (idx_large, idx_small):
        for row in g:
            for v in row:
                if v is not None:
                    used_indices.add(v)
    ordered_used = sorted(used_indices, key=lambda i: (rgb_to_lab(palette_rgbs[i])[0], palette_rgbs[i]))
    remap = {old: new for new, old in enumerate(ordered_used)}
    final_pal = [palette_rgbs[i] for i in ordered_used]

    def remap_grid(g: List[List[Optional[int]]]) -> List[List[Optional[int]]]:
        return [[None if v is None else remap[v] for v in row] for row in g]

    return final_pal, remap_grid(idx_large), remap_grid(idx_small)


def _kmeans_lab_anchored(
    counts: Counter[Rgb],
    lab_cache: Dict[Rgb, Lab],
    k: int,
) -> List[Rgb]:
    """Deterministic seeded CIE Lab K-Means++ with darkest & brightest anchor protection."""
    rng = random.Random(42)
    items = list(counts.items())
    # Sublinear frequency weight prevents huge flat areas from starving eye/accent colors
    weights = [math.sqrt(cnt) for _, cnt in items]
    labs = [lab_cache[c] for c, _ in items]

    # Anchor 0: darkest color (protects outline ink K)
    darkest_i = min(range(len(items)), key=lambda i: labs[i][0])
    # Anchor 1: brightest color (protects white eye glints & blade highlights W)
    brightest_i = max(range(len(items)), key=lambda i: labs[i][0])

    centroids: List[Lab] = [labs[darkest_i]]
    pinned_count = 1
    if brightest_i != darkest_i and lab_dist_sq(labs[brightest_i], labs[darkest_i]) > 100.0:
        centroids.append(labs[brightest_i])
        pinned_count = 2

    # Deterministic farthest-weighted K-Means++ seeding for remaining k - pinned_count slots
    while len(centroids) < k:
        scores: List[float] = []
        for i, lb in enumerate(labs):
            d2 = min(lab_dist_sq(lb, ctr) for ctr in centroids)
            scores.append(d2 * weights[i])
        best_i = max(range(len(scores)), key=lambda i: scores[i])
        if scores[best_i] <= 1e-6:
            break
        centroids.append(labs[best_i])

    # Run Lloyd K-Means iterations in CIE Lab
    n_clusters = len(centroids)
    assignments = [0] * len(items)
    for _ in range(18):
        changed = False
        for i, lb in enumerate(labs):
            best_c = min(range(n_clusters), key=lambda ci: lab_dist_sq(lb, centroids[ci]))
            if assignments[i] != best_c:
                assignments[i] = best_c
                changed = True
        if not changed:
            break

        for ci in range(n_clusters):
            members = [i for i, a in enumerate(assignments) if a == ci]
            if not members:
                continue
            # Keep darkest & brightest anchors tightly anchored to extreme colors
            if ci == 0:
                # Re-center on darkest quartile of cluster 0 so outline stays rich dark
                members_sorted = sorted(members, key=lambda idx: labs[idx][0])
                core = members_sorted[: max(1, len(members_sorted) // 2)]
                wsum = sum(weights[idx] for idx in core)
                centroids[ci] = (
                    sum(labs[idx][0] * weights[idx] for idx in core) / wsum,
                    sum(labs[idx][1] * weights[idx] for idx in core) / wsum,
                    sum(labs[idx][2] * weights[idx] for idx in core) / wsum,
                )
            elif ci == 1 and pinned_count == 2:
                members_sorted = sorted(members, key=lambda idx: labs[idx][0], reverse=True)
                core = members_sorted[: max(1, len(members_sorted) // 2)]
                wsum = sum(weights[idx] for idx in core)
                centroids[ci] = (
                    sum(labs[idx][0] * weights[idx] for idx in core) / wsum,
                    sum(labs[idx][1] * weights[idx] for idx in core) / wsum,
                    sum(labs[idx][2] * weights[idx] for idx in core) / wsum,
                )
            else:
                wsum = sum(weights[idx] for idx in members)
                centroids[ci] = (
                    sum(labs[idx][0] * weights[idx] for idx in members) / wsum,
                    sum(labs[idx][1] * weights[idx] for idx in members) / wsum,
                    sum(labs[idx][2] * weights[idx] for idx in members) / wsum,
                )

    # Convert each Lab centroid to crisp weighted-average RGB of its member pixels (clamped 0..255)
    result_rgbs: List[Rgb] = []
    seen: Set[Rgb] = set()
    for ci in range(n_clusters):
        members = [i for i, a in enumerate(assignments) if a == ci]
        if not members:
            continue
        if ci == 0:
            # Pick darkest crisp color near centroid 0
            best_m = min(members, key=lambda idx: lab_dist_sq(labs[idx], centroids[ci]))
            rgb = items[best_m][0]
        elif ci == 1 and pinned_count == 2:
            best_m = min(members, key=lambda idx: lab_dist_sq(labs[idx], centroids[ci]))
            rgb = items[best_m][0]
        else:
            wsum = sum(items[idx][1] for idx in members)
            rgb = (
                max(0, min(255, round(sum(items[idx][0][0] * items[idx][1] for idx in members) / wsum))),
                max(0, min(255, round(sum(items[idx][0][1] * items[idx][1] for idx in members) / wsum))),
                max(0, min(255, round(sum(items[idx][0][2] * items[idx][1] for idx in members) / wsum))),
            )
        if rgb not in seen:
            seen.add(rgb)
            result_rgbs.append(rgb)

    # Unused rng kept deterministic in case of tie extensions
    _ = rng
    result_rgbs.sort(key=lambda c: (rgb_to_lab(c)[0], c))
    return result_rgbs


# ---------------------------------------------------------------------------
# Stage 5: Optional Exterior-Only Outline Darkening (NEVER interior!)
# ---------------------------------------------------------------------------


def apply_exterior_outline(
    palette_rgbs: List[Rgb],
    idx_grid: List[List[Optional[int]]],
    outline_mode: str = "darken",
) -> Tuple[List[Rgb], List[List[Optional[int]]]]:
    """Ensure crisp exterior dark silhouette outline without EVER modifying interior pixels.

    - darken: inspects ONLY opaque pixels 4-adjacent to transparent (exterior silhouette edge).
      Pixels whose 4 neighbors are all opaque are strictly untouched.
      Only darkens exterior edge pixels that are already mid-dark (not bright specular rims)
      into the darkest outline index (index 0).
    - wrap: adds a 1px dark exterior outline in transparent cells 4-adjacent to opaque pixels.
    """
    h = len(idx_grid)
    w = len(idx_grid[0]) if h > 0 else 0
    if h == 0 or w == 0:
        return palette_rgbs, idx_grid

    # Identify or create a clean dark ink outline color (luma <= 45)
    dark_idx = min(range(len(palette_rgbs)), key=lambda i: rgb_luma(palette_rgbs[i]))
    if rgb_luma(palette_rgbs[dark_idx]) > 48.0:
        if len(palette_rgbs) < 16:
            palette_rgbs = list(palette_rgbs) + [(20, 22, 34)]
            dark_idx = len(palette_rgbs) - 1
        else:
            # Gently deepen darkest existing entry so silhouette pops cleanly
            r, g, b = palette_rgbs[dark_idx]
            palette_rgbs = list(palette_rgbs)
            palette_rgbs[dark_idx] = (max(12, int(r * 0.5)), max(14, int(g * 0.5)), max(20, int(b * 0.55)))

    out = [list(row) for row in idx_grid]

    if outline_mode == "wrap":
        to_wrap: List[Tuple[int, int]] = []
        for y in range(h):
            for x in range(w):
                if idx_grid[y][x] is not None:
                    continue
                if (
                    (x > 0 and idx_grid[y][x - 1] is not None)
                    or (x + 1 < w and idx_grid[y][x + 1] is not None)
                    or (y > 0 and idx_grid[y - 1][x] is not None)
                    or (y + 1 < h and idx_grid[y + 1][x] is not None)
                ):
                    to_wrap.append((x, y))
        for x, y in to_wrap:
            out[y][x] = dark_idx
        return palette_rgbs, out

    # Default 'darken' mode: strictly exterior boundary pixels ONLY
    for y in range(h):
        for x in range(w):
            val = idx_grid[y][x]
            if val is None or val == dark_idx:
                continue
            touches_transparent = (
                x == 0
                or x == w - 1
                or y == 0
                or y == h - 1
                or idx_grid[y][x - 1] is None
                or idx_grid[y][x + 1] is None
                or idx_grid[y - 1][x] is None
                or idx_grid[y + 1][x] is None
            )
            if not touches_transparent:
                continue  # STRICT GUARD: NEVER touch interior face/hair/clothing pixels!

            luma = rgb_luma(palette_rgbs[val])
            # Darken washed/mid-dark edge pixels to crisp ink while keeping bright blade/flame glints intact
            if luma < 115.0:
                out[y][x] = dark_idx

    return palette_rgbs, out


# ---------------------------------------------------------------------------
# Semantic ASCII Key Assignment & .px v2 Serialization
# ---------------------------------------------------------------------------


def assign_semantic_keys(palette_rgbs: Sequence[Rgb]) -> List[Tuple[str, Rgb]]:
    """Assign intuitive, readable single-ASCII keys (K, D, M, S, W, Y, R, B, G, ...)."""
    used: Set[str] = {TRANSPARENT_KEY}
    assigned: List[Tuple[str, Rgb]] = []
    fallback_pool = list("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789")

    def claim(candidates: Sequence[str]) -> str:
        for ch in candidates:
            if ch not in used:
                used.add(ch)
                return ch
        for ch in fallback_pool:
            if ch not in used:
                used.add(ch)
                return ch
        raise RuntimeError("Exhausted ASCII palette key pool")

    # Sort darkest to brightest for clean ---palette--- reading order
    for idx, rgb in enumerate(palette_rgbs):
        h, s, v = rgb_hsv(rgb)
        luma = rgb_luma(rgb)
        if idx == 0 and luma < 65.0:
            key = claim(["K", "k", "D"])
        elif s < 0.16:
            # Neutral grays & whites
            if luma >= 220.0:
                key = claim(["W", "w", "S", "L"])
            elif luma >= 155.0:
                key = claim(["S", "w", "L", "W"])
            elif luma >= 95.0:
                key = claim(["M", "L", "S", "D"])
            elif luma >= 50.0:
                key = claim(["D", "l", "M", "k"])
            else:
                key = claim(["K", "k", "D"])
        else:
            # Chromatic semantic hue buckets
            if h < 18.0 or h >= 342.0:
                key = claim(["R", "r", "d", "a", "m"] if luma >= 110 else ["r", "d", "R", "m"])
            elif h < 42.0:
                if s < 0.45 and luma >= 150:
                    key = claim(["f", "F", "I", "s"])
                elif luma >= 150:
                    key = claim(["O", "X", "f", "n", "y"])
                else:
                    key = claim(["N", "n", "J", "x", "o"])
            elif h < 68.0:
                key = claim(["Y", "y", "X", "o", "I"] if luma >= 145 else ["o", "y", "H", "N"])
            elif h < 155.0:
                key = claim(["G", "g", "E", "H", "e", "u"] if luma >= 120 else ["e", "g", "u", "H", "q"])
            elif h < 195.0:
                key = claim(["C", "T", "c", "t", "Q"] if luma >= 145 else ["t", "T", "c", "b"])
            elif h < 252.0:
                key = claim(["B", "Q", "c", "b", "U", "j"] if luma >= 110 else ["b", "U", "j", "B"])
            elif h < 305.0:
                key = claim(["P", "p", "V", "v"] if luma >= 125 else ["V", "v", "p", "P"])
            else:
                key = claim(["A", "a", "m", "P", "R"] if luma >= 145 else ["m", "a", "d", "p"])
        assigned.append((key, rgb))

    return assigned


def grid_indices_to_lines(
    idx_grid: Sequence[Sequence[Optional[int]]],
    keys: Sequence[str],
) -> List[str]:
    lines: List[str] = []
    for row in idx_grid:
        lines.append("".join(TRANSPARENT_KEY if v is None else keys[v] for v in row))
    return lines


def format_px_v2(
    card_id: int,
    slug: str,
    style: str,
    keyed_palette: Sequence[Tuple[str, Rgb]],
    lines_32: Sequence[str],
    lines_16: Sequence[str],
) -> str:
    out: List[str] = [
        SPDX_LINE,
        f"id: {card_id}",
        f"slug: {slug}",
        f"style: {style}",
        "---palette---",
    ]
    for key, rgb in keyed_palette:
        out.append(f"{key}={format_hex(rgb)}")
    out.append("---32x32---")
    out.extend(lines_32)
    out.append("---16x16---")
    out.extend(lines_16)
    return "\n".join(out) + "\n"


# ---------------------------------------------------------------------------
# Stage 6: 4-Panel HD Visual QA Comparison PNG
# ---------------------------------------------------------------------------


def _draw_checkerboard(width: int, height: int, tile: int = 8) -> Image.Image:
    c1 = (32, 36, 48, 255)
    c2 = (42, 47, 62, 255)
    img = Image.new("RGBA", (width, height), c1)
    draw = ImageDraw.Draw(img)
    for y in range(0, height, tile):
        for x in range(0, width, tile):
            if ((x // tile) + (y // tile)) % 2 == 1:
                draw.rectangle([x, y, min(width - 1, x + tile - 1), min(height - 1, y + tile - 1)], fill=c2)
    return img


def render_four_panel_qa_png(
    output_path: Path,
    original_img: Image.Image,
    card_id: int,
    slug: str,
    style: str,
    keyed_palette: Sequence[Tuple[str, Rgb]],
    lines_32: Sequence[str],
    lines_16: Sequence[str],
    mode: str,
    scale: int = 8,
) -> None:
    """Render 4-panel HD visual QA comparison PNG:
    [1] Original Concept | [2] 32x32 @ 8x | [3] 16x16 @ 8x | [4] Dark Terminal Halfblock
    plus header metadata and bottom labeled palette swatch bar.
    """
    scale = max(4, scale)
    panel_h = 32 * scale  # 256px at 8x
    p1_w = panel_h  # 256px Original
    p2_w = 32 * scale  # 256px 32x32 @ 8x
    p3_w = 16 * scale  # 128px 16x16 @ 8x
    hb_cell_w = max(5, scale - 1)  # 7px at 8x -> 32*7 = 224px
    hb_cell_h = hb_cell_w * 2  # 14px -> 16*14 = 224px
    p4_w = 32 * hb_cell_w

    pad = 16
    gap = 14
    header_h = 34
    caption_h = 22
    swatch_h = 46

    total_w = pad + p1_w + gap + p2_w + gap + p3_w + gap + p4_w + pad
    total_h = pad + header_h + panel_h + caption_h + 12 + swatch_h + pad

    bg_outer = (14, 17, 25, 255)
    bg_panel = (24, 28, 40, 255)
    term_bg = (14, 16, 24)
    border_col = (62, 74, 100, 255)
    text_main = (236, 242, 255, 255)
    text_dim = (154, 166, 190, 255)

    canvas = Image.new("RGBA", (total_w, total_h), bg_outer)
    draw = ImageDraw.Draw(canvas)
    font_title = sprite_qa._load_pil_font(17, prefer_cjk=True)
    font_cap = sprite_qa._load_pil_font(12, prefer_cjk=False)
    font_small = sprite_qa._load_pil_font(10, prefer_cjk=False)

    id_str = f"#{card_id:03d}" if card_id < 1000 else f"#{card_id}"
    card_names = sprite_qa.load_card_names()
    en_name, zh_name = card_names.get(card_id, ("", ""))
    name_part = f"{en_name or slug}" + (f" / {zh_name}" if zh_name else "")
    title = (
        f"{id_str} {name_part}  [{style} · .px v2 · {len(keyed_palette)}/16 colors · mode={mode}]"
    )
    draw.text((pad, pad + 2), title, fill=text_main, font=font_title)

    y0 = pad + header_h
    colors_map: Dict[str, Optional[Rgb]] = {TRANSPARENT_KEY: None}
    for k, rgb in keyed_palette:
        colors_map[k] = rgb

    # Panel 1: Original image (aspect-fitted into p1_w x panel_h over checkerboard)
    x1 = pad
    checker = _draw_checkerboard(p1_w, panel_h, tile=8)
    canvas.alpha_composite(checker, (x1, y0))
    orig_rgba = original_img.convert("RGBA")
    ow, oh = orig_rgba.size
    fit_ratio = min((p1_w - 8) / ow, (panel_h - 8) / oh)
    rw, rh = max(1, round(ow * fit_ratio)), max(1, round(oh * fit_ratio))
    resample_orig = Image.Resampling.NEAREST if max(ow, oh) <= 128 else Image.Resampling.LANCZOS
    orig_fit = orig_rgba.resize((rw, rh), resample_orig)
    canvas.alpha_composite(orig_fit, (x1 + (p1_w - rw) // 2, y0 + (panel_h - rh) // 2))
    draw.rectangle([x1, y0, x1 + p1_w - 1, y0 + panel_h - 1], outline=border_col)
    draw.text((x1 + 4, y0 + panel_h + 4), f"1. Original ({ow}x{oh})", fill=text_dim, font=font_cap)

    # Panel 2: 32x32 @ scale (nearest-neighbor)
    x2 = x1 + p1_w + gap
    draw.rectangle([x2, y0, x2 + p2_w - 1, y0 + panel_h - 1], fill=bg_panel, outline=border_col)
    img_32 = sprite_qa._grid_to_pil_image(lines_32, colors_map)
    img_32_up = img_32.resize((32 * scale, 32 * scale), Image.Resampling.NEAREST)
    canvas.alpha_composite(img_32_up, (x2, y0))
    cov32 = sum(1 for r in lines_32 for ch in r if ch != TRANSPARENT_KEY) / (32 * 32)
    draw.text(
        (x2 + 4, y0 + panel_h + 4),
        f"2. 32x32 ({scale}x) · cov {cov32*100:.0f}%",
        fill=text_dim,
        font=font_cap,
    )

    # Panel 3: 16x16 @ scale (centered in p3_w x panel_h)
    x3 = x2 + p2_w + gap
    draw.rectangle([x3, y0, x3 + p3_w - 1, y0 + panel_h - 1], fill=bg_panel, outline=border_col)
    img_16 = sprite_qa._grid_to_pil_image(lines_16, colors_map)
    img_16_up = img_16.resize((16 * scale, 16 * scale), Image.Resampling.NEAREST)
    canvas.alpha_composite(img_16_up, (x3, y0 + (panel_h - img_16_up.height) // 2))
    draw.rectangle([x3, y0, x3 + p3_w - 1, y0 + panel_h - 1], outline=border_col)
    draw.text(
        (x3 + 4, y0 + panel_h + 4),
        f"3. 16x16 ({scale}x)",
        fill=text_dim,
        font=font_cap,
    )

    # Panel 4: Simulated Dark Windows Terminal Halfblock
    x4 = x3 + p3_w + gap
    draw.rectangle([x4, y0, x4 + p4_w - 1, y0 + panel_h - 1], fill=(*term_bg, 255))
    hb_img = sprite_qa.render_halfblock_sim_image(lines_32, colors_map, hb_cell_w, hb_cell_h, term_bg)
    canvas.alpha_composite(
        hb_img,
        (x4 + (p4_w - hb_img.width) // 2, y0 + (panel_h - hb_img.height) // 2),
    )
    draw.rectangle([x4, y0, x4 + p4_w - 1, y0 + panel_h - 1], outline=border_col)
    draw.text(
        (x4 + 4, y0 + panel_h + 4),
        "4. Terminal Halfblock (dark)",
        fill=text_dim,
        font=font_cap,
    )

    # Bottom Palette Swatch Strip (key + color box + hex)
    sy = y0 + panel_h + caption_h + 10
    sx = pad
    cell_step = max(52, (total_w - 2 * pad) // max(1, len(keyed_palette)))
    cell_step = min(64, cell_step)
    for key, rgb in keyed_palette:
        draw.rectangle([sx, sy, sx + cell_step - 6, sy + 22], fill=(*rgb, 255), outline=(92, 102, 128, 255))
        fg_col = (16, 18, 28, 255) if rgb_luma(rgb) > 135 else (242, 246, 255, 255)
        draw.text((sx + 6, sy + 4), f"{key}", fill=fg_col, font=font_cap)
        draw.text((sx, sy + 25), format_hex(rgb), fill=text_dim, font=font_small)
        sx += cell_step

    output_path.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(output_path, format="PNG")


# ---------------------------------------------------------------------------
# End-to-End Conversion Entrypoint
# ---------------------------------------------------------------------------


def convert_image_to_px(
    input_path: Path,
    card_id: int,
    slug: str,
    style: str,
    out_px_path: Path,
    preview_path: Optional[Path] = None,
    bg_mode: str = "auto",
    bg_color: Optional[Rgb] = None,
    bg_tol: float = 38.0,
    interior_bg: str = "auto",
    defringe: bool = True,
    margin: int = 1,
    align: str = "center",
    mode: str = "auto",
    max_colors: int = 16,
    outline: bool = False,
    outline_mode: str = "darken",
    scale: int = 8,
) -> Tuple[str, List[Tuple[str, Rgb]], List[str], List[str]]:
    """Convert an input concept image to .px v2 text, write out_px_path and optional 4-panel preview."""
    with Image.open(input_path) as src:
        orig = src.convert("RGBA")

    cleaned, _ = remove_background(
        orig,
        bg_mode=bg_mode,
        bg_color_override=bg_color,
        bg_tol=bg_tol,
        interior_bg=interior_bg,
        defringe=defringe,
    )
    cropped = tight_crop_rgba(cleaned)

    grid_32 = map_source_to_target_grid(cropped, 32, margin=margin, align=align, mode=mode)
    small_margin = 1 if margin >= 1 else 0
    grid_16 = map_source_to_target_grid(cropped, 16, margin=small_margin, align=align, mode=mode)

    pal_rgbs, idx_32, idx_16 = quantize_grids_perceptual(grid_32, grid_16, max_colors=max_colors)

    if outline:
        pal_rgbs, idx_32 = apply_exterior_outline(pal_rgbs, idx_32, outline_mode=outline_mode)
        pal_rgbs, idx_16 = apply_exterior_outline(pal_rgbs, idx_16, outline_mode=outline_mode)

    keyed_palette = assign_semantic_keys(pal_rgbs)
    keys = [k for k, _ in keyed_palette]
    lines_32 = grid_indices_to_lines(idx_32, keys)
    lines_16 = grid_indices_to_lines(idx_16, keys)

    px_text = format_px_v2(card_id, slug, style, keyed_palette, lines_32, lines_16)
    out_px_path.parent.mkdir(parents=True, exist_ok=True)
    out_px_path.write_text(px_text, encoding="utf-8")

    if preview_path is not None:
        render_four_panel_qa_png(
            preview_path,
            orig,
            card_id=card_id,
            slug=slug,
            style=style,
            keyed_palette=keyed_palette,
            lines_32=lines_32,
            lines_16=lines_16,
            mode=mode,
            scale=scale,
        )

    return px_text, keyed_palette, lines_32, lines_16


# ---------------------------------------------------------------------------
# Built-in Zero-Residue Self-Test
# ---------------------------------------------------------------------------


def _build_synthetic_character_image() -> Image.Image:
    """Create a 512x512 synthetic chibi hero on a #FF00FF chroma-key screen with soft edge & eye glints."""
    # Draw crisp 32x32 base hero then upscale 16x with a 1px chroma-blended edge to test defringing!
    base = Image.new("RGBA", (32, 32), (255, 0, 255, 255))
    d = ImageDraw.Draw(base)

    ink = (20, 22, 34, 255)
    hair_hi = (252, 232, 76, 255)
    hair_lo = (218, 168, 36, 255)
    skin = (246, 204, 168, 255)
    eye_mako = (62, 228, 188, 255)
    eye_glint = (250, 252, 255, 255)
    vest = (76, 62, 146, 255)
    vest_hi = (108, 92, 184, 255)
    steel = (176, 188, 208, 255)
    blade_hi = (242, 246, 255, 255)
    boots = (118, 56, 28, 255)

    # Spiky blonde hair silhouette
    d.polygon([(8, 10), (12, 3), (17, 6), (22, 4), (21, 11), (10, 12)], fill=hair_hi, outline=ink)
    d.rectangle([10, 10, 19, 12], fill=hair_lo)
    # Face + eyes with 1px bright glint
    d.rectangle([10, 12, 19, 18], fill=skin, outline=ink)
    d.rectangle([12, 14, 13, 16], fill=eye_mako)
    d.point((12, 14), fill=eye_glint)
    d.rectangle([16, 14, 17, 16], fill=eye_mako)
    d.point((16, 14), fill=eye_glint)
    # Torso & boots (with magenta gap between legs to test interior chroma removal!)
    d.rectangle([10, 19, 19, 25], fill=vest, outline=ink)
    d.rectangle([12, 20, 17, 23], fill=vest_hi)
    d.rectangle([11, 26, 13, 29], fill=boots, outline=ink)
    d.rectangle([16, 26, 18, 29], fill=boots, outline=ink)
    # Diagonal metallic sword on right
    d.rectangle([21, 6, 25, 21], fill=steel, outline=ink)
    d.line([(22, 7), (22, 20)], fill=blade_hi)

    # Upscale 16x to 512x512 and add realistic slight anti-aliased fringe along magenta boundary
    hi = base.resize((512, 512), Image.Resampling.NEAREST)
    # Simulate 1px AI magenta edge spill on left edge of hair
    d_hi = ImageDraw.Draw(hi)
    d_hi.line([(127, 160), (127, 220)], fill=(195, 42, 195, 255))
    return hi


def run_self_test() -> int:
    """Run full in-memory + temp-dir verification without leaving any files in the repository."""
    print("[SELF-TEST] Starting img2px.py end-to-end verification (temp dir only)...")
    repo_pal_path = sprite_qa.default_sprites_dir() / "palette.json"
    global_pal = sprite_qa.load_palette(repo_pal_path)

    with tempfile.TemporaryDirectory(prefix="qbt_img2px_test_") as tmp:
        tmp_dir = Path(tmp)
        src_png = tmp_dir / "synthetic_hero.png"
        _build_synthetic_character_image().save(src_png, format="PNG")

        # Test 1: Standard mode=auto conversion -> .px v2 + 4-panel preview
        out_px = tmp_dir / "086_cloud.px"
        out_qa = tmp_dir / "086_cloud_qa.png"
        _, keyed_pal, lines_32, lines_16 = convert_image_to_px(
            input_path=src_png,
            card_id=86,
            slug="cloud",
            style="FFRK Chibi",
            out_px_path=out_px,
            preview_path=out_qa,
            mode="auto",
            max_colors=16,
            outline=False,
        )

        # Validate via sprite_qa.py
        parsed = sprite_qa.parse_px_file(out_px, global_pal)
        if parsed.errors:
            print(f"[SELF-TEST] FAIL: sprite_qa reported errors: {parsed.errors}", file=sys.stderr)
            return 1
        if parsed.format_version != 2 or not parsed.has_inline_palette:
            print("[SELF-TEST] FAIL: expected .px v2 with inline ---palette---", file=sys.stderr)
            return 1
        if parsed.large_size != 32 or parsed.small_size != 16:
            print("[SELF-TEST] FAIL: expected 32x32 and 16x16 grids", file=sys.stderr)
            return 1
        if len(parsed.colors_used) > 16:
            print(f"[SELF-TEST] FAIL: exceeded 16 colors ({len(parsed.colors_used)})", file=sys.stderr)
            return 1

        # Verify no magenta chroma key leaked into the palette!
        for k, rgb in keyed_pal:
            if weighted_rgb_dist(rgb, (255, 0, 255)) < 60.0:
                print(
                    f"[SELF-TEST] FAIL: chroma-key magenta leaked into palette key {k}={rgb}",
                    file=sys.stderr,
                )
                return 1

        # Verify 4-panel QA PNG is valid
        with Image.open(out_qa) as qa_img:
            qa_w, qa_h = qa_img.size
            if qa_w < 800 or qa_h < 300:
                print(f"[SELF-TEST] FAIL: unexpected 4-panel PNG size {qa_w}x{qa_h}", file=sys.stderr)
                return 1

        # Test 2: --outline mode must NOT modify interior pixels (4-neighbors all opaque)
        out_px_ol = tmp_dir / "086_cloud_ol.px"
        _, _, ol_32, ol_16 = convert_image_to_px(
            input_path=src_png,
            card_id=86,
            slug="cloud",
            style="FFRK Chibi",
            out_px_path=out_px_ol,
            preview_path=None,
            mode="auto",
            max_colors=16,
            outline=True,
            outline_mode="darken",
        )
        # Check every strictly interior pixel in 32x32 remained identical between outline=False and outline=True
        for y in range(1, 31):
            for x in range(1, 31):
                if (
                    lines_32[y][x] != TRANSPARENT_KEY
                    and lines_32[y - 1][x] != TRANSPARENT_KEY
                    and lines_32[y + 1][x] != TRANSPARENT_KEY
                    and lines_32[y][x - 1] != TRANSPARENT_KEY
                    and lines_32[y][x + 1] != TRANSPARENT_KEY
                ):
                    if ol_32[y][x] != lines_32[y][x]:
                        print(
                            f"[SELF-TEST] FAIL: --outline modified interior pixel ({x},{y})!",
                            file=sys.stderr,
                        )
                        return 1

        # Test 3: sprite_qa --sheet-out works cleanly on v2 sprite
        sheet_png = tmp_dir / "sheet_v2.png"
        sprite_qa.export_hd_sheet_png(sheet_png, [parsed], global_pal, scale=8)
        with Image.open(sheet_png) as sh_img:
            sh_w, sh_h = sh_img.size

        print(
            f"[SELF-TEST] PASS: .px v2 generated ({len(keyed_pal)}/16 colors, "
            f"cov32={parsed.coverage_large*100:.1f}%, cov16={parsed.coverage_small*100:.1f}%)"
        )
        print(
            f"[SELF-TEST] PASS: chroma-key + fringe cleaned, --outline interior guard verified, "
            f"4-panel QA PNG ({qa_w}x{qa_h}) & HD sheet PNG ({sh_w}x{sh_h}) verified."
        )
    return 0


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def build_arg_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Convert an original pixel-style concept image (PNG/JPG) into a .px v2 sprite + 4-panel QA PNG."
    )
    parser.add_argument(
        "input",
        nargs="?",
        type=Path,
        help="Input concept image path (PNG/JPG, solid chroma-key or transparent background)",
    )
    parser.add_argument("--id", type=int, dest="card_id", help="Card ID (e.g. 86 or 1961)")
    parser.add_argument("--slug", type=str, help="Card slug in snake_case (e.g. cloud)")
    parser.add_argument(
        "--style",
        type=str,
        default="FFRK Chibi",
        help="Sprite style tag (default: 'FFRK Chibi')",
    )
    parser.add_argument(
        "--out",
        type=Path,
        help="Output .px path (default: assets/sprites/cards/{id:03d}_{slug}.px or token_{id}_{slug}.px)",
    )
    parser.add_argument(
        "--preview",
        type=Path,
        help="Output 4-panel HD QA PNG path (default: target/art_preview/<stem>_qa.png)",
    )
    parser.add_argument(
        "--no-preview",
        action="store_true",
        help="Disable writing the 4-panel HD QA PNG",
    )
    parser.add_argument(
        "--bg-mode",
        choices=("auto", "alpha", "flood"),
        default="auto",
        help="Background removal strategy (default: auto)",
    )
    parser.add_argument(
        "--bg-color",
        type=str,
        help="Optional explicit chroma-key background hex color (e.g. #FF00FF or #00FF00)",
    )
    parser.add_argument(
        "--bg-tol",
        type=float,
        default=38.0,
        help="Color distance tolerance for background flood-fill (default: 38.0)",
    )
    parser.add_argument(
        "--interior-bg",
        choices=("auto", "on", "off"),
        default="auto",
        help="Remove enclosed chroma-key holes like gaps between legs (default: auto)",
    )
    parser.add_argument(
        "--no-defringe",
        action="store_true",
        help="Disable 1px anti-aliased halo / chroma-spill cleanup",
    )
    parser.add_argument(
        "--margin",
        type=int,
        default=1,
        help="Breathing margin in pixels for 32x32 canvas (default: 1)",
    )
    parser.add_argument(
        "--align",
        choices=("center", "bottom"),
        default="center",
        help="Vertical alignment inside square canvas (default: center)",
    )
    parser.add_argument(
        "--mode",
        choices=("auto", "nearest", "box", "dominant"),
        default="auto",
        help="Crisp resampling mode to 32x32 & 16x16 (default: auto)",
    )
    parser.add_argument(
        "--colors",
        type=int,
        default=16,
        help="Target maximum palette colors (2..16, default: 16)",
    )
    parser.add_argument(
        "--outline",
        action="store_true",
        help="Ensure crisp dark silhouette outline strictly on exterior boundary pixels ONLY",
    )
    parser.add_argument(
        "--outline-mode",
        choices=("darken", "wrap"),
        default="darken",
        help="Exterior outline strategy when --outline is set (default: darken)",
    )
    parser.add_argument(
        "--scale",
        type=int,
        default=8,
        help="Integer pixel scale for 4-panel preview PNG (default: 8)",
    )
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="Run built-in synthetic conversion & sprite_qa verification in a temporary directory",
    )
    return parser


def main(argv: Optional[Sequence[str]] = None) -> int:
    sprite_qa.configure_terminal_io()
    parser = build_arg_parser()
    args = parser.parse_args(argv)

    if args.self_test:
        return run_self_test()

    if args.input is None:
        parser.error("Input image path is required unless --self-test is specified.")
    if args.card_id is None:
        parser.error("--id is required.")
    if not args.slug:
        parser.error("--slug is required.")
    if not args.input.is_file():
        print(f"ERROR: Input image not found: {args.input}", file=sys.stderr)
        return 1

    root = sprite_qa.repo_root()
    if args.out is not None:
        out_px = args.out
    else:
        fname = (
            f"token_{args.card_id}_{args.slug}.px"
            if args.card_id >= 1000
            else f"{args.card_id:03d}_{args.slug}.px"
        )
        out_px = root / "assets" / "sprites" / "cards" / fname

    if args.no_preview:
        preview_path = None
    elif args.preview is not None:
        preview_path = args.preview
    else:
        preview_path = root / "target" / "art_preview" / f"{out_px.stem}_qa.png"

    bg_rgb = parse_hex_color(args.bg_color) if args.bg_color else None

    _, keyed_palette, _, _ = convert_image_to_px(
        input_path=args.input,
        card_id=args.card_id,
        slug=args.slug,
        style=args.style,
        out_px_path=out_px,
        preview_path=preview_path,
        bg_mode=args.bg_mode,
        bg_color=bg_rgb,
        bg_tol=args.bg_tol,
        interior_bg=args.interior_bg,
        defringe=not args.no_defringe,
        margin=args.margin,
        align=args.align,
        mode=args.mode,
        max_colors=args.colors,
        outline=args.outline,
        outline_mode=args.outline_mode,
        scale=args.scale,
    )

    # Immediately validate written .px via sprite_qa.py
    global_pal = sprite_qa.load_palette(sprite_qa.default_sprites_dir() / "palette.json")
    checked = sprite_qa.parse_px_file(out_px, global_pal)
    print(
        f"[IMG2PX] Wrote {out_px} (v2 · 32x32/16x16 · {len(keyed_palette)}/16 colors · "
        f"cov32={checked.coverage_large*100:.1f}% · cov16={checked.coverage_small*100:.1f}%)"
    )
    if preview_path is not None:
        print(f"[IMG2PX] Wrote 4-panel QA preview: {preview_path}")

    if checked.errors:
        print("[IMG2PX] QA VALIDATION FAILED:", file=sys.stderr)
        for err in checked.errors:
            print(f"  ERROR: {err}", file=sys.stderr)
        return 1
    for warn in checked.warnings:
        print(f"  WARN : {warn}")
    print("[IMG2PX] QA PASS (0 errors).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
