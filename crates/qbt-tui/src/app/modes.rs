// SPDX-License-Identifier: GPL-3.0-only
//! Secondary mode state machines & input handlers:
//! Lobby, World Tour, Shinra-8 Tournament, Gold Saucer (6+3), Card Carnival (22 puzzles),
//! Daily Challenge, Mako Draft, Puzzle Workshop, Deck Codex, Replay & AI Coach, Gallery, Honor, Tutorial.

use super::*;

impl App {
    pub fn open_title(&mut self) {
        self.screen = ScreenMode::Title;
        self.codex_input_mode = CodexInputMode::Normal;
        self.carnival_import_mode = false;
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.pause_menu_open = false;
        self.pass_confirm_open = false;
        self.deck_tracker_open = false;
        self.honor_reset_confirm_open = false;
        self.hub_focus_bar = false;
        self.hovered_title_locale = false;
        self.hovered_hub_tab = None;
        self.hovered_hub_mode_pill = false;
        self.hovered_hub_item = None;
        self.presenter.reset();
        self.status_line = tr4(
            self.locale,
            "欢迎来到女王之血 TUI · 请选择项目开始游戏",
            "歡迎來到女王之血 TUI · 請選擇項目開始遊戲",
            "Welcome to Queen's Blood TUI · Select an option to begin",
            "クイーンズ・ブラッド TUI へようこそ · メニューを選択してください",
        )
        .into();
    }

    pub fn activate_title_item(&mut self, item: TitleItem) {
        match item {
            TitleItem::Play => self.open_menu(),
            TitleItem::DecksAndCodex => {
                self.collection_return_screen = ScreenMode::Title;
                self.open_codex();
            }
            TitleItem::HonorAndStats => {
                self.honor_return_screen = ScreenMode::Title;
                self.open_honor();
            }
            TitleItem::Settings => self.open_controls_modal(),
            TitleItem::Exit => self.should_quit = true,
        }
    }

    pub(super) fn on_title_action(&mut self, action: InputAction) {
        let count = TitleItem::ALL.len();
        match action {
            InputAction::MoveUp => {
                self.title_cursor = (self.title_cursor + count - 1) % count;
            }
            InputAction::MoveDown => {
                self.title_cursor = (self.title_cursor + 1) % count;
            }
            InputAction::Confirm => {
                let item = TitleItem::ALL[self.title_cursor.min(count - 1)];
                self.activate_title_item(item);
            }
            InputAction::Cancel => {
                // On Title Screen, move focus safely to Exit (never insta-quit on accidental Esc!)
                self.title_cursor = count - 1;
            }
            InputAction::InspectBoard => {
                self.toggle_career_mode();
            }
            _ => {}
        }
    }

