// SPDX-License-Identifier: GPL-3.0-only
//! Unified semantic input layer (`InputAction`), customizable keyboard/gamepad bindings
//! (`ControlConfig`), animation speed presets (`AnimSpeed`), and native multi-protocol
//! gamepad polling (`gilrs` + Windows `winmm.dll` companion driver).

pub mod gamepad;
pub mod prompts;
#[cfg(windows)]
mod winmm;

pub use prompts::{ActiveInputDevice, PromptGlyphs};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use qbt_core::Locale;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Semantic gameplay & navigation actions decoupled from physical keyboard/mouse/gamepad hardware.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputAction {
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    Confirm,
    Cancel,
    InspectBoard,
    Pass,
    #[allow(dead_code)]
    SkipAnim,
    PrevTab,
    NextTab,
    OpenControls,
    Rematch,
    ToggleLocale,
    SelectSlot(usize),
}

/// Core actions exposed in the in-game `[K]` Controls & Presentation modal for rebinding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RebindableAction {
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    Confirm,
    Cancel,
    InspectBoard,
    Pass,
    OpenControls,
}

impl RebindableAction {
    pub const ALL: [RebindableAction; 9] = [
        RebindableAction::MoveUp,
        RebindableAction::MoveDown,
        RebindableAction::MoveLeft,
        RebindableAction::MoveRight,
        RebindableAction::Confirm,
        RebindableAction::Cancel,
        RebindableAction::InspectBoard,
        RebindableAction::Pass,
        RebindableAction::OpenControls,
    ];

    pub const fn to_input_action(self) -> InputAction {
        match self {
            RebindableAction::MoveUp => InputAction::MoveUp,
            RebindableAction::MoveDown => InputAction::MoveDown,
            RebindableAction::MoveLeft => InputAction::MoveLeft,
            RebindableAction::MoveRight => InputAction::MoveRight,
            RebindableAction::Confirm => InputAction::Confirm,
            RebindableAction::Cancel => InputAction::Cancel,
            RebindableAction::InspectBoard => InputAction::InspectBoard,
            RebindableAction::Pass => InputAction::Pass,
            RebindableAction::OpenControls => InputAction::OpenControls,
        }
    }

    pub const fn label(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::ZhCn, RebindableAction::MoveUp) => "上移光标",
            (Locale::ZhCn, RebindableAction::MoveDown) => "下移光标",
            (Locale::ZhCn, RebindableAction::MoveLeft) => "左移光标",
            (Locale::ZhCn, RebindableAction::MoveRight) => "右移光标",
            (Locale::ZhCn, RebindableAction::Confirm) => "确认 / 锁牌 / 落子 / 跳过演出",
            (Locale::ZhCn, RebindableAction::Cancel) => "取消 / 退回选牌 / 对局菜单",
            (Locale::ZhCn, RebindableAction::InspectBoard) => "检视棋盘（只读观察）",
            (Locale::ZhCn, RebindableAction::Pass) => "主动 PASS 过牌",
            (Locale::ZhCn, RebindableAction::OpenControls) => "操控与演出设置",
            (Locale::ZhTw, RebindableAction::MoveUp) => "上移游標",
            (Locale::ZhTw, RebindableAction::MoveDown) => "下移游標",
            (Locale::ZhTw, RebindableAction::MoveLeft) => "左移游標",
            (Locale::ZhTw, RebindableAction::MoveRight) => "右移游標",
            (Locale::ZhTw, RebindableAction::Confirm) => "確認 / 鎖牌 / 落子 / 跳過演出",
            (Locale::ZhTw, RebindableAction::Cancel) => "取消 / 退回選牌 / 對局選單",
            (Locale::ZhTw, RebindableAction::InspectBoard) => "檢視棋盤（唯讀觀察）",
            (Locale::ZhTw, RebindableAction::Pass) => "主動 PASS 過牌",
            (Locale::ZhTw, RebindableAction::OpenControls) => "操控與演出設定",
            (Locale::En, RebindableAction::MoveUp) => "Move Up",
            (Locale::En, RebindableAction::MoveDown) => "Move Down",
            (Locale::En, RebindableAction::MoveLeft) => "Move Left",
            (Locale::En, RebindableAction::MoveRight) => "Move Right",
            (Locale::En, RebindableAction::Confirm) => "Confirm / Lock / Play / Skip",
            (Locale::En, RebindableAction::Cancel) => "Cancel / Back / Pause Menu",
            (Locale::En, RebindableAction::InspectBoard) => "Inspect Board",
            (Locale::En, RebindableAction::Pass) => "Pass Turn",
            (Locale::En, RebindableAction::OpenControls) => "Controls & Presentation",
            (Locale::Ja, RebindableAction::MoveUp) => "上へ移動",
            (Locale::Ja, RebindableAction::MoveDown) => "下へ移動",
            (Locale::Ja, RebindableAction::MoveLeft) => "左へ移動",
            (Locale::Ja, RebindableAction::MoveRight) => "右へ移動",
            (Locale::Ja, RebindableAction::Confirm) => "決定 / 配置 / 演出スキップ",
            (Locale::Ja, RebindableAction::Cancel) => "キャンセル / 戻る / メニュー",
            (Locale::Ja, RebindableAction::InspectBoard) => "盤面確認（閲覧）",
            (Locale::Ja, RebindableAction::Pass) => "パス",
            (Locale::Ja, RebindableAction::OpenControls) => "操作・演出設定",
        }
    }
}

