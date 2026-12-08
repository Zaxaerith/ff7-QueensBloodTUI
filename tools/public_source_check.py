#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Public-source compliance, copyright red-line, sprite alignment & workspace health gatekeeper.

Pure Python standard-library checker for Queen's Blood TUI (QBT):
  1. Verifies every `.rs`, `.py`, `.px`, `启动游戏.cmd`, and `.github/workflows/*.yml`
     (excluding `target/` and `.git/`) includes `SPDX-License-Identifier: GPL-3.0-only`.
  2. Verifies zero unauthorized binary image/game asset files (`.png`, `.jpg`, `.jpeg`,
     `.webp`, `.dds`, `.uasset`, `.pak`, etc.) exist in the repository, and zero
     prohibited external asset path references appear in code/assets/tools/workflows.
  3. Verifies `assets/sprites/cards/*.px` aligns 1:1 with all 166 cards (145 numbered +
     21 tokens) defined in `assets/data/cards.v1.json` (no missing, duplicate, or orphan sprites).
  4. Verifies no stray build or cache directories (`target-qbt-*`, `target-worker-*`, `site/`)
     exist in the repository root.

Exit code: 0 if all checks pass, 1 if any check fails.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path
from typing import Dict, List, Set, Tuple

SPDX_TOKEN = "SPDX-License-Identifier: GPL-3.0-only"

IGNORED_DIRS = {".git", "target", "__pycache__"}

FORBIDDEN_BINARY_EXTENSIONS = {
    ".png",
    ".jpg",
    ".jpeg",
    ".webp",
    ".gif",
    ".bmp",
    ".tga",
    ".ico",
    ".dds",
    ".uasset",
    ".uexp",
    ".ubulk",
    ".pak",
    ".mp3",
    ".wav",
    ".ogg",
    ".flac",
    ".fbx",
    ".glb",
    ".gltf",
}

# Built dynamically so this gatekeeper script never trips its own forbidden-reference scan.
FORBIDDEN_PATH_TOKENS = (
    "art-" + "pack",
    "private-" + "assets",
    "FF7QueensBloodClassic" + "\\local",
    "FF7QueensBloodClassic" + "/local",
)

FORBIDDEN_ROOT_EXACT_DIRS = {
    "site",
    "dist",
    "dist-private",
    "node_modules",
    "local",
    "private-" + "assets",
}

FORBIDDEN_ROOT_PREFIXES = (
    "target-qbt-",
    "target-worker-",
)

NUMBERED_PX_RE = re.compile(r"^(\d{3})_[a-z0-9]+(?:_[a-z0-9]+)*\.px$")
TOKEN_PX_RE = re.compile(r"^token_(\d{4,})_[a-z0-9]+(?:_[a-z0-9]+)*\.px$")
PX_ID_LINE_RE = re.compile(r"^\s*id:\s*(\d+)\s*$")


def configure_stdio() -> None:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    if hasattr(sys.stderr, "reconfigure"):
        sys.stderr.reconfigure(encoding="utf-8", errors="replace")


def iter_repo_files(root: Path) -> List[Path]:
    """Walk all files under `root`, pruning ignored build/VCS directories."""
    results: List[Path] = []
    stack: List[Path] = [root]
    while stack:
        current = stack.pop()
        for entry in sorted(current.iterdir(), key=lambda p: p.name):
            if entry.is_dir():
                if entry.name in IGNORED_DIRS:
                    continue
                stack.append(entry)
            elif entry.is_file():
                results.append(entry)
    return sorted(results, key=lambda p: p.relative_to(root).as_posix())


def rel_posix(path: Path, root: Path) -> str:
    return path.relative_to(root).as_posix()


def check_spdx_headers(root: Path, files: List[Path]) -> Tuple[int, List[str]]:
    """Check SPDX GPL-3.0-only header in all .rs, .py, .px, 启动游戏.cmd & workflow .yml files."""
    checked = 0
    errors: List[str] = []

    for path in files:
        rel = rel_posix(path, root)
        suffix = path.suffix.lower()
        is_workflow_yml = (
            rel.startswith(".github/workflows/") and suffix in {".yml", ".yaml"}
        )
        requires_spdx = (
            suffix in {".rs", ".py", ".px"}
            or path.name == "启动游戏.cmd"
            or is_workflow_yml
        )
        if not requires_spdx:
            continue

        checked += 1
        try:
            text = path.read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError) as exc:
            errors.append(f"{rel}: failed to read UTF-8 ({exc})")
            continue

        head_lines = [line.strip() for line in text.splitlines()[:6]]
        if not any(SPDX_TOKEN in line for line in head_lines):
            errors.append(f"{rel}: missing '{SPDX_TOKEN}' header in first lines")

    return checked, errors