    pub(super) fn on_title_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Up | KeyCode::Char('w') | KeyCode::Char('W') => {
                self.on_title_action(InputAction::MoveUp);
            }
            KeyCode::Down | KeyCode::Char('s') | KeyCode::Char('S') | KeyCode::Char('j') => {
                self.on_title_action(InputAction::MoveDown);
            }
            KeyCode::Enter | KeyCode::Char(' ') => self.on_title_action(InputAction::Confirm),
            KeyCode::Esc | KeyCode::Backspace => self.on_title_action(InputAction::Cancel),
            KeyCode::Tab => self.toggle_career_mode(),
            KeyCode::Char('t') | KeyCode::Char('T') => self.cycle_theme_next(),
            KeyCode::Char(c) if ('1'..='5').contains(&c) => {
                let idx = (c as usize) - ('1' as usize);
                self.title_cursor = idx;
                self.activate_title_item(TitleItem::ALL[idx]);
            }
            _ => {}
        }
    }

    pub fn open_menu(&mut self) {
        self.screen = ScreenMode::Menu;
        self.codex_input_mode = CodexInputMode::Normal;
        self.carnival_import_mode = false;
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.pause_menu_open = false;
        self.pass_confirm_open = false;
        self.deck_tracker_open = false;
        self.honor_reset_confirm_open = false;
        self.hub_focus_bar = false;
        self.hovered_hub_tab = None;
        self.hovered_hub_mode_pill = false;
        self.hovered_hub_item = None;
        self.presenter.reset();
        self.sync_menu_cursor_from_hub();
        self.status_line = tr4(
            self.locale,
            "模式大厅 · 选择玩法进入",
            "模式大廳 · 選擇玩法進入",
            "Play Hub · Select a mode",
            "プレイハブ · モードを選択",
        )
        .into();
    }

    pub fn select_hub_item(&mut self, target: MenuItem) {
        for cat in HubCategory::ALL {
            if let Some(pos) = cat.items().iter().position(|&m| m == target) {
                self.hub_category = cat;
                self.hub_cursors[cat.index()] = pos;
                self.hub_focus_bar = false;
                self.sync_menu_cursor_from_hub();
                return;
            }
        }
        if let Some(idx) = MenuItem::ALL.iter().position(|&m| m == target) {
            self.menu_cursor = idx;
        }
    }

    pub(super) fn sync_menu_cursor_from_hub(&mut self) {
        let items = self.hub_category.items();
        let pos = self.hub_cursors[self.hub_category.index()].min(items.len().saturating_sub(1));
        self.hub_cursors[self.hub_category.index()] = pos;
        let item = items[pos];
        if let Some(idx) = MenuItem::ALL.iter().position(|&m| m == item) {
            self.menu_cursor = idx;
        }
    }

    pub fn open_honor(&mut self) {
        if self.screen != ScreenMode::Honor {
            self.prev_screen = self.screen;
            self.honor_return_screen = if self.screen == ScreenMode::Title {
                ScreenMode::Title
            } else {
                ScreenMode::Menu
            };
        }
        self.screen = ScreenMode::Honor;
        self.honor_reset_confirm_open = false;
        self.honor_reset_confirm_cursor = 0;
        self.status_line = tr4(
            self.locale,
            "荣誉战绩室 · 战血段位与全模式勋章",
            "榮譽戰績室 · 戰血段位與全模式勳章",
            "Honor & Stats Hall · Blood Rank & Medals",
            "戦績・栄誉室 · 段位と全モード勲章",
        )
        .into();
    }

    pub(super) fn exit_honor_screen(&mut self) {
        if self.honor_return_screen == ScreenMode::Title {
            self.open_title();
        } else {
            self.open_menu();
        }
    }

    pub(super) fn exit_collection_screen(&mut self) {
        if self.collection_return_screen == ScreenMode::Title {
            self.open_title();
        } else {
            self.open_menu();
        }
    }

    pub fn current_menu_item(&self) -> MenuItem {
        let items = self.hub_category.items();
        let pos = self.hub_cursors[self.hub_category.index()].min(items.len().saturating_sub(1));
        items[pos]
    }

    pub fn activate_menu_item(&mut self, item: MenuItem) {
        self.select_hub_item(item);
        match item {
            MenuItem::WorldTour => self.open_tour(),
            MenuItem::Tournament => self.open_tournament(),
            MenuItem::GoldSaucer => self.open_gold_saucer(),
            MenuItem::CardCarnival => self.open_carnival(),
            MenuItem::FreeBattle => self.start_active_deck_match(true),
            MenuItem::DeckCodex => self.open_codex(),
            MenuItem::ReplayHistory => self.open_menu_history(),
            MenuItem::PixelGallery => self.open_gallery(),
            MenuItem::Honor => self.open_honor(),
            MenuItem::Controls => self.open_controls_modal(),
            MenuItem::DailyChallenge => self.open_daily(),
            MenuItem::MakoDraft => self.open_draft(),
            MenuItem::Expedition => self.open_expedition(),
            MenuItem::PuzzleWorkshop => self.open_workshop(),
            MenuItem::KalmTutorial => self.open_tutorial(),
        }
    }

    /// Open the Kalm Town 5-lesson syllabus & briefing view (`TutorialView::Select`), focusing
    /// the first uncompleted lesson (or Lesson 1 if all 5 are already cleared).
    pub fn open_tutorial(&mut self) {
        let first_uncompleted = (0..TUTORIAL_LESSON_COUNT)
            .find(|&idx| !self.storage.is_tutorial_lesson_completed(idx))
            .unwrap_or(0);
        self.tutorial_view = TutorialView::Select;
        self.tutorial_select_cursor = first_uncompleted;
        self.tutorial_select_focus_bar = false;
        self.tutorial_select_btn_cursor = 0;
        self.tutorial_play = Some(TutorialPlayState::new(first_uncompleted, self.catalog));
        self.screen = ScreenMode::Tutorial;
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.pause_menu_open = false;
        let done_n = self.storage.tutorial_completed_count();
        self.status_line = match self.locale {
            Locale::ZhCn => format!("卡姆新手教学 · 已掌握 {done_n}/{TUTORIAL_LESSON_COUNT} 课"),
            Locale::ZhTw => format!("卡姆新手教學 · 已掌握 {done_n}/{TUTORIAL_LESSON_COUNT} 課"),
            Locale::En => {
                format!("Kalm Official Tutorial · {done_n}/{TUTORIAL_LESSON_COUNT} Cleared")
            }
            Locale::Ja => {
                format!("カーム公式チュートリアル · {done_n}/{TUTORIAL_LESSON_COUNT} 課修了")
            }
        };
    }

    pub fn open_tutorial_lesson(&mut self, lesson_index: usize) {
        let idx = lesson_index.min(TUTORIAL_LESSON_COUNT - 1);
        let play = TutorialPlayState::new(idx, self.catalog);
        let status = if let Some(step) = play.session.current_step() {
            step.instruction(self.locale).to_string()
        } else {
            play.session.lesson().title(self.locale).to_string()
        };
        self.tutorial_view = TutorialView::Play;
        self.tutorial_select_cursor = idx;
        self.tutorial_select_focus_bar = false;
        self.tutorial_play = Some(play);
        self.screen = ScreenMode::Tutorial;
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.pause_menu_open = false;
        self.status_line = status;
    }

    pub fn tutorial_retry_lesson(&mut self) {
        if let Some(ref mut play) = self.tutorial_play {
            play.session.retry_lesson_with_catalog(self.catalog);
            play.last_hint = None;
            play.last_outcome = None;
            play.sync_cursor_to_step();
            self.status_line = if let Some(step) = play.session.current_step() {
                step.instruction(self.locale).to_string()
            } else {
                tr4(
                    self.locale,
                    "已重开本课教学",
                    "已重開本課教學",
                    "Restarted current tutorial lesson",
                    "現在のレッスンをやり直しました",
                )
                .into()
            };
        }
    }

    pub fn tutorial_lock_hand_slot(&mut self, idx: usize) {
        let Some(ref mut play) = self.tutorial_play else {
            return;
        };
        if play.session.is_lesson_complete() {
            return;
        }
        let hand_len = play.session.game().hands[0].len();
        if idx >= hand_len {
            return;
        }
        play.hand_cursor = idx;
        play.selected_hand = Some(idx);
        play.play_state = PlayInputState::PlaceCard;
        play.last_hint = None;

        // If this card matches the guided step, gently focus the highlighted target cell;
        // otherwise snap to nearest legal cell just like Tabletop.
        let target_snap = play
            .session
            .current_step()
            .filter(|s| s.highlight_hand_index == Some(idx))
            .and_then(|s| s.highlight_cell);
        if let Some((r, c)) = target_snap {
            play.board_row = r;
            play.board_col = c;
        } else {
            let (sr, sc) = snap_board_cursor_to_legal(
                play.session.game(),
                self.catalog,
                Player::P1,
                idx,
                play.board_row,
                play.board_col,
            );
            play.board_row = sr;
            play.board_col = sc;
        }
        if let Some(&cid) = play.session.game().hands[0].get(idx) {
            let cname = self.card_name(cid);
            self.status_line = match self.locale {
                Locale::ZhCn => format!("已锁定手牌 {0}「{cname}」· 请移至 ★目标格落牌", idx + 1),
                Locale::ZhTw => format!("已鎖定手牌 {0}「{cname}」· 請移至 ★目標格落牌", idx + 1),
                Locale::En => format!("Locked card {0} \"{cname}\" · Aim ★HERE to place", idx + 1),
                Locale::Ja => format!("手札 {0}「{cname}」選択中 · ★目標マスへ配置", idx + 1),
            };
        }
    }

    pub fn tutorial_submit_action(&mut self, action: TutorialExpectedAction) {
        let Some(ref mut play) = self.tutorial_play else {
            return;
        };
        match play
            .session
            .submit_action_with_catalog(action, self.catalog)
        {
            Ok(outcome) => {
                play.last_hint = None;
                play.last_outcome = Some(outcome.clone());
                play.sync_cursor_to_step();

                let lesson_idx = outcome.lesson_index;
                if outcome.lesson_completed {
                    play.complete_cursor = 0;
                    self.storage.mark_tutorial_lesson_completed(lesson_idx);
                    self.status_line = if self.storage.is_tutorial_all_completed()
                        && lesson_idx + 1 >= TUTORIAL_LESSON_COUNT
                    {
                        tr4(
                            self.locale,
                            "★ 卡姆新手教学 5/5 全部毕业！已可挑战世界巡回·卡姆首战宁宁",
                            "★ 卡姆新手教學 5/5 全部畢業！已可挑戰世界巡迴·卡姆首戰寧寧",
                            "★ Kalm Tutorial 5/5 Graduated! Ready to challenge Nene in World Tour",
                            "★ カーム公式チュートリアル 5/5 完了！ワールドツアー初戦・ネネへ挑戦可能",
                        )
                        .into()
                    } else {
                        match self.locale {
                            Locale::ZhCn => format!(
                                "★ 第 {}/{} 课通关！{}",
                                lesson_idx + 1,
                                TUTORIAL_LESSON_COUNT,
                                outcome.takeaway(self.locale)
                            ),
                            Locale::ZhTw => format!(
                                "★ 第 {}/{} 課通關！{}",
                                lesson_idx + 1,
                                TUTORIAL_LESSON_COUNT,
                                outcome.takeaway(self.locale)
                            ),
                            Locale::En => format!(
                                "★ Lesson {}/{} cleared! {}",
                                lesson_idx + 1,
                                TUTORIAL_LESSON_COUNT,
                                outcome.takeaway(self.locale)
                            ),
                            Locale::Ja => format!(
                                "★ 第 {}/{} 課クリア！{}",
                                lesson_idx + 1,
                                TUTORIAL_LESSON_COUNT,
                                outcome.takeaway(self.locale)
                            ),
                        }
                    };
                } else {
                    self.status_line = format!("✓ {}", outcome.takeaway(self.locale));
                }
            }
            Err(hint) => {
                let msg = hint.message(self.locale).to_string();
                play.last_hint = Some(hint);
                self.status_line = format!(
                    "{}{msg}",
                    tr4(
                        self.locale,
                        "★ 引导提示：",
                        "★ 引導提示：",
                        "★ Hint: ",
                        "★ ヒント："
                    )
                );
            }
        }
    }

    pub fn tutorial_advance_or_challenge_nene(&mut self) {
        let Some(lesson_idx) = self
            .tutorial_play
            .as_ref()
            .map(|p| p.session.lesson_index())
        else {
            return;
        };
        if lesson_idx + 1 < TUTORIAL_LESSON_COUNT {
            self.open_tutorial_lesson(lesson_idx + 1);
            return;
        }
        // Graduated Lesson 5 -> jump straight to World Tour Kalm opener vs Nene!
        self.tour_region_idx = 0; // Kalm region tab
        if let Some(pos) = self
            .tour_filtered_indices()
            .iter()
            .position(|&i| tour_entry(i).is_some_and(|e| e.npc_id() == "nene"))
        {
            self.tour_cursor = pos;
        }
        if self.validate_active_deck_for_battle().is_ok() {
            self.start_tour_match("nene", true);
        } else {
            self.open_tour();
            self.tour_region_idx = 0;
            if let Some(pos) = self
                .tour_filtered_indices()
                .iter()
                .position(|&i| tour_entry(i).is_some_and(|e| e.npc_id() == "nene"))
            {
                self.tour_cursor = pos;
            }
        }
    }

    pub fn current_codex_slot(&self) -> &NamedDeck {
        let idx = self
            .codex_slot
            .min(self.custom_decks.len().saturating_sub(1));
        &self.custom_decks[idx]
    }

    pub fn current_codex_deck(&self) -> &[CardId] {
        &self.current_codex_slot().cards
    }

    pub fn current_codex_deck_name(&self) -> &str {
        &self.current_codex_slot().name
    }

    pub fn select_codex_slot(&mut self, slot: usize) {
        let clamped = slot.min(CUSTOM_DECK_SLOTS - 1);
        self.codex_slot = clamped;
        self.codex_deck_cursor = 0;
        self.clamp_codex_cursors();
        let name = self.custom_decks[clamped].name.clone();
        let len = self.custom_decks[clamped].cards.len();
        self.status_line = match self.locale {
            Locale::ZhCn => format!("自建槽位 {}「{name}」({len}/{DECK_SIZE} 张)", clamped + 1),
            Locale::ZhTw => format!("自建槽位 {}「{name}」({len}/{DECK_SIZE} 張)", clamped + 1),
            Locale::En => format!("Custom Slot {} \"{name}\" ({len}/{DECK_SIZE})", clamped + 1),
            Locale::Ja => format!("自作枠 {}「{name}」({len}/{DECK_SIZE}枚)", clamped + 1),
        };
    }

    pub fn start_codex_rename(&mut self) {
        self.codex_rename_buf = self.current_codex_deck_name().to_string();
        self.codex_input_mode = CodexInputMode::RenameDeck;
        self.status_line = tr4(
            self.locale,
            "重命名当前自建槽位：输入新名称后按 [Enter] 保存，[Esc] 取消",
            "重新命名目前自建槽位：輸入新名稱後按 [Enter] 儲存，[Esc] 取消",
            "Rename custom deck slot: type name and press [Enter] to save, [Esc] cancel",
            "デッキ枠の名前を変更：入力後 [Enter] で保存、[Esc] でキャンセル",
        )
        .into();
    }

    pub fn commit_codex_rename(&mut self) {
        let slot = self.codex_slot.min(CUSTOM_DECK_SLOTS - 1);
        let trimmed: String = self
            .codex_rename_buf
            .trim()
            .chars()
            .take(MAX_DECK_NAME_CHARS)
            .collect();
        let final_name = if trimmed.is_empty() {
            format!("自建牌组 {}", slot + 1)
        } else {
            trimmed
        };
        self.custom_decks[slot].name = final_name.clone();
        self.storage
            .rename_custom_deck_slot(slot, final_name.clone());
        self.codex_rename_buf.clear();
        self.codex_input_mode = CodexInputMode::Normal;
        self.status_line = match self.locale {
            Locale::ZhCn => format!("槽位 {} 已重命名为「{final_name}」", slot + 1),
            Locale::ZhTw => format!("槽位 {} 已重新命名為「{final_name}」", slot + 1),
            Locale::En => format!("Slot {} renamed to \"{final_name}\"", slot + 1),
            Locale::Ja => format!("枠 {} の名前を「{final_name}」に変更しました", slot + 1),
        };
    }

    pub fn codex_copy_next_preset(&mut self) {
        let presets = self.catalog.presets();
        if presets.is_empty() {
            return;
        }
        let p_idx = self.codex_preset_copy_idx % presets.len();
        self.codex_preset_copy_idx = (p_idx + 1) % presets.len();
        let preset_cards = presets[p_idx].cards.clone();
        let preset_name_zh = presets[p_idx].name.clone();
        let preset_id = presets[p_idx].id.clone();

        let slot = self.codex_slot.min(CUSTOM_DECK_SLOTS - 1);
        self.custom_decks[slot].cards = preset_cards.clone();
        self.storage.set_custom_deck_slot(slot, preset_cards);
        self.clamp_codex_cursors();
        self.status_line = match self.locale {
            Locale::ZhCn => format!(
                "已将官方预设「{preset_name_zh}」复制到槽位 {}「{}」",
                slot + 1,
                self.custom_decks[slot].name
            ),
            Locale::ZhTw => format!(
                "已將官方預設「{preset_name_zh}」複製到槽位 {}「{}」",
                slot + 1,
                self.custom_decks[slot].name
            ),
            Locale::En => format!(
                "Copied official preset \"{preset_id}\" into Slot {} \"{}\"",
                slot + 1,
                self.custom_decks[slot].name
            ),
            Locale::Ja => format!(
                "公式プリセット「{preset_id}」を枠 {}「{}」にコピーしました",
                slot + 1,
                self.custom_decks[slot].name
            ),
        };
    }

    /// `[E]` Edit active battle deck in Codex Workshop.
    /// If a Custom slot is active, jumps straight to it; if an Official Preset is active,
    /// copies it into the first empty custom slot (or current codex slot) and equips it.
    pub fn edit_active_deck_in_codex(&mut self) {
        self.deck_picker_open = false;
        match self.active_deck {
            ActiveDeckRef::Custom(slot) => {
                self.codex_slot = slot.min(CUSTOM_DECK_SLOTS - 1);
                self.open_codex();
            }
            ActiveDeckRef::Preset(p_idx) => {
                let target_slot = self
                    .custom_decks
                    .iter()
                    .position(|d| d.cards.is_empty())
                    .unwrap_or(self.codex_slot.min(CUSTOM_DECK_SLOTS - 1));
                if let Some(preset) = self.catalog.presets().get(p_idx) {
                    let cards = preset.cards.clone();
                    let default_name = format!("自建牌组 {}", target_slot + 1);
                    if self.custom_decks[target_slot].name == default_name {
                        let suggested = format!("{}·改", preset.name);
                        self.custom_decks[target_slot].name = suggested.clone();
                        self.storage.rename_custom_deck_slot(target_slot, suggested);
                    }
                    self.custom_decks[target_slot].cards = cards.clone();
                    self.storage.set_custom_deck_slot(target_slot, cards);
                }
                self.codex_slot = target_slot;
                self.set_active_deck(ActiveDeckRef::Custom(target_slot));
                self.open_codex();
            }
        }
    }

    pub fn open_tournament(&mut self) {
        if self.screen != ScreenMode::Tournament {
            self.prev_screen = self.screen;
        }
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.pause_menu_open = false;
        self.screen = ScreenMode::Tournament;
        if let Some(ref sess) = self.tournament_session {
            self.tournament_cursor = sess.current_round().saturating_sub(1);
        }
        self.status_line = tr4(
            self.locale,
            "第八神罗丸 · 游轮锦标赛 (5+1)",
            "第八神羅丸 · 遊輪錦標賽 (5+1)",
            "Shinra-8 Cruise Tournament (5+1)",
            "第八神羅丸・クルーズ大会 (5+1)",
        )
        .into();
    }

    pub fn open_gold_saucer(&mut self) {
        if self.screen != ScreenMode::GoldSaucer {
            self.prev_screen = self.screen;
        }
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.pause_menu_open = false;
        self.screen = ScreenMode::GoldSaucer;
        self.status_line = tr4(
            self.locale,
            "金碟游乐场 · 6 特殊挑战 & 3 生存连战",
            "金碟遊樂場 · 6 特殊挑戰 & 3 生存連戰",
            "Gold Saucer · 6 Challenges & 3 Survival",
            "ゴールドソーサー · 特別挑戦6種＆サバイバル3種",
        )
        .into();
    }

    pub fn open_daily(&mut self) {
        if self.screen != ScreenMode::Daily {
            self.prev_screen = self.screen;
        }
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.pause_menu_open = false;
        self.draft_abandon_confirm_open = false;
        self.screen = ScreenMode::Daily;
        self.status_line = tr4(
            self.locale,
            "每日统一种子挑战 · 全球同日同题",
            "每日統一種子挑戰 · 全球同日同題",
            "Daily Challenge · Unified Seed",
            "デイリー挑戦 · 世界共通シード",
        )
        .into();
    }

    pub fn daily_shift_date(&mut self, delta_days: i64) {
        self.daily_selected_date = shift_yyyymmdd(self.daily_selected_date, delta_days);
        self.status_line = format!(
            "{}: {}",
            tr4(
                self.locale,
                "切换每日挑战日期",
                "切換每日挑戰日期",
                "Daily date",
                "挑戦日付"
            ),
            format_daily_date(self.daily_selected_date)
        );
    }

    pub fn daily_jump_today(&mut self) {
        self.daily_selected_date = today_yyyymmdd();
        self.status_line = format!(
            "{}: {}",
            tr4(
                self.locale,
                "已返回今日挑战",
                "已返回今日挑戰",
                "Returned to today",
                "本日の挑戦へ"
            ),
            format_daily_date(self.daily_selected_date)
        );
    }

    pub fn daily_toggle_deck_mode(&mut self) {
        self.daily_use_shared_deck = !self.daily_use_shared_deck;
        self.status_line = if self.daily_use_shared_deck {
            tr4(
                self.locale,
                "已切换为：当日统一公共牌组（全球同题同序）",
                "已切換為：當日統一公共牌組（全球同題同序）",
                "Switched to: Unified Daily Shared Deck",
                "切替：本日の共通デッキ（世界同一構成）",
            )
            .into()
        } else {
            tr4(
                self.locale,
                "已切换为：当前自选练习牌组",
                "已切換為：目前自選練習牌組",
                "Switched to: Active Practice Deck",
                "切替：現在の練習デッキ",
            )
            .into()
        };
    }

    pub fn start_daily_challenge(&mut self, date_yyyymmdd: u32, use_shared_deck: bool) {
        let spec = match generate_daily_challenge(date_yyyymmdd) {
            Ok(s) => s,
            Err(err) => {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("每日挑战生成失败：{err}"),
                    Locale::ZhTw => format!("每日挑戰生成失敗：{err}"),
                    Locale::En => format!("Daily challenge error: {err}"),
                    Locale::Ja => format!("デイリー挑戦生成エラー：{err}"),
                };
                return;
            }
        };
        let custom_deck = if use_shared_deck {
            None
        } else {
            match self.validate_active_deck_structural() {
                Ok(d) => Some(d),
                Err(msg) => {
                    self.status_line = msg;
                    return;
                }
            }
        };
        match create_daily_recorded_game_with_catalog(
            &spec,
            custom_deck.as_deref(),
            Player::P1,
            RulesVersion::TurnDrawV1,
            self.catalog,
        ) {
            Ok(recorded) => {
                self.daily_selected_date = date_yyyymmdd;
                self.daily_use_shared_deck = use_shared_deck;
                self.match_kind = MatchKind::DailyChallenge {
                    date_yyyymmdd,
                    use_shared_deck,
                };
                self.match_seed = spec.seed;
                self.active_opponent_npc_id = Some(spec.opponent_npc_id.clone());
                self.active_bot_strategy = BotStrategy::parse_strict(&spec.opponent_strategy)
                    .unwrap_or(BotStrategy::Neutral);
                self.ai_difficulty = from_challenger_difficulty(spec.difficulty);
                self.match_archived = false;
                self.last_match_rewards = None;
                self.tabletop_multipv_cache = None;
                self.active_replay = Some(recorded.export_replay());
                self.game = recorded.game().clone();
                self.screen = ScreenMode::Tabletop;
                self.play_state = PlayInputState::SelectCard;
                self.pause_menu_open = false;
                self.presenter.reset();
                self.board_row = 1;
                self.board_col = 0;
                self.hand_cursor = 0;
                self.selected_hand = None;
                self.mulligan_marks = [false; OPENING_HAND_SIZE];
                self.show_finished_overlay = false;
                self.hotseat_curtain = None;
                self.hotseat_last_revealed_player = None;
                self.hotseat_mulligan_player = Player::P1;
                self.presenter
                    .start_opening_banner(self.game.turn, self.controls.anim_speed);
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "每日挑战 {}「{}」vs {} — Seed #{:08X}",
                        spec.formatted_date(),
                        spec.title(self.locale),
                        spec.opponent_name(self.locale),
                        spec.seed
                    ),
                    Locale::ZhTw => format!(
                        "每日挑戰 {}「{}」vs {} — Seed #{:08X}",
                        spec.formatted_date(),
                        spec.title(self.locale),
                        spec.opponent_name(self.locale),
                        spec.seed
                    ),
                    Locale::En => format!(
                        "Daily {} \"{}\" vs {} — Seed #{:08X}",
                        spec.formatted_date(),
                        spec.title(self.locale),
                        spec.opponent_name(self.locale),
                        spec.seed
                    ),
                    Locale::Ja => format!(
                        "デイリー {}「{}」vs {} — Seed #{:08X}",
                        spec.formatted_date(),
                        spec.title(self.locale),
                        spec.opponent_name(self.locale),
                        spec.seed
                    ),
                };
                self.drain_instant_presentation();
            }
            Err(err) => {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("启动每日挑战失败：{err}"),
                    Locale::ZhTw => format!("啟動每日挑戰失敗：{err}"),
                    Locale::En => format!("Failed to start daily challenge: {err}"),
                    Locale::Ja => format!("デイリー挑戦の開始に失敗：{err}"),
                };
            }
        }
    }

    pub fn open_draft(&mut self) {
        if self.screen != ScreenMode::Draft {
            self.prev_screen = self.screen;
        }
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.pause_menu_open = false;
        self.draft_abandon_confirm_open = false;
        self.draft_choice_cursor = self.draft_choice_cursor.min(2);
        self.screen = ScreenMode::Draft;
        self.status_line = tr4(
            self.locale,
            "魔晄轮抽竞技场 · 15 轮三选一",
            "魔晄輪抽競技場 · 15 輪三選一",
            "Mako Draft Arena · 15-Round Draft",
            "魔晄ドラフトアリーナ · 全15巡3択",
        )
        .into();
    }

    pub fn start_new_draft(&mut self) {
        self.match_seed = self.match_seed.wrapping_add(137).max(1);
        let seed = self.match_seed ^ today_yyyymmdd();
        match DraftSession::start_with_catalog(seed.max(1), self.catalog) {
            Ok(sess) => {
                self.storage.record_draft_run_started();
                self.storage.set_active_draft(Some(sess.clone()));
                self.draft_session = Some(sess);
                self.draft_choice_cursor = 0;
                self.draft_abandon_confirm_open = false;
                self.status_line = tr4(
                    self.locale,
                    "已开启新一轮魔晄轮抽 · 第 1/15 轮三选一",
                    "已開啟新一輪魔晄輪抽 · 第 1/15 輪三選一",
                    "Started Mako Draft · Pick 1/15",
                    "魔晄ドラフト開始 · 1/15 巡目",
                )
                .into();
            }
            Err(err) => {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("开启魔晄轮抽失败：{err}"),
                    Locale::ZhTw => format!("開啟魔晄輪抽失敗：{err}"),
                    Locale::En => format!("Failed to start Mako Draft: {err}"),
                    Locale::Ja => format!("魔晄ドラフト開始失敗：{err}"),
                };
            }
        }
    }

    pub fn draft_pick_choice(&mut self, choice_idx: usize) {
        let Some(sess) = self.draft_session.as_mut() else {
            return;
        };
        if sess.phase() != DraftPhase::Drafting {
            return;
        }
        match sess.pick_with_catalog(choice_idx, self.catalog, ChallengerCatalog::embedded()) {
            Ok(snap) => {
                let saved = sess.clone();
                self.storage.set_active_draft(Some(saved));
                self.draft_choice_cursor = 0;
                if snap.phase == DraftPhase::Battling {
                    self.status_line = tr4(
                        self.locale,
                        "15 张轮抽牌组构筑完毕！自动进入第 1 场连胜对局！",
                        "15 張輪抽牌組構築完畢！自動進入第 1 場連勝對局！",
                        "15-card draft deck complete! Entering Match #1!",
                        "15枚デッキ完成！第1戦へ突入します！",
                    )
                    .into();
                    self.enter_draft_tabletop();
                } else {
                    self.status_line = match self.locale {
                        Locale::ZhCn => format!(
                            "已选 {}/{} 张 — 第 {} 轮三选一",
                            snap.drafted_deck.len(),
                            snap.total_picks,
                            snap.pick_round
                        ),
                        Locale::ZhTw => format!(
                            "已選 {}/{} 張 — 第 {} 輪三選一",
                            snap.drafted_deck.len(),
                            snap.total_picks,
                            snap.pick_round
                        ),
                        Locale::En => format!(
                            "Picked {}/{} — Round {} choices ready",
                            snap.drafted_deck.len(),
                            snap.total_picks,
                            snap.pick_round
                        ),
                        Locale::Ja => format!(
                            "選択済 {}/{} — 第 {} 巡の3択",
                            snap.drafted_deck.len(),
                            snap.total_picks,
                            snap.pick_round
                        ),
                    };
                }
            }
            Err(err) => {
                self.status_line = format!("Draft pick failed: {err}");
            }
        }
    }

    pub fn draft_primary_action(&mut self) {
        let Some(snap) = self.draft_session.as_ref().map(|s| s.snapshot()) else {
            self.start_new_draft();
            return;
        };
        match snap.phase {
            DraftPhase::Drafting => self.draft_pick_choice(self.draft_choice_cursor),
            DraftPhase::Finished => self.start_new_draft(),
            DraftPhase::Battling => {
                if snap.can_start_next_match {
                    if let Some(sess) = self.draft_session.as_mut() {
                        match sess.start_next_match_with_catalog(
                            self.catalog,
                            ChallengerCatalog::embedded(),
                        ) {
                            Ok(_) => {
                                let saved = sess.clone();
                                self.storage.set_active_draft(Some(saved));
                                self.enter_draft_tabletop();
                            }
                            Err(err) => {
                                self.status_line = format!("Next draft match failed: {err}");
                            }
                        }
                    }
                } else {
                    self.enter_draft_tabletop();
                }
            }
        }
    }

    pub(super) fn enter_draft_tabletop(&mut self) {
        let Some(sess) = self.draft_session.as_ref() else {
            return;
        };
        let Some(opp) = sess.current_opponent().cloned() else {
            return;
        };
        let Some(game) = sess.game().cloned() else {
            return;
        };
        let replay = sess.recorded_game().map(|r| r.export_replay());
        self.match_kind = MatchKind::MakoDraft {
            match_index: opp.match_index,
        };
        self.match_seed = sess.seed();
        self.active_opponent_npc_id = Some(opp.npc_id.clone());
        self.active_bot_strategy =
            BotStrategy::parse_strict(&opp.strategy).unwrap_or(BotStrategy::Neutral);
        self.ai_difficulty = from_challenger_difficulty(opp.difficulty);
        self.match_archived = false;
        self.last_match_rewards = None;
        self.tabletop_multipv_cache = None;
        self.active_replay = replay;
        self.game = game;
        self.screen = ScreenMode::Tabletop;
        self.play_state = PlayInputState::SelectCard;
        self.pause_menu_open = false;
        self.presenter.reset();
        self.board_row = 1;
        self.board_col = 0;
        self.hand_cursor = 0;
        self.selected_hand = None;
        self.mulligan_marks = [false; OPENING_HAND_SIZE];
        self.show_finished_overlay = false;
        self.hotseat_curtain = None;
        self.hotseat_last_revealed_player = None;
        self.hotseat_mulligan_player = Player::P1;
        if self.game.phase == Phase::Playing {
            self.presenter
                .start_opening_banner(self.game.turn, self.controls.anim_speed);
        }
        self.status_line = match self.locale {
            Locale::ZhCn => format!(
                "魔晄轮抽 第 {} 战 vs {} ({})",
                opp.match_index,
                opp.name(self.locale),
                difficulty_label(self.ai_difficulty, self.locale)
            ),
            Locale::ZhTw => format!(
                "魔晄輪抽 第 {} 戰 vs {} ({})",
                opp.match_index,
                opp.name(self.locale),
                difficulty_label(self.ai_difficulty, self.locale)
            ),
            Locale::En => format!(
                "Mako Draft Match #{} vs {} ({})",
                opp.match_index,
                opp.name(self.locale),
                difficulty_label(self.ai_difficulty, self.locale)
            ),
            Locale::Ja => format!(
                "魔晄ドラフト 第{}戦 vs {} ({})",
                opp.match_index,
                opp.name(self.locale),
                difficulty_label(self.ai_difficulty, self.locale)
            ),
        };
        self.drain_instant_presentation();
    }

    pub fn toggle_replay_multipv(&mut self) {
        let Some(session) = self.replay_session.as_mut() else {
            return;
        };
        session.multipv_enabled = !session.multipv_enabled;
        if session.multipv_enabled {
            session.ensure_step_multipv(self.catalog, self.multipv_search_mode);
            self.status_line = tr4(
                self.locale,
                "回放 Top-5 Multi-PV 已开启（BotView 公平视角 · [S]切换启发式/IS-MCTS）",
                "回放 Top-5 Multi-PV 已開啟（BotView 公平視角 · [S]切換啟發式/IS-MCTS）",
                "Replay Top-5 Multi-PV ON (fair BotView · [S] toggle Heuristic/IS-MCTS)",
                "リプレイ Top-5 Multi-PV 有効（公正BotView · [S]で方式切替）",
            )
            .into();
        } else {
            self.status_line = tr4(
                self.locale,
                "已关闭回放 Top-5 Multi-PV 面板",
                "已關閉回放 Top-5 Multi-PV 面板",
                "Replay Top-5 Multi-PV OFF",
                "リプレイ Top-5 Multi-PV 無効",
            )
            .into();
        }
    }

    pub fn open_workshop(&mut self) {
        if self.screen != ScreenMode::Workshop {
            self.prev_screen = self.screen;
        }
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.pause_menu_open = false;
        self.carnival_return_to_workshop = false;
        self.workshop.modal = WorkshopModal::None;
        self.screen = ScreenMode::Workshop;
        self.status_line = tr4(
            self.locale,
            "可视化残局工坊 · 3×5 棋盘与 DFS 验解",
            "視覺化殘局工坊 · 3×5 棋盤與 DFS 驗解",
            "Puzzle Workshop · 3x5 Editor & DFS Solver",
            "パズル工房 · 3×5盤面編集＆DFS解析",
        )
        .into();
    }

    pub fn workshop_solve(&mut self) {
        match self
            .workshop
            .draft
            .solve_with_catalog(self.catalog, DEFAULT_PUZZLE_SOLVER_MAX_STATES)
        {
            Ok(report) => {
                self.status_line = match report.status {
                    WorkshopSolveStatus::Solved => match self.locale {
                        Locale::ZhCn => format!(
                            "DFS 求解成功！共 {} 步（探索 {} 态）",
                            report.winning_moves.as_ref().map_or(0, Vec::len),
                            report.explored_states
                        ),
                        Locale::ZhTw => format!(
                            "DFS 求解成功！共 {} 步（探索 {} 態）",
                            report.winning_moves.as_ref().map_or(0, Vec::len),
                            report.explored_states
                        ),
                        Locale::En => format!(
                            "DFS Solved in {} move(s) ({} states)",
                            report.winning_moves.as_ref().map_or(0, Vec::len),
                            report.explored_states
                        ),
                        Locale::Ja => format!(
                            "DFS 解あり：{}手（{}状態）",
                            report.winning_moves.as_ref().map_or(0, Vec::len),
                            report.explored_states
                        ),
                    },
                    WorkshopSolveStatus::Unsolvable => match self.locale {
                        Locale::ZhCn => {
                            format!(
                                "DFS 结论：当前残局无解（穷举 {} 态）",
                                report.explored_states
                            )
                        }
                        Locale::ZhTw => {
                            format!(
                                "DFS 結論：目前殘局無解（窮舉 {} 態）",
                                report.explored_states
                            )
                        }
                        Locale::En => format!(
                            "DFS Result: Unsolvable ({} states exhausted)",
                            report.explored_states
                        ),
                        Locale::Ja => {
                            format!("DFS 結果：解なし（{}状態探索）", report.explored_states)
                        }
                    },
                    WorkshopSolveStatus::BudgetExhausted => match self.locale {
                        Locale::ZhCn => format!(
                            "DFS 搜索预算耗尽（{}/{} 态），未证明有无解",
                            report.explored_states, report.max_states
                        ),
                        Locale::ZhTw => format!(
                            "DFS 搜尋預算耗盡（{}/{} 態），未證明有無解",
                            report.explored_states, report.max_states
                        ),
                        Locale::En => format!(
                            "DFS Budget Exhausted ({}/{} states)",
                            report.explored_states, report.max_states
                        ),
                        Locale::Ja => format!(
                            "DFS 探索上限到達（{}/{}状態）",
                            report.explored_states, report.max_states
                        ),
                    },
                };
                self.workshop.last_solve = Some(report);
            }
            Err(err) => {
                self.workshop.last_solve = None;
                self.status_line = format!(
                    "{}{err}",
                    tr4(
                        self.locale,
                        "无法求解：",
                        "無法求解：",
                        "Cannot solve: ",
                        "解析不可："
                    )
                );
            }
        }
    }

    /// Launch an isolated test-play `PuzzleSession` from a validated clone without mutating draft.
    pub fn workshop_test_play(&mut self) {
        match self
            .workshop
            .draft
            .validate_puzzle_with_catalog(self.catalog)
        {
            Ok(validated) => {
                let def = validated.definition().clone();
                self.carnival_return_to_workshop = true;
                self.screen = ScreenMode::Carnival;
                self.carnival_start_puzzle(def, true);
                self.status_line = tr4(
                    self.locale,
                    "残局工坊试玩中（原始草稿已保护，按 [Esc] 返回工坊继续编辑）",
                    "殘局工坊試玩中（原始草稿已保護，按 [Esc] 返回工坊繼續編輯）",
                    "Workshop Test Play (original draft preserved; [Esc] returns to editor)",
                    "パズル工房試遊中（下書きは保持されます・[Esc]で工房へ戻る）",
                )
                .into();
            }
            Err(err) => {
                self.status_line = format!(
                    "{}{err}",
                    tr4(
                        self.locale,
                        "草稿尚不可试玩：",
                        "草稿尚不可試玩：",
                        "Cannot test-play draft yet: ",
                        "まだ試遊できません："
                    )
                );
            }
        }
    }

    pub fn workshop_export_qbp1(&mut self) {
        match self
            .workshop
            .draft
            .export_qbp1_code_with_catalog(self.catalog)
        {
            Ok(code) => {
                #[cfg(not(test))]
                {
                    let osc = format_osc52_clipboard(&code);
                    let mut out = std::io::stdout();
                    let _ = out.write_all(osc.as_bytes());
                    let _ = out.flush();
                }
                #[cfg(test)]
                {
                    let _ = format_osc52_clipboard(&code);
                }
                self.last_copied_code = Some(code.clone());
                self.workshop.last_export_code = Some(code.clone());
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("已导出 QBP1- 分享码（已写入剪贴板）：{code}"),
                    Locale::ZhTw => format!("已匯出 QBP1- 分享碼（已寫入剪貼簿）：{code}"),
                    Locale::En => format!("Exported QBP1- share code (copied): {code}"),
                    Locale::Ja => format!("QBP1- コード出力済（コピー済）：{code}"),
                };
            }
            Err(err) => {
                self.workshop.last_export_code = None;
                self.status_line = format!(
                    "{}{err}",
                    tr4(
                        self.locale,
                        "无法导出 QBP1-：",
                        "無法匯出 QBP1-：",
                        "QBP1- export blocked: ",
                        "QBP1- 出力不可："
                    )
                );
            }
        }
    }

    pub fn workshop_import_qbp1(&mut self, raw: &str) {
        match WorkshopDraft::from_qbp1_code_with_catalog(raw, self.catalog) {
            Ok(draft) => {
                self.workshop.push_undo();
                let title = draft.title.clone();
                self.workshop.draft = draft;
                self.workshop.clamp_hand_cursor();
                self.status_line = match self.locale {
                    Locale::ZhCn => {
                        format!("已导入 QBP1- 草稿「{title}」（可自由编辑或 [Z] 撤销）")
                    }
                    Locale::ZhTw => {
                        format!("已匯入 QBP1- 草稿「{title}」（可自由編輯或 [Z] 復原）")
                    }
                    Locale::En => format!("Imported QBP1- draft \"{title}\" ([Z] to undo)"),
                    Locale::Ja => format!("QBP1- 下書き「{title}」を読込済（[Z]で戻す）"),
                };
            }
            Err(err) => {
                self.status_line = format!("QBP1- import failed: {err}");
            }
        }
    }

    pub fn workshop_clone_official(&mut self, official_idx: usize) {
        let puz_cat = PuzzleCatalog::embedded();
        let Some(def) = puz_cat.all().get(official_idx) else {
            return;
        };
        match WorkshopDraft::from_official_puzzle_with_catalogs(&def.id, self.locale, puz_cat) {
            Ok(draft) => {
                self.workshop.push_undo();
                let title = draft.title.clone();
                self.workshop.draft = draft;
                self.workshop.clamp_hand_cursor();
                self.status_line = match self.locale {
                    Locale::ZhCn => {
                        format!("已克隆官方残局「{title}」为独立草稿（不影响官方 22 关）")
                    }
                    Locale::ZhTw => {
                        format!("已複製官方殘局「{title}」為獨立草稿（不影響官方 22 關）")
                    }
                    Locale::En => format!("Cloned official stage \"{title}\" as editable draft"),
                    Locale::Ja => format!("公式問題「{title}」を独立下書きへ複製しました"),
                };
            }
            Err(err) => {
                self.status_line = format!("Clone failed: {err}");
            }
        }
    }

    pub fn workshop_save_slot(&mut self, slot: usize) {
        if slot >= WORKSHOP_DRAFT_SLOTS {
            return;
        }
        self.workshop.slot = slot;
        self.storage
            .save_workshop_draft_slot(slot, self.workshop.draft.clone());
        self.status_line = match self.locale {
            Locale::ZhCn => format!(
                "已保存草稿「{}」至本地槽位 #{}",
                self.workshop.draft.title,
                slot + 1
            ),
            Locale::ZhTw => format!(
                "已儲存草稿「{}」至本機槽位 #{}",
                self.workshop.draft.title,
                slot + 1
            ),
            Locale::En => format!(
                "Saved draft \"{}\" to slot #{}",
                self.workshop.draft.title,
                slot + 1
            ),
            Locale::Ja => format!(
                "下書き「{}」をスロット #{} へ保存しました",
                self.workshop.draft.title,
                slot + 1
            ),
        };
    }

    pub fn workshop_load_slot(&mut self, slot: usize) {
        if slot >= WORKSHOP_DRAFT_SLOTS {
            return;
        }
        self.workshop.slot = slot;
        if let Some(saved) = self.storage.workshop_draft_slot(slot).cloned() {
            self.workshop.push_undo();
            let title = saved.title.clone();
            self.workshop.draft = saved;
            self.workshop.clamp_hand_cursor();
            self.status_line = match self.locale {
                Locale::ZhCn => format!("已从槽位 #{} 加载草稿「{title}」", slot + 1),
                Locale::ZhTw => format!("已從槽位 #{} 載入草稿「{title}」", slot + 1),
                Locale::En => format!("Loaded draft \"{title}\" from slot #{}", slot + 1),
                Locale::Ja => format!("スロット #{} の下書き「{title}」を読み込みました", slot + 1),
            };
        } else {
            self.workshop.push_undo();
            self.workshop.draft = WorkshopDraft::new(format!("Draft {}", slot + 1));
            self.workshop.clamp_hand_cursor();
            self.status_line = match self.locale {
                Locale::ZhCn => format!("槽位 #{} 为空，已新建空白草稿", slot + 1),
                Locale::ZhTw => format!("槽位 #{} 為空，已新建空白草稿", slot + 1),
                Locale::En => format!("Slot #{} empty — created new blank draft", slot + 1),
                Locale::Ja => format!("スロット #{} は空のため新規下書きを作成", slot + 1),
            };
        }
    }

    pub(super) fn exit_carnival_play(&mut self) {
        if self.carnival_return_to_workshop {
            self.carnival_return_to_workshop = false;
            self.screen = ScreenMode::Workshop;
            self.status_line = tr4(
                self.locale,
                "已从试玩返回残局工坊（原始编辑草稿完整保留）",
                "已從試玩返回殘局工坊（原始編輯草稿完整保留）",
                "Returned to Puzzle Workshop (original draft intact)",
                "パズル工房へ戻りました（下書きはそのまま保持）",
            )
            .into();
        } else {
            self.carnival_view = CarnivalView::Select;
        }
    }

    pub fn start_new_tournament(&mut self) {
        let deck = match self.validate_active_deck_for_battle() {
            Ok(d) => d,
            Err(msg) => {
                self.status_line = msg;
                return;
            }
        };
        self.match_seed = self.match_seed.wrapping_add(37).max(1);
        match TournamentSession::start_with_catalog(&deck, self.match_seed, self.catalog) {
            Ok(sess) => {
                let saved = sess.to_saved();
                self.storage.set_active_tournament(Some(saved));
                self.tournament_cursor = 0;
                self.tournament_session = Some(sess);
                self.enter_tournament_tabletop();
            }
            Err(err) => {
                self.status_line = format!("开启锦标赛失败：{err}");
            }
        }
    }

    pub fn resume_or_advance_tournament(&mut self) {
        let Some(snap) = self.tournament_session.as_ref().map(|s| s.snapshot()) else {
            self.start_new_tournament();
            return;
        };
        if snap.can_advance {
            if let Some(sess) = self.tournament_session.as_mut() {
                match sess.advance_round_with_catalog(self.catalog) {
                    Ok(_) => {
                        let saved = sess.to_saved();
                        self.storage.set_active_tournament(Some(saved));
                        self.tournament_cursor = sess.current_round().saturating_sub(1);
                        self.enter_tournament_tabletop();
                    }
                    Err(err) => self.status_line = format!("晋级下一轮失败：{err}"),
                }
            }
        } else if snap.can_start_exhibition {
            if let Some(sess) = self.tournament_session.as_mut() {
                match sess.start_exhibition_with_catalog(self.catalog) {
                    Ok(_) => {
                        let saved = sess.to_saved();
                        self.storage.set_active_tournament(Some(saved));
                        self.tournament_cursor = sess.current_round().saturating_sub(1);
                        self.enter_tournament_tabletop();
                    }
                    Err(err) => self.status_line = format!("开启表演赛失败：{err}"),
                }
            }
        } else if snap.can_retry {
            self.tournament_retry_current();
        } else if !snap.round_settled && snap.status == TournamentStatus::InProgress {
            self.enter_tournament_tabletop();
        } else {
            self.start_new_tournament();
        }
    }

    pub fn tournament_retry_current(&mut self) {
        let Some(sess) = self.tournament_session.as_mut() else {
            return;
        };
        match sess.retry_round_with_catalog(self.catalog) {
            Ok(_) => {
                let saved = sess.to_saved();
                self.storage.set_active_tournament(Some(saved));
                self.enter_tournament_tabletop();
            }
            Err(err) => {
                self.status_line = format!("重赛不可用：{err}");
            }
        }
    }

    pub fn tournament_concede_current(&mut self) {
        let Some(sess) = self.tournament_session.as_mut() else {
            return;
        };
        match sess.concede_with_catalog(self.catalog) {
            Ok(snap) => {
                let saved = sess.to_saved();
                self.storage.set_active_tournament(Some(saved));
                let wins = snap.wins;
                let champ = snap.championship_won;
                let exh = snap.exhibition_cleared;
                let rewards = self.apply_career_update(|p| {
                    p.record_tournament_run(wins, champ, exh);
                });
                self.last_match_rewards = Some(rewards);
                self.screen = ScreenMode::Tournament;
                self.status_line = tr4(
                    self.locale,
                    "已结束本届锦标赛 · 可随时开启新届赛事",
                    "已結束本屆錦標賽 · 可隨時開啟新屆賽事",
                    "Tournament run concluded · Ready for a new run",
                    "今大会は終了しました · 新規大会を開始できます",
                )
                .into();
            }
            Err(_) => {
                self.abandon_tournament();
            }
        }
    }

    pub fn abandon_tournament(&mut self) {
        self.tournament_session = None;
        self.storage.set_active_tournament(None);
        self.status_line = tr4(
            self.locale,
            "已清空进行中的锦标赛存档，可随时开启新届锦标赛",
            "已清空進行中的錦標賽存檔，可隨時開啟新屆錦標賽",
            "Cleared saved tournament checkpoint",
            "進行中の大会セーブデータを消去しました",
        )
        .into();
    }

    pub(super) fn enter_tournament_tabletop(&mut self) {
        let Some(sess) = self.tournament_session.as_ref() else {
            return;
        };
        let spec = sess.round_spec().clone();
        let game = sess.game().clone();
        let replay = sess.recorded_game().export_replay();
        self.match_kind = MatchKind::Tournament {
            round: spec.round,
            opponent_id: spec.opponent_id.clone(),
            is_exhibition: spec.is_exhibition,
        };
        self.active_opponent_npc_id = Some(spec.opponent_id.clone());
        self.active_bot_strategy =
            BotStrategy::parse_strict(&spec.opponent_strategy).unwrap_or(BotStrategy::Neutral);
        self.ai_difficulty = from_challenger_difficulty(spec.difficulty);
        self.match_archived = false;
        self.last_match_rewards = None;
        self.active_replay = Some(replay);
        self.game = game;
        self.screen = ScreenMode::Tabletop;
        self.play_state = PlayInputState::SelectCard;
        self.pause_menu_open = false;
        self.presenter.reset();
        self.board_row = 1;
        self.board_col = 0;
        self.hand_cursor = 0;
        self.selected_hand = None;
        self.mulligan_cursor = 0;
        self.mulligan_marks = [false; OPENING_HAND_SIZE];
        self.show_finished_overlay = false;

        let opp_name = spec.opponent_name(self.locale);
        let stage = spec.stage_name(self.locale);
        self.status_line = match self.locale {
            Locale::ZhCn => format!("神罗丸锦标赛 {stage}：vs {opp_name}"),
            Locale::ZhTw => format!("神羅丸錦標賽 {stage}：vs {opp_name}"),
            Locale::En => format!("Shinra-8 {stage}: vs {opp_name}"),
            Locale::Ja => format!("第八神羅丸 {stage}：vs {opp_name}"),
        };
        if self.game.phase == Phase::Playing {
            self.presenter
                .start_opening_banner(self.game.turn, self.controls.anim_speed);
            self.drain_instant_presentation();
        }
    }

    pub fn start_gold_saucer_challenge(&mut self, challenge_id: &str, increment_seed: bool) {
        let Some(ch) = GoldSaucerCatalog::embedded().challenge(challenge_id) else {
            return;
        };
        let deck = match self.validate_active_deck_for_battle() {
            Ok(d) => d,
            Err(msg) => {
                self.status_line = msg;
                return;
            }
        };
        if increment_seed {
            self.match_seed = self.match_seed.wrapping_add(37).max(1);
        }
        let first_player = Player::P1;
        match create_gold_saucer_recorded_game_with_catalog(
            ch,
            &deck,
            self.match_seed,
            first_player,
            RulesVersion::TurnDrawV1,
            self.catalog,
        ) {
            Ok(recorded) => {
                self.match_kind = MatchKind::GoldSaucerChallenge {
                    challenge_id: ch.id.clone(),
                };
                self.active_opponent_npc_id = None;
                self.active_bot_strategy = BotStrategy::parse_strict(&ch.opponent_strategy)
                    .unwrap_or(BotStrategy::Neutral);
                self.ai_difficulty = from_challenger_difficulty(ch.default_difficulty);
                self.match_archived = false;
                self.last_match_rewards = None;
                self.active_replay = Some(recorded.export_replay());
                self.game = recorded.game().clone();
                self.screen = ScreenMode::Tabletop;
                self.play_state = PlayInputState::SelectCard;
                self.pause_menu_open = false;
                self.presenter.reset();
                self.board_row = 1;
                self.board_col = 0;
                self.hand_cursor = 0;
                self.selected_hand = None;
                self.mulligan_marks = [false; OPENING_HAND_SIZE];
                self.show_finished_overlay = false;
                self.hotseat_curtain = None;
                self.hotseat_last_revealed_player = None;
                self.hotseat_mulligan_player = Player::P1;
                self.presenter
                    .start_opening_banner(self.game.turn, self.controls.anim_speed);
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "金碟特殊挑战「{}」vs {} — 特殊盘面已就绪！",
                        ch.name(self.locale),
                        ch.opponent_name(self.locale)
                    ),
                    Locale::ZhTw => format!(
                        "金碟特殊挑戰「{}」vs {} — 特殊盤面已就緒！",
                        ch.name(self.locale),
                        ch.opponent_name(self.locale)
                    ),
                    Locale::En => format!(
                        "Gold Saucer \"{}\" vs {} — Special rules active!",
                        ch.name(self.locale),
                        ch.opponent_name(self.locale)
                    ),
                    Locale::Ja => format!(
                        "ゴールドソーサー「{}」vs {} — 特殊ルール適用！",
                        ch.name(self.locale),
                        ch.opponent_name(self.locale)
                    ),
                };
                self.drain_instant_presentation();
            }
            Err(err) => {
                self.status_line = format!("开启金碟挑战失败：{err}");
            }
        }
    }

    pub fn start_new_survival(&mut self, challenge_id: &str) {
        let deck = match self.validate_active_deck_for_battle() {
            Ok(d) => d,
            Err(msg) => {
                self.status_line = msg;
                return;
            }
        };
        self.match_seed = self.match_seed.wrapping_add(37).max(1);
        match SurvivalSession::start_with_catalog(
            challenge_id,
            &deck,
            self.match_seed,
            self.catalog,
        ) {
            Ok(sess) => {
                let saved = sess.to_saved();
                self.storage.set_active_survival(Some(saved));
                self.survival_session = Some(sess);
                self.enter_survival_tabletop();
            }
            Err(err) => {
                self.status_line = format!("开启金碟生存战失败：{err}");
            }
        }
    }

    pub fn resume_or_advance_survival(&mut self) {
        let Some(snap) = self.survival_session.as_ref().map(|s| s.snapshot()) else {
            let list = GoldSaucerCatalog::embedded().survival_challenges();
            if let Some(def) = list.get(self.gold_saucer_cursor.min(list.len().saturating_sub(1))) {
                let id = def.id.clone();
                self.start_new_survival(&id);
            }
            return;
        };
        if snap.can_advance {
            if let Some(sess) = self.survival_session.as_mut() {
                match sess.advance_round_with_catalog(self.catalog) {
                    Ok(_) => {
                        let saved = sess.to_saved();
                        self.storage.set_active_survival(Some(saved));
                        self.enter_survival_tabletop();
                    }
                    Err(err) => self.status_line = format!("进入下一轮生存战失败：{err}"),
                }
            }
        } else if !snap.status.is_finished() && !snap.round_settled {
            self.enter_survival_tabletop();
        } else {
            let id = snap.challenge_id.clone();
            self.start_new_survival(&id);
        }
    }

    pub fn abandon_survival(&mut self) {
        self.survival_session = None;
        self.storage.set_active_survival(None);
        self.status_line = tr(
            self.locale,
            "已清空进行中的生存战断点存档",
            "Cleared saved survival checkpoint",
        )
        .into();
    }

    pub(super) fn enter_survival_tabletop(&mut self) {
        let Some(sess) = self.survival_session.as_ref() else {
            return;
        };
        let challenge = sess.challenge();
        let spec = sess.round_spec().clone();
        let game = sess.game().clone();
        let replay = sess.recorded_game().export_replay();
        self.match_kind = MatchKind::GoldSaucerSurvival {
            challenge_id: challenge.id.clone(),
            round: spec.round,
        };
        self.active_opponent_npc_id = spec.boss_id.clone();
        self.active_bot_strategy =
            BotStrategy::parse_strict(&spec.opponent_strategy).unwrap_or(BotStrategy::Neutral);
        self.ai_difficulty = from_challenger_difficulty(spec.difficulty);
        self.match_archived = false;
        self.last_match_rewards = None;
        self.active_replay = Some(replay);
        self.game = game;
        self.screen = ScreenMode::Tabletop;
        self.play_state = PlayInputState::SelectCard;
        self.pause_menu_open = false;
        self.presenter.reset();
        self.board_row = 1;
        self.board_col = 0;
        self.hand_cursor = 0;
        self.selected_hand = None;
        self.mulligan_marks = [false; OPENING_HAND_SIZE];
        self.show_finished_overlay = false;
        self.presenter
            .start_opening_banner(self.game.turn, self.controls.anim_speed);
        let bonus_note = match (self.locale, spec.bonus_draw_row) {
            (Locale::ZhCn, Some(r)) => format!(" · ★L{}奖赏+1抽", r + 1),
            (Locale::ZhTw, Some(r)) => format!(" · ★L{}獎賞+1抽", r + 1),
            (Locale::En, Some(r)) => format!(" · ★L{} Bonus Draw", r + 1),
            (Locale::Ja, Some(r)) => format!(" · ★L{}ボーナス+1引", r + 1),
            _ => String::new(),
        };
        let draw_note = if spec.no_turn_draw {
            tr4(
                self.locale,
                " · [无抽牌]",
                " · [無抽牌]",
                " · [No Draw]",
                " · [ドロー無]",
            )
        } else {
            ""
        };
        self.status_line = match self.locale {
            Locale::ZhCn => format!(
                "金碟生存战「{}」第 {}/{} 轮 vs {}{bonus_note}{draw_note}",
                challenge.name(self.locale),
                spec.round,
                challenge.rounds.len(),
                spec.opponent_name(self.locale)
            ),
            Locale::ZhTw => format!(
                "金碟生存戰「{}」第 {}/{} 輪 vs {}{bonus_note}{draw_note}",
                challenge.name(self.locale),
                spec.round,
                challenge.rounds.len(),
                spec.opponent_name(self.locale)
            ),
            Locale::En => format!(
                "Survival \"{}\" R{}/{} vs {}{bonus_note}{draw_note}",
                challenge.name(self.locale),
                spec.round,
                challenge.rounds.len(),
                spec.opponent_name(self.locale)
            ),
            Locale::Ja => format!(
                "サバイバル「{}」R{}/{} vs {}{bonus_note}{draw_note}",
                challenge.name(self.locale),
                spec.round,
                challenge.rounds.len(),
                spec.opponent_name(self.locale)
            ),
        };
        self.drain_instant_presentation();
    }

    pub fn open_carnival(&mut self) {
        if self.screen != ScreenMode::Carnival {
            self.prev_screen = self.screen;
        }
        self.carnival_view = CarnivalView::Select;
        self.carnival_import_mode = false;
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.screen = ScreenMode::Carnival;
        let cleared = PuzzleCatalog::embedded()
            .all()
            .iter()
            .filter(|p| self.storage.is_puzzle_cleared(&p.id))
            .count();
        self.status_line = match self.locale {
            Locale::ZhCn => format!("卡牌嘉年华 · 已通关 {cleared}/22"),
            Locale::ZhTw => format!("卡牌嘉年華 · 已通關 {cleared}/22"),
            Locale::En => format!("Card Carnival · {cleared}/22 Cleared"),
            Locale::Ja => format!("カードカーニバル · クリア {cleared}/22"),
        };
    }

    pub fn open_tour(&mut self) {
        if self.screen != ScreenMode::Tour {
            self.prev_screen = self.screen;
        }
        self.menu_history_open = false;
        self.deck_picker_open = false;
        self.screen = ScreenMode::Tour;
        self.tour_view = TourViewMode::WorldMap;
        self.tour_focus_bar = false;
        self.tour_map_btn_cursor = 0;
        self.tour_map_last_click_node = None;
        self.tour_map_zoom = 1.0;
        self.tour_map_pan_lon = 0.0;
        self.tour_map_pan_lat = 0.0;
        self.tour_map_manual_cam = false;
        self.tour_map_drag_anchor = None;
        let map = GaiaMapCatalog::embedded();
        self.tour_map_node_idx = self
            .tour_map_node_idx
            .min(map.nodes().len().saturating_sub(1));
        if let Some(node) = map.nodes().get(self.tour_map_node_idx) {
            self.tour_globe_lon = node.lon;
            self.tour_globe_lat = node.lat;
            self.tour_globe_target_lon = node.lon;
            self.tour_globe_target_lat = node.lat;
        }
        self.sync_tour_difficulty_default();
        let total = tour_total_entries();
        let defeated = (0..total)
            .filter_map(tour_entry)
            .filter(|c| self.storage.is_challenger_defeated(c.npc_id()))
            .count();
        self.status_line = match self.locale {
            Locale::ZhCn => format!("盖亚世界地图 · 已征服 {defeated}/{total}"),
            Locale::ZhTw => format!("蓋亞世界地圖 · 已征服 {defeated}/{total}"),
            Locale::En => format!("Gaia World Map · {defeated}/{total} Defeated"),
            Locale::Ja => format!("ガイア世界地図 · 撃破 {defeated}/{total}"),
        };
    }

    pub fn tour_map_node_is_unlocked(&self, node_idx: usize) -> bool {
        if !self.career_mode {
            return true;
        }
        let Some(node) = GaiaMapCatalog::embedded().nodes().get(node_idx) else {
            return false;
        };
        if node.region_id == qbt_core::BOSS_PROGRESSION_REGION_ID {
            is_boss_unlocked(&self.career_progress)
        } else {
            is_region_unlocked(&self.career_progress, &node.region_id)
        }
    }

    pub fn tour_map_buttons(&self) -> Vec<TourMapButtonAction> {
        let mut out = Vec::with_capacity(4);
        out.push(TourMapButtonAction::EnterRegion);
        if let Some(lm) = GaiaMapCatalog::embedded()
            .nodes()
            .get(self.tour_map_node_idx)
            .and_then(|n| n.linked_mode)
        {
            out.push(TourMapButtonAction::OpenLandmark(lm));
        }
        out.push(TourMapButtonAction::CycleProjection);
        out.push(TourMapButtonAction::SwitchToList);
        out
    }

    pub fn select_tour_map_node(&mut self, node_idx: usize) {
        let map = GaiaMapCatalog::embedded();
        if map.nodes().is_empty() {
            return;
        }
        let clamped = node_idx.min(map.nodes().len() - 1);
        self.tour_map_node_idx = clamped;
        self.tour_map_manual_cam = false;
        if let Some(node) = map.nodes().get(clamped) {
            self.tour_globe_target_lon = node.lon;
            self.tour_globe_target_lat = node.lat;
            if self.controls.anim_speed == AnimSpeed::Instant {
                self.tour_globe_lon = node.lon;
                self.tour_globe_lat = node.lat;
            }
            let r_label =
                crate::screens::tour::tour_region_label(&node.region_id, self.locale).to_string();
            self.status_line = match self.locale {
                Locale::ZhCn => format!(
                    "当前区域：{r_label} ({}/{})",
                    clamped + 1,
                    map.nodes().len()
                ),
                Locale::ZhTw => format!(
                    "目前區域：{r_label} ({}/{})",
                    clamped + 1,
                    map.nodes().len()
                ),
                Locale::En => format!("Region: {r_label} ({}/{})", clamped + 1, map.nodes().len()),
                Locale::Ja => format!(
                    "選択エリア：{r_label} ({}/{})",
                    clamped + 1,
                    map.nodes().len()
                ),
            };
        }
        let btn_count = self.tour_map_buttons().len();
        if self.tour_map_btn_cursor >= btn_count {
            self.tour_map_btn_cursor = btn_count.saturating_sub(1);
        }
    }

    pub fn tick_tour_globe(&mut self, dt: Duration) {
        if self.tour_map_manual_cam {
            return;
        }
        if self.controls.anim_speed == AnimSpeed::Instant {
            self.tour_globe_lon = self.tour_globe_target_lon;
            self.tour_globe_lat = self.tour_globe_target_lat;
            return;
        }
        let dlon =
            ((self.tour_globe_target_lon - self.tour_globe_lon + 540.0).rem_euclid(360.0)) - 180.0;
        let dlat = self.tour_globe_target_lat - self.tour_globe_lat;
        if dlon.abs() < 0.08 && dlat.abs() < 0.08 {
            self.tour_globe_lon = self.tour_globe_target_lon;
            self.tour_globe_lat = self.tour_globe_target_lat;
            return;
        }
        let dt_sec = dt.as_secs_f64().clamp(0.0, 0.25);
        let speed = match self.controls.anim_speed {
            AnimSpeed::Fast => 14.0,
            AnimSpeed::Normal => 8.5,
            AnimSpeed::Instant => 100.0,
        };
        let alpha = (1.0 - (-speed * dt_sec).exp()).clamp(0.0, 1.0);
        let mut next_lon = self.tour_globe_lon + dlon * alpha;
        next_lon = (next_lon + 180.0).rem_euclid(360.0) - 180.0;
        self.tour_globe_lon = next_lon;
        self.tour_globe_lat = (self.tour_globe_lat + dlat * alpha).clamp(-85.0, 85.0);
    }

    pub fn cycle_tour_map_projection(&mut self) {
        self.tour_map_projection = self.tour_map_projection.next();
        self.storage.set_map_projection(self.tour_map_projection);
        if self.tour_map_projection == MapProjection::OrthographicGlobe
            && self.controls.anim_speed == AnimSpeed::Instant
        {
            self.tour_globe_lon = self.tour_globe_target_lon;
            self.tour_globe_lat = self.tour_globe_target_lat;
        }
        let lbl = self.tour_map_projection.label(self.locale);
        self.status_line = match self.locale {
            Locale::ZhCn => format!("世界地图投影已切换：{lbl}"),
            Locale::ZhTw => format!("世界地圖投影已切換：{lbl}"),
            Locale::En => format!("Map projection: {lbl}"),
            Locale::Ja => format!("世界地図の投影法：{lbl}"),
        };
    }

    pub fn toggle_tour_view_mode(&mut self) {
        match self.tour_view {
            TourViewMode::WorldMap => {
                self.tour_view = TourViewMode::RegionDossier;
                self.tour_region_idx = 0;
                self.tour_cursor = 0;
                self.tour_focus_bar = false;
                self.tour_btn_cursor = 0;
                self.sync_tour_difficulty_default();
                self.status_line = tr4(
                    self.locale,
                    "已切换至经典区域列表视图",
                    "已切換至經典區域列表檢視",
                    "Switched to classic Region List view",
                    "クラシック一覧表示に切り替えました",
                )
                .into();
            }
            TourViewMode::RegionDossier => {
                self.return_tour_to_world_map();
            }
        }
    }

    pub fn return_tour_to_world_map(&mut self) {
        self.tour_view = TourViewMode::WorldMap;
        self.tour_focus_bar = false;
        self.tour_map_last_click_node = None;
        if self.tour_region_idx >= 1 {
            let target = (self.tour_region_idx - 1)
                .min(GaiaMapCatalog::embedded().nodes().len().saturating_sub(1));
            self.select_tour_map_node(target);
        } else {
            self.status_line = tr4(
                self.locale,
                "已返回盖亚世界地图总览",
                "已返回蓋亞世界地圖總覽",
                "Returned to Gaia World Map",
                "ガイア世界地図へ戻りました",
            )
            .into();
        }
    }

    pub fn enter_tour_map_region(&mut self) {
        let map = GaiaMapCatalog::embedded();
        let Some(node) = map.nodes().get(self.tour_map_node_idx) else {
            return;
        };
        if !self.tour_map_node_is_unlocked(self.tour_map_node_idx) {
            if let Some(st) = CareerCatalog::embedded().region_stage(&node.region_id) {
                let cur_r = self.blood_rank().rank;
                let cur_w = self.career_progress.defeated_challenger_count();
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "该区域尚未解锁：需战血 Lv.{} 且击败 {} 位牌手（当前 Lv.{cur_r} · {cur_w} 胜）",
                        st.min_rank, st.min_defeated
                    ),
                    Locale::ZhTw => format!(
                        "該區域尚未解鎖：需戰血 Lv.{} 且擊敗 {} 位牌手（目前 Lv.{cur_r} · {cur_w} 勝）",
                        st.min_rank, st.min_defeated
                    ),
                    Locale::En => format!(
                        "Region locked: requires Blood Rank Lv.{} & {} wins (now Lv.{cur_r} · {cur_w} wins)",
                        st.min_rank, st.min_defeated
                    ),
                    Locale::Ja => format!(
                        "未解放エリア：ランク Lv.{}＆{}勝が必要（現在 Lv.{cur_r}・{cur_w}勝）",
                        st.min_rank, st.min_defeated
                    ),
                };
            }
            return;
        }
        self.tour_region_idx = (self.tour_map_node_idx + 1).min(tour_tab_count().saturating_sub(1));
        self.tour_cursor = 0;
        self.tour_focus_bar = false;
        self.tour_btn_cursor = 0;
        self.tour_view = TourViewMode::RegionDossier;
        self.sync_tour_difficulty_default();
        let r_label =
            crate::screens::tour::tour_region_label(&node.region_id, self.locale).to_string();
        self.status_line = match self.locale {
            Locale::ZhCn => format!("进入区域：{r_label} · 选择挑战者开始对局"),
            Locale::ZhTw => format!("進入區域：{r_label} · 選擇挑戰者開始對局"),
            Locale::En => format!("Entered {r_label} · Select a challenger"),
            Locale::Ja => format!("{r_label} エリア · 対戦相手を選択"),
        };
    }

    pub fn open_tour_landmark(&mut self, mode: GaiaLandmarkMode) {
        match mode {
            GaiaLandmarkMode::Tutorial => self.open_tutorial(),
            GaiaLandmarkMode::Tournament => self.open_tournament(),
            GaiaLandmarkMode::Carnival => self.open_carnival(),
            GaiaLandmarkMode::GoldSaucer => self.open_gold_saucer(),
        }
    }

    pub fn execute_tour_map_button(&mut self, action: TourMapButtonAction) {
        match action {
            TourMapButtonAction::EnterRegion => self.enter_tour_map_region(),
            TourMapButtonAction::OpenLandmark(mode) => self.open_tour_landmark(mode),
            TourMapButtonAction::CycleProjection => self.cycle_tour_map_projection(),
            TourMapButtonAction::SwitchToList => self.toggle_tour_view_mode(),
        }
    }

    pub fn tour_map_zoom_by(&mut self, factor: f64) {
        let next = (self.tour_map_zoom * factor).clamp(MAP_ZOOM_MIN, MAP_ZOOM_MAX);
        self.tour_map_zoom = (next * 100.0).round() / 100.0;
        if (self.tour_map_zoom - 1.0).abs() < 0.03 {
            self.tour_map_zoom = 1.0;
        }
        self.status_line = match self.locale {
            Locale::ZhCn => format!("盖亚地图缩放：{:.2}×", self.tour_map_zoom),
            Locale::ZhTw => format!("蓋亞地圖縮放：{:.2}×", self.tour_map_zoom),
            Locale::En => format!("Gaia map zoom: {:.2}×", self.tour_map_zoom),
            Locale::Ja => format!("ガイア地図倍率：{:.2}×", self.tour_map_zoom),
        };
    }

    pub fn tour_map_reset_camera(&mut self) {
        self.tour_map_zoom = 1.0;
        self.tour_map_pan_lon = 0.0;
        self.tour_map_pan_lat = 0.0;
        self.tour_map_manual_cam = false;
        self.tour_map_drag_anchor = None;
        if let Some(node) = GaiaMapCatalog::embedded()
            .nodes()
            .get(self.tour_map_node_idx)
        {
            self.tour_globe_target_lon = node.lon;
            self.tour_globe_target_lat = node.lat;
            if self.controls.anim_speed == AnimSpeed::Instant {
                self.tour_globe_lon = node.lon;
                self.tour_globe_lat = node.lat;
            }
        }
        self.status_line = tr4(
            self.locale,
            "已重置地图缩放与视角居中",
            "已重置地圖縮放與視角置中",
            "Reset map zoom and centered camera",
            "地図の倍率と視点をリセットしました",
        )
        .into();
    }

    pub fn tour_map_nudge_camera(&mut self, dlon_deg: f64, dlat_deg: f64) {
        self.tour_map_manual_cam = true;
        if self.tour_map_projection == MapProjection::OrthographicGlobe {
            self.tour_globe_lon = wrap_lon(self.tour_globe_lon + dlon_deg);
            self.tour_globe_lat = (self.tour_globe_lat + dlat_deg).clamp(-82.0, 82.0);
            self.tour_globe_target_lon = self.tour_globe_lon;
            self.tour_globe_target_lat = self.tour_globe_lat;
        } else {
            self.tour_map_pan_lon = wrap_lon(self.tour_map_pan_lon + dlon_deg);
            self.tour_map_pan_lat = (self.tour_map_pan_lat + dlat_deg).clamp(-65.0, 65.0);
        }
    }

    fn tour_map_spatial_step(&mut self, screen_dx: f64, screen_dy: f64) -> bool {
        let geo_dx = screen_dx;
        let geo_dy = -screen_dy;
        let next = spatial_neighbor_on_screen(
            &self.hit_map.tour_map_nodes,
            self.tour_map_node_idx,
            screen_dx,
            screen_dy,
            self.cell_aspect,
        )
        .or_else(|| {
            GaiaMapCatalog::embedded().nearest_neighbor_index(
                self.tour_map_node_idx,
                geo_dx,
                geo_dy,
            )
        });
        if let Some(idx) = next {
            self.select_tour_map_node(idx);
            true
        } else {
            false
        }
    }

    pub fn open_menu_history(&mut self) {
        self.menu_history_open = true;
        self.menu_history_cursor = 0;
        let n = self.storage.data.recent_replays.len();
        self.status_line = match self.locale {
            Locale::ZhCn => format!("历史回放档案 · 共 {n}/20 局"),
            Locale::ZhTw => format!("歷史回放檔案 · 共 {n}/20 局"),
            Locale::En => format!("Replay History · {n}/20 Saved"),
            Locale::Ja => format!("リプレイ履歴 · {n}/20 件"),
        };
    }

    pub fn open_gallery(&mut self) {
        if self.screen != ScreenMode::Gallery {
            self.prev_screen = self.screen;
            if self.screen != ScreenMode::Codex {
                self.collection_return_screen = self.screen;
            }
        }
        let ids = self.gallery_card_ids();
        if self.gallery_index >= ids.len() {
            self.gallery_index = 0;
        }
        self.screen = ScreenMode::Gallery;
        self.status_line = match self.locale {
            Locale::ZhCn => format!("像素立绘鉴赏台 · 共 {} 张原创立绘", ids.len()),
            Locale::ZhTw => format!("像素立繪鑑賞台 · 共 {} 張原創立繪", ids.len()),
            Locale::En => format!("Pixel Art Gallery · {} Portraits", ids.len()),
            Locale::Ja => format!("ドット絵ギャラリー · 全{}枚", ids.len()),
        };
    }

    pub fn open_codex(&mut self) {
        if self.screen != ScreenMode::Codex {
            self.prev_screen = self.screen;
            if self.screen != ScreenMode::Gallery {
                self.collection_return_screen = self.screen;
            }
        }
        self.codex_input_mode = CodexInputMode::Normal;
        self.deck_picker_open = false;
        self.screen = ScreenMode::Codex;
        self.clamp_codex_cursors();
        self.status_line = tr4(
            self.locale,
            "牌组工坊 & 166 卡全图鉴",
            "牌組工坊 & 166 卡全圖鑑",
            "Decks & 166-Card Codex",
            "デッキ工房 & 全166枚図鑑",
        )
        .into();
    }

    pub fn open_replay(&mut self) {
        let Some(replay) = self.active_replay.clone() else {
            self.status_line = tr4(
                self.locale,
                "当前对局暂无可回放记录",
                "目前對局暫無可回放記錄",
                "No replay transcript available for this match",
                "この対戦のリプレイ記録はありません",
            )
            .into();
            return;
        };
        let (title_zh, title_en) = self.current_match_titles();
        let return_screen = if self.screen == ScreenMode::Replay {
            self.prev_screen
        } else {
            self.screen
        };
        self.open_replay_payload(
            replay,
            title_zh,
            title_en,
            self.active_bot_strategy,
            return_screen,
        );
    }

    pub fn open_saved_replay(&mut self, index: usize) {
        let Some(entry) = self.storage.data.recent_replays.get(index).cloned() else {
            return;
        };
        let strat = entry
            .opponent_npc_id
            .as_deref()
            .map(BotStrategy::from_npc_id)
            .unwrap_or(BotStrategy::Neutral);
        self.menu_history_open = false;
        self.open_replay_payload(
            entry.replay,
            entry.title_zh,
            entry.title_en,
            strat,
            ScreenMode::Menu,
        );
    }

    fn open_replay_payload(
        &mut self,
        replay: Replay,
        title_zh: String,
        title_en: String,
        opponent_strategy: BotStrategy,
        return_screen: ScreenMode,
    ) {
        match ReplaySession::from_replay(
            replay,
            self.catalog,
            title_zh,
            title_en,
            opponent_strategy,
            return_screen,
        ) {
            Ok(session) => {
                if self.screen != ScreenMode::Replay {
                    self.prev_screen = self.screen;
                }
                let total = session.max_step();
                self.replay_session = Some(session);
                self.screen = ScreenMode::Replay;
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("本局回放 · 共 {total} 步"),
                    Locale::ZhTw => format!("本局回放 · 共 {total} 步"),
                    Locale::En => format!("Match Replay · {total} Steps"),
                    Locale::Ja => format!("リプレイ再生 · 全{total}手"),
                };
            }
            Err(err) => {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("回放加载失败：{err}"),
                    Locale::ZhTw => format!("回放載入失敗：{err}"),
                    Locale::En => format!("Failed to load replay: {err}"),
                    Locale::Ja => format!("リプレイ読込失敗：{err}"),
                };
            }
        }
    }

    pub fn toggle_replay_coach(&mut self) {
        let Some(session) = self.replay_session.as_mut() else {
            return;
        };
        session.coach_enabled = !session.coach_enabled;
        if session.coach_enabled {
            session.ensure_coach_loaded(self.catalog);
            if let Some(ref rep) = session.coach_report {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "AI Coach 复盘已开启：P1准确度 {:.1}%（扫描 {} 步，{} 个关键点；按 [1-3] 直跳）",
                        rep.accuracy_percent,
                        rep.scanned_moves,
                        rep.moments.len()
                    ),
                    Locale::ZhTw => format!(
                        "AI Coach 複盤已開啟：P1準確度 {:.1}%（掃描 {} 步，{} 個關鍵點；按 [1-3] 直跳）",
                        rep.accuracy_percent,
                        rep.scanned_moves,
                        rep.moments.len()
                    ),
                    Locale::En => format!(
                        "AI Coach ON: P1 Accuracy {:.1}% ({} moves, {} moments; press [1-3] to jump)",
                        rep.accuracy_percent,
                        rep.scanned_moves,
                        rep.moments.len()
                    ),
                    Locale::Ja => format!(
                        "AIコーチON：P1精度 {:.1}%（{}手解析・重要点{}件・[1-3]で移動）",
                        rep.accuracy_percent,
                        rep.scanned_moves,
                        rep.moments.len()
                    ),
                };
            } else {
                self.status_line = tr4(
                    self.locale,
                    "AI Coach 已开启 · 切换至落牌步查看决策分析",
                    "AI Coach 已開啟 · 切換至落牌步檢視決策分析",
                    "AI Coach ON · Step to a move to inspect analysis",
                    "AIコーチ有効 · 任意の配置手で解析を表示",
                )
                .into();
            }
        } else {
            self.status_line = tr4(
                self.locale,
                "已收起 AI Coach 复盘面板",
                "已收起 AI Coach 複盤面板",
                "AI Coach panel hidden",
                "AIコーチパネルを閉じました",
            )
            .into();
        }
    }

    /// Indices into `PuzzleCatalog::embedded().all()` matching current chapter filter.
    pub fn carnival_filtered_indices(&self) -> Vec<usize> {
        PuzzleCatalog::embedded()
            .all()
            .iter()
            .enumerate()
            .filter(|(_, p)| self.carnival_filter.matches(p.chapter))
            .map(|(i, _)| i)
            .collect()
    }

    pub fn carnival_start_selected(&mut self) {
        let filtered = self.carnival_filtered_indices();
        let Some(&p_idx) = filtered.get(self.carnival_cursor.min(filtered.len().saturating_sub(1)))
        else {
            return;
        };
        let def = PuzzleCatalog::embedded().all()[p_idx].clone();
        self.carnival_start_puzzle(def, false);
    }

    pub fn carnival_start_puzzle(&mut self, def: PuzzleDefinition, is_custom: bool) {
        let title = if is_custom {
            def.english_title.clone().unwrap_or_else(|| def.id.clone())
        } else {
            PuzzleCatalog::embedded()
                .title(&def.id, self.locale)
                .to_string()
        };
        match CarnivalPlayState::new(def, is_custom, self.catalog) {
            Ok(state) => {
                self.carnival_play = Some(state);
                self.carnival_view = CarnivalView::Play;
                self.carnival_import_mode = false;
                self.last_carnival_rewards = None;
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("残局挑战「{title}」"),
                    Locale::ZhTw => format!("殘局挑戰「{title}」"),
                    Locale::En => format!("Puzzle \"{title}\""),
                    Locale::Ja => format!("パズル「{title}」"),
                };
            }
            Err(err) => {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("无法启动残局：{err}"),
                    Locale::ZhTw => format!("無法啟動殘局：{err}"),
                    Locale::En => format!("Failed to start puzzle: {err}"),
                    Locale::Ja => format!("パズル開始失敗：{err}"),
                };
            }
        }
    }

    pub fn carnival_retry(&mut self) {
        let Some(play) = self.carnival_play.as_mut() else {
            return;
        };
        play.session.retry_with_catalog(self.catalog);
        play.hint_move = None;
        play.hint_text = None;
        play.hand_cursor = 0;
        play.selected_hand = None;
        play.play_state = PlayInputState::SelectCard;
        self.pause_menu_open = false;
        self.status_line = tr4(
            self.locale,
            "已重置当前残局局面",
            "已重置目前殘局局面",
            "Puzzle reset!",
            "パズルを初期状態に戻しました",
        )
        .into();
    }

    pub fn carnival_finish(&mut self) {
        let Some(play) = self.carnival_play.as_mut() else {
            return;
        };
        if let Ok(snap) = play.session.finish_with_catalog(self.catalog) {
            play.hint_move = None;
            let puzzle_id = play.def.id.clone();
            let is_custom = play.is_custom;
            let passed = snap
                .result
                .as_ref()
                .is_some_and(|r| r.status == PuzzleStatus::Passed);
            play.result_cursor = if passed { 1 } else { 0 };
            if passed {
                let p1_score = snap.score.scores[0];
                let p2_score = snap.score.scores[1];
                if !is_custom {
                    self.storage.mark_puzzle_cleared(&puzzle_id);
                    let rewards = self.apply_career_update(|p| {
                        p.record_carnival_clear(&puzzle_id, p1_score, p2_score);
                    });
                    self.last_carnival_rewards = Some(rewards);
                } else {
                    self.last_carnival_rewards = None;
                }
                self.status_line = tr4(
                    self.locale,
                    "★ 恭喜通关！已保存通关标记",
                    "★ 恭喜通關！已儲存通關標記",
                    "★ Puzzle Cleared! Progress saved",
                    "★ パズルクリア！記録を保存しました",
                )
                .into();
            } else {
                self.last_carnival_rewards = None;
                self.status_line = tr4(
                    self.locale,
                    "未达到获胜分数（需己方总分严格大于对手）",
                    "未達到獲勝分數（需己方總分嚴格大於對手）",
                    "Did not beat opponent score",
                    "目標スコア未達成（相手を上回る必要があります）",
                )
                .into();
            }
        }
    }

    pub fn carnival_compute_hint(&mut self) {
        let g = self.glyphs();
        let Some(play) = self.carnival_play.as_mut() else {
            return;
        };
        let snap = play.session.snapshot_with_catalog(self.catalog);
        if snap.phase != Phase::Playing {
            return;
        }
        if snap.score.winner == Some(Player::P1) {
            play.hint_move = None;
            let msg = match self.locale {
                Locale::ZhCn => format!("当前分数已领先！按 {} 结算即可通关", g.pass()),
                Locale::ZhTw => format!("目前分數已領先！按 {} 結算即可通關", g.pass()),
                Locale::En => format!("Already ahead! Press {} to finish and win", g.pass()),
                Locale::Ja => format!("リード中！{} で集計すればクリア", g.pass()),
            };
            play.hint_text = Some(msg.clone());
            self.status_line = msg;
            return;
        }

        let live_def = play.live_solver_definition();
        match verify_puzzle_solvable(&live_def, self.catalog, 12_000) {
            Ok(res) if res.solvable => {
                if let Some(first) = res.winning_moves.as_ref().and_then(|v| v.first()).copied() {
                    let card_name = localized_card_name(self.catalog, first.card_id, self.locale);
                    let steps_left = res.winning_moves.as_ref().map(|v| v.len()).unwrap_or(1);
                    let msg = match self.locale {
                        Locale::ZhCn => format!(
                            "建议落子：{card_name} → (R{}, C{})（剩 {steps_left} 步可胜 · 探索 {} 态）",
                            first.row + 1,
                            first.col + 1,
                            res.explored_states
                        ),
                        Locale::ZhTw => format!(
                            "建議落子：{card_name} → (R{}, C{})（剩 {steps_left} 步可勝 · 探索 {} 態）",
                            first.row + 1,
                            first.col + 1,
                            res.explored_states
                        ),
                        Locale::En => format!(
                            "Next winning move: {card_name} -> (R{}, C{}) ({steps_left} steps to win)",
                            first.row + 1,
                            first.col + 1,
                        ),
                        Locale::Ja => format!(
                            "推奨手：{card_name} → (R{}, C{})（残り{steps_left}手で勝利）",
                            first.row + 1,
                            first.col + 1,
                        ),
                    };
                    play.hint_move = Some(first);
                    play.hint_text = Some(msg.clone());
                    // Auto-aim cursor & select matching hand slot for convenience
                    if let Some(idx) = play.session.game().hands[0]
                        .iter()
                        .position(|&id| id == first.card_id)
                    {
                        play.selected_hand = Some(idx);
                        play.hand_cursor = idx;
                    }
                    play.board_row = first.row;
                    play.board_col = first.col;
                    play.play_state = PlayInputState::PlaceCard;
                    self.status_line = msg;
                }
            }
            Ok(res) => {
                play.hint_move = None;
                let msg = match self.locale {
                    Locale::ZhCn => format!(
                        "当前残局分支在 {} 态内无解，建议按 [R] 重开再按 [H]",
                        res.explored_states
                    ),
                    Locale::ZhTw => format!(
                        "目前殘局分支在 {} 態內無解，建議按 [R] 重開再按 [H]",
                        res.explored_states
                    ),
                    Locale::En => format!(
                        "No winning line found from here ({} states) — press [R] to retry",
                        res.explored_states
                    ),
                    Locale::Ja => format!(
                        "現在の局面から勝利手順なし（{}探索）— [R] でリトライしてください",
                        res.explored_states
                    ),
                };
                play.hint_text = Some(msg.clone());
                self.status_line = msg;
            }
            Err(err) => {
                self.status_line = format!("求解提示不可用：{err}");
            }
        }
    }

    pub fn carnival_export_qbp1(&mut self) {
        let Some(play) = self.carnival_play.as_mut() else {
            return;
        };
        let title = if play.is_custom {
            play.def
                .english_title
                .clone()
                .unwrap_or_else(|| play.def.id.clone())
        } else {
            PuzzleCatalog::embedded()
                .title(&play.def.id, self.locale)
                .to_string()
        };
        let spec = play.to_custom_spec(&title);
        match encode_puzzle_code_with_catalog(&spec, self.catalog) {
            Ok(code) => {
                #[cfg(not(test))]
                {
                    let osc = format_osc52_clipboard(&code);
                    let mut out = std::io::stdout();
                    let _ = out.write_all(osc.as_bytes());
                    let _ = out.flush();
                }
                #[cfg(test)]
                {
                    let _ = format_osc52_clipboard(&code);
                }
                play.last_export_code = Some(code.clone());
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("已导出并 OSC 52 复制残局码：{code}"),
                    Locale::ZhTw => format!("已匯出並 OSC 52 複製殘局碼：{code}"),
                    Locale::En => format!("Exported QBP1- code (OSC 52): {code}"),
                    Locale::Ja => format!("QBP1-コードを出力しました（OSC 52）：{code}"),
                };
            }
            Err(err) => {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("无法导出 QBP1- 残局码：{err}"),
                    Locale::ZhTw => format!("無法匯出 QBP1- 殘局碼：{err}"),
                    Locale::En => format!("Cannot export QBP1- code: {err}"),
                    Locale::Ja => format!("QBP1-コードの出力に失敗：{err}"),
                };
            }
        }
    }

    pub fn carnival_import_qbp1(&mut self, raw: &str) {
        match decode_puzzle_code_with_catalog(raw.trim(), self.catalog) {
            Ok(decoded) => {
                self.carnival_start_puzzle(decoded.puzzle, true);
                self.status_line = match self.locale {
                    Locale::ZhCn => {
                        format!("已导入 QBP1- 自定义残局「{}」！", decoded.spec.title)
                    }
                    Locale::ZhTw => {
                        format!("已匯入 QBP1- 自訂殘局「{}」！", decoded.spec.title)
                    }
                    Locale::En => {
                        format!("Imported QBP1- custom puzzle \"{}\"!", decoded.spec.title)
                    }
                    Locale::Ja => {
                        format!("QBP1-パズル「{}」を読み込みました！", decoded.spec.title)
                    }
                };
            }
            Err(err) => {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("导入 QBP1- 失败：{err}"),
                    Locale::ZhTw => format!("匯入 QBP1- 失敗：{err}"),
                    Locale::En => format!("Failed to import QBP1-: {err}"),
                    Locale::Ja => format!("QBP1-読み込み失敗：{err}"),
                };
            }
        }
    }

    pub(super) fn carnival_play_selected(&mut self, row: usize, col: usize) {
        let Some(play) = self.carnival_play.as_mut() else {
            return;
        };
        let Some(hand_idx) = play.selected_hand else {
            self.status_line = tr4(
                self.locale,
                "请先选择一张固定手牌",
                "請先選擇一張固定手牌",
                "Select a fixed hand card first",
                "先に手札カードを選択してください",
            )
            .into();
            return;
        };
        let Some(&card_id) = play.session.game().hands[0].get(hand_idx) else {
            return;
        };
        let mv = PuzzleMove {
            hand_index: hand_idx,
            card_id,
            row,
            col,
        };
        match play.session.play_with_catalog(mv, self.catalog) {
            Ok(snap) => {
                play.hint_move = None;
                play.hint_text = None;
                let rem = play.session.game().hands[0].len();
                play.selected_hand = None;
                play.play_state = PlayInputState::SelectCard;
                if rem == 0 {
                    play.hand_cursor = 0;
                } else {
                    play.hand_cursor = play.hand_cursor.min(rem - 1);
                }

                let legal_count = play.session.moves_with_catalog(self.catalog).len();
                if legal_count == 0 && snap.phase == Phase::Playing {
                    // Auto-finish when no legal placements remain
                    self.carnival_finish();
                } else if snap.score.winner == Some(Player::P1) {
                    let g = self.glyphs();
                    self.status_line = match self.locale {
                        Locale::ZhCn => {
                            format!("★ 已达成领先分数！可继续出牌或按 {} 结算通关", g.pass())
                        }
                        Locale::ZhTw => {
                            format!("★ 已達成領先分數！可繼續出牌或按 {} 結算通關", g.pass())
                        }
                        Locale::En => {
                            format!("★ Leading! Play more cards or press {} to clear", g.pass())
                        }
                        Locale::Ja => format!("★ リード中！続行または {} でクリア確定", g.pass()),
                    };
                } else {
                    self.status_line = match self.locale {
                        Locale::ZhCn => format!(
                            "已落牌 {} → (R{}, C{})，剩余手牌 {rem} 张",
                            self.card_name(card_id),
                            row + 1,
                            col + 1
                        ),
                        Locale::ZhTw => format!(
                            "已落牌 {} → (R{}, C{})，剩餘手牌 {rem} 張",
                            self.card_name(card_id),
                            row + 1,
                            col + 1
                        ),
                        Locale::En => format!(
                            "Played {} -> (R{}, C{}), {rem} cards left",
                            self.card_name(card_id),
                            row + 1,
                            col + 1
                        ),
                        Locale::Ja => format!(
                            "{} を配置 → (R{}, C{})、残り手札 {rem} 枚",
                            self.card_name(card_id),
                            row + 1,
                            col + 1
                        ),
                    };
                }
            }
            Err(err) => {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("残局非法落子：{err}"),
                    Locale::ZhTw => format!("殘局非法落子：{err}"),
                    Locale::En => format!("Illegal puzzle move: {err}"),
                    Locale::Ja => format!("配置できません：{err}"),
                };
            }
        }
    }

    pub fn carnival_next_puzzle(&mut self) {
        let filtered = self.carnival_filtered_indices();
        if filtered.is_empty() {
            return;
        }
        self.carnival_cursor = (self.carnival_cursor + 1) % filtered.len();
        self.carnival_start_selected();
    }

    /// Indices into `ChallengerCatalog::embedded()` (`challengers` followed by `bosses`)
    /// matching current region filter tab.
    pub fn tour_filtered_indices(&self) -> Vec<usize> {
        let tab_id = tour_tab_id(self.tour_region_idx);
        (0..tour_total_entries())
            .filter(|&idx| {
                let Some(c) = tour_entry(idx) else {
                    return false;
                };
                if tab_id == "all" {
                    true
                } else if tab_id == "boss" {
                    c.is_boss()
                } else {
                    c.region() == tab_id
                }
            })
            .collect()
    }

    pub(super) fn sync_tour_difficulty_default(&mut self) {
        let filtered = self.tour_filtered_indices();
        if filtered.is_empty() {
            self.tour_cursor = 0;
            return;
        }
        if self.tour_cursor >= filtered.len() {
            self.tour_cursor = 0;
        }
        let idx = filtered[self.tour_cursor];
        if let Some(ch) = tour_entry(idx) {
            self.ai_difficulty = ch.difficulty_default();
        }
    }

    pub fn tour_start_selected(&mut self) {
        let filtered = self.tour_filtered_indices();
        let Some(&idx) = filtered.get(self.tour_cursor.min(filtered.len().saturating_sub(1)))
        else {
            return;
        };
        if let Some(ch) = tour_entry(idx) {
            let npc_id = ch.npc_id().to_string();
            self.start_tour_match(&npc_id, true);
        }
    }

    pub fn current_p2_preset_name(&self) -> &str {
        self.catalog
            .presets()
            .get(self.menu_p2_preset)
            .map(|p| p.name.as_str())
            .unwrap_or("摧毁与替换")
    }

    /// Return filtered and sorted catalog card IDs for Codex browsing.
    pub fn codex_filtered_ids(&self) -> Vec<CardId> {
        let q = self.codex_search.trim().to_ascii_lowercase();
        let q_num: Option<u16> = q.strip_prefix('#').unwrap_or(&q).parse().ok();

        self.catalog
            .all_cards()
            .filter(|card| self.codex_filter.matches(card))
            .filter(|card| {
                self.codex_synergy
                    .is_none_or(|arch| card_matches_synergy(card, arch))
            })
            .filter(|card| {
                if q.is_empty() {
                    return true;
                }
                if let Some(num) = q_num
                    && card.id == num
                {
                    return true;
                }
                let id_str = format!("{:03}", card.id);
                id_str.contains(&q)
                    || card.name.to_ascii_lowercase().contains(&q)
                    || card.short_name.to_ascii_lowercase().contains(&q)
                    || card.name_zh.to_lowercase().contains(&q)
                    || card
                        .localized_name(Locale::ZhTw)
                        .to_lowercase()
                        .contains(&q)
                    || card.localized_name(Locale::Ja).to_lowercase().contains(&q)
            })
            .map(|c| c.id)
            .collect()
    }

    /// Return grouped custom deck entries `(card_id, copy_count)` sorted by cost then ID.
    pub fn codex_grouped_deck(&self) -> Vec<(CardId, usize)> {
        let mut counts = std::collections::BTreeMap::<CardId, usize>::new();
        for &id in self.current_codex_deck() {
            *counts.entry(id).or_insert(0) += 1;
        }
        let mut list: Vec<(CardId, usize)> = counts.into_iter().collect();
        list.sort_by_key(|&(id, _)| {
            let def = self.card_def(id);
            let rank_key = def
                .map(|d| {
                    if d.placement == Placement::Replace {
                        4
                    } else {
                        d.cost
                    }
                })
                .unwrap_or(9);
            (rank_key, id)
        });
        list
    }

    pub fn codex_selected_card_id(&self) -> Option<CardId> {
        match self.codex_focus {
            CodexFocus::Catalog => {
                let ids = self.codex_filtered_ids();
                ids.get(self.codex_catalog_cursor.min(ids.len().saturating_sub(1)))
                    .copied()
            }
            CodexFocus::Deck => {
                let grouped = self.codex_grouped_deck();
                grouped
                    .get(self.codex_deck_cursor.min(grouped.len().saturating_sub(1)))
                    .map(|&(id, _)| id)
                    .or_else(|| self.codex_filtered_ids().first().copied())
            }
        }
    }

    pub(super) fn clamp_codex_cursors(&mut self) {
        let cat_len = self.codex_filtered_ids().len();
        if cat_len == 0 {
            self.codex_catalog_cursor = 0;
        } else if self.codex_catalog_cursor >= cat_len {
            self.codex_catalog_cursor = cat_len - 1;
        }
        let deck_len = self.codex_grouped_deck().len();
        if deck_len == 0 {
            self.codex_deck_cursor = 0;
        } else if self.codex_deck_cursor >= deck_len {
            self.codex_deck_cursor = deck_len - 1;
        }
    }

    pub fn codex_add_card(&mut self, id: CardId) {
        let Some(def) = self.card_def(id) else {
            return;
        };
        if def.rarity == Rarity::Token {
            self.status_line = tr4(
                self.locale,
                "衍生卡无法直接编入 15 张牌组（可跳转查看母牌）",
                "衍生卡無法直接編入 15 張牌組（可跳轉檢視母牌）",
                "Token cards cannot be added to a deck (jump to parent card)",
                "生成カードはデッキに追加できません（親カードを確認可能）",
            )
            .into();
            return;
        }
        let slot = self.codex_slot.min(CUSTOM_DECK_SLOTS - 1);
        if self.custom_decks[slot].cards.len() >= DECK_SIZE {
            self.status_line = tr4(
                self.locale,
                "牌组已满 15 张，请先移除其他卡牌",
                "牌組已滿 15 張，請先移除其他卡牌",
                "Deck already has 15 cards; remove a card first",
                "デッキは15枚満杯です。先に他のカードを外してください",
            )
            .into();
            return;
        }
        let max_copies = match def.rarity {
            Rarity::Legendary => 1,
            Rarity::Standard => 2,
            Rarity::Token => 0,
        };
        let current_copies = self.custom_decks[slot]
            .cards
            .iter()
            .filter(|&&c| c == id)
            .count();
        if current_copies >= max_copies {
            self.status_line = match self.locale {
                Locale::ZhCn => format!(
                    "{} 已达复制上限（最多 {max_copies} 张）",
                    self.card_name(id)
                ),
                Locale::ZhTw => format!(
                    "{} 已達複製上限（最多 {max_copies} 張）",
                    self.card_name(id)
                ),
                Locale::En => format!(
                    "{} reached copy limit (max {max_copies})",
                    self.card_name(id)
                ),
                Locale::Ja => format!(
                    "{} は上限枚数です（最大 {max_copies} 枚）",
                    self.card_name(id)
                ),
            };
            return;
        }
        if self.career_mode {
            let owned = usize::from(self.career_collection().owned(id));
            if current_copies >= owned {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "生涯卡池未拥有足够张数：{} ({owned}/{max_copies}) — 按 [Tab] 切自由卡池即可全卡组牌",
                        self.card_name(id)
                    ),
                    Locale::ZhTw => format!(
                        "生涯卡池未擁有足夠張數：{} ({owned}/{max_copies}) — 按 [Tab] 切自由卡池即可全卡組牌",
                        self.card_name(id)
                    ),
                    Locale::En => format!(
                        "Career Pool locked: {} owned {owned}/{max_copies} — press [Tab] for Free Pool (all cards open)",
                        self.card_name(id)
                    ),
                    Locale::Ja => format!(
                        "キャリア未所持：{} ({owned}/{max_copies}) — [Tab] でフリープール切替可",
                        self.card_name(id)
                    ),
                };
                return;
            }
        }
        self.custom_decks[slot].cards.push(id);
        let len = self.custom_decks[slot].cards.len();
        self.storage
            .set_custom_deck_slot(slot, self.custom_decks[slot].cards.clone());
        self.clamp_codex_cursors();
        self.status_line = match self.locale {
            Locale::ZhCn => format!("已加入 {}（当前 {len}/{DECK_SIZE} 张）", self.card_name(id)),
            Locale::ZhTw => format!("已加入 {}（目前 {len}/{DECK_SIZE} 張）", self.card_name(id)),
            Locale::En => format!("Added {} ({len}/{DECK_SIZE} cards)", self.card_name(id)),
            Locale::Ja => format!("{} を追加（{len}/{DECK_SIZE}枚）", self.card_name(id)),
        };
    }

    pub fn codex_remove_card(&mut self, id: CardId) {
        let slot = self.codex_slot.min(CUSTOM_DECK_SLOTS - 1);
        if let Some(pos) = self.custom_decks[slot].cards.iter().rposition(|&c| c == id) {
            self.custom_decks[slot].cards.remove(pos);
            let len = self.custom_decks[slot].cards.len();
            self.storage
                .set_custom_deck_slot(slot, self.custom_decks[slot].cards.clone());
            self.clamp_codex_cursors();
            self.status_line = match self.locale {
                Locale::ZhCn => {
                    format!("已移除 {}（当前 {len}/{DECK_SIZE} 张）", self.card_name(id))
                }
                Locale::ZhTw => {
                    format!("已移除 {}（目前 {len}/{DECK_SIZE} 張）", self.card_name(id))
                }
                Locale::En => {
                    format!("Removed {} ({len}/{DECK_SIZE} cards)", self.card_name(id))
                }
                Locale::Ja => {
                    format!("{} を除外（{len}/{DECK_SIZE}枚）", self.card_name(id))
                }
            };
        }
    }

    /// Jump `[T]` between a parent card and its derived token(s) in Codex.
    pub fn codex_jump_related_token_or_parent(&mut self) {
        let Some(current_id) = self.codex_selected_card_id() else {
            return;
        };
        let derived = derived_tokens_for_card_with_catalog(current_id, self.catalog);
        let parents = parent_cards_for_token_with_catalog(current_id, self.catalog);

        let target = if !derived.is_empty() {
            derived[0]
        } else if !parents.is_empty() {
            parents[0]
        } else {
            self.status_line = tr4(
                self.locale,
                "当前卡牌没有关联的母牌或衍生牌",
                "目前卡牌沒有關聯的母牌或衍生牌",
                "This card has no linked parent or derived token cards",
                "このカードに関連する親カードや生成カードはありません",
            )
            .into();
            return;
        };

        // Ensure target card is visible in catalog filter & focus catalog
        self.codex_filter = CodexFilter::All;
        self.codex_search.clear();
        self.codex_focus = CodexFocus::Catalog;
        let ids = self.codex_filtered_ids();
        if let Some(idx) = ids.iter().position(|&id| id == target) {
            self.codex_catalog_cursor = idx;
            self.status_line = match self.locale {
                Locale::ZhCn => format!("已跳转至关联卡牌 #{target:03} {}", self.card_name(target)),
                Locale::ZhTw => format!("已跳轉至關聯卡牌 #{target:03} {}", self.card_name(target)),
                Locale::En => format!(
                    "Jumped to linked card #{target:03} {}",
                    self.card_name(target)
                ),
                Locale::Ja => format!(
                    "関連カード #{target:03} {} へ移動しました",
                    self.card_name(target)
                ),
            };
        }
    }

    /// Encode current custom deck to `QBC1-` share code and emit OSC 52 clipboard sequence.
    pub fn codex_copy_share_code(&mut self) {
        match encode_deck_code_with_catalog(self.current_codex_deck(), self.catalog) {
            Ok(code) => {
                #[cfg(not(test))]
                {
                    let osc = format_osc52_clipboard(&code);
                    let mut out = std::io::stdout();
                    let _ = out.write_all(osc.as_bytes());
                    let _ = out.flush();
                }
                #[cfg(test)]
                {
                    let _ = format_osc52_clipboard(&code);
                }
                self.last_copied_code = Some(code.clone());
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("已生成并尝试 OSC 52 复制分享码：{code}"),
                    Locale::ZhTw => format!("已產生並嘗試 OSC 52 複製分享碼：{code}"),
                    Locale::En => format!("Copied QBC1 code (OSC 52): {code}"),
                    Locale::Ja => format!("QBC1コードを出力しました（OSC 52）：{code}"),
                };
            }
            Err(err) => {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("无法导出 QBC1- 分享码：{err}"),
                    Locale::ZhTw => format!("無法匯出 QBC1- 分享碼：{err}"),
                    Locale::En => format!("Cannot export QBC1 code: {err}"),
                    Locale::Ja => format!("QBC1コード出力失敗：{err}"),
                };
            }
        }
    }

    pub fn codex_import_share_code(&mut self, raw: &str) {
        match decode_deck_code_with_catalog(raw.trim(), self.catalog) {
            Ok(cards) => {
                let slot = self.codex_slot.min(CUSTOM_DECK_SLOTS - 1);
                self.custom_decks[slot].cards = cards.clone();
                self.storage.set_custom_deck_slot(slot, cards);
                self.codex_focus = CodexFocus::Deck;
                self.codex_deck_cursor = 0;
                self.clamp_codex_cursors();
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "已导入 QBC1- 到槽位 {}「{}」（15 张合法卡牌）！按 [S] 即可开战",
                        slot + 1,
                        self.custom_decks[slot].name
                    ),
                    Locale::ZhTw => format!(
                        "已匯入 QBC1- 到槽位 {}「{}」（15 張合法卡牌）！按 [S] 即可開戰",
                        slot + 1,
                        self.custom_decks[slot].name
                    ),
                    Locale::En => format!(
                        "Imported QBC1- into Slot {} \"{}\" (15 legal cards)! Press [S] to play",
                        slot + 1,
                        self.custom_decks[slot].name
                    ),
                    Locale::Ja => format!(
                        "QBC1-を枠 {}「{}」へ読込（15枚完成）！[S] ですぐ対戦",
                        slot + 1,
                        self.custom_decks[slot].name
                    ),
                };
            }
            Err(err) => {
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("导入 QBC1- 分享码失败：{err}"),
                    Locale::ZhTw => format!("匯入 QBC1- 分享碼失敗：{err}"),
                    Locale::En => format!("Failed to import QBC1 code: {err}"),
                    Locale::Ja => format!("QBC1コード読込失敗：{err}"),
                };
            }
        }
    }

    pub(super) fn on_tutorial_key(&mut self, code: KeyCode) {
        if self.tutorial_view == TutorialView::Select {
            match code {
                KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('h') | KeyCode::Char('H') => {
                    self.on_tutorial_action(InputAction::Cancel);
                }
                KeyCode::Char('w') | KeyCode::Char('W')
                    if self.storage.is_tutorial_all_completed() =>
                {
                    self.open_tour();
                    self.tour_region_idx = 1;
                    self.tour_cursor = 0;
                    self.sync_tour_difficulty_default();
                }
                KeyCode::Char(c) if ('1'..='5').contains(&c) => {
                    let idx = (c as usize) - ('1' as usize);
                    self.open_tutorial_lesson(idx);
                }
                KeyCode::F(n) if (1..=5).contains(&n) => {
                    self.open_tutorial_lesson((n - 1) as usize);
                }
                KeyCode::Tab => self.on_tutorial_action(InputAction::InspectBoard),
                KeyCode::Up | KeyCode::Char('k') => self.on_tutorial_action(InputAction::MoveUp),
                KeyCode::Down | KeyCode::Char('j') => {
                    self.on_tutorial_action(InputAction::MoveDown)
                }
                KeyCode::Left => self.on_tutorial_action(InputAction::MoveLeft),
                KeyCode::Right => self.on_tutorial_action(InputAction::MoveRight),
                KeyCode::Enter | KeyCode::Char(' ') => {
                    self.on_tutorial_action(InputAction::Confirm)
                }
                _ => {}
            }
            return;
        }

        let is_complete = self
            .tutorial_play
            .as_ref()
            .is_some_and(|p| p.session.is_lesson_complete());

        match code {
            KeyCode::F(n) if (1..=5).contains(&n) => {
                self.open_tutorial_lesson((n - 1) as usize);
                return;
            }
            KeyCode::Char('[') => {
                if let Some(cur) = self
                    .tutorial_play
                    .as_ref()
                    .map(|p| p.session.lesson_index())
                {
                    let prev = (cur + TUTORIAL_LESSON_COUNT - 1) % TUTORIAL_LESSON_COUNT;
                    self.open_tutorial_lesson(prev);
                }
                return;
            }
            KeyCode::Char(']') => {
                if let Some(cur) = self
                    .tutorial_play
                    .as_ref()
                    .map(|p| p.session.lesson_index())
                {
                    let next = (cur + 1) % TUTORIAL_LESSON_COUNT;
                    self.open_tutorial_lesson(next);
                }
                return;
            }
            KeyCode::Char('r') | KeyCode::Char('R') => {
                self.tutorial_retry_lesson();
                return;
            }
            _ => {}
        }

        if is_complete {
            match code {
                KeyCode::Left | KeyCode::Up => self.on_tutorial_action(InputAction::MoveLeft),
                KeyCode::Right | KeyCode::Down => self.on_tutorial_action(InputAction::MoveRight),
                KeyCode::Enter | KeyCode::Char(' ') => {
                    self.on_tutorial_action(InputAction::Confirm)
                }
                KeyCode::Char(c) if ('1'..='5').contains(&c) => {
                    let idx = (c as usize) - ('1' as usize);
                    self.open_tutorial_lesson(idx);
                }
                KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('h') | KeyCode::Char('H') => {
                    self.open_menu()
                }
                _ => {}
            }
            return;
        }

        if matches!(code, KeyCode::Esc | KeyCode::Backspace) {
            self.on_tutorial_action(InputAction::Cancel);
        }
    }

    pub(super) fn execute_tutorial_complete_button(&mut self, idx: usize) {
        match idx.min(2) {
            0 => self.tutorial_advance_or_challenge_nene(),
            1 => self.tutorial_retry_lesson(),
            _ => self.open_menu(),
        }
    }

    pub(super) fn on_tutorial_action(&mut self, action: InputAction) {
        if self.tutorial_view == TutorialView::Select {
            match action {
                InputAction::Cancel => {
                    if self.tutorial_select_focus_bar {
                        self.tutorial_select_focus_bar = false;
                    } else {
                        self.open_menu();
                    }
                }
                InputAction::InspectBoard => {
                    self.tutorial_select_focus_bar = !self.tutorial_select_focus_bar;
                }
                InputAction::MoveUp => {
                    if self.tutorial_select_focus_bar {
                        self.tutorial_select_focus_bar = false;
                    } else {
                        self.tutorial_select_cursor = self.tutorial_select_cursor.saturating_sub(1);
                    }
                }
                InputAction::MoveDown => {
                    if !self.tutorial_select_focus_bar {
                        if self.tutorial_select_cursor + 1 < TUTORIAL_LESSON_COUNT {
                            self.tutorial_select_cursor += 1;
                        } else {
                            self.tutorial_select_focus_bar = true;
                            self.tutorial_select_btn_cursor = 0;
                        }
                    }
                }
                InputAction::MoveLeft => {
                    self.tutorial_select_focus_bar = true;
                    self.tutorial_select_btn_cursor =
                        crate::widgets::button_bar::step_prev(self.tutorial_select_btn_cursor, 2);
                }
                InputAction::MoveRight => {
                    self.tutorial_select_focus_bar = true;
                    self.tutorial_select_btn_cursor =
                        crate::widgets::button_bar::step_next(self.tutorial_select_btn_cursor, 2);
                }
                InputAction::SelectSlot(idx) if idx < TUTORIAL_LESSON_COUNT => {
                    self.open_tutorial_lesson(idx);
                }
                InputAction::Confirm => {
                    if self.tutorial_select_focus_bar && self.tutorial_select_btn_cursor == 1 {
                        if self.storage.is_tutorial_all_completed() {
                            self.open_tour();
                            self.tour_region_idx = 1;
                            self.tour_cursor = 0;
                            self.sync_tour_difficulty_default();
                        } else {
                            self.open_menu();
                        }
                    } else {
                        let idx = self.tutorial_select_cursor;
                        self.open_tutorial_lesson(idx);
                    }
                }
                _ => {}
            }
            return;
        }

        let is_complete = self
            .tutorial_play
            .as_ref()
            .is_some_and(|p| p.session.is_lesson_complete());
        if is_complete {
            match action {
                InputAction::MoveLeft | InputAction::MoveUp => {
                    if let Some(ref mut play) = self.tutorial_play {
                        play.complete_cursor =
                            crate::widgets::button_bar::step_prev(play.complete_cursor, 3);
                    }
                }
                InputAction::MoveRight | InputAction::MoveDown => {
                    if let Some(ref mut play) = self.tutorial_play {
                        play.complete_cursor =
                            crate::widgets::button_bar::step_next(play.complete_cursor, 3);
                    }
                }
                InputAction::Confirm => {
                    let idx = self
                        .tutorial_play
                        .as_ref()
                        .map(|p| p.complete_cursor)
                        .unwrap_or(0);
                    self.execute_tutorial_complete_button(idx);
                }
                InputAction::Rematch => self.tutorial_retry_lesson(),
                InputAction::Cancel => self.open_menu(),
                _ => {}
            }
            return;
        }

        match action {
            InputAction::Rematch => {
                self.tutorial_retry_lesson();
                return;
            }
            InputAction::Pass => {
                self.tutorial_submit_action(TutorialExpectedAction::Pass);
                return;
            }
            InputAction::SelectSlot(idx) => {
                let hand_len = self
                    .tutorial_play
                    .as_ref()
                    .map(|p| p.session.game().hands[0].len())
                    .unwrap_or(0);
                if idx < hand_len {
                    self.tutorial_lock_hand_slot(idx);
                } else if idx < TUTORIAL_LESSON_COUNT {
                    self.open_tutorial_lesson(idx);
                }
                return;
            }
            _ => {}
        }

        let Some(play_state) = self.tutorial_play.as_ref().map(|p| p.play_state) else {
            return;
        };
        match play_state {
            PlayInputState::SelectCard => match action {
                InputAction::MoveLeft => {
                    if let Some(ref mut play) = self.tutorial_play {
                        play.hand_cursor = play.hand_cursor.saturating_sub(1);
                    }
                }
                InputAction::MoveRight => {
                    if let Some(ref mut play) = self.tutorial_play {
                        let len = play.session.game().hands[0].len();
                        if play.hand_cursor + 1 < len {
                            play.hand_cursor += 1;
                        }
                    }
                }
                // Strict Rebirth two-stage lock: Up/Down never jump out of hand dock!
                InputAction::MoveUp | InputAction::MoveDown => {}
                InputAction::Confirm => {
                    let expecting_pass = self
                        .tutorial_play
                        .as_ref()
                        .and_then(|p| p.session.expected_action())
                        .is_some_and(|e| e.is_pass());
                    let hand_empty = self
                        .tutorial_play
                        .as_ref()
                        .is_some_and(|p| p.session.game().hands[0].is_empty());
                    if expecting_pass && hand_empty {
                        self.tutorial_submit_action(TutorialExpectedAction::Pass);
                    } else if let Some(idx) = self.tutorial_play.as_ref().map(|p| p.hand_cursor) {
                        self.tutorial_lock_hand_slot(idx);
                    }
                }
                InputAction::InspectBoard => {
                    if let Some(ref mut play) = self.tutorial_play {
                        play.selected_hand = None;
                        play.play_state = PlayInputState::InspectBoard;
                    }
                }
                InputAction::Cancel => self.open_menu(),
                _ => {}
            },
            PlayInputState::PlaceCard => match action {
                InputAction::MoveUp => {
                    if let Some(ref mut play) = self.tutorial_play {
                        play.board_row = play.board_row.saturating_sub(1);
                    }
                }
                InputAction::MoveDown => {
                    if let Some(ref mut play) = self.tutorial_play
                        && play.board_row + 1 < ROWS
                    {
                        play.board_row += 1;
                    }
                }
                InputAction::MoveLeft => {
                    if let Some(ref mut play) = self.tutorial_play {
                        play.board_col = play.board_col.saturating_sub(1);
                    }
                }
                InputAction::MoveRight => {
                    if let Some(ref mut play) = self.tutorial_play
                        && play.board_col + 1 < COLS
                    {
                        play.board_col += 1;
                    }
                }
                InputAction::Confirm => {
                    if let Some((h_idx, r, c)) = self
                        .tutorial_play
                        .as_ref()
                        .and_then(|p| p.selected_hand.map(|h| (h, p.board_row, p.board_col)))
                    {
                        self.tutorial_submit_action(make_tutorial_play_action(h_idx, r, c));
                    }
                }
                InputAction::Cancel => {
                    if let Some(ref mut play) = self.tutorial_play {
                        play.selected_hand = None;
                        play.play_state = PlayInputState::SelectCard;
                    }
                }
                _ => {}
            },
            PlayInputState::InspectBoard => match action {
                InputAction::MoveUp => {
                    if let Some(ref mut play) = self.tutorial_play {
                        play.board_row = play.board_row.saturating_sub(1);
                    }
                }
                InputAction::MoveDown => {
                    if let Some(ref mut play) = self.tutorial_play
                        && play.board_row + 1 < ROWS
                    {
                        play.board_row += 1;
                    }
                }
                InputAction::MoveLeft => {
                    if let Some(ref mut play) = self.tutorial_play {
                        play.board_col = play.board_col.saturating_sub(1);
                    }
                }
                InputAction::MoveRight => {
                    if let Some(ref mut play) = self.tutorial_play
                        && play.board_col + 1 < COLS
                    {
                        play.board_col += 1;
                    }
                }
                InputAction::Cancel | InputAction::InspectBoard => {
                    if let Some(ref mut play) = self.tutorial_play {
                        play.play_state = PlayInputState::SelectCard;
                    }
                }
                _ => {}
            },
        }
    }

    pub(super) fn execute_hub_bar_button(&mut self, idx: usize) {
        let item = self.current_menu_item();
        let usable = self.active_deck_is_valid()
            && (!self.career_mode
                || item == MenuItem::FreeBattle
                || self.career_deck_validation(&self.active_deck_cards()).ok);
        match idx.min(3) {
            0 => self.activate_menu_item(item),
            1 => self.open_deck_picker(),
            2 => self.edit_active_deck_in_codex(),
            _ => {
                if self.career_mode && !usable {
                    self.equip_career_starter_deck();
                } else {
                    self.open_title();
                }
            }
        }
    }

    pub(super) fn on_menu_action(&mut self, action: InputAction) {
        if self.menu_history_open {
            let count = self.storage.data.recent_replays.len();
            match action {
                InputAction::Cancel => {
                    self.menu_history_open = false;
                }
                InputAction::MoveUp if count > 0 => {
                    self.menu_history_cursor = self.menu_history_cursor.saturating_sub(1);
                }
                InputAction::MoveDown if count > 0 => {
                    if self.menu_history_cursor + 1 < count {
                        self.menu_history_cursor += 1;
                    }
                }
                InputAction::Confirm if count > 0 => {
                    self.open_saved_replay(self.menu_history_cursor);
                }
                _ => {}
            }
            return;
        }

        if self.hub_focus_bar {
            match action {
                InputAction::MoveUp | InputAction::Cancel => {
                    self.hub_focus_bar = false;
                }
                InputAction::MoveLeft => {
                    self.hub_btn_cursor =
                        crate::widgets::button_bar::step_prev(self.hub_btn_cursor, 4);
                }
                InputAction::MoveRight => {
                    self.hub_btn_cursor =
                        crate::widgets::button_bar::step_next(self.hub_btn_cursor, 4);
                }
                InputAction::PrevTab => {
                    self.hub_focus_bar = false;
                    self.hub_category = self.hub_category.prev();
                    self.sync_menu_cursor_from_hub();
                }
                InputAction::NextTab => {
                    self.hub_focus_bar = false;
                    self.hub_category = self.hub_category.next();
                    self.sync_menu_cursor_from_hub();
                }
                InputAction::InspectBoard => {
                    self.hub_focus_bar = false;
                }
                InputAction::Confirm => {
                    let idx = self.hub_btn_cursor;
                    self.execute_hub_bar_button(idx);
                }
                _ => {}
            }
            return;
        }

        let cat_idx = self.hub_category.index();
        let cat_len = self.hub_category.items().len();
        match action {
            InputAction::Cancel => {
                self.open_title();
            }
            InputAction::MoveUp => {
                if self.hub_cursors[cat_idx] == 0 {
                    self.hub_cursors[cat_idx] = cat_len.saturating_sub(1);
                } else {
                    self.hub_cursors[cat_idx] -= 1;
                }
                self.sync_menu_cursor_from_hub();
            }
            InputAction::MoveDown => {
                if self.hub_cursors[cat_idx] + 1 < cat_len {
                    self.hub_cursors[cat_idx] += 1;
                    self.sync_menu_cursor_from_hub();
                } else {
                    self.hub_focus_bar = true;
                    self.hub_btn_cursor = 0;
                }
            }
            InputAction::MoveLeft | InputAction::PrevTab => {
                self.hub_category = self.hub_category.prev();
                self.sync_menu_cursor_from_hub();
            }
            InputAction::MoveRight | InputAction::NextTab => {
                self.hub_category = self.hub_category.next();
                self.sync_menu_cursor_from_hub();
            }
            InputAction::InspectBoard => {
                self.hub_focus_bar = true;
                self.hub_btn_cursor = self.hub_btn_cursor.min(3);
            }
            InputAction::Confirm => {
                let item = self.current_menu_item();
                self.activate_menu_item(item);
            }
            _ => {}
        }
    }

    pub(super) fn on_menu_key(&mut self, code: KeyCode) {
        if self.menu_history_open {
            let count = self.storage.data.recent_replays.len();
            match code {
                KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('r') | KeyCode::Char('R') => {
                    self.menu_history_open = false;
                }
                KeyCode::Up if count > 0 => {
                    self.menu_history_cursor = self.menu_history_cursor.saturating_sub(1);
                }
                KeyCode::Down | KeyCode::Char('j') if count > 0 => {
                    if self.menu_history_cursor + 1 < count {
                        self.menu_history_cursor += 1;
                    }
                }
                KeyCode::Enter | KeyCode::Char(' ') if count > 0 => {
                    self.open_saved_replay(self.menu_history_cursor);
                }
                _ => {}
            }
            return;
        }

        match code {
            KeyCode::Up => self.on_menu_action(InputAction::MoveUp),
            KeyCode::Down | KeyCode::Char('j') => self.on_menu_action(InputAction::MoveDown),
            KeyCode::Left => self.on_menu_action(InputAction::MoveLeft),
            KeyCode::Right => self.on_menu_action(InputAction::MoveRight),
            KeyCode::Esc | KeyCode::Backspace => self.on_menu_action(InputAction::Cancel),
            KeyCode::Char('[') => self.on_menu_action(InputAction::PrevTab),
            KeyCode::Char(']') => self.on_menu_action(InputAction::NextTab),
            KeyCode::Char('o') | KeyCode::Char('O') => {
                self.cycle_p2_deck(1);
            }
            KeyCode::Char('v') | KeyCode::Char('V') => {
                self.toggle_free_battle_hotseat();
            }
            KeyCode::Char('i') | KeyCode::Char('I') => {
                self.cycle_p2_engine_backend();
            }
            KeyCode::Char('x') | KeyCode::Char('X') => {
                if self.menu_hotseat_2p {
                    self.open_p2_deck_picker();
                } else {
                    self.cycle_p2_deck(1);
                }
            }
            KeyCode::Tab => {
                self.on_menu_action(InputAction::InspectBoard);
            }
            KeyCode::BackTab => {
                self.toggle_career_mode();
            }
            KeyCode::Char(c) if ('1'..='5').contains(&c) => {
                let idx = (c as usize) - ('1' as usize);
                let cat_idx = self.hub_category.index();
                if idx < self.hub_category.items().len() {
                    self.hub_cursors[cat_idx] = idx;
                    self.hub_focus_bar = false;
                    self.sync_menu_cursor_from_hub();
                }
            }
            KeyCode::Char('0') => {
                self.start_demo_showcase();
            }
            KeyCode::Char('z') | KeyCode::Char('Z') => {
                self.equip_career_starter_deck();
            }
            KeyCode::Char('t') | KeyCode::Char('T') => {
                self.cycle_theme_next();
            }
            KeyCode::Char('s') | KeyCode::Char('S') => {
                self.open_gold_saucer();
            }
            KeyCode::Char('d') | KeyCode::Char('D') => {
                self.open_deck_picker();
            }
            KeyCode::Char('e') | KeyCode::Char('E') => {
                self.edit_active_deck_in_codex();
            }
            KeyCode::Char('f') | KeyCode::Char('F') => {
                self.menu_first_player = self.menu_first_player.next();
                self.status_line = format!(
                    "{}{}",
                    tr4(
                        self.locale,
                        "先手设定切换为：",
                        "先手設定切換為：",
                        "First player: ",
                        "先攻設定："
                    ),
                    self.menu_first_player.label(self.locale)
                );
            }
            KeyCode::Char('a') | KeyCode::Char('A') => {
                self.ai_difficulty = next_difficulty(self.ai_difficulty);
                self.status_line = format!(
                    "{}{}",
                    tr4(
                        self.locale,
                        "AI 难度切换为：",
                        "AI 難度切換為：",
                        "AI difficulty: ",
                        "AI 難易度："
                    ),
                    difficulty_label(self.ai_difficulty, self.locale)
                );
            }
            KeyCode::Char('w') | KeyCode::Char('W') => {
                self.open_tour();
            }
            KeyCode::Char('p') | KeyCode::Char('P') => {
                self.open_carnival();
            }
            KeyCode::Char('r') | KeyCode::Char('R') => {
                self.open_menu_history();
            }
            KeyCode::Char('c') | KeyCode::Char('C') => {
                self.open_codex();
            }
            KeyCode::Char('h') | KeyCode::Char('H') => {
                self.open_honor();
            }
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                self.open_daily();
            }
            KeyCode::F(3) => self.open_expedition(),
            KeyCode::Char('u') | KeyCode::Char('U') => {
                self.open_draft();
            }
            KeyCode::Char('n') | KeyCode::Char('N') => {
                self.open_workshop();
            }
            KeyCode::Char('?') | KeyCode::F(2) => {
                self.open_tutorial();
            }
            KeyCode::Enter | KeyCode::Char(' ') => self.on_menu_action(InputAction::Confirm),
            _ => {}
        }
    }

    pub(super) fn on_carnival_import_input_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc => {
                self.carnival_import_buf.clear();
                self.carnival_import_mode = false;
            }
            KeyCode::Enter => {
                let raw = self.carnival_import_buf.clone();
                self.carnival_import_buf.clear();
                self.carnival_import_mode = false;
                self.carnival_import_qbp1(&raw);
            }
            KeyCode::Backspace => {
                self.carnival_import_buf.pop();
            }
            KeyCode::Char(ch) if self.carnival_import_buf.len() < 160 => {
                self.carnival_import_buf.push(ch);
            }
            _ => {}
        }
    }

    pub(super) fn on_carnival_select_action(&mut self, action: InputAction) {
        let count = self.carnival_filtered_indices().len();
        match action {
            InputAction::Cancel => {
                if self.carnival_select_focus_bar {
                    self.carnival_select_focus_bar = false;
                } else {
                    self.open_menu();
                }
            }
            InputAction::MoveUp => {
                if self.carnival_select_focus_bar {
                    self.carnival_select_focus_bar = false;
                } else if count > 0 {
                    self.carnival_cursor = self.carnival_cursor.saturating_sub(1);
                }
            }
            InputAction::MoveDown => {
                if !self.carnival_select_focus_bar {
                    if count > 0 && self.carnival_cursor + 1 < count {
                        self.carnival_cursor += 1;
                    } else {
                        self.carnival_select_focus_bar = true;
                        self.carnival_select_btn_cursor = 0;
                    }
                }
            }
            InputAction::MoveLeft => {
                self.carnival_select_focus_bar = true;
                self.carnival_select_btn_cursor =
                    crate::widgets::button_bar::step_prev(self.carnival_select_btn_cursor, 2);
            }
            InputAction::MoveRight => {
                self.carnival_select_focus_bar = true;
                self.carnival_select_btn_cursor =
                    crate::widgets::button_bar::step_next(self.carnival_select_btn_cursor, 2);
            }
            InputAction::InspectBoard => {
                self.carnival_select_focus_bar = !self.carnival_select_focus_bar;
            }
            InputAction::PrevTab => {
                self.carnival_filter = match self.carnival_filter {
                    CarnivalChapterFilter::All => CarnivalChapterFilter::Chapter12,
                    CarnivalChapterFilter::Chapter6 => CarnivalChapterFilter::All,
                    CarnivalChapterFilter::Chapter12 => CarnivalChapterFilter::Chapter6,
                };
                self.carnival_cursor = 0;
                self.carnival_select_focus_bar = false;
            }
            InputAction::NextTab => {
                self.carnival_filter = self.carnival_filter.next();
                self.carnival_cursor = 0;
                self.carnival_select_focus_bar = false;
            }
            InputAction::Confirm => {
                if self.carnival_select_focus_bar && self.carnival_select_btn_cursor == 1 {
                    self.carnival_import_buf.clear();
                    self.carnival_import_mode = true;
                } else {
                    self.carnival_start_selected();
                }
            }
            _ => {}
        }
    }

    pub(super) fn execute_carnival_result_button(&mut self, idx: usize) {
        match idx.min(3) {
            0 => self.carnival_retry(),
            1 => self.carnival_next_puzzle(),
            2 => self.carnival_export_qbp1(),
            _ => self.exit_carnival_play(),
        }
    }

    pub(super) fn on_carnival_key(&mut self, code: KeyCode) {
        if self.carnival_view == CarnivalView::Select {
            let filtered = self.carnival_filtered_indices();
            let count = filtered.len();
            match code {
                KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('h') | KeyCode::Char('H') => {
                    self.open_menu()
                }
                KeyCode::Up | KeyCode::Char('k') if count > 0 => {
                    self.on_carnival_select_action(InputAction::MoveUp);
                }
                KeyCode::Down | KeyCode::Char('j') if count > 0 => {
                    self.on_carnival_select_action(InputAction::MoveDown);
                }
                KeyCode::Left => self.on_carnival_select_action(InputAction::MoveLeft),
                KeyCode::Right => self.on_carnival_select_action(InputAction::MoveRight),
                KeyCode::Char('f') | KeyCode::Char('F') => {
                    self.on_carnival_select_action(InputAction::NextTab);
                }
                KeyCode::Tab => {
                    self.on_carnival_select_action(InputAction::InspectBoard);
                }
                KeyCode::Char('i') | KeyCode::Char('I') => {
                    self.carnival_import_buf.clear();
                    self.carnival_import_mode = true;
                }
                KeyCode::Enter | KeyCode::Char(' ') => {
                    self.on_carnival_select_action(InputAction::Confirm);
                }
                _ => {}
            }
            return;
        }

        // Play view
        let Some(phase) = self
            .carnival_play
            .as_ref()
            .map(|p| p.session.snapshot_with_catalog(self.catalog).phase)
        else {
            self.carnival_view = CarnivalView::Select;
            return;
        };

        if phase != Phase::Playing {
            match code {
                KeyCode::Left | KeyCode::Up => self.on_carnival_play_action(InputAction::MoveLeft),
                KeyCode::Right | KeyCode::Down => {
                    self.on_carnival_play_action(InputAction::MoveRight)
                }
                KeyCode::Enter | KeyCode::Char(' ') => {
                    self.on_carnival_play_action(InputAction::Confirm)
                }
                KeyCode::Char('r') | KeyCode::Char('R') => self.carnival_retry(),
                KeyCode::Char('n') | KeyCode::Char('N') => self.carnival_next_puzzle(),
                KeyCode::Char('e')
                | KeyCode::Char('E')
                | KeyCode::Char('c')
                | KeyCode::Char('C') => {
                    self.carnival_export_qbp1();
                }
                KeyCode::Esc | KeyCode::Backspace => {
                    self.exit_carnival_play();
                }
                _ => {}
            }
            return;
        }

        // Play view non-mapped convenience keys (gameplay movement/confirm/cancel/inspect/pass
        // are already dispatched via `resolve_gameplay_key` -> `on_carnival_play_action`)
        match code {
            KeyCode::Char('r') | KeyCode::Char('R') => self.carnival_retry(),
            KeyCode::Char('h') | KeyCode::Char('H') => self.carnival_compute_hint(),
            KeyCode::Char('e') | KeyCode::Char('E') | KeyCode::Char('c') | KeyCode::Char('C') => {
                self.carnival_export_qbp1();
            }
            _ => {}
        }
    }

    pub(super) fn on_carnival_play_action(&mut self, action: InputAction) {
        let Some(phase) = self
            .carnival_play
            .as_ref()
            .map(|p| p.session.snapshot_with_catalog(self.catalog).phase)
        else {
            self.carnival_view = CarnivalView::Select;
            return;
        };

        if phase != Phase::Playing {
            match action {
                InputAction::MoveLeft | InputAction::MoveUp => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        play.result_cursor =
                            crate::widgets::button_bar::step_prev(play.result_cursor, 4);
                    }
                }
                InputAction::MoveRight | InputAction::MoveDown => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        play.result_cursor =
                            crate::widgets::button_bar::step_next(play.result_cursor, 4);
                    }
                }
                InputAction::Confirm => {
                    let idx = self
                        .carnival_play
                        .as_ref()
                        .map(|p| p.result_cursor)
                        .unwrap_or(0);
                    self.execute_carnival_result_button(idx);
                }
                InputAction::Rematch => self.carnival_retry(),
                InputAction::Cancel => {
                    self.exit_carnival_play();
                }
                _ => {}
            }
            return;
        }

        match action {
            InputAction::Pass => {
                self.carnival_finish();
                return;
            }
            InputAction::Rematch => {
                self.carnival_retry();
                return;
            }
            InputAction::SelectSlot(idx) => {
                self.carnival_lock_hand_slot(idx);
                return;
            }
            _ => {}
        }

        let Some(state) = self.carnival_play.as_ref().map(|p| p.play_state) else {
            return;
        };
        match state {
            PlayInputState::SelectCard => match action {
                // Strictly stay in hand bar — Up/Down NEVER jump into the board!
                InputAction::MoveLeft => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        play.hand_cursor = play.hand_cursor.saturating_sub(1);
                    }
                }
                InputAction::MoveRight => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        let len = play.session.game().hands[0].len();
                        if play.hand_cursor + 1 < len {
                            play.hand_cursor += 1;
                        }
                    }
                }
                InputAction::MoveUp | InputAction::MoveDown => {}
                InputAction::Confirm => {
                    if let Some(idx) = self.carnival_play.as_ref().map(|p| p.hand_cursor) {
                        self.carnival_lock_hand_slot(idx);
                    }
                }
                InputAction::InspectBoard => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        play.selected_hand = None;
                        play.play_state = PlayInputState::InspectBoard;
                    }
                    let g = self.glyphs();
                    self.status_line = match self.locale {
                        Locale::ZhCn => {
                            format!("检视棋盘中 · 按 {}/{} 返回选牌", g.cancel(), g.inspect())
                        }
                        Locale::ZhTw => {
                            format!("檢視棋盤中 · 按 {}/{} 返回選牌", g.cancel(), g.inspect())
                        }
                        Locale::En => format!(
                            "Inspecting board · {}/{} to return",
                            g.cancel(),
                            g.inspect()
                        ),
                        Locale::Ja => {
                            format!("盤面確認中 · {}/{} で手札へ戻る", g.cancel(), g.inspect())
                        }
                    };
                }
                InputAction::Cancel => {
                    // Never exit puzzle directly on Esc — open pause confirmation menu!
                    self.pause_menu_open = true;
                    self.pause_menu_cursor = 0;
                }
                _ => {}
            },
            PlayInputState::PlaceCard => match action {
                // Strictly clamped inside 3x5 board — bottom row Down NEVER drops to hand!
                InputAction::MoveUp => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        play.board_row = play.board_row.saturating_sub(1);
                    }
                }
                InputAction::MoveDown => {
                    if let Some(play) = self.carnival_play.as_mut()
                        && play.board_row + 1 < ROWS
                    {
                        play.board_row += 1;
                    }
                }
                InputAction::MoveLeft => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        play.board_col = play.board_col.saturating_sub(1);
                    }
                }
                InputAction::MoveRight => {
                    if let Some(play) = self.carnival_play.as_mut()
                        && play.board_col + 1 < COLS
                    {
                        play.board_col += 1;
                    }
                }
                InputAction::Confirm => {
                    if let Some((r, c)) = self
                        .carnival_play
                        .as_ref()
                        .map(|p| (p.board_row, p.board_col))
                    {
                        self.carnival_play_selected(r, c);
                    }
                }
                InputAction::Cancel => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        play.selected_hand = None;
                        play.play_state = PlayInputState::SelectCard;
                    }
                    self.status_line = tr4(
                        self.locale,
                        "已取消选牌，回到手牌栏",
                        "已取消選牌，回到手牌欄",
                        "Unlocked card — back to hand",
                        "選択を解除し手札へ戻りました",
                    )
                    .into();
                }
                _ => {}
            },
            PlayInputState::InspectBoard => match action {
                InputAction::MoveUp => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        play.board_row = play.board_row.saturating_sub(1);
                    }
                }
                InputAction::MoveDown => {
                    if let Some(play) = self.carnival_play.as_mut()
                        && play.board_row + 1 < ROWS
                    {
                        play.board_row += 1;
                    }
                }
                InputAction::MoveLeft => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        play.board_col = play.board_col.saturating_sub(1);
                    }
                }
                InputAction::MoveRight => {
                    if let Some(play) = self.carnival_play.as_mut()
                        && play.board_col + 1 < COLS
                    {
                        play.board_col += 1;
                    }
                }
                InputAction::Cancel | InputAction::InspectBoard => {
                    if let Some(play) = self.carnival_play.as_mut() {
                        play.play_state = PlayInputState::SelectCard;
                    }
                    self.status_line = tr4(
                        self.locale,
                        "已退出检视模式，回到手牌栏",
                        "已退出檢視模式，回到手牌欄",
                        "Exited inspect mode — back to hand",
                        "盤面確認を終了し手札へ戻りました",
                    )
                    .into();
                }
                _ => {}
            },
        }
    }

    pub(super) fn carnival_lock_hand_slot(&mut self, idx: usize) {
        let Some(play) = self.carnival_play.as_mut() else {
            return;
        };
        if idx >= play.session.game().hands[0].len() {
            return;
        }
        play.hand_cursor = idx;
        play.selected_hand = Some(idx);
        play.play_state = PlayInputState::PlaceCard;
        let (sr, sc) = snap_board_cursor_to_legal(
            play.session.game(),
            self.catalog,
            Player::P1,
            idx,
            play.board_row,
            play.board_col,
        );
        play.board_row = sr;
        play.board_col = sc;
    }

    pub(super) fn on_tour_action(&mut self, action: InputAction) {
        if self.tour_view == TourViewMode::WorldMap {
            self.on_tour_map_action(action);
            return;
        }
        let tab_count = tour_tab_count().max(1);
        let count = self.tour_filtered_indices().len();
        if matches!(action, InputAction::PrevTab | InputAction::NextTab) {
            self.tour_region_idx = if action == InputAction::PrevTab {
                (self.tour_region_idx + tab_count - 1) % tab_count
            } else {
                (self.tour_region_idx + 1) % tab_count
            };
            self.tour_cursor = 0;
            self.tour_focus_bar = false;
            self.sync_tour_difficulty_default();
            return;
        }
        if self.tour_focus_bar {
            match action {
                InputAction::MoveUp | InputAction::Cancel | InputAction::InspectBoard => {
                    self.tour_focus_bar = false;
                }
                InputAction::MoveLeft => {
                    self.tour_btn_cursor =
                        crate::widgets::button_bar::step_prev(self.tour_btn_cursor, 3);
                }
                InputAction::MoveRight => {
                    self.tour_btn_cursor =
                        crate::widgets::button_bar::step_next(self.tour_btn_cursor, 3);
                }
                InputAction::Confirm => match self.tour_btn_cursor.min(2) {
                    0 => self.tour_start_selected(),
                    1 => self.open_deck_picker(),
                    _ => self.edit_active_deck_in_codex(),
                },
                _ => {}
            }
            return;
        }
        match action {
            InputAction::Cancel => self.return_tour_to_world_map(),
            InputAction::InspectBoard => {
                self.tour_focus_bar = true;
            }
            InputAction::MoveLeft => {
                self.tour_region_idx = (self.tour_region_idx + tab_count - 1) % tab_count;
                self.tour_cursor = 0;
                self.sync_tour_difficulty_default();
            }
            InputAction::MoveRight => {
                self.tour_region_idx = (self.tour_region_idx + 1) % tab_count;
                self.tour_cursor = 0;
                self.sync_tour_difficulty_default();
            }
            InputAction::MoveUp if count > 0 => {
                self.tour_cursor = self.tour_cursor.saturating_sub(1);
                self.sync_tour_difficulty_default();
            }
            InputAction::MoveDown => {
                if count > 0 && self.tour_cursor + 1 < count {
                    self.tour_cursor += 1;
                    self.sync_tour_difficulty_default();
                } else {
                    self.tour_focus_bar = true;
                    self.tour_btn_cursor = 0;
                }
            }
            InputAction::Confirm => {
                self.tour_start_selected();
            }
            _ => {}
        }
    }

    fn on_tour_map_action(&mut self, action: InputAction) {
        let node_count = GaiaMapCatalog::embedded().nodes().len().max(1);
        let btns = self.tour_map_buttons();
        let btn_count = btns.len().max(1);

        if matches!(action, InputAction::PrevTab | InputAction::NextTab) {
            let next = if action == InputAction::PrevTab {
                (self.tour_map_node_idx + node_count - 1) % node_count
            } else {
                (self.tour_map_node_idx + 1) % node_count
            };
            self.tour_focus_bar = false;
            self.select_tour_map_node(next);
            return;
        }

        if self.tour_focus_bar {
            match action {
                InputAction::MoveUp | InputAction::Cancel | InputAction::InspectBoard => {
                    self.tour_focus_bar = false;
                }
                InputAction::MoveLeft => {
                    self.tour_map_btn_cursor =
                        crate::widgets::button_bar::step_prev(self.tour_map_btn_cursor, btn_count);
                }
                InputAction::MoveRight => {
                    self.tour_map_btn_cursor =
                        crate::widgets::button_bar::step_next(self.tour_map_btn_cursor, btn_count);
                }
                InputAction::Confirm => {
                    if let Some(&btn_action) = btns.get(self.tour_map_btn_cursor.min(btn_count - 1))
                    {
                        self.execute_tour_map_button(btn_action);
                    }
                }
                _ => {}
            }
            return;
        }

        match action {
            InputAction::Cancel => self.open_menu(),
            InputAction::InspectBoard => {
                self.tour_focus_bar = true;
                self.tour_map_btn_cursor = self.tour_map_btn_cursor.min(btn_count - 1);
            }
            InputAction::MoveLeft => {
                self.tour_map_spatial_step(-1.0, 0.0);
            }
            InputAction::MoveRight => {
                self.tour_map_spatial_step(1.0, 0.0);
            }
            InputAction::MoveUp => {
                self.tour_map_spatial_step(0.0, -1.0);
            }
            InputAction::MoveDown => {
                if !self.tour_map_spatial_step(0.0, 1.0) {
                    self.tour_focus_bar = true;
                    self.tour_map_btn_cursor = 0;
                }
            }
            InputAction::Confirm => {
                self.enter_tour_map_region();
            }
            _ => {}
        }
    }

    pub(super) fn on_tour_key(&mut self, code: KeyCode) {
        if self.tour_view == TourViewMode::WorldMap {
            match code {
                KeyCode::Esc | KeyCode::Backspace => self.on_tour_action(InputAction::Cancel),
                KeyCode::Char('h') | KeyCode::Char('H') => self.open_menu(),
                KeyCode::Char('[') => self.on_tour_action(InputAction::PrevTab),
                KeyCode::Char(']') => self.on_tour_action(InputAction::NextTab),
                KeyCode::Left => self.on_tour_action(InputAction::MoveLeft),
                KeyCode::Right => self.on_tour_action(InputAction::MoveRight),
                KeyCode::Up => self.on_tour_action(InputAction::MoveUp),
                KeyCode::Down => self.on_tour_action(InputAction::MoveDown),
                KeyCode::Tab => self.on_tour_action(InputAction::InspectBoard),
                KeyCode::Char('j') | KeyCode::Char('J') => self.cycle_tour_map_projection(),
                KeyCode::Char('+') | KeyCode::Char('=') => self.tour_map_zoom_by(1.25),
                KeyCode::Char('-') | KeyCode::Char('_') => self.tour_map_zoom_by(1.0 / 1.25),
                KeyCode::Char('0') => self.tour_map_reset_camera(),
                KeyCode::Char('t') | KeyCode::Char('T') => {
                    if let Some(lm) = GaiaMapCatalog::embedded()
                        .nodes()
                        .get(self.tour_map_node_idx)
                        .and_then(|n| n.linked_mode)
                    {
                        self.open_tour_landmark(lm);
                    }
                }
                KeyCode::Char('d') | KeyCode::Char('D') => self.open_deck_picker(),
                KeyCode::Char('e') | KeyCode::Char('E') => self.edit_active_deck_in_codex(),
                KeyCode::Enter | KeyCode::Char(' ') => self.on_tour_action(InputAction::Confirm),
                _ => {}
            }
            return;
        }
        match code {
            KeyCode::Esc | KeyCode::Backspace => self.on_tour_action(InputAction::Cancel),
            KeyCode::Char('h') | KeyCode::Char('H') => self.open_menu(),
            KeyCode::Left | KeyCode::Char('[') => self.on_tour_action(InputAction::MoveLeft),
            KeyCode::Right | KeyCode::Char(']') => self.on_tour_action(InputAction::MoveRight),
            KeyCode::Tab => self.on_tour_action(InputAction::InspectBoard),
            KeyCode::Up | KeyCode::Char('k') => self.on_tour_action(InputAction::MoveUp),
            KeyCode::Down | KeyCode::Char('j') => self.on_tour_action(InputAction::MoveDown),
            KeyCode::Char('d') | KeyCode::Char('D') => {
                self.open_deck_picker();
            }
            KeyCode::Char('e') | KeyCode::Char('E') => {
                self.edit_active_deck_in_codex();
            }
            KeyCode::Char('z') | KeyCode::Char('Z') => {
                self.equip_career_starter_deck();
            }
            KeyCode::Char('p') | KeyCode::Char('P') => {
                let n = self.catalog.presets().len().max(1);
                let next_p = (self.menu_p1_preset + 1) % n;
                self.set_active_deck(ActiveDeckRef::Preset(next_p));
            }
            KeyCode::Char('f') | KeyCode::Char('F') => {
                self.menu_first_player = self.menu_first_player.next();
            }
            KeyCode::Char('a') | KeyCode::Char('A') => {
                self.ai_difficulty = next_difficulty(self.ai_difficulty);
            }
            KeyCode::Enter | KeyCode::Char(' ') => self.on_tour_action(InputAction::Confirm),
            _ => {}
        }
    }

    pub(super) fn on_tournament_action(&mut self, action: InputAction) {
        let total = TournamentCatalog::embedded().rounds().len().max(1);
        if self.tournament_focus_bar {
            match action {
                InputAction::MoveUp | InputAction::Cancel | InputAction::InspectBoard => {
                    self.tournament_focus_bar = false;
                }
                InputAction::MoveLeft => {
                    self.tournament_btn_cursor =
                        crate::widgets::button_bar::step_prev(self.tournament_btn_cursor, 3);
                }
                InputAction::MoveRight => {
                    self.tournament_btn_cursor =
                        crate::widgets::button_bar::step_next(self.tournament_btn_cursor, 3);
                }
                InputAction::Confirm => match self.tournament_btn_cursor.min(2) {
                    0 => self.resume_or_advance_tournament(),
                    1 => {
                        if self
                            .tournament_session
                            .as_ref()
                            .is_some_and(|s| s.snapshot().can_retry)
                        {
                            self.tournament_concede_current();
                        } else if self.tournament_session.is_some() {
                            self.abandon_tournament();
                        } else {
                            self.start_new_tournament();
                        }
                    }
                    _ => self.open_deck_picker(),
                },
                _ => {}
            }
            return;
        }
        match action {
            InputAction::Cancel => self.open_menu(),
            InputAction::MoveUp => {
                self.tournament_cursor = self.tournament_cursor.saturating_sub(1);
            }
            InputAction::MoveDown => {
                if self.tournament_cursor + 1 < total {
                    self.tournament_cursor += 1;
                } else {
                    self.tournament_focus_bar = true;
                    self.tournament_btn_cursor = 0;
                }
            }
            InputAction::MoveLeft => {
                self.tournament_focus_bar = true;
                self.tournament_btn_cursor =
                    crate::widgets::button_bar::step_prev(self.tournament_btn_cursor, 3);
            }
            InputAction::InspectBoard => {
                self.tournament_focus_bar = true;
            }
            InputAction::MoveRight => {
                self.tournament_focus_bar = true;
                self.tournament_btn_cursor =
                    crate::widgets::button_bar::step_next(self.tournament_btn_cursor, 3);
            }
            InputAction::Confirm => self.resume_or_advance_tournament(),
            _ => {}
        }
    }

    pub(super) fn on_tournament_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('h') | KeyCode::Char('H') => {
                self.open_menu()
            }
            KeyCode::Up => self.on_tournament_action(InputAction::MoveUp),
            KeyCode::Down | KeyCode::Char('j') => self.on_tournament_action(InputAction::MoveDown),
            KeyCode::Left => self.on_tournament_action(InputAction::MoveLeft),
            KeyCode::Right => self.on_tournament_action(InputAction::MoveRight),
            KeyCode::Tab => self.on_tournament_action(InputAction::InspectBoard),
            KeyCode::Char('d') | KeyCode::Char('D') => self.open_deck_picker(),
            KeyCode::Char('e') | KeyCode::Char('E') => self.edit_active_deck_in_codex(),
            KeyCode::Char('z') | KeyCode::Char('Z') => self.equip_career_starter_deck(),
            KeyCode::Char('n') | KeyCode::Char('N') => self.start_new_tournament(),
            KeyCode::Char('x') | KeyCode::Char('X') => {
                if self
                    .tournament_session
                    .as_ref()
                    .is_some_and(|s| s.snapshot().can_retry)
                {
                    self.tournament_concede_current();
                } else {
                    self.abandon_tournament();
                }
            }
            KeyCode::Enter | KeyCode::Char(' ') => self.on_tournament_action(InputAction::Confirm),
            _ => {}
        }
    }

    pub(super) fn on_gold_saucer_action(&mut self, action: InputAction) {
        let count = match self.gold_saucer_tab {
            GoldSaucerTab::Challenges => GoldSaucerCatalog::embedded().challenges().len(),
            GoldSaucerTab::Survival => GoldSaucerCatalog::embedded().survival_challenges().len(),
        };
        let has_secondary = self.gold_saucer_tab == GoldSaucerTab::Survival
            && self
                .survival_session
                .as_ref()
                .is_some_and(|s| !s.status().is_finished());
        let btn_count = if has_secondary { 3 } else { 2 };

        if matches!(action, InputAction::PrevTab | InputAction::NextTab) {
            self.gold_saucer_focus_bar = false;
            self.gold_saucer_tab = match self.gold_saucer_tab {
                GoldSaucerTab::Challenges => GoldSaucerTab::Survival,
                GoldSaucerTab::Survival => GoldSaucerTab::Challenges,
            };
            self.gold_saucer_cursor = 0;
            return;
        }

        if self.gold_saucer_focus_bar {
            match action {
                InputAction::MoveUp | InputAction::Cancel => {
                    self.gold_saucer_focus_bar = false;
                }
                InputAction::MoveLeft => {
                    self.gold_saucer_btn_cursor = crate::widgets::button_bar::step_prev(
                        self.gold_saucer_btn_cursor,
                        btn_count,
                    );
                }
                InputAction::MoveRight => {
                    self.gold_saucer_btn_cursor = crate::widgets::button_bar::step_next(
                        self.gold_saucer_btn_cursor,
                        btn_count,
                    );
                }
                InputAction::InspectBoard => {
                    self.gold_saucer_focus_bar = false;
                    self.gold_saucer_tab = match self.gold_saucer_tab {
                        GoldSaucerTab::Challenges => GoldSaucerTab::Survival,
                        GoldSaucerTab::Survival => GoldSaucerTab::Challenges,
                    };
                    self.gold_saucer_cursor = 0;
                }
                InputAction::Confirm => {
                    let sel = self.gold_saucer_btn_cursor.min(btn_count - 1);
                    if sel == 0 {
                        self.gold_saucer_launch_selected();
                    } else if has_secondary && sel == 1 {
                        self.abandon_survival();
                    } else {
                        self.open_deck_picker();
                    }
                }
                _ => {}
            }
            return;
        }

        match action {
            InputAction::Cancel => self.open_menu(),
            InputAction::InspectBoard | InputAction::MoveLeft | InputAction::MoveRight => {
                self.gold_saucer_tab = match self.gold_saucer_tab {
                    GoldSaucerTab::Challenges => GoldSaucerTab::Survival,
                    GoldSaucerTab::Survival => GoldSaucerTab::Challenges,
                };
                self.gold_saucer_cursor = 0;
            }
            InputAction::MoveUp if count > 0 => {
                self.gold_saucer_cursor = self.gold_saucer_cursor.saturating_sub(1);
            }
            InputAction::MoveDown => {
                if count > 0 && self.gold_saucer_cursor + 1 < count {
                    self.gold_saucer_cursor += 1;
                } else {
                    self.gold_saucer_focus_bar = true;
                    self.gold_saucer_btn_cursor = 0;
                }
            }
            InputAction::Confirm => self.gold_saucer_launch_selected(),
            _ => {}
        }
    }

    pub(super) fn gold_saucer_launch_selected(&mut self) {
        match self.gold_saucer_tab {
            GoldSaucerTab::Challenges => {
                let list = GoldSaucerCatalog::embedded().challenges();
                if let Some(ch) =
                    list.get(self.gold_saucer_cursor.min(list.len().saturating_sub(1)))
                {
                    let id = ch.id.clone();
                    self.start_gold_saucer_challenge(&id, true);
                }
            }
            GoldSaucerTab::Survival => {
                let list = GoldSaucerCatalog::embedded().survival_challenges();
                if let Some(def) =
                    list.get(self.gold_saucer_cursor.min(list.len().saturating_sub(1)))
                {
                    let selected_id = def.id.clone();
                    let matches_active = self.survival_session.as_ref().is_some_and(|s| {
                        s.challenge_id() == selected_id && !s.status().is_finished()
                    });
                    if matches_active {
                        self.resume_or_advance_survival();
                    } else {
                        self.start_new_survival(&selected_id);
                    }
                }
            }
        }
    }

    pub(super) fn on_gold_saucer_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('h') | KeyCode::Char('H') => {
                self.open_menu()
            }
            KeyCode::Tab => self.on_gold_saucer_action(InputAction::InspectBoard),
            KeyCode::Left => self.on_gold_saucer_action(InputAction::MoveLeft),
            KeyCode::Right => self.on_gold_saucer_action(InputAction::MoveRight),
            KeyCode::Up => self.on_gold_saucer_action(InputAction::MoveUp),
            KeyCode::Down | KeyCode::Char('j') => self.on_gold_saucer_action(InputAction::MoveDown),
            KeyCode::Char('d') | KeyCode::Char('D') => self.open_deck_picker(),
            KeyCode::Char('e') | KeyCode::Char('E') => self.edit_active_deck_in_codex(),
            KeyCode::Char('z') | KeyCode::Char('Z') => self.equip_career_starter_deck(),
            KeyCode::Char('x') | KeyCode::Char('X')
                if self.gold_saucer_tab == GoldSaucerTab::Survival =>
            {
                self.abandon_survival();
            }
            KeyCode::Char('n') | KeyCode::Char('N')
                if self.gold_saucer_tab == GoldSaucerTab::Survival =>
            {
                let list = GoldSaucerCatalog::embedded().survival_challenges();
                if let Some(def) =
                    list.get(self.gold_saucer_cursor.min(list.len().saturating_sub(1)))
                {
                    let id = def.id.clone();
                    self.start_new_survival(&id);
                }
            }
            KeyCode::Enter | KeyCode::Char(' ') => self.on_gold_saucer_action(InputAction::Confirm),
            _ => {}
        }
    }

    pub(super) fn on_honor_action(&mut self, action: InputAction) {
        match action {
            InputAction::Cancel => self.exit_honor_screen(),
            InputAction::MoveLeft
            | InputAction::MoveRight
            | InputAction::MoveUp
            | InputAction::MoveDown
            | InputAction::InspectBoard => {
                self.honor_btn_cursor = 1 - self.honor_btn_cursor.min(1);
            }
            InputAction::Confirm => {
                if self.honor_btn_cursor == 1 {
                    self.open_honor_reset_confirm();
                } else {
                    self.exit_honor_screen();
                }
            }
            _ => {}
        }
    }

    pub(super) fn on_honor_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('h') | KeyCode::Char('H') => {
                self.exit_honor_screen();
            }
            KeyCode::Char('R') => {
                self.open_honor_reset_confirm();
            }
            _ => {}
        }
    }

    pub(super) fn on_daily_action(&mut self, action: InputAction) {
        match action {
            InputAction::Cancel => {
                if self.daily_focus_bar {
                    self.daily_focus_bar = false;
                } else {
                    self.open_menu();
                }
            }
            InputAction::MoveUp => {
                if self.daily_focus_bar && self.daily_btn_cursor == 0 {
                    self.daily_btn_cursor = 1;
                } else {
                    self.daily_focus_bar = false;
                }
            }
            InputAction::MoveDown => {
                if !self.daily_focus_bar {
                    self.daily_focus_bar = true;
                    self.daily_btn_cursor = 1;
                } else {
                    self.daily_btn_cursor = 0;
                }
            }
            InputAction::MoveLeft => {
                if self.daily_focus_bar {
                    self.daily_btn_cursor = 1 - self.daily_btn_cursor.min(1);
                } else {
                    self.daily_shift_date(-1);
                }
            }
            InputAction::MoveRight => {
                if self.daily_focus_bar {
                    self.daily_btn_cursor = 1 - self.daily_btn_cursor.min(1);
                } else {
                    self.daily_shift_date(1);
                }
            }
            InputAction::PrevTab => {
                self.daily_focus_bar = false;
                self.daily_shift_date(-1);
            }
            InputAction::NextTab => {
                self.daily_focus_bar = false;
                self.daily_shift_date(1);
            }
            InputAction::InspectBoard => {
                self.daily_focus_bar = !self.daily_focus_bar;
            }
            InputAction::Confirm => {
                if self.daily_focus_bar && self.daily_btn_cursor == 1 {
                    self.daily_toggle_deck_mode();
                } else {
                    self.start_daily_challenge(
                        self.daily_selected_date,
                        self.daily_use_shared_deck,
                    );
                }
            }
            _ => {}
        }
    }

    pub(super) fn on_daily_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc | KeyCode::Backspace => self.on_daily_action(InputAction::Cancel),
            KeyCode::Left => self.on_daily_action(InputAction::MoveLeft),
            KeyCode::Right => self.on_daily_action(InputAction::MoveRight),
            KeyCode::Up => self.on_daily_action(InputAction::MoveUp),
            KeyCode::Down => self.on_daily_action(InputAction::MoveDown),
            KeyCode::Char('t') | KeyCode::Char('T') => self.daily_jump_today(),
            KeyCode::Char('u') | KeyCode::Char('U') => self.daily_toggle_deck_mode(),
            KeyCode::Tab => self.on_daily_action(InputAction::InspectBoard),
            KeyCode::Char('d') | KeyCode::Char('D') => self.open_deck_picker(),
            KeyCode::Enter | KeyCode::Char(' ') => self.on_daily_action(InputAction::Confirm),
            _ => {}
        }
    }

    pub(super) fn on_draft_action(&mut self, action: InputAction) {
        let is_drafting = self
            .draft_session
            .as_ref()
            .is_some_and(|s| s.phase() == DraftPhase::Drafting);
        match action {
            InputAction::Cancel => {
                if self.draft_focus_bar {
                    self.draft_focus_bar = false;
                } else {
                    self.open_menu();
                }
            }
            InputAction::SelectSlot(idx) if is_drafting && idx < 3 => {
                self.draft_focus_bar = false;
                self.draft_choice_cursor = idx;
                self.draft_pick_choice(idx);
            }
            InputAction::MoveDown => {
                if !self.draft_focus_bar {
                    self.draft_focus_bar = true;
                    self.draft_btn_cursor = 1;
                } else {
                    self.draft_btn_cursor = 1 - self.draft_btn_cursor.min(1);
                }
            }
            InputAction::MoveUp => {
                if is_drafting {
                    self.draft_focus_bar = false;
                } else {
                    self.draft_focus_bar = true;
                    self.draft_btn_cursor = 0;
                }
            }
            InputAction::MoveLeft => {
                if is_drafting && !self.draft_focus_bar {
                    self.draft_choice_cursor = (self.draft_choice_cursor + 2) % 3;
                } else {
                    self.draft_focus_bar = true;
                    self.draft_btn_cursor = 1 - self.draft_btn_cursor.min(1);
                }
            }
            InputAction::MoveRight => {
                if is_drafting && !self.draft_focus_bar {
                    self.draft_choice_cursor = (self.draft_choice_cursor + 1) % 3;
                } else {
                    self.draft_focus_bar = true;
                    self.draft_btn_cursor = 1 - self.draft_btn_cursor.min(1);
                }
            }
            InputAction::Confirm => {
                if self.draft_focus_bar && self.draft_btn_cursor == 1 {
                    self.open_draft_abandon_confirm();
                } else {
                    self.draft_primary_action();
                }
            }
            _ => {}
        }
    }

    pub(super) fn on_draft_key(&mut self, code: KeyCode) {
        let is_drafting = self
            .draft_session
            .as_ref()
            .is_some_and(|s| s.phase() == DraftPhase::Drafting);
        match code {
            KeyCode::Esc | KeyCode::Backspace => self.on_draft_action(InputAction::Cancel),
            KeyCode::Left => self.on_draft_action(InputAction::MoveLeft),
            KeyCode::Right => self.on_draft_action(InputAction::MoveRight),
            KeyCode::Up => self.on_draft_action(InputAction::MoveUp),
            KeyCode::Down => self.on_draft_action(InputAction::MoveDown),
            KeyCode::Char('1') if is_drafting => {
                self.draft_choice_cursor = 0;
                self.draft_pick_choice(0);
            }
            KeyCode::Char('2') if is_drafting => {
                self.draft_choice_cursor = 1;
                self.draft_pick_choice(1);
            }
            KeyCode::Char('3') if is_drafting => {
                self.draft_choice_cursor = 2;
                self.draft_pick_choice(2);
            }
            KeyCode::Char('x') | KeyCode::Char('X') => {
                self.open_draft_abandon_confirm();
            }
            KeyCode::Enter | KeyCode::Char(' ') => self.on_draft_action(InputAction::Confirm),
            _ => {}
        }
    }

    pub(super) fn on_codex_action(&mut self, action: InputAction) {
        match action {
            InputAction::MoveUp => self.on_codex_key(KeyCode::Up),
            InputAction::MoveDown => self.on_codex_key(KeyCode::Down),
            InputAction::MoveLeft => self.on_codex_key(KeyCode::Left),
            InputAction::MoveRight => self.on_codex_key(KeyCode::Right),
            InputAction::Confirm => self.on_codex_key(KeyCode::Enter),
            InputAction::Cancel => self.exit_collection_screen(),
            InputAction::InspectBoard => self.on_codex_key(KeyCode::Tab),
            InputAction::PrevTab | InputAction::NextTab => self.open_gallery(),
            _ => {}
        }
    }

    pub(super) fn on_replay_action(&mut self, action: InputAction) {
        match action {
            InputAction::MoveUp => self.on_replay_key(KeyCode::Up),
            InputAction::MoveDown => self.on_replay_key(KeyCode::Down),
            InputAction::MoveLeft => self.on_replay_key(KeyCode::Left),
            InputAction::MoveRight => self.on_replay_key(KeyCode::Right),
            InputAction::Confirm => self.on_replay_key(KeyCode::Right),
            InputAction::Cancel => self.on_replay_key(KeyCode::Esc),
            _ => {}
        }
    }

    pub(super) fn on_gallery_action(&mut self, action: InputAction) {
        match action {
            InputAction::MoveUp => self.on_gallery_key(KeyCode::Up),
            InputAction::MoveDown => self.on_gallery_key(KeyCode::Down),
            InputAction::MoveLeft => self.on_gallery_key(KeyCode::Left),
            InputAction::MoveRight => self.on_gallery_key(KeyCode::Right),
            InputAction::Confirm => self.on_gallery_key(KeyCode::Char('s')),
            InputAction::Cancel => self.exit_collection_screen(),
            InputAction::PrevTab | InputAction::NextTab => self.open_codex(),
            _ => {}
        }
    }

    pub(super) fn on_workshop_key(&mut self, code: KeyCode) {
        if self.workshop.modal != WorkshopModal::None {
            self.on_workshop_modal_key(code);
            return;
        }
        let r = self.workshop.row;
        let c = self.workshop.col;
        let owner = self.workshop.edit_owner;

        match code {
            KeyCode::Esc => self.open_menu(),
            KeyCode::Up => self.workshop.row = r.saturating_sub(1),
            KeyCode::Down => {
                if r + 1 < ROWS {
                    self.workshop.row = r + 1;
                }
            }
            KeyCode::Left => self.workshop.col = c.saturating_sub(1),
            KeyCode::Right => {
                if c + 1 < COLS {
                    self.workshop.col = c + 1;
                }
            }
            KeyCode::Char('f') | KeyCode::Char('F') | KeyCode::Tab => {
                self.workshop.edit_owner = owner.opponent();
                self.workshop.clamp_hand_cursor();
                let side = if self.workshop.edit_owner == Player::P1 {
                    "P1"
                } else {
                    "P2"
                };
                self.status_line = format!(
                    "{}{side}",
                    tr4(
                        self.locale,
                        "当前编辑阵营切换为：",
                        "目前編輯陣營切換為：",
                        "Workshop active side: ",
                        "編集陣営を切替："
                    )
                );
            }
            KeyCode::Char('1') => {
                self.workshop.push_undo();
                let _ = self.workshop.draft.set_pawn(r, c, owner, 1);
            }
            KeyCode::Char('2') => {
                self.workshop.push_undo();
                let _ = self.workshop.draft.set_pawn(r, c, owner, 2);
            }
            KeyCode::Char('3') => {
                self.workshop.push_undo();
                let _ = self.workshop.draft.set_pawn(r, c, owner, 3);
            }
            KeyCode::Char('0') | KeyCode::Backspace => {
                self.workshop.push_undo();
                let _ = self.workshop.draft.clear_tile(r, c);
            }
            KeyCode::Delete => {
                let len = self.workshop.draft.hand(owner).len();
                if len > 0 {
                    self.workshop.push_undo();
                    let _ = self.workshop.draft.remove_hand_card(owner, len - 1);
                    self.workshop.clamp_hand_cursor();
                }
            }
            KeyCode::Char('c') | KeyCode::Char('C') => {
                self.workshop.push_undo();
                self.workshop.draft.clear_board();
                self.status_line = tr4(
                    self.locale,
                    "已清空 3×5 棋盘（可按 [Z] 撤销）",
                    "已清空 3×5 棋盤（可按 [Z] 復原）",
                    "Cleared 3x5 board ([Z] to undo)",
                    "3×5盤面を消去しました（[Z]で戻す）",
                )
                .into();
            }
            KeyCode::Char('+') | KeyCode::Char('=') => {
                let cur = self.workshop.draft.board[r][c].tile_bonus;
                let next = (cur + 1).clamp(
                    qbt_core::MIN_WORKSHOP_TILE_BONUS,
                    qbt_core::MAX_WORKSHOP_TILE_BONUS,
                );
                if next != cur {
                    self.workshop.push_undo();
                    let _ = self.workshop.draft.set_tile_bonus(r, c, next);
                }
            }
            KeyCode::Char('-') | KeyCode::Char('_') => {
                let cur = self.workshop.draft.board[r][c].tile_bonus;
                let next = (cur - 1).clamp(
                    qbt_core::MIN_WORKSHOP_TILE_BONUS,
                    qbt_core::MAX_WORKSHOP_TILE_BONUS,
                );
                if next != cur {
                    self.workshop.push_undo();
                    let _ = self.workshop.draft.set_tile_bonus(r, c, next);
                }
            }
            KeyCode::Char(']') => {
                if self.workshop.draft.board[r][c].card_id.is_some() {
                    self.workshop.push_undo();
                    let _ = self.workshop.draft.adjust_card_permanent_delta(r, c, 1);
                }
            }
            KeyCode::Char('[') => {
                if self.workshop.draft.board[r][c].card_id.is_some() {
                    self.workshop.push_undo();
                    let _ = self.workshop.draft.adjust_card_permanent_delta(r, c, -1);
                }
            }
            KeyCode::Char('d') | KeyCode::Char('D') => {
                self.workshop.push_undo();
                let next = !self.workshop.draft.no_turn_draw;
                self.workshop.draft.set_no_turn_draw(next);
            }
            KeyCode::Char('p') | KeyCode::Char('P') | KeyCode::Enter => {
                self.workshop.modal = WorkshopModal::CardPicker {
                    target: WorkshopPickerTarget::BoardCell,
                    filter: CodexFilter::All,
                    search: String::new(),
                    search_typing: false,
                    cursor: 0,
                };
            }
            KeyCode::Char('a') | KeyCode::Char('A') => {
                self.workshop.modal = WorkshopModal::CardPicker {
                    target: WorkshopPickerTarget::Hand(owner),
                    filter: CodexFilter::All,
                    search: String::new(),
                    search_typing: false,
                    cursor: 0,
                };
            }
            KeyCode::Char('z') | KeyCode::Char('Z') => {
                if self.workshop.undo() {
                    self.status_line = tr4(
                        self.locale,
                        "已撤销上一步残局编辑",
                        "已復原上一步殘局編輯",
                        "Undid last workshop edit",
                        "直前の編集を取り消しました",
                    )
                    .into();
                } else {
                    self.status_line = tr4(
                        self.locale,
                        "无可撤销的历史步骤",
                        "無可復原的歷史步驟",
                        "Nothing to undo",
                        "取り消せる履歴がありません",
                    )
                    .into();
                }
            }
            KeyCode::Char('v') | KeyCode::Char('V') => self.workshop_solve(),
            KeyCode::Char('t') | KeyCode::Char('T') => self.workshop_test_play(),
            KeyCode::Char('e') | KeyCode::Char('E') => self.workshop_export_qbp1(),
            KeyCode::Char('i') | KeyCode::Char('I') => {
                self.workshop.modal = WorkshopModal::ImportQbp1 { buf: String::new() };
            }
            KeyCode::Char('o') | KeyCode::Char('O') => {
                self.workshop.modal = WorkshopModal::OfficialClone { cursor: 0 };
            }
            KeyCode::Char('n') | KeyCode::Char('N') => {
                let buf = self.workshop.draft.title.clone();
                self.workshop.modal = WorkshopModal::RenameTitle { buf };
            }
            KeyCode::Char('w') | KeyCode::Char('W') => {
                let slot = self.workshop.slot;
                self.workshop_save_slot(slot);
            }
            KeyCode::Char('s') | KeyCode::Char('S') => {
                self.workshop.modal = WorkshopModal::SlotManager {
                    cursor: self.workshop.slot,
                };
            }
            KeyCode::Char('x') | KeyCode::Char('X') => {
                self.workshop.push_undo();
                self.workshop.draft =
                    WorkshopDraft::new(format!("Draft {}", self.workshop.slot + 1));
                self.workshop.clamp_hand_cursor();
                self.status_line = tr4(
                    self.locale,
                    "已新建空白残局草稿（可按 [Z] 恢复旧草稿）",
                    "已新建空白殘局草稿（可按 [Z] 恢復舊草稿）",
                    "Created fresh blank draft ([Z] to undo)",
                    "新規下書きを作成しました（[Z]で戻す）",
                )
                .into();
            }
            _ => {}
        }
    }

    pub(super) fn on_workshop_modal_key(&mut self, code: KeyCode) {
        let modal = self.workshop.modal.clone();
        match modal {
            WorkshopModal::None => {}
            WorkshopModal::CardPicker {
                target,
                mut filter,
                mut search,
                mut search_typing,
                mut cursor,
            } => {
                if search_typing {
                    match code {
                        KeyCode::Esc | KeyCode::Enter => {
                            search_typing = false;
                        }
                        KeyCode::Backspace => {
                            search.pop();
                            cursor = 0;
                        }
                        KeyCode::Char(ch) if search.len() < 32 => {
                            search.push(ch);
                            cursor = 0;
                        }
                        _ => {}
                    }
                    self.workshop.modal = WorkshopModal::CardPicker {
                        target,
                        filter,
                        search,
                        search_typing,
                        cursor,
                    };
                    return;
                }

                let ids = workshop_filtered_cards(self.catalog, filter, &search, self.locale);
                let count = ids.len();
                match code {
                    KeyCode::Esc => {
                        self.workshop.modal = WorkshopModal::None;
                    }
                    KeyCode::Char('/') => {
                        self.workshop.modal = WorkshopModal::CardPicker {
                            target,
                            filter,
                            search,
                            search_typing: true,
                            cursor: 0,
                        };
                    }
                    KeyCode::Tab | KeyCode::Right => {
                        filter = filter.next();
                        self.workshop.modal = WorkshopModal::CardPicker {
                            target,
                            filter,
                            search,
                            search_typing: false,
                            cursor: 0,
                        };
                    }
                    KeyCode::Left => {
                        filter = filter.prev();
                        self.workshop.modal = WorkshopModal::CardPicker {
                            target,
                            filter,
                            search,
                            search_typing: false,
                            cursor: 0,
                        };
                    }
                    KeyCode::Up if count > 0 => {
                        cursor = cursor.saturating_sub(1);
                        self.workshop.modal = WorkshopModal::CardPicker {
                            target,
                            filter,
                            search,
                            search_typing: false,
                            cursor,
                        };
                    }
                    KeyCode::Down | KeyCode::Char('j') if count > 0 => {
                        if cursor + 1 < count {
                            cursor += 1;
                        }
                        self.workshop.modal = WorkshopModal::CardPicker {
                            target,
                            filter,
                            search,
                            search_typing: false,
                            cursor,
                        };
                    }
                    KeyCode::PageUp if count > 0 => {
                        cursor = cursor.saturating_sub(8);
                        self.workshop.modal = WorkshopModal::CardPicker {
                            target,
                            filter,
                            search,
                            search_typing: false,
                            cursor,
                        };
                    }
                    KeyCode::PageDown if count > 0 => {
                        cursor = (cursor + 8).min(count - 1);
                        self.workshop.modal = WorkshopModal::CardPicker {
                            target,
                            filter,
                            search,
                            search_typing: false,
                            cursor,
                        };
                    }
                    KeyCode::Enter | KeyCode::Char(' ') if count > 0 => {
                        let cid = ids[cursor.min(count - 1)];
                        self.workshop.push_undo();
                        match target {
                            WorkshopPickerTarget::BoardCell => {
                                let r = self.workshop.row;
                                let c = self.workshop.col;
                                let owner = self.workshop.edit_owner;
                                let _ = self.workshop.draft.place_card_with_catalog(
                                    r,
                                    c,
                                    owner,
                                    cid,
                                    self.catalog,
                                );
                                self.workshop.modal = WorkshopModal::None;
                            }
                            WorkshopPickerTarget::Hand(p) => {
                                if let Err(err) = self.workshop.draft.add_hand_card_with_catalog(
                                    p,
                                    cid,
                                    self.catalog,
                                ) {
                                    self.status_line = format!("Cannot add card: {err}");
                                } else {
                                    self.workshop.clamp_hand_cursor();
                                }
                                self.workshop.modal = WorkshopModal::None;
                            }
                        }
                    }
                    _ => {}
                }
            }
            WorkshopModal::OfficialClone { mut cursor } => {
                let count = PuzzleCatalog::embedded().len();
                match code {
                    KeyCode::Esc => self.workshop.modal = WorkshopModal::None,
                    KeyCode::Up if count > 0 => {
                        cursor = cursor.saturating_sub(1);
                        self.workshop.modal = WorkshopModal::OfficialClone { cursor };
                    }
                    KeyCode::Down | KeyCode::Char('j') if count > 0 => {
                        if cursor + 1 < count {
                            cursor += 1;
                        }
                        self.workshop.modal = WorkshopModal::OfficialClone { cursor };
                    }
                    KeyCode::Enter | KeyCode::Char(' ') if count > 0 => {
                        self.workshop.modal = WorkshopModal::None;
                        self.workshop_clone_official(cursor.min(count - 1));
                    }
                    _ => {}
                }
            }
            WorkshopModal::ImportQbp1 { mut buf } => match code {
                KeyCode::Esc => self.workshop.modal = WorkshopModal::None,
                KeyCode::Enter => {
                    self.workshop.modal = WorkshopModal::None;
                    self.workshop_import_qbp1(&buf);
                }
                KeyCode::Backspace => {
                    buf.pop();
                    self.workshop.modal = WorkshopModal::ImportQbp1 { buf };
                }
                KeyCode::Char(ch) if buf.len() < 180 => {
                    buf.push(ch);
                    self.workshop.modal = WorkshopModal::ImportQbp1 { buf };
                }
                _ => {}
            },
            WorkshopModal::RenameTitle { mut buf } => match code {
                KeyCode::Esc => self.workshop.modal = WorkshopModal::None,
                KeyCode::Enter => {
                    self.workshop.modal = WorkshopModal::None;
                    self.workshop.push_undo();
                    self.workshop.draft.set_title(buf.trim());
                }
                KeyCode::Backspace => {
                    buf.pop();
                    self.workshop.modal = WorkshopModal::RenameTitle { buf };
                }
                KeyCode::Char(ch) if buf.chars().count() < 40 => {
                    buf.push(ch);
                    self.workshop.modal = WorkshopModal::RenameTitle { buf };
                }
                _ => {}
            },
            WorkshopModal::SlotManager { mut cursor } => match code {
                KeyCode::Esc => self.workshop.modal = WorkshopModal::None,
                KeyCode::Up => {
                    cursor = cursor.saturating_sub(1);
                    self.workshop.modal = WorkshopModal::SlotManager { cursor };
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if cursor + 1 < WORKSHOP_DRAFT_SLOTS {
                        cursor += 1;
                    }
                    self.workshop.modal = WorkshopModal::SlotManager { cursor };
                }
                KeyCode::Enter | KeyCode::Char(' ') => {
                    self.workshop.modal = WorkshopModal::None;
                    self.workshop_load_slot(cursor);
                }
                KeyCode::Char('w') | KeyCode::Char('W') => {
                    self.workshop.modal = WorkshopModal::None;
                    self.workshop_save_slot(cursor);
                }
                _ => {}
            },
        }
    }

    pub(super) fn on_codex_text_input_key(&mut self, code: KeyCode) {
        match self.codex_input_mode {
            CodexInputMode::Search => match code {
                KeyCode::Esc => {
                    self.codex_search.clear();
                    self.codex_input_mode = CodexInputMode::Normal;
                    self.clamp_codex_cursors();
                }
                KeyCode::Enter => {
                    self.codex_input_mode = CodexInputMode::Normal;
                    self.clamp_codex_cursors();
                }
                KeyCode::Backspace => {
                    self.codex_search.pop();
                    self.clamp_codex_cursors();
                }
                KeyCode::Char(ch) if self.codex_search.chars().count() < 24 => {
                    self.codex_search.push(ch);
                    self.codex_catalog_cursor = 0;
                    self.clamp_codex_cursors();
                }
                _ => {}
            },
            CodexInputMode::ImportCode => match code {
                KeyCode::Esc => {
                    self.codex_import_buf.clear();
                    self.codex_input_mode = CodexInputMode::Normal;
                }
                KeyCode::Enter => {
                    let raw = self.codex_import_buf.clone();
                    self.codex_input_mode = CodexInputMode::Normal;
                    self.codex_import_buf.clear();
                    self.codex_import_share_code(&raw);
                }
                KeyCode::Backspace => {
                    self.codex_import_buf.pop();
                }
                KeyCode::Char(ch) if self.codex_import_buf.len() < 48 => {
                    self.codex_import_buf.push(ch);
                }
                _ => {}
            },
            CodexInputMode::RenameDeck => match code {
                KeyCode::Esc => {
                    self.codex_rename_buf.clear();
                    self.codex_input_mode = CodexInputMode::Normal;
                }
                KeyCode::Enter => {
                    self.commit_codex_rename();
                }
                KeyCode::Backspace => {
                    self.codex_rename_buf.pop();
                }
                KeyCode::Char(ch)
                    if self.codex_rename_buf.chars().count() < MAX_DECK_NAME_CHARS =>
                {
                    self.codex_rename_buf.push(ch);
                }
                _ => {}
            },
            CodexInputMode::Normal => {}
        }
    }

    pub fn set_codex_synergy(&mut self, arch: Option<SynergyArchetype>) {
        self.codex_synergy = arch;
        self.codex_catalog_cursor = 0;
        self.clamp_codex_cursors();
        self.status_line = match arch {
            Some(a) => match self.locale {
                Locale::ZhCn => format!("流派协同透镜：仅显示「{}」协同卡牌", a.label(self.locale)),
                Locale::ZhTw => format!("流派協同透鏡：僅顯示「{}」協同卡牌", a.label(self.locale)),
                Locale::En => format!("Synergy Lens: showing {} cards", a.label(self.locale)),
                Locale::Ja => format!("シナジー絞込：「{}」対応カード表示中", a.label(self.locale)),
            },
            None => tr4(
                self.locale,
                "流派协同透镜：已恢复显示全部流派",
                "流派協同透鏡：已恢復顯示全部流派",
                "Synergy Lens: All archetypes",
                "シナジー絞込：全アーキタイプ表示",
            )
            .into(),
        };
    }

    pub fn cycle_codex_synergy(&mut self) {
        let next = match self.codex_synergy {
            None => Some(SynergyArchetype::Destroy),
            Some(SynergyArchetype::Destroy) => Some(SynergyArchetype::Enhance),
            Some(SynergyArchetype::Enhance) => Some(SynergyArchetype::Enfeeble),
            Some(SynergyArchetype::Enfeeble) => Some(SynergyArchetype::Replace),
            Some(SynergyArchetype::Replace) => Some(SynergyArchetype::Swarm),
            Some(SynergyArchetype::Swarm) => None,
        };
        self.set_codex_synergy(next);
    }

    pub(super) fn on_codex_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc | KeyCode::Char('H') => {
                self.exit_collection_screen();
            }
            KeyCode::Tab => {
                self.toggle_career_mode();
            }
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                self.cycle_codex_synergy();
            }
            KeyCode::Left | KeyCode::Right => {
                self.codex_focus = match self.codex_focus {
                    CodexFocus::Catalog => CodexFocus::Deck,
                    CodexFocus::Deck => CodexFocus::Catalog,
                };
            }
            KeyCode::Char('/') => {
                self.codex_focus = CodexFocus::Catalog;
                self.codex_input_mode = CodexInputMode::Search;
                self.status_line = tr4(
                    self.locale,
                    "搜索模式：输入编号或卡名实时过滤",
                    "搜尋模式：輸入編號或卡名即時過濾",
                    "Search: type ID or card name to filter live",
                    "検索モード：番号またはカード名を入力して絞り込み",
                )
                .into();
            }
            KeyCode::Char('f') | KeyCode::Char('F') | KeyCode::Char(']') => {
                self.codex_filter = self.codex_filter.next();
                self.codex_catalog_cursor = 0;
                self.clamp_codex_cursors();
            }
            KeyCode::Char('[') => {
                self.codex_filter = self.codex_filter.prev();
                self.codex_catalog_cursor = 0;
                self.clamp_codex_cursors();
            }
            KeyCode::Up | KeyCode::Char('k') => match self.codex_focus {
                CodexFocus::Catalog => {
                    self.codex_catalog_cursor = self.codex_catalog_cursor.saturating_sub(1);
                }
                CodexFocus::Deck => {
                    self.codex_deck_cursor = self.codex_deck_cursor.saturating_sub(1);
                }
            },
            KeyCode::Down | KeyCode::Char('j') => match self.codex_focus {
                CodexFocus::Catalog => {
                    let len = self.codex_filtered_ids().len();
                    if self.codex_catalog_cursor + 1 < len {
                        self.codex_catalog_cursor += 1;
                    }
                }
                CodexFocus::Deck => {
                    let len = self.codex_grouped_deck().len();
                    if self.codex_deck_cursor + 1 < len {
                        self.codex_deck_cursor += 1;
                    }
                }
            },
            KeyCode::PageUp => {
                if self.codex_focus == CodexFocus::Catalog {
                    self.codex_catalog_cursor = self.codex_catalog_cursor.saturating_sub(10);
                }
            }
            KeyCode::PageDown => {
                if self.codex_focus == CodexFocus::Catalog {
                    let len = self.codex_filtered_ids().len();
                    if len > 0 {
                        self.codex_catalog_cursor = (self.codex_catalog_cursor + 10).min(len - 1);
                    }
                }
            }
            KeyCode::Enter | KeyCode::Char('+') | KeyCode::Char('=') => match self.codex_focus {
                CodexFocus::Catalog => {
                    if let Some(id) = self.codex_selected_card_id() {
                        self.codex_add_card(id);
                    }
                }
                CodexFocus::Deck => {
                    if let Some(id) = self.codex_selected_card_id() {
                        if code == KeyCode::Enter {
                            self.codex_remove_card(id);
                        } else {
                            self.codex_add_card(id);
                        }
                    }
                }
            },
            KeyCode::Char('-') | KeyCode::Backspace => {
                if let Some(id) = self.codex_selected_card_id() {
                    self.codex_remove_card(id);
                }
            }
            KeyCode::Char(c) if ('1'..='8').contains(&c) => {
                let slot = (c as usize) - ('1' as usize);
                self.select_codex_slot(slot);
            }
            KeyCode::Char('{') => {
                let prev = (self.codex_slot + CUSTOM_DECK_SLOTS - 1) % CUSTOM_DECK_SLOTS;
                self.select_codex_slot(prev);
            }
            KeyCode::Char('}') => {
                let next = (self.codex_slot + 1) % CUSTOM_DECK_SLOTS;
                self.select_codex_slot(next);
            }
            KeyCode::Char('n') | KeyCode::Char('N') => {
                self.start_codex_rename();
            }
            KeyCode::Char('u') | KeyCode::Char('U') => {
                let slot = self.codex_slot.min(CUSTOM_DECK_SLOTS - 1);
                self.set_active_deck(ActiveDeckRef::Custom(slot));
            }
            KeyCode::Char('x') | KeyCode::Char('X') => {
                let slot = self.codex_slot.min(CUSTOM_DECK_SLOTS - 1);
                self.custom_decks[slot].cards.clear();
                self.storage.set_custom_deck_slot(slot, Vec::new());
                self.clamp_codex_cursors();
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "已清空槽位 {}「{}」",
                        slot + 1,
                        self.custom_decks[slot].name
                    ),
                    Locale::ZhTw => format!(
                        "已清空槽位 {}「{}」",
                        slot + 1,
                        self.custom_decks[slot].name
                    ),
                    Locale::En => format!(
                        "Cleared Slot {} \"{}\"",
                        slot + 1,
                        self.custom_decks[slot].name
                    ),
                    Locale::Ja => format!(
                        "枠 {}「{}」を空にしました",
                        slot + 1,
                        self.custom_decks[slot].name
                    ),
                };
            }
            KeyCode::Char('p') | KeyCode::Char('P') => {
                self.codex_copy_next_preset();
            }
            KeyCode::Char('t') | KeyCode::Char('T') => {
                self.codex_jump_related_token_or_parent();
            }
            KeyCode::Char('c') | KeyCode::Char('C') => {
                self.codex_copy_share_code();
            }
            KeyCode::Char('i') | KeyCode::Char('I') => {
                self.codex_import_buf.clear();
                self.codex_input_mode = CodexInputMode::ImportCode;
                self.status_line = tr4(
                    self.locale,
                    "导入分享码：粘贴或输入 38 位 QBC1- 分享码",
                    "匯入分享碼：貼上或輸入 38 位 QBC1- 分享碼",
                    "Import QBC1-: paste or type 38-char deck code",
                    "共有コード読込：38文字の QBC1- コードを入力",
                )
                .into();
            }
            KeyCode::Char('s') | KeyCode::Char('S') => {
                self.start_custom_deck_match(true);
            }
            _ => {}
        }
    }

    pub(super) fn on_replay_key(&mut self, code: KeyCode) {
        if matches!(code, KeyCode::Char('a') | KeyCode::Char('A')) {
            self.toggle_replay_coach();
            return;
        }
        if matches!(code, KeyCode::Char('t') | KeyCode::Char('T')) {
            self.toggle_replay_multipv();
            return;
        }
        if matches!(code, KeyCode::Char('s') | KeyCode::Char('S')) {
            self.toggle_multipv_search_mode();
            return;
        }
        let mpv_mode = self.multipv_search_mode;
        let Some(session) = self.replay_session.as_mut() else {
            self.open_menu();
            return;
        };
        let max_step = session.max_step();
        let return_screen = session.return_screen;
        match code {
            KeyCode::Left => {
                session.step = session.step.saturating_sub(1);
                session.event_scroll = 0;
                session.ensure_step_analysis(self.catalog);
                session.ensure_step_multipv(self.catalog, mpv_mode);
            }
            KeyCode::Right | KeyCode::Char(' ') => {
                if session.step < max_step {
                    session.step += 1;
                    session.event_scroll = 0;
                    session.ensure_step_analysis(self.catalog);
                    session.ensure_step_multipv(self.catalog, mpv_mode);
                }
            }
            KeyCode::Home | KeyCode::Char('0') => {
                session.step = 0;
                session.event_scroll = 0;
                session.ensure_step_analysis(self.catalog);
                session.ensure_step_multipv(self.catalog, mpv_mode);
            }
            KeyCode::End => {
                session.step = max_step;
                session.event_scroll = 0;
                session.ensure_step_analysis(self.catalog);
                session.ensure_step_multipv(self.catalog, mpv_mode);
            }
            KeyCode::Char(c) if ('1'..='3').contains(&c) => {
                let idx = (c as usize) - ('1' as usize);
                if let Some(target_step) = session
                    .coach_report
                    .as_ref()
                    .and_then(|r| r.moments.get(idx))
                    .map(|m| m.step)
                {
                    session.step = target_step.min(max_step);
                    session.event_scroll = 0;
                    session.coach_enabled = true;
                    session.ensure_step_analysis(self.catalog);
                    session.ensure_step_multipv(self.catalog, mpv_mode);
                    self.status_line = match self.locale {
                        Locale::ZhCn => {
                            format!("已直跳 AI Coach 关键点 #{}: 第 {} 步", idx + 1, target_step)
                        }
                        Locale::ZhTw => {
                            format!("已直跳 AI Coach 關鍵點 #{}: 第 {} 步", idx + 1, target_step)
                        }
                        Locale::En => format!(
                            "Jumped to AI Coach moment #{}: Step {}",
                            idx + 1,
                            target_step
                        ),
                        Locale::Ja => {
                            format!("AIコーチ重要点 #{}（{}手目）へ移動", idx + 1, target_step)
                        }
                    };
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                session.board_row = session.board_row.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if session.board_row + 1 < ROWS {
                    session.board_row += 1;
                }
            }
            KeyCode::Char('[') => {
                session.board_col = session.board_col.saturating_sub(1);
            }
            KeyCode::Char(']') => {
                if session.board_col + 1 < COLS {
                    session.board_col += 1;
                }
            }
            KeyCode::Char('r') | KeyCode::Char('R') => {
                self.rematch_current_kind(true);
            }
            KeyCode::Char('h') | KeyCode::Char('H') => {
                self.open_menu();
            }
            KeyCode::Esc | KeyCode::Char('v') | KeyCode::Char('V') => {
                if return_screen == ScreenMode::Menu {
                    self.open_menu();
                } else {
                    self.screen = ScreenMode::Tabletop;
                    self.show_finished_overlay = true;
                }
            }
            _ => {}
        }
    }

    pub(super) fn on_gallery_key(&mut self, code: KeyCode) {
        let n = self.gallery_card_ids().len().max(1);
        match code {
            KeyCode::Esc => {
                self.exit_collection_screen();
            }
            KeyCode::Char('c') | KeyCode::Char('C') => {
                self.open_codex();
            }
            KeyCode::Char('s') | KeyCode::Char('S') => {
                self.gallery_layout = match self.gallery_layout {
                    GalleryLayout::SingleDetail => GalleryLayout::GridAll,
                    GalleryLayout::GridAll => GalleryLayout::SingleDetail,
                };
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if self.gallery_layout == GalleryLayout::GridAll {
                    self.gallery_index = (self.gallery_index + n - 4.min(n)) % n;
                } else {
                    self.gallery_index = (self.gallery_index + n - 1) % n;
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.gallery_layout == GalleryLayout::GridAll {
                    self.gallery_index = (self.gallery_index + 4.min(n)) % n;
                } else {
                    self.gallery_index = (self.gallery_index + 1) % n;
                }
            }
            KeyCode::Left => {
                self.gallery_index = (self.gallery_index + n - 1) % n;
            }
            KeyCode::Right => {
                self.gallery_index = (self.gallery_index + 1) % n;
            }
            KeyCode::PageUp => {
                self.gallery_index = self.gallery_index.saturating_sub(8);
            }
            KeyCode::PageDown => {
                self.gallery_index = (self.gallery_index + 8).min(n - 1);
            }
            KeyCode::Char(c) if ('1'..='8').contains(&c) => {
                let page_base = (self.gallery_index / 8) * 8;
                let idx = page_base + ((c as usize) - ('1' as usize));
                if idx < n {
                    self.gallery_index = idx;
                }
            }
            _ => {}
        }
    }
}