/// Serializable keyboard binding token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "val", rename_all = "snake_case")]
pub enum KeyToken {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Space,
    Esc,
    Backspace,
    Tab,
    F(u8),
    Char(char),
}

impl KeyToken {
    pub fn from_key_code(code: KeyCode) -> Option<Self> {
        match code {
            KeyCode::Up => Some(KeyToken::Up),
            KeyCode::Down => Some(KeyToken::Down),
            KeyCode::Left => Some(KeyToken::Left),
            KeyCode::Right => Some(KeyToken::Right),
            KeyCode::Enter => Some(KeyToken::Enter),
            KeyCode::Char(' ') => Some(KeyToken::Space),
            KeyCode::Esc => Some(KeyToken::Esc),
            KeyCode::Backspace => Some(KeyToken::Backspace),
            KeyCode::Tab => Some(KeyToken::Tab),
            KeyCode::F(n) if (1..=12).contains(&n) => Some(KeyToken::F(n)),
            KeyCode::Char(c) if !c.is_control() => Some(KeyToken::Char(c.to_ascii_lowercase())),
            _ => None,
        }
    }

    pub fn label(self) -> String {
        match self {
            KeyToken::Up => "↑".into(),
            KeyToken::Down => "↓".into(),
            KeyToken::Left => "←".into(),
            KeyToken::Right => "→".into(),
            KeyToken::Enter => "Enter".into(),
            KeyToken::Space => "Space".into(),
            KeyToken::Esc => "Esc".into(),
            KeyToken::Backspace => "Bksp".into(),
            KeyToken::Tab => "Tab".into(),
            KeyToken::F(n) => format!("F{n}"),
            KeyToken::Char(c) => c.to_ascii_uppercase().to_string(),
        }
    }
}

/// Logical gamepad button normalized across Xbox (XInput), DualShock/DualSense, Switch Pro,
/// and generic DirectInput/HID devices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GamepadButtonToken {
    South,
    East,
    West,
    North,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
    LeftBumper,
    RightBumper,
    Start,
    Select,
}

impl GamepadButtonToken {
    pub const fn label(self, style: GamepadPromptStyle) -> &'static str {
        let resolved = match style {
            GamepadPromptStyle::Auto => GamepadPromptStyle::Xbox,
            other => other,
        };
        match (resolved, self) {
            (GamepadPromptStyle::PlayStation, GamepadButtonToken::South) => "×",
            (GamepadPromptStyle::PlayStation, GamepadButtonToken::East) => "○",
            (GamepadPromptStyle::PlayStation, GamepadButtonToken::West) => "□",
            (GamepadPromptStyle::PlayStation, GamepadButtonToken::North) => "△",
            (GamepadPromptStyle::PlayStation, GamepadButtonToken::LeftBumper) => "L1",
            (GamepadPromptStyle::PlayStation, GamepadButtonToken::RightBumper) => "R1",
            (GamepadPromptStyle::PlayStation, GamepadButtonToken::Start) => "Opt",
            (GamepadPromptStyle::PlayStation, GamepadButtonToken::Select) => "Share",
            (GamepadPromptStyle::Switch, GamepadButtonToken::South) => "B",
            (GamepadPromptStyle::Switch, GamepadButtonToken::East) => "A",
            (GamepadPromptStyle::Switch, GamepadButtonToken::West) => "Y",
            (GamepadPromptStyle::Switch, GamepadButtonToken::North) => "X",
            (GamepadPromptStyle::Switch, GamepadButtonToken::LeftBumper) => "L",
            (GamepadPromptStyle::Switch, GamepadButtonToken::RightBumper) => "R",
            (GamepadPromptStyle::Switch, GamepadButtonToken::Start) => "+",
            (GamepadPromptStyle::Switch, GamepadButtonToken::Select) => "-",
            (_, GamepadButtonToken::South) => "A",
            (_, GamepadButtonToken::East) => "B",
            (_, GamepadButtonToken::West) => "X",
            (_, GamepadButtonToken::North) => "Y",
            (_, GamepadButtonToken::LeftBumper) => "LB",
            (_, GamepadButtonToken::RightBumper) => "RB",
            (_, GamepadButtonToken::Start) => "Menu",
            (_, GamepadButtonToken::Select) => "View",
            (_, GamepadButtonToken::DPadUp) => "D-Up",
            (_, GamepadButtonToken::DPadDown) => "D-Dn",
            (_, GamepadButtonToken::DPadLeft) => "D-Lt",
            (_, GamepadButtonToken::DPadRight) => "D-Rt",
        }
    }
}

