# SPDX-License-Identifier: GPL-3.0-only
"""Read-only exporter and validator for FF7QueensBloodClassic -> QBT assets & golden corpus.

Reads exclusively from the read-only baseline repository (D:\\Project\\FF7QueensBloodClassic)
without modifying any file inside it, and generates:
  - assets/data/cards.v1.json           (145 numbered + 21 tokens = 166 cards + 8 presets)
  - assets/i18n/cards.en.json           (166 English card names)
  - assets/i18n/cards.zh-CN.json        (166 Simplified Chinese card names)
  - tests/differential/fixtures_legacy.json
  - tests/differential/probes_rules.json
  - tests/differential/matches_deterministic.json

Also supports `--verify-only` to validate all generated JSON artifacts completely offline
with zero dependency on Node.js or the classic baseline repository.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path
from typing import Any

DEFAULT_CLASSIC_ROOT = Path(r"D:\Project\FF7QueensBloodClassic")
DEFAULT_OUTPUT_ROOT = Path(__file__).resolve().parent.parent

RULES_VERSION = "qb-classic-turn-draw-v1"
SCHEMA_VERSION = 1

PRESET_IDS = [
    "starter",
    "chain",
    "summon",
    "advanced",
    "dynamic",
    "deathrattle",
    "enfeeble",
    "swarm",
]

VALID_TIMINGS = {
    "aura",
    "dynamic",
    "threshold",
    "onPlay",
    "onDestroy",
    "onReplace",
    "firstEnhanced",
    "firstEnfeebled",
    "onCardPlayed",
    "onCardDestroyed",
    "onCardAddedToHand",
}
VALID_ACTION_KINDS = {"power", "destroy", "addToHand", "spawn"}
VALID_RARITIES = {"standard", "legendary", "token"}
VALID_PLACEMENTS = {"normal", "replace"}
VALID_SCORE_POLICIES = {"normal", "winnerTakesBoth"}


def _classic_node_subprocess_options(
    classic_root: Path,
    output_root: Path | None = None,
) -> tuple[Path, str, dict[str, str]]:
    """Build safe cwd & env for invoking Node/Vite tools inside the read-only classic repo.

    `FF7QueensBloodClassic/vite.config.ts` declares `root: 'site'` as a relative path.
    Pinning `cwd` (and `PWD`) to the resolved classic root and stripping `INIT_CWD`
    guarantees Vite never creates a stray `site/.vite` cache directory inside QBT root.
    """
    classic_dir = classic_root.resolve()
    cli_path = classic_dir / "tools" / "qb-cli.mjs"
    if not cli_path.is_file():
        raise FileNotFoundError(f"qb-cli.mjs not found at {cli_path}")
    if output_root is not None:
        out_dir = output_root.resolve()
        if out_dir == classic_dir or classic_dir in out_dir.parents:
            raise ValueError(
                f"output_root ({out_dir}) must not point inside read-only classic_root ({classic_dir})"
            )

    env = os.environ.copy()
    env.pop("INIT_CWD", None)
    env["PWD"] = str(classic_dir)
    if not env.get("TERM") or env.get("TERM") == "dumb":
        env["TERM"] = "xterm-256color"
    env["QBT_READONLY_CLASSIC_EXPORT"] = "1"
    return cli_path, str(classic_dir), env


def assert_no_root_pollution(output_root: Path) -> None:
    """Ensure exporting never leaves a stray `site/` Vite cache directory in QBT root."""
    stray_site = output_root.resolve() / "site"
    if stray_site.exists():
        raise RuntimeError(
            f"Unexpected stray directory created in QBT root: {stray_site}"
        )


class QbCliClient:
    """Persistent read-only JSONL wrapper around FF7QueensBloodClassic/tools/qb-cli.mjs."""

    def __init__(self, classic_root: Path, *, output_root: Path | None = None) -> None:
        cli_path, cwd, env = _classic_node_subprocess_options(
            classic_root, output_root=output_root
        )
        self._proc = subprocess.Popen(
            ["node", str(cli_path), "--jsonl"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            cwd=cwd,
            env=env,
        )

    def execute(
        self,
        operations: list[dict[str, Any]],
        *,
        include_state: bool = False,
    ) -> dict[str, Any]:
        if self._proc.stdin is None or self._proc.stdout is None:
            raise RuntimeError("qb-cli process pipes unavailable")
        payload: dict[str, Any] = {"operations": operations}
        if include_state:
            payload["includeState"] = True
        line = json.dumps(payload, ensure_ascii=False, separators=(",", ":"))
        self._proc.stdin.write(line + "\n")
        self._proc.stdin.flush()

        while True:
            out_line = self._proc.stdout.readline()
            if out_line == "":
                stderr = self._proc.stderr.read() if self._proc.stderr else ""
                raise RuntimeError(f"qb-cli terminated unexpectedly. stderr={stderr!r}")
            out_line = out_line.strip()
            if not out_line:
                continue
            if out_line.startswith("{"):
                return json.loads(out_line)

    def close(self, *, allow_nonzero: bool = False) -> None:
        if self._proc.stdin:
            self._proc.stdin.close()
        stderr = self._proc.stderr.read() if self._proc.stderr else ""
        code = self._proc.wait(timeout=15)
        if code != 0 and not allow_nonzero:
            raise RuntimeError(f"qb-cli exited with code {code}: {stderr}")


def write_json(path: Path, data: Any, *, compact: bool = False) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    if compact:
        text = json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n"
    else:
        text = json.dumps(data, ensure_ascii=False, indent=2) + "\n"
    if path.is_file():
        try:
            if path.read_text(encoding="utf-8") == text:
                return
        except OSError:
            pass
    path.write_text(text, encoding="utf-8", newline="\n")


def normalize_card(rules: dict[str, Any], *, generated_by: list[int] | None = None) -> dict[str, Any]:
    card: dict[str, Any] = {
        "id": int(rules["id"]),
        "name": str(rules["name"]),
        "cost": int(rules["cost"]),
        "power": int(rules["power"]),
        "influence": [[int(dx), int(dy)] for dx, dy in rules["influence"]],
        "abilities": rules["abilities"],
        "rarity": str(rules["rarity"]),
        "placement": str(rules.get("placement", "normal")),
        "pawn_boost": int(rules.get("pawnBoost", 1)),
        "lane_bonus": int(rules.get("laneBonus", 0)),
        "score_policy": str(rules.get("scorePolicy", "normal")),
    }
    if generated_by is not None:
        card["generated_by"] = [int(pid) for pid in generated_by]
    return card


def extract_locale_card_names(terms_ts: str, locale: str) -> dict[str, str]:
    """Extract numeric card-ID -> localized name mappings from terms-data.ts."""
    marker = f'  "{locale}": {{'
    start = terms_ts.find(marker)
    if start < 0:
        raise ValueError(f"Locale block {locale!r} not found in terms-data.ts")
    block_start = start + len(marker)
    # Match closing "  }," at 2-space indentation level
    end_match = re.search(r"\n  \},", terms_ts[block_start:])
    if not end_match:
        raise ValueError(f"Could not find end of locale block {locale!r}")
    block = terms_ts[block_start : block_start + end_match.start()]
    pairs = re.findall(r'^\s*"(\d+)":\s*\["((?:[^"\\]|\\.)*)"', block, re.MULTILINE)
    result: dict[str, str] = {}
    for card_id, raw_name in pairs:
        result[card_id] = json.loads(f'"{raw_name}"')
    return result


def fetch_preset_localized_names(
    classic_root: Path,
    *,
    output_root: Path | None = None,
) -> list[dict[str, str]]:
    """Read-only Node/Vite SSR dump of localized names for all 8 official presets."""
    _, cwd, env = _classic_node_subprocess_options(
        classic_root, output_root=output_root
    )
    script = """
