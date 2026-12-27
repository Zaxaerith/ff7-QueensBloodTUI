# Changelog

All notable changes to **Queen's Blood TUI (QBT)** are documented in this file.

## [3.0.0] — 2026-12-27

### Added — Mako Expedition Offline Roguelike Spire & 20 FF7 Materia Relics (Wave 23–24)
- **Isolated Offline Roguelike Spire Engine (`qbt-core::expedition`, Contract 7):**
  - Added a completely self-contained 3-Act branching Roguelike spire mode (`Act I: Grasslands → Junon`, `Act II: Corel → Cosmo Canyon`, `Act III: Nibelheim → Shadowblood Sanctuary`) culminating in the Shadowblood Queen climax — strictly isolated outside `engine.rs` with zero impact on standard 166-card rules or golden differential tests (`4/4` zero-drift).
  - Supports deterministic shareable run seeds (`MAKO-XXXXXXXX` via `Mulberry32`), 3 distinct starter archetypes (`Balanced Vanguard`, `Sacrifice Chain`, `Summon Aura`), guaranteed dead-end-free 5-floor directed DAG maps per Act (`Skirmish`, `Elite`, `Camp`, `Shop`, `Event`, `Boss`), 15-card live deck upgrading, 8 localized 4-language Gaia encounters, and lossless `serde` mid-run checkpoint persistence.
  - Implemented **20 fully functional FF7 Materia Relics** (`FirstStrike`, `VanguardPawn`, `Haste`, `Fire`, `Ice`, `Lightning`, `Barrier`, `Synergy`, `SummonMaster`, `Phoenix`, `GilUp`, `LuckPlus`, `HpUp`, `Darkside`, `Poison`, `Chocobo`, `ATBBoost`, `Revival`, `BahamutShard`, `ShadowbloodSeal`) with deterministic opening, post-move, scoring, economy, and Phoenix revive hooks.
- **Full Royal Crimson & Gold Mako Expedition TUI (`screens/expedition.rs`), Auto-Resume & Honor Medals:**
  - Built all 7 Expedition views across 7 themes, 4 languages (`zh-CN`/`zh-TW`/`en`/`ja`), `80×24`–`160×50` terminals, and dynamic Keyboard/Mouse/Xbox/PS/Switch prompts: Starter & Seed Lobby, graphical 5-floor branching Spire Map, live 3×5 Tabletop battles with Materia Relic trigger banners & bonus score breakdown (reusing `MatchPresenter`, `widgets/fx.rs`, `[D]` Deck Tracker & PASS safety confirm), Post-Battle 3-choice Card Swap & Relic Picker, Mako Camp, Shinra Black Market Shop, Gaia Events, and Run Victory/Defeat summary with one-click seed copy.
  - Added backward-compatible `active_expedition` auto-checkpoint resume and `expedition_stats` in `save.v1.json`, Play Hub & Title Screen resume indicators, and a dedicated **Mako Expedition Honor & 20-Relic Discovery section** with 3 exclusive medals in `screens/honor.rs`.
  - Expanded workspace verification to **215 passing tests** (`qbt-core: 90`, `qbt-ai: 35`, `qbt-tui: 90`) with all 7 compliance, sprite QA, Clippy, and release gates green.

## [2.2.0] — 2026-12-26

### Added & Upgraded — Gaia Multi-Projection World Map, Tabletop Game Juice & Strategy Insights (Wave 20–22)
- **High-Resolution 4-Projection Interactive Gaia World Map (`qbt-core::world_map` + `widgets/world_map.rs`):**
  - Embedded a compact `480×240` RLE biome + GaiaGIS elevation-relief catalog (`assets/data/gaia_map.v1.json`, zero binary images) with 10 pinned *FF7 Rebirth* World Tour regions and land/sea/boss routes.
  - Built a native `2×2` Unicode Block Quadrant (`U+2580..U+259F`) renderer with 7 theme-specific biome palettes, automatic physical terminal `cell_aspect` calibration (`1:1` true-sphere globe), and **4 live GIS projections** (`[J]`): Classic Mercator, Equirectangular, Robinson Royal Atlas, and an interactive **3D Orthographic Gaia Globe**.
  - Added full **mouse left-drag rotation/panning**, **scroll-wheel & `[+]`/`[-]` zoom (`1.0×`–`4.0×`)**, `[0]` camera reset, 2D spatial keyboard/gamepad navigation, Map ↔ List view toggle (`[M]`), and direct landmark launches (Kalm Tutorial, Shinra-8 Tournament, Costa del Sol Carnival, Corel Gold Saucer).
