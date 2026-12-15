// SPDX-License-Identifier: GPL-3.0-only
//! Modal & confirmation overlays:
//! Controls & Presentation ([K]), Pause Menu, Unified Active Deck Picker,
//! Honor Career Reset two-step confirmation, and Mako Draft Abandon confirmation.

use super::*;

impl App {
    pub fn open_honor_reset_confirm(&mut self) {
        self.honor_reset_confirm_open = true;
        // Always default focus to Cancel (0) so accidental Enter never wipes career data.
        self.honor_reset_confirm_cursor = 0;
        self.status_line = tr4(
            self.locale,
            "二次确认：请显式选择「确认重置生涯」或按 [Esc/N] 取消",
            "二次確認：請明確選擇「確認重置生涯」或按 [Esc/N] 取消",
            "Two-step guard: explicitly select Confirm Reset or press [Esc/N] to cancel",
            "最終確認：「リセット実行」を選ぶか [Esc/N] でキャンセルしてください",
        )
        .into();
    }

    pub fn confirm_reset_career_progress(&mut self) {
        self.storage.reset_career_progress();
        self.career_progress = CareerProgress::default();
        self.tournament_session = None;
        self.survival_session = None;
        self.last_match_rewards = None;
        self.last_carnival_rewards = None;
        self.honor_reset_confirm_open = false;
        self.honor_reset_confirm_cursor = 0;
        self.status_line = tr4(
            self.locale,
            "已重置生涯进度与断点存档（已严格保留 8 套自建牌组、历史回放与操控/显示设置）",
            "已重置生涯進度與斷點存檔（已嚴格保留 8 套自建牌組、歷史回放與操控/顯示設定）",
            "Career progress & active runs reset (8 custom decks, replays & controls/prefs preserved)",
            "キャリア進捗と中断データを初期化しました（自作デッキ8枠・リプレイ・設定は保持）",
        )
        .into();
    }

    pub fn open_deck_picker(&mut self) {
        self.menu_history_open = false;
        self.deck_picker_for_p2 = false;
        self.deck_picker_open = true;
        let entries = self.deck_picker_entries();
        self.deck_picker_cursor = entries
            .iter()
            .position(|&e| e == self.active_deck)
            .unwrap_or(0);
        self.status_line = tr(
            self.locale,
            "选择出战牌组（8 自建槽位 + 8 官方预设）：[↑/↓]选择 [Enter]确认 [E]编辑自建 [Esc]取消",
            "Pick Battle Deck (8 Custom + 8 Presets): [Up/Dn]Select [Enter]Equip [E]Edit [Esc]Close",
        )
        .into();
    }

    pub fn open_p2_deck_picker(&mut self) {
        self.menu_history_open = false;
        self.deck_picker_for_p2 = true;
        self.deck_picker_open = true;
        let entries = self.deck_picker_entries();
        self.deck_picker_cursor = entries.iter().position(|&e| e == self.p2_deck).unwrap_or(0);
        self.status_line = tr4(
            self.locale,
            "选择 P2 出战牌组（8 自建槽位 + 8 官方预设，免生涯锁）：[↑/↓]选择 [Enter]确认 [Esc]取消",
            "選擇 P2 出戰牌組（8 自建槽位 + 8 官方預設，免生涯鎖）：[↑/↓]選擇 [Enter]確認 [Esc]取消",
            "Pick P2 Battle Deck (8 Custom + 8 Presets, Career-exempt): [Up/Dn]Select [Enter]Equip [Esc]Close",
            "P2 使用デッキ選択（自作8枠+公式8組・ロック無し）：[↑/↓]選択 [Enter]決定 [Esc]閉じる",
        )
        .into();
    }

    pub fn open_controls_modal(&mut self) {
        self.pause_menu_open = false;
        self.controls_open = true;
        self.controls_focus_bar = false;
        self.controls_btn_cursor = 2;
        self.controls_capture = ControlsCaptureMode::None;
        self.status_line = tr4(
            self.locale,
            "系统设置中心：[↑/↓]选行 [←/→/Enter]修改/重绑 [R]恢复默认 [Esc/K]保存并关闭",
            "系統設定中心：[↑/↓]選行 [←/→/Enter]修改/重綁 [R]恢復預設 [Esc/K]儲存並關閉",
            "System Settings: [Up/Dn]Row [Lt/Rt/Enter]Edit/Rebind [R]Reset [Esc/K]Save & Close",
            "システム設定：[↑/↓]選択 [←/→/Enter]変更 [R]初期化 [Esc/K]保存して閉じる",
        )
        .into();
    }

