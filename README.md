# Queen's Blood TUI (QBT)

<p align="center"><img src="docs/media/banner.svg" alt="Queen's Blood — Terminal Edition" width="100%"></p>

<p align="center"><strong>Final Fantasy VII Rebirth's card game, reimagined for your terminal.</strong></p>

<p align="center">
  <a href="https://github.com/Zaxaerith/ff7-QueensBloodTUI/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Zaxaerith/ff7-QueensBloodTUI?style=flat-square"></a>
  <a href="https://github.com/Zaxaerith/ff7-QueensBloodTUI/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/Zaxaerith/ff7-QueensBloodTUI/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="LICENSE"><img alt="Code license: GPL-3.0-only" src="https://img.shields.io/badge/code%20license-GPL--3.0--only-506779?style=flat-square"></a>
  <img alt="Rust" src="https://img.shields.io/badge/language-Rust-b7410e?style=flat-square&amp;logo=rust">
</p>
<p align="center">
  <img alt="Windows x86-64" src="https://img.shields.io/badge/Windows-x86__64-0078D4?style=flat-square">
  <img alt="Linux x86-64" src="https://img.shields.io/badge/Linux-x86__64-596675?style=flat-square&amp;logo=linux">
  <img alt="macOS ARM64" src="https://img.shields.io/badge/macOS-ARM64-555555?style=flat-square&amp;logo=apple">
</p>
<p align="center"><a href="https://github.com/Zaxaerith/ff7-QueensBloodTUI/releases/latest"><strong>Download</strong></a> · <a href="https://github.com/Zaxaerith/ff7-QueensBloodTUI/releases">Release notes</a> · <a href="https://github.com/Zaxaerith/ff7-QueensBloodTUI/issues">Report an issue</a></p>
<p align="center">166 cards · 4-Projection Gaia Map · Mako Expedition Roguelike · Deck building · AI analysis · Controller support</p>

---

QBT is a native Rust terminal game based on Queen's Blood from *Final Fantasy VII Rebirth*. It runs in Windows Terminal, Linux terminals, and macOS terminals, shipping as standalone single-file portable binaries (`qbt` and `qbt-engine`) with zero external runtime dependencies.

The game includes a 166-card rules engine, an interactive 4-projection Gaia World Map (including a draggable 3D Globe), the **Mako Expedition** 3-Act offline Roguelike spire with 20 FF7 Materia Relics, Career and Free Play modes, Kalm 5-Lesson Official Tutorial, World Tour (33 challengers + Shadowblood Queen), Shinra-8 Tournament (5+1), Gold Saucer challenges & Survival gauntlets (6+3), 22 official Card Carnival puzzles, an interactive Puzzle Workshop, offline Daily Challenges, Mako Draft Arena, fair own-deck tracking & synergy diagnostics, Top-5 Multi-PV & IS-MCTS analysis, a standalone `qbt-engine` CLI / QBI tool, deck building, replay analysis, four officially calibrated interface languages (`zh-CN` / `zh-TW` / `en` / `ja`), seven terminal themes (defaulting to Royal Crimson & Gold `queens-blood`), multi-protocol gamepad/mouse/keyboard controls with live device prompts, and 166 built-in `.px v2` (`32×32` detail / `16×16` board) TrueColor pixel sprites.

## What's New in v3.0.0

- **Mako Expedition — Offline 3-Act Roguelike Spire (`qbt-core::expedition` + `screens/expedition.rs`):** Choose from 3 starter archetypes and embark across 3 branching 5-floor Acts (Grasslands → Corel/Cosmo → Nibelheim/Shadowblood Sanctuary) with shareable deterministic `MAKO-XXXXXXXX` seeds, Skirmish/Elite/Boss battles, Mako Camps, Shinra Black Market Shops, and 8 4-language Gaia random encounters — strictly isolated so standard 166-card rules remain 100% untouched.
- **20 Functional FF7 Materia Relics:** Collect and stack 20 iconic Materia Relics (`First Strike`, `Fire`, `Ice`, `Lightning`, `Haste`, `Summon Master`, `Phoenix`, `Bahamut Shard`, `Shadowblood Seal`, and more) featuring live in-battle trigger banners, end-of-match relic bonus breakdowns, and Phoenix death-defying revival.
- **Auto-Checkpoint Resume & Expedition Honor Wall:** Every step auto-saves to `save.v1.json` (100% backward compatible with v2.x saves) for seamless resume from the Title Screen or Play Hub, paired with a 20-relic discovery tracker and 3 exclusive Expedition medals in the Honor Hall.