- **Sister-Project UX & Play Hub Ergonomics Backport (Wave 21A):**
  - Redesigned Play Hub (`screens/menu.rs`) with right-aligned status badges, a rich 3-section briefing + focus-responsive `32×32` showcase sprite, compact deck strip, a unified bottom `ButtonBar`, and live mouse hover highlights across tabs, mode pills, rows, and buttons.
  - Added configurable **PASS safety confirmation modal** (`[K]` Settings: Confirm / Instant) displaying current lane totals and remaining hand cards before committing a pass.
  - Hardened `renderer/halfblock.rs` strict boundary clipping to guarantee zero sprite border bleed across narrow slots, and completed another official *FF7 Rebirth* Chinese localization sweep (`科雷陆`, `尼福尔海姆`, `黑红女王`, `第八神罗丸`, `战血`, and calibrated challenger names).
- **Tabletop Game-Juice FX, Royal Booster Pack Rip & Reactive Opponent Banter (`widgets/fx.rs`, Wave 21B):**
  - Added zero-dependency frame-buffer tabletop effects strictly gated by `AnimSpeed`: floating `+N↑` / `-N↓` power deltas, card destruction dissolve particles, restrained 1-cell Legendary/Boss screen-shake & rim pulse, `CHAIN ×N!` combo badges, and smooth rolling end-of-match lane/total score counters.
  - Added a **Royal Booster Pack Opening Ceremony** modal (rip animation + 3-card flip stage with `.px v2` pixel reveals and `★ NEW!` badges) when unlocking Career reward cards and regional packs.
  - Added non-blocking **In-Match Reactive Opponent Banter** bubbles triggered by big chains, ace destructions, legendary summons, and clutch finishes.
- **Fair Deck Tracker, Codex Synergy Lens & One-Click Match Share Card (`qbt-core::deck_insights`, Wave 22):**
  - Added an in-match **`[D]` Fair Own-Deck Tracker** drawer showing unordered remaining deck counts and next-draw probabilities by card and rank (strictly never reveals draw order or opponent hidden cards; Hotseat-safe and Pause-Menu accessible for gamepad play).
  - Added **`[Y]` 5-Archetype Synergy Lens** (`Destroy`, `Enhance`, `Enfeeble`, `Replace`, `Swarm`) derived purely from card AST abilities plus live deck-health curve diagnostics inside Deck Workshop (`screens/codex.rs`).
  - Added a focusable **`Copy Match Card` (`[C]`)** action on the match settlement overlay exporting a 4-language, Contract-4-safe Unicode battle summary card (with 3×5 final board, lane scores, max chain, and MVP card) directly via OSC 52 clipboard.

## [2.0.1] — 2026-12-16

### Added & Improved — Dynamic Input Prompts, Terminal Focus Isolation & Kalm Polish (Wave 19)
- **Live Device & Keybind Prompt Engine (`crates/qbt-tui/src/input/prompts.rs`):**
  - Added `ActiveInputDevice` (`KeyboardMouse` / `Gamepad`) and `PromptGlyphs` so all 16+ screens and `ButtonBar` prompts dynamically reflect the active input modality, controller family (`Xbox` / `PlayStation` / `Switch`), `swap_confirm_cancel`, and live custom `[K]` bindings.
  - Cleaned up status-bar and footer prompt formatting to eliminate orphan brackets across terminal sizes.
- **Terminal Focus Isolation & Gamepad Directional Polish (`crates/qbt-tui/src/input/gamepad.rs`, `winmm.rs`, `main.rs`):**
  - Enabled terminal focus tracking (DECSET 1004) with `on_focus_lost()` / `drain_while_unfocused()`, preventing phantom input replay or held-repeat spikes across window/fullscreen transitions (including Windows Terminal `F11`).
  - Added multi-direction D-pad bitmask tracking (`dpad_mask`) and analog stick hysteresis (`0.45` engage / `0.30` release deadzones) for crisper board/menu navigation.