    pub fn open_draft_abandon_confirm(&mut self) {
        if self.draft_session.is_none() {
            return;
        }
        self.draft_abandon_confirm_open = true;
        self.draft_abandon_confirm_cursor = 0;
    }

    pub fn confirm_abandon_draft(&mut self) {
        self.draft_session = None;
        self.draft_abandon_confirm_open = false;
        self.draft_abandon_confirm_cursor = 0;
        self.draft_choice_cursor = 0;
        self.storage.set_active_draft(None);
        self.status_line = tr4(
            self.locale,
            "已清除当前魔晄轮抽断点存档，随时可开启新一轮轮抽",
            "已清除當前魔晄輪抽斷點存檔，隨時可開啟新一輪輪抽",
            "Cleared active Mako Draft checkpoint; ready for a fresh run",
            "進行中のドラフトデータを消去しました。新規開始できます",
        )
        .into();
    }

    pub(super) fn on_controls_modal_key(&mut self, key: KeyEvent) {
        if let ControlsCaptureMode::WaitingInput(act) = self.controls_capture {
            if key.code == KeyCode::Esc {
                self.controls_capture = ControlsCaptureMode::None;
                return;
            }
            if let Some(tok) = KeyToken::from_key_code(key.code) {
                self.controls.rebind_keyboard(act, tok);
                self.storage.set_controls(self.controls.clone());
                self.controls_capture = ControlsCaptureMode::None;
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "已重绑键盘按键：{} → [{}]",
                        act.label(self.locale),
                        tok.label()
                    ),
                    Locale::ZhTw => format!(
                        "已重綁鍵盤按鍵：{} → [{}]",
                        act.label(self.locale),
                        tok.label()
                    ),
                    Locale::En => {
                        format!("Rebound key {}: [{}]", act.label(self.locale), tok.label())
                    }
                    Locale::Ja => {
                        format!(
                            "キー設定変更：{} → [{}]",
                            act.label(self.locale),
                            tok.label()
                        )
                    }
                };
            }
            return;
        }

        if let Some(action) = self.controls.resolve_overlay_key(key) {
            self.on_controls_modal_action(action);
            return;
        }

        match key.code {
            KeyCode::Esc
            | KeyCode::Backspace
            | KeyCode::Char('k')
            | KeyCode::Char('K')
            | KeyCode::F(1) => {
                self.controls_open = false;
                self.storage.set_controls(self.controls.clone());
            }
            KeyCode::Char('r') | KeyCode::Char('R') => {
                self.controls.reset_defaults();
                self.storage.set_controls(self.controls.clone());
                self.status_line = tr(
                    self.locale,
                    "已一键恢复默认键鼠/手柄映射与标准演出速度！",
                    "Reset all controls & animation speed to defaults!",
                )
                .into();
            }
            KeyCode::Char('t') | KeyCode::Char('T') => {
                self.cycle_theme_next();
            }
            _ => {}
        }
    }

    pub(super) fn execute_controls_footer_button(&mut self, idx: usize) {
        match idx.min(2) {
            0 => {
                self.controls.reset_defaults();
                self.storage.set_controls(self.controls.clone());
                self.status_line = tr4(
                    self.locale,
                    "已一键恢复默认键鼠/手柄映射与标准演出速度！",
                    "已一鍵恢復預設鍵鼠/手把映射與標準演出速度！",
                    "Reset all controls & animation speed to defaults!",
                    "操作・演出設定を初期状態に戻しました！",
                )
                .into();
            }
            1 => {
                self.controls_open = false;
                self.controls_focus_bar = false;
                self.controls_capture = ControlsCaptureMode::None;
                self.open_honor_reset_confirm();
            }
            _ => {
                self.controls_open = false;
                self.controls_focus_bar = false;
                self.controls_capture = ControlsCaptureMode::None;
                self.storage.set_controls(self.controls.clone());
            }
        }
    }

    pub(super) fn on_controls_modal_action(&mut self, action: InputAction) {
        if self.controls_focus_bar {
            match action {
                InputAction::Cancel | InputAction::OpenControls => {
                    self.controls_open = false;
                    self.controls_focus_bar = false;
                    self.controls_capture = ControlsCaptureMode::None;
                    self.storage.set_controls(self.controls.clone());
                }
                InputAction::MoveUp => {
                    self.controls_focus_bar = false;
                    self.controls_cursor = CONTROLS_MODAL_ROWS - 1;
                }
                InputAction::MoveDown => {
                    self.controls_focus_bar = false;
                    self.controls_cursor = 0;
                }
                InputAction::MoveLeft => {
                    self.controls_btn_cursor =
                        crate::widgets::button_bar::step_prev(self.controls_btn_cursor, 3);
                }
                InputAction::MoveRight => {
                    self.controls_btn_cursor =
                        crate::widgets::button_bar::step_next(self.controls_btn_cursor, 3);
                }
                InputAction::InspectBoard => {
                    self.controls_focus_bar = false;
                }
                InputAction::Confirm => {
                    let idx = self.controls_btn_cursor;
                    self.execute_controls_footer_button(idx);
                }
                _ => {}
            }
            return;
        }

        match action {
            InputAction::Cancel | InputAction::OpenControls => {
                self.controls_open = false;
                self.controls_focus_bar = false;
                self.controls_capture = ControlsCaptureMode::None;
                self.storage.set_controls(self.controls.clone());
            }
            InputAction::InspectBoard => {
                self.controls_focus_bar = true;
            }
            InputAction::MoveUp => {
                if self.controls_cursor == 0 {
                    self.controls_focus_bar = true;
                } else {
                    self.controls_cursor -= 1;
                }
            }
            InputAction::MoveDown => {
                if self.controls_cursor + 1 >= CONTROLS_MODAL_ROWS {
                    self.controls_focus_bar = true;
                } else {
                    self.controls_cursor += 1;
                }
            }
            InputAction::MoveLeft => match self.controls_cursor {
                CONTROLS_MODAL_LOCALE_ROW => {
                    let idx = Locale::ALL
                        .iter()
                        .position(|&l| l == self.locale)
                        .unwrap_or(0);
                    let prev = Locale::ALL[(idx + Locale::ALL.len() - 1) % Locale::ALL.len()];
                    self.locale = prev;
                    self.storage.set_locale(prev);
                }
                CONTROLS_MODAL_THEME_ROW => {
                    self.cycle_theme_prev();
                }
                CONTROLS_MODAL_GRAPHICS_ROW => {
                    self.toggle_graphics();
                }
                CONTROLS_MODAL_BACKDROP_ROW => {
                    self.toggle_backdrop();
                }
                CONTROLS_MODAL_ANIM_ROW => {
                    self.controls.anim_speed = self.controls.anim_speed.prev();
                    self.storage.set_controls(self.controls.clone());
                }
                CONTROLS_MODAL_PROMPT_ROW => {
                    self.controls.prompt_style = self.controls.prompt_style.next();
                    self.storage.set_controls(self.controls.clone());
                }
                CONTROLS_MODAL_SWAP_ROW => {
                    self.controls.swap_confirm_cancel = !self.controls.swap_confirm_cancel;
                    self.storage.set_controls(self.controls.clone());
                }
                _ => {}
            },
            InputAction::MoveRight | InputAction::Confirm => match self.controls_cursor {
                CONTROLS_MODAL_LOCALE_ROW => {
                    self.toggle_locale();
                }
                CONTROLS_MODAL_THEME_ROW => {
                    self.cycle_theme_next();
                }
                CONTROLS_MODAL_GRAPHICS_ROW => {
                    self.toggle_graphics();
                }
                CONTROLS_MODAL_BACKDROP_ROW => {
                    self.toggle_backdrop();
                }
                CONTROLS_MODAL_ANIM_ROW => {
                    self.controls.anim_speed = self.controls.anim_speed.next();
                    self.storage.set_controls(self.controls.clone());
                }
                CONTROLS_MODAL_PROMPT_ROW => {
                    self.controls.prompt_style = self.controls.prompt_style.next();
                    self.storage.set_controls(self.controls.clone());
                }
                CONTROLS_MODAL_SWAP_ROW => {
                    self.controls.swap_confirm_cancel = !self.controls.swap_confirm_cancel;
                    self.storage.set_controls(self.controls.clone());
                }
                n if (CONTROLS_MODAL_REBIND_START..CONTROLS_MODAL_ROWS).contains(&n)
                    && action == InputAction::Confirm =>
                {
                    let target = RebindableAction::ALL[n - CONTROLS_MODAL_REBIND_START];
                    self.controls_capture = ControlsCaptureMode::WaitingInput(target);
                    self.status_line = match self.locale {
                        Locale::ZhCn => format!(
                            "请按下「{}」的新键盘键或手柄按键（Esc 取消）...",
                            target.label(self.locale)
                        ),
                        Locale::ZhTw => format!(
                            "請按下「{}」的新鍵盤鍵或手把按鍵（Esc 取消）...",
                            target.label(self.locale)
                        ),
                        Locale::En => format!(
                            "Press new keyboard key or gamepad button for {} (Esc cancel)...",
                            target.label(self.locale)
                        ),
                        Locale::Ja => format!(
                            "「{}」に割り当てるキー/ボタンを押してください（Esc取消）...",
                            target.label(self.locale)
                        ),
                    };
                }
                _ => {}
            },
            _ => {}
        }
    }

    pub(super) fn on_pause_menu_key(&mut self, key: KeyEvent) {
        if let Some(action) = self.controls.resolve_overlay_key(key) {
            self.on_pause_menu_action(action);
            return;
        }
        match key.code {
            KeyCode::Esc | KeyCode::Backspace => {
                self.pause_menu_open = false;
            }
            KeyCode::Char('k') | KeyCode::Char('K') => {
                self.open_controls_modal();
            }
            _ => {}
        }
    }

    pub(super) fn on_pause_menu_action(&mut self, action: InputAction) {
        let len = PauseMenuOption::ALL.len();
        match action {
            InputAction::Cancel => {
                self.pause_menu_open = false;
            }
            InputAction::OpenControls => {
                self.pause_menu_open = false;
                self.open_controls_modal();
            }
            InputAction::MoveUp | InputAction::MoveLeft => {
                self.pause_menu_cursor = (self.pause_menu_cursor + len - 1) % len;
            }
            InputAction::MoveDown | InputAction::MoveRight => {
                self.pause_menu_cursor = (self.pause_menu_cursor + 1) % len;
            }
            InputAction::Confirm => {
                let opt = PauseMenuOption::ALL[self.pause_menu_cursor.min(len - 1)];
                self.pause_menu_open = false;
                match opt {
                    PauseMenuOption::Resume => {}
                    PauseMenuOption::Restart => {
                        if self.screen == ScreenMode::Carnival {
                            self.carnival_retry();
                        } else {
                            self.rematch_current_kind(false);
                        }
                    }
                    PauseMenuOption::Controls => {
                        self.open_controls_modal();
                    }
                    PauseMenuOption::ReturnToMenu => {
                        if self.screen == ScreenMode::Carnival {
                            self.exit_carnival_play();
                        } else if matches!(self.match_kind, MatchKind::DailyChallenge { .. }) {
                            self.open_daily();
                        } else if matches!(self.match_kind, MatchKind::MakoDraft { .. }) {
                            self.open_draft();
                        } else if matches!(self.match_kind, MatchKind::Tournament { .. }) {
                            self.open_tournament();
                        } else if matches!(
                            self.match_kind,
                            MatchKind::GoldSaucerChallenge { .. }
                                | MatchKind::GoldSaucerSurvival { .. }
                        ) {
                            self.open_gold_saucer();
                        } else {
                            self.open_menu();
                        }
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn on_deck_picker_key(&mut self, key: KeyEvent) {
        if let Some(action) = self.controls.resolve_overlay_key(key) {
            self.on_deck_picker_action(action);
            return;
        }
        let entries = self.deck_picker_entries();
        let count = entries.len();
        if count == 0 {
            self.deck_picker_open = false;
            return;
        }
        match key.code {
            KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('d') | KeyCode::Char('D') => {
                self.deck_picker_open = false;
                self.deck_picker_for_p2 = false;
            }
            KeyCode::Char('e') | KeyCode::Char('E') => {
                let target = entries[self.deck_picker_cursor.min(count - 1)];
                self.deck_picker_for_p2 = false;
                self.set_active_deck(target);
                self.edit_active_deck_in_codex();
            }
            _ => {}
        }
    }

    pub(super) fn on_deck_picker_action(&mut self, action: InputAction) {
        let entries = self.deck_picker_entries();
        let count = entries.len();
        if count == 0 {
            self.deck_picker_open = false;
            return;
        }
        match action {
            InputAction::Cancel => {
                self.deck_picker_open = false;
                self.deck_picker_for_p2 = false;
            }
            InputAction::MoveUp => {
                self.deck_picker_cursor = (self.deck_picker_cursor + count - 1) % count;
            }
            InputAction::MoveDown => {
                self.deck_picker_cursor = (self.deck_picker_cursor + 1) % count;
            }
            InputAction::MoveLeft => {
                if self.deck_picker_cursor >= CUSTOM_DECK_SLOTS {
                    self.deck_picker_cursor -= CUSTOM_DECK_SLOTS;
                }
            }
            InputAction::MoveRight | InputAction::InspectBoard => {
                if self.deck_picker_cursor < CUSTOM_DECK_SLOTS
                    && self.deck_picker_cursor + CUSTOM_DECK_SLOTS < count
                {
                    self.deck_picker_cursor += CUSTOM_DECK_SLOTS;
                } else if self.deck_picker_cursor >= CUSTOM_DECK_SLOTS {
                    self.deck_picker_cursor -= CUSTOM_DECK_SLOTS;
                }
            }
            InputAction::Confirm => {
                let target = entries[self.deck_picker_cursor.min(count - 1)];
                if self.deck_picker_for_p2 {
                    self.set_p2_deck(target);
                } else {
                    self.set_active_deck(target);
                }
                self.deck_picker_open = false;
                self.deck_picker_for_p2 = false;
            }
            _ => {}
        }
    }

    pub(super) fn on_honor_reset_confirm_key(&mut self, key: KeyEvent) {
        if let Some(action) = self.controls.resolve_overlay_key(key) {
            self.on_honor_reset_confirm_action(action);
            return;
        }
        match key.code {
            KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('n') | KeyCode::Char('N') => {
                self.on_honor_reset_confirm_action(InputAction::Cancel);
            }
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                self.confirm_reset_career_progress();
            }
            _ => {}
        }
    }

    pub(super) fn on_honor_reset_confirm_action(&mut self, action: InputAction) {
        match action {
            InputAction::Cancel => {
                self.honor_reset_confirm_open = false;
                self.honor_reset_confirm_cursor = 0;
                self.status_line = tr(
                    self.locale,
                    "已取消重置，生涯进度已保留",
                    "Reset cancelled; career progress kept",
                )
                .into();
            }
            InputAction::MoveLeft
            | InputAction::MoveRight
            | InputAction::MoveUp
            | InputAction::MoveDown
            | InputAction::InspectBoard => {
                self.honor_reset_confirm_cursor = 1 - self.honor_reset_confirm_cursor.min(1);
            }
            InputAction::Confirm => {
                if self.honor_reset_confirm_cursor == 1 {
                    self.confirm_reset_career_progress();
                } else {
                    self.honor_reset_confirm_open = false;
                    self.honor_reset_confirm_cursor = 0;
                    self.status_line = tr(
                        self.locale,
                        "已取消重置，生涯进度已保留",
                        "Reset cancelled; career progress kept",
                    )
                    .into();
                }
            }
            _ => {}
        }
    }

    pub(super) fn on_draft_abandon_confirm_key(&mut self, key: KeyEvent) {
        if let Some(action) = self.controls.resolve_overlay_key(key) {
            self.on_draft_abandon_confirm_action(action);
            return;
        }
        match key.code {
            KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('n') | KeyCode::Char('N') => {
                self.on_draft_abandon_confirm_action(InputAction::Cancel);
            }
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                self.confirm_abandon_draft();
            }
            _ => {}
        }
    }

    pub(super) fn on_draft_abandon_confirm_action(&mut self, action: InputAction) {
        match action {
            InputAction::MoveLeft
            | InputAction::MoveRight
            | InputAction::MoveUp
            | InputAction::MoveDown
            | InputAction::InspectBoard => {
                self.draft_abandon_confirm_cursor = 1 - self.draft_abandon_confirm_cursor.min(1);
            }
            InputAction::Confirm => {
                if self.draft_abandon_confirm_cursor == 1 {
                    self.confirm_abandon_draft();
                } else {
                    self.draft_abandon_confirm_open = false;
                    self.draft_abandon_confirm_cursor = 0;
                }
            }
            InputAction::Cancel => {
                self.draft_abandon_confirm_open = false;
                self.draft_abandon_confirm_cursor = 0;
            }
            _ => {}
        }
    }
}