/// Controller prompt glyph style (Auto picks based on connected VID/PID).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GamepadPromptStyle {
    #[default]
    Auto,
    Xbox,
    PlayStation,
    Switch,
}

impl GamepadPromptStyle {
    pub const fn next(self) -> Self {
        match self {
            GamepadPromptStyle::Auto => GamepadPromptStyle::Xbox,
            GamepadPromptStyle::Xbox => GamepadPromptStyle::PlayStation,
            GamepadPromptStyle::PlayStation => GamepadPromptStyle::Switch,
            GamepadPromptStyle::Switch => GamepadPromptStyle::Auto,
        }
    }

    pub const fn label(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::ZhCn, GamepadPromptStyle::Auto) => "自动识别 Auto",
            (Locale::ZhTw, GamepadPromptStyle::Auto) => "自動辨識 Auto",
            (Locale::En, GamepadPromptStyle::Auto) => "Auto Detect",
            (Locale::Ja, GamepadPromptStyle::Auto) => "自動判別 Auto",
            (_, GamepadPromptStyle::Xbox) => "Xbox (A/B/X/Y)",
            (_, GamepadPromptStyle::PlayStation) => "PlayStation (×/○/□/△)",
            (_, GamepadPromptStyle::Switch) => "Switch (A/B/X/Y)",
        }
    }
}

/// Frame-driven match presentation pacing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnimSpeed {
    #[default]
    Normal,
    Fast,
    Instant,
}

impl AnimSpeed {
    pub const fn next(self) -> Self {
        match self {
            AnimSpeed::Normal => AnimSpeed::Fast,
            AnimSpeed::Fast => AnimSpeed::Instant,
            AnimSpeed::Instant => AnimSpeed::Normal,
        }
    }

    pub const fn prev(self) -> Self {
        match self {
            AnimSpeed::Normal => AnimSpeed::Instant,
            AnimSpeed::Fast => AnimSpeed::Normal,
            AnimSpeed::Instant => AnimSpeed::Fast,
        }
    }

    pub const fn scale_ms(self, base_ms: u64) -> u64 {
        match self {
            AnimSpeed::Normal => base_ms,
            AnimSpeed::Fast => {
                let scaled = (base_ms * 45) / 100;
                if base_ms == 0 {
                    0
                } else if scaled < 16 {
                    16
                } else {
                    scaled
                }
            }
            AnimSpeed::Instant => 0,
        }
    }

    pub const fn label(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::ZhCn, AnimSpeed::Normal) => "标准 Normal (1.0×)",
            (Locale::ZhCn, AnimSpeed::Fast) => "快速 Fast (0.45×)",
            (Locale::ZhCn, AnimSpeed::Instant) => "极速 Instant (0ms)",
            (Locale::ZhTw, AnimSpeed::Normal) => "標準 Normal (1.0×)",
            (Locale::ZhTw, AnimSpeed::Fast) => "快速 Fast (0.45×)",
            (Locale::ZhTw, AnimSpeed::Instant) => "極速 Instant (0ms)",
            (Locale::En, AnimSpeed::Normal) => "Normal (1.0x)",
            (Locale::En, AnimSpeed::Fast) => "Fast (0.45x)",
            (Locale::En, AnimSpeed::Instant) => "Instant (0ms)",
            (Locale::Ja, AnimSpeed::Normal) => "標準 Normal (1.0×)",
            (Locale::Ja, AnimSpeed::Fast) => "高速 Fast (0.45×)",
            (Locale::Ja, AnimSpeed::Instant) => "瞬間 Instant (0ms)",
        }
    }
}