## Highlights from v2.2.0

- **High-Res 4-Projection Gaia World Map & Interactive 3D Globe:** Explore all 9 *FF7 Rebirth* regions + Shadowblood Queen sanctuary on a `480×240` relief-shaded map rendered via crisp `2×2` Unicode Quadrants across 7 themes, featuring 4 live GIS projections (`[J]`: Mercator, Equirectangular, Robinson Atlas, and a calibrated 1:1 **3D Orthographic Gaia Globe**), mouse left-drag rotation/panning, scroll-wheel zoom (`1.0×`–`4.0×`), and direct landmark jumps to Kalm Tutorial, Shinra-8 Tournament, Costa del Sol Carnival, and Gold Saucer.
- **Sister-Project Play Hub Polish & PASS Safety Confirm:** Redesigned Play Hub with a 3-section mode briefing, focus-responsive showcase sprites, live mouse hover feedback, unified bottom `ButtonBar`, strict sprite boundary clipping, official *FF7 Rebirth* Chinese terminology calibration (`科雷陆`, `尼福尔海姆`, `黑红女王`, `第八神罗丸`), and configurable PASS confirmation (`[K]` Settings).
- **Tabletop Game-Juice FX, Royal Booster Pack Opening & Reactive Banter:** Added floating `+N↑`/`-N↓` power deltas, destroy dissolve particles, Legendary/Boss micro screen-shake, `CHAIN ×N!` combo badges, rolling lane/total scores, a 3-card flip **Royal Booster Pack** unlock ceremony, and non-blocking in-match opponent reaction bubbles (all respecting `AnimSpeed`).
- **Fair Deck Tracker, Synergy Lens & Match Share Card:** Press `[D]` mid-match for unordered own-deck remaining counts & next-draw odds (never peeking at deck order or enemy cards), press `[Y]` in Deck Workshop for 5-archetype AST synergy filtering & curve health diagnostics, and press `[C]` on match settlement to copy a formatted Unicode battle report card via OSC 52.

## Highlights from v2.0.1

- **Dynamic Input-Device & Keybind Prompts:** Status bars and `ButtonBar` controls live-adapt across Keyboard/Mouse, Xbox, PlayStation, and Switch glyph styles plus custom `[K]` rebinds (`input/prompts.rs`), with cleaner footer formatting across all screens and Kalm Tutorial polish.
- **Terminal Focus Isolation & Gamepad Precision:** Added DECSET 1004 focus-loss repeat clearing & unfocused drain (`on_focus_lost()` / `drain_while_unfocused()`), multi-direction D-pad roll tracking, and analog stick hysteresis (`0.45` / `0.30` deadzones) for rock-solid navigation including Windows Terminal `F11` fullscreen toggles.

## What's New in v2.0.0

- **Royal Crimson & Antique Gold Title Screen & 7 Terminal Themes:** Launch into a dedicated *FF7 Rebirth*-inspired Queen's Blood title stage (pixel crown, 4-row gradient halfblock logo, subtle crimson ember shimmer, 5-item full-row highlighted menu, and a dynamic framed showcase card reacting to focus) with the new default `queens-blood` theme alongside `wireframe`, `ff7`, `mako`, `gold-saucer`, `amber`, and `mono`.
- **Clean 3-Category Play Hub & Unified System Settings:** Organized modes into 3 tabs (`Career & Story`, `Free & Arcade`, `Workshop & Replay`), merged **Decks & Codex** with the **166-Card Pixel Gallery**, and consolidated language, 7 themes, controls/gamepad remapping, animation speed, render backdrop, and career reset into **System Settings**.
- **Authentic *FF7 Rebirth* "Left List + Right 3-Section Dossier & Reward Strip":** Overhauled World Tour, Gold Saucer, Card Carnival selector, Shinra-8 Tournament, Daily Challenge, and Kalm Tutorial with full-row selection highlights, framed pixel portraits, 4-language opponent Banter, tactical rule briefings, and **first-win reward card pixel previews**.
- **Full-Game 7-Theme Tabletop & Secondary Screen Unification:** Unified the 3×5 Tabletop, board/hand/inspector/5×5 widgets, Codex, Gallery, Honor Hall, Replay, Draft, and Puzzle Workshop under `ThemePalette` with high-contrast badges and clean responsive footers across `80×24`–`160×50` terminals (without ever altering the true-color RGB pixels of the 166 card sprites).
- **Zero-Mouse `ButtonBar` & Unified `InputAction` Focus Architecture:** Fixed the match-settlement 3-button focus lock and routed all 24 screens/modals through unified `InputAction` + focusable `ButtonBar` widgets so keyboard, custom `[K]` bindings, mouse, and Xbox/PS/Switch/HID gamepads navigate every flow cleanly.

