#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Zero-dependency QA validator, Windows Terminal ANSI Halfblock previewer, and PNG sheet exporter
for Queen's Blood TUI (.px) pixel sprite assets (Contract 2).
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

SPDX_LINE = "# SPDX-License-Identifier: GPL-3.0-only"
MAX_PALETTE_COLORS = 64
MAX_COLORS_PER_CARD = 12
TRANSPARENT_KEY = "."
SLUG_RE = re.compile(r"^[a-z0-9]+(?:_[a-z0-9]+)*$")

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
    art_24: List[str] = field(default_factory=list)
    art_12: List[str] = field(default_factory=list)
    errors: List[str] = field(default_factory=list)
    warnings: List[str] = field(default_factory=list)

    @property
    def colors_24(self) -> Set[str]:
        return {ch for row in self.art_24 for ch in row if ch != TRANSPARENT_KEY}

    @property
    def colors_12(self) -> Set[str]:
        return {ch for row in self.art_12 for ch in row if ch != TRANSPARENT_KEY}

    @property
    def colors_used(self) -> Set[str]:
        return self.colors_24 | self.colors_12

    @property
    def coverage_24(self) -> float:
        total = sum(len(r) for r in self.art_24)
        if total == 0:
            return 0.0
        opaque = sum(1 for r in self.art_24 for ch in r if ch != TRANSPARENT_KEY)
        return opaque / total

    @property
    def coverage_12(self) -> float:
        total = sum(len(r) for r in self.art_12)
        if total == 0:
            return 0.0
        opaque = sum(1 for r in self.art_12 for ch in r if ch != TRANSPARENT_KEY)
        return opaque / total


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


def default_sprites_dir() -> Path:
    return Path(__file__).resolve().parent.parent / "assets" / "sprites"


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
    for lineno, line in enumerate(raw_lines[1:], start=2):
        stripped = line.strip()
        if stripped == "---24x24---":
            if section != "header":
                sprite.errors.append(f"Line {lineno}: unexpected '---24x24---' marker")
            section = "24x24"
            continue
        if stripped == "---12x12---":
            if section != "24x24":
                sprite.errors.append(f"Line {lineno}: unexpected '---12x12---' marker")
            section = "12x12"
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
        elif section == "24x24":
            sprite.art_24.append(line)
        elif section == "12x12":
            sprite.art_12.append(line)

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
    _validate_grid(sprite, "24x24", sprite.art_24, 24, 24, palette)
    _validate_grid(sprite, "12x12", sprite.art_12, 12, 12, palette)

    # Validate effective color count <= 12
    used = sprite.colors_used
    if len(used) > MAX_COLORS_PER_CARD:
        sprite.errors.append(
            f"Uses {len(used)} colors (max {MAX_COLORS_PER_CARD}): {sorted(used)}"
        )

    # Validate non-empty & non-baked-background coverage
    if sprite.art_24:
        cov24 = sprite.coverage_24
        if cov24 == 0.0:
            sprite.errors.append("24x24 sprite is completely transparent (0% coverage)")
        elif cov24 == 1.0:
            sprite.errors.append("24x24 sprite is 100% opaque (must use transparent '.' background)")
        elif cov24 < 0.10 or cov24 > 0.92:
            sprite.warnings.append(f"24x24 coverage {cov24 * 100:.1f}% is outside typical 10%..92%")

    if sprite.art_12:
        cov12 = sprite.coverage_12
        if cov12 == 0.0:
            sprite.errors.append("12x12 sprite is completely transparent (0% coverage)")
        elif cov12 == 1.0:
            sprite.errors.append("12x12 sprite is 100% opaque (must use transparent '.' background)")
        elif cov12 < 0.10 or cov12 > 0.92:
            sprite.warnings.append(f"12x12 coverage {cov12 * 100:.1f}% is outside typical 10%..92%")

    return sprite


