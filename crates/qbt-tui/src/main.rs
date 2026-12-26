// SPDX-License-Identifier: GPL-3.0-only
//! Queen's Blood TUI binary entry point with safe terminal lifecycle, CLI flags,
//! and panic restoration.

mod app;
mod input;
mod presenter;
mod qbi_client;
mod renderer;
mod screens;
mod storage;
mod theme;
mod ui;
mod widgets;

use app::{App, ScreenMode};
use crossterm::{
    event::{
        self, DisableFocusChange, DisableMouseCapture, EnableFocusChange, EnableMouseCapture,
        Event, KeyEventKind,
    },
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use input::gamepad::GamepadManager;
use qbt_core::Locale;
use ratatui::{Terminal, backend::CrosstermBackend};
use std::{
    env,
    io::{self, Stdout},
    path::PathBuf,
    time::{Duration, Instant},
};
use theme::ThemeId;

fn print_version() {
    println!(
        "Queen's Blood TUI (qbt) {}\n\
         Copyright (C) 2026 Zaxaerith\n\
         License GPLv3: GNU GPL version 3 only <https://gnu.org/licenses/gpl-3.0.html>.\n\
         This is free software: you are free to change and redistribute it.\n\
         There is NO WARRANTY, to the extent permitted by law.",
        env!("CARGO_PKG_VERSION")
    );
}

fn print_help() {
    println!(
        "Queen's Blood TUI (qbt) - Native Rust terminal Queen's Blood game\n\n\
         USAGE:\n\
         \tqbt [OPTIONS]\n\n\
         OPTIONS:\n\
         \t--lang <CODE>       Override startup language (zh-CN | zh-TW | en | ja)\n\
         \t--theme <NAME>      Override theme (queens-blood | wireframe | ff7 | mako | gold-saucer | amber | mono)\n\
         \t--engine-p2 <CMD>   Mount external QBI stdio bot as P2 in Free Battle (e.g. \"python tools/sample_qbi_bot.py\")\n\
         \t--assets-dir <DIR>  Load/hot-reload .px sprites & palette.json from external assets dir\n\
         \t--data-dir <DIR>    Override local save directory (save.v1.json: deck/progress/replays)\n\
         \t--gallery           Start directly in the pixel art gallery (all loaded .px)\n\
         \t--demo              Start directly in the 8-card sample showcase position\n\
         \t-V, --version       Show version and GNU GPLv3 license notice\n\
         \t-h, --help          Show this help message"
    );
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct CliOptions {
    pub start_gallery: bool,
    pub start_demo: bool,
    pub assets_dir: Option<PathBuf>,
    pub data_dir: Option<PathBuf>,
    pub lang: Option<Locale>,
    pub theme: Option<ThemeId>,
    pub engine_p2: Option<String>,
    pub show_version: bool,
    pub show_help: bool,
}

pub(crate) fn parse_cli_args<I, S>(args: I) -> Result<CliOptions, String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut opts = CliOptions::default();
    let mut iter = args.into_iter().map(Into::into);
    while let Some(arg) = iter.next() {
        if let Some(val) = arg.strip_prefix("--lang=") {
            let Some(loc) = Locale::from_code(val) else {
                return Err(format!(
                    "Unsupported --lang value '{val}' (expected: zh-CN | zh-TW | en | ja)\nRun `qbt --help` for usage."
                ));
            };
            opts.lang = Some(loc);
            continue;
        }
        if let Some(val) = arg.strip_prefix("--theme=") {
            let Some(th) = ThemeId::from_code(val) else {
                return Err(format!(
                    "Unsupported --theme value '{val}' (expected: queens-blood | wireframe | ff7 | mako | gold-saucer | amber | mono)\nRun `qbt --help` for usage."
                ));
            };
            opts.theme = Some(th);
            continue;
        }
        if let Some(val) = arg.strip_prefix("--engine-p2=") {
            let trimmed = val.trim();
            if trimmed.is_empty() {
                return Err("Missing command for --engine-p2\nRun `qbt --help` for usage.".into());
            }
            opts.engine_p2 = Some(trimmed.to_string());
            continue;
        }
        match arg.as_str() {
            "--gallery" => opts.start_gallery = true,
            "--demo" => opts.start_demo = true,
            "--theme" => {
                let Some(val) = iter.next() else {
                    return Err(
                        "Missing value for --theme (expected: queens-blood | wireframe | ff7 | mako | gold-saucer | amber | mono)\nRun `qbt --help` for usage."
                            .into(),
                    );
                };
                let Some(th) = ThemeId::from_code(&val) else {
                    return Err(format!(
                        "Unsupported --theme value '{val}' (expected: queens-blood | wireframe | ff7 | mako | gold-saucer | amber | mono)\nRun `qbt --help` for usage."
                    ));
                };
                opts.theme = Some(th);
            }
            "--lang" => {
                let Some(val) = iter.next() else {
                    return Err(
                        "Missing value for --lang (expected: zh-CN | zh-TW | en | ja)\nRun `qbt --help` for usage."
                            .into(),
                    );
                };
                let Some(loc) = Locale::from_code(&val) else {
                    return Err(format!(
                        "Unsupported --lang value '{val}' (expected: zh-CN | zh-TW | en | ja)\nRun `qbt --help` for usage."
                    ));
                };
                opts.lang = Some(loc);
            }
            "--assets-dir" => {
                let Some(val) = iter.next() else {
                    return Err(
                        "Missing value for --assets-dir\nRun `qbt --help` for usage.".into(),
                    );
                };
                opts.assets_dir = Some(PathBuf::from(val));
            }
            "--data-dir" => {
                let Some(val) = iter.next() else {
                    return Err("Missing value for --data-dir\nRun `qbt --help` for usage.".into());
                };
                opts.data_dir = Some(PathBuf::from(val));
            }
            "--engine-p2" => {
                let Some(val) = iter.next() else {
                    return Err(
                        "Missing command for --engine-p2\nRun `qbt --help` for usage.".into(),
                    );
                };
                let trimmed = val.trim();
                if trimmed.is_empty() {
                    return Err(
                        "Missing command for --engine-p2\nRun `qbt --help` for usage.".into(),
                    );
                }
                opts.engine_p2 = Some(trimmed.to_string());
            }
            "-V" | "--version" => opts.show_version = true,
            "-h" | "--help" => opts.show_help = true,
            other => {
                return Err(format!(
                    "Unknown option: {other}\nRun `qbt --help` for usage."
                ));
            }
        }
    }
    Ok(opts)
}

fn setup_terminal() -> io::Result<Terminal<CrosstermBackend<Stdout>>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(
        stdout,
        EnterAlternateScreen,
        EnableMouseCapture,
        EnableFocusChange
    )?;
    let backend = CrosstermBackend::new(stdout);
    Terminal::new(backend)
}

