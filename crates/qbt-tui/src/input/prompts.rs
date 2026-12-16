// SPDX-License-Identifier: GPL-3.0-only
//! Centralized dynamic input-device & keybind prompt glyph engine (`input/prompts.rs`).
//!
//! Tracks whether the user is currently interacting via Keyboard/Mouse or Gamepad and formats
//! consistent bracketed prompts (e.g. `[Enter]` / `[A]` / `[×]` / `[B]`, `[Esc]` / `[B]` / `[○]`,
//! `[P]` / `[Y]` / `[△]` / `[X]`, `[Tab]` / `[X]` / `[□]` / `[Y]`, `[K]` / `[Menu]` / `[Opt]` / `[+]`)
//! while live-tracking custom `[K]` keyboard/gamepad rebinds and `swap_confirm_cancel`.

use super::{ControlConfig, GamepadButtonToken, GamepadPromptStyle, RebindableAction};
use crate::widgets::tr4;
use qbt_core::Locale;

/// Currently active input modality driving on-screen button and status-bar glyphs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ActiveInputDevice {
    #[default]
    KeyboardMouse,
    Gamepad,
}

/// Precomputed dynamic prompt glyphs for the current frame's active input device,
/// controller style, `swap_confirm_cancel`, live `ControlConfig` bindings, and locale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptGlyphs {
    device: ActiveInputDevice,
    style: GamepadPromptStyle,
    locale: Locale,
    confirm: String,
    cancel: String,
    pass: String,
    inspect: String,
    controls: String,
    prev_next_tab: String,
    dir_ud: String,
    dir_lr: String,
    dir_all: String,
    dir_down: String,
}

impl PromptGlyphs {
    pub fn resolve(
        device: ActiveInputDevice,
        controls: &ControlConfig,
        detected_style: GamepadPromptStyle,
        locale: Locale,
    ) -> Self {
        let style = match controls.prompt_style {
            GamepadPromptStyle::Auto => match detected_style {
                GamepadPromptStyle::Auto => GamepadPromptStyle::Xbox,
                other => other,
            },
            explicit => explicit,
        };

        match device {
            ActiveInputDevice::KeyboardMouse => {
                let up = controls.first_key_label(RebindableAction::MoveUp);
                let dn = controls.first_key_label(RebindableAction::MoveDown);
                let lt = controls.first_key_label(RebindableAction::MoveLeft);
                let rt = controls.first_key_label(RebindableAction::MoveRight);

                let dir_ud = if up == "↑" && dn == "↓" {
                    match locale {
                        Locale::En => "[Up/Dn]".into(),
                        _ => "[↑/↓]".into(),
                    }
                } else {
                    format!("[{up}/{dn}]")
                };
                let dir_lr = if lt == "←" && rt == "→" {
                    match locale {
                        Locale::En => "[Lt/Rt]".into(),
                        _ => "[←/→]".into(),
                    }
                } else {
                    format!("[{lt}/{rt}]")
                };
                let dir_down = if dn == "↓" {
                    match locale {
                        Locale::En => "[Dn]".into(),
                        _ => "[↓]".into(),
                    }
                } else {
                    format!("[{dn}]")
                };

                Self {
                    device,
                    style,
                    locale,
                    confirm: format!("[{}]", controls.first_key_label(RebindableAction::Confirm)),
                    cancel: format!("[{}]", controls.first_key_label(RebindableAction::Cancel)),
                    pass: format!("[{}]", controls.first_key_label(RebindableAction::Pass)),
                    inspect: format!(
                        "[{}]",
                        controls.first_key_label(RebindableAction::InspectBoard)
                    ),
                    controls: format!(
                        "[{}]",
                        controls.first_key_label(RebindableAction::OpenControls)
                    ),
                    prev_next_tab: dir_lr.clone(),
                    dir_ud,
                    dir_lr,
                    dir_all: tr4(locale, "[方向键]", "[方向鍵]", "[Arrows]", "[矢印]").into(),
                    dir_down,
                }
            }
            ActiveInputDevice::Gamepad => {
                let lb = GamepadButtonToken::LeftBumper.label(style);
                let rb = GamepadButtonToken::RightBumper.label(style);
                Self {
                    device,
                    style,
                    locale,
                    confirm: format!(
                        "[{}]",
                        controls.gamepad_label(RebindableAction::Confirm, style)
                    ),
                    cancel: format!(
                        "[{}]",
                        controls.gamepad_label(RebindableAction::Cancel, style)
                    ),
                    pass: format!(
                        "[{}]",
                        controls.gamepad_label(RebindableAction::Pass, style)
                    ),
                    inspect: format!(
                        "[{}]",
                        controls.gamepad_label(RebindableAction::InspectBoard, style)
                    ),
                    controls: format!(
                        "[{}]",
                        controls.gamepad_label(RebindableAction::OpenControls, style)
                    ),
                    prev_next_tab: format!("[{lb}/{rb}]"),
                    dir_ud: "[↕]".into(),
                    dir_lr: "[↔]".into(),
                    dir_all: tr4(locale, "[十字键]", "[十字鍵]", "[D-Pad]", "[十字キー]").into(),
                    dir_down: "[↓]".into(),
                }
            }
        }
    }

