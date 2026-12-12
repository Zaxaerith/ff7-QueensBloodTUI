#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""QA validator, Windows Terminal ANSI Halfblock previewer, and HD comparison PNG sheet exporter
for Queen's Blood TUI (.px v1 and .px v2) pixel sprite assets (Contract 2 v2).

Supports:
  - .px v1: 24x24 + 12x12 grids, global assets/sprites/palette.json, max 12 colors/card.
  - .px v2: 32x32 + 16x16 grids, optional inline ---palette--- (KEY=#RRGGBB), max 16 colors/card.
  - --check / --strict: Full Contract 2 validation across all cards/*.px (zero third-party deps).
  - --terminal [ID...]: 24-bit ANSI Halfblock preview in Windows Terminal (v1 & v2 aware).
  - --sheet-out <png> --ids <id1,id2,...> [--refs-dir target/art_refs]: 5-column HD "Mirror of Truth"
    comparison sheet PNG (RB Official | FFRK/FF Pixel Ref | Ours 32x32 | Ours 16x16 | Terminal Halfblock).
"""

from __future__ import annotations

import argparse
import ctypes
import json
import os
import re
import struct
import sys
import zlib
from dataclasses import dataclass, field
from pathlib import Path
from typing import Dict, List, Optional, Sequence, Set, Tuple

try:
    from PIL import Image, ImageDraw, ImageFont

    HAS_PIL = True
except ImportError:
    HAS_PIL = False

SPDX_LINE = "# SPDX-License-Identifier: GPL-3.0-only"
MAX_PALETTE_COLORS = 64
MAX_COLORS_PER_CARD_V1 = 12
MAX_COLORS_PER_CARD_V2 = 16
TRANSPARENT_KEY = "."
SLUG_RE = re.compile(r"^[a-z0-9]+(?:_[a-z0-9]+)*$")
HEX_COLOR_RE = re.compile(r"^#([0-9A-Fa-f]{6})$")

Rgb = Tuple[int, int, int]
Rgba = Tuple[int, int, int, int]

BG_PRESETS: Dict[str, Optional[Rgb]] = {
    "subtle": (24, 28, 40),
    "transparent": None,
    "ff7": (14, 24, 62),
    "mako": (12, 26, 28),
}


@dataclass
class Palette:
    colors: Dict[str, Optional[Rgb]]
    descriptions: Dict[str, str]
    errors: List[str] = field(default_factory=list)


@dataclass
class SpriteAsset:
    path: Path
    card_id: Optional[int] = None
    slug: str = ""
    style: str = ""
    format_version: int = 1
    has_inline_palette: bool = False
    inline_palette: Dict[str, Optional[Rgb]] = field(default_factory=dict)
    large_size: int = 24
    small_size: int = 12
    art_large: List[str] = field(default_factory=list)
    art_small: List[str] = field(default_factory=list)
    errors: List[str] = field(default_factory=list)
    warnings: List[str] = field(default_factory=list)

    # Backwards-compatible aliases for callers expecting art_24 / art_12
    @property
    def art_24(self) -> List[str]:
        return self.art_large

    @property
    def art_12(self) -> List[str]:
        return self.art_small

    @property
    def max_colors_allowed(self) -> int:
        return MAX_COLORS_PER_CARD_V2 if self.format_version >= 2 else MAX_COLORS_PER_CARD_V1

    def effective_colors(self, global_palette: Palette) -> Dict[str, Optional[Rgb]]:
        if self.has_inline_palette:
            merged: Dict[str, Optional[Rgb]] = {TRANSPARENT_KEY: None}
            merged.update(self.inline_palette)
            return merged
        return global_palette.colors

    @property
    def colors_large(self) -> Set[str]:
        return {ch for row in self.art_large for ch in row if ch != TRANSPARENT_KEY}

    @property
    def colors_small(self) -> Set[str]:
        return {ch for row in self.art_small for ch in row if ch != TRANSPARENT_KEY}

    @property
    def colors_used(self) -> Set[str]:
        return self.colors_large | self.colors_small

    @property
    def coverage_large(self) -> float:
        total = sum(len(r) for r in self.art_large)
        if total == 0:
            return 0.0
        opaque = sum(1 for r in self.art_large for ch in r if ch != TRANSPARENT_KEY)
        return opaque / total

    @property
    def coverage_small(self) -> float:
        total = sum(len(r) for r in self.art_small)
        if total == 0:
            return 0.0
        opaque = sum(1 for r in self.art_small for ch in r if ch != TRANSPARENT_KEY)
        return opaque / total

    @property
    def coverage_24(self) -> float:
        return self.coverage_large

    @property
    def coverage_12(self) -> float:
        return self.coverage_small


def configure_terminal_io() -> None:
    """Ensure UTF-8 output and ANSI VT processing on Windows consoles."""
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    if hasattr(sys.stderr, "reconfigure"):
        sys.stderr.reconfigure(encoding="utf-8", errors="replace")
    if os.name == "nt":
        try:
            kernel32 = ctypes.windll.kernel32
            handle = kernel32.GetStdHandle(-11)  # STD_OUTPUT_HANDLE
            mode = ctypes.c_ulong()
            if kernel32.GetConsoleMode(handle, ctypes.byref(mode)):
                # ENABLE_VIRTUAL_TERMINAL_PROCESSING = 0x0004
                kernel32.SetConsoleMode(handle, mode.value | 0x0004)
        except Exception:
            pass


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def default_sprites_dir() -> Path:
    return repo_root() / "assets" / "sprites"


def default_refs_dir() -> Path:
    return repo_root() / "target" / "art_refs"


REF_IMAGE_EXTS = (".png", ".jpg", ".jpeg", ".webp")


def find_ref_image(sub_dir: Path, card_id: Optional[int], slug: str) -> Optional[Path]:
    """Locate a reference image in rb_cards/ or ffrk_sprites/ by exact stem or card ID prefix."""
    if not sub_dir.is_dir() or card_id is None:
        return None

    stems: List[str] = []
    if card_id >= 1000:
        if slug:
            stems.append(f"token_{card_id}_{slug}")
            stems.append(f"{card_id}_{slug}")
        stems.append(f"token_{card_id}")
    else:
        if slug:
            stems.append(f"{card_id:03d}_{slug}")
            stems.append(f"{card_id}_{slug}")
        stems.append(f"{card_id:03d}")

    for stem in stems:
        for ext in REF_IMAGE_EXTS:
            cand = sub_dir / f"{stem}{ext}"
            if cand.is_file():
                return cand

    # Fallback prefix scan (e.g. slightly differing slug in ref folder)
    prefix = f"token_{card_id}_" if card_id >= 1000 else f"{card_id:03d}_"
    for cand in sorted(sub_dir.iterdir(), key=lambda p: p.name):
        if cand.is_file() and cand.suffix.lower() in REF_IMAGE_EXTS and cand.name.lower().startswith(prefix):
            return cand
    return None


def _extract_primary_pixel_sprite(img: "Image.Image") -> "Image.Image":
    """Prepare an FFRK/FF pixel reference: isolate top-left frame if it is a large multi-frame sheet,
    then tight-crop transparent borders for crisp nearest-neighbor zoom.
    """
    rgba = img.convert("RGBA")
    w, h = rgba.size
    alpha = rgba.getchannel("A")
    bbox = alpha.getbbox()
    if bbox is None:
        return rgba

    # Heuristic: if image is a large multi-frame sheet (> 280px wide or tall), try splitting on empty bands
    if w > 280 or h > 280:
        cropped = rgba.crop(bbox)
        cw, ch = cropped.size
        c_alpha = cropped.getchannel("A")
        # Scan rows/cols for first completely transparent band after initial non-empty span
        px = c_alpha.load()
        first_row_end = ch
        saw_ink = False
        for y in range(ch):
            row_has_ink = any(px[x, y] > 16 for x in range(cw))
            if row_has_ink:
                saw_ink = True
            elif saw_ink and y >= 16:
                first_row_end = y
                break
        band = cropped.crop((0, 0, cw, first_row_end))
        bw, bh = band.size
        b_px = band.getchannel("A").load()
        first_col_end = bw
        saw_ink = False
        for x in range(bw):
            col_has_ink = any(b_px[x, y] > 16 for y in range(bh))
            if col_has_ink:
                saw_ink = True
            elif saw_ink and x >= 16:
                first_col_end = x
                break
        if first_col_end < bw or first_row_end < ch:
            cell = band.crop((0, 0, first_col_end, bh))
            cell_bbox = cell.getchannel("A").getbbox()
            if cell_bbox is not None:
                return cell.crop(cell_bbox)
        return cropped

    return rgba.crop(bbox)


def _fit_image_in_box(
    img: "Image.Image",
    box_w: int,
    box_h: int,
    padding: int = 8,
    pixel_art: bool = False,
) -> "Image.Image":
    """Resize image preserving aspect ratio to fit inside (box_w - 2*padding, box_h - 2*padding)."""
    rgba = img.convert("RGBA")
    iw, ih = rgba.size
    max_w = max(1, box_w - 2 * padding)
    max_h = max(1, box_h - 2 * padding)
    ratio = min(max_w / iw, max_h / ih)
    if pixel_art and ratio >= 1.0:
        # Prefer crisp integer nearest scaling when upscaling pixel art if it fills nicely (>= 55% of box)
        int_scale = int(ratio)
        if int_scale >= 1 and (iw * int_scale >= max_w * 0.55 or ih * int_scale >= max_h * 0.55):
            nw, nh = iw * int_scale, ih * int_scale
        else:
            nw, nh = max(1, round(iw * ratio)), max(1, round(ih * ratio))
        return rgba.resize((nw, nh), Image.Resampling.NEAREST)
    nw, nh = max(1, round(iw * ratio)), max(1, round(ih * ratio))
    resample = Image.Resampling.NEAREST if pixel_art else Image.Resampling.LANCZOS
    return rgba.resize((nw, nh), resample)


def _draw_centered_placeholder(
    draw: "ImageDraw.ImageDraw",
    x: int,
    y: int,
    w: int,
    h: int,
    label: str,
    font,
    fill_rgb: Rgb = (34, 39, 52),
    border_rgb: Rgb = (58, 68, 92),
    text_rgb: Rgb = (130, 142, 168),
) -> None:
    draw.rectangle([x, y, x + w - 1, y + h - 1], fill=(*fill_rgb, 255), outline=(*border_rgb, 255))
    # Subtle diagonal cross hair
    draw.line([(x + 12, y + 12), (x + w - 13, y + h - 13)], fill=(44, 50, 66, 255), width=1)
    draw.line([(x + w - 13, y + 12), (x + 12, y + h - 13)], fill=(44, 50, 66, 255), width=1)
    bbox = draw.textbbox((0, 0), label, font=font)
    tw = bbox[2] - bbox[0]
    th = bbox[3] - bbox[1]
    tx = x + (w - tw) // 2
    ty = y + (h - th) // 2
    draw.rectangle([tx - 8, ty - 4, tx + tw + 8, ty + th + 4], fill=(*fill_rgb, 255))
    draw.text((tx, ty), label, fill=(*text_rgb, 255), font=font)


def load_card_names(root: Optional[Path] = None) -> Dict[int, Tuple[str, str]]:
    """Load optional (en_name, zh_name) mapping from assets/i18n for sheet labels."""
    base = root if root is not None else repo_root()
    i18n_dir = base / "assets" / "i18n"
    en_map: Dict[str, str] = {}
    zh_map: Dict[str, str] = {}
    en_path = i18n_dir / "cards.en.json"
    zh_path = i18n_dir / "cards.zh-CN.json"
    try:
        if en_path.is_file():
            en_map = json.loads(en_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        pass
    try:
        if zh_path.is_file():
            zh_map = json.loads(zh_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        pass
    out: Dict[int, Tuple[str, str]] = {}
    all_keys = set(en_map.keys()) | set(zh_map.keys())
    for k in all_keys:
        if k.isdigit():
            out[int(k)] = (en_map.get(k, ""), zh_map.get(k, ""))
    return out


def load_palette(palette_path: Path) -> Palette:
    errors: List[str] = []
    colors: Dict[str, Optional[Rgb]] = {}
    descriptions: Dict[str, str] = {}

    if not palette_path.is_file():
        return Palette(colors, descriptions, [f"Missing palette file: {palette_path}"])

    try:
        raw = json.loads(palette_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        return Palette(colors, descriptions, [f"Failed to parse {palette_path}: {exc}"])

    if not isinstance(raw, dict):
        return Palette(colors, descriptions, ["palette.json root must be a JSON object"])

    spdx = raw.get("spdx_license_identifier")
    if spdx != "GPL-3.0-only":
        errors.append(
            f"palette.json missing or invalid spdx_license_identifier (expected 'GPL-3.0-only', got {spdx!r})"
        )

    raw_colors = raw.get("colors")
    if not isinstance(raw_colors, dict):
        errors.append("palette.json must contain a 'colors' object mapping char -> [R, G, B] | null")
        return Palette(colors, descriptions, errors)

    raw_desc = raw.get("descriptions", {})
    if isinstance(raw_desc, dict):
        for k, v in raw_desc.items():
            if isinstance(k, str) and isinstance(v, str):
                descriptions[k] = v

    if len(raw_colors) > MAX_PALETTE_COLORS:
        errors.append(
            f"palette.json has {len(raw_colors)} entries, exceeding max {MAX_PALETTE_COLORS}"
        )

    if TRANSPARENT_KEY not in raw_colors:
        errors.append(f"palette.json must define transparent key '{TRANSPARENT_KEY}': null")

    for key, val in raw_colors.items():
        if not isinstance(key, str) or len(key) != 1 or not (33 <= ord(key) <= 126):
            errors.append(f"Invalid palette key {key!r}: must be a single printable ASCII char")
            continue
        if key == TRANSPARENT_KEY:
            if val is not None:
                errors.append(f"Transparent key '{TRANSPARENT_KEY}' must map to null, got {val!r}")
            colors[key] = None
            continue
        if (
            not isinstance(val, list)
            or len(val) != 3
            or any(isinstance(c, bool) or not isinstance(c, int) or not (0 <= c <= 255) for c in val)
        ):
            errors.append(f"Palette key '{key}' must map to [R, G, B] ints in 0..255, got {val!r}")
            continue
        colors[key] = (val[0], val[1], val[2])

    return Palette(colors=colors, descriptions=descriptions, errors=errors)


def parse_hex_rgb(text: str) -> Optional[Rgb]:
    m = HEX_COLOR_RE.match(text.strip())
    if not m:
        return None
    h = m.group(1)
    return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16))


def parse_px_file(path: Path, palette: Palette) -> SpriteAsset:
    sprite = SpriteAsset(path=path)
    try:
        raw_lines = path.read_text(encoding="utf-8").splitlines()
    except OSError as exc:
        sprite.errors.append(f"Failed to read file: {exc}")
        return sprite

    if not raw_lines:
        sprite.errors.append("Empty .px file")
        return sprite

    if raw_lines[0].strip() != SPDX_LINE:
        sprite.errors.append(f"Line 1 must be '{SPDX_LINE}', got {raw_lines[0]!r}")

    meta: Dict[str, str] = {}
    section = "header"
    seen_sections: Set[str] = set()
    large_tag: Optional[str] = None
    small_tag: Optional[str] = None

    for lineno, line in enumerate(raw_lines[1:], start=2):
        stripped = line.strip()
        if stripped == "---palette---":
            if section != "header" or "palette" in seen_sections:
                sprite.errors.append(f"Line {lineno}: unexpected '---palette---' marker")
            seen_sections.add("palette")
            sprite.has_inline_palette = True
            section = "palette"
            continue
        if stripped in ("---24x24---", "---32x32---"):
            if section not in ("header", "palette") or large_tag is not None:
                sprite.errors.append(f"Line {lineno}: unexpected '{stripped}' marker")
            large_tag = stripped
            sprite.large_size = 32 if stripped == "---32x32---" else 24
            seen_sections.add("large")
            section = "large"
            continue
        if stripped in ("---12x12---", "---16x16---"):
            if section != "large" or small_tag is not None:
                sprite.errors.append(f"Line {lineno}: unexpected '{stripped}' marker")
            small_tag = stripped
            sprite.small_size = 16 if stripped == "---16x16---" else 12
            seen_sections.add("small")
            section = "small"
            continue

        if section == "header":
            if not stripped or stripped.startswith("#"):
                continue
            if ":" not in line:
                sprite.errors.append(f"Line {lineno}: invalid header line {line!r}")
                continue
            k, v = line.split(":", 1)
            k = k.strip()
            v = v.strip()
            if k in meta:
                sprite.errors.append(f"Line {lineno}: duplicate metadata key '{k}'")
            meta[k] = v
        elif section == "palette":
            if not stripped or stripped.startswith("#"):
                continue
            if "=" not in stripped:
                sprite.errors.append(
                    f"Line {lineno}: invalid ---palette--- entry {line!r} (expected KEY=#RRGGBB)"
                )
                continue
            pkey, pval = stripped.split("=", 1)
            pkey = pkey.strip()
            # Allow optional trailing inline comment after whitespace `# ...`
            pval_clean = pval.strip().split()[0] if pval.strip() else ""
            if len(pkey) != 1 or not (33 <= ord(pkey) <= 126):
                sprite.errors.append(
                    f"Line {lineno}: invalid palette key {pkey!r} (must be single printable ASCII char)"
                )
                continue
            if pkey == TRANSPARENT_KEY:
                sprite.errors.append(
                    f"Line {lineno}: '.' is reserved for transparent and must not be redefined"
                )
                continue
            rgb = parse_hex_rgb(pval_clean)
            if rgb is None:
                sprite.errors.append(
                    f"Line {lineno}: invalid hex color {pval_clean!r} for key '{pkey}' (expected #RRGGBB)"
                )
                continue
            if pkey in sprite.inline_palette:
                sprite.errors.append(f"Line {lineno}: duplicate inline palette key '{pkey}'")
                continue
            sprite.inline_palette[pkey] = rgb
        elif section == "large":
            sprite.art_large.append(line)
        elif section == "small":
            sprite.art_small.append(line)

    # Determine format version & validate section pairing
    if large_tag is None:
        sprite.errors.append("Missing large sprite section ('---32x32---' or '---24x24---')")
    if small_tag is None:
        sprite.errors.append("Missing small sprite section ('---16x16---' or '---12x12---')")

    if large_tag == "---32x32---" and small_tag == "---12x12---":
        sprite.errors.append("Mismatched grid sizes: '---32x32---' must pair with '---16x16---'")
    elif large_tag == "---24x24---" and small_tag == "---16x16---":
        sprite.errors.append("Mismatched grid sizes: '---24x24---' must pair with '---12x12---'")

    if sprite.has_inline_palette or sprite.large_size == 32 or sprite.small_size == 16:
        sprite.format_version = 2
    else:
        sprite.format_version = 1

    if sprite.has_inline_palette:
        if not sprite.inline_palette:
            sprite.errors.append("Section ---palette--- is present but defines 0 colors")
        elif len(sprite.inline_palette) > MAX_COLORS_PER_CARD_V2:
            sprite.errors.append(
                f"Section ---palette--- defines {len(sprite.inline_palette)} colors "
                f"(max {MAX_COLORS_PER_CARD_V2})"
            )

    # Validate required metadata
    for req in ("id", "slug", "style"):
        if req not in meta or not meta[req]:
            sprite.errors.append(f"Missing required header field '{req}'")

    if "id" in meta and meta["id"]:
        try:
            cid = int(meta["id"])
            if cid <= 0:
                sprite.errors.append(f"Header 'id' must be a positive integer, got {cid}")
            else:
                sprite.card_id = cid
        except ValueError:
            sprite.errors.append(f"Header 'id' must be an integer, got {meta['id']!r}")

    if "slug" in meta and meta["slug"]:
        sprite.slug = meta["slug"]
        if not SLUG_RE.match(sprite.slug):
            sprite.errors.append(
                f"Header 'slug' must be lowercase snake_case, got {sprite.slug!r}"
            )

    if "style" in meta and meta["style"]:
        sprite.style = meta["style"]

    # Validate Contract 2 filename convention
    if sprite.card_id is not None and sprite.slug:
        expected_name = (
            f"token_{sprite.card_id}_{sprite.slug}.px"
            if sprite.card_id >= 1000
            else f"{sprite.card_id:03d}_{sprite.slug}.px"
        )
        if path.name != expected_name:
            sprite.errors.append(
                f"Filename '{path.name}' does not match Contract 2 expected '{expected_name}'"
            )

    # Validate exact grid dimensions & palette keys
    active_colors = sprite.effective_colors(palette)
    large_label = f"{sprite.large_size}x{sprite.large_size}"
    small_label = f"{sprite.small_size}x{sprite.small_size}"
    _validate_grid(
        sprite, large_label, sprite.art_large, sprite.large_size, sprite.large_size, active_colors
    )
    _validate_grid(
        sprite, small_label, sprite.art_small, sprite.small_size, sprite.small_size, active_colors
    )

    # Validate effective color count (v1 <= 12, v2 <= 16)
    used = sprite.colors_used
    max_allowed = sprite.max_colors_allowed
    if len(used) > max_allowed:
        sprite.errors.append(
            f"Uses {len(used)} colors (max {max_allowed} for .px v{sprite.format_version}): {sorted(used)}"
        )

    # Validate non-empty & non-baked-background coverage
    if sprite.art_large:
        cov_l = sprite.coverage_large
        if cov_l == 0.0:
            sprite.errors.append(f"{large_label} sprite is completely transparent (0% coverage)")
        elif cov_l == 1.0:
            sprite.errors.append(
                f"{large_label} sprite is 100% opaque (must use transparent '.' background)"
            )
        elif cov_l < 0.08 or cov_l > 0.94:
            sprite.warnings.append(
                f"{large_label} coverage {cov_l * 100:.1f}% is outside typical 8%..94%"
            )

    if sprite.art_small:
        cov_s = sprite.coverage_small
        if cov_s == 0.0:
            sprite.errors.append(f"{small_label} sprite is completely transparent (0% coverage)")
        elif cov_s == 1.0:
            sprite.errors.append(
                f"{small_label} sprite is 100% opaque (must use transparent '.' background)"
            )
        elif cov_s < 0.08 or cov_s > 0.94:
            sprite.warnings.append(
                f"{small_label} coverage {cov_s * 100:.1f}% is outside typical 8%..94%"
            )

    return sprite


def _validate_grid(
    sprite: SpriteAsset,
    label: str,
    rows: List[str],
    expected_h: int,
    expected_w: int,
    active_colors: Dict[str, Optional[Rgb]],
) -> None:
    if len(rows) != expected_h:
        sprite.errors.append(f"Section ---{label}--- has {len(rows)} rows, expected {expected_h}")
    invalid_keys: Set[str] = set()
    for idx, row in enumerate(rows, start=1):
        if len(row) != expected_w:
            sprite.errors.append(
                f"Section ---{label}--- row {idx} has width {len(row)}, expected {expected_w}"
            )
        for ch in row:
            if ch != TRANSPARENT_KEY and ch not in active_colors:
                invalid_keys.add(ch)
    if invalid_keys:
        src = "inline ---palette---" if sprite.has_inline_palette else "palette.json"
        sprite.errors.append(
            f"Section ---{label}--- contains unknown keys not in {src}: {sorted(invalid_keys)}"
        )


def load_all_sprites(sprites_dir: Path, palette: Palette) -> Tuple[List[SpriteAsset], List[str]]:
    cards_dir = sprites_dir / "cards"
    global_errors: List[str] = []
    if not cards_dir.is_dir():
        return [], [f"Missing cards directory: {cards_dir}"]

    px_files = sorted(cards_dir.glob("*.px"))
    if not px_files:
        return [], [f"No .px files found in {cards_dir}"]

    sprites = [parse_px_file(p, palette) for p in px_files]

    seen_ids: Dict[int, Path] = {}
    seen_slugs: Dict[str, Path] = {}
    for sp in sprites:
        if sp.card_id is not None:
            if sp.card_id in seen_ids:
                msg = (
                    f"Duplicate card id {sp.card_id}: "
                    f"{seen_ids[sp.card_id].name} and {sp.path.name}"
                )
                global_errors.append(msg)
                sp.errors.append(msg)
            else:
                seen_ids[sp.card_id] = sp.path
        if sp.slug:
            if sp.slug in seen_slugs:
                msg = (
                    f"Duplicate slug '{sp.slug}': "
                    f"{seen_slugs[sp.slug].name} and {sp.path.name}"
                )
                global_errors.append(msg)
                sp.errors.append(msg)
            else:
                seen_slugs[sp.slug] = sp.path

    sprites.sort(key=lambda s: (s.card_id if s.card_id is not None else 999999, s.path.name))
    return sprites, global_errors


def render_halfblock_lines(
    rows: Sequence[str],
    colors: Dict[str, Optional[Rgb]],
    bg_rgb: Optional[Rgb],
) -> List[str]:
    """Render a pixel matrix as 24-bit ANSI Halfblock lines (2 pixel rows -> 1 terminal row)."""
    height = len(rows)
    width = len(rows[0]) if height > 0 else 0
    lines: List[str] = []

    for y in range(0, height, 2):
        top_row = rows[y]
        bot_row = rows[y + 1] if y + 1 < height else TRANSPARENT_KEY * width
        buf: List[str] = []
        for x in range(width):
            t_col = colors.get(top_row[x])
            b_col = colors.get(bot_row[x])

            if t_col is None and b_col is None:
                if bg_rgb is None:
                    buf.append("\x1b[0m ")
                else:
                    buf.append(f"\x1b[48;2;{bg_rgb[0]};{bg_rgb[1]};{bg_rgb[2]}m ")
            elif t_col is not None and b_col is None:
                if bg_rgb is None:
                    buf.append(f"\x1b[49;38;2;{t_col[0]};{t_col[1]};{t_col[2]}m▀")
                else:
                    buf.append(
                        f"\x1b[38;2;{t_col[0]};{t_col[1]};{t_col[2]};"
                        f"48;2;{bg_rgb[0]};{bg_rgb[1]};{bg_rgb[2]}m▀"
                    )
            elif t_col is None and b_col is not None:
                if bg_rgb is None:
                    buf.append(f"\x1b[49;38;2;{b_col[0]};{b_col[1]};{b_col[2]}m▄")
                else:
                    buf.append(
                        f"\x1b[38;2;{b_col[0]};{b_col[1]};{b_col[2]};"
                        f"48;2;{bg_rgb[0]};{bg_rgb[1]};{bg_rgb[2]}m▄"
                    )
            else:
                buf.append(
                    f"\x1b[38;2;{t_col[0]};{t_col[1]};{t_col[2]};"
                    f"48;2;{b_col[0]};{b_col[1]};{b_col[2]}m▀"
                )
        buf.append("\x1b[0m")
        lines.append("".join(buf))
    return lines


def print_terminal_preview(
    sprites: Sequence[SpriteAsset],
    global_palette: Palette,
    bg_mode: str,
) -> None:
    bg_rgb = BG_PRESETS[bg_mode]
    for sp in sprites:
        colors = sp.effective_colors(global_palette)
        id_str = (
            f"#{sp.card_id:03d}"
            if sp.card_id is not None and sp.card_id < 1000
            else f"#{sp.card_id}"
        )
        ver_str = f"v{sp.format_version}"
        title = (
            f" {id_str} {sp.slug} [{sp.style} · {ver_str}] · "
            f"{len(sp.colors_used)}/{sp.max_colors_allowed} colors · bg={bg_mode} "
        )
        keys_label = f"Palette ({len(sp.colors_used)}): "
        visible_swatch_len = len(keys_label) + max(0, len(sp.colors_used) * 2 - 1)

        left_w = sp.large_size
        right_w = max(16, sp.small_size + 4)
        total_rows = max(sp.large_size // 2, sp.small_size // 2 + 4)
        inner_w = max(left_w + right_w, len(title), visible_swatch_len)
        print(f"┌─{title}{'─' * (inner_w - len(title))}─┐")

        hb_large = render_halfblock_lines(sp.art_large, colors, bg_rgb)
        hb_small = render_halfblock_lines(sp.art_small, colors, bg_rgb)

        swatch_parts: List[str] = []
        for k in sorted(sp.colors_used):
            rgb = colors.get(k)
            if rgb is not None:
                luma = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]
                fg = "16;18;28" if luma > 135 else "242;246;255"
                swatch_parts.append(f"\x1b[38;2;{fg};48;2;{rgb[0]};{rgb[1]};{rgb[2]}m{k}\x1b[0m")
        swatch_line = " ".join(swatch_parts)

        small_rows_n = len(hb_small)
        small_start = 2
        small_end = small_start + small_rows_n - 1
        cov_l_row = small_end + 2
        cov_s_row = small_end + 3

        for row_idx in range(total_rows):
            left = hb_large[row_idx] if row_idx < len(hb_large) else " " * left_w
            if row_idx == 1:
                right = f"  {sp.small_size}x{sp.small_size} Board".ljust(right_w)
            elif small_start <= row_idx <= small_end:
                right = f"  {hb_small[row_idx - small_start]}" + " " * (right_w - 2 - sp.small_size)
            elif row_idx == cov_l_row:
                right = f"  {sp.large_size}: {sp.coverage_large * 100:4.1f}%".ljust(right_w)
            elif row_idx == cov_s_row:
                right = f"  {sp.small_size}: {sp.coverage_small * 100:4.1f}%".ljust(right_w)
            else:
                right = " " * right_w
            pad = " " * (inner_w - left_w - right_w)
            print(f"│ {left}{right}{pad} │")

        tail_pad = " " * (inner_w - visible_swatch_len)
        print(f"│ {keys_label}{swatch_line}{tail_pad} │")
        print(f"└{'─' * (inner_w + 2)}┘")


def print_palette_table(palette: Palette) -> None:
    opaque_count = sum(1 for v in palette.colors.values() if v is not None)
    print(
        f"QBT Master Palette: {len(palette.colors)} entries "
        f"({opaque_count} colors + transparent '.') / max {MAX_PALETTE_COLORS}"
    )
    print("-" * 72)
    for key, rgb in palette.colors.items():
        desc = palette.descriptions.get(key, "")
        if rgb is None:
            swatch = "  .  "
            rgb_str = "transparent    "
        else:
            luma = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]
            fg = "16;18;28" if luma > 135 else "242;246;255"
            swatch = f"\x1b[38;2;{fg};48;2;{rgb[0]};{rgb[1]};{rgb[2]}m  {key}  \x1b[0m"
            rgb_str = f"({rgb[0]:3d}, {rgb[1]:3d}, {rgb[2]:3d})"
        print(f"  {swatch}  key={key!r:3}  {rgb_str}  {desc}")


def _png_chunk(chunk_type: bytes, data: bytes) -> bytes:
    crc = zlib.crc32(chunk_type + data) & 0xFFFFFFFF
    return struct.pack(">I", len(data)) + chunk_type + data + struct.pack(">I", crc)


def write_rgba_png(path: Path, width: int, height: int, pixels: bytearray) -> None:
    """Write a minimal compliant 8-bit RGBA PNG using only Python stdlib (zlib + struct)."""
    stride = width * 4
    raw_scanlines = bytearray()
    for y in range(height):
        raw_scanlines.append(0)
        start = y * stride
        raw_scanlines.extend(pixels[start : start + stride])

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    idat = zlib.compress(bytes(raw_scanlines), level=9)
    png_bytes = (
        b"\x89PNG\r\n\x1a\n"
        + _png_chunk(b"IHDR", ihdr)
        + _png_chunk(b"IDAT", idat)
        + _png_chunk(b"IEND", b"")
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(png_bytes)


def _load_pil_font(size: int, prefer_cjk: bool = False):
    """Load a crisp TrueType font on Windows/Linux/macOS with graceful fallback."""
    candidates: List[str] = []
    if prefer_cjk:
        candidates.extend(
            [
                r"C:\Windows\Fonts\msyh.ttc",
                r"C:\Windows\Fonts\msyhbd.ttc",
                r"C:\Windows\Fonts\simhei.ttf",
                "/System/Library/Fonts/PingFang.ttc",
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            ]
        )
    candidates.extend(
        [
            r"C:\Windows\Fonts\consola.ttf",
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        ]
    )
    for fp in candidates:
        if os.path.isfile(fp):
            try:
                return ImageFont.truetype(fp, size)
            except Exception:
                continue
    return ImageFont.load_default()


def _grid_to_pil_image(
    grid: Sequence[str],
    colors: Dict[str, Optional[Rgb]],
    bg_rgba: Optional[Rgba] = None,
) -> "Image.Image":
    h = len(grid)
    w = len(grid[0]) if h > 0 else 0
    img = Image.new("RGBA", (w, h), bg_rgba if bg_rgba is not None else (0, 0, 0, 0))
    px = img.load()
    for y, row in enumerate(grid):
        for x, ch in enumerate(row):
            rgb = colors.get(ch)
            if rgb is not None:
                px[x, y] = (rgb[0], rgb[1], rgb[2], 255)
    return img


def render_halfblock_sim_image(
    grid: Sequence[str],
    colors: Dict[str, Optional[Rgb]],
    cell_w: int = 7,
    cell_h: int = 14,
    term_bg: Rgb = (15, 17, 26),
) -> "Image.Image":
    """Simulate Windows Terminal TrueColor Halfblock rendering with subtle character cell rhythm."""
    h = len(grid)
    w = len(grid[0]) if h > 0 else 0
    rows_n = (h + 1) // 2
    img_w = w * cell_w
    img_h = rows_n * cell_h
    half_h = cell_h // 2

    img = Image.new("RGBA", (img_w, img_h), (term_bg[0], term_bg[1], term_bg[2], 255))
    draw = ImageDraw.Draw(img)

    for cy in range(rows_n):
        top_row = grid[cy * 2] if cy * 2 < h else TRANSPARENT_KEY * w
        bot_row = grid[cy * 2 + 1] if cy * 2 + 1 < h else TRANSPARENT_KEY * w
        y0 = cy * cell_h
        for cx in range(w):
            x0 = cx * cell_w
            t_col = colors.get(top_row[cx])
            b_col = colors.get(bot_row[cx])
            tc = t_col if t_col is not None else term_bg
            bc = b_col if b_col is not None else term_bg
            draw.rectangle([x0, y0, x0 + cell_w - 1, y0 + half_h - 1], fill=(*tc, 255))
            draw.rectangle([x0, y0 + half_h, x0 + cell_w - 1, y0 + cell_h - 1], fill=(*bc, 255))

        # Very subtle horizontal row seam simulating terminal line spacing (5% darker)
        if cell_h >= 10:
            seam_y = y0 + cell_h - 1
            for px_x in range(img_w):
                r, g, b, a = img.getpixel((px_x, seam_y))
                img.putpixel((px_x, seam_y), (int(r * 0.92), int(g * 0.92), int(b * 0.92), a))

    return img


def export_hd_sheet_png(
    output_path: Path,
    sprites: Sequence[SpriteAsset],
    global_palette: Palette,
    scale: int = 8,
    bg_mode: str = "subtle",
    columns: int = 1,
    refs_dir: Optional[Path] = None,
) -> None:
    """Export a 5-column HD 'Mirror of Truth' comparison PNG sheet:
    Col 1: RB Official | Col 2: FFRK / FF Pixel Ref | Col 3: Ours 32x32 (8x) |
    Col 4: Ours 16x16 (8x) | Col 5: Terminal Halfblock (dark).
    """
    if not sprites:
        raise ValueError("No sprites to export")
    if not HAS_PIL:
        export_contact_sheet_png_stdlib(output_path, sprites, global_palette, scale, bg_mode)
        return

    scale = max(2, scale)
    card_names = load_card_names()
    eff_refs_dir = refs_dir if refs_dir is not None else default_refs_dir()
    rb_dir = eff_refs_dir / "rb_cards"
    ffrk_dir = eff_refs_dir / "ffrk_sprites"

    bg_rgb = BG_PRESETS.get(bg_mode) or (24, 28, 40)
    term_bg: Rgb = (14, 16, 24)
    tile_bg: Rgb = (20, 24, 35)
    sheet_bg: Rgb = (12, 14, 21)
    border_col: Rgb = (64, 76, 102)
    box_border: Rgb = (46, 56, 78)
    ref_border: Rgb = (82, 96, 128)
    text_main: Rgb = (236, 242, 255)
    text_dim: Rgb = (152, 164, 190)
    text_accent: Rgb = (130, 212, 248)

    # Uniform 5-column slot dimensions (at scale=8 -> slot height = 256px)
    slot_h = 32 * scale  # 256px at 8x
    rb_slot_w = slot_h  # 256px
    ffrk_slot_w = slot_h  # 256px
    large_slot_w = 32 * scale  # 256px
    small_slot_w = 16 * scale  # 128px
    hb_cell_w = max(5, scale - 1)  # 7px at 8x -> 32*7 = 224px
    hb_cell_h = hb_cell_w * 2  # 14px -> 16*14 = 224px
    hb_slot_w = 32 * hb_cell_w
    hb_slot_h = 16 * hb_cell_h

    pad = 14
    gap = 12
    header_h = 32
    caption_h = 20
    swatch_h = 24
    content_h = max(slot_h, hb_slot_h) + caption_h

    tile_w = (
        pad
        + rb_slot_w
        + gap
        + ffrk_slot_w
        + gap
        + large_slot_w
        + gap
        + small_slot_w
        + gap
        + hb_slot_w
        + pad
    )
    tile_h = pad + header_h + content_h + 10 + swatch_h + pad

    cols = max(1, min(columns, len(sprites)))
    rows_n = (len(sprites) + cols - 1) // cols
    outer_pad = 16
    tile_gap = 14
    img_w = outer_pad * 2 + cols * tile_w + (cols - 1) * tile_gap
    img_h = outer_pad * 2 + rows_n * tile_h + (rows_n - 1) * tile_gap

    canvas = Image.new("RGBA", (img_w, img_h), (*sheet_bg, 255))
    draw = ImageDraw.Draw(canvas)
    font_title = _load_pil_font(17, prefer_cjk=True)
    font_cap = _load_pil_font(12, prefer_cjk=False)
    font_key = _load_pil_font(11, prefer_cjk=False)
    font_ph = _load_pil_font(15, prefer_cjk=False)

    for idx, sp in enumerate(sprites):
        c = idx % cols
        r = idx // cols
        tx = outer_pad + c * (tile_w + tile_gap)
        ty = outer_pad + r * (tile_h + tile_gap)

        rb_path = find_ref_image(rb_dir, sp.card_id, sp.slug)
        ffrk_path = find_ref_image(ffrk_dir, sp.card_id, sp.slug)

        # Tile frame
        draw.rectangle(
            [tx, ty, tx + tile_w - 1, ty + tile_h - 1],
            fill=(*tile_bg, 255),
            outline=(*border_col, 255),
            width=1,
        )

        # Header label: #ID Name / 中文名  [v2 32/16 · 15/16c · RB:OK · FFRK:OK]
        id_str = (
            f"#{sp.card_id:03d}"
            if sp.card_id is not None and sp.card_id < 1000
            else f"#{sp.card_id}"
        )
        en_name, zh_name = card_names.get(sp.card_id or -1, ("", ""))
        display_name = f"{en_name or sp.slug}" + (f" / {zh_name}" if zh_name else "")
        rb_flag = "RB:OK" if rb_path else "RB:--"
        ffrk_flag = "FFRK:OK" if ffrk_path else "FFRK:--"
        meta_tag = (
            f"[v{sp.format_version} {sp.large_size}/{sp.small_size} · "
            f"{len(sp.colors_used)}/{sp.max_colors_allowed}c · {rb_flag} · {ffrk_flag}]"
        )
        draw.text((tx + pad, ty + pad), f"{id_str} {display_name}", fill=(*text_main, 255), font=font_title)
        meta_bbox = draw.textbbox((0, 0), meta_tag, font=font_cap)
        meta_w = meta_bbox[2] - meta_bbox[0]
        draw.text(
            (tx + tile_w - pad - meta_w, ty + pad + 4),
            meta_tag,
            fill=(*text_dim, 255),
            font=font_cap,
        )

        colors = sp.effective_colors(global_palette)
        cy = ty + pad + header_h

        # Column 1: RB Official Reference
        x1 = tx + pad
        if rb_path is not None:
            draw.rectangle([x1, cy, x1 + rb_slot_w - 1, cy + slot_h - 1], fill=(*bg_rgb, 255))
            try:
                with Image.open(rb_path) as rb_src:
                    rb_fit = _fit_image_in_box(rb_src, rb_slot_w, slot_h, padding=6, pixel_art=False)
                ox = (rb_slot_w - rb_fit.width) // 2
                oy = (slot_h - rb_fit.height) // 2
                canvas.alpha_composite(rb_fit, (x1 + ox, cy + oy))
            except Exception:
                _draw_centered_placeholder(draw, x1, cy, rb_slot_w, slot_h, "RB Read Err", font_ph)
            draw.rectangle([x1, cy, x1 + rb_slot_w - 1, cy + slot_h - 1], outline=(*ref_border, 255))
        else:
            _draw_centered_placeholder(draw, x1, cy, rb_slot_w, slot_h, "No RB Ref", font_ph)
        draw.text((x1 + 4, cy + slot_h + 4), "1. RB Official", fill=(*text_accent, 255), font=font_cap)

        # Column 2: FFRK / FF Pixel Ref
        x2 = x1 + rb_slot_w + gap
        if ffrk_path is not None:
            draw.rectangle([x2, cy, x2 + ffrk_slot_w - 1, cy + slot_h - 1], fill=(*bg_rgb, 255))
            try:
                with Image.open(ffrk_path) as ff_src:
                    primary = _extract_primary_pixel_sprite(ff_src)
                    is_px_art = max(primary.size) <= 256
                    ff_fit = _fit_image_in_box(
                        primary, ffrk_slot_w, slot_h, padding=10, pixel_art=is_px_art
                    )
                ox = (ffrk_slot_w - ff_fit.width) // 2
                oy = (slot_h - ff_fit.height) // 2
                canvas.alpha_composite(ff_fit, (x2 + ox, cy + oy))
            except Exception:
                _draw_centered_placeholder(draw, x2, cy, ffrk_slot_w, slot_h, "Ref Read Err", font_ph)
            draw.rectangle([x2, cy, x2 + ffrk_slot_w - 1, cy + slot_h - 1], outline=(*ref_border, 255))
        else:
            _draw_centered_placeholder(draw, x2, cy, ffrk_slot_w, slot_h, "N/A", font_ph)
        draw.text((x2 + 4, cy + slot_h + 4), "2. FFRK / FF Pixel Ref", fill=(*text_accent, 255), font=font_cap)

        # Column 3: Ours 32x32 (8x) [or 24x24 (8x) for v1]
        x3 = x2 + ffrk_slot_w + gap
        draw.rectangle(
            [x3, cy, x3 + large_slot_w - 1, cy + slot_h - 1],
            fill=(*bg_rgb, 255),
            outline=(*box_border, 255),
        )
        img_l = _grid_to_pil_image(sp.art_large, colors)
        img_l_up = img_l.resize((sp.large_size * scale, sp.large_size * scale), Image.Resampling.NEAREST)
        off_lx = (large_slot_w - img_l_up.width) // 2
        off_ly = (slot_h - img_l_up.height) // 2
        canvas.alpha_composite(img_l_up, (x3 + off_lx, cy + off_ly))
        draw.rectangle([x3, cy, x3 + large_slot_w - 1, cy + slot_h - 1], outline=(*box_border, 255))
        draw.text(
            (x3 + 4, cy + slot_h + 4),
            f"3. Ours {sp.large_size}x{sp.large_size} ({scale}x) · {sp.coverage_large*100:.0f}%",
            fill=(*text_dim, 255),
            font=font_cap,
        )

        # Column 4: Ours 16x16 (8x) [or 12x12 (8x) for v1]
        x4 = x3 + large_slot_w + gap
        p4_y = cy + (slot_h - small_slot_w) // 2
        draw.rectangle(
            [x4, p4_y, x4 + small_slot_w - 1, p4_y + small_slot_w - 1],
            fill=(*bg_rgb, 255),
            outline=(*box_border, 255),
        )
        img_s = _grid_to_pil_image(sp.art_small, colors)
        img_s_up = img_s.resize((sp.small_size * scale, sp.small_size * scale), Image.Resampling.NEAREST)
        off_sx = (small_slot_w - img_s_up.width) // 2
        off_sy = (small_slot_w - img_s_up.height) // 2
        canvas.alpha_composite(img_s_up, (x4 + off_sx, p4_y + off_sy))
        draw.rectangle(
            [x4, p4_y, x4 + small_slot_w - 1, p4_y + small_slot_w - 1],
            outline=(*box_border, 255),
        )
        draw.text(
            (x4 + 4, cy + slot_h + 4),
            f"4. Ours {sp.small_size}x{sp.small_size} ({scale}x)",
            fill=(*text_dim, 255),
            font=font_cap,
        )

        # Column 5: Simulated Dark Windows Terminal Halfblock
        x5 = x4 + small_slot_w + gap
        p5_y = cy + (slot_h - hb_slot_h) // 2
        draw.rectangle(
            [x5, p5_y, x5 + hb_slot_w - 1, p5_y + hb_slot_h - 1],
            fill=(*term_bg, 255),
        )
        hb_img = render_halfblock_sim_image(sp.art_large, colors, hb_cell_w, hb_cell_h, term_bg)
        off_hx = (hb_slot_w - hb_img.width) // 2
        off_hy = (hb_slot_h - hb_img.height) // 2
        canvas.alpha_composite(hb_img, (x5 + off_hx, p5_y + off_hy))
        draw.rectangle(
            [x5, p5_y, x5 + hb_slot_w - 1, p5_y + hb_slot_h - 1],
            outline=(*box_border, 255),
        )
        draw.text(
            (x5 + 4, cy + slot_h + 4),
            "5. Terminal Halfblock",
            fill=(*text_dim, 255),
            font=font_cap,
        )

        # Bottom palette swatch bar
        sy = cy + content_h + 8
        sx = tx + pad
        for key in sorted(sp.colors_used):
            rgb = colors.get(key)
            if rgb is None:
                continue
            draw.rectangle([sx, sy, sx + 22, sy + 18], fill=(*rgb, 255), outline=(80, 90, 112, 255))
            luma = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]
            fg_col = (16, 18, 28, 255) if luma > 135 else (242, 246, 255, 255)
            draw.text((sx + 7, sy + 2), key, fill=fg_col, font=font_key)
            sx += 26

    output_path.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(output_path, format="PNG")


def export_contact_sheet_png_stdlib(
    output_path: Path,
    sprites: Sequence[SpriteAsset],
    global_palette: Palette,
    scale: int,
    bg_mode: str,
    columns: int = 3,
) -> None:
    """Pure-stdlib fallback nearest-neighbor PNG contact sheet (v1 & v2 aware)."""
    if not sprites:
        raise ValueError("No sprites to export")
    scale = max(1, scale)
    cols = max(1, min(columns, len(sprites)))
    rows_n = (len(sprites) + cols - 1) // cols

    max_l = max(sp.large_size for sp in sprites)
    max_s = max(sp.small_size for sp in sprites)
    cell_w_px = 2 + max_l + 4 + max_s + 2
    cell_h_px = 2 + max_l + 2
    img_w = cols * cell_w_px * scale
    img_h = rows_n * cell_h_px * scale

    bg_rgb = BG_PRESETS[bg_mode]
    bg_rgba: Rgba = (0, 0, 0, 0) if bg_rgb is None else (bg_rgb[0], bg_rgb[1], bg_rgb[2], 255)
    canvas = bytearray(bytes(bg_rgba) * (img_w * img_h))

    def blit_grid(grid: Sequence[str], colors: Dict[str, Optional[Rgb]], ox_px: int, oy_px: int) -> None:
        for gy, row in enumerate(grid):
            for gx, ch in enumerate(row):
                rgb = colors.get(ch)
                if rgb is None:
                    continue
                px_r, px_g, px_b = rgb
                for sy in range(scale):
                    py = (oy_px + gy) * scale + sy
                    row_off = py * img_w * 4
                    for sx in range(scale):
                        px = (ox_px + gx) * scale + sx
                        off = row_off + px * 4
                        canvas[off] = px_r
                        canvas[off + 1] = px_g
                        canvas[off + 2] = px_b
                        canvas[off + 3] = 255

    for idx, sp in enumerate(sprites):
        colors = sp.effective_colors(global_palette)
        c = idx % cols
        r = idx // cols
        base_x = c * cell_w_px
        base_y = r * cell_h_px
        lx = base_x + 2 + (max_l - sp.large_size) // 2
        ly = base_y + 2 + (max_l - sp.large_size) // 2
        sx = base_x + 2 + max_l + 4 + (max_s - sp.small_size) // 2
        sy = base_y + 2 + (max_l - sp.small_size) // 2
        blit_grid(sp.art_large, colors, lx, ly)
        blit_grid(sp.art_small, colors, sx, sy)

    write_rgba_png(output_path, img_w, img_h, canvas)


def parse_id_selectors(raw_items: Sequence[str]) -> List[str]:
    """Expand comma-separated and space-separated ID/slug tokens into a flat selector list."""
    out: List[str] = []
    for item in raw_items:
        for part in item.split(","):
            cleaned = part.strip()
            if cleaned:
                out.append(cleaned)
    return out


def filter_sprites(
    sprites: Sequence[SpriteAsset],
    selectors: Sequence[str],
) -> Tuple[List[SpriteAsset], List[str]]:
    flat = parse_id_selectors(selectors)
    if not flat:
        return list(sprites), []
    selected: List[SpriteAsset] = []
    missing: List[str] = []
    seen_paths: Set[Path] = set()

    for sel in flat:
        sel_clean = sel.strip().lstrip("#").lower()
        matched = False
        for sp in sprites:
            id_match = sp.card_id is not None and sel_clean.isdigit() and sp.card_id == int(sel_clean)
            slug_match = sp.slug.lower() == sel_clean or sp.path.stem.lower() == sel_clean
            if id_match or slug_match:
                if sp.path not in seen_paths:
                    selected.append(sp)
                    seen_paths.add(sp.path)
                matched = True
        if not matched:
            missing.append(sel)
    return selected, missing


def run_check(
    palette: Palette,
    sprites: Sequence[SpriteAsset],
    global_errors: Sequence[str],
    strict: bool,
) -> int:
    opaque_count = sum(1 for v in palette.colors.values() if v is not None)
    v1_count = sum(1 for s in sprites if s.format_version == 1)
    v2_count = sum(1 for s in sprites if s.format_version == 2)
    print(
        f"[PALETTE] {len(palette.colors)}/{MAX_PALETTE_COLORS} entries "
        f"({opaque_count} colors + transparent '.') -> "
        f"{'PASS' if not palette.errors else 'FAIL'}"
    )
    for err in palette.errors:
        print(f"  ERROR: {err}")

    for err in global_errors:
        print(f"[GLOBAL] ERROR: {err}")

    print()
    print(
        f"{'ID':>6}  {'SLUG':<22} {'VER':>3} {'GRID':>5} {'STYLE':<14} "
        f"{'COLORS':>7} {'COVL':>7} {'COVS':>7}  STATUS"
    )
    print("-" * 88)

    failed = 0
    warned = 0
    for sp in sprites:
        id_txt = f"#{sp.card_id}" if sp.card_id is not None else "N/A"
        ver_txt = f"v{sp.format_version}"
        grid_txt = f"{sp.large_size}/{sp.small_size}"
        col_txt = f"{len(sp.colors_used):2d}/{sp.max_colors_allowed}"
        cl_txt = f"{sp.coverage_large * 100:5.1f}%"
        cs_txt = f"{sp.coverage_small * 100:5.1f}%"
        has_err = bool(sp.errors) or (strict and bool(sp.warnings))
        status = "FAIL" if has_err else ("WARN" if sp.warnings else "PASS")
        if has_err:
            failed += 1
        elif sp.warnings:
            warned += 1
        print(
            f"{id_txt:>6}  {sp.slug or sp.path.name:<22} {ver_txt:>3} {grid_txt:>5} "
            f"{sp.style or '-':<14} {col_txt:>7} {cl_txt:>7} {cs_txt:>7}  {status}"
        )
        for err in sp.errors:
            print(f"        ERROR: {err}")
        for warn in sp.warnings:
            print(f"        WARN : {warn}")

    total_errors = len(palette.errors) + len(global_errors) + sum(len(s.errors) for s in sprites)
    if strict:
        total_errors += sum(len(s.warnings) for s in sprites)

    print("-" * 88)
    print(
        f"Checked {len(sprites)} sprite file(s) (v1={v1_count}, v2={v2_count}): "
        f"{len(sprites) - failed} passed, {failed} failed, {warned} warning(s)."
    )
    return 0 if total_errors == 0 else 1


def build_arg_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="QBT Sprite QA validator (.px v1 & v2), terminal Halfblock previewer, and HD sheet exporter."
    )
    parser.add_argument(
        "--sprites-dir",
        type=Path,
        default=default_sprites_dir(),
        help="Path to assets/sprites directory (default: <repo>/assets/sprites)",
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="Validate palette.json and all cards/*.px files against Contract 2 (v1 & v2)",
    )
    parser.add_argument(
        "--strict",
        action="store_true",
        help="Treat warnings as failures during --check",
    )
    parser.add_argument(
        "--terminal",
        nargs="*",
        metavar="ID_OR_SLUG",
        help="Print 24-bit ANSI Halfblock previews in Windows Terminal (omit IDs for all)",
    )
    parser.add_argument(
        "--bg",
        choices=tuple(BG_PRESETS.keys()),
        default="subtle",
        help="Background mode for --terminal and sheet export (default: subtle)",
    )
    parser.add_argument(
        "--palette",
        action="store_true",
        help="Print the global master palette color swatches in the terminal",
    )
    parser.add_argument(
        "--sheet-out",
        type=Path,
        metavar="OUTPUT_PNG",
        help="Export a 5-column HD Mirror-of-Truth PNG sheet (RB Official | FFRK Ref | Ours 32x32 | Ours 16x16 | Terminal Halfblock)",
    )
    parser.add_argument(
        "--refs-dir",
        type=Path,
        default=None,
        help="Directory containing rb_cards/ and ffrk_sprites/ reference images (default: auto-detect target/art_refs)",
    )
    parser.add_argument(
        "--ids",
        nargs="+",
        metavar="ID_OR_SLUG",
        help="Comma- or space-separated card IDs/slugs to include in --sheet-out / --sheet (e.g. --ids 1,10,86,143)",
    )
    parser.add_argument(
        "--sheet",
        type=Path,
        metavar="OUTPUT_PNG",
        help="Export a compact pure-stdlib nearest-neighbor PNG contact sheet",
    )
    parser.add_argument(
        "--scale",
        type=int,
        default=8,
        help="Integer pixel scale factor for PNG sheet export (default: 8)",
    )
    parser.add_argument(
        "--cols",
        type=int,
        default=1,
        help="Number of card columns for --sheet-out HD sheet (default: 1; supports 1 or 2)",
    )
    return parser


def main(argv: Optional[Sequence[str]] = None) -> int:
    configure_terminal_io()
    parser = build_arg_parser()
    args = parser.parse_args(argv)

    no_action = (
        not args.check
        and args.terminal is None
        and not args.palette
        and args.sheet is None
        and args.sheet_out is None
    )
    if no_action:
        args.check = True

    sprites_dir: Path = args.sprites_dir
    palette = load_palette(sprites_dir / "palette.json")
    sprites, global_errors = load_all_sprites(sprites_dir, palette)

    exit_code = 0

    if args.palette:
        print_palette_table(palette)
        if args.check or args.terminal is not None or args.sheet is not None or args.sheet_out is not None:
            print()

    if args.check:
        code = run_check(palette, sprites, global_errors, strict=args.strict)
        exit_code = max(exit_code, code)

    if args.terminal is not None:
        selectors = args.terminal if args.terminal else (args.ids or [])
        selected, missing = filter_sprites(sprites, selectors)
        if missing:
            print(f"ERROR: No sprites matched selectors: {missing}", file=sys.stderr)
            exit_code = 1
        elif not selected:
            print("ERROR: No sprites available to preview.", file=sys.stderr)
            exit_code = 1
        else:
            if args.check:
                print()
            print_terminal_preview(selected, palette, args.bg)

    if args.sheet_out is not None:
        selectors = args.ids if args.ids is not None else (args.terminal or [])
        selected, missing = filter_sprites(sprites, selectors)
        if missing:
            print(f"ERROR: No sprites matched --ids selectors: {missing}", file=sys.stderr)
            exit_code = 1
        elif not selected:
            print("ERROR: No sprites available to export.", file=sys.stderr)
            exit_code = 1
        else:
            export_hd_sheet_png(
                args.sheet_out,
                selected,
                palette,
                scale=args.scale,
                bg_mode=args.bg,
                columns=args.cols,
                refs_dir=args.refs_dir,
            )
            print(
                f"[SHEET-OUT] Exported {len(selected)} sprite(s) at {args.scale}x "
                f"(5-col mirror, cols={args.cols}) to {args.sheet_out}"
            )

    if args.sheet is not None:
        selectors = args.ids if args.ids is not None else (args.terminal or [])
        selected, missing = filter_sprites(sprites, selectors)
        if missing:
            print(f"ERROR: No sprites matched selectors: {missing}", file=sys.stderr)
            exit_code = 1
        elif not selected:
            print("ERROR: No sprites available to export.", file=sys.stderr)
            exit_code = 1
        else:
            export_contact_sheet_png_stdlib(
                args.sheet, selected, palette, scale=args.scale, bg_mode=args.bg
            )
            print(f"[SHEET] Exported {len(selected)} sprite(s) at {args.scale}x to {args.sheet}")

    return exit_code


if __name__ == "__main__":
    raise SystemExit(main())