import {withRuntime} from './tools/runtime.mjs';
await withRuntime(async load => {
  const {setLocale} = await load('i18n/index');
  const {presetName} = await load('i18n/game-labels');
  const out = [];
  for (let i = 0; i < 8; i++) {
    setLocale('en');
    const en = presetName(i);
    setLocale('zh-TW');
    const zhTw = presetName(i);
    setLocale('ja');
    const ja = presetName(i);
    out.push({en, zhTw, ja});
  }
  process.stdout.write(JSON.stringify(out) + '\\n');
});
"""
    proc = subprocess.run(
        ["node", "--input-type=module", "-e", script],
        cwd=cwd,
        env=env,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
        timeout=60,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"Preset i18n snapshot failed (code={proc.returncode}): {proc.stderr}"
        )
    for line in reversed(proc.stdout.splitlines()):
        stripped = line.strip()
        if stripped.startswith("["):
            return json.loads(stripped)
    raise RuntimeError(f"No JSON array in preset i18n stdout: {proc.stdout!r}")


def export_cards_and_i18n(
    classic_root: Path,
    output_root: Path,
    cli: QbCliClient,
) -> dict[str, Any]:
    pkg = json.loads((classic_root / "package.json").read_text(encoding="utf-8"))
    source_version = str(pkg["version"])

    catalog_path = classic_root / "data" / "card-catalog.json"
    catalog_bytes = catalog_path.read_bytes()
    source_sha256 = hashlib.sha256(catalog_bytes).hexdigest()
    catalog = json.loads(catalog_bytes.decode("utf-8"))

    # Extract i18n card name tables (en, zh-CN, zh-TW, ja) covering all 166 cards
    terms_ts = (classic_root / "src" / "i18n" / "terms-data.ts").read_text(encoding="utf-8")
    en_raw = extract_locale_card_names(terms_ts, "en")
    zh_raw = extract_locale_card_names(terms_ts, "zh-CN")
    zh_tw_raw = extract_locale_card_names(terms_ts, "zh-TW")
    ja_raw = extract_locale_card_names(terms_ts, "ja")

    # Cross-check runtime engine cards & presets via qb-cli.mjs
    cli_resp = cli.execute([{"op": "cards"}])
    if not cli_resp.get("ok"):
        raise RuntimeError(f"qb-cli cards query failed: {cli_resp}")
    runtime_cards = cli_resp["results"][0]["result"]

    runtime_by_id = {
        int(c["id"]): c for c in runtime_cards["numbered"] + runtime_cards["tokens"]
    }

    cards_out: list[dict[str, Any]] = []
    for row in sorted(catalog["cards"], key=lambda r: int(r["id"])):
        if not row.get("rulesImplemented") or "rules" not in row:
            raise ValueError(f"Card #{row.get('id')} is missing rules in card-catalog.json")
        rules = row["rules"]
        cid = int(rules["id"])
        if runtime_by_id.get(cid) != rules:
            raise ValueError(f"Catalog/runtime mismatch on card #{cid}")
        key = str(cid)
        if key not in zh_tw_raw or key not in ja_raw:
            raise ValueError(f"Missing zh-TW/ja localization for card #{key}")
        entry = normalize_card(rules)
        entry["name_zh_tw"] = zh_tw_raw[key]
        entry["name_ja"] = ja_raw[key]
        cards_out.append(entry)

    tokens_out: list[dict[str, Any]] = []
    for row in catalog["tokens"]:
        tid = int(row["id"])
        rt = runtime_by_id.get(tid)
        if rt is None:
            raise ValueError(f"Token #{tid} missing from runtime engine")
        # Compare all rule fields (catalog token adds generatedBy & sources)
        for key in ("id", "name", "cost", "power", "influence", "abilities", "rarity"):
            if row.get(key) != rt.get(key):
                raise ValueError(f"Catalog/runtime mismatch on token #{tid} field {key}")
        generated_by = row.get("generatedBy", [])
        tkey = str(tid)
        if tkey not in zh_tw_raw or tkey not in ja_raw:
            raise ValueError(f"Missing zh-TW/ja localization for token #{tkey}")
        entry = normalize_card(rt, generated_by=generated_by)
        entry["name_zh_tw"] = zh_tw_raw[tkey]
        entry["name_ja"] = ja_raw[tkey]
        tokens_out.append(entry)

    presets_raw = runtime_cards["presets"]
    if len(presets_raw) != len(PRESET_IDS):
        raise ValueError(f"Expected {len(PRESET_IDS)} presets, found {len(presets_raw)}")
    preset_i18n = fetch_preset_localized_names(classic_root, output_root=output_root)
    if len(preset_i18n) != len(PRESET_IDS):
        raise ValueError(f"Expected {len(PRESET_IDS)} localized preset names, found {len(preset_i18n)}")
    presets_out = [
        {
            "id": PRESET_IDS[idx],
            "name": str(preset["name"]),
            "name_en": str(preset_i18n[idx]["en"]),
            "name_zh_tw": str(preset_i18n[idx]["zhTw"]),
            "name_ja": str(preset_i18n[idx]["ja"]),
            "cards": [int(cid) for cid in preset["cards"]],
        }
        for idx, preset in enumerate(presets_raw)
    ]

    cards_v1 = {
        "schema_version": SCHEMA_VERSION,
        "source_project": "FF7QueensBloodClassic",
        "source_version": source_version,
        "source_sha256": source_sha256,
        "rules_version": RULES_VERSION,
        "cards": cards_out,
        "tokens": tokens_out,
        "presets": presets_out,
    }
    write_json(output_root / "assets" / "data" / "cards.v1.json", cards_v1)

    ordered_all = cards_out + tokens_out
    en_out: dict[str, str] = {}
    zh_out: dict[str, str] = {}
    for entry in ordered_all:
        key = str(entry["id"])
        if key not in en_raw:
            raise ValueError(f"Missing en localization for card #{key}")
        if key not in zh_raw:
            raise ValueError(f"Missing zh-CN localization for card #{key}")
        if en_raw[key] != entry["name"]:
            raise ValueError(
                f"English name mismatch for #{key}: terms={en_raw[key]!r} vs catalog={entry['name']!r}"
            )
        en_out[key] = en_raw[key]
        zh_out[key] = zh_raw[key]

    write_json(output_root / "assets" / "i18n" / "cards.en.json", en_out)
    write_json(output_root / "assets" / "i18n" / "cards.zh-CN.json", zh_out)

    return cards_v1


def compact_board_summary(state: dict[str, Any]) -> list[list[Any]]:
    """Compact deterministic 3x5 board summary for intermediate step checkpoints."""
    rows_out: list[list[Any]] = []
    for row in state["board"]:
        row_items = []
        for tile in row:
            card = tile["card"]
            if card is not None:
                row_items.append(
                    [card["owner"], card["id"], card["instanceId"], card["power"]]
                )
            elif tile["pawns"] > 0:
                row_items.append([tile["owner"], "p", tile["pawns"]])
            else:
                row_items.append(None)
        rows_out.append(row_items)
    return rows_out


def export_legacy_fixtures(
    classic_root: Path,
    output_root: Path,
    cli: QbCliClient,
    source_version: str,
) -> dict[str, Any]:
    fixtures_dir = classic_root / "tests" / "fixtures"
    cases: list[dict[str, Any]] = []

    def run_replay_fixture(
        case_id: str,
        source_file: str,
        description: str,
        replay_obj: dict[str, Any],
        *,
        extra_meta: dict[str, Any] | None = None,
    ) -> None:
        resp = cli.execute(
            [
                {"op": "restoreReplay", "replay": replay_obj},
                {"op": "score"},
                {"op": "state"},
            ]
        )
        if not resp.get("ok"):
            raise RuntimeError(f"Legacy replay fixture {case_id} failed: {resp}")
        score_res = resp["results"][1]["result"]
        state_res = resp["results"][2]["result"]
        entry: dict[str, Any] = {
            "id": case_id,
            "source_fixture": source_file,
            "description": description,
            "kind": "replay",
            "rules_version": state_res.get("rulesVersion", "qb-classic-m3-v1"),
            "input": {"replay": replay_obj},
            "expected": {
                "final_phase": state_res["phase"],
                "event_count": len(state_res["events"]),
                "outcome": {
                    "rows": score_res["rows"],
                    "bonuses": score_res["bonuses"],
                    "scores": score_res["scores"],
                    "winner": score_res["winner"],
                },
                "state": state_res,
            },
        }
        if extra_meta:
            entry["meta"] = extra_meta
        cases.append(entry)

    # 1. ui-chain-701.json (Replay v1, 40 commands, 155 events, 0:24)
    ui_chain = json.loads((fixtures_dir / "ui-chain-701.json").read_text(encoding="utf-8"))
    run_replay_fixture(
        "legacy_ui_chain_701",
        "tests/fixtures/ui-chain-701.json",
        "Browser-exported Replay v1 full match (seed 701, 40 commands, 155 events, 0:24)",
        ui_chain,
    )

    # 2. m2-gi-nattak.json (Replay v2, 3 commands, 15 events, 46:0)
    gi_nattak = json.loads((fixtures_dir / "m2-gi-nattak.json").read_text(encoding="utf-8"))
    run_replay_fixture(
        "legacy_m2_gi_nattak",
        "tests/fixtures/m2-gi-nattak.json",
        "M2 Replay v2 Gi Nattak replacement aura snapshot (3 commands, 15 events, 46:0)",
        gi_nattak,
    )

    # 3. m6-a1-legacy-saves.json (pre-m6-v1 & pre-m6-v2 under qb-classic-m3-v1)
    legacy_saves = json.loads(
        (fixtures_dir / "m6-a1-legacy-saves.json").read_text(encoding="utf-8")
    )
    for save in legacy_saves["saves"]:
        run_replay_fixture(
            f"legacy_save_{save['id'].replace('-', '_')}",
            "tests/fixtures/m6-a1-legacy-saves.json",
            f"Legacy save {save['id']} ({save['deckName']}, rulesVersion={save['rulesVersion']})",
            save["replay"],
            extra_meta={
                "save_id": save["id"],
                "save_check": save["check"],
                "baseline": legacy_saves["baseline"],
            },
        )

    # 4. auto-pass-*.json (operation bundles)
    for fname in (
        "auto-pass-full-board.json",
        "auto-pass-normal.json",
        "auto-pass-replacement.json",
    ):
        raw = json.loads((fixtures_dir / fname).read_text(encoding="utf-8"))
        ops = list(raw["operations"])
        resp = cli.execute(ops + [{"op": "state"}])
        if not resp.get("ok"):
            raise RuntimeError(f"Auto-pass fixture {fname} failed: {resp}")
        legal_res = next(r["result"] for r in resp["results"] if r["op"] == "legal")
        score_res = next(r["result"] for r in resp["results"] if r["op"] == "score")
        state_res = resp["results"][-1]["result"]
        cases.append(
            {
                "id": f"legacy_{fname.removesuffix('.json').replace('-', '_')}",
                "source_fixture": f"tests/fixtures/{fname}",
                "description": f"Legacy CLI operation bundle {fname}",
                "kind": "position_ops",
                "rules_version": state_res.get("rulesVersion", RULES_VERSION),
                "input": {"operations": ops},
                "expected": {
                    "legal_moves": legal_res,
                    "final_phase": state_res["phase"],
                    "event_count": len(state_res["events"]),
                    "outcome": {
                        "rows": score_res["rows"],
                        "bonuses": score_res["bonuses"],
                        "scores": score_res["scores"],
                        "winner": score_res["winner"],
                    },
                    "state": state_res,
                },
            }
        )

    # 5. match-effect-positions.json (all 9 named effect positions)
    effect_positions = json.loads(
        (fixtures_dir / "match-effect-positions.json").read_text(encoding="utf-8")
    )
    for key, spec in effect_positions.items():
        ops: list[dict[str, Any]] = [{"op": "importPosition", "position": spec["position"]}]
        if "move" in spec:
            m = spec["move"]
            ops.append(
                {
                    "op": "play",
                    "player": spec["position"].get("turn", 0),
                    "handIndex": m["handIndex"],
                    "row": m["row"],
                    "col": m["col"],
                }
            )
        elif key == "scoring":
            ops.append({"op": "pass", "player": 0})
        elif key == "both-pass":
            ops.append({"op": "pass", "player": 0})
            ops.append({"op": "pass", "player": 1})

        resp = cli.execute(ops + [{"op": "score"}, {"op": "replay"}, {"op": "state"}])
        if not resp.get("ok"):
            raise RuntimeError(f"match-effect-positions[{key}] failed: {resp}")
        score_res = resp["results"][-3]["result"]
        replay_res = resp["results"][-2]["result"]
        state_res = resp["results"][-1]["result"]
        cases.append(
            {
                "id": f"legacy_effect_{key.replace('-', '_')}",
                "source_fixture": "tests/fixtures/match-effect-positions.json",
                "description": f"match-effect-positions.{key}: {spec['title']}",
                "kind": "position_ops",
                "rules_version": state_res.get("rulesVersion", RULES_VERSION),
                "input": {"operations": ops},
                "expected": {
                    "final_phase": state_res["phase"],
                    "event_count": len(state_res["events"]),
                    "outcome": {
                        "rows": score_res["rows"],
                        "bonuses": score_res["bonuses"],
                        "scores": score_res["scores"],
                        "winner": score_res["winner"],
                    },
                    "replay": replay_res,
                    "state": state_res,
                },
            }
        )

    corpus = {
        "schema_version": SCHEMA_VERSION,
        "corpus_kind": "fixtures_legacy",
        "source_project": "FF7QueensBloodClassic",
        "source_version": source_version,
        "rules_version": RULES_VERSION,
        "case_count": len(cases),
        "cases": cases,
    }
    write_json(output_root / "tests" / "differential" / "fixtures_legacy.json", corpus)
    return corpus


def _unit(
    card_id: int, owner: int, row: int, col: int, permanent_delta: int = 0, **extra: Any
) -> dict[str, Any]:
    tile: dict[str, Any] = {
        "row": row,
        "col": col,
        "owner": owner,
        "cardId": card_id,
    }
    if permanent_delta != 0:
        tile["permanentDelta"] = permanent_delta
    tile.update(extra)
    return tile


def _pawn(owner: int, row: int, col: int, pawns: int = 3, **extra: Any) -> dict[str, Any]:
    tile: dict[str, Any] = {
        "row": row,
        "col": col,
        "owner": owner,
        "pawns": pawns,
    }
    tile.update(extra)
    return tile


def _flip(owner: int, col: int) -> int:
    return col if owner == 0 else 4 - col


def build_probe_definitions(presets: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Build 44+ targeted rule-boundary probes spanning every core mechanism."""
    starter = presets[0]["cards"]
    probes: list[dict[str, Any]] = []

    def add_ok(
        probe_id: str,
        category: str,
        description: str,
        operations: list[dict[str, Any]],
        *,
        check_replay: bool = True,
        record_legal: bool = False,
    ) -> None:
        probes.append(
            {
                "id": probe_id,
                "category": category,
                "description": description,
                "expect_error": False,
                "operations": operations,
                "check_replay": check_replay,
                "record_legal": record_legal,
            }
        )

    def add_err(
        probe_id: str,
        category: str,
        description: str,
        setup_operations: list[dict[str, Any]],
        failing_operation: dict[str, Any],
        expected_error_substring: str,
    ) -> None:
        probes.append(
            {
                "id": probe_id,
                "category": category,
                "description": description,
                "expect_error": True,
                "setup_operations": setup_operations,
                "failing_operation": failing_operation,
                "expected_error_substring": expected_error_substring,
            }
        )

    # --- 1. Mirroring, Edge Clipping, Contested Capture & PawnBoost ---
    for owner in (0, 1):
        enemy = 1 - owner
        f = lambda c, o=owner: _flip(o, c)
        hands_elph = [[11, 14], []] if owner == 0 else [[], [11, 14]]
        add_ok(
            f"mirror_influence_edge_clip_p{owner + 1}",
            "mirroring",
            f"P{owner + 1} Elphadunk (#11) & Quetzalcoatl (#14) mirrored influence & edge clipping (no abs wrap)",
            [
                {
                    "op": "importPosition",
                    "position": {
                        "seed": 1001 + owner,
                        "turn": owner,
                        "hands": hands_elph,
                        "decks": [[], []],
                        "board": [_pawn(owner, 1, f(2), 2), _pawn(owner, 1, f(4), 2)],
                    },
                },
                {"op": "play", "player": owner, "handIndex": 0, "row": 1, "col": f(2)},
                {"op": "pass", "player": enemy},
                {"op": "play", "player": owner, "handIndex": 0, "row": 1, "col": f(4)},
            ],
        )

        hands_cap = [[98, 85], []] if owner == 0 else [[], [98, 85]]
        add_ok(
            f"capture_rank_preserve_and_pawn_boost_p{owner + 1}",
            "influence",
            f"P{owner + 1} Titan (#98 pawnBoost=2) & Adamantoise (#85 pawnBoost=3) capture enemy rank verbatim & cap ally at 3",
            [
                {
                    "op": "importPosition",
                    "position": {
                        "seed": 1010 + owner,
                        "turn": owner,
                        "hands": hands_cap,
                        "decks": [[], []],
                        "board": [
                            _pawn(owner, 1, f(0), 2),
                            _pawn(owner, 0, f(0), 2),
                            _pawn(owner, 2, f(0), 1),
                            _pawn(enemy, 1, f(1), 3),
                            _unit(7, enemy, 0, f(1)),
                            _pawn(owner, 1, f(2), 3),
                        ],
                    },
                },
                {"op": "play", "player": owner, "handIndex": 0, "row": 1, "col": f(0)},
                {"op": "pass", "player": enemy},
                {"op": "play", "player": owner, "handIndex": 0, "row": 1, "col": f(2)},
            ],
        )

        # Archdragon kills before influence spread
        hands_arch = [[20], []] if owner == 0 else [[], [20]]
        add_ok(
            f"entry_before_influence_archdragon_p{owner + 1}",
            "timing",
            f"P{owner + 1} Archdragon (#20) kills front enemy before claiming newly emptied tile with pawn",
            [
                {
                    "op": "importPosition",
                    "position": {
                        "seed": 1020 + owner,
                        "turn": owner,
                        "hands": hands_arch,
                        "decks": [[], []],
                        "board": [_pawn(owner, 1, f(0), 1), _unit(1, enemy, 1, f(1))],
                    },
                },
                {"op": "play", "player": owner, "handIndex": 0, "row": 1, "col": f(0)},
            ],
        )

    # Entry damage respects aura; surviving enemy tile is not captured
    add_ok(
        "entry_damage_respects_aura_survival",
        "timing",
        "Archdragon (#20) entry -3 vs aura-supported Security Officer (1+2+1=4 -> survives at 1)",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1025,
                    "turn": 0,
                    "hands": [[20], []],
                    "decks": [[], []],
                    "board": [
                        _pawn(0, 0, 0, 1),
                        _unit(1, 1, 0, 1, permanent_delta=1),
                        _unit(13, 1, 1, 1),
                    ],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 0, "col": 0},
        ],
    )

    # --- 2. Simultaneous Lethal Wave, Aura Collapse, Dead-Source Chain ---
    add_ok(
        "simultaneous_lethal_wave_observers",
        "lethal_wave",
        "Capparwire (#26) kills Tonberry King (#35) & Heatseeker (#40) simultaneously; #35 never buffs, #43 grows +2, #40 adds token",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1030,
                    "turn": 0,
                    "hands": [[26], []],
                    "decks": [[], []],
                    "board": [
                        _pawn(0, 1, 0, 1),
                        _unit(35, 1, 0, 0),
                        _unit(40, 1, 2, 0),
                        _unit(43, 0, 1, 2),
                    ],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 0},
        ],
    )

    add_ok(
        "aura_collapse_second_lethal_wave",
        "aura_collapse",
        "Archdragon (#20) kills Crystalline Crab (#13), collapsing aura sustaining Levrikon (#7, -2) into a second lethal wave",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1031,
                    "turn": 0,
                    "hands": [[20], []],
                    "decks": [[], []],
                    "board": [
                        _pawn(0, 1, 0, 1),
                        _unit(13, 1, 1, 1),
                        _unit(7, 1, 0, 1, permanent_delta=-2),
                    ],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 0},
        ],
    )

    add_ok(
        "double_bomb_chain_dead_source_coords",
        "lethal_wave",
        "Archdragon triggers Bomb (#41) -> Bomb (#41) chain, destroying Archdragon too while retaining dead-source coords",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1032,
                    "turn": 0,
                    "hands": [[20], []],
                    "decks": [[], []],
                    "board": [
                        _pawn(0, 1, 0, 1),
                        _unit(41, 1, 1, 1),
                        _unit(41, 1, 1, 2),
                        _unit(35, 1, 0, 4),
                    ],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 0},
        ],
    )

    add_ok(
        "mindflayer_kills_entering_mandragora_onplay_runs",
        "dead_source",
        "Mindflayer (#27) aura immediately kills entering Mandragora (#10), yet onPlay still adds token 1010 to hand",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1033,
                    "turn": 0,
                    "hands": [[10], []],
                    "decks": [[], []],
                    "board": [_unit(27, 0, 1, 0), _pawn(0, 0, 0, 1)],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 0, "col": 0},
        ],
    )

    # --- 3. Replacement Snapshots ---
    add_ok(
        "replacement_clears_modifiers_notifies_observers",
        "replacement",
        "Insectoid Chimera (#51) replaces buffed Heatseeker (#40, +4); clears permanentDelta, triggers #35 & adds token 1040",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1040,
                    "turn": 0,
                    "hands": [[51], []],
                    "decks": [[], []],
                    "board": [
                        _unit(40, 0, 1, 0, permanent_delta=4),
                        _unit(35, 0, 2, 2),
                        _unit(1, 1, 1, 1),
                    ],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 0},
        ],
        record_legal=True,
    )

    for owner in (0, 1):
        f = lambda c, o=owner: _flip(o, c)
        hands_g = [[59], []] if owner == 0 else [[], [59]]
        add_ok(
            f"replacement_griffon_aura_snapshot_p{owner + 1}",
            "replacement",
            f"P{owner + 1} Griffon (#59) snapshots aura-enhanced replaced power (7) to (+1,+1); new Griffon gets only live aura",
            [
                {
                    "op": "importPosition",
                    "position": {
                        "seed": 1042 + owner,
                        "turn": owner,
                        "hands": hands_g,
                        "decks": [[], []],
                        "board": [
                            _unit(7, owner, 1, f(2), permanent_delta=3),
                            _unit(13, owner, 2, f(2)),
                            _unit(1, owner, 0, f(3)),
                        ],
                    },
                },
                {"op": "play", "player": owner, "handIndex": 0, "row": 1, "col": f(2)},
            ],
        )

        hands_gn = [[123], []] if owner == 0 else [[], [123]]
        add_ok(
            f"replacement_gi_nattak_dual_row_p{owner + 1}",
            "replacement",
            f"P{owner + 1} Gi Nattak (#123) snapshots 20 power (incl. aura) and distributes to both above & below",
            [
                {
                    "op": "importPosition",
                    "position": {
                        "seed": 1044 + owner,
                        "turn": owner,
                        "hands": hands_gn,
                        "decks": [[], []],
                        "board": [
                            _unit(46, owner, 1, f(1), permanent_delta=14),
                            _unit(7, owner, 0, f(1)),
                            _unit(13, owner, 2, f(1)),
                        ],
                    },
                },
                {"op": "play", "player": owner, "handIndex": 0, "row": 1, "col": f(1)},
            ],
        )

    add_ok(
        "replacement_gi_specter_negative_inherit",
        "replacement",
        "Gi Specter (#67) negative replacedPower factor=-1 affects both sides and clips at edges",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1046,
                    "turn": 0,
                    "hands": [[67], []],
                    "decks": [[], []],
                    "board": [
                        _unit(1, 0, 1, 1, permanent_delta=4),
                        _unit(11, 1, 2, 2, permanent_delta=2),
                    ],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 1},
        ],
    )

    add_ok(
        "replacement_yuffie_and_gilgamesh_negative",
        "replacement",
        "Yuffie (#91) & Gilgamesh (#106) negative replacement snapshots with ring & corner patterns",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1047,
                    "turn": 0,
                    "hands": [[91, 106], []],
                    "decks": [[], []],
                    "board": [
                        _unit(21, 0, 1, 2),
                        _unit(11, 1, 0, 1, permanent_delta=3),
                        _unit(11, 1, 0, 3, permanent_delta=3),
                        _unit(11, 1, 2, 0, permanent_delta=6),
                        _unit(11, 1, 2, 4, permanent_delta=6),
                    ],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 2},
            {"op": "pass", "player": 1},
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 2},
        ],
    )

    full_board_tiles = [
        _unit(7, 0 if c < 3 else 1, r, c) for r in range(3) for c in range(5)
    ]
    add_ok(
        "replacement_full_board_remains_playable",
        "replacement",
        "Full 15-card board still allows allied replacement with #51 while rejecting normal #1",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1048,
                    "turn": 0,
                    "hands": [[1, 51], []],
                    "decks": [[], []],
                    "board": full_board_tiles,
                },
            },
            {"op": "play", "player": 0, "handIndex": 1, "row": 1, "col": 1},
        ],
        record_legal=True,
    )

    # --- 4. #066 Two Face Conditional Aura & UNSTABLE_AURA ---
    for owner in (0, 1):
        enemy = 1 - owner
        f = lambda c, o=owner: _flip(o, c)
        hands_tf = [[13], [60]] if owner == 0 else [[60], [13]]
        add_ok(
            f"two_face_conditional_aura_toggle_p{owner + 1}",
            "conditional_aura",
            f"P{owner + 1} Two Face (#66) activates +4 to both sides when enhanced by #13, then disables when #60 kills #13",
            [
                {
                    "op": "importPosition",
                    "position": {
                        "seed": 1060 + owner,
                        "turn": owner,
                        "hands": hands_tf,
                        "decks": [[], []],
                        "board": [
                            _unit(66, owner, 1, f(2)),
                            _unit(11, enemy, 0, f(2)),
                            _pawn(owner, 2, f(2), 3),
                            _pawn(enemy, 1, f(3), 3),
                        ],
                    },
                },
                {"op": "play", "player": owner, "handIndex": 0, "row": 2, "col": f(2)},
                {"op": "play", "player": enemy, "handIndex": 0, "row": 1, "col": f(3)},
            ],
        )

    add_ok(
        "two_face_enfeebled_no_stack",
        "conditional_aura",
        "Enfeebled Two Face (#66, -1) weakens both sides -4 and does not re-stack after subsequent plays",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1062,
                    "turn": 0,
                    "hands": [[1], []],
                    "decks": [[], []],
                    "board": [
                        _unit(66, 0, 1, 2, permanent_delta=-1),
                        _unit(11, 0, 0, 2, permanent_delta=2),
                        _unit(11, 1, 2, 2, permanent_delta=2),
                        _pawn(0, 0, 0, 1),
                    ],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 0, "col": 0},
        ],
    )

    add_err(
        "two_face_unstable_aura_atomic_error",
        "conditional_aura",
        "Opposing enhanced & enfeebled Two Face (#66) oscillates -> UNSTABLE_AURA atomic rejection without mutating session",
        [{"op": "create", "seed": 7}],
        {
            "op": "importPosition",
            "position": {
                "board": [
                    _unit(66, 0, 1, 2, permanent_delta=1),
                    _unit(66, 1, 0, 2, permanent_delta=-1),
                ],
                "hands": [[], []],
            },
        },
        "UNSTABLE_AURA",
    )

    # --- 5. #086 Cloud Threshold & FirstEnhanced / FirstEnfeebled ---
    add_ok(
        "cloud_threshold_fires_once",
        "threshold",
        "Cloud (#86) hits threshold 7 via Loveless (#139) -> +2 adjacent allies once; further boost to 9 via #13 does not re-fire",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1086,
                    "turn": 0,
                    "hands": [[139, 13], []],
                    "decks": [[], []],
                    "board": [
                        _unit(86, 0, 1, 2, permanent_delta=3),
                        _unit(7, 0, 0, 2),
                        _pawn(0, 1, 1, 1),
                        _pawn(0, 2, 2, 1),
                    ],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 1},
            {"op": "pass", "player": 1},
            {"op": "play", "player": 0, "handIndex": 0, "row": 2, "col": 2},
        ],
    )

    add_ok(
        "amphidex_first_enhanced_once_across_aura_loss",
        "status_trigger",
        "Amphidex (#48) triggers firstEnhanced once on entering Spearhawk (#31) aura; survives aura loss & return without re-triggering",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1087,
                    "turn": 0,
                    "hands": [[48, 1, 31], [39]],
                    "decks": [[], []],
                    "board": [
                        _pawn(0, 2, 2, 1),
                        _pawn(0, 1, 1, 1),
                        _unit(31, 0, 1, 2),
                        _unit(7, 0, 0, 2),
                        _pawn(1, 1, 3, 2),
                    ],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 2, "col": 2},
            {"op": "play", "player": 1, "handIndex": 0, "row": 1, "col": 3},
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 1},
            {"op": "pass", "player": 1},
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 2},
        ],
    )

    add_ok(
        "reapertail_first_enfeebled_chains_once",
        "status_trigger",
        "Reapertail (#61) firstEnfeebled by Capparwire (#26) kills two enemies once and never re-triggers",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1088,
                    "turn": 1,
                    "hands": [[1], [26]],
                    "decks": [[], []],
                    "board": [
                        _unit(61, 0, 2, 2),
                        _unit(7, 1, 1, 3),
                        _unit(7, 1, 0, 3),
                        _pawn(1, 1, 2, 1),
                        _pawn(0, 1, 0, 1),
                    ],
                },
            },
            {"op": "play", "player": 1, "handIndex": 0, "row": 1, "col": 2},
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 0},
        ],
    )

    add_ok(
        "lethal_first_enfeebled_cancelled",
        "status_trigger",
        "Lethal hit by Archdragon (#20) on Reapertail (#61) cancels pending firstEnfeebled trigger (dead source check)",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1089,
                    "turn": 1,
                    "hands": [[], [20]],
                    "decks": [[], []],
                    "board": [
                        _unit(61, 0, 2, 2),
                        _unit(11, 1, 0, 3),
                        _pawn(1, 2, 3, 1),
                    ],
                },
            },
            {"op": "play", "player": 1, "handIndex": 0, "row": 2, "col": 3},
        ],
    )

    # --- 6. Dynamic Scalers & statusPower Isolation ---
    for owner in (0, 1):
        enemy = 1 - owner
        f = lambda c, o=owner: _flip(o, c)
        hands_dyn = [[], [20]] if owner == 0 else [[20], []]
        add_ok(
            f"dynamic_scalers_status_isolation_p{owner + 1}",
            "dynamic",
            f"P{owner + 1} Chocobo & Moogle (#107) + Ifrit (#95): dynamic growth never alters statusPower or feeds other scalers",
            [
                {
                    "op": "importPosition",
                    "position": {
                        "seed": 1090 + owner,
                        "turn": enemy,
                        "hands": hands_dyn,
                        "decks": [[], []],
                        "board": [
                            _unit(7, owner, 0, f(0), permanent_delta=1),
                            _unit(107, owner, 1, f(1)),
                            _unit(95, owner, 2, f(4)),
                            _pawn(enemy, 0, f(1), 1),
                        ],
                    },
                },
                {"op": "play", "player": enemy, "handIndex": 0, "row": 0, "col": f(1)},
            ],
        )

    add_ok(
        "dynamic_enfeebled_and_adjudicator_disjoint",
        "dynamic",
        "Shadowblood Queen (#145), Alexander (#103), Chimera (#46) & Adjudicator (#75) count sides & disjoint statuses accurately",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1092,
                    "turn": 0,
                    "hands": [[20], []],
                    "decks": [[], []],
                    "board": [
                        _unit(11, 0, 0, 2, permanent_delta=-1),
                        _unit(11, 1, 1, 3, permanent_delta=-1),
                        _unit(7, 0, 0, 0, permanent_delta=2),
                        _unit(145, 0, 1, 0),
                        _unit(103, 0, 2, 0),
                        _unit(46, 0, 2, 1),
                        _unit(75, 0, 2, 2),
                        _pawn(0, 1, 2, 1),
                    ],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 2},
        ],
    )

    # --- 7. Spawners (#096 Shiva, #105 Bahamut Arisen, #134 J-Squad) & Hand Tokens ---
    for owner in (0, 1):
        enemy = 1 - owner
        f = lambda c, o=owner: _flip(o, c)
        hands_shiva = [[96], []] if owner == 0 else [[], [96]]
        add_ok(
            f"shiva_spawn_by_rank_p{owner + 1}",
            "spawn",
            f"P{owner + 1} Shiva (#96) spawns Diamond Dust 2/4/6 on empty allied tiles only; Sea Devil (#32) counts only Shiva",
            [
                {
                    "op": "importPosition",
                    "position": {
                        "seed": 1096 + owner,
                        "turn": owner,
                        "hands": hands_shiva,
                        "decks": [[], []],
                        "board": [
                            _pawn(owner, 1, f(0), 2),
                            _pawn(owner, 0, f(1), 1),
                            _pawn(owner, 1, f(1), 2),
                            _pawn(owner, 2, f(1), 3),
                            _pawn(owner, 0, f(0), 1),
                            _unit(32, owner, 2, f(0)),
                            _pawn(enemy, 1, f(4), 2),
                        ],
                    },
                },
                {"op": "play", "player": owner, "handIndex": 0, "row": 1, "col": f(0)},
            ],
        )

    add_ok(
        "bahamut_arisen_spawn_and_destroy",
        "spawn",
        "Bahamut Arisen (#105) spawns Elemental r1/r2/r3 (2051/2052/2053); replacing Elemental r3 fires deathrattle +3 to adjacent",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1105,
                    "turn": 0,
                    "hands": [[105, 51], []],
                    "decks": [[], []],
                    "board": [
                        _pawn(0, 1, 0, 3),
                        _pawn(0, 0, 0, 3),
                        _pawn(0, 2, 0, 1),
                        _pawn(0, 2, 1, 2),
                        _unit(7, 1, 0, 1),
                    ],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 0},
            {"op": "pass", "player": 1},
            {"op": "play", "player": 0, "handIndex": 0, "row": 0, "col": 0},
        ],
    )

    for owner in (0, 1):
        enemy = 1 - owner
        f = lambda c, o=owner: _flip(o, c)
        hands_j = [[134], []] if owner == 0 else [[], [134]]
        add_ok(
            f"jsquad_mixed_rank_batch_p{owner + 1}",
            "spawn",
            f"P{owner + 1} J-Squad (#134) spawns Hype Johnnys I/II/III (1134/2134/3134), stacks far auras; #32 counts only #134",
            [
                {
                    "op": "importPosition",
                    "position": {
                        "seed": 1134 + owner,
                        "turn": owner,
                        "hands": hands_j,
                        "decks": [[], []],
                        "board": [
                            _pawn(owner, 1, f(4), 3),
                            _pawn(owner, 0, f(0), 1),
                            _pawn(owner, 0, f(2), 2),
                            _pawn(owner, 2, f(2), 3),
                            _unit(7, owner, 2, f(0)),
                            _unit(7, enemy, 0, f(4)),
                            _unit(32, owner, 1, f(0)),
                        ],
                    },
                },
                {"op": "play", "player": owner, "handIndex": 0, "row": 1, "col": f(4)},
            ],
        )

    add_ok(
        "jsquad_mindflayer_support_collapse",
        "spawn",
        "J-Squad (#134) batch stabilizes under Mindflayer (#27), then Cockatrice (#39) killing Johnny I collapses Johnny II",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1136,
                    "turn": 0,
                    "hands": [[134], [39]],
                    "decks": [[], []],
                    "board": [
                        _pawn(0, 1, 4, 3),
                        _pawn(0, 0, 2, 1),
                        _pawn(0, 2, 2, 2),
                        _unit(27, 0, 1, 2),
                        _unit(35, 0, 1, 0),
                        _pawn(1, 0, 3, 2),
                    ],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 4},
            {"op": "play", "player": 1, "handIndex": 0, "row": 0, "col": 3},
        ],
    )

    add_ok(
        "jsquad_mother_replace_independence",
        "spawn",
        "Replacing J-Squad (#134) leaves spawned Hype Johnnys II independent and does not respawn",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1137,
                    "turn": 0,
                    "hands": [[134, 51], []],
                    "decks": [[], []],
                    "board": [
                        _pawn(0, 1, 0, 3),
                        _pawn(0, 0, 2, 2),
                        _unit(7, 0, 2, 2),
                    ],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 0},
            {"op": "pass", "player": 1},
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 0},
        ],
    )

    add_ok(
        "grangalan_multi_gen_token_chain",
        "hand_tokens",
        "Grangalan (#56) -> Grangalan Junior (1056) -> Baby Grangalan (2056) multi-generation chain + turn draw",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1156,
                    "turn": 0,
                    "hands": [[56], []],
                    "decks": [[7], []],
                    "board": [_pawn(0, 1, 0, 3), _pawn(0, 0, 0, 2)],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 0},
            {"op": "pass", "player": 1},
            {"op": "play", "player": 0, "handIndex": 0, "row": 0, "col": 0},
        ],
    )

    add_ok(
        "dual_hand_tokens_moogle_trio_and_corneo",
        "hand_tokens",
        "Moogle Trio (#110) & Don Corneo & Abzu (#125) each add 2 distinct tokens before normal turn draw",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1157,
                    "turn": 0,
                    "hands": [[110, 125], []],
                    "decks": [[7, 8], []],
                    "board": [_pawn(0, 1, 0, 2), _pawn(0, 0, 0, 2)],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 0},
            {"op": "pass", "player": 1},
            {"op": "play", "player": 0, "handIndex": 0, "row": 0, "col": 0},
            {"op": "pass", "player": 1},
        ],
    )

    # --- 8. Direct Destruction & Scoring Policies (#142, #53, #88) ---
    add_ok(
        "direct_destroy_cockatrice_and_sephiroth",
        "destroy",
        "Cockatrice (#39) & Sephiroth (#143) destroy high-power cards directly (reason=ability) regardless of power",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1143,
                    "turn": 0,
                    "hands": [[39, 143], []],
                    "decks": [[], []],
                    "board": [
                        _pawn(0, 1, 0, 2),
                        _unit(21, 1, 1, 1, permanent_delta=30),
                        _pawn(0, 1, 2, 3),
                        _unit(114, 1, 0, 2, permanent_delta=20),
                        _unit(114, 1, 2, 2, permanent_delta=20),
                    ],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 0},
            {"op": "pass", "player": 1},
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 2},
        ],
    )

    add_ok(
        "ultimate_party_animal_winner_takes_both",
        "scoring",
        "Ultimate Party Animal (#142) gives winning lanes loser's power, keeps ties at 0, never transfers losing laneBonus (#88)",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1142,
                    "turn": 0,
                    "hands": [[], []],
                    "decks": [[], []],
                    "board": [
                        _unit(142, 0, 0, 0),
                        _unit(7, 1, 0, 4),
                        _unit(7, 0, 1, 0),
                        _unit(7, 1, 1, 4),
                        _unit(88, 0, 2, 0),
                        _unit(7, 1, 2, 4),
                    ],
                },
            },
            {"op": "pass", "player": 0},
            {"op": "pass", "player": 1},
        ],
    )

    add_ok(
        "lane_bonus_maloceros_post_comparison",
        "scoring",
        "Maloceros (#53, +10 laneBonus) adds bonus only when strictly winning row, never rescues tie or loss",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1153,
                    "turn": 0,
                    "hands": [[], []],
                    "decks": [[], []],
                    "board": [
                        _unit(53, 0, 0, 0),
                        _unit(21, 1, 0, 4),  # 5 vs 5 tie -> 0:0
                        _unit(53, 0, 1, 0),
                        _unit(11, 1, 1, 4),  # 5 vs 4 win -> 15:0
                        _unit(53, 0, 2, 0),
                        _unit(21, 1, 2, 4, permanent_delta=1),  # 5 vs 6 loss -> 0:6
                    ],
                },
            },
            {"op": "pass", "player": 0},
            {"op": "pass", "player": 1},
        ],
    )

    # --- 9. Mulligan Streams (Determinism, Order Independence, Full/Zero, Invalid Rejection) ---
    add_ok(
        "mulligan_partial_p1_then_p2",
        "mulligan",
        "Mulligan partial swaps [1,3] & [0,4] in order P1 -> P2 (Mulberry32 independent stream check)",
        [
            {"op": "create", "decks": [starter, starter], "seed": 123, "firstPlayer": 0},
            {"op": "mulligan", "player": 0, "indices": [1, 3]},
            {"op": "mulligan", "player": 1, "indices": [0, 4]},
        ],
    )

    add_ok(
        "mulligan_partial_p2_then_p1_order_independent",
        "mulligan",
        "Mulligan partial swaps [0,4] & [1,3] in reversed order P2 -> P1 yields identical hands/decks to P1 -> P2",
        [
            {"op": "create", "decks": [starter, starter], "seed": 123, "firstPlayer": 0},
            {"op": "mulligan", "player": 1, "indices": [0, 4]},
            {"op": "mulligan", "player": 0, "indices": [1, 3]},
        ],
    )

    add_ok(
        "mulligan_full_and_zero_swap_p2_first",
        "mulligan",
        "Mulligan full swap [0,1,2,3,4] vs zero swap [] with P2 first player",
        [
            {"op": "create", "decks": [starter, starter], "seed": 4242, "firstPlayer": 1},
            {"op": "mulligan", "player": 0, "indices": [0, 1, 2, 3, 4]},
            {"op": "mulligan", "player": 1, "indices": []},
        ],
    )

    add_err(
        "mulligan_duplicate_index_atomic_reject",
        "mulligan",
        "Duplicate mulligan index [0,0] is rejected atomically without mutating state",
        [{"op": "create", "decks": [starter, starter], "seed": 123, "firstPlayer": 0}],
        {"op": "mulligan", "player": 0, "indices": [0, 0]},
        "Bad card indices",
    )

    add_err(
        "mulligan_out_of_range_atomic_reject",
        "mulligan",
        "Out-of-range mulligan index [5] is rejected atomically without mutating state",
        [{"op": "create", "decks": [starter, starter], "seed": 123, "firstPlayer": 0}],
        {"op": "mulligan", "player": 0, "indices": [5]},
        "Bad card indices",
    )

    # --- 10. Turn-Draw Lifecycle, Pass Reset, Empty Deck, Observers, Terrain & Error Atomicity ---
    add_ok(
        "turn_draw_pass_reset_and_double_pass_finish",
        "turn_lifecycle",
        "Pass hands draw to opponent, play resets pass counter, double pass ends match without extra draw",
        [
            {"op": "create", "decks": [starter, starter], "seed": 123, "firstPlayer": 0},
            {"op": "mulligan", "player": 0, "indices": []},
            {"op": "mulligan", "player": 1, "indices": []},
            {"op": "pass", "player": 0},
            {"op": "play", "player": 1, "handIndex": 1, "row": 0, "col": 4},
            {"op": "pass", "player": 0},
            {"op": "pass", "player": 1},
        ],
    )

    add_ok(
        "empty_deck_no_fabricated_draw",
        "turn_lifecycle",
        "Empty opponent draw pile allows legal play and emits zero CardAddedToHand draw events",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1200,
                    "turn": 0,
                    "hands": [[1], [7, 8]],
                    "decks": [[], []],
                    "board": [_pawn(0, 1, 0, 1)],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 0},
        ],
    )

    add_ok(
        "live_observers_non_retrospective_discard",
        "observers",
        "Midgardsormr (#113), Joker (#47), Tonberry King (#35) ignore pre-existing discard pile and grow only on live destruction",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1201,
                    "turn": 1,
                    "hands": [[], [20]],
                    "decks": [[], []],
                    "discard": [[], [1, 7]],
                    "board": [
                        _unit(113, 0, 2, 0),
                        _unit(47, 1, 0, 4),
                        _unit(35, 0, 2, 2),
                        _unit(1, 0, 1, 1),
                        _pawn(1, 1, 2, 1),
                    ],
                },
            },
            {"op": "play", "player": 1, "handIndex": 0, "row": 1, "col": 2},
        ],
    )

    add_ok(
        "hand_play_watchers_sea_devil_and_bagnadrana",
        "observers",
        "Sea Devil (#32 ally watcher) & Bagnadrana (#38 enemy watcher) increment on hand plays excluding self",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1202,
                    "turn": 0,
                    "hands": [[1], [7]],
                    "decks": [[], []],
                    "board": [
                        _unit(32, 0, 0, 0),
                        _unit(38, 1, 0, 4),
                        _pawn(0, 1, 0, 1),
                        _pawn(1, 1, 4, 1),
                    ],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 0},
            {"op": "play", "player": 1, "handIndex": 0, "row": 1, "col": 4},
        ],
    )

    add_ok(
        "terrain_tile_bonus_affects_status_power",
        "terrain",
        "Positive & negative tileBonus alters statusPower, activating firstEnhanced (#48) and feeding dynamic scalers (#107)",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 1203,
                    "turn": 0,
                    "hands": [[48], []],
                    "decks": [[], []],
                    "board": [
                        _pawn(0, 2, 0, 1, tileBonus=2),
                        _unit(7, 0, 0, 0),
                        _unit(107, 0, 1, 2),
                        _unit(11, 1, 1, 4, tileBonus=-2),
                    ],
                },
            },
            {"op": "play", "player": 0, "handIndex": 0, "row": 2, "col": 0},
        ],
    )

    add_err(
        "illegal_play_enemy_tile_atomic_reject",
        "error_atomicity",
        "Playing onto opponent tile is rejected atomically without mutating session state",
        [
            {
                "op": "importPosition",
                "position": {
                    "seed": 7,
                    "turn": 0,
                    "hands": [[1], []],
                    "decks": [[], []],
                    "board": [_pawn(0, 1, 0, 1), _pawn(1, 1, 4, 1)],
                },
            }
        ],
        {"op": "play", "player": 0, "handIndex": 0, "row": 1, "col": 4},
        "Illegal move",
    )

    add_err(
        "post_finish_action_atomic_reject",
        "error_atomicity",
        "Passing or playing after MatchEnded is rejected atomically",
        [
            {"op": "create", "decks": [starter, starter], "seed": 77, "firstPlayer": 0},
            {"op": "mulligan", "player": 0, "indices": []},
            {"op": "mulligan", "player": 1, "indices": []},
            {"op": "pass", "player": 0},
            {"op": "pass", "player": 1},
        ],
        {"op": "pass", "player": 0},
        "Not your turn",
    )

    add_err(
        "integer_overflow_atomic_reject",
        "error_atomicity",
        "Unsupported power overflow above MAX_SAFE_INTEGER is rejected atomically",
        [{"op": "create", "decks": [starter, starter], "seed": 1}],
        {
            "op": "importPosition",
            "position": {
                "board": [_unit(11, 0, 0, 0, permanent_delta=9007199254740991)],
                "hands": [[], []],
            },
        },
        "integer range",
    )

    return probes