fn restore_terminal() {
    let _ = disable_raw_mode();
    let _ = execute!(
        io::stdout(),
        LeaveAlternateScreen,
        DisableMouseCapture,
        DisableFocusChange
    );
}

fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_terminal();
        prev(info);
    }));
}

fn main() -> io::Result<()> {
    let opts = match parse_cli_args(env::args().skip(1)) {
        Ok(o) => o,
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(2);
        }
    };
    if opts.show_version {
        print_version();
        return Ok(());
    }
    if opts.show_help {
        print_help();
        return Ok(());
    }

    install_panic_hook();
    let mut terminal = setup_terminal()?;
    let mut app = App::new_with_cli_opts(
        opts.assets_dir,
        opts.data_dir,
        opts.lang,
        opts.theme,
        opts.engine_p2,
    );
    app.cell_aspect = widgets::world_map::detect_terminal_cell_aspect();
    if opts.start_gallery {
        app.open_gallery();
    } else if opts.start_demo {
        app.start_demo_showcase();
    } else {
        app.screen = ScreenMode::Title;
    }

    let run_result = run_loop(&mut terminal, &mut app);
    app.disconnect_qbi_client();
    restore_terminal();
    terminal.show_cursor()?;
    run_result
}

fn run_loop(terminal: &mut Terminal<CrosstermBackend<Stdout>>, app: &mut App) -> io::Result<()> {
    let mut gamepad = GamepadManager::new();
    let mut last_frame = Instant::now();
    let frame_step = Duration::from_millis(33);
    // Default true so legacy terminals that do not emit DECSET 1004 focus events keep working.
    let mut terminal_focused = true;

    loop {
        let now = Instant::now();
        let dt = now.saturating_duration_since(last_frame);
        last_frame = now;

        // Poll native multi-protocol gamepads only when terminal has focus;
        // while unfocused, drain hardware queues without dispatching actions to App.
        if terminal_focused {
            let pad_buttons = gamepad.poll_buttons(dt);
            app.sync_gamepad_status(gamepad.detected_style, gamepad.connected_name.clone());
            for btn in pad_buttons {
                app.on_gamepad_button(btn);
            }
        } else {
            gamepad.drain_while_unfocused();
            app.sync_gamepad_status(gamepad.detected_style, gamepad.connected_name.clone());
        }

        // Advance frame-driven match presentation timeline
        app.tick(dt);

        terminal.draw(|frame| ui::render(frame, app))?;
        if app.should_quit {
            break;
        }
        if event::poll(frame_step)? {
            let mut handle_event = |ev: Event| -> bool {
                match ev {
                    Event::FocusLost => {
                        terminal_focused = false;
                        gamepad.on_focus_lost();
                    }
                    Event::FocusGained => {
                        terminal_focused = true;
                    }
                    Event::Key(key) if key.kind == KeyEventKind::Press => {
                        terminal_focused = true;
                        app.on_key(key);
                    }
                    Event::Mouse(mouse) => {
                        terminal_focused = true;
                        app.on_mouse(mouse);
                    }
                    Event::Resize(_, _) => {
                        app.cell_aspect = widgets::world_map::detect_terminal_cell_aspect();
                    }
                    _ => {}
                }
                app.should_quit
            };
            if handle_event(event::read()?) {
                break;
            }
            // Drain any immediately queued terminal events (e.g. FocusLost behind MouseMoved)
            while event::poll(Duration::ZERO)? {
                if handle_event(event::read()?) {
                    break;
                }
            }
        }
    }
    Ok(())
}