- **Kalm Tutorial & Screen Consistency (`crates/qbt-tui/src/screens/tutorial.rs` & mode screens):**
  - Refined Kalm 5-lesson tutorial layout and consistent footer prompts across `80×24`–`160×50` terminals, covered by new Wave 19 regression tests (`176` total workspace tests passing).

## [2.0.0] — 2026-12-15

### Added & Redesigned — Game-Grade UI Overhaul & Input Architecture (Wave 15–18)
- **Royal Crimson & Antique Gold Title Screen & `QueensBlood` Default Theme (7 Themes Total):**
  - Added a dedicated launch Title Screen (`screens/title.rs`) featuring a unified antique-gold double-bordered royal crimson-velvet stage, pixel gold crown + 4-row solid halfblock `QUEEN'S BLOOD` logo (3-row compact block logo on `80×24`), subtle 30fps crimson ember shimmer (auto-frozen under `AnimSpeed::Instant`), full-row crimson-gold inverted menu highlight (`Play`, `Decks & Codex`, `Honor & Stats`, `Settings`, `Exit`), and a live dynamic framed Queen's Blood showcase card reacting to menu focus.
  - Added **`ThemeId::QueensBlood`** (`--theme queens-blood`) as the new default signature theme alongside `Wireframe`, `FF7Classic`, `Mako`, `GoldSaucer`, `AmberCrt`, and `Mono` (7 terminal themes total).
- **Clean 3-Category Play Hub, Merged Decks/Gallery & Unified System Settings:**
  - Replaced the flat 14-row launch menu with a clean 3-tab Play Hub (`screens/menu.rs`): **Career & Story** (Kalm Tutorial, World Tour, Shinra-8 Tournament, Gold Saucer, Card Carnival), **Free & Arcade** (Free Battle / Hotseat 2P / External QBI Bot, Daily Challenge, Mako Draft), and **Workshop & Replay** (Puzzle Workshop, Replay & AI Coach).
  - Merged **Deck Workshop & 166-Card Codex** with the **166-Card Pixel Gallery** into dual tabs under `Decks & Codex` (preserving `[G]` shortcut), and unified language, 7 themes, keyboard/mouse/multi-protocol gamepad remapping, animation speed, backdrop/render mode, and safe career reset inside **System Settings** (`screens/controls_modal.rs`).
- **Authentic *FF7 Rebirth* "Left Selection List + Right 3-Section Dossier & Reward Strip" Across 6 Core Modes (`widgets/rb_dossier.rs`):**
  - Overhauled **World Tour** (9 regions + Boss), **Gold Saucer** (6 Special Challenges + 3 Survival Gauntlets), **Card Carnival** (22-puzzle selector), **Shinra-8 Tournament** (5+1 bracket + live opponent dossier), **Daily Challenge**, and **Kalm Tutorial** with a shared Rebirth-style layout: full-row themed selection bar on the left, and a 3-section dossier on the right (framed pixel portrait + 4-language Banter, rules & tactical briefing, and a **first-win reward card pixel preview** with regional booster packs / Blood points / medal targets / claimed badge).
- **Full-Game 7-Theme Visual Unification:**
  - Migrated the in-match **3×5 Tabletop**, `board`, `hand`, `inspector`, `pattern5x5`, `carnival` play-view, `codex`, `gallery`, `honor`, `replay`, `workshop`, `draft`, and modal overlays to `ThemePalette` (`panel_bg`, `card_matte`, `border_focus`, `select_bg`/`select_fg`, high-contrast `replace_badge`) while strictly preserving unmodified 24-bit RGB pixels on all 166 `.px v2` card sprites.
  - Removed legacy startup debug telemetry from the status bar and standardized responsive zero-clip footers across `80×24`–`160×50` terminals.

### Fixed — Input Focus & Zero-Mouse Navigation Architecture (Contract 5)
- **Modularized `app/` State & Unified `InputAction` Routing:**
  - Split monolithic `app.rs` into focused submodules (`app/{mod,modals,modes,mouse,tabletop}.rs`) and introduced reusable focusable **`widgets/button_bar.rs` (`ButtonBar`)**.
  - Routed all 24 screens and modals through unified `InputAction` so custom `[K]` keybinds and Xbox / PlayStation / Switch / HID gamepads work seamlessly end-to-end without requiring a mouse or memorizing scattered hotkeys.