def export_rule_probes(
    classic_root: Path,
    output_root: Path,
    cli: QbCliClient,
    presets: list[dict[str, Any]],
    source_version: str,
) -> dict[str, Any]:
    probe_defs = build_probe_definitions(presets)
    err_cli = QbCliClient(classic_root, output_root=output_root)
    frozen_probes: list[dict[str, Any]] = []

    try:
        for spec in probe_defs:
            if not spec["expect_error"]:
                ops = list(spec["operations"])
                exec_ops: list[dict[str, Any]] = []
                if spec.get("record_legal"):
                    exec_ops.append(ops[0])
                    exec_ops.append({"op": "legal"})
                    exec_ops.extend(ops[1:])
                else:
                    exec_ops.extend(ops)
                exec_ops.extend([{"op": "score"}, {"op": "replay"}, {"op": "state"}])

                resp = cli.execute(exec_ops)
                if not resp.get("ok"):
                    raise RuntimeError(f"Probe {spec['id']} unexpectedly failed: {resp}")
                results = resp["results"]
                score_res = results[-3]["result"]
                replay_res = results[-2]["result"]
                state_res = results[-1]["result"]

                # Round-trip replay idempotency verification
                if spec.get("check_replay", True):
                    rt_resp = cli.execute(
                        [{"op": "restoreReplay", "replay": replay_res}, {"op": "state"}]
                    )
                    if not rt_resp.get("ok"):
                        raise RuntimeError(f"Probe {spec['id']} replay round-trip failed: {rt_resp}")
                    if rt_resp["results"][1]["result"] != state_res:
                        raise RuntimeError(f"Probe {spec['id']} replay state mismatch")

                expected: dict[str, Any] = {
                    "ok": True,
                    "final_phase": state_res["phase"],
                    "event_count": len(state_res["events"]),
                    "outcome": {
                        "rows": score_res["rows"],
                        "bonuses": score_res["bonuses"],
                        "scores": score_res["scores"],
                        "winner": score_res["winner"],
                    },
                    "replay": replay_res,
                    "state": state_res,
                }
                if spec.get("record_legal"):
                    expected["legal_moves_after_setup"] = results[1]["result"]

                frozen_probes.append(
                    {
                        "id": spec["id"],
                        "category": spec["category"],
                        "description": spec["description"],
                        "expect_error": False,
                        "operations": ops,
                        "expected": expected,
                    }
                )
            else:
                setup_ops = list(spec["setup_operations"])
                fail_op = spec["failing_operation"]
                setup_resp = err_cli.execute(setup_ops + [{"op": "state"}])
                if not setup_resp.get("ok"):
                    raise RuntimeError(f"Error-probe {spec['id']} setup failed: {setup_resp}")
                before_state = setup_resp["results"][-1]["result"]

                fail_resp = err_cli.execute([fail_op])
                if fail_resp.get("ok"):
                    raise RuntimeError(f"Error-probe {spec['id']} unexpectedly succeeded!")
                err_info = fail_resp["results"][0]["error"]
                err_msg = str(err_info.get("message", ""))
                if spec["expected_error_substring"].lower() not in err_msg.lower():
                    raise RuntimeError(
                        f"Error-probe {spec['id']} got unexpected message {err_msg!r}, "
                        f"expected substring {spec['expected_error_substring']!r}"
                    )

                after_resp = err_cli.execute([{"op": "state"}])
                after_state = after_resp["results"][0]["result"]
                if after_state != before_state:
                    raise RuntimeError(f"Error-probe {spec['id']} mutated state on error!")

                frozen_probes.append(
                    {
                        "id": spec["id"],
                        "category": spec["category"],
                        "description": spec["description"],
                        "expect_error": True,
                        "setup_operations": setup_ops,
                        "failing_operation": fail_op,
                        "expected": {
                            "ok": False,
                            "error_code": err_info.get("code"),
                            "error_message": err_msg,
                            "expected_error_substring": spec["expected_error_substring"],
                            "state_unchanged": True,
                            "state_before_and_after": before_state,
                        },
                    }
                )
    finally:
        err_cli.close(allow_nonzero=True)

    # Extra sanity check: mulligan order independence
    by_id = {p["id"]: p for p in frozen_probes}
    p1_first = by_id["mulligan_partial_p1_then_p2"]["expected"]["state"]
    p2_first = by_id["mulligan_partial_p2_then_p1_order_independent"]["expected"]["state"]
    if p1_first["hands"] != p2_first["hands"] or p1_first["decks"] != p2_first["decks"]:
        raise RuntimeError("Mulligan order-independence invariant failed!")

    corpus = {
        "schema_version": SCHEMA_VERSION,
        "corpus_kind": "probes_rules",
        "source_project": "FF7QueensBloodClassic",
        "source_version": source_version,
        "rules_version": RULES_VERSION,
        "probe_count": len(frozen_probes),
        "categories": sorted({p["category"] for p in frozen_probes}),
        "probes": frozen_probes,
    }
    write_json(output_root / "tests" / "differential" / "probes_rules.json", corpus)
    return corpus


