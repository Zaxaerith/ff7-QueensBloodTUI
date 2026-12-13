# Changelog

All notable changes to **Queen's Blood TUI (QBT)** are documented in this file.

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