def _validate_grid(
    sprite: SpriteAsset,
    label: str,
    rows: List[str],
    expected_h: int,
    expected_w: int,
    palette: Palette,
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
            if ch != TRANSPARENT_KEY and ch not in palette.colors:
                invalid_keys.add(ch)
    if invalid_keys:
        sprite.errors.append(
            f"Section ---{label}--- contains unknown palette keys: {sorted(invalid_keys)}"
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

    # Check global ID & slug uniqueness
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
    palette: Palette,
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
            t_col = palette.colors.get(top_row[x])
            b_col = palette.colors.get(bot_row[x])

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
    palette: Palette,
    bg_mode: str,
) -> None:
    bg_rgb = BG_PRESETS[bg_mode]
    for sp in sprites:
        id_str = f"#{sp.card_id:03d}" if sp.card_id is not None and sp.card_id < 1000 else f"#{sp.card_id}"
        title = (
            f" {id_str} {sp.slug} [{sp.style}] · "
            f"{len(sp.colors_used)}/{MAX_COLORS_PER_CARD} colors · bg={bg_mode} "
        )
        keys_label = f"Palette ({len(sp.colors_used)}): "
        visible_swatch_len = len(keys_label) + max(0, len(sp.colors_used) * 2 - 1)
        # Layout: 24x24 box (24 cols) + right column (16 cols) = 40 cols minimum
        inner_w = max(44, len(title), visible_swatch_len)
        print(f"┌─{title}{'─' * (inner_w - len(title))}─┐")

        hb24 = render_halfblock_lines(sp.art_24, palette, bg_rgb)
        hb12 = render_halfblock_lines(sp.art_12, palette, bg_rgb)

        swatch_parts: List[str] = []
        for k in sorted(sp.colors_used):
            rgb = palette.colors.get(k)
            if rgb is not None:
                # Choose light or dark label ink for readability over swatch
                luma = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]
                fg = "16;18;28" if luma > 135 else "242;246;255"
                swatch_parts.append(f"\x1b[38;2;{fg};48;2;{rgb[0]};{rgb[1]};{rgb[2]}m{k}\x1b[0m")
        swatch_line = " ".join(swatch_parts)

        # Render 12 terminal rows side by side (left=24 visible cols, right=16 visible cols)
        for row_idx in range(12):
            left = hb24[row_idx] if row_idx < len(hb24) else " " * 24
            if row_idx == 1:
                right = "  12x12 Board".ljust(16)
            elif 2 <= row_idx <= 7:
                right = f"  {hb12[row_idx - 2]}  "
            elif row_idx == 9:
                right = f"  24: {sp.coverage_24 * 100:4.1f}%".ljust(16)
            elif row_idx == 10:
                right = f"  12: {sp.coverage_12 * 100:4.1f}%".ljust(16)
            else:
                right = " " * 16
            pad = " " * (inner_w - 40)
            print(f"│ {left}{right}{pad} │")

        tail_pad = " " * (inner_w - visible_swatch_len)
        print(f"│ {keys_label}{swatch_line}{tail_pad} │")
        print(f"└{'─' * (inner_w + 2)}┘")


def print_palette_table(palette: Palette) -> None:
    opaque_count = sum(1 for v in palette.colors.values() if v is not None)
    print(f"QBT Master Palette: {len(palette.colors)} entries ({opaque_count} colors + transparent '.') / max {MAX_PALETTE_COLORS}")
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
        raw_scanlines.append(0)  # Filter type 0 (None)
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


def export_contact_sheet_png(
    output_path: Path,
    sprites: Sequence[SpriteAsset],
    palette: Palette,
    scale: int,
    bg_mode: str,
    columns: int = 3,
) -> None:
    """Export a zoomed nearest-neighbor PNG contact sheet (24x24 + 12x12 per tile)."""
    if not sprites:
        raise ValueError("No sprites to export")
    scale = max(1, scale)
    cols = max(1, min(columns, len(sprites)))
    rows_n = (len(sprites) + cols - 1) // cols

    # Each cell in logical pixels: margin(2) + 24 + gap(4) + 12 + margin(2) = 44 x 28
    cell_w_px = 44
    cell_h_px = 28
    img_w = cols * cell_w_px * scale
    img_h = rows_n * cell_h_px * scale

    bg_rgb = BG_PRESETS[bg_mode]
    bg_rgba: Rgba = (0, 0, 0, 0) if bg_rgb is None else (bg_rgb[0], bg_rgb[1], bg_rgb[2], 255)
    canvas = bytearray(bytes(bg_rgba) * (img_w * img_h))

    def blit_grid(grid: Sequence[str], ox_px: int, oy_px: int) -> None:
        for gy, row in enumerate(grid):
            for gx, ch in enumerate(row):
                rgb = palette.colors.get(ch)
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
        c = idx % cols
        r = idx // cols
        base_x = c * cell_w_px
        base_y = r * cell_h_px
        blit_grid(sp.art_24, base_x + 2, base_y + 2)
        blit_grid(sp.art_12, base_x + 2 + 24 + 4, base_y + 8)

    write_rgba_png(output_path, img_w, img_h, canvas)