def export_deterministic_matches(
    output_root: Path,
    cli: QbCliClient,
    presets: list[dict[str, Any]],
    source_version: str,
) -> dict[str, Any]:
    preset_by_id = {p["id"]: p for p in presets}

    # 24 complete deterministic matches across all 8 presets, P1/P2 first, varied seeds & mulligans
    match_specs = [
        # Mirror matches for all 8 presets × P1 first & P2 first (16 matches)
        ("starter", "starter", 101, 0, [], [], "normal"),
        ("starter", "starter", 102, 1, [1, 3], [0, 4], "normal"),
        ("chain", "chain", 201, 0, [0, 2], [1, 4], "normal"),
        ("chain", "chain", 202, 1, [], [0, 1, 2, 3, 4], "normal"),
        ("summon", "summon", 301, 0, [2], [0, 3], "normal"),
        ("summon", "summon", 302, 1, [0, 1, 2, 3, 4], [], "normal"),
        ("advanced", "advanced", 401, 0, [1], [2, 4], "normal"),
        ("advanced", "advanced", 402, 1, [0, 4], [1, 3], "normal"),
        ("dynamic", "dynamic", 501, 0, [], [], "normal"),
        ("dynamic", "dynamic", 502, 1, [1, 2, 3], [0, 4], "normal"),
        ("deathrattle", "deathrattle", 601, 0, [0, 3], [1, 2], "normal"),
        ("deathrattle", "deathrattle", 602, 1, [], [2, 3], "normal"),
        ("enfeeble", "enfeeble", 701, 0, [1, 4], [0, 2], "normal"),
        ("enfeeble", "enfeeble", 702, 1, [0, 1], [3, 4], "normal"),
        ("swarm", "swarm", 801, 0, [2, 4], [], "normal"),
        ("swarm", "swarm", 802, 1, [0, 2, 4], [1, 3], "normal"),
        # Cross-preset asymmetric matches (8 matches -> total 24 matches)
        ("starter", "chain", 901, 0, [1, 3], [0, 4], "normal"),
        ("chain", "summon", 902, 1, [0, 2], [2, 3], "normal"),
        ("summon", "advanced", 903, 0, [], [0, 1, 2, 3, 4], "normal"),
        ("advanced", "dynamic", 904, 1, [3, 4], [0, 1], "normal"),
        ("dynamic", "deathrattle", 905, 0, [0, 1, 2], [1, 4], "normal"),
        ("deathrattle", "enfeeble", 906, 1, [2], [0, 3], "normal"),
        ("enfeeble", "swarm", 907, 0, [1, 2], [0, 4], "normal"),
        ("swarm", "starter", 908, 1, [0, 4], [], "normal"),
    ]

    matches: list[dict[str, Any]] = []
    total_commands = 0
    total_events = 0

    for idx, (p1_id, p2_id, seed, first_player, m0, m1, difficulty) in enumerate(
        match_specs, start=1
    ):
        decks = [preset_by_id[p1_id]["cards"], preset_by_id[p2_id]["cards"]]
        match_id = f"match_{idx:02d}_{p1_id}_vs_{p2_id}_s{seed}_p{first_player + 1}"

        init_resp = cli.execute(
            [
                {
                    "op": "create",
                    "decks": decks,
                    "seed": seed,
                    "firstPlayer": first_player,
                },
                {"op": "state"},
            ]
        )
        if not init_resp.get("ok"):
            raise RuntimeError(f"Match {match_id} create failed: {init_resp}")
        init_state = init_resp["results"][1]["result"]

        # Commit mulligans
        mull_resp = cli.execute(
            [
                {"op": "mulligan", "player": 0, "indices": m0},
                {"op": "mulligan", "player": 1, "indices": m1},
                {"op": "state"},
            ]
        )
        if not mull_resp.get("ok"):
            raise RuntimeError(f"Match {match_id} mulligan failed: {mull_resp}")
        post_mull_state = mull_resp["results"][2]["result"]

        step_checkpoints: list[dict[str, Any]] = []
        commands_played: list[dict[str, Any]] = [
            {"type": "mulligan", "player": 0, "indices": m0},
            {"type": "mulligan", "player": 1, "indices": m1},
        ]

        turn_guard = 0
        current_state = post_mull_state
        while current_state["phase"] != "finished":
            turn_guard += 1
            if turn_guard > 150:
                raise RuntimeError(f"Match {match_id} exceeded 150 turns without finishing")
            turn_player = int(current_state["turn"])
            bot_resp = cli.execute(
                [
                    {
                        "op": "bot",
                        "player": turn_player,
                        "difficulty": difficulty,
                        "seed": seed * 1000 + turn_guard,
                    }
                ]
            )
            if not bot_resp.get("ok"):
                raise RuntimeError(f"Match {match_id} bot failed: {bot_resp}")
            action = bot_resp["results"][0]["result"]["action"]
            if action["type"] == "play":
                cmd_op: dict[str, Any] = {
                    "op": "play",
                    "player": action["player"],
                    "handIndex": action["handIndex"],
                    "row": action["row"],
                    "col": action["col"],
                }
                cmd_record: dict[str, Any] = {
                    "type": "play",
                    "player": action["player"],
                    "handIndex": action["handIndex"],
                    "row": action["row"],
                    "col": action["col"],
                }
            else:
                cmd_op = {"op": "pass", "player": action["player"]}
                cmd_record = {"type": "pass", "player": action["player"]}

            step_resp = cli.execute([cmd_op, {"op": "score"}, {"op": "state"}])
            if not step_resp.get("ok"):
                raise RuntimeError(f"Match {match_id} step {turn_guard} failed: {step_resp}")
            score_res = step_resp["results"][1]["result"]
            current_state = step_resp["results"][2]["result"]
            commands_played.append(cmd_record)
            step_checkpoints.append(
                {
                    "command_index": len(commands_played) - 1,
                    "command": cmd_record,
                    "phase": current_state["phase"],
                    "turn": current_state["turn"],
                    "passes": current_state["passes"],
                    "event_cursor": len(current_state["events"]),
                    "hands_len": [len(h) for h in current_state["hands"]],
                    "decks_len": [len(d) for d in current_state["decks"]],
                    "rows": score_res["rows"],
                    "scores": score_res["scores"],
                    "board_summary": compact_board_summary(current_state),
                }
            )

        final_resp = cli.execute([{"op": "score"}, {"op": "replay"}])
        if not final_resp.get("ok"):
            raise RuntimeError(f"Match {match_id} finalize failed: {final_resp}")
        final_score = final_resp["results"][0]["result"]
        replay_obj = final_resp["results"][1]["result"]

        # Verify replay round-trip idempotency
        rt_resp = cli.execute(
            [{"op": "restoreReplay", "replay": replay_obj}, {"op": "state"}]
        )
        if not rt_resp.get("ok") or rt_resp["results"][1]["result"] != current_state:
            raise RuntimeError(f"Match {match_id} replay round-trip mismatch!")

        total_commands += len(commands_played)
        total_events += len(current_state["events"])

        matches.append(
            {
                "id": match_id,
                "description": (
                    f"{p1_id} vs {p2_id} (seed={seed}, first=P{first_player + 1}, "
                    f"mulligan={m0}/{m1})"
                ),
                "p1_preset": p1_id,
                "p2_preset": p2_id,
                "decks": decks,
                "seed": seed,
                "first_player": first_player,
                "rules_version": current_state.get("rulesVersion", RULES_VERSION),
                "initial_opening": {
                    "hands": init_state["hands"],
                    "decks": init_state["decks"],
                },
                "post_mulligan": {
                    "hands": post_mull_state["hands"],
                    "decks": post_mull_state["decks"],
                },
                "commands": commands_played,
                "step_checkpoints": step_checkpoints,
                "final_outcome": {
                    "rows": final_score["rows"],
                    "bonuses": final_score["bonuses"],
                    "scores": final_score["scores"],
                    "winner": final_score["winner"],
                },
                "replay": replay_obj,
                "final_state": current_state,
            }
        )

    corpus = {
        "schema_version": SCHEMA_VERSION,
        "corpus_kind": "matches_deterministic",
        "source_project": "FF7QueensBloodClassic",
        "source_version": source_version,
        "rules_version": RULES_VERSION,
        "match_count": len(matches),
        "total_commands": total_commands,
        "total_events": total_events,
        "matches": matches,
    }
    write_json(
        output_root / "tests" / "differential" / "matches_deterministic.json",
        corpus,
        compact=False,
    )
    return corpus


def verify_outputs(output_root: Path) -> None:
    """Offline validator for all W1-B1 JSON outputs (Contract 1 + differential corpora)."""
    cards_path = output_root / "assets" / "data" / "cards.v1.json"
    en_path = output_root / "assets" / "i18n" / "cards.en.json"
    zh_path = output_root / "assets" / "i18n" / "cards.zh-CN.json"
    legacy_path = output_root / "tests" / "differential" / "fixtures_legacy.json"
    probes_path = output_root / "tests" / "differential" / "probes_rules.json"
    matches_path = output_root / "tests" / "differential" / "matches_deterministic.json"

    for p in (cards_path, en_path, zh_path, legacy_path, probes_path, matches_path):
        if not p.is_file():
            raise FileNotFoundError(f"Expected output file missing: {p}")

    # 1. Validate cards.v1.json against Contract 1
    data = json.loads(cards_path.read_text(encoding="utf-8"))
    assert data["schema_version"] == 1
    assert data["source_project"] == "FF7QueensBloodClassic"
    assert isinstance(data["source_version"], str) and data["source_version"]
    assert data["rules_version"] == RULES_VERSION

    cards = data["cards"]
    tokens = data["tokens"]
    presets = data["presets"]
    assert len(cards) == 145, f"Expected 145 numbered cards, got {len(cards)}"
    assert [c["id"] for c in cards] == list(range(1, 146)), "Numbered card IDs must be 1..=145"
    assert len(tokens) == 21, f"Expected 21 token cards, got {len(tokens)}"
    assert all(t["id"] >= 1000 for t in tokens), "All token IDs must be >= 1000"
    assert len(presets) == 8, f"Expected 8 presets, got {len(presets)}"

    all_entries = cards + tokens
    all_ids = [c["id"] for c in all_entries]
    assert len(set(all_ids)) == 166, "Duplicate card/token ID detected"
    token_id_set = {t["id"] for t in tokens}
    card_by_id = {c["id"]: c for c in all_entries}

    required_card_keys = {
        "id",
        "name",
        "name_zh_tw",
        "name_ja",
        "cost",
        "power",
        "influence",
        "abilities",
        "rarity",
        "placement",
        "pawn_boost",
        "lane_bonus",
        "score_policy",
    }
    for entry in all_entries:
        missing = required_card_keys - set(entry.keys())
        assert not missing, f"Card #{entry.get('id')} missing keys: {missing}"
        assert isinstance(entry["name_zh_tw"], str) and entry["name_zh_tw"].strip(), f"Empty name_zh_tw on #{entry['id']}"
        assert isinstance(entry["name_ja"], str) and entry["name_ja"].strip(), f"Empty name_ja on #{entry['id']}"
        assert entry["rarity"] in VALID_RARITIES
        assert entry["placement"] in VALID_PLACEMENTS
        assert entry["score_policy"] in VALID_SCORE_POLICIES
        assert entry["pawn_boost"] in (1, 2, 3)
        if entry["id"] >= 1000:
            assert entry["rarity"] == "token"
            assert isinstance(entry.get("generated_by"), list) and len(entry["generated_by"]) >= 1
        else:
            expected_rarity = "legendary" if entry["id"] >= 86 else "standard"
            assert entry["rarity"] == expected_rarity, f"Rarity mismatch on #{entry['id']}"

        for ab in entry["abilities"]:
            assert ab["timing"] in VALID_TIMINGS, f"Invalid timing {ab['timing']!r} on #{entry['id']}"
            for act in ab.get("actions", []):
                assert act["kind"] in VALID_ACTION_KINDS, f"Invalid action kind {act['kind']!r}"
                if act["kind"] == "addToHand":
                    for tid in act["cards"]:
                        assert tid in token_id_set, f"Unknown addToHand token #{tid}"
                if act["kind"] == "spawn":
                    assert len(act["cardsByRank"]) == 3
                    for tid in act["cardsByRank"]:
                        assert tid in token_id_set, f"Unknown spawn token #{tid}"

    # Verify presets legality & 4-locale names
    for preset in presets:
        assert isinstance(preset["id"], str) and preset["id"]
        assert isinstance(preset["name"], str) and preset["name"].strip()
        assert isinstance(preset.get("name_en"), str) and preset["name_en"].strip()
        assert isinstance(preset.get("name_zh_tw"), str) and preset["name_zh_tw"].strip()
        assert isinstance(preset.get("name_ja"), str) and preset["name_ja"].strip()
        deck = preset["cards"]
        assert len(deck) == 15, f"Preset {preset['id']} must have 15 cards"
        counts: dict[int, int] = {}
        for cid in deck:
            assert cid in card_by_id and cid < 1000, f"Invalid deck card #{cid}"
            counts[cid] = counts.get(cid, 0) + 1
            limit = 1 if card_by_id[cid]["rarity"] == "legendary" else 2
            assert counts[cid] <= limit, f"Preset {preset['id']} exceeds copy limit for #{cid}"

    # 2. Validate i18n tables
    en = json.loads(en_path.read_text(encoding="utf-8"))
    zh = json.loads(zh_path.read_text(encoding="utf-8"))
    expected_str_ids = {str(cid) for cid in all_ids}
    assert set(en.keys()) == expected_str_ids, "cards.en.json ID set mismatch"
    assert set(zh.keys()) == expected_str_ids, "cards.zh-CN.json ID set mismatch"
    for cid, entry in card_by_id.items():
        s = str(cid)
        assert en[s] == entry["name"], f"EN name mismatch on #{cid}"
        assert isinstance(zh[s], str) and zh[s].strip(), f"Empty zh-CN name on #{cid}"

    # 3. Validate differential corpora
    legacy = json.loads(legacy_path.read_text(encoding="utf-8"))
    assert legacy["case_count"] == len(legacy["cases"]) >= 10
    legacy_ids = {c["id"] for c in legacy["cases"]}
    assert "legacy_ui_chain_701" in legacy_ids
    assert "legacy_m2_gi_nattak" in legacy_ids
    ui_701 = next(c for c in legacy["cases"] if c["id"] == "legacy_ui_chain_701")
    assert ui_701["expected"]["outcome"]["scores"] == [0, 24]
    assert ui_701["expected"]["event_count"] == 155
    gi_case = next(c for c in legacy["cases"] if c["id"] == "legacy_m2_gi_nattak")
    assert gi_case["expected"]["outcome"]["scores"] == [46, 0]
    assert gi_case["expected"]["event_count"] == 15

    probes = json.loads(probes_path.read_text(encoding="utf-8"))
    assert probes["probe_count"] == len(probes["probes"]) >= 30
    probe_ids = [p["id"] for p in probes["probes"]]
    assert len(set(probe_ids)) == len(probe_ids), "Duplicate probe ID"
    assert any("unstable_aura" in pid for pid in probe_ids)
    assert any("cloud_threshold" in pid for pid in probe_ids)
    assert any("shiva_spawn" in pid for pid in probe_ids)
    assert any("bahamut_arisen" in pid for pid in probe_ids)
    assert any("jsquad" in pid for pid in probe_ids)
    assert any("ultimate_party_animal" in pid for pid in probe_ids)
    assert any("mulligan" in pid for pid in probe_ids)

    matches = json.loads(matches_path.read_text(encoding="utf-8"))
    assert matches["match_count"] == len(matches["matches"]) >= 16
    seen_presets = set()
    seen_first = set()
    for m in matches["matches"]:
        assert m["final_state"]["phase"] == "finished"
        assert m["final_state"]["events"][-1]["type"] == "MatchEnded"
        seen_presets.add(m["p1_preset"])
        seen_presets.add(m["p2_preset"])
        seen_first.add(m["first_player"])
    assert len(seen_presets) == 8, f"Expected all 8 presets covered, got {seen_presets}"
    assert seen_first == {0, 1}, "Expected both P1 and P2 first players"

    verify_wave3_outputs(output_root, card_by_id)
    verify_wave7_outputs(output_root, card_by_id)

    print(
        "VERIFY PASS | "
        f"cards={len(cards)} tokens={len(tokens)} total={len(all_entries)} presets={len(presets)} | "
        f"i18n(en={len(en)}, zh-CN={len(zh)}) | "
        f"legacy_cases={legacy['case_count']} probes={probes['probe_count']} "
        f"matches={matches['match_count']} (cmds={matches['total_commands']}, events={matches['total_events']})"
    )


# ---------------------------------------------------------------------------
# Wave 3: 22 Card Carnival Puzzles + 33 World Tour Challengers + Boss Queen
# ---------------------------------------------------------------------------

PUZZLE_TITLES_ZH: dict[str, str] = {
    "cc-three-card-stud": "三张卡片为限",
    "cc-go-for-choco-broke": "靠陆行鸟分数全押",
    "cc-mischief-making-moogles": "莫古利团恶作剧大作战",
    "cc-spears-and-needles": "吻＆仙人掌怪",
    "cc-sea-devil-by-night": "海魔鱼大师",
    "cc-a-kingly-clash": "提灯怪王的死斗",
    "cc-power-down-practice": "学习威力降低技能",
    "cc-one-shot-one-kill": "一击必杀",
    "cc-curse-of-the-gi": "义族的诅咒",
    "cc-collectors-cloud": "克劳德挑战",
    "cc-collectors-barret": "巴雷特挑战",
    "cc-collectors-tifa": "蒂法挑战",
    "cc-collectors-aerith": "爱丽丝挑战",
    "cc-collectors-red-xiii": "赤红XIII挑战",
    "cc-collectors-yuffie": "尤菲挑战",
    "cc-collectors-cait-sith": "凯特西挑战",
    "cc-collectors-cid": "希德挑战",
    "cc-collectors-vincent": "文森特挑战",
    "cc-chain-reactions": "学习技能连锁",
    "cc-major-power-outage": "学习威力降低技能连锁",
    "cc-back-to-replace-ics": "学习覆盖配置技能",
    "cc-replacement-test": "学习覆盖配置技能应用篇",
}

PUZZLE_TITLES_ZH_TW: dict[str, str] = {
    "cc-three-card-stud": "三張卡片為限",
    "cc-go-for-choco-broke": "靠陸行鳥分數全押",
    "cc-mischief-making-moogles": "莫古利團惡作劇大作戰",
    "cc-spears-and-needles": "吻＆仙人掌怪",
    "cc-sea-devil-by-night": "海魔魚大師",
    "cc-a-kingly-clash": "提燈怪王的死鬥",
    "cc-power-down-practice": "學習威力降低技能",
    "cc-one-shot-one-kill": "一擊必殺",
    "cc-curse-of-the-gi": "義族的詛咒",
    "cc-collectors-cloud": "克勞德挑戰",
    "cc-collectors-barret": "巴雷特挑戰",
    "cc-collectors-tifa": "蒂法挑戰",
    "cc-collectors-aerith": "艾莉絲挑戰",
    "cc-collectors-red-xiii": "赤紅XIII挑戰",
    "cc-collectors-yuffie": "尤菲挑戰",
    "cc-collectors-cait-sith": "凱特西挑戰",
    "cc-collectors-cid": "希德挑戰",
    "cc-collectors-vincent": "文森特挑戰",
    "cc-chain-reactions": "學習技能連鎖",
    "cc-major-power-outage": "學習威力降低技能連鎖",
    "cc-back-to-replace-ics": "學習覆蓋配置技能",
    "cc-replacement-test": "學習覆蓋配置技能應用篇",
}

PUZZLE_TITLES_JA: dict[str, str] = {
    "cc-three-card-stud": "スリーカード・オンリー",
    "cc-go-for-choco-broke": "チョコボでスコアオールイン",
    "cc-mischief-making-moogles": "モーグリーズのいたずら大作戦",
    "cc-spears-and-needles": "キッス＆サボテンダー",
    "cc-sea-devil-by-night": "シーデビル・マスター",
    "cc-a-kingly-clash": "トンベリキングの死闘",
    "cc-power-down-practice": "パワーダウンスキルを学ぼう",
    "cc-one-shot-one-kill": "ワンショットキル",
    "cc-curse-of-the-gi": "ギ族の呪い",
    "cc-collectors-cloud": "クラウドチャレンジ",
    "cc-collectors-barret": "バレットチャレンジ",
    "cc-collectors-tifa": "ティファチャレンジ",
    "cc-collectors-aerith": "エアリスチャレンジ",
    "cc-collectors-red-xiii": "レッドⅩⅢチャレンジ",
    "cc-collectors-yuffie": "ユフィチャレンジ",
    "cc-collectors-cait-sith": "ケットシーチャレンジ",
    "cc-collectors-cid": "シドチャレンジ",
    "cc-collectors-vincent": "ヴィンセントチャレンジ",
    "cc-chain-reactions": "スキルチェインを学ぼう",
    "cc-major-power-outage": "パワーダウンスキルチェインを学ぼう",
    "cc-back-to-replace-ics": "上書き配置スキルを学ぼう",
    "cc-replacement-test": "上書き配置スキル応用編を学ぼう",
}

REGION_ORDER = [
    ("kalm", "Kalm"),
    ("under-junon", "Under Junon"),
    ("crows-nest", "Crow's Nest"),
    ("shinra-8", "Shinra-8"),
    ("costa-del-sol", "Costa del Sol"),
    ("corel", "Corel"),
    ("gongaga", "Gongaga"),
    ("cosmo-canyon", "Cosmo Canyon"),
    ("nibel", "Nibel"),
]

TIER_TO_DIFFICULTY = {
    "beginner": "easy",
    "intermediate": "normal",
    "advanced": "hard",
    "boss": "hard",
}

VALID_PUZZLE_CATEGORIES = {"easy", "advanced", "collection", "skill-drill"}
VALID_DIFFICULTIES = {"easy", "normal", "hard"}
VALID_REGIONS = {rid for rid, _ in REGION_ORDER}


def normalize_sparse_tile(tile: dict[str, Any]) -> dict[str, Any]:
    out: dict[str, Any] = {
        "row": int(tile["row"]),
        "col": int(tile["col"]),
        "owner": int(tile["owner"]) if tile.get("owner") is not None else None,
    }
    if tile.get("pawns") is not None:
        out["pawns"] = int(tile["pawns"])
    if tile.get("cardId") is not None:
        out["card_id"] = int(tile["cardId"])
    if tile.get("permanentDelta") is not None:
        out["permanent_delta"] = int(tile["permanentDelta"])
    if tile.get("tileBonus") is not None:
        out["tile_bonus"] = int(tile["tileBonus"])
    return out