- **Eliminated Finished Overlay & Modal Focus Dead-Ends:**
  - Fixed the match-settlement 3-button focus bug (`finished_cursor`) where keyboard/gamepad users could not move past the first button (`Rematch` / `Replay` / `Return`), along with Carnival settlement, Mulligan bar, Pause/Confirm modals, and all mode-screen action docks, backed by full-matrix zero-mouse regression tests across all 7 themes and terminal sizes.

## [1.2.0] — 2026-12-14

### Added
- **Kalm Official 5-Lesson Interactive Tutorial (`qbt-core::tutorial` + `screens/tutorial.rs`):**
  - Faithful *FF7 Rebirth* Chapter 2 Kalm opening onboarding across 5 deterministic micro-lessons (Territory & Pawns, R1→R3 Rank Escalation & Claiming, Enhance/Enfeeble/Destroy, Replacement Cards, Pass & Lane Scoring).
  - Highlighted target hand slot & target tile guidance, gentle non-destructive off-path coaching hints (`TutorialHint`), scripted opponent replies, 4-language (`zh-CN`/`zh-TW`/`en`/`ja`) dialogue, 6-theme & gamepad/mouse/keyboard support, completion persistence in `save.v1.json`, and a graduation shortcut straight into World Tour Kalm.
- **External `QBI` Bot Opponent Hosting in `qbt-tui` (`--engine-p2 <COMMAND>` & `tools/sample_qbi_bot.py`):**
  - Lightweight stdlib `QbiBotClient` supporting any external `QBI` stdin/stdout executable or script as a Free Battle opponent (`qbt --engine-p2 "qbt-engine qbi"` or `qbt --engine-p2 "python tools/sample_qbi_bot.py"`), strictly isolated behind `&BotView` with automatic graceful fallback to the built-in AI on process error or illegal output.
  - Full frame-driven presentation (top-left `(0,0)` cursor scan & `L1→L2→L3` lane scoring) preserved for external bot moves.
  - Added zero-dependency Python 3 reference bot `tools/sample_qbi_bot.py` (with `--self-test`) demonstrating the minimal `QBI` protocol.

### Fixed
- **Cross-Platform Linux / macOS Clippy Cleanliness (`crates/qbt-tui/src/input/gamepad.rs`):**
  - Scoped Windows-only `xinput_active` tracking under `#[cfg(windows)]` to eliminate `unused_assignments` warnings under `-D warnings` on Linux and macOS CI runners.

## [1.1.0] — 2026-12-13

### Added & Upgraded — Wave 12, Wave 13 & Visual / Localization Overhaul
- **Full 166-Card `.px v2` Visual Overhaul (`32×32` Detail + `16×16` Board + 16-Color Per-Card RGB Palettes):**
  - Replaced all 166 built-in card and token sprites with high-detail `.px v2` pixel art (previous 100% original fallback sprites remain preserved on the `v1.0.0` tag).
  - Upgraded `qbt-tui` renderer with adaptive scaling across `80×24`–`160×50+` terminals while preserving Contract 4 strict uniform 3×5 grid geometry.
- **Official *FF7 Rebirth* 4-Language Localization Calibration (`zh-CN` / `zh-TW` / `en` / `ja`):**
  - Audited and aligned 22 Card Carnival puzzle names, 6 Gold Saucer challenges, 3 Survival gauntlets, 9 regions, 33 challengers, Shinra-8 tournament roster, and 12 Blood Hunter ranks with official localization.
- **W13-A1 · Puzzle Workshop Core (`qbt-core::workshop`):**
  - Editable 3×5 `WorkshopDraft` and `WorkshopTile` model supporting cell ownership, pawn ranks `1..=3`, placed cards, card power/status overrides (`permanent_delta`, `enhanced_once`, `enfeebled_once`, `thresholds`), terrain `tile_bonus` (`-99..=99`), both P1 & P2 fixed hands, and `no_turn_draw` / rules-version settings.
  - Explicit readiness separation (`DraftIncomplete`, `PlayablePositionOnly`, `PlayablePuzzle`, `ShareablePuzzle`) and `ValidatedWorkshopPuzzle` handle.
  - Backward-compatible `budget_exhausted` field on `PuzzleSolvabilityResult` and `WorkshopSolveReport` (`Solved` / `Unsolvable` / `BudgetExhausted`) directly reusing `verify_puzzle_solvable`.
  - Lossless `QBP1-` conversion helper (`puzzle_definition_to_custom_spec_with_catalog`) and official 22-stage cloning (`WorkshopDraft::from_official_puzzle`) preserving full compatibility with existing `QBP1-` codes and all 22 official stages.