def filter_sprites(sprites: Sequence[SpriteAsset], selectors: Sequence[str]) -> Tuple[List[SpriteAsset], List[str]]:
    if not selectors:
        return list(sprites), []
    selected: List[SpriteAsset] = []
    missing: List[str] = []
    seen_paths: Set[Path] = set()

    for sel in selectors:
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


def run_check(palette: Palette, sprites: Sequence[SpriteAsset], global_errors: Sequence[str], strict: bool) -> int:
    opaque_count = sum(1 for v in palette.colors.values() if v is not None)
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
    print(f"{'ID':>6}  {'SLUG':<22} {'STYLE':<14} {'COLORS':>7} {'COV24':>7} {'COV12':>7}  STATUS")
    print("-" * 78)

    failed = 0
    warned = 0
    for sp in sprites:
        id_txt = f"#{sp.card_id}" if sp.card_id is not None else "N/A"
        col_txt = f"{len(sp.colors_used):2d}/{MAX_COLORS_PER_CARD}"
        c24_txt = f"{sp.coverage_24 * 100:5.1f}%"
        c12_txt = f"{sp.coverage_12 * 100:5.1f}%"
        has_err = bool(sp.errors) or (strict and bool(sp.warnings))
        status = "FAIL" if has_err else ("WARN" if sp.warnings else "PASS")
        if has_err:
            failed += 1
        elif sp.warnings:
            warned += 1
        print(f"{id_txt:>6}  {sp.slug or sp.path.name:<22} {sp.style or '-':<14} {col_txt:>7} {c24_txt:>7} {c12_txt:>7}  {status}")
        for err in sp.errors:
            print(f"        ERROR: {err}")
        for warn in sp.warnings:
            print(f"        WARN : {warn}")

    total_errors = len(palette.errors) + len(global_errors) + sum(len(s.errors) for s in sprites)
    if strict:
        total_errors += sum(len(s.warnings) for s in sprites)

    print("-" * 78)
    print(
        f"Checked {len(sprites)} sprite file(s): "
        f"{len(sprites) - failed} passed, {failed} failed, {warned} warning(s)."
    )
    return 0 if total_errors == 0 else 1


def build_arg_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="QBT Sprite QA validator and Windows Terminal 24-bit Halfblock preview tool."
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
        help="Validate palette.json and all cards/*.px files against Contract 2",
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
        help="Background mode for --terminal and --sheet (default: subtle)",
    )
    parser.add_argument(
        "--palette",
        action="store_true",
        help="Print the master palette color swatches in the terminal",
    )
    parser.add_argument(
        "--sheet",
        type=Path,
        metavar="OUTPUT_PNG",
        help="Export a nearest-neighbor PNG contact sheet (pure stdlib, zero dependencies)",
    )
    parser.add_argument(
        "--scale",
        type=int,
        default=6,
        help="Integer pixel scale factor for --sheet PNG export (default: 6)",
    )
    return parser


def main(argv: Optional[Sequence[str]] = None) -> int:
    configure_terminal_io()
    parser = build_arg_parser()
    args = parser.parse_args(argv)

    # Default to --check when invoked with no action flags
    no_action = (
        not args.check
        and args.terminal is None
        and not args.palette
        and args.sheet is None
    )
    if no_action:
        args.check = True

    sprites_dir: Path = args.sprites_dir
    palette = load_palette(sprites_dir / "palette.json")
    sprites, global_errors = load_all_sprites(sprites_dir, palette)

    exit_code = 0

    if args.palette:
        print_palette_table(palette)
        if args.check or args.terminal is not None or args.sheet is not None:
            print()

    if args.check:
        code = run_check(palette, sprites, global_errors, strict=args.strict)
        exit_code = max(exit_code, code)

    if args.terminal is not None:
        selected, missing = filter_sprites(sprites, args.terminal)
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

    if args.sheet is not None:
        selectors = args.terminal if args.terminal is not None else []
        selected, missing = filter_sprites(sprites, selectors)
        if missing:
            print(f"ERROR: No sprites matched selectors: {missing}", file=sys.stderr)
            exit_code = 1
        elif not selected:
            print("ERROR: No sprites available to export.", file=sys.stderr)
            exit_code = 1
        else:
            export_contact_sheet_png(args.sheet, selected, palette, args.scale, args.bg)
            print(f"[SHEET] Exported {len(selected)} sprite(s) at {args.scale}x to {args.sheet}")

    return exit_code


if __name__ == "__main__":
    raise SystemExit(main())