def fetch_wave3_runtime_snapshot(
    classic_root: Path,
    *,
    output_root: Path | None = None,
) -> dict[str, Any]:
    """Read-only Node/Vite SSR dump of puzzles, Carnival i18n, challengers & boss from FF7QBC."""
    _, cwd, env = _classic_node_subprocess_options(
        classic_root, output_root=output_root
    )
    script = """
import {withRuntime} from './tools/runtime.mjs';
await withRuntime(async load => {
  const {puzzleCatalog} = await load('puzzle-catalog');
  const {PuzzleSession} = await load('puzzle-session');
  const {carnivalMessages} = await load('i18n/carnival');
  const {challengers} = await load('challengers');
  const {bossChallengers} = await load('boss-challengers');
  const {BOT_STRATEGIES, strategyForOpponent} = await load('bot-strategy');
  const {setLocale} = await load('i18n/index');
  const {opponentName, opponentRegionName, opponentProfile, bossProfile} = await load('i18n/game-labels');

  const puzzles = puzzleCatalog.map(p => {
    const session = new PuzzleSession(p);
    const snap = session.snapshot();
    const immediate = session.finish();
    return {
      ...p,
      initialRows: snap.score.rows,
      immediateStatus: immediate.result?.status ?? null,
    };
  });

  const regions = ['kalm','under-junon','crows-nest','shinra-8','costa-del-sol','corel','gongaga','cosmo-canyon','nibel'];
  const regionMap = {};
  for (const r of regions) {
    setLocale('en');
    const en = opponentRegionName(r);
    setLocale('zh-CN');
    const zh = opponentRegionName(r);
    setLocale('zh-TW');
    const zhTw = opponentRegionName(r);
    setLocale('ja');
    const ja = opponentRegionName(r);
    regionMap[r] = {en, zh, zhTw, ja};
  }

  const enrichedChallengers = challengers.map(c => {
    setLocale('en');
    const nameEn = opponentName(c.id, c.name);
    const profileEn = opponentProfile(c);
    setLocale('zh-CN');
    const nameZh = opponentName(c.id, c.name);
    const profileZh = opponentProfile(c);
    setLocale('zh-TW');
    const nameZhTw = opponentName(c.id, c.name);
    const profileZhTw = opponentProfile(c);
    setLocale('ja');
    const nameJa = opponentName(c.id, c.name);
    const profileJa = opponentProfile(c);
    return {
      ...c,
      strategy: strategyForOpponent(c.id),
      nameEn,
      nameZh,
      nameZhTw,
      nameJa,
      tacticEn: profileEn.description,
      tacticZh: profileZh.description,
      tacticZhTw: profileZhTw.description,
      tacticJa: profileJa.description,
    };
  });

  const enrichedBosses = bossChallengers.map(b => {
    setLocale('en');
    const profileEn = bossProfile(b);
    setLocale('zh-CN');
    const profileZh = bossProfile(b);
    setLocale('zh-TW');
    const profileZhTw = bossProfile(b);
    setLocale('ja');
    const profileJa = bossProfile(b);
    return {
      ...b,
      nameEn: profileEn.name,
      nameZh: profileZh.name,
      nameZhTw: profileZhTw.name,
      nameJa: profileJa.name,
      ruleSummaryEn: profileEn.ruleSummary,
      ruleSummaryZh: profileZh.ruleSummary,
      ruleSummaryZhTw: profileZhTw.ruleSummary,
      ruleSummaryJa: profileJa.ruleSummary,
      tacticEn: profileEn.tactic,
      tacticZh: profileZh.tactic,
      tacticZhTw: profileZhTw.tactic,
      tacticJa: profileJa.tactic,
    };
  });

  const payload = {
    puzzles,
    carnivalEn: carnivalMessages('en'),
    carnivalZh: carnivalMessages('zh-CN'),
    carnivalZhTw: carnivalMessages('zh-TW'),
    carnivalJa: carnivalMessages('ja'),
    regions: regionMap,
    challengers: enrichedChallengers,
    bosses: enrichedBosses,
    botStrategies: [...BOT_STRATEGIES],
  };
  process.stdout.write(JSON.stringify(payload) + '\\n');
});
"""
    proc = subprocess.run(
        ["node", "--input-type=module", "-e", script],
        cwd=cwd,
        env=env,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
        timeout=60,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"Wave 3 runtime snapshot failed (code={proc.returncode}): {proc.stderr}"
        )
    for line in reversed(proc.stdout.splitlines()):
        stripped = line.strip()
        if stripped.startswith("{"):
            return json.loads(stripped)
    raise RuntimeError(f"No JSON payload in Wave 3 runtime stdout: {proc.stdout!r}")


def export_puzzles_and_challengers(classic_root: Path, output_root: Path) -> None:
    pkg = json.loads((classic_root / "package.json").read_text(encoding="utf-8"))
    source_version = str(pkg["version"])

    snap = fetch_wave3_runtime_snapshot(classic_root, output_root=output_root)
    raw_puzzles = snap["puzzles"]
    if len(raw_puzzles) != 22:
        raise ValueError(f"Expected 22 Card Carnival puzzles, got {len(raw_puzzles)}")

    hints_en = snap["carnivalEn"]["hints"]
    hints_zh = snap["carnivalZh"]["hints"]
    hints_zh_tw = snap["carnivalZhTw"]["hints"]
    hints_ja = snap["carnivalJa"]["hints"]

    puzzles_out: list[dict[str, Any]] = []
    for p in raw_puzzles:
        if p.get("immediateStatus") != "failed":
            raise ValueError(f"Puzzle {p['id']} had unexpected immediate finish status: {p.get('immediateStatus')}")
        pid = str(p["id"])
        init = p["initial"]
        puzzles_out.append(
            {
                "id": pid,
                "revision": int(p.get("revision", 1)),
                "english_title": str(p["englishTitle"]),
                "title_en": str(p["englishTitle"]),
                "title_zh": PUZZLE_TITLES_ZH[pid],
                "title_zh_tw": PUZZLE_TITLES_ZH_TW[pid],
                "title_ja": PUZZLE_TITLES_JA[pid],
                "hint_en": str(hints_en[pid]),
                "hint_zh": str(hints_zh[pid]),
                "hint_zh_tw": str(hints_zh_tw[pid]),
                "hint_ja": str(hints_ja[pid]),
                "chapter": int(p["chapter"]),
                "category": str(p["category"]),
                "original_reward_card_id": (
                    int(p["originalRewardCardId"])
                    if p.get("originalRewardCardId") is not None
                    else None
                ),
                "rules_version": str(p.get("rulesVersion", RULES_VERSION)),
                "action_mode": str(p.get("actionMode", "fixed-hand-solo")),
                "win_condition": str(p.get("winCondition", "score-win")),
                "initial": {
                    "seed": int(init.get("seed", 1)),
                    "phase": str(init.get("phase", "playing")),
                    "turn": int(init.get("turn", 0)),
                    "passes": int(init.get("passes", 0)),
                    "hands": [
                        [int(c) for c in init["hands"][0]],
                        [int(c) for c in init["hands"][1]],
                    ],
                    "decks": [[], []],
                    "discard": [[], []],
                    "board": [normalize_sparse_tile(t) for t in init["board"]],
                },
                "initial_rows": [[int(r[0]), int(r[1])] for r in p["initialRows"]],
            }
        )

    category_labels = {
        cat: {
            "en": str(snap["carnivalEn"]["categories"][cat]),
            "zh-CN": str(snap["carnivalZh"]["categories"][cat]),
            "zh-TW": str(snap["carnivalZhTw"]["categories"][cat]),
            "ja": str(snap["carnivalJa"]["categories"][cat]),
        }
        for cat in ("easy", "advanced", "collection", "skill-drill")
    }

    puzzles_doc = {
        "schema_version": SCHEMA_VERSION,
        "source_project": "FF7QueensBloodClassic",
        "source_version": source_version,
        "rules_version": RULES_VERSION,
        "puzzle_count": len(puzzles_out),
        "category_labels": category_labels,
        "puzzles": puzzles_out,
    }
    write_json(output_root / "assets" / "data" / "puzzles.v1.json", puzzles_doc)

    # Export puzzles.en.json & puzzles.zh-CN.json
    def build_puzzle_i18n(carnival_msgs: dict[str, Any], *, is_zh: bool) -> dict[str, Any]:
        ui = {
            "title": str(carnival_msgs["title"]),
            "intro": str(carnival_msgs["intro"]),
            "candidate": str(carnival_msgs["candidate"]),
            "reward": str(carnival_msgs["reward"]),
            "no_reward": str(carnival_msgs["noReward"]),
            "start": str(carnival_msgs["start"]),
            "finish": str(carnival_msgs["finish"]),
            "retry": str(carnival_msgs["retry"]),
            "list": str(carnival_msgs["list"]),
            "cleared": str(carnival_msgs["cleared"]),
            "no_moves": str(carnival_msgs["noMoves"]),
            "progress": str(carnival_msgs["progress"]),
            "filter_all": str(carnival_msgs["filterAll"]),
            "chapter_6": str(carnival_msgs["chapter6"]),
            "chapter_12": str(carnival_msgs["chapter12"]),
            "inspect_hint": str(carnival_msgs["inspectHint"]),
        }
        categories = {str(k): str(v) for k, v in carnival_msgs["categories"].items()}
        entries: dict[str, dict[str, str]] = {}
        hints = carnival_msgs["hints"]
        for p in puzzles_out:
            pid = p["id"]
            if pid not in hints:
                raise ValueError(f"Missing hint for puzzle {pid}")
            title = PUZZLE_TITLES_ZH[pid] if is_zh else p["english_title"]
            entries[pid] = {
                "title": title,
                "hint": str(hints[pid]),
            }
        return {
            "schema_version": SCHEMA_VERSION,
            "locale": "zh-CN" if is_zh else "en",
            "ui": ui,
            "categories": categories,
            "puzzles": entries,
        }

    write_json(
        output_root / "assets" / "i18n" / "puzzles.en.json",
        build_puzzle_i18n(snap["carnivalEn"], is_zh=False),
    )
    write_json(
        output_root / "assets" / "i18n" / "puzzles.zh-CN.json",
        build_puzzle_i18n(snap["carnivalZh"], is_zh=True),
    )

    # Export challengers.v1.json (33 World Tour challengers + Boss Shadowblood Queen)
    raw_challengers = snap["challengers"]
    raw_bosses = snap["bosses"]
    if len(raw_challengers) != 33:
        raise ValueError(f"Expected 33 challengers, got {len(raw_challengers)}")
    if len(raw_bosses) != 1:
        raise ValueError(f"Expected 1 boss challenger, got {len(raw_bosses)}")

    regions_out = [
        {
            "id": rid,
            "name_en": str(snap["regions"][rid]["en"]),
            "name_zh": str(snap["regions"][rid]["zh"]),
            "name_zh_tw": str(snap["regions"][rid]["zhTw"]),
            "name_ja": str(snap["regions"][rid]["ja"]),
        }
        for rid, _ in REGION_ORDER
    ]

    challengers_out: list[dict[str, Any]] = []
    for c in raw_challengers:
        tier = str(c["tier"])
        challengers_out.append(
            {
                "npc_id": str(c["id"]),
                "name_en": str(c["nameEn"]),
                "name_zh": str(c["nameZh"]),
                "name_zh_tw": str(c["nameZhTw"]),
                "name_ja": str(c["nameJa"]),
                "region": str(c["regionId"]),
                "tier": tier,
                "strategy": str(c["strategy"]),
                "difficulty_default": TIER_TO_DIFFICULTY[tier],
                "reward_card_id": int(c["rewardCardId"]),
                "keeper": bool(c.get("keeper", False)),
                "challenge_group_id": c.get("challengeGroupId"),
                "tactic_cards": [int(cid) for cid in c["tactic"]["cards"]],
                "tactic_en": str(c["tacticEn"]),
                "tactic_zh": str(c["tacticZh"]),
                "tactic_zh_tw": str(c["tacticZhTw"]),
                "tactic_ja": str(c["tacticJa"]),
                "deck": [int(cid) for cid in c["deck"]],
            }
        )

    bosses_out: list[dict[str, Any]] = []
    for b in raw_bosses:
        tier = str(b["tier"])
        bosses_out.append(
            {
                "npc_id": str(b["id"]),
                "name_en": str(b["nameEn"]),
                "name_zh": str(b["nameZh"]),
                "name_zh_tw": str(b["nameZhTw"]),
                "name_ja": str(b["nameJa"]),
                "region": "boss",
                "tier": tier,
                "strategy": str(b["strategy"]),
                "difficulty_default": TIER_TO_DIFFICULTY[tier],
                "reward_card_id": int(b["rewardCardId"]),
                "battle_background_id": str(b["battleBackgroundId"]),
                "tactic_cards": [145, 74, 46],
                "rule_summary_en": str(b["ruleSummaryEn"]),
                "rule_summary_zh": str(b["ruleSummaryZh"]),
                "rule_summary_zh_tw": str(b["ruleSummaryZhTw"]),
                "rule_summary_ja": str(b["ruleSummaryJa"]),
                "tactic_en": str(b["tacticEn"]),
                "tactic_zh": str(b["tacticZh"]),
                "tactic_zh_tw": str(b["tacticZhTw"]),
                "tactic_ja": str(b["tacticJa"]),
                "deck": [int(cid) for cid in b["deck"]],
                "opening_phase": "mulligan",
                "opening_board": [normalize_sparse_tile(t) for t in b["openingBoard"]],
            }
        )

    challengers_doc = {
        "schema_version": SCHEMA_VERSION,
        "source_project": "FF7QueensBloodClassic",
        "source_version": source_version,
        "rules_version": RULES_VERSION,
        "challenger_count": len(challengers_out),
        "boss_count": len(bosses_out),
        "strategies": [str(s) for s in snap["botStrategies"]],
        "regions": regions_out,
        "challengers": challengers_out,
        "bosses": bosses_out,
    }
    write_json(output_root / "assets" / "data" / "challengers.v1.json", challengers_doc)


def _validate_15_card_deck(
    deck: list[int],
    card_by_id: dict[int, dict[str, Any]],
    label: str,
) -> None:
    assert len(deck) == 15, f"{label}: expected 15 cards, got {len(deck)}"
    counts: dict[int, int] = {}
    for cid in deck:
        assert cid in card_by_id and cid < 1000, f"{label}: invalid non-playable card #{cid}"
        counts[cid] = counts.get(cid, 0) + 1
        limit = 1 if card_by_id[cid]["rarity"] == "legendary" else 2
        assert counts[cid] <= limit, f"{label}: exceeds copy limit ({limit}) for #{cid}"


def _validate_sparse_board(
    board: list[dict[str, Any]],
    card_by_id: dict[int, dict[str, Any]],
    label: str,
) -> None:
    seen: set[tuple[int, int]] = set()
    for tile in board:
        r, c = tile["row"], tile["col"]
        assert 0 <= r < 3 and 0 <= c < 5, f"{label}: tile ({r},{c}) out of bounds"
        assert (r, c) not in seen, f"{label}: duplicate tile ({r},{c})"
        seen.add((r, c))
        has_card = "card_id" in tile and tile["card_id"] is not None
        has_pawns = "pawns" in tile and tile["pawns"] is not None
        assert has_card != has_pawns, f"{label}: tile ({r},{c}) must have exactly one of card_id or pawns"
        assert tile["owner"] in (0, 1), f"{label}: tile ({r},{c}) must have owner 0 or 1"
        if has_card:
            cid = tile["card_id"]
            assert cid in card_by_id, f"{label}: board card #{cid} not in 166-card catalog"
        else:
            assert 1 <= tile["pawns"] <= 3, f"{label}: invalid pawn rank {tile['pawns']}"


def verify_wave3_outputs(
    output_root: Path,
    card_by_id: dict[int, dict[str, Any]] | None = None,
) -> None:
    """Offline validator for Wave 3 puzzles.v1.json, challengers.v1.json & puzzles.{en,zh-CN}.json."""
    if card_by_id is None:
        cards_doc = json.loads(
            (output_root / "assets" / "data" / "cards.v1.json").read_text(encoding="utf-8")
        )
        card_by_id = {c["id"]: c for c in cards_doc["cards"] + cards_doc["tokens"]}

    puzzles_path = output_root / "assets" / "data" / "puzzles.v1.json"
    p_en_path = output_root / "assets" / "i18n" / "puzzles.en.json"
    p_zh_path = output_root / "assets" / "i18n" / "puzzles.zh-CN.json"
    challengers_path = output_root / "assets" / "data" / "challengers.v1.json"

    for p in (puzzles_path, p_en_path, p_zh_path, challengers_path):
        if not p.is_file():
            raise FileNotFoundError(f"Expected Wave 3 output file missing: {p}")

    # 1. Validate puzzles.v1.json
    pdoc = json.loads(puzzles_path.read_text(encoding="utf-8"))
    assert pdoc["schema_version"] == 1
    assert pdoc["rules_version"] == RULES_VERSION
    puzzles = pdoc["puzzles"]
    assert pdoc["puzzle_count"] == len(puzzles) == 22, f"Expected 22 puzzles, got {len(puzzles)}"
    puzzle_ids: list[str] = []
    for p in puzzles:
        pid = p["id"]
        puzzle_ids.append(pid)
        assert p["chapter"] in (6, 12), f"Puzzle {pid} invalid chapter {p['chapter']}"
        assert p["category"] in VALID_PUZZLE_CATEGORIES
        assert p["rules_version"] == RULES_VERSION
        assert p["action_mode"] == "fixed-hand-solo"
        assert p["win_condition"] == "score-win"
        for field in ("title_en", "title_zh", "title_zh_tw", "title_ja", "hint_en", "hint_zh", "hint_zh_tw", "hint_ja"):
            val = p.get(field, "")
            assert isinstance(val, str) and val.strip(), f"Puzzle {pid} missing/empty {field}"
            assert "⟦" not in val, f"Puzzle {pid} unresolved placeholder in {field}"
        if p["original_reward_card_id"] is not None:
            rid = p["original_reward_card_id"]
            assert 1 <= rid <= 145 and rid in card_by_id, f"Puzzle {pid} invalid reward #{rid}"
        init = p["initial"]
        assert len(init["hands"][0]) >= 1 and init["hands"][1] == []
        for cid in init["hands"][0]:
            assert cid in card_by_id, f"Puzzle {pid} hand card #{cid} missing from 166-card catalog"
            assert card_by_id[cid]["rarity"] != "token", f"Puzzle {pid} hand contains token #{cid}"
        _validate_sparse_board(init["board"], card_by_id, f"puzzle:{pid}")
    assert len(set(puzzle_ids)) == 22, "Duplicate puzzle ID detected"

    # 2. Validate puzzles.en.json & puzzles.zh-CN.json
    for locale_name, path in (("en", p_en_path), ("zh-CN", p_zh_path)):
        idoc = json.loads(path.read_text(encoding="utf-8"))
        assert idoc["schema_version"] == 1
        assert idoc["locale"] == locale_name
        assert set(idoc["categories"].keys()) == VALID_PUZZLE_CATEGORIES
        assert set(idoc["puzzles"].keys()) == set(puzzle_ids), f"puzzles.{locale_name}.json ID mismatch"
        for pid, entry in idoc["puzzles"].items():
            assert entry["title"].strip(), f"Empty title for {pid} in {locale_name}"
            assert entry["hint"].strip(), f"Empty hint for {pid} in {locale_name}"
            assert "⟦" not in entry["hint"] and "puzzle." not in entry["title"]

    # 3. Validate challengers.v1.json
    cdoc = json.loads(challengers_path.read_text(encoding="utf-8"))
    assert cdoc["schema_version"] == 1
    assert cdoc["rules_version"] == RULES_VERSION
    strategies = set(cdoc["strategies"])
    assert len(strategies) == 35, f"Expected 35 strategies, got {len(strategies)}"
    challengers = cdoc["challengers"]
    bosses = cdoc["bosses"]
    assert cdoc["challenger_count"] == len(challengers) == 33
    assert cdoc["boss_count"] == len(bosses) == 1

    for reg in cdoc["regions"]:
        assert reg["name_en"].strip() and reg["name_zh"].strip()
        assert reg["name_zh_tw"].strip() and reg["name_ja"].strip()

    seen_npc_ids: set[str] = set()
    for c in challengers:
        nid = c["npc_id"]
        assert nid not in seen_npc_ids, f"Duplicate challenger npc_id {nid}"
        seen_npc_ids.add(nid)
        assert c["region"] in VALID_REGIONS, f"Challenger {nid} invalid region {c['region']}"
        assert c["strategy"] in strategies, f"Challenger {nid} unknown strategy {c['strategy']}"
        assert c["difficulty_default"] in VALID_DIFFICULTIES
        assert c["name_en"].strip() and c["name_zh"].strip()
        assert c["name_zh_tw"].strip() and c["name_ja"].strip()
        assert c["tactic_en"].strip() and c["tactic_zh"].strip()
        assert c["tactic_zh_tw"].strip() and c["tactic_ja"].strip()
        assert all("⟦" not in c[k] for k in ("tactic_en", "tactic_zh", "tactic_zh_tw", "tactic_ja"))
        assert 1 <= c["reward_card_id"] <= 145
        _validate_15_card_deck(c["deck"], card_by_id, f"challenger:{nid}")

    boss = bosses[0]
    assert boss["npc_id"] == "shadowblood-queen"
    assert boss["strategy"] == "queen" and boss["strategy"] in strategies
    assert boss["difficulty_default"] == "hard"
    assert boss["reward_card_id"] == 145
    assert boss["name_en"].strip() and boss["name_zh"].strip()
    assert boss["name_zh_tw"].strip() and boss["name_ja"].strip()
    assert all(
        boss[k].strip() and "⟦" not in boss[k]
        for k in (
            "rule_summary_en",
            "rule_summary_zh",
            "rule_summary_zh_tw",
            "rule_summary_ja",
            "tactic_en",
            "tactic_zh",
            "tactic_zh_tw",
            "tactic_ja",
        )
    )
    _validate_15_card_deck(boss["deck"], card_by_id, "boss:shadowblood-queen")
    _validate_sparse_board(boss["opening_board"], card_by_id, "boss:shadowblood-queen")
    assert any(
        t.get("card_id") == 145 and t["row"] == 1 and t["col"] == 4 and t["owner"] == 1
        for t in boss["opening_board"]
    ), "Boss opening_board must place #145 Shadowblood Queen at (1,4) for P2"

    print(
        "VERIFY WAVE3 PASS | "
        f"puzzles={len(puzzles)} (i18n en=22, zh-CN=22) | "
        f"challengers={len(challengers)} bosses={len(bosses)} strategies={len(strategies)}"
    )