fn default_pass_confirm_enabled() -> bool {
    true
}

/// Persistent user control & presentation settings stored inside `save.v1.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlConfig {
    #[serde(default = "default_keyboard_bindings")]
    pub keyboard: BTreeMap<RebindableAction, Vec<KeyToken>>,
    #[serde(default = "default_gamepad_bindings")]
    pub gamepad: BTreeMap<RebindableAction, GamepadButtonToken>,
    #[serde(default)]
    pub prompt_style: GamepadPromptStyle,
    #[serde(default)]
    pub swap_confirm_cancel: bool,
    #[serde(default)]
    pub anim_speed: AnimSpeed,
    /// Require two-step confirmation before committing PASS in regular matches (GWT anti-misclick).
    #[serde(default = "default_pass_confirm_enabled")]
    pub pass_confirm_enabled: bool,
}

impl Default for ControlConfig {
    fn default() -> Self {
        Self {
            keyboard: default_keyboard_bindings(),
            gamepad: default_gamepad_bindings(),
            prompt_style: GamepadPromptStyle::Auto,
            swap_confirm_cancel: false,
            anim_speed: AnimSpeed::Normal,
            pass_confirm_enabled: default_pass_confirm_enabled(),
        }
    }
}

pub fn default_keyboard_bindings() -> BTreeMap<RebindableAction, Vec<KeyToken>> {
    let mut map = BTreeMap::new();
    map.insert(
        RebindableAction::MoveUp,
        vec![KeyToken::Up, KeyToken::Char('w')],
    );
    map.insert(
        RebindableAction::MoveDown,
        vec![KeyToken::Down, KeyToken::Char('s'), KeyToken::Char('j')],
    );
    map.insert(
        RebindableAction::MoveLeft,
        vec![KeyToken::Left, KeyToken::Char('a')],
    );
    map.insert(
        RebindableAction::MoveRight,
        vec![KeyToken::Right, KeyToken::Char('d')],
    );
    map.insert(
        RebindableAction::Confirm,
        vec![KeyToken::Enter, KeyToken::Space],
    );
    map.insert(
        RebindableAction::Cancel,
        vec![KeyToken::Esc, KeyToken::Backspace],
    );
    map.insert(
        RebindableAction::InspectBoard,
        vec![KeyToken::Tab, KeyToken::Char('i')],
    );
    map.insert(RebindableAction::Pass, vec![KeyToken::Char('p')]);
    map.insert(
        RebindableAction::OpenControls,
        vec![KeyToken::Char('k'), KeyToken::F(1)],
    );
    map
}

pub fn default_gamepad_bindings() -> BTreeMap<RebindableAction, GamepadButtonToken> {
    let mut map = BTreeMap::new();
    map.insert(RebindableAction::MoveUp, GamepadButtonToken::DPadUp);
    map.insert(RebindableAction::MoveDown, GamepadButtonToken::DPadDown);
    map.insert(RebindableAction::MoveLeft, GamepadButtonToken::DPadLeft);
    map.insert(RebindableAction::MoveRight, GamepadButtonToken::DPadRight);
    map.insert(RebindableAction::Confirm, GamepadButtonToken::South);
    map.insert(RebindableAction::Cancel, GamepadButtonToken::East);
    map.insert(RebindableAction::InspectBoard, GamepadButtonToken::West);
    map.insert(RebindableAction::Pass, GamepadButtonToken::North);
    map.insert(RebindableAction::OpenControls, GamepadButtonToken::Start);
    map
}

impl ControlConfig {
    /// Ensure every action has at least one binding after loading from older/partial JSON saves.
    pub fn ensure_complete(&mut self) {
        let def_kb = default_keyboard_bindings();
        for (act, keys) in def_kb {
            let entry = self.keyboard.entry(act).or_default();
            if entry.is_empty() {
                *entry = keys;
            }
        }
        let def_gp = default_gamepad_bindings();
        for (act, btn) in def_gp {
            self.gamepad.entry(act).or_insert(btn);
        }
    }

    pub fn reset_defaults(&mut self) {
        *self = Self::default();
    }

