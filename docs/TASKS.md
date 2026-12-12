# QBT Development Ledger

> Maintainer: QBT Main. Public project status; local reference downloads and private art review notes are intentionally omitted.
> Updated: 2026-12-12.

## Milestones

| Milestone | Status | Summary |
| --- | --- | --- |
| Wave 1–5 | DONE | Core game, 166-card catalog, TUI, public fallback assets, v1.0.0 release pipeline. |
| Wave 6–11 | DONE | Controls and presentation, Rebirth modes, progression, localization, and v1.0.0 release fixes. |
| Wave 12 | DONE · development, not released | Six themes and local hotseat are available in the TUI. Multi-PV, IS-MCTS, daily challenge, and Mako Draft engines are implemented; their player-facing workflows still need UI integration. |
| Art Rebuild v2 | LOCAL · not published | `.px v2` parser, renderer, and authoring tools are public. Candidate art, downloaded references, and previews remain local. The existing public sprite set remains the built-in fallback. |
| Wave 13 | ACTIVE | Resume feature development. See task register below. |

## Historical release record

- **v1.0.0** remains the latest public release. Preserve its tag and release assets.
- Wave 12 is present on the development branch after v1.0.0; it has not been packaged as a new release.
- Art Rebuild v2 was a local candidate effort. No candidate replacement is part of the public asset set.

## Wave 13 task register

Tasks are ready for assignment. Keep each worker within its listed write scope and coordinate shared interfaces through QBT Main.

| Owner | Task ID | Scope | Goal and completion criteria | Status |
| --- | --- | --- | --- | --- |
| qbt core | W13-A1 | `crates/qbt-core/src/**` | Define and implement the public custom-puzzle authoring/validation flow on the existing puzzle and `QBP1-` code contracts; retain deterministic solvability checks. | QUEUED |
| qbt ui | W13-E1 | `crates/qbt-tui/src/**` | Add the Puzzle Workshop screen for editing a board, terrain, fixed hands, validating solvability, and exporting a share code. Depends on W13-A1. | QUEUED |
| qbt main / tools | W13-X1 | `tools/**`; coordinate any Cargo or CLI boundary change with Main first | Specify and implement the small command-line solve/analyze/legal-moves interface using existing engine APIs; document the input/output contract and keep it suitable for local scripts. | QUEUED |
| qbt ui | W13-E2 | `crates/qbt-tui/src/**` | Connect Top-5 Multi-PV analysis, daily challenge, and Mako Draft engine workflows to discoverable TUI screens; persist user progress through existing storage conventions. | QUEUED |
| Hydrogen Release | W13-R1 | `.github/workflows/**`, release integration only | Run cloud CI for the completed Wave 13 changes, resolve only integration blockers, and report release readiness. No release, tag, or publication without separate authorization. | QUEUED |

## Art Rebuild v2 public boundary

- The runtime and tools support `.px v2`: 32×32 detail and 16×16 board grids, optional per-card RGB palettes, and Halfblock rendering.
- Existing public fallback sprites remain unchanged as the embedded defaults.
- The 166-card local candidate package, source review records, downloaded RB/FFRK references, candidate previews, and adapted third-party art are excluded from public commits and releases until their distribution rights are established.
- GPL-3.0-only applies to project code and appropriately licensed project assets. It does not grant rights to third-party designs or references.

## Parallel work rules

- The default workspace uses its single root `target/` directory. Do not create per-worker target directories.
- Workers stage only files in their assigned write scope and do not commit. Hydrogen Release coordinates integration commits.
- Do not modify Cargo manifests or lockfiles without Main's approval. Do not push, tag, or publish without explicit user authorization.