# ---------------------------------------------------------------------------
# Wave 7: Gold Saucer (6+3), Shinra-8 Tournament (5+1), Career (12 ranks +
#         9-region ladder + 145/145 zero-dead-card collection), & Banter (38)
# ---------------------------------------------------------------------------

GS_CHALLENGE_SUMMARY_KEYS = {
    "gs-high-ground": "gsHighGroundSummary",
    "gs-outflanked": "gsOutflankedSummary",
    "gs-mais-here": "gsMaisHereSummary",
    "gs-luxury-real-estate": "gsLuxuryRealEstateSummary",
    "gs-behind-enemy-lines": "gsBehindEnemyLinesSummary",
    "gs-chadley-callous": "gsChadleyCallousSummary",
}

SURVIVAL_SUMMARY_KEYS = {
    "survival-boot-camp": "gsBootCampSummary",
    "survival-extreme": "gsExtremeSummary",
    "survival-nightmare": "gsNightmareSummary",
}

# Decision 1.A: progressive region unlock ladder (9 World Tour regions + Boss).
# Every step's min_rank & min_defeated is strictly reachable from prior regions.
CAREER_REGION_LADDER = [
    {"id": "kalm", "order": 1, "min_rank": 1, "min_defeated": 0, "is_boss": False},
    {"id": "under-junon", "order": 2, "min_rank": 2, "min_defeated": 2, "is_boss": False},
    {"id": "crows-nest", "order": 3, "min_rank": 3, "min_defeated": 4, "is_boss": False},
    {"id": "shinra-8", "order": 4, "min_rank": 4, "min_defeated": 7, "is_boss": False},
    {"id": "costa-del-sol", "order": 5, "min_rank": 5, "min_defeated": 10, "is_boss": False},
    {"id": "corel", "order": 6, "min_rank": 6, "min_defeated": 13, "is_boss": False},
    {"id": "gongaga", "order": 7, "min_rank": 8, "min_defeated": 19, "is_boss": False},
    {"id": "cosmo-canyon", "order": 8, "min_rank": 9, "min_defeated": 22, "is_boss": False},
    {"id": "nibel", "order": 9, "min_rank": 10, "min_defeated": 25, "is_boss": False},
    {"id": "boss", "order": 10, "min_rank": 11, "min_defeated": 28, "is_boss": True},
]

# Mirror of FF7QueensBloodClassic/src/career.ts grant tables for explicit auditability
# (also cross-verified at runtime against computeCareerCollection & getCardUnlockSources).
CAREER_CHALLENGER_BOOSTERS: dict[str, list[int]] = {
    "nene": [4, 9, 16],
    "ned": [14, 18, 19],
    "zahira": [20, 22, 111],
    "zogan": [25, 26, 28],
    "devin-moore": [23, 29, 33],
    "darren-moore": [34, 37, 38],
    "isabelle": [98, 112, 116],
    "michaela": [39, 42, 44],
    "neil": [48, 49, 107],
    "cameron": [97, 128, 129],
    "felix": [32, 46, 52],
    "regina": [54, 55, 108],
    "maurya": [35, 57, 59],
    "riana": [60, 78, 81],
    "dokaccha": [62, 65, 79],
    "maahir": [64, 99, 103],
    "rolf": [67, 71, 72],
    "biff": [69, 70, 74],
    "mary": [75, 77, 80],
    "pietro": [82, 83, 84],
    "dax": [85, 119, 125],
    "navalan": [101, 115],
    "wize-3": [100, 124],
    "lidrehl": [102, 131],
    "zhijun": [126, 127],
    "oscar": [104, 132],
    "regina-rematch": [105, 133],
    "robin": [106, 134],
    "kadina": [109, 110],
    "bernard": [114, 144],
    "turner": [135, 136],
    "dale": [137, 138],
    "vincent-gatekeeper": [139, 143],
}
CAREER_BOSS_REWARDS = [145, 144, 143, 105, 106]
CAREER_TOURNAMENT_REWARDS = [107, 108, 115, 132, 133, 134]
CAREER_GOLD_SAUCER_BONUS: dict[str, list[int]] = {
    "gs-high-ground": [135],
    "gs-outflanked": [136],
    "gs-mais-here": [137, 138],
    "gs-luxury-real-estate": [139, 140],
    "gs-behind-enemy-lines": [141],
    "gs-chadley-callous": [142],
}
CAREER_CARNIVAL_DRILL_CARDS: dict[str, list[int]] = {
    "cc-power-down-practice": [20],
    "cc-chain-reactions": [48, 50],
    "cc-major-power-outage": [61, 62],
    "cc-back-to-replace-ics": [52, 54],
    "cc-replacement-test": [59],
}


def fetch_wave7_runtime_snapshot(
    classic_root: Path,
    *,
    output_root: Path | None = None,
) -> dict[str, Any]:
    """Read-only Node/Vite SSR dump of Gold Saucer, Tournament, Career, Progress & Banter."""
    _, cwd, env = _classic_node_subprocess_options(
        classic_root, output_root=output_root
    )
    script = """
import {withRuntime} from './tools/runtime.mjs';
await withRuntime(async load => {
  const {goldSaucerChallenges, survivalChallenges} = await load('gold-saucer-catalog');
  const {TOURNAMENT_ROUNDS} = await load('tournament-session');
  const {challengers} = await load('challengers');
  const {bossChallengers} = await load('boss-challengers');
  const {puzzleCatalog} = await load('puzzle-catalog');
  const {deckPresets} = await load('cards');
  const {CAREER_STARTER_SIDEBOARD, TOURNAMENT_CHAMPIONSHIP_ID, getCardUnlockSources} = await load('career');
  const {BLOOD_RANKS} = await load('progress');
  const {BANTER_OPPONENT_IDS, getChallengerBanter} = await load('challenger-banter');
  const {setLocale, t} = await load('i18n/index');
  const {
    goldSaucerChallengeTitle, survivalChallengeTitle, survivalRoundOpponentLabel,
    tournamentStageLabel, tournamentOpponentLabel, bloodRankTitle, opponentRegionName,
  } = await load('i18n/game-labels');

  const gsSummaryKeys = {
    'gs-high-ground': 'gsHighGroundSummary',
    'gs-outflanked': 'gsOutflankedSummary',
    'gs-mais-here': 'gsMaisHereSummary',
    'gs-luxury-real-estate': 'gsLuxuryRealEstateSummary',
    'gs-behind-enemy-lines': 'gsBehindEnemyLinesSummary',
    'gs-chadley-callous': 'gsChadleyCallousSummary',
  };
  const survSummaryKeys = {
    'survival-boot-camp': 'gsBootCampSummary',
    'survival-extreme': 'gsExtremeSummary',
    'survival-nightmare': 'gsNightmareSummary',
  };

  const gsOut = goldSaucerChallenges.map(c => {
    setLocale('en');
    const nameEn = goldSaucerChallengeTitle(c.id);
    const summaryEn = t(gsSummaryKeys[c.id]);
    setLocale('zh-CN');
    const nameZh = goldSaucerChallengeTitle(c.id);
    const summaryZh = t(gsSummaryKeys[c.id]);
    setLocale('zh-TW');
    const nameZhTw = goldSaucerChallengeTitle(c.id);
    const summaryZhTw = t(gsSummaryKeys[c.id]);
    setLocale('ja');
    const nameJa = goldSaucerChallengeTitle(c.id);
    const summaryJa = t(gsSummaryKeys[c.id]);
    return {
      ...c,
      nameEn,
      nameZh,
      nameZhTw,
      nameJa,
      summaryEn,
      summaryZh,
      summaryZhTw,
      summaryJa,
      opponentNameEn: c.opponentName,
      opponentNameZh: `金碟挑战者 · ${nameZh}`,
      opponentNameZhTw: `金碟挑戰者 · ${nameZhTw}`,
      opponentNameJa: `ゴールドソーサー挑戦者 · ${nameJa}`,
    };
  });

  const survOut = survivalChallenges.map(s => {
    setLocale('en');
    const nameEn = survivalChallengeTitle(s.id);
    const summaryEn = t(survSummaryKeys[s.id]);
    setLocale('zh-CN');
    const nameZh = survivalChallengeTitle(s.id);
    const summaryZh = t(survSummaryKeys[s.id]);
    setLocale('zh-TW');
    const nameZhTw = survivalChallengeTitle(s.id);
    const summaryZhTw = t(survSummaryKeys[s.id]);
    setLocale('ja');
    const nameJa = survivalChallengeTitle(s.id);
    const summaryJa = t(survSummaryKeys[s.id]);
    const rounds = s.rounds.map(r => {
      setLocale('en');
      const oppEn = survivalRoundOpponentLabel(r.round, r.opponentStrategy, r.bossId);
      setLocale('zh-CN');
      const oppZh = survivalRoundOpponentLabel(r.round, r.opponentStrategy, r.bossId);
      setLocale('zh-TW');
      const oppZhTw = survivalRoundOpponentLabel(r.round, r.opponentStrategy, r.bossId);
      setLocale('ja');
      const oppJa = survivalRoundOpponentLabel(r.round, r.opponentStrategy, r.bossId);
      return {...r, opponentNameEn: oppEn, opponentNameZh: oppZh, opponentNameZhTw: oppZhTw, opponentNameJa: oppJa};
    });
    return {...s, nameEn, nameZh, nameZhTw, nameJa, summaryEn, summaryZh, summaryZhTw, summaryJa, rounds};
  });

  const tournamentOut = TOURNAMENT_ROUNDS.map(r => {
    setLocale('en');
    const stageEn = tournamentStageLabel(r.stage);
    const oppEn = tournamentOpponentLabel(r.opponentId, r.opponentName);
    setLocale('zh-CN');
    const stageZh = tournamentStageLabel(r.stage);
    const oppZh = tournamentOpponentLabel(r.opponentId, r.opponentName);
    setLocale('zh-TW');
    const stageZhTw = tournamentStageLabel(r.stage);
    const oppZhTw = tournamentOpponentLabel(r.opponentId, r.opponentName);
    setLocale('ja');
    const stageJa = tournamentStageLabel(r.stage);
    const oppJa = tournamentOpponentLabel(r.opponentId, r.opponentName);
    return {
      ...r,
      stageEn,
      stageZh,
      stageZhTw,
      stageJa,
      opponentNameEn: oppEn,
      opponentNameZh: oppZh,
      opponentNameZhTw: oppZhTw,
      opponentNameJa: oppJa,
    };
  });

  const bloodRanksOut = BLOOD_RANKS.map(r => {
    setLocale('en');
    const titleEn = bloodRankTitle(r.key);
    setLocale('zh-CN');
    const titleZh = bloodRankTitle(r.key);
    setLocale('zh-TW');
    const titleZhTw = bloodRankTitle(r.key);
    setLocale('ja');
    const titleJa = bloodRankTitle(r.key);
    return {...r, titleEn, titleZh, titleZhTw, titleJa};
  });

  const regions = ['kalm','under-junon','crows-nest','shinra-8','costa-del-sol','corel','gongaga','cosmo-canyon','nibel'];
  const regionNames = {};
  for (const r of regions) {
    setLocale('en');
    const en = opponentRegionName(r);
    setLocale('zh-CN');
    const zh = opponentRegionName(r);
    setLocale('zh-TW');
    const zhTw = opponentRegionName(r);
    setLocale('ja');
    const ja = opponentRegionName(r);
    regionNames[r] = {en, zh, zhTw, ja};
  }
  setLocale('en');
  regionNames['boss'] = {en: t('shadowbloodQueenName'), zh: '', zhTw: '', ja: ''};
  setLocale('zh-CN');
  regionNames['boss'].zh = t('shadowbloodQueenName');
  setLocale('zh-TW');
  regionNames['boss'].zhTw = t('shadowbloodQueenName');
  setLocale('ja');
  regionNames['boss'].ja = t('shadowbloodQueenName');

  const unlockSourcesByCard = {};
  for (let id = 1; id <= 145; id++) {
    unlockSourcesByCard[String(id)] = getCardUnlockSources(id);
  }

  const banter = {};
  for (const id of BANTER_OPPONENT_IDS) {
    banter[id] = {
      'zh-CN': getChallengerBanter(id, 'zh-CN'),
      'zh-TW': getChallengerBanter(id, 'zh-TW'),
      'en': getChallengerBanter(id, 'en'),
      'ja': getChallengerBanter(id, 'ja'),
    };
  }

  const payload = {
    goldSaucerChallenges: gsOut,
    survivalChallenges: survOut,
    tournamentRounds: tournamentOut,
    tournamentId: TOURNAMENT_CHAMPIONSHIP_ID,
    bloodRanks: bloodRanksOut,
    regionNames,
    starterDeck: [...deckPresets[0].cards],
    starterSideboard: [...CAREER_STARTER_SIDEBOARD],
    challengers: challengers.map(c => ({id: c.id, regionId: c.regionId, rewardCardId: c.rewardCardId})),
    bosses: bossChallengers.map(b => ({id: b.id, rewardCardId: b.rewardCardId})),
    puzzles: puzzleCatalog.map(p => ({id: p.id, originalRewardCardId: p.originalRewardCardId})),
    unlockSourcesByCard,
    banter,
  };
  process.stdout.write(JSON.stringify(payload) + '\\n');
});
"""
    proc = subprocess.run(
        ["node", "--input-type=module", "-e", script],
        cwd=cwd,
        env=env,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
        timeout=60,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"Wave 7 runtime snapshot failed (code={proc.returncode}): {proc.stderr}"
        )
    for line in reversed(proc.stdout.splitlines()):
        stripped = line.strip()
        if stripped.startswith("{"):
            return json.loads(stripped)
    raise RuntimeError(f"No JSON payload in Wave 7 runtime stdout: {proc.stdout!r}")


def _dedupe_card_ids(ids: list[int]) -> list[int]:
    out: list[int] = []
    seen: set[int] = set()
    for cid in ids:
        if cid not in seen:
            seen.add(cid)
            out.append(int(cid))
    return out