def check_forbidden_assets_and_refs(root: Path, files: List[Path]) -> Tuple[int, List[str]]:
    """Verify zero unauthorized binary assets and zero prohibited external asset-pack references."""
    scanned_text = 0
    errors: List[str] = []

    text_scan_prefixes = ("crates/", "tools/", "assets/", "tests/", ".github/")
    text_scan_root_files = {"Cargo.toml", "启动游戏.cmd"}

    for path in files:
        rel = rel_posix(path, root)
        suffix = path.suffix.lower()

        if suffix in FORBIDDEN_BINARY_EXTENSIONS:
            errors.append(f"{rel}: forbidden binary image/game asset extension '{suffix}'")
            continue

        should_scan_text = (
            rel.startswith(text_scan_prefixes) or rel in text_scan_root_files
        )
        if not should_scan_text:
            continue

        scanned_text += 1
        try:
            content = path.read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            # Non-UTF-8 file inside code/assets/tools/tests is itself suspicious
            errors.append(f"{rel}: non-UTF-8 file found in source/asset tree")
            continue

        lower_content = content.lower()
        for token in FORBIDDEN_PATH_TOKENS:
            if token.lower() in lower_content:
                errors.append(f"{rel}: forbidden external asset reference '{token}'")

    return scanned_text, errors