    /// Rebind the primary keyboard key for `action`, removing any conflicting key from other actions.
    pub fn rebind_keyboard(&mut self, action: RebindableAction, key: KeyToken) {
        for (&other_act, keys) in self.keyboard.iter_mut() {
            if other_act != action {
                keys.retain(|&k| k != key);
            }
        }
        let entry = self.keyboard.entry(action).or_default();
        entry.retain(|&k| k != key);
        entry.insert(0, key);
        // Keep at most 3 keys per action so displays stay tidy
        entry.truncate(3);
    }

    /// Rebind the logical gamepad button for `action`, swapping cleanly if another action held it.
    pub fn rebind_gamepad(&mut self, action: RebindableAction, btn: GamepadButtonToken) {
        let prev = self.gamepad.get(&action).copied();
        let conflict = self
            .gamepad
            .iter()
            .find(|&(&a, &b)| a != action && b == btn)
            .map(|(&a, _)| a);
        self.gamepad.insert(action, btn);
        if let (Some(other), Some(old_btn)) = (conflict, prev) {
            self.gamepad.insert(other, old_btn);
        }
    }

    pub fn primary_key_label(&self, action: RebindableAction) -> String {
        self.keyboard
            .get(&action)
            .map(|keys| {
                keys.iter()
                    .take(2)
                    .map(|k| k.label())
                    .collect::<Vec<_>>()
                    .join("/")
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "-".into())
    }

    /// First (primary) keyboard binding label for compact dynamic prompts (`[Enter]`, `[Esc]`, `[P]`).
    pub fn first_key_label(&self, action: RebindableAction) -> String {
        self.keyboard
            .get(&action)
            .and_then(|keys| keys.first())
            .map(|k| k.label())
            .unwrap_or_else(|| "-".into())
    }

    pub fn effective_gamepad_button(&self, action: RebindableAction) -> GamepadButtonToken {
        let base = self
            .gamepad
            .get(&action)
            .copied()
            .unwrap_or(GamepadButtonToken::South);
        if !self.swap_confirm_cancel {
            return base;
        }
        match action {
            RebindableAction::Confirm => self
                .gamepad
                .get(&RebindableAction::Cancel)
                .copied()
                .unwrap_or(GamepadButtonToken::East),
            RebindableAction::Cancel => self
                .gamepad
                .get(&RebindableAction::Confirm)
                .copied()
                .unwrap_or(GamepadButtonToken::South),
            _ => base,
        }
    }

    pub fn gamepad_label(&self, action: RebindableAction, detected: GamepadPromptStyle) -> String {
        let style = match self.prompt_style {
            GamepadPromptStyle::Auto => detected,
            explicit => explicit,
        };
        self.effective_gamepad_button(action).label(style).into()
    }

    /// Resolve a `KeyEvent` into a semantic gameplay `InputAction` (for Tabletop / Carnival play).
    /// Checks custom `ControlConfig.keyboard` bindings first, then digit slots `1..=9` and `h` vim-left.
    pub fn resolve_gameplay_key(
        &self,
        key: KeyEvent,
        allow_h_as_left: bool,
    ) -> Option<InputAction> {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            return None;
        }
        // Quick hand selection slots 1..=9
        if let KeyCode::Char(c) = key.code
            && ('1'..='9').contains(&c)
        {
            return Some(InputAction::SelectSlot((c as usize) - ('1' as usize)));
        }

        let token = KeyToken::from_key_code(key.code)?;

        // Check configured bindings in deterministic priority order
        for act in RebindableAction::ALL {
            if self
                .keyboard
                .get(&act)
                .is_some_and(|keys| keys.contains(&token))
            {
                return Some(act.to_input_action());
            }
        }

        // Ergonomic vim-left fallback on Tabletop (`h`, not Shift+H which returns to menu)
        if allow_h_as_left && key.code == KeyCode::Char('h') {
            return Some(InputAction::MoveLeft);
        }
        if key.code == KeyCode::Char('r') || key.code == KeyCode::Char('R') {
            return Some(InputAction::Rematch);
        }

        None
    }