def export_wave7_data(classic_root: Path, output_root: Path) -> None:
    pkg = json.loads((classic_root / "package.json").read_text(encoding="utf-8"))
    source_version = str(pkg["version"])

    snap = fetch_wave7_runtime_snapshot(classic_root, output_root=output_root)

    # 1. assets/data/gold_saucer.v1.json (6 special challenges + 3 survival gauntlets)
    challenges_out = []
    for c in snap["goldSaucerChallenges"]:
        challenges_out.append(
            {
                "id": str(c["id"]),
                "name_en": str(c["nameEn"]),
                "name_zh": str(c["nameZh"]),
                "name_zh_tw": str(c["nameZhTw"]),
                "name_ja": str(c["nameJa"]),
                "summary_en": str(c["summaryEn"]),
                "summary_zh": str(c["summaryZh"]),
                "summary_zh_tw": str(c["summaryZhTw"]),
                "summary_ja": str(c["summaryJa"]),
                "gimmick": str(c["gimmick"]),
                "reward_card_id": int(c["rewardCardId"]),
                "opponent_name_en": str(c["opponentNameEn"]),
                "opponent_name_zh": str(c["opponentNameZh"]),
                "opponent_name_zh_tw": str(c["opponentNameZhTw"]),
                "opponent_name_ja": str(c["opponentNameJa"]),
                "opponent_strategy": str(c["opponentStrategy"]),
                "default_difficulty": str(c["defaultDifficulty"]),
                "opponent_deck": [int(cid) for cid in c["opponentDeck"]],
                "opening_board": [normalize_sparse_tile(t) for t in c["openingBoard"]],
                "bonus_player_hand": [int(cid) for cid in c.get("bonusPlayerHand", [])],
                "no_turn_draw": bool(c.get("noTurnDraw", False)),
            }
        )

    survival_out = []
    for s in snap["survivalChallenges"]:
        rounds_out = []
        for r in s["rounds"]:
            rounds_out.append(
                {
                    "round": int(r["round"]),
                    "opponent_name_en": str(r["opponentNameEn"]),
                    "opponent_name_zh": str(r["opponentNameZh"]),
                    "opponent_name_zh_tw": str(r["opponentNameZhTw"]),
                    "opponent_name_ja": str(r["opponentNameJa"]),
                    "opponent_strategy": str(r["opponentStrategy"]),
                    "difficulty": str(r["difficulty"]),
                    "opponent_deck": [int(cid) for cid in r["opponentDeck"]],
                    "draw_at_start": int(r["drawAtStart"]),
                    "no_turn_draw": bool(r["noTurnDraw"]),
                    "bonus_draw_row": (
                        int(r["bonusDrawRow"]) if r.get("bonusDrawRow") is not None else None
                    ),
                    "boss_id": str(r["bossId"]) if r.get("bossId") is not None else None,
                    "opening_board": (
                        [normalize_sparse_tile(t) for t in r["openingBoard"]]
                        if r.get("openingBoard") is not None
                        else None
                    ),
                }
            )
        survival_out.append(
            {
                "id": str(s["id"]),
                "name_en": str(s["nameEn"]),
                "name_zh": str(s["nameZh"]),
                "name_zh_tw": str(s["nameZhTw"]),
                "name_ja": str(s["nameJa"]),
                "summary_en": str(s["summaryEn"]),
                "summary_zh": str(s["summaryZh"]),
                "summary_zh_tw": str(s["summaryZhTw"]),
                "summary_ja": str(s["summaryJa"]),
                "reward_card_id": int(s["rewardCardId"]),
                "targets": {
                    "bronze": int(s["targets"]["bronze"]),
                    "silver": int(s["targets"]["silver"]),
                    "gold": int(s["targets"]["gold"]),
                },
                "rounds": rounds_out,
            }
        )

    gold_saucer_doc = {
        "schema_version": SCHEMA_VERSION,
        "source_project": "FF7QueensBloodClassic",
        "source_version": source_version,
        "rules_version": RULES_VERSION,
        "challenge_count": len(challenges_out),
        "survival_count": len(survival_out),
        "challenges": challenges_out,
        "survival": survival_out,
    }
    write_json(output_root / "assets" / "data" / "gold_saucer.v1.json", gold_saucer_doc)

    # 2. assets/data/tournament.v1.json (Shinra-8 Cruise Tournament 5 main + 1 exhibition)
    tournament_rounds_out = []
    for r in snap["tournamentRounds"]:
        tournament_rounds_out.append(
            {
                "round": int(r["round"]),
                "stage": str(r["stage"]),
                "stage_en": str(r["stageEn"]),
                "stage_zh": str(r["stageZh"]),
                "stage_zh_tw": str(r["stageZhTw"]),
                "stage_ja": str(r["stageJa"]),
                "is_exhibition": bool(r["isExhibition"]),
                "opponent_id": str(r["opponentId"]),
                "opponent_name_en": str(r["opponentNameEn"]),
                "opponent_name_zh": str(r["opponentNameZh"]),
                "opponent_name_zh_tw": str(r["opponentNameZhTw"]),
                "opponent_name_ja": str(r["opponentNameJa"]),
                "opponent_strategy": str(r["opponentStrategy"]),
                "difficulty": str(r["difficulty"]),
                "opponent_deck": [int(cid) for cid in r["opponentDeck"]],
            }
        )

    tournament_doc = {
        "schema_version": SCHEMA_VERSION,
        "source_project": "FF7QueensBloodClassic",
        "source_version": source_version,
        "rules_version": RULES_VERSION,
        "id": str(snap["tournamentId"]),
        "name_en": "Shinra-8 Cruise Tournament",
        "name_zh": "第八神罗丸游轮锦标赛",
        "name_zh_tw": "第八神羅丸遊輪錦標賽",
        "name_ja": "第八神羅丸・クイーンズ・ブラッド大会",
        "main_rounds": 5,
        "total_rounds": len(tournament_rounds_out),
        "retries_per_round": 1,
        "championship_reward_cards": list(CAREER_TOURNAMENT_REWARDS),
        "rounds": tournament_rounds_out,
    }
    write_json(output_root / "assets" / "data" / "tournament.v1.json", tournament_doc)

    # 3. assets/data/career.v1.json (12 Blood Ranks + 9-region ladder + 145/145 unlocks)
    blood_ranks_out = [
        {
            "rank": int(r["rank"]),
            "key": str(r["key"]),
            "title_en": str(r["titleEn"]),
            "title_zh": str(r["titleZh"]),
            "title_zh_tw": str(r["titleZhTw"]),
            "title_ja": str(r["titleJa"]),
            "min_points": int(r["minPoints"]),
        }
        for r in snap["bloodRanks"]
    ]

    challengers_by_region: dict[str, list[str]] = {}
    for c in snap["challengers"]:
        challengers_by_region.setdefault(str(c["regionId"]), []).append(str(c["id"]))

    region_progression_out = []
    for step in CAREER_REGION_LADDER:
        rid = step["id"]
        names = snap["regionNames"][rid]
        region_progression_out.append(
            {
                "id": rid,
                "order": step["order"],
                "name_en": str(names["en"]),
                "name_zh": str(names["zh"]),
                "name_zh_tw": str(names["zhTw"]),
                "name_ja": str(names["ja"]),
                "min_rank": step["min_rank"],
                "min_defeated": step["min_defeated"],
                "is_boss": step["is_boss"],
                "challenger_ids": (
                    [str(b["id"]) for b in snap["bosses"]]
                    if step["is_boss"]
                    else challengers_by_region.get(rid, [])
                ),
            }
        )

    unlock_grants: list[dict[str, Any]] = []
    for c in snap["challengers"]:
        cid = str(c["id"])
        reward = int(c["rewardCardId"])
        boosters = list(CAREER_CHALLENGER_BOOSTERS.get(cid, []))
        unlock_grants.append(
            {
                "kind": "challenger",
                "target_id": cid,
                "reward_card_id": reward,
                "booster_cards": boosters,
                "cards": _dedupe_card_ids([reward, *boosters]),
            }
        )

    unlock_grants.append(
        {
            "kind": "boss",
            "target_id": "shadowblood-queen",
            "reward_card_id": 145,
            "booster_cards": [c for c in CAREER_BOSS_REWARDS if c != 145],
            "cards": list(CAREER_BOSS_REWARDS),
        }
    )

    unlock_grants.append(
        {
            "kind": "tournament",
            "target_id": str(snap["tournamentId"]),
            "reward_card_id": None,
            "booster_cards": [],
            "cards": list(CAREER_TOURNAMENT_REWARDS),
        }
    )

    for p in snap["puzzles"]:
        pid = str(p["id"])
        orig_reward = (
            int(p["originalRewardCardId"])
            if p.get("originalRewardCardId") is not None
            else None
        )
        drill_cards = list(CAREER_CARNIVAL_DRILL_CARDS.get(pid, []))
        combined = _dedupe_card_ids(
            ([orig_reward] if orig_reward is not None else []) + drill_cards
        )
        unlock_grants.append(
            {
                "kind": "carnival",
                "target_id": pid,
                "reward_card_id": orig_reward,
                "booster_cards": drill_cards,
                "cards": combined,
            }
        )

    for c in snap["goldSaucerChallenges"]:
        gid = str(c["id"])
        reward = int(c["rewardCardId"])
        bonus = list(CAREER_GOLD_SAUCER_BONUS.get(gid, []))
        unlock_grants.append(
            {
                "kind": "gold_saucer",
                "target_id": gid,
                "reward_card_id": reward,
                "booster_cards": bonus,
                "cards": _dedupe_card_ids([reward, *bonus]),
            }
        )

    for s in snap["survivalChallenges"]:
        sid = str(s["id"])
        reward = int(s["rewardCardId"])
        unlock_grants.append(
            {
                "kind": "survival",
                "target_id": sid,
                "reward_card_id": reward,
                "booster_cards": [],
                "cards": [reward],
            }
        )

    # Cross-check against classic career.ts runtime unlock sources
    runtime_sources = snap["unlockSourcesByCard"]
    for card_id in range(1, 146):
        assert len(runtime_sources[str(card_id)]) > 0, (
            f"Classic career.ts missing unlock source for card #{card_id}"
        )

    career_doc = {
        "schema_version": SCHEMA_VERSION,
        "source_project": "FF7QueensBloodClassic",
        "source_version": source_version,
        "rules_version": RULES_VERSION,
        "total_numbered_cards": 145,
        "total_max_copies": 85 * 2 + 60 * 1,
        "free_play_unlocks_all": True,
        "blood_ranks": blood_ranks_out,
        "region_progression": region_progression_out,
        "starter_deck": [int(cid) for cid in snap["starterDeck"]],
        "starter_sideboard": [int(cid) for cid in snap["starterSideboard"]],
        "unlock_grants": unlock_grants,
    }
    write_json(output_root / "assets" / "data" / "career.v1.json", career_doc)

    # 4. assets/data/banter.v1.json (33 challengers + Boss + 4 cruise tournament rivals = 38, 4 locales)
    banter_entries: dict[str, dict[str, dict[str, str]]] = {}
    for opp_id, loc_map in snap["banter"].items():
        entry_locs: dict[str, dict[str, str]] = {}
        for loc in ("zh-CN", "zh-TW", "en", "ja"):
            b = loc_map[loc]
            entry_locs[loc] = {
                "intro": str(b["intro"]),
                "player_win": str(b["playerWin"]),
                "player_loss": str(b["playerLoss"]),
            }
        banter_entries[str(opp_id)] = entry_locs

    banter_doc = {
        "schema_version": SCHEMA_VERSION,
        "source_project": "FF7QueensBloodClassic",
        "source_version": source_version,
        "entry_count": len(banter_entries),
        "entries": banter_entries,
    }
    write_json(output_root / "assets" / "data" / "banter.v1.json", banter_doc)


def _validate_opening_board_with_terrain(
    board: list[dict[str, Any]],
    card_by_id: dict[int, dict[str, Any]],
    label: str,
) -> None:
    seen: set[tuple[int, int]] = set()
    for tile in board:
        r, c = tile["row"], tile["col"]
        assert 0 <= r < 3 and 0 <= c < 5, f"{label}: tile ({r},{c}) out of bounds"
        assert (r, c) not in seen, f"{label}: duplicate tile ({r},{c})"
        seen.add((r, c))
        has_card = tile.get("card_id") is not None
        has_pawns = tile.get("pawns") is not None
        has_terrain = tile.get("tile_bonus") is not None
        assert not (has_card and has_pawns), f"{label}: tile ({r},{c}) cannot have both card_id and pawns"
        assert has_card or has_pawns or has_terrain, f"{label}: tile ({r},{c}) is completely empty"
        if has_card:
            assert tile["owner"] in (0, 1), f"{label}: card tile ({r},{c}) needs owner 0/1"
            assert tile["card_id"] in card_by_id, f"{label}: unknown board card #{tile['card_id']}"
        elif has_pawns:
            assert tile["owner"] in (0, 1), f"{label}: pawn tile ({r},{c}) needs owner 0/1"
            assert 1 <= tile["pawns"] <= 3, f"{label}: invalid pawn rank {tile['pawns']}"
        else:
            assert tile["owner"] is None, f"{label}: neutral terrain tile ({r},{c}) must have owner=null"
            assert isinstance(tile["tile_bonus"], int) and tile["tile_bonus"] != 0


def verify_wave7_outputs(
    output_root: Path,
    card_by_id: dict[int, dict[str, Any]] | None = None,
) -> None:
    """Offline validator for Wave 7 JSON assets + strict 145/145 zero-dead-card career check."""
    if card_by_id is None:
        cards_doc = json.loads(
            (output_root / "assets" / "data" / "cards.v1.json").read_text(encoding="utf-8")
        )
        card_by_id = {c["id"]: c for c in cards_doc["cards"] + cards_doc["tokens"]}

    challengers_doc = json.loads(
        (output_root / "assets" / "data" / "challengers.v1.json").read_text(encoding="utf-8")
    )
    puzzles_doc = json.loads(
        (output_root / "assets" / "data" / "puzzles.v1.json").read_text(encoding="utf-8")
    )
    valid_strategies = set(challengers_doc["strategies"])
    valid_challenger_ids = {c["npc_id"] for c in challengers_doc["challengers"]}
    valid_puzzle_ids = {p["id"] for p in puzzles_doc["puzzles"]}

    gs_path = output_root / "assets" / "data" / "gold_saucer.v1.json"
    tourn_path = output_root / "assets" / "data" / "tournament.v1.json"
    career_path = output_root / "assets" / "data" / "career.v1.json"
    banter_path = output_root / "assets" / "data" / "banter.v1.json"

    for p in (gs_path, tourn_path, career_path, banter_path):
        if not p.is_file():
            raise FileNotFoundError(f"Expected Wave 7 output file missing: {p}")

    # 1. Validate gold_saucer.v1.json
    gs = json.loads(gs_path.read_text(encoding="utf-8"))
    assert gs["schema_version"] == 1
    assert gs["rules_version"] == RULES_VERSION
    assert gs["challenge_count"] == len(gs["challenges"]) == 6
    assert gs["survival_count"] == len(gs["survival"]) == 3

    expected_gs_ids = {
        "gs-high-ground",
        "gs-outflanked",
        "gs-mais-here",
        "gs-luxury-real-estate",
        "gs-behind-enemy-lines",
        "gs-chadley-callous",
    }
    assert {c["id"] for c in gs["challenges"]} == expected_gs_ids
    for c in gs["challenges"]:
        assert all(
            c[k].strip()
            for k in (
                "name_en",
                "name_zh",
                "name_zh_tw",
                "name_ja",
                "summary_en",
                "summary_zh",
                "summary_zh_tw",
                "summary_ja",
                "opponent_name_en",
                "opponent_name_zh",
                "opponent_name_zh_tw",
                "opponent_name_ja",
            )
        )
        assert c["gimmick"] in {"terrain", "formation", "support-hand"}
        assert 1 <= c["reward_card_id"] <= 145
        assert c["opponent_strategy"] in valid_strategies
        assert c["default_difficulty"] in VALID_DIFFICULTIES
        _validate_15_card_deck(c["opponent_deck"], card_by_id, f"gs:{c['id']}")
        _validate_opening_board_with_terrain(c["opening_board"], card_by_id, f"gs:{c['id']}")
        for cid in c["bonus_player_hand"]:
            assert cid in card_by_id, f"gs:{c['id']} invalid bonus_player_hand card #{cid}"

    expected_surv_rounds = {
        "survival-boot-camp": 3,
        "survival-extreme": 4,
        "survival-nightmare": 5,
    }
    assert {s["id"] for s in gs["survival"]} == set(expected_surv_rounds.keys())
    for s in gs["survival"]:
        sid = s["id"]
        assert all(
            s[k].strip()
            for k in (
                "name_en",
                "name_zh",
                "name_zh_tw",
                "name_ja",
                "summary_en",
                "summary_zh",
                "summary_zh_tw",
                "summary_ja",
            )
        )
        assert 1 <= s["reward_card_id"] <= 145
        tgt = s["targets"]
        assert 0 < tgt["bronze"] < tgt["silver"] < tgt["gold"]
        rounds = s["rounds"]
        assert len(rounds) == expected_surv_rounds[sid]
        for idx, r in enumerate(rounds, start=1):
            assert r["round"] == idx
            assert all(
                r[k].strip()
                for k in ("opponent_name_en", "opponent_name_zh", "opponent_name_zh_tw", "opponent_name_ja")
            )
            assert r["opponent_strategy"] in valid_strategies
            assert r["difficulty"] in VALID_DIFFICULTIES
            _validate_15_card_deck(r["opponent_deck"], card_by_id, f"{sid}:r{idx}")
            assert 0 <= r["draw_at_start"] <= 5
            if r["bonus_draw_row"] is not None:
                assert r["bonus_draw_row"] in (0, 1, 2)
            if r["opening_board"] is not None:
                _validate_opening_board_with_terrain(
                    r["opening_board"], card_by_id, f"{sid}:r{idx}"
                )
        if sid == "survival-nightmare":
            final_r = rounds[-1]
            assert final_r["boss_id"] == "shadowblood-queen"
            assert final_r["opponent_strategy"] == "queen"
            assert final_r["opening_board"] is not None

    # 2. Validate tournament.v1.json
    tourn = json.loads(tourn_path.read_text(encoding="utf-8"))
    assert tourn["schema_version"] == 1
    assert tourn["rules_version"] == RULES_VERSION
    assert tourn["main_rounds"] == 5
    assert tourn["total_rounds"] == len(tourn["rounds"]) == 6
    assert tourn["retries_per_round"] == 1
    assert tourn["name_en"].strip() and tourn["name_zh"].strip()
    assert tourn["name_zh_tw"].strip() and tourn["name_ja"].strip()
    assert len(tourn["championship_reward_cards"]) >= 1
    for cid in tourn["championship_reward_cards"]:
        assert 1 <= cid <= 145 and cid in card_by_id

    expected_stages = ["round-1", "round-2", "round-3", "semifinal", "final", "exhibition"]
    assert [r["stage"] for r in tourn["rounds"]] == expected_stages
    for idx, r in enumerate(tourn["rounds"], start=1):
        assert r["round"] == idx
        assert r["is_exhibition"] == (idx == 6)
        assert all(
            r[k].strip()
            for k in (
                "stage_en",
                "stage_zh",
                "stage_zh_tw",
                "stage_ja",
                "opponent_name_en",
                "opponent_name_zh",
                "opponent_name_zh_tw",
                "opponent_name_ja",
            )
        )
        assert r["opponent_strategy"] in valid_strategies
        assert r["difficulty"] in VALID_DIFFICULTIES
        _validate_15_card_deck(r["opponent_deck"], card_by_id, f"tournament:r{idx}")

    # 3. Validate career.v1.json (12 ranks, deadlock-free 9-region + boss ladder, 145/145 full copies!)
    career = json.loads(career_path.read_text(encoding="utf-8"))
    assert career["schema_version"] == 1
    assert career["rules_version"] == RULES_VERSION
    assert career["total_numbered_cards"] == 145
    assert career["total_max_copies"] == 230

    ranks = career["blood_ranks"]
    assert len(ranks) == 12
    prev_pts = -1
    for idx, rk in enumerate(ranks, start=1):
        assert rk["rank"] == idx
        assert (
            rk["key"].strip()
            and rk["title_en"].strip()
            and rk["title_zh"].strip()
            and rk["title_zh_tw"].strip()
            and rk["title_ja"].strip()
        )
        assert rk["min_points"] > prev_pts
        prev_pts = rk["min_points"]

    # Validate region unlock ladder reachability (zero deadlocks!)
    ladder = career["region_progression"]
    assert len(ladder) == 10  # 9 regions + boss
    non_boss_regions = [r for r in ladder if not r["is_boss"]]
    boss_steps = [r for r in ladder if r["is_boss"]]
    assert len(non_boss_regions) == 9 and len(boss_steps) == 1
    assert {r["id"] for r in non_boss_regions} == VALID_REGIONS

    def rank_for_points(pts: int) -> int:
        cur = 1
        for rk in ranks:
            if pts >= rk["min_points"]:
                cur = rk["rank"]
        return cur

    defeated_so_far = 0
    seen_ladder_challengers: set[str] = set()
    for step in ladder:
        assert (
            step["name_en"].strip()
            and step["name_zh"].strip()
            and step["name_zh_tw"].strip()
            and step["name_ja"].strip()
        )
        cur_rank = rank_for_points(defeated_so_far)
        assert cur_rank >= step["min_rank"], (
            f"Career ladder deadlock at {step['id']}: max reachable rank {cur_rank} < min_rank {step['min_rank']}"
        )
        assert defeated_so_far >= step["min_defeated"], (
            f"Career ladder deadlock at {step['id']}: max defeated {defeated_so_far} < min_defeated {step['min_defeated']}"
        )
        assert len(step["challenger_ids"]) >= 1
        for cid in step["challenger_ids"]:
            seen_ladder_challengers.add(cid)
        defeated_so_far += len(step["challenger_ids"])
    assert seen_ladder_challengers == (valid_challenger_ids | {"shadowblood-queen"})
    assert rank_for_points(defeated_so_far + 1) == 12, "Max rank 12 must be reachable"

    # Starter deck & sideboard legality
    _validate_15_card_deck(career["starter_deck"], card_by_id, "career:starter_deck")
    assert len(career["starter_sideboard"]) == 6
    for cid in career["starter_sideboard"]:
        assert 1 <= cid <= 15 and card_by_id[cid]["rarity"] == "standard"

    # Simulate Career collection from starter -> full completion (145/145 zero-dead-card assertion!)
    def cap_for(cid: int) -> int:
        return 1 if card_by_id[cid]["rarity"] == "legendary" else 2

    owned: dict[int, int] = {cid: 0 for cid in range(1, 146)}
    sources_by_card: dict[int, list[str]] = {cid: [] for cid in range(1, 146)}

    for cid in career["starter_deck"]:
        owned[cid] = min(cap_for(cid), owned[cid] + 1)
    for cid in career["starter_sideboard"]:
        owned[cid] = cap_for(cid)
    for cid, cnt in owned.items():
        if cnt > 0:
            sources_by_card[cid].append("starter")

    # Verify starter deck is immediately playable at 0 wins, while #145 is locked
    starter_needed: dict[int, int] = {}
    for cid in career["starter_deck"]:
        starter_needed[cid] = starter_needed.get(cid, 0) + 1
    for cid, need in starter_needed.items():
        assert owned[cid] >= need, f"Starter deck card #{cid} needs {need}, owned {owned[cid]}"
    assert owned[145] == 0, "#145 Shadowblood Queen must be locked at Career start"

    # Apply all unlock_grants and verify target IDs & full 145/145 coverage
    grant_counts: dict[str, int] = {}
    for g in career["unlock_grants"]:
        kind = g["kind"]
        tid = g["target_id"]
        grant_counts[kind] = grant_counts.get(kind, 0) + 1
        if kind == "challenger":
            assert tid in valid_challenger_ids, f"Unknown career challenger target {tid}"
        elif kind == "boss":
            assert tid == "shadowblood-queen"
        elif kind == "tournament":
            assert tid == tourn["id"]
        elif kind == "carnival":
            assert tid in valid_puzzle_ids, f"Unknown career carnival target {tid}"
        elif kind == "gold_saucer":
            assert tid in expected_gs_ids, f"Unknown career gold_saucer target {tid}"
        elif kind == "survival":
            assert tid in expected_surv_rounds, f"Unknown career survival target {tid}"
        else:
            raise AssertionError(f"Unknown career unlock grant kind: {kind!r}")

        assert len(g["cards"]) >= 1, f"Empty card grant for {kind}:{tid}"
        for cid in g["cards"]:
            assert 1 <= cid <= 145 and cid in card_by_id, f"Illegal grant card #{cid} in {kind}:{tid}"
            owned[cid] = cap_for(cid)
            sources_by_card[cid].append(f"{kind}:{tid}")

    assert grant_counts.get("challenger") == 33
    assert grant_counts.get("boss") == 1
    assert grant_counts.get("tournament") == 1
    assert grant_counts.get("carnival") == 22
    assert grant_counts.get("gold_saucer") == 6
    assert grant_counts.get("survival") == 3

    dead_cards = [cid for cid in range(1, 146) if owned[cid] != cap_for(cid)]
    assert not dead_cards, f"Career dead/under-capped numbered cards: {dead_cards}"
    unsourced = [cid for cid in range(1, 146) if not sources_by_card[cid]]
    assert not unsourced, f"Career unsourced cards: {unsourced}"
    total_owned_copies = sum(owned.values())
    assert total_owned_copies == 230, f"Expected 230 full copies, got {total_owned_copies}"

    # 4. Validate banter.v1.json
    banter = json.loads(banter_path.read_text(encoding="utf-8"))
    assert banter["schema_version"] == 1
    entries = banter["entries"]
    assert banter["entry_count"] == len(entries)
    required_banter_ids = (
        valid_challenger_ids
        | {"shadowblood-queen"}
        | {r["opponent_id"] for r in tourn["rounds"]}
    )
    missing_banter = sorted(required_banter_ids - set(entries.keys()))
    assert not missing_banter, f"Missing banter entries for: {missing_banter}"
    for opp_id, loc_map in entries.items():
        for loc in ("zh-CN", "zh-TW", "en", "ja"):
            assert loc in loc_map, f"banter[{opp_id}] missing locale {loc}"
            for field in ("intro", "player_win", "player_loss"):
                val = loc_map[loc].get(field, "")
                assert isinstance(val, str) and val.strip(), (
                    f"banter[{opp_id}][{loc}].{field} is empty"
                )

    print(
        "VERIFY WAVE7 PASS | "
        f"gold_saucer(challenges={len(gs['challenges'])}, survival={len(gs['survival'])}) | "
        f"tournament(rounds={len(tourn['rounds'])}) | "
        f"career(ranks={len(ranks)}, regions={len(ladder)}, grants={len(career['unlock_grants'])}, "
        f"collectible=145/145, copies={total_owned_copies}/230, dead_cards=0) | "
        f"banter(opponents={len(entries)})"
    )