def check_sprite_catalog_alignment(root: Path) -> Tuple[int, int, List[str]]:
    """Verify assets/sprites/cards/*.px matches all 166 cards in assets/data/cards.v1.json 1:1."""
    errors: List[str] = []
    cards_json_path = root / "assets" / "data" / "cards.v1.json"
    palette_path = root / "assets" / "sprites" / "palette.json"
    sprites_dir = root / "assets" / "sprites" / "cards"

    if not cards_json_path.is_file():
        return 0, 0, [f"missing catalog file: {rel_posix(cards_json_path, root)}"]
    if not palette_path.is_file():
        errors.append(f"missing palette file: {rel_posix(palette_path, root)}")
    else:
        try:
            json.loads(palette_path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            errors.append(f"invalid palette.json: {exc}")

    if not sprites_dir.is_dir():
        return 0, 0, errors + [f"missing sprites directory: {rel_posix(sprites_dir, root)}"]

    try:
        catalog = json.loads(cards_json_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        return 0, 0, errors + [f"failed to parse cards.v1.json: {exc}"]

    numbered_ids: Set[int] = {int(c["id"]) for c in catalog.get("cards", [])}
    token_ids: Set[int] = {int(t["id"]) for t in catalog.get("tokens", [])}
    expected_ids: Set[int] = numbered_ids | token_ids

    if len(numbered_ids) != 145 or len(token_ids) != 21 or len(expected_ids) != 166:
        errors.append(
            f"cards.v1.json count mismatch: numbered={len(numbered_ids)} (expected 145), "
            f"tokens={len(token_ids)} (expected 21), total={len(expected_ids)} (expected 166)"
        )

    px_files = sorted(sprites_dir.glob("*.px"), key=lambda p: p.name)
    seen_ids: Dict[int, str] = {}

    for px_path in px_files:
        rel = rel_posix(px_path, root)
        m_num = NUMBERED_PX_RE.match(px_path.name)
        m_tok = TOKEN_PX_RE.match(px_path.name)
        if m_num:
            file_id = int(m_num.group(1))
            if file_id >= 1000:
                errors.append(f"{rel}: token ID {file_id} must use 'token_<id>_<slug>.px' naming")
        elif m_tok:
            file_id = int(m_tok.group(1))
            if file_id < 1000:
                errors.append(f"{rel}: numbered ID {file_id} must use '{{id:03}}_{{slug}}.px' naming")
        else:
            errors.append(f"{rel}: filename violates Contract 2 naming pattern")
            continue

        # Parse header `id:` field and verify agreement with filename
        try:
            lines = px_path.read_text(encoding="utf-8").splitlines()
        except (OSError, UnicodeDecodeError) as exc:
            errors.append(f"{rel}: failed to read ({exc})")
            continue

        header_id = None
        for line in lines[:10]:
            m_id = PX_ID_LINE_RE.match(line)
            if m_id:
                header_id = int(m_id.group(1))
                break
        if header_id is None:
            errors.append(f"{rel}: missing 'id: <num>' metadata line")
        elif header_id != file_id:
            errors.append(f"{rel}: header id ({header_id}) != filename id ({file_id})")

        if file_id in seen_ids:
            errors.append(f"{rel}: duplicate sprite for card #{file_id} (already in {seen_ids[file_id]})")
        else:
            seen_ids[file_id] = rel

    missing_ids = sorted(expected_ids - set(seen_ids.keys()))
    orphan_ids = sorted(set(seen_ids.keys()) - expected_ids)
    if missing_ids:
        errors.append(
            f"missing .px sprites for {len(missing_ids)} card(s): {missing_ids[:20]}"
            + (" ..." if len(missing_ids) > 20 else "")
        )
    if orphan_ids:
        orphan_files = [f"#{cid} ({seen_ids[cid]})" for cid in orphan_ids]
        errors.append(f"orphan .px sprites not in cards.v1.json: {orphan_files}")

    return len(expected_ids), len(seen_ids), errors


def check_root_directory_hygiene(root: Path) -> List[str]:
    """Verify no stray target-qbt-*, target-worker-*, site/, or cache directories exist at root."""
    errors: List[str] = []
    for entry in sorted(root.iterdir(), key=lambda p: p.name):
        if not entry.is_dir():
            continue
        name = entry.name
        if name in FORBIDDEN_ROOT_EXACT_DIRS:
            errors.append(f"{name}/: prohibited stray directory in repository root")
        elif any(name.startswith(prefix) for prefix in FORBIDDEN_ROOT_PREFIXES):
            errors.append(f"{name}/: prohibited per-worker target directory (single target/ policy)")
    return errors


def run_checks(root: Path) -> int:
    files = iter_repo_files(root)

    spdx_count, spdx_errors = check_spdx_headers(root, files)
    text_count, asset_errors = check_forbidden_assets_and_refs(root, files)
    expected_cards, found_sprites, sprite_errors = check_sprite_catalog_alignment(root)
    hygiene_errors = check_root_directory_hygiene(root)

    sections = [
        (
            "SPDX GPL-3.0-only headers",
            f"{spdx_count} files checked",
            spdx_errors,
        ),
        (
            "Binary asset & external path red-line",
            f"{len(files)} files checked, {text_count} source/asset files scanned",
            asset_errors,
        ),
        (
            "166-card .px sprite alignment",
            f"{found_sprites}/{expected_cards} cards aligned with cards.v1.json",
            sprite_errors,
        ),
        (
            "Root workspace hygiene",
            "no target-qbt-*, target-worker-*, or site/ directories",
            hygiene_errors,
        ),
    ]

    total_errors = 0
    for title, summary, errs in sections:
        if errs:
            total_errors += len(errs)
            print(f"[FAIL] {title} ({summary}) -> {len(errs)} issue(s):")
            for err in errs:
                print(f"  - {err}")
        else:
            print(f"[PASS] {title} ({summary})")

    if total_errors:
        print(f"\nPUBLIC SOURCE CHECK FAILED: {total_errors} issue(s) found.")
        return 1

    print("\nPUBLIC SOURCE CHECK PASSED: all gates green.")
    return 0


def main() -> int:
    configure_stdio()
    parser = argparse.ArgumentParser(
        description="Verify QBT public-source license headers, copyright red-lines, 166-card sprite alignment, and root hygiene."
    )
    parser.add_argument(
        "--root",
        type=Path,
        default=Path(__file__).resolve().parent.parent,
        help="Repository root directory to check (defaults to QBT workspace root).",
    )
    args = parser.parse_args()
    return run_checks(args.root.resolve())


if __name__ == "__main__":
    sys.exit(main())