    pub const fn is_gamepad(&self) -> bool {
        matches!(self.device, ActiveInputDevice::Gamepad)
    }

    #[allow(dead_code)]
    pub const fn device(&self) -> ActiveInputDevice {
        self.device
    }

    #[allow(dead_code)]
    pub const fn style(&self) -> GamepadPromptStyle {
        self.style
    }

    #[allow(dead_code)]
    pub const fn locale(&self) -> Locale {
        self.locale
    }

    pub fn confirm(&self) -> &str {
        &self.confirm
    }

    pub fn cancel(&self) -> &str {
        &self.cancel
    }

    pub fn pass(&self) -> &str {
        &self.pass
    }

    pub fn inspect(&self) -> &str {
        &self.inspect
    }

    pub fn controls(&self) -> &str {
        &self.controls
    }

    pub fn prev_next_tab(&self) -> &str {
        &self.prev_next_tab
    }

    pub fn dir_ud(&self) -> &str {
        &self.dir_ud
    }

    pub fn dir_lr(&self) -> &str {
        &self.dir_lr
    }

    pub fn dir_all(&self) -> &str {
        &self.dir_all
    }

    pub fn dir_down(&self) -> &str {
        &self.dir_down
    }

    /// Format a cancel/back hint that mentions right-click only when in Keyboard/Mouse mode.
    pub fn cancel_or_rclick(&self) -> String {
        if self.is_gamepad() {
            self.cancel.clone()
        } else {
            let inner = self.cancel.trim_start_matches('[').trim_end_matches(']');
            match self.locale {
                Locale::ZhCn => format!("[{inner}/右键]"),
                Locale::ZhTw => format!("[{inner}/右鍵]"),
                Locale::En => format!("[{inner}/RClick]"),
                Locale::Ja => format!("[{inner}/右クリック]"),
            }
        }
    }

    /// Format a `Confirm` or slot-digit lock hint (drops `1-9` digit suffix in Gamepad mode).
    pub fn confirm_or_slots(&self, max_slot: usize) -> String {
        if self.is_gamepad() {
            self.confirm.clone()
        } else {
            let inner = self.confirm.trim_start_matches('[').trim_end_matches(']');
            format!("[{inner}/1-{max_slot}]")
        }
    }

    /// Format a bar-switch glyph (`[Tab]` on keyboard, `[X]`/`[□]`/`[Y]` on gamepad).
    pub fn focus_bar_key(&self) -> &str {
        &self.inspect
    }

    /// Replace hardcoded `[P]` / `[Enter]` / `[Esc]` / `[Tab]` placeholders in narrative instructions
    /// (e.g. tutorial step prompts) with live active-device glyphs.
    pub fn format_inline_keys(&self, text: &str) -> String {
        text.replace("[Enter]", self.confirm())
            .replace("[Esc]", self.cancel())
            .replace("[P]", self.pass())
            .replace("[Tab]", self.inspect())
            .replace("[K]", self.controls())
    }
}