## Highlights from v1.2.0

- **Kalm Official 5-Lesson Interactive Tutorial:** *FF7 Rebirth* Chapter 2 Kalm opening onboarding across 5 guided micro-lessons (Territory & Pawns → R1–R3 Rank Escalation → Enhance/Enfeeble/Destroy → Replacement Cards → Pass & Lane Scoring) with highlighted hand/tile cues, gentle off-path coaching hints, 4-language dialogue, completion persistence, and graduation shortcut into World Tour Kalm.
- **External `QBI` Bot Hosting (`--engine-p2`):** Plug any external `QBI` stdin/stdout executable or script into Free Battle as an opponent (`qbt --engine-p2 "qbt-engine qbi"` or `qbt --engine-p2 "python tools/sample_qbi_bot.py"`), strictly isolated behind `&BotView` with automatic fallback to the built-in AI and full frame-driven presentation. Includes zero-dependency Python 3 reference bot `tools/sample_qbi_bot.py`.
- **Cross-Platform CI Cleanliness:** Resolved Linux/macOS Clippy `unused_assignments` warning in `gamepad.rs` for green 3-platform CI.

## Highlights from v1.1.0

### Playable TUI & Visual Upgrades

- **Full 166-Card `.px v2` Visual Overhaul:** Built-in `32×32` detail sprites, `16×16` board sprites, and up to 16-color per-card RGB palettes rendered via adaptive TrueColor Halfblock (still supports external `--assets-dir` & `Ctrl+R` hot-reload).
- **Official *FF7 Rebirth* 4-Language Localization Calibration:** Aligned Card Carnival puzzles, Gold Saucer challenges & survival gauntlets, World Tour regions/challengers, Shinra-8 roster, and Blood Hunter ranks across `zh-CN` / `zh-TW` / `en` / `ja`.
- **Seven selectable terminal themes:** Queen's Blood Crimson & Gold (default), Wireframe, FF7 Classic, Mako, Gold Saucer, Amber CRT, and Monochrome (`--theme <name>` or System Settings `[K]`).
- **Local hotseat two-player mode:** Opening mulligans and an anti-peek privacy curtain during terminal handoffs (`[V]` in Free Battle).
- **Offline Unified-Seed Daily Challenge (`[Y]`):** Deterministic calendar-date seed (`YYYYMMDD`), curated terrain/rule modifiers, Bronze/Silver/Gold score targets, unified shared 15-card deck (with optional practice-deck toggle), and local completion/best-score persistence (`save.v1.json`) with zero network or accounts.
- **Mako Draft Arena (`[U]`):** 15-round 3-choice curve-aware drafting with pixel art, rank/power, 5×5 influence pattern, and ability text; automatic legal 15-card deck build into a 5-win / 2-loss escalating gauntlet; automatic per-pick and per-turn checkpoint resume; two-step abandon confirmation (`[X]`).
- **Optional Fair Top-5 Multi-PV AI Analysis (`[X]` in Practice Tabletop, `[T]` in Replay):** Strictly observes `&BotView` (never reads hidden enemy hand or deck order; automatically disabled in Hotseat 2P), showing Top-5 moves, centipawn-style advantage, score deltas, tactical tags, and live switching between Heuristic and lightweight IS-MCTS (`[F]` in Tabletop / `[S]` in Replay).
- **Interactive Puzzle Workshop (`[N]`):** Edit 3×5 board ownership, pawn ranks `1..=3`, placed cards, card `permanent_delta`, terrain `tile_bonus`, `no_turn_draw`, and both P1/P2 fixed hands; 40-step Undo (`[Z]`); 8 local draft slots (`[W]/[S]`); live draft-vs-puzzle validation; built-in DFS solvability solver (`[V]`); non-destructive one-key Test Play (`[T]`); lossless `QBP1-` import/export (`[I]/[E]`); and cloning any of the 22 official Card Carnival stages as an independent draft (`[O]`).

### Standalone `qbt-engine` CLI & minimal QBI protocol

Build both `qbt` and `qbt-engine` with:

```powershell
cargo build --release -p qbt-tui --offline
```

CLI examples (supports both human-readable output and `--json`):