# ---------------------------------------------------------------------------
# Official FF7 Rebirth Localization Calibration Overrides (zh-CN / zh-TW / ja / en)
# Applied after export so re-running export_classic_data.py never reverts official names.
# ---------------------------------------------------------------------------

OFFICIAL_PUZZLE_CATEGORY_LABELS: dict[str, dict[str, str]] = {
    "easy": {"en": "Basic", "zh-CN": "解谜初级", "zh-TW": "解謎初級", "ja": "パズル初級"},
    "advanced": {"en": "Advanced", "zh-CN": "解谜高级", "zh-TW": "解謎高級", "ja": "パズル上級"},
    "collection": {"en": "Collector's", "zh-CN": "角色挑战", "zh-TW": "角色挑戰", "ja": "メモリアル"},
    "skill-drill": {"en": "Skill Drills", "zh-CN": "技能问题", "zh-TW": "技能問題", "ja": "スキルリドル"},
}

OFFICIAL_PUZZLE_HINT_TERM_FIXES_ZH: list[tuple[str, str]] = [
    ("枪鹰", "针吻鸟"),
    ("夺心魔", "精神吸取者"),
    ("死轮", "公牛马达"),
    ("火焰兵", "重火力兵"),
    ("冬贝利王", "提灯怪王"),
    ("始祖龙", "圣柜龙"),
    ("结晶蟹", "响板蟹"),
    ("毒气漂浮体", "漂浮豚鱼"),
    ("基·纳塔克", "义·纳塔塔克"),
    ("沙漠鱼人", "砂鱼人"),
    ("毒鼠", "生化鼠"),
    ("嵌合虫", "混成昆虫"),
    ("裁判官", "审判者"),
    ("基幽灵", "义族的亡灵"),
    ("沙猪派", "南瓜幽鬼刺猬"),
    ("双石像鬼", "双巨岩魔像"),
    ("赤红十三", "赤红XIII"),
    ("双面魔导光环", "双面相光环"),
    ("双斯基斯基", "双奇奇奇亚秋"),
    ("莫古力", "莫古利"),
    ("无爱之诗", "LOVELESS"),
    ("迪欧", "迪欧园长"),
    ("双黑蝠", "双黑蝙蝠"),
    ("加里安野兽", "迦瑞安野兽"),
    ("里克图斯", "欢乐怪"),
    ("两栖兽", "触返蛙"),
    ("加吉甘迪", "石化蜥龙"),
    ("巨钳兽", "星座蜗牛"),
    ("死神尾蝎", "阿拉克兰"),
    ("米德加尔特大蛇", "米德加尔特巨蛇"),
]

OFFICIAL_PUZZLE_HINT_TERM_FIXES_ZH_TW: list[tuple[str, str]] = [
    ("槍鷹", "針吻鳥"),
    ("奪心魔", "精神吸取者"),
    ("死輪", "公牛馬達"),
    ("火焰兵", "重火力兵"),
    ("冬貝利王", "提燈怪王"),
    ("始祖龍", "聖櫃龍"),
    ("結晶蟹", "響板蟹"),
    ("毒氣漂浮體", "漂浮豚魚"),
    ("基·納塔克", "義．納塔塔克"),
    ("沙漠魚人", "砂魚人"),
    ("毒鼠", "生化鼠"),
    ("嵌合蟲", "混成昆蟲"),
    ("愛麗絲", "艾莉絲"),
    ("裁判官", "審判者"),
    ("基幽靈", "義族的亡靈"),
    ("沙豬派", "南瓜幽鬼刺蝟"),
    ("雙石像鬼", "雙巨岩魔像"),
    ("赤紅十三", "赤紅XIII"),
    ("雙面魔導光環", "雙面相光環"),
    ("雙斯基斯基", "雙奇奇奇亞秋"),
    ("莫古力", "莫古利"),
    ("無愛之詩", "LOVELESS"),
    ("迪歐", "迪歐園長"),
    ("雙黑蝠", "雙黑蝙蝠"),
    ("加里安野獸", "迦瑞安野獸"),
    ("里克圖斯", "歡樂幽鬼"),
    ("兩棲獸", "觸返蛙"),
    ("加吉甘迪", "石化蜥龍"),
    ("巨鉗獸", "星座蝸牛"),
    ("死神尾蠍", "阿拉克蘭"),
    ("米德加爾特大蛇", "米德加爾特巨蛇"),
]

OFFICIAL_GOLD_SAUCER_OVERRIDES: dict[str, dict[str, str]] = {
    "gs-high-ground": {
        "name_zh": "机关盘面：勇敢战争",
        "name_zh_tw": "機關盤面：勇敢戰爭",
        "name_ja": "トリックボード：ブレイブリーウォー",
        "opponent_name_zh": "金碟挑战者 · 勇敢战争",
        "opponent_name_zh_tw": "金碟挑戰者 · 勇敢戰爭",
        "opponent_name_ja": "ゴールドソーサー挑戦者 · ブレイブリーウォー",
    },
    "gs-outflanked": {
        "name_zh": "机关盘面：双面夹击",
        "name_zh_tw": "機關盤面：雙面夾擊",
        "name_ja": "トリックボード：はさみうち",
        "opponent_name_zh": "金碟挑战者 · 双面夹击",
        "opponent_name_zh_tw": "金碟挑戰者 · 雙面夾擊",
        "opponent_name_ja": "ゴールドソーサー挑戦者 · はさみうち",
    },
    "gs-mais-here": {
        "name_zh": "支援对战：MAI降临",
        "name_zh_tw": "支援對戰：MAI降臨",
        "name_ja": "サポートバウト：MAI降臨",
        "opponent_name_zh": "金碟挑战者 · MAI降临",
        "opponent_name_zh_tw": "金碟挑戰者 · MAI降臨",
        "opponent_name_ja": "ゴールドソーサー挑戦者 · MAI降臨",
    },
    "gs-luxury-real-estate": {
        "name_zh": "支援对战：阵地升级者",
        "name_zh_tw": "支援對戰：陣地升級者",
        "name_ja": "サポートバウト：ランドランカーズ",
        "opponent_name_zh": "金碟挑战者 · 阵地升级者",
        "opponent_name_zh_tw": "金碟挑戰者 · 陣地升級者",
        "opponent_name_ja": "ゴールドソーサー挑戦者 · ランドランカーズ",
    },
    "gs-behind-enemy-lines": {
        "name_zh": "机关盘面：背后攻击",
        "name_zh_tw": "機關盤面：背後攻擊",
        "name_ja": "トリックボード：バックアタック",
        "opponent_name_zh": "金碟挑战者 · 背后攻击",
        "opponent_name_zh_tw": "金碟挑戰者 · 背後攻擊",
        "opponent_name_ja": "ゴールドソーサー挑戦者 · バックアタック",
    },
    "gs-chadley-callous": {
        "name_zh": "支援对战：残忍无情的查德利",
        "name_zh_tw": "支援對戰：殘忍無情的查德利",
        "name_ja": "サポートバウト：無慈悲なるチャドリー",
        "opponent_name_zh": "金碟挑战者 · 残忍无情的查德利",
        "opponent_name_zh_tw": "金碟挑戰者 · 殘忍無情的查德利",
        "opponent_name_ja": "ゴールドソーサー挑戦者 · 無慈悲なるチャドリー",
    },
}

OFFICIAL_SURVIVAL_OVERRIDES: dict[str, dict[str, str]] = {
    "survival-boot-camp": {
        "name_zh": "生存战：初级",
        "name_zh_tw": "生存戰：初級",
        "name_ja": "サバイバルビギニング",
    },
    "survival-extreme": {
        "name_zh": "极限生存",
        "name_zh_tw": "極限生存",
        "name_ja": "サバイバルエクストリーム",
    },
    "survival-nightmare": {
        "name_zh": "终极生存",
        "name_zh_tw": "終極生存",
        "name_ja": "アルティメットサバイバル",
    },
}

OFFICIAL_REGION_OVERRIDES: dict[str, dict[str, str]] = {
    "nibel": {
        "name_zh": "尼福尔",
        "name_zh_tw": "尼福爾",
        "name_ja": "ニブル",
    },
}

OFFICIAL_CHALLENGER_NAME_OVERRIDES: dict[str, dict[str, str]] = {
    "ned": {"name_zh": "榭德", "name_zh_tw": "榭德", "name_ja": "シェド"},
    "zahira": {"name_zh": "芙莉", "name_zh_tw": "芙莉", "name_ja": "ジーヴル"},
    "devin-moore": {
        "name_zh": "穆尔双子（兄）",
        "name_zh_tw": "穆爾雙子（兄）",
        "name_ja": "ツインズのムーア（兄）",
    },
    "darren-moore": {
        "name_zh": "穆尔双子（弟）",
        "name_zh_tw": "穆爾雙子（弟）",
        "name_ja": "ツインズのムーア（弟）",
    },
    "cameron": {"name_zh": "卡马洛", "name_zh_tw": "卡馬洛", "name_ja": "カマロ"},
    "regina": {"name_zh": "蕾吉", "name_zh_tw": "蕾吉", "name_ja": "レジー"},
    "regina-rematch": {
        "name_zh": "蕾吉（再战）",
        "name_zh_tw": "蕾吉（再戰）",
        "name_ja": "レジー（再戦）",
    },
    "lidrehl": {"name_zh": "里德拉尔", "name_zh_tw": "里德拉爾", "name_ja": "リドラル"},
    "navalan": {"name_zh": "纳瓦拉", "name_zh_tw": "納瓦拉", "name_ja": "ナバラ"},
    "wize-3": {
        "name_zh": "怀兹 Type III Ver.2.0",
        "name_zh_tw": "懷茲 Type III Ver.2.0",
        "name_ja": "ワイズ Type III Ver.2.0",
    },
}

OFFICIAL_BLOOD_RANKS_OVERRIDES: dict[int, dict[str, str]] = {
    1: {"title_en": "Blood Peasant", "title_zh": "战血奴隶", "title_zh_tw": "戰血奴隸", "title_ja": "戦血の奴隷"},
    2: {"title_en": "Blood Servant", "title_zh": "战血贫民", "title_zh_tw": "戰血貧民", "title_ja": "戦血の貧民"},
    3: {"title_en": "Blood Squire", "title_zh": "战血平民", "title_zh_tw": "戰血平民", "title_ja": "戦血の平民"},
    4: {"title_en": "Blood Acolyte", "title_zh": "战血随从", "title_zh_tw": "戰血隨從", "title_ja": "戦血の従者"},
    5: {"title_en": "Blood Knight", "title_zh": "战血骑士", "title_zh_tw": "戰血騎士", "title_ja": "戦血の騎士"},
    6: {"title_en": "Blood Knight Second Class", "title_zh": "战血队长", "title_zh_tw": "戰血隊長", "title_ja": "戦血の隊長"},
    7: {"title_en": "Blood Captain", "title_zh": "战血团长", "title_zh_tw": "戰血團長", "title_ja": "戦血の団長"},
    8: {"title_en": "Blood Tactician", "title_zh": "战血军师", "title_zh_tw": "戰血軍師", "title_ja": "戦血の軍師"},
    9: {"title_en": "Blood Marquis", "title_zh": "战血侯爵", "title_zh_tw": "戰血侯爵", "title_ja": "戦血の侯爵"},
    10: {"title_en": "Blood Sovereign", "title_zh": "战血君主", "title_zh_tw": "戰血君主", "title_ja": "戦血の君主"},
    11: {"title_en": "Blood Executioner", "title_zh": "战血处刑人", "title_zh_tw": "戰血處刑人", "title_ja": "戦血の処刑人"},
    12: {"title_en": "Blood Champion", "title_zh": "战血英雄", "title_zh_tw": "戰血英雄", "title_ja": "戦血の英雄"},
}

OFFICIAL_TOURNAMENT_OPPONENT_OVERRIDES: dict[str, dict[str, str]] = {
    "regina": {"opponent_name_zh": "蕾吉", "opponent_name_zh_tw": "蕾吉", "opponent_name_ja": "レジー"},
    "red-xiii-overfang": {
        "opponent_name_zh": "赤红XIII · 狂飙兽王",
        "opponent_name_zh_tw": "赤紅XIII · 狂飆獸王",
        "opponent_name_ja": "レッドⅩⅢ・ワイルドファング",
    },
}

OFFICIAL_CARD_NAME_ZH_TW_OVERRIDES: dict[int, str] = {
    1040: "冠帽搜索者的夥伴",
    1961: "鑽石星塵 2",
    1962: "鑽石星塵 4",
    1963: "鑽石星塵 6",
    1134: "強尼啦啦隊 I",
    2134: "強尼啦啦隊 II",
    3134: "強尼啦啦隊 III",
}


def apply_official_localization_overrides(output_root: Path) -> None:
    """Apply verified official FF7 Rebirth localization calibrations to assets/data/*.v1.json."""
    data_dir = output_root / "assets" / "data"

    # 1. puzzles.v1.json
    puzzles_path = data_dir / "puzzles.v1.json"
    if puzzles_path.is_file():
        pdoc = json.loads(puzzles_path.read_text(encoding="utf-8"))
        pdoc["category_labels"] = OFFICIAL_PUZZLE_CATEGORY_LABELS
        for p in pdoc["puzzles"]:
            pid = p["id"]
            if pid in PUZZLE_TITLES_ZH:
                p["title_zh"] = PUZZLE_TITLES_ZH[pid]
            if pid in PUZZLE_TITLES_ZH_TW:
                p["title_zh_tw"] = PUZZLE_TITLES_ZH_TW[pid]
            if pid in PUZZLE_TITLES_JA:
                p["title_ja"] = PUZZLE_TITLES_JA[pid]
            h_zh = p.get("hint_zh", "")
            for old, new in OFFICIAL_PUZZLE_HINT_TERM_FIXES_ZH:
                h_zh = h_zh.replace(old, new)
            p["hint_zh"] = h_zh
            h_tw = p.get("hint_zh_tw", "")
            for old, new in OFFICIAL_PUZZLE_HINT_TERM_FIXES_ZH_TW:
                h_tw = h_tw.replace(old, new)
            p["hint_zh_tw"] = h_tw
        write_json(puzzles_path, pdoc)

    # 2. gold_saucer.v1.json
    gs_path = data_dir / "gold_saucer.v1.json"
    if gs_path.is_file():
        gs = json.loads(gs_path.read_text(encoding="utf-8"))
        for c in gs["challenges"]:
            ov = OFFICIAL_GOLD_SAUCER_OVERRIDES.get(c["id"])
            if ov:
                c.update(ov)
        for s in gs["survival"]:
            ov = OFFICIAL_SURVIVAL_OVERRIDES.get(s["id"])
            if ov:
                s.update(ov)
            for r in s["rounds"]:
                strat = r.get("opponent_strategy")
                cov = OFFICIAL_CHALLENGER_NAME_OVERRIDES.get(strat)
                if cov:
                    rnum = int(r["round"])
                    r["opponent_name_zh"] = f"第 {rnum} 轮 · {cov['name_zh']}"
                    r["opponent_name_zh_tw"] = f"第 {rnum} 輪 · {cov['name_zh_tw']}"
                    r["opponent_name_ja"] = f"第 {rnum} 戦 · {cov['name_ja']}"
        write_json(gs_path, gs)

    # 3. tournament.v1.json
    tourn_path = data_dir / "tournament.v1.json"
    if tourn_path.is_file():
        tourn = json.loads(tourn_path.read_text(encoding="utf-8"))
        for r in tourn["rounds"]:
            ov = OFFICIAL_TOURNAMENT_OPPONENT_OVERRIDES.get(r["opponent_id"])
            if ov:
                r.update(ov)
        write_json(tourn_path, tourn)

    # 4. challengers.v1.json
    ch_path = data_dir / "challengers.v1.json"
    if ch_path.is_file():
        cdoc = json.loads(ch_path.read_text(encoding="utf-8"))
        for reg in cdoc["regions"]:
            ov = OFFICIAL_REGION_OVERRIDES.get(reg["id"])
            if ov:
                reg.update(ov)
        for c in cdoc["challengers"]:
            ov = OFFICIAL_CHALLENGER_NAME_OVERRIDES.get(c["npc_id"])
            if ov:
                c.update(ov)
        write_json(ch_path, cdoc)

    # 5. career.v1.json
    career_path = data_dir / "career.v1.json"
    if career_path.is_file():
        cr = json.loads(career_path.read_text(encoding="utf-8"))
        for rk in cr["blood_ranks"]:
            ov = OFFICIAL_BLOOD_RANKS_OVERRIDES.get(int(rk["rank"]))
            if ov:
                rk.update(ov)
        for step in cr["region_progression"]:
            ov = OFFICIAL_REGION_OVERRIDES.get(step["id"])
            if ov:
                step.update(ov)
        write_json(career_path, cr)

    # 6. cards.v1.json (name_zh_tw typo & consistency fixes only)
    cards_path = data_dir / "cards.v1.json"
    if cards_path.is_file():
        cards_doc = json.loads(cards_path.read_text(encoding="utf-8"))
        for entry in cards_doc["cards"] + cards_doc["tokens"]:
            cid = int(entry["id"])
            if cid in OFFICIAL_CARD_NAME_ZH_TW_OVERRIDES:
                entry["name_zh_tw"] = OFFICIAL_CARD_NAME_ZH_TW_OVERRIDES[cid]
        write_json(cards_path, cards_doc)


def main() -> int:
    parser = argparse.ArgumentParser(description="Export and validate QBT card, puzzle, challenger, Gold Saucer, Tournament, Career & Banter data.")
    parser.add_argument(
        "--classic-root",
        type=Path,
        default=DEFAULT_CLASSIC_ROOT,
        help="Read-only path to FF7QueensBloodClassic repository.",
    )
    parser.add_argument(
        "--output-root",
        type=Path,
        default=DEFAULT_OUTPUT_ROOT,
        help="Target path to FF7QueensBloodTUI repository.",
    )
    parser.add_argument(
        "--scope",
        choices=("all", "wave1", "wave3", "wave7"),
        default="all",
        help="Which asset group to export (default: all).",
    )
    parser.add_argument(
        "--verify-only",
        action="store_true",
        help="Only validate existing generated JSON artifacts offline (no Node.js / classic repo access).",
    )
    parser.add_argument(
        "--apply-official-i18n",
        action="store_true",
        help="Apply official FF7 Rebirth localization overrides to assets/data/*.v1.json offline and verify.",
    )
    args = parser.parse_args()

    if args.apply_official_i18n:
        apply_official_localization_overrides(args.output_root)
        verify_outputs(args.output_root)
        return 0

    if args.verify_only:
        if args.scope == "wave3":
            verify_wave3_outputs(args.output_root)
        elif args.scope == "wave7":
            verify_wave7_outputs(args.output_root)
        else:
            verify_outputs(args.output_root)
        return 0

    if args.scope in ("all", "wave1"):
        cli = QbCliClient(args.classic_root, output_root=args.output_root)
        try:
            cards_v1 = export_cards_and_i18n(args.classic_root, args.output_root, cli)
            source_version = cards_v1["source_version"]
            presets = cards_v1["presets"]
            export_legacy_fixtures(args.classic_root, args.output_root, cli, source_version)
            export_rule_probes(args.classic_root, args.output_root, cli, presets, source_version)
            export_deterministic_matches(args.output_root, cli, presets, source_version)
        finally:
            cli.close()

    if args.scope in ("all", "wave3"):
        export_puzzles_and_challengers(args.classic_root, args.output_root)

    if args.scope in ("all", "wave7"):
        export_wave7_data(args.classic_root, args.output_root)

    apply_official_localization_overrides(args.output_root)
    assert_no_root_pollution(args.output_root)

    if args.scope == "wave3":
        verify_wave3_outputs(args.output_root)
    elif args.scope == "wave7":
        verify_wave7_outputs(args.output_root)
    else:
        verify_outputs(args.output_root)
    return 0


if __name__ == "__main__":
    sys.exit(main())
