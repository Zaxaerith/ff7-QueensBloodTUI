// SPDX-License-Identifier: GPL-3.0-only
//! Unified multi-protocol gamepad manager:
//! - Cross-platform `gilrs` (`xinput` on Windows covering Xbox / 8BitDo-X / Steam Input / DS4Windows;
//!   native `evdev` / IOKit on Linux & macOS)
//! - Windows companion `winmm.dll` driver covering PS4 DualShock 4, PS5 DualSense, Switch Pro,
//!   and generic DirectInput/HID pads without needing Win32 window focus
//! - Headless/no-gamepad safe: initializes silently with zero errors when no controllers exist.

#[cfg(windows)]
use super::winmm::WinmmPoller;
use super::{GamepadButtonToken, GamepadPromptStyle};
use gilrs::{Axis, Button, EventType, Gilrs};
use std::time::Duration;

const STICK_DEADZONE: f32 = 0.45;
const REPEAT_INITIAL_MS: u64 = 280;
const REPEAT_INTERVAL_MS: u64 = 110;

pub struct GamepadManager {
    gilrs: Option<Gilrs>,
    #[cfg(windows)]
    winmm: WinmmPoller,
    stick_x: f32,
    stick_y: f32,
    dpad_dir: Option<GamepadButtonToken>,
    held_dir: Option<GamepadButtonToken>,
    repeat_timer_ms: u64,
    repeating: bool,
    pub detected_style: GamepadPromptStyle,
    pub connected_name: Option<String>,
}

impl GamepadManager {
    /// Silently initialize gamepad backends; never errors or panics if headless or no device is attached.
    pub fn new() -> Self {
        let gilrs = Gilrs::new().ok();
        let mut mgr = Self {
            gilrs,
            #[cfg(windows)]
            winmm: WinmmPoller::new(),
            stick_x: 0.0,
            stick_y: 0.0,
            dpad_dir: None,
            held_dir: None,
            repeat_timer_ms: 0,
            repeating: false,
            detected_style: GamepadPromptStyle::Xbox,
            connected_name: None,
        };
        mgr.refresh_connected_info();
        mgr
    }

    fn refresh_connected_info(&mut self) {
        self.connected_name = None;
        if let Some(ref gilrs) = self.gilrs {
            for (_, pad) in gilrs.gamepads() {
                if pad.is_connected() {
                    let name = pad.name().to_string();
                    self.detected_style = detect_style_from_gilrs(pad.vendor_id(), &name);
                    self.connected_name = Some(name);
                    return;
                }
            }
        }
        #[cfg(windows)]
        if let Some(style) = self.winmm.detected_style {
            self.detected_style = style;
            self.connected_name = self.winmm.detected_name.clone();
        }
    }