```bash
# Complete-info DFS puzzle solving (distinguishes solved [0], unsolvable [3], budget_exhausted [4], invalid [2])
qbt-engine solve cc-three-card-stud --json
qbt-engine solve "QBP1-..." --max-states 8000

# Strictly observable legal move enumeration
qbt-engine legal-moves --demo --json

# Fair BotView Multi-PV candidate analysis (Heuristic or IS-MCTS, never reads hidden enemy hand)
qbt-engine analyze --demo --top 5 --difficulty normal --mode heuristic --json
qbt-engine analyze position.json --player p1 --mode mcts --max-nodes 160 --json

# Interactive stdin/stdout QBI line protocol (UCI-style)
qbt-engine qbi
```

Minimal QBI line commands:

- `qbi` -> prints engine ID, options (`Difficulty`, `SearchMode`, `Strategy`, `MaxNodes`, `MultiPV`, `SolverMaxStates`), and `qbiok`
- `isready` -> `readyok`
- `setoption name <Option> value <Value>`
- `position demo [player p1|p2] [moves ...]` / `position botview <BotViewJSON>` / `position json <PositionJSON> ...` -> loads a fair observable `BotView` context (`go` only; `go solve` returns `error mode_mismatch`)
- `position qbp1 <QBP1-...>` / `position official <cc-id>` / `position puzzle <JSON>` -> loads a complete-info fixed-hand-solo puzzle (supports both `go solve [maxstates N]` and fair `go`)
- `legalmoves` -> lists legal moves ending with `legalmovesok`
- `go [nodes N] [multipv N] [difficulty D] [mode heuristic|mcts] [strategy S] [seed U]` -> emits `info pv ...` and `bestmove ...`
- `go solve [maxstates N]` -> emits `info mode complete-info-puzzle-solve status solved|unsolvable|budget_exhausted ...` and `solution ...`
- `quit` -> exits cleanly

### Pixel Art Format (`.px v2`)

All 166 built-in card and token sprites use `.px v2` (`32×32` detail, `16×16` board, up to 16 custom RGB colors per card) rendered via adaptive TrueColor Halfblock. The earlier 100% original fallback sprite set remains preserved on the `v1.0.0` tag, and external custom packs can be loaded or hot-reloaded at runtime with `--assets-dir` and `Ctrl+R`.

## Run TUI

```powershell
cargo build --release -p qbt-tui --offline
```

Useful options for `qbt`:

- `qbt --lang <zh-CN|zh-TW|en|ja>` — choose the interface language.
- `qbt --theme <queens-blood|wireframe|ff7|mako|gold-saucer|amber|mono>` — choose a terminal theme (defaults to `queens-blood`).
- `qbt --engine-p2 "<command>"` — host an external `QBI` bot opponent in Free Battle (e.g., `qbt --engine-p2 "python tools/sample_qbi_bot.py"` or `qbt --engine-p2 "qbt-engine qbi"`).
- `qbt --gallery` — open the built-in 166-card sprite gallery.
- `qbt --assets-dir <directory>` — load external `.px` assets and `palette.json`.
- `qbt --data-dir <directory>` — choose where local saves are stored.

## Checks

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --offline -- -D warnings
cargo test --workspace --offline
python tools/sample_qbi_bot.py --self-test
python tools/sprite_qa.py --check
python tools/public_source_check.py
```

`tools/sprite_qa.py` validates `.px` v1/v2 files and provides terminal previews and comparison sheets. `tools/img2px.py` converts concept art into `.px` grids. `tools/sample_qbi_bot.py` provides a minimal zero-dependency Python 3 `QBI` opponent example.

## Controls

Use arrows, WASD, HJKL, mouse (including left-drag & scroll zoom on the Gaia World Map), or a supported gamepad to navigate. `Enter` confirms, `Esc` backs out, `P` passes (with configurable confirmation), `D` toggles the fair Deck Tracker mid-match, `Y` cycles Synergy archetypes in Codex, `C` copies a Unicode Match Share Card on settlement, `V` toggles hotseat in Free Battle, `X` toggles Top-5 Multi-PV in practice mode (`T` in Replay), `G` opens the gallery, `K` opens System Settings, and `Q` exits.

## License

Project code and the existing public fallback assets are distributed under GPL-3.0-only; see [LICENSE](LICENSE). That license does not grant rights to third-party characters, trademarks, reference images, or adapted material. QBT is an unofficial fan project and is not affiliated with or endorsed by Square Enix.
