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
            "二次确认：请显式选择「确认重置生涯」或取消",
            "二次確認：請明確選擇「確認重置生涯」或取消",
            "Two-step guard: explicitly select Confirm Reset or Cancel",
            "最終確認：「リセット実行」またはキャンセルを選択してください",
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
        self.status_line = tr4(
            self.locale,
            "选择出战牌组（8 自建槽位 + 8 官方预设）",
            "選擇出戰牌組（8 自建槽位 + 8 官方預設）",
            "Pick Battle Deck (8 Custom Slots + 8 Official Presets)",
            "使用デッキ選択（自作8枠＋公式8種）",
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
            "选择 P2 出战牌组（8 自建槽位 + 8 官方预设 · 免生涯锁）",
            "選擇 P2 出戰牌組（8 自建槽位 + 8 官方預設 · 免生涯鎖）",
            "Pick P2 Battle Deck (8 Custom + 8 Presets · Career-exempt)",
            "P2 使用デッキ選択（自作8枠＋公式8種・ロック無し）",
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
            "系统设置中心 · 显示、主题与操控配置",
            "系統設定中心 · 顯示、主題與操控設定",
            "System Settings · Display, Theme & Controls",
            "システム設定 · 表示・テーマ・操作設定",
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
                self.status_line = tr4(
                    self.locale,
                    "已一键恢复默认键鼠/手柄映射与标准演出速度！",
                    "已一鍵恢復預設鍵鼠/手把映射與標準演出速度！",
                    "Reset all controls & animation speed to defaults!",
                    "操作・演出設定を初期状態に戻しました！",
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
                CONTROLS_MODAL_PASS_CONFIRM_ROW => {
                    self.controls.pass_confirm_enabled = !self.controls.pass_confirm_enabled;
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
                CONTROLS_MODAL_PASS_CONFIRM_ROW => {
                    self.controls.pass_confirm_enabled = !self.controls.pass_confirm_enabled;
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

    pub(super) fn on_pass_confirm_key(&mut self, key: KeyEvent) {
        if let Some(action) = self.controls.resolve_overlay_key(key) {
            self.on_pass_confirm_action(action);
            return;
        }
        match key.code {
            KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('n') | KeyCode::Char('N') => {
                self.on_pass_confirm_action(InputAction::Cancel);
            }
            KeyCode::Char('p') | KeyCode::Char('P') | KeyCode::Char('y') | KeyCode::Char('Y') => {
                self.pass_confirm_cursor = 0;
                self.on_pass_confirm_action(InputAction::Confirm);
            }
            _ => {}
        }
    }

    pub(super) fn on_pass_confirm_action(&mut self, action: InputAction) {
        match action {
            InputAction::Cancel => {
                self.pass_confirm_open = false;
                self.pass_confirm_cursor = 0;
                self.status_line = tr4(
                    self.locale,
                    "已取消过牌 · 继续出牌",
                    "已取消過牌 · 繼續出牌",
                    "PASS cancelled · Continue your turn",
                    "パスをキャンセルしました · 続けて行動してください",
                )
                .into();
            }
            InputAction::MoveLeft
            | InputAction::MoveRight
            | InputAction::MoveUp
            | InputAction::MoveDown
            | InputAction::InspectBoard => {
                self.pass_confirm_cursor = 1 - self.pass_confirm_cursor.min(1);
            }
            InputAction::Confirm => {
                let confirm_pass = self.pass_confirm_cursor == 0;
                self.pass_confirm_open = false;
                self.pass_confirm_cursor = 0;
                if confirm_pass {
                    let actor = self.active_human_player();
                    self.execute_human_pass(actor);
                } else {
                    self.status_line = tr4(
                        self.locale,
                        "已取消过牌 · 继续出牌",
                        "已取消過牌 · 繼續出牌",
                        "PASS cancelled · Continue your turn",
                        "パスをキャンセルしました · 続けて行動してください",
                    )
                    .into();
                }
            }
            _ => {}
        }
    }

    /// Whether the latest finished match yielded unclaimed new/unlocked cards eligible for the
    /// Royal Booster Pack ceremony.
    pub fn has_unclaimed_pack(&self) -> bool {
        !self.pack_ceremony_claimed
            && self
                .last_match_rewards
                .as_ref()
                .is_some_and(|r| !r.newly_unlocked.is_empty())
    }

    /// Open the Royal Booster Pack ceremony from arbitrary unlock deltas (used by rewards & tests).
    pub fn open_pack_opening_with_unlocks(
        &mut self,
        title: String,
        unlocks: &[CardUnlockDelta],
    ) -> bool {
        let Some(state) = PackOpeningState::from_unlocks(title, unlocks, self.controls.anim_speed)
        else {
            return false;
        };
        self.pack_opening = Some(state);
        self.status_line = tr4(
            self.locale,
            "★ 皇室卡包开启仪式 · 逐张翻牌或一键全翻！",
            "★ 皇室卡包開啟儀式 · 逐張翻牌或一鍵全翻！",
            "★ Royal Booster Ceremony · Flip each card or Reveal All!",
            "★ 王室パック開封儀式 · 1枚ずつ開封または一括オープン！",
        )
        .into();
        true
    }

    /// Open the Royal Booster Pack ceremony using the current match's `last_match_rewards`.
    pub fn open_pack_opening_from_rewards(&mut self) -> bool {
        let unlocks = self
            .last_match_rewards
            .as_ref()
            .map(|r| r.newly_unlocked.clone())
            .unwrap_or_default();
        if unlocks.is_empty() {
            return false;
        }
        let title = tr4(
            self.locale,
            "皇室战利品卡包",
            "皇室戰利品卡包",
            "Royal Spoils Booster Pack",
            "王室戦利品ブースターパック",
        )
        .to_string();
        self.open_pack_opening_with_unlocks(title, &unlocks)
    }

    pub fn close_pack_opening(&mut self) {
        self.pack_opening = None;
        self.pack_ceremony_claimed = true;
        if self.finished_cursor >= 3 {
            self.finished_cursor = 0;
        }
        self.status_line = tr4(
            self.locale,
            "★ 已收下全部战利品卡牌并入库图鉴！",
            "★ 已收下全部戰利品卡牌並入庫圖鑑！",
            "★ Spoils collected into your Card Codex!",
            "★ 戦利品カードをすべて図鑑へ収録しました！",
        )
        .into();
    }

    pub(super) fn execute_pack_bar_button(&mut self, idx: usize) {
        let speed = self.controls.anim_speed;
        match idx.min(2) {
            0 => {
                if let Some(ref mut pack) = self.pack_opening
                    && !pack.flip_current(speed)
                    && pack.all_revealed()
                {
                    self.close_pack_opening();
                }
            }
            1 => {
                if let Some(ref mut pack) = self.pack_opening {
                    pack.reveal_all(speed);
                }
            }
            _ => {
                let needs_reveal = self
                    .pack_opening
                    .as_ref()
                    .is_some_and(|p| !p.all_revealed());
                if needs_reveal && let Some(ref mut pack) = self.pack_opening {
                    pack.reveal_all(speed);
                }
                self.close_pack_opening();
            }
        }
    }

    pub(super) fn on_pack_opening_key(&mut self, key: KeyEvent) {
        if let Some(action) = self.controls.resolve_overlay_key(key) {
            self.on_pack_opening_action(action);
            return;
        }
        match key.code {
            KeyCode::Left => self.on_pack_opening_action(InputAction::MoveLeft),
            KeyCode::Right => self.on_pack_opening_action(InputAction::MoveRight),
            KeyCode::Up => self.on_pack_opening_action(InputAction::MoveUp),
            KeyCode::Down => self.on_pack_opening_action(InputAction::MoveDown),
            KeyCode::Tab => self.on_pack_opening_action(InputAction::InspectBoard),
            KeyCode::Char('[') => self.on_pack_opening_action(InputAction::PrevTab),
            KeyCode::Char(']') => self.on_pack_opening_action(InputAction::NextTab),
            KeyCode::Enter | KeyCode::Char(' ') => {
                self.on_pack_opening_action(InputAction::Confirm)
            }
            KeyCode::Esc | KeyCode::Backspace => self.on_pack_opening_action(InputAction::Cancel),
            KeyCode::Char('a') | KeyCode::Char('A') => self.execute_pack_bar_button(1),
            _ => {}
        }
    }

    pub(super) fn on_pack_opening_action(&mut self, action: InputAction) {
        let speed = self.controls.anim_speed;
        let is_tearing = self.pack_opening.as_ref().is_some_and(|p| p.is_tearing());
        if is_tearing {
            if matches!(
                action,
                InputAction::Confirm | InputAction::SkipAnim | InputAction::Cancel
            ) && let Some(ref mut pack) = self.pack_opening
            {
                pack.skip_tear();
            }
            return;
        }

        let focus_bar = self.pack_opening.as_ref().is_some_and(|p| p.focus_bar);
        match action {
            InputAction::PrevTab => {
                if let Some(ref mut pack) = self.pack_opening {
                    pack.prev_page();
                    pack.focus_bar = false;
                }
            }
            InputAction::NextTab => {
                if let Some(ref mut pack) = self.pack_opening {
                    pack.next_page();
                    pack.focus_bar = false;
                }
            }
            InputAction::InspectBoard => {
                if let Some(ref mut pack) = self.pack_opening {
                    pack.focus_bar = !pack.focus_bar;
                }
            }
            InputAction::Cancel => {
                let all_open = self.pack_opening.as_ref().is_some_and(|p| p.all_revealed());
                if all_open {
                    self.close_pack_opening();
                } else if let Some(ref mut pack) = self.pack_opening {
                    pack.reveal_all(speed);
                    pack.focus_bar = true;
                    pack.btn_cursor = 2;
                }
            }
            InputAction::MoveUp => {
                if let Some(ref mut pack) = self.pack_opening {
                    pack.focus_bar = false;
                }
            }
            InputAction::MoveDown => {
                if let Some(ref mut pack) = self.pack_opening {
                    pack.focus_bar = true;
                    if pack.all_revealed() {
                        pack.btn_cursor = 2;
                    }
                }
            }
            InputAction::MoveLeft => {
                if focus_bar {
                    if let Some(ref mut pack) = self.pack_opening {
                        pack.btn_cursor = crate::widgets::button_bar::step_prev(pack.btn_cursor, 3);
                    }
                } else if let Some(ref mut pack) = self.pack_opening {
                    pack.move_card_left();
                }
            }
            InputAction::MoveRight => {
                if focus_bar {
                    if let Some(ref mut pack) = self.pack_opening {
                        pack.btn_cursor = crate::widgets::button_bar::step_next(pack.btn_cursor, 3);
                    }
                } else if let Some(ref mut pack) = self.pack_opening {
                    pack.move_card_right();
                }
            }
            InputAction::Confirm => {
                if focus_bar {
                    let btn = self
                        .pack_opening
                        .as_ref()
                        .map(|p| p.btn_cursor)
                        .unwrap_or(2);
                    self.execute_pack_bar_button(btn);
                } else if let Some(ref mut pack) = self.pack_opening
                    && !pack.flip_current(speed)
                    && pack.all_revealed()
                {
                    pack.focus_bar = true;
                    pack.btn_cursor = 2;
                }
            }
            _ => {}
        }
    }

    /// Trigger a 2.4s non-blocking in-match opponent reactive banter bubble (4 locales).
    pub fn trigger_reactive_banter(&mut self, trigger: BanterTrigger) {
        if self.is_hotseat() {
            return;
        }
        let speaker = self.active_opponent_display_name();
        let (text, aura) =
            compose_reactive_banter(self.active_opponent_npc_id.as_deref(), trigger, self.locale);
        self.battle_fx.trigger_banter(speaker, text, trigger, aura);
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

    pub fn pause_menu_options(&self) -> &'static [PauseMenuOption] {
        if self.expedition_table() {
            use PauseMenuOption::*;
            return if self.game.phase == Phase::Playing {
                &[Resume, DeckTracker, ExpeditionDeck, Controls, ReturnToMenu]
            } else {
                &[Resume, ExpeditionDeck, Controls, ReturnToMenu]
            };
        }
        if self.screen == ScreenMode::Tabletop
            && self.game.phase == Phase::Playing
            && self.hotseat_curtain.is_none()
        {
            &PauseMenuOption::WITH_TRACKER
        } else {
            &PauseMenuOption::STANDARD
        }
    }

    pub fn open_deck_tracker(&mut self) {
        if self.screen != ScreenMode::Tabletop
            || self.game.phase != Phase::Playing
            || self.hotseat_curtain.is_some()
        {
            return;
        }
        self.tabletop_multipv_open = false;
        self.tabletop_multipv_cache = None;
        self.deck_tracker_open = true;
        self.deck_tracker_scroll = 0;
        self.status_line = tr4(
            self.locale,
            "已打开己方剩余牌库抽屉（[↑/↓]滚动 · [D/Esc]关闭）",
            "已開啟己方剩餘牌庫抽屜（[↑/↓]捲動 · [D/Esc]關閉）",
            "Own Remaining Deck Tracker open ([Up/Dn] scroll · [D/Esc] close)",
            "自分の残りデッキを表示中（[↑/↓]スクロール · [D/Esc]閉じる）",
        )
        .into();
    }

    pub fn toggle_deck_tracker(&mut self) {
        if self.deck_tracker_open {
            self.deck_tracker_open = false;
            self.deck_tracker_scroll = 0;
            self.status_line = tr4(
                self.locale,
                "已收起己方剩余牌库抽屉",
                "已收起己方剩餘牌庫抽屜",
                "Closed Own Deck Tracker",
                "残りデッキ表示を閉じました",
            )
            .into();
        } else {
            self.open_deck_tracker();
        }
    }

    pub(super) fn on_deck_tracker_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('d') | KeyCode::Char('D') | KeyCode::Esc | KeyCode::Backspace => {
                self.toggle_deck_tracker();
                return;
            }
            KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('w') | KeyCode::Char('W') => {
                self.on_deck_tracker_action(InputAction::MoveUp);
                return;
            }
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('s') | KeyCode::Char('S') => {
                self.on_deck_tracker_action(InputAction::MoveDown);
                return;
            }
            KeyCode::PageUp => {
                self.deck_tracker_scroll = self.deck_tracker_scroll.saturating_sub(5);
                return;
            }
            KeyCode::PageDown => {
                let actor = self.active_human_player();
                let len = track_own_remaining_deck(&self.game, actor, self.catalog)
                    .entries
                    .len();
                self.deck_tracker_scroll =
                    (self.deck_tracker_scroll + 5).min(len.saturating_sub(1));
                return;
            }
            _ => {}
        }
        if let Some(action) = self.controls.resolve_overlay_key(key) {
            self.on_deck_tracker_action(action);
        }
    }

    pub(super) fn on_deck_tracker_action(&mut self, action: InputAction) {
        let actor = self.active_human_player();
        let max_scroll = track_own_remaining_deck(&self.game, actor, self.catalog)
            .entries
            .len()
            .saturating_sub(1);
        match action {
            InputAction::Cancel | InputAction::Confirm => {
                self.deck_tracker_open = false;
                self.deck_tracker_scroll = 0;
            }
            InputAction::MoveUp => {
                self.deck_tracker_scroll = self.deck_tracker_scroll.saturating_sub(1);
            }
            InputAction::MoveDown if self.deck_tracker_scroll < max_scroll => {
                self.deck_tracker_scroll += 1;
            }
            _ => {}
        }
    }

    pub(super) fn on_pause_menu_action(&mut self, action: InputAction) {
        let opts = self.pause_menu_options();
        let len = opts.len();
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
                let opt = opts[self.pause_menu_cursor.min(len - 1)];
                self.pause_menu_open = false;
                match opt {
                    PauseMenuOption::Resume => {}
                    PauseMenuOption::ExpeditionDeck => self.expedition.inspect = true,
                    PauseMenuOption::DeckTracker => {
                        self.open_deck_tracker();
                    }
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
                self.status_line = tr4(
                    self.locale,
                    "已取消重置，生涯进度已保留",
                    "已取消重置，生涯進度已保留",
                    "Reset cancelled; career progress kept",
                    "リセットをキャンセルしました（キャリア進捗は保持）",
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