    /// Resolve a `KeyEvent` inside modals & result overlays using full `ControlConfig.keyboard`
    /// bindings (honoring both default arrows/Enter/Space/Esc/Backspace/WASD and custom rebinds).
    pub fn resolve_overlay_key(&self, key: KeyEvent) -> Option<InputAction> {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            return None;
        }
        let token = KeyToken::from_key_code(key.code)?;
        for act in RebindableAction::ALL {
            if self
                .keyboard
                .get(&act)
                .is_some_and(|keys| keys.contains(&token))
            {
                return Some(act.to_input_action());
            }
        }
        None
    }

    /// Resolve a `KeyEvent` on secondary screens & lobbies:
    /// - Always maps non-letter navigation keys (`Up/Down/Left/Right/Enter/Space/Esc/Backspace/Tab/F*`)
    ///   according to `self.keyboard`.
    /// - Also maps ANY user-customized letter binding (i.e. not in `default_keyboard_bindings()[act]`)
    ///   so custom rebinds work uniformly across all 24 screens without hijacking default letter hotkeys.
    pub fn resolve_screen_nav_key(&self, key: KeyEvent) -> Option<InputAction> {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            return None;
        }
        let token = KeyToken::from_key_code(key.code)?;
        let is_non_letter = !matches!(token, KeyToken::Char(_));
        let defaults = default_keyboard_bindings();

        // Pass 1: user-customized bindings take highest priority even if bound to a letter
        for act in [
            RebindableAction::MoveUp,
            RebindableAction::MoveDown,
            RebindableAction::MoveLeft,
            RebindableAction::MoveRight,
            RebindableAction::Confirm,
            RebindableAction::Cancel,
            RebindableAction::InspectBoard,
        ] {
            if let Some(keys) = self.keyboard.get(&act)
                && keys.contains(&token)
            {
                let is_custom = defaults
                    .get(&act)
                    .is_none_or(|def_keys| !def_keys.contains(&token));
                if is_custom {
                    return Some(act.to_input_action());
                }
            }
        }

        // Pass 2: standard non-letter navigation keys (`Up/Down/Left/Right/Enter/Space/Esc/Backspace/Tab`)
        if is_non_letter {
            for act in [
                RebindableAction::MoveUp,
                RebindableAction::MoveDown,
                RebindableAction::MoveLeft,
                RebindableAction::MoveRight,
                RebindableAction::Confirm,
                RebindableAction::Cancel,
                RebindableAction::InspectBoard,
            ] {
                if self
                    .keyboard
                    .get(&act)
                    .is_some_and(|keys| keys.contains(&token))
                {
                    return Some(act.to_input_action());
                }
            }
        }
        None
    }

    /// Resolve ONLY keys that were explicitly rebound away from defaults (used before global `q/l/m/b/g`).
    pub fn resolve_custom_rebound_key(&self, key: KeyEvent) -> Option<InputAction> {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            return None;
        }
        let token = KeyToken::from_key_code(key.code)?;
        let defaults = default_keyboard_bindings();
        for act in RebindableAction::ALL {
            if let Some(keys) = self.keyboard.get(&act)
                && keys.contains(&token)
                && defaults
                    .get(&act)
                    .is_none_or(|def_keys| !def_keys.contains(&token))
            {
                return Some(act.to_input_action());
            }
        }
        None
    }

    /// Check whether `key` triggers `OpenControls` (defaults to `k` / `K` / `F1`).
    pub fn is_open_controls_key(&self, key: KeyEvent) -> bool {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            return false;
        }
        let Some(token) = KeyToken::from_key_code(key.code) else {
            return false;
        };
        self.keyboard
            .get(&RebindableAction::OpenControls)
            .is_some_and(|keys| keys.contains(&token))
    }

    /// Resolve a logical gamepad button into a semantic `InputAction`, honoring `swap_confirm_cancel`.
    pub fn resolve_gamepad_button(&self, btn: GamepadButtonToken) -> Option<InputAction> {
        // Check Confirm/Cancel first with swap honored
        if self.effective_gamepad_button(RebindableAction::Confirm) == btn {
            return Some(InputAction::Confirm);
        }
        if self.effective_gamepad_button(RebindableAction::Cancel) == btn {
            return Some(InputAction::Cancel);
        }
        for act in RebindableAction::ALL {
            if matches!(act, RebindableAction::Confirm | RebindableAction::Cancel) {
                continue;
            }
            if self.effective_gamepad_button(act) == btn {
                return Some(act.to_input_action());
            }
        }
        if btn == GamepadButtonToken::LeftBumper {
            return Some(InputAction::PrevTab);
        }
        if btn == GamepadButtonToken::RightBumper {
            return Some(InputAction::NextTab);
        }
        None
    }
}