    /// Poll raw logical gamepad buttons pressed or repeated during `dt`.
    pub fn poll_buttons(&mut self, dt: Duration) -> Vec<GamepadButtonToken> {
        let mut buttons = Vec::new();
        let dt_ms = dt.as_millis() as u64;
        #[cfg(windows)]
        let mut xinput_active = false;

        if let Some(ref mut gilrs) = self.gilrs {
            while let Some(ev) = gilrs.next_event() {
                match ev.event {
                    EventType::ButtonPressed(btn, _) => {
                        if let Some(tok) = map_gilrs_button(btn) {
                            if is_dpad(tok) {
                                self.dpad_dir = Some(tok);
                            } else {
                                buttons.push(tok);
                            }
                        }
                    }
                    EventType::ButtonReleased(btn, _) => {
                        if let Some(tok) = map_gilrs_button(btn)
                            && self.dpad_dir == Some(tok)
                        {
                            self.dpad_dir = None;
                        }
                    }
                    EventType::AxisChanged(Axis::LeftStickX, val, _) => {
                        self.stick_x = val;
                    }
                    EventType::AxisChanged(Axis::LeftStickY, val, _) => {
                        self.stick_y = val;
                    }
                    EventType::Connected | EventType::Disconnected => {}
                    _ => {}
                }
            }

            #[cfg(windows)]
            for (_, pad) in gilrs.gamepads() {
                if pad.is_connected() {
                    xinput_active = true;
                    break;
                }
            }

            // Directional repeat for gilrs D-Pad + Left Stick
            let cur_dir = self
                .dpad_dir
                .or_else(|| stick_to_dir(self.stick_x, self.stick_y));
            match cur_dir {
                Some(dir) if Some(dir) == self.held_dir => {
                    self.repeat_timer_ms = self.repeat_timer_ms.saturating_add(dt_ms);
                    let threshold = if self.repeating {
                        REPEAT_INTERVAL_MS
                    } else {
                        REPEAT_INITIAL_MS
                    };
                    if self.repeat_timer_ms >= threshold {
                        self.repeat_timer_ms -= threshold;
                        self.repeating = true;
                        buttons.push(dir);
                    }
                }
                Some(dir) => {
                    self.held_dir = Some(dir);
                    self.repeat_timer_ms = 0;
                    self.repeating = false;
                    buttons.push(dir);
                }
                None => {
                    self.held_dir = None;
                    self.repeat_timer_ms = 0;
                    self.repeating = false;
                }
            }
        }

        #[cfg(windows)]
        {
            let winmm_btns = self.winmm.poll(dt, xinput_active);
            buttons.extend(winmm_btns);
        }

        self.refresh_connected_info();
        buttons
    }
}

fn is_dpad(tok: GamepadButtonToken) -> bool {
    matches!(
        tok,
        GamepadButtonToken::DPadUp
            | GamepadButtonToken::DPadDown
            | GamepadButtonToken::DPadLeft
            | GamepadButtonToken::DPadRight
    )
}

fn map_gilrs_button(btn: Button) -> Option<GamepadButtonToken> {
    match btn {
        Button::South => Some(GamepadButtonToken::South),
        Button::East => Some(GamepadButtonToken::East),
        Button::West => Some(GamepadButtonToken::West),
        Button::North => Some(GamepadButtonToken::North),
        Button::DPadUp => Some(GamepadButtonToken::DPadUp),
        Button::DPadDown => Some(GamepadButtonToken::DPadDown),
        Button::DPadLeft => Some(GamepadButtonToken::DPadLeft),
        Button::DPadRight => Some(GamepadButtonToken::DPadRight),
        Button::LeftTrigger => Some(GamepadButtonToken::LeftBumper),
        Button::RightTrigger => Some(GamepadButtonToken::RightBumper),
        Button::Start => Some(GamepadButtonToken::Start),
        Button::Select => Some(GamepadButtonToken::Select),
        _ => None,
    }
}

fn stick_to_dir(x: f32, y: f32) -> Option<GamepadButtonToken> {
    if x.abs() < STICK_DEADZONE && y.abs() < STICK_DEADZONE {
        return None;
    }
    // In gilrs, +Y is up and -Y is down
    if x.abs() >= y.abs() {
        if x < 0.0 {
            Some(GamepadButtonToken::DPadLeft)
        } else {
            Some(GamepadButtonToken::DPadRight)
        }
    } else if y > 0.0 {
        Some(GamepadButtonToken::DPadUp)
    } else {
        Some(GamepadButtonToken::DPadDown)
    }
}

fn detect_style_from_gilrs(vid: Option<u16>, name: &str) -> GamepadPromptStyle {
    match vid {
        Some(0x054C) => return GamepadPromptStyle::PlayStation,
        Some(0x057E) => return GamepadPromptStyle::Switch,
        Some(0x045E) => return GamepadPromptStyle::Xbox,
        _ => {}
    }
    let lower = name.to_ascii_lowercase();
    if lower.contains("dualshock")
        || lower.contains("dualsense")
        || lower.contains("playstation")
        || lower.contains("ps4")
        || lower.contains("ps5")
    {
        GamepadPromptStyle::PlayStation
    } else if lower.contains("nintendo") || lower.contains("switch") || lower.contains("pro con") {
        GamepadPromptStyle::Switch
    } else {
        GamepadPromptStyle::Xbox
    }
}
