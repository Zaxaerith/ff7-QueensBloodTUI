# Queen's Blood TUI (QBT)

QBT is a native Rust terminal game based on Queen's Blood from *Final Fantasy VII Rebirth*. It runs in Windows Terminal, Linux terminals, and macOS terminals. The latest public release remains **v1.0.0**; `main` also contains unreleased Wave 12 development work. No newer release is implied by the development status below.

The game includes a 166-card rules engine, campaign and free-play modes, tournaments, Gold Saucer challenges, puzzles, deck building, replay analysis, four interface languages, and built-in fallback sprites. The released fallback sprite set remains the default and embedded set.

## Current development status

### Available in the Wave 12 development build

- Six selectable terminal themes: Wireframe, FF7, Mako, Gold Saucer, Amber CRT, and Monochrome. Use `--theme <name>` or change the saved preference in settings.
- Local hotseat two-player mode with opening mulligans and a privacy curtain when players hand over the terminal.
- `.px v2` external asset parsing and rendering: independent per-card palettes, 32×32 detail sprites, 16×16 board sprites, and TrueColor Halfblock rendering. The existing built-in sprites remain the fallback.

### Implemented engines awaiting TUI integration

- Top-5 Multi-PV move analysis and lightweight information-set MCTS in `qbt-ai`.
- Deterministic daily challenges and the Mako Draft session engine in `qbt-core`.

These engines are Rust library capabilities; the current TUI does not yet expose their full workflows.

### Art Rebuild v2 status

The public `.px v2` parsing, rendering, and authoring tools are available in the repository. Art Rebuild v2's 166-card candidate package, reference downloads, and candidate previews remain local and are not part of the public assets. The original public sprites continue to ship as built-in fallback assets. Third-party reference material and adapted artwork are not relicensed by this project.

## Run

Build from source with Rust and Cargo:

```powershell
cargo build --release -p qbt-tui --offline
```

The executable is `target\release\qbt.exe` on Windows. Useful options:

- `qbt.exe --lang <zh-CN|zh-TW|en|ja>` — choose the interface language.
- `qbt.exe --theme <wireframe|ff7|mako|gold-saucer|amber|mono>` — choose a terminal theme.
- `qbt.exe --gallery` — open the built-in sprite gallery.
- `qbt.exe --assets-dir <directory>` — load external `.px` assets and `palette.json`.
- `qbt.exe --data-dir <directory>` — choose where local saves are stored.

## Checks

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --offline -- -D warnings
cargo test --workspace --offline
python tools/sprite_qa.py --check
python tools/public_source_check.py
```

`tools/sprite_qa.py` validates `.px` v1/v2 files and provides terminal previews and comparison sheets. `tools/img2px.py` converts original concept art into `.px` grids. Reference downloading and local candidate work are separate from the public asset tree.

## Controls

Use arrows, WASD, HJKL, mouse, or a supported gamepad to navigate. `Enter` confirms, `Esc` backs out, `P` passes, `V` toggles hotseat in Free Battle, `G` opens the gallery, `K` opens control settings, and `Q` exits. In hotseat mode, follow the on-screen privacy curtain before handing over the terminal.

## License

Project code and the existing public fallback assets are distributed under GPL-3.0-only; see [LICENSE](LICENSE). That license does not grant rights to third-party characters, trademarks, reference images, or adapted material. QBT is an unofficial fan project and is not affiliated with or endorsed by Square Enix.