- **W13-E1 · Daily Challenge, Mako Draft & Multi-PV TUI (`qbt-tui`):**
  - Offline Unified-Seed Daily Challenge screen (`[Y]`) with date navigation, modifier rules, Bronze/Silver/Gold score targets, shared daily deck vs practice deck toggle, match settlement, and local `save.v1.json` completion history.
  - Mako Draft Arena screen (`[U]`) with 15-round 3-choice candidate panels (sprites, rank, power, 5×5 influence range, abilities), live drafted deck & curve dock, 5-win / 2-loss gauntlet hub, automatic checkpoint save/resume, and two-step abandon confirmation (`[X]`).
  - Lightweight optional Top-5 Multi-PV AI analysis widget (`[X]` in practice Tabletop, `[T]` in Replay) with Heuristic / IS-MCTS toggle (`[F]` / `[S]`) strictly isolated behind `&BotView`.
- **W13-X1 · Standalone `qbt-engine` CLI & QBI Protocol (`crates/qbt-tui/src/bin/qbt-engine.rs`):**
  - Subcommands: `solve`, `analyze`, `legal-moves`, and interactive `qbi` stdin/stdout protocol (`qbi`, `isready`, `setoption`, `position`, `legalmoves`, `go`, `go solve`, `quit`).
  - Human-readable and `--json` output, explicit exit codes and status distinctions for solved / unsolvable / budget exhausted / invalid input, and strict protocol separation between complete-info puzzle solving and fair `BotView` AI analysis.
- **W13-E2 · Interactive Puzzle Workshop TUI (`crates/qbt-tui/src/screens/workshop.rs`):**
  - Lobby entry (`[N]`) with uniform 3×5 editable board, reusable 166-card picker modal with sprite & 5×5 preview, P1/P2 fixed hand editing, 40-step Undo, 8 local draft slots (`save.v1.json`), live validation + DFS solver panel, non-destructive one-key Test Play (`[T]`), `QBP1-` import/export (`[I]/[E]`), and read-only cloning of official 22-stage puzzles (`[O]`).
- **W13-R1 · Integration & Documentation:**
  - Registered `[[bin]] name = "qbt-engine"` in `crates/qbt-tui/Cargo.toml`, aligned 4-language (`zh-CN`/`zh-TW`/`en`/`ja`) menu/status strings, preserved Wave 1–12 save compatibility and Art Rebuild v2 public boundary, and updated `README.md`, `CHANGELOG.md`, and `docs/TASKS.md`.

### Added — Wave 12 (previously synced on `main`)
- Six retro terminal themes (`Wireframe`, `FF7Classic`, `Mako`, `GoldSaucer`, `AmberCrt`, `Mono`).
- Local hotseat 2-player mode with anti-peek handoff curtain.
- `.px v2` external sprite loader & renderer support (32×32 detail, 16×16 board, per-card palettes; built-in public fallback sprites unchanged).
- `qbt-ai` Top-5 Multi-PV (`analyze_top_moves`) and lightweight public-belief IS-MCTS (`SearchMode::IsMcts`).
- `qbt-core` deterministic Daily Challenge (`daily.rs`) and Mako Draft Arena (`draft.rs`) engines.

## [1.0.0] — Initial Public Release

- Complete 166-card Queen's Blood rules engine, World Tour (33 challengers + Shadowblood Queen), Shinra-8 Tournament (5+1), Gold Saucer (6 challenges + 3 Survival gauntlets), 22 Card Carnival puzzles, 166-card Codex & 8-slot Deck Workshop, Replay Timeline + AI Coach, 4-language localization, gamepad/mouse/keyboard controls, and 100% original public fallback pixel art.
