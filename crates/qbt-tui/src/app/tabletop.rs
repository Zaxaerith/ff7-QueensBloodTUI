// SPDX-License-Identifier: GPL-3.0-only
//! Tabletop match lifecycle, Mulligan, Finished scoreboard overlay, presentation beats,
//! Hotseat 2P privacy curtain, QBI/AI turns, and Multi-PV practice analysis.

use super::*;

impl App {
    pub(super) fn exec_mulligan_player(
        &mut self,
        player: Player,
        indices: &[usize],
    ) -> Result<(), String> {
        self.tabletop_multipv_cache = None;
        if self.match_kind == MatchKind::Expedition {
            return self.expedition_mulligan(indices);
        }
        if matches!(self.match_kind, MatchKind::Tournament { .. })
            && let Some(sess) = self.tournament_session.as_mut()
        {
            sess.mulligan_player(player, indices)
                .map_err(|e| e.to_string())?;
            self.game = sess.game().clone();
            self.active_replay = Some(sess.recorded_game().export_replay());
            let saved = sess.to_saved();
            self.storage.set_active_tournament(Some(saved));
            return Ok(());
        }
        if matches!(self.match_kind, MatchKind::MakoDraft { .. })
            && let Some(sess) = self.draft_session.as_mut()
        {
            sess.mulligan_player(player, indices)
                .map_err(|e| e.to_string())?;
            if let Some(g) = sess.game() {
                self.game = g.clone();
            }
            if let Some(rec) = sess.recorded_game() {
                self.active_replay = Some(rec.export_replay());
            }
            let saved = sess.clone();
            self.storage.set_active_draft(Some(saved));
            return Ok(());
        }
        mulligan(&mut self.game, player, indices).map_err(|e| e.to_string())?;
        if let Some(rep) = self.active_replay.as_mut() {
            rep.commands.push(Command::Mulligan {
                player,
                indices: indices.to_vec(),
            });
        }
        Ok(())
    }

    pub(super) fn exec_play_move(
        &mut self,
        player: Player,
        hand_index: usize,
        row: usize,
        col: usize,
    ) -> Result<(), String> {
        self.tabletop_multipv_cache = None;
        if self.match_kind == MatchKind::Expedition {
            return self.expedition_move(
                player,
                Some(qbt_core::Move {
                    hand_index,
                    row,
                    col,
                }),
            );
        }
        if matches!(self.match_kind, MatchKind::Tournament { .. })
            && let Some(sess) = self.tournament_session.as_mut()
        {
            sess.play_with_catalog(hand_index, row, col, self.catalog)
                .map_err(|e| e.to_string())?;
            self.game = sess.game().clone();
            self.active_replay = Some(sess.recorded_game().export_replay());
            let saved = sess.to_saved();
            self.storage.set_active_tournament(Some(saved));
            return Ok(());
        }
        if matches!(self.match_kind, MatchKind::GoldSaucerSurvival { .. })
            && let Some(sess) = self.survival_session.as_mut()
        {
            sess.play_with_catalog(hand_index, row, col, self.catalog)
                .map_err(|e| e.to_string())?;
            self.game = sess.game().clone();
            self.active_replay = Some(sess.recorded_game().export_replay());
            let saved = sess.to_saved();
            self.storage.set_active_survival(Some(saved));
            return Ok(());
        }
        if matches!(self.match_kind, MatchKind::MakoDraft { .. })
            && let Some(sess) = self.draft_session.as_mut()
        {
            sess.play_with_catalog(hand_index, row, col, self.catalog)
                .map_err(|e| e.to_string())?;
            if let Some(g) = sess.game() {
                self.game = g.clone();
            }
            if let Some(rec) = sess.recorded_game() {
                self.active_replay = Some(rec.export_replay());
            }
            let saved = sess.clone();
            self.storage.set_active_draft(Some(saved));
            return Ok(());
        }
        play_with_catalog(&mut self.game, player, hand_index, row, col, self.catalog)
            .map_err(|e| e.to_string())?;
        if let Some(rep) = self.active_replay.as_mut() {
            rep.commands.push(Command::Play {
                player,
                hand_index,
                row,
                col,
            });
        }
        Ok(())
    }

    pub(super) fn exec_pass_move(&mut self, player: Player) -> Result<(), String> {
        self.tabletop_multipv_cache = None;
        if self.match_kind == MatchKind::Expedition {
            return self.expedition_move(player, None);
        }
        if matches!(self.match_kind, MatchKind::Tournament { .. })
            && let Some(sess) = self.tournament_session.as_mut()
        {
            sess.pass_with_catalog(self.catalog)
                .map_err(|e| e.to_string())?;
            self.game = sess.game().clone();
            self.active_replay = Some(sess.recorded_game().export_replay());
            let saved = sess.to_saved();
            self.storage.set_active_tournament(Some(saved));
            return Ok(());
        }
        if matches!(self.match_kind, MatchKind::GoldSaucerSurvival { .. })
            && let Some(sess) = self.survival_session.as_mut()
        {
            sess.pass_with_catalog(self.catalog)
                .map_err(|e| e.to_string())?;
            self.game = sess.game().clone();
            self.active_replay = Some(sess.recorded_game().export_replay());
            let saved = sess.to_saved();
            self.storage.set_active_survival(Some(saved));
            return Ok(());
        }
        if matches!(self.match_kind, MatchKind::MakoDraft { .. })
            && let Some(sess) = self.draft_session.as_mut()
        {
            sess.pass_with_catalog(self.catalog)
                .map_err(|e| e.to_string())?;
            if let Some(g) = sess.game() {
                self.game = g.clone();
            }
            if let Some(rec) = sess.recorded_game() {
                self.active_replay = Some(rec.export_replay());
            }
            let saved = sess.clone();
            self.storage.set_active_draft(Some(saved));
            return Ok(());
        }
        pass_with_catalog(&mut self.game, player, self.catalog).map_err(|e| e.to_string())?;
        if let Some(rep) = self.active_replay.as_mut() {
            rep.commands.push(Command::Pass { player });
        }
        Ok(())
    }

    pub fn reveal_hotseat_curtain(&mut self) {
        let Some(curtain) = self.hotseat_curtain.take() else {
            return;
        };
        let next_p = curtain.next_player;
        self.hotseat_last_revealed_player = Some(next_p);
        match curtain.reason {
            HotseatCurtainReason::OpeningMulligan => {
                self.hotseat_mulligan_player = next_p;
                self.mulligan_cursor = 0;
                self.mulligan_marks = [false; OPENING_HAND_SIZE];
                self.update_mulligan_status();
            }
            HotseatCurtainReason::TurnHandoff => {
                self.play_state = PlayInputState::SelectCard;
                self.selected_hand = None;
                let hand_len = self.game.hands[next_p.index()].len();
                if hand_len == 0 {
                    self.hand_cursor = 0;
                } else if self.hand_cursor >= hand_len {
                    self.hand_cursor = hand_len - 1;
                }
                self.board_col = if next_p == Player::P1 { 0 } else { COLS - 1 };
                let p_tag = if next_p == Player::P1 { "P1" } else { "P2" };
                self.status_line = match self.locale {
                    Locale::ZhCn => format!("{p_tag} 回合 · 请选择手牌"),
                    Locale::ZhTw => format!("{p_tag} 回合 · 請選擇手牌"),
                    Locale::En => format!("{p_tag} Turn · Select a card"),
                    Locale::Ja => format!("{p_tag} ターン · 手札を選択"),
                };
            }
        }
    }

    /// Frame-driven deterministic tick (~30fps in live loop, or direct `app.tick(dt)` in tests).
    pub fn tick(&mut self, dt: Duration) {
        self.expedition.flash_ms = self
            .expedition
            .flash_ms
            .saturating_sub(dt.as_millis() as u64);
        if self.controls.anim_speed != AnimSpeed::Instant {
            self.ambient_elapsed_ms = self.ambient_elapsed_ms.wrapping_add(dt.as_millis() as u64);
        }
        if let Some(ref mut pack) = self.pack_opening {
            pack.tick(dt);
        }
        if self.screen == ScreenMode::Tour && self.tour_view == TourViewMode::WorldMap {
            self.tick_tour_globe(dt);
            return;
        }
        if self.screen == ScreenMode::Tutorial {
            if let Some(ref mut play) = self.tutorial_play {
                play.blink_elapsed_ms = play.blink_elapsed_ms.wrapping_add(dt.as_millis() as u64);
            }
            return;
        }
        if self.screen != ScreenMode::Tabletop
            || self.expedition_overlay()
            || self.pause_menu_open
            || self.controls_open
            || self.game.phase == Phase::Mulligan
            || self.hotseat_curtain.is_some()
        {
            return;
        }
        self.battle_fx.tick(dt);
        let speed = self.controls.anim_speed;
        if let Some(cmd) = self.presenter.tick(dt, speed) {
            self.handle_presenter_command(cmd);
        }
    }

    pub(super) fn drain_instant_presentation(&mut self) {
        if self.controls.anim_speed != AnimSpeed::Instant {
            return;
        }
        for _ in 0..128 {
            if !self.presenter.is_blocking() {
                break;
            }
            if let Some(cmd) = self.presenter.tick(Duration::ZERO, AnimSpeed::Instant) {
                self.handle_presenter_command(cmd);
            }
        }
    }

    fn handle_presenter_command(&mut self, cmd: PresenterCommand) {
        let speed = self.controls.anim_speed;
        match cmd {
            PresenterCommand::CheckNextTurn => {
                if self.game.phase == Phase::Finished {
                    let score = score_breakdown_with_catalog(&self.game, self.catalog);
                    self.show_finished_overlay = false;
                    self.presenter.start_match_end(score, speed);
                    self.drain_instant_presentation();
                    return;
                }
                let turn = self.game.turn;
                if legal_moves_with_catalog(&self.game, turn, self.catalog).is_empty() {
                    self.presenter.start_auto_pass(turn, speed);
                    self.status_line = match (self.locale, turn) {
                        (Locale::ZhCn, Player::P1) => "无可用落点 · P1 自动 PASS！".to_string(),
                        (Locale::ZhCn, Player::P2) => format!(
                            "无可用落点 · {} 自动 PASS！",
                            self.active_opponent_display_name()
                        ),
                        (Locale::ZhTw, Player::P1) => "無可用落點 · P1 自動 PASS！".to_string(),
                        (Locale::ZhTw, Player::P2) => format!(
                            "無可用落點 · {} 自動 PASS！",
                            self.active_opponent_display_name()
                        ),
                        (Locale::En, Player::P1) => {
                            "No legal moves — P1 auto-passing turn!".to_string()
                        }
                        (Locale::En, Player::P2) => format!(
                            "No legal moves — {} auto-passing turn!",
                            self.active_opponent_display_name()
                        ),
                        (Locale::Ja, Player::P1) => "配置不可 · P1 自動パス！".to_string(),
                        (Locale::Ja, Player::P2) => format!(
                            "配置不可 · {} 自動パス！",
                            self.active_opponent_display_name()
                        ),
                    };
                    self.drain_instant_presentation();
                } else if self.is_hotseat() {
                    // Local 2-Player Hotseat: NEVER invoke AI; raise Privacy Curtain whenever turn switches!
                    if self.hotseat_last_revealed_player != Some(turn) {
                        self.play_state = PlayInputState::SelectCard;
                        self.selected_hand = None;
                        self.hand_cursor = 0;
                        self.deck_tracker_open = false;
                        self.deck_tracker_scroll = 0;
                        self.hotseat_curtain = Some(HotseatCurtain {
                            next_player: turn,
                            reason: HotseatCurtainReason::TurnHandoff,
                        });
                        let p_tag = if turn == Player::P1 { "P1" } else { "P2" };
                        let g = self.glyphs();
                        self.status_line = match self.locale {
                            Locale::ZhCn => format!(
                                "防偷看切换幕：请将屏幕交给 {p_tag}，按 {} 翻开手牌",
                                g.confirm()
                            ),
                            Locale::ZhTw => format!(
                                "防偷看切換幕：請將螢幕交給 {p_tag}，按 {} 翻開手牌",
                                g.confirm()
                            ),
                            Locale::En => format!(
                                "Privacy Handoff: Pass to {p_tag} · Press {} to reveal",
                                g.confirm()
                            ),
                            Locale::Ja => {
                                format!("覗き見防止幕：{p_tag} へ交代 · {} で手札表示", g.confirm())
                            }
                        };
                    } else {
                        self.play_state = PlayInputState::SelectCard;
                        self.selected_hand = None;
                        let hand_len = self.game.hands[turn.index()].len();
                        if hand_len > 0 && self.hand_cursor >= hand_len {
                            self.hand_cursor = hand_len - 1;
                        }
                        let p_tag = if turn == Player::P1 { "P1" } else { "P2" };
                        self.status_line = match self.locale {
                            Locale::ZhCn => format!("{p_tag} 回合 · 请选择手牌"),
                            Locale::ZhTw => format!("{p_tag} 回合 · 請選擇手牌"),
                            Locale::En => format!("{p_tag} Turn · Select a card"),
                            Locale::Ja => format!("{p_tag} ターン · 手札を選択"),
                        };
                    }
                } else if turn == Player::P2 {
                    self.presenter.start_opponent_think(speed);
                    self.status_line = match self.locale {
                        Locale::ZhCn => format!(
                            "对手回合 · {} 思考中...",
                            self.active_opponent_display_name()
                        ),
                        Locale::ZhTw => format!(
                            "對手回合 · {} 思考中...",
                            self.active_opponent_display_name()
                        ),
                        Locale::En => format!(
                            "Opponent turn · {} thinking...",
                            self.active_opponent_display_name()
                        ),
                        Locale::Ja => format!(
                            "相手のターン · {} 思考中...",
                            self.active_opponent_display_name()
                        ),
                    };
                    self.drain_instant_presentation();
                } else {
                    // Ready for P1 interactive SelectCard turn
                    self.play_state = PlayInputState::SelectCard;
                    self.selected_hand = None;
                    if !self.game.hands[0].is_empty()
                        && self.hand_cursor >= self.game.hands[0].len()
                    {
                        self.hand_cursor = self.game.hands[0].len() - 1;
                    }
                    self.status_line = tr4(
                        self.locale,
                        "你的回合 · 请选择手牌",
                        "你的回合 · 請選擇手牌",
                        "Your turn · Select a card",
                        "あなたのターン · 手札を選択",
                    )
                    .into();
                    self.refresh_tabletop_multipv();
                }
            }
            PresenterCommand::CommitAutoPass(player) => {
                if self.game.phase == Phase::Playing
                    && self.game.turn == player
                    && self.exec_pass_move(player).is_ok()
                {
                    self.selected_hand = None;
                    self.play_state = PlayInputState::SelectCard;
                }
                self.handle_presenter_command(PresenterCommand::CheckNextTurn);
            }
            PresenterCommand::ComputeOpponentDecision => {
                if self.game.phase != Phase::Playing || self.game.turn != Player::P2 {
                    self.handle_presenter_command(PresenterCommand::CheckNextTurn);
                    return;
                }
                let view = if self.expedition_table() {
                    self.run().battle_bot_view().unwrap()
                } else {
                    observe_game(&self.game, Player::P2)
                };
                let mut fell_back_from_qbi = false;
                let (action, reason) = if self.is_qbi_match() {
                    let legal = legal_moves_with_catalog(&self.game, Player::P2, self.catalog);
                    let qbi_res = if let Some(ref mut client) = self.qbi_client {
                        client.request_bestmove(
                            &view,
                            self.ai_difficulty,
                            self.active_bot_strategy,
                            &legal,
                        )
                    } else {
                        Err(crate::qbi_client::QbiClientError::IoError(
                            "QBI client disconnected".into(),
                        ))
                    };
                    match qbi_res {
                        Ok(act) => (act, "QBI".to_string()),
                        Err(err) => {
                            self.fallback_qbi_to_builtin(&err.to_string());
                            fell_back_from_qbi = true;
                            let opts = BotOptions::new(self.ai_difficulty)
                                .with_seed(public_seed_from_view(&view))
                                .with_strategy(self.active_bot_strategy);
                            let decision = decide_with_catalog(&view, self.catalog, opts);
                            (decision.action, decision.reason)
                        }
                    }
                } else {
                    let opts = BotOptions::new(self.ai_difficulty)
                        .with_seed(public_seed_from_view(&view))
                        .with_strategy(self.active_bot_strategy);
                    let decision = decide_with_catalog(&view, self.catalog, opts);
                    (decision.action, decision.reason)
                };

                match action {
                    BotAction::Play(m) => {
                        self.presenter.start_opponent_scan(m, speed);
                        if !fell_back_from_qbi {
                            self.status_line = match self.locale {
                                Locale::ZhCn => format!(
                                    "{} 正在瞄准落子位置...",
                                    self.active_opponent_display_name()
                                ),
                                Locale::ZhTw => format!(
                                    "{} 正在瞄準落子位置...",
                                    self.active_opponent_display_name()
                                ),
                                Locale::En => {
                                    format!(
                                        "{} scanning board...",
                                        self.active_opponent_display_name()
                                    )
                                }
                                Locale::Ja => {
                                    format!(
                                        "{} 配置マスを探しています...",
                                        self.active_opponent_display_name()
                                    )
                                }
                            };
                        }
                    }
                    BotAction::Pass => {
                        self.presenter.start_opponent_pass(speed);
                        if !fell_back_from_qbi {
                            self.status_line = match self.locale {
                                Locale::ZhCn => format!(
                                    "{} 选择 PASS（{}）",
                                    self.active_opponent_display_name(),
                                    reason
                                ),
                                Locale::ZhTw => format!(
                                    "{} 選擇 PASS（{}）",
                                    self.active_opponent_display_name(),
                                    reason
                                ),
                                Locale::En => format!(
                                    "{} PASS ({})",
                                    self.active_opponent_display_name(),
                                    reason
                                ),
                                Locale::Ja => format!(
                                    "{} パス（{}）",
                                    self.active_opponent_display_name(),
                                    reason
                                ),
                            };
                        }
                    }
                }
                self.drain_instant_presentation();
            }
            PresenterCommand::CommitOpponentPlay(m) => {
                if self.game.phase != Phase::Playing || self.game.turn != Player::P2 {
                    self.handle_presenter_command(PresenterCommand::CheckNextTurn);
                    return;
                }
                let played_card_id = self.game.hands[1].get(m.hand_index).copied();
                let played_name = played_card_id
                    .map(|id| self.card_name(id))
                    .unwrap_or_else(|| "Card".into());
                let score_before = score_breakdown_with_catalog(&self.game, self.catalog);
                let ev_start = self.game.events.len();
                if self
                    .exec_play_move(Player::P2, m.hand_index, m.row, m.col)
                    .is_ok()
                {
                    let played_def = played_card_id.and_then(|id| self.catalog.get(id));
                    let chain_n = self.battle_fx.on_play_events(
                        &self.game.events[ev_start..],
                        played_def,
                        speed,
                    );
                    self.match_max_chain = self.match_max_chain.max(chain_n);
                    if played_def.is_some_and(|d| {
                        d.rarity == Rarity::Legendary
                            || d.id == qbt_core::SHADOWBLOOD_QUEEN_CARD_ID
                            || d.power >= 5
                    }) {
                        self.trigger_reactive_banter(BanterTrigger::OpponentAcePlayed);
                    } else if self.is_clutch_turn_after_play(&score_before) {
                        self.trigger_reactive_banter(BanterTrigger::ClutchFinalTurns);
                    }
                    let groups = extract_event_groups(&self.game.events[ev_start..]);
                    self.status_line = match self.locale {
                        Locale::ZhCn => format!(
                            "{} 打出 {played_name} → (R{}, C{})",
                            self.active_opponent_display_name(),
                            m.row + 1,
                            m.col + 1,
                        ),
                        Locale::ZhTw => format!(
                            "{} 打出 {played_name} → (R{}, C{})",
                            self.active_opponent_display_name(),
                            m.row + 1,
                            m.col + 1,
                        ),
                        Locale::En => format!(
                            "{} played {played_name} -> (R{}, C{})",
                            self.active_opponent_display_name(),
                            m.row + 1,
                            m.col + 1,
                        ),
                        Locale::Ja => format!(
                            "{} が {played_name} を配置 → (R{}, C{})",
                            self.active_opponent_display_name(),
                            m.row + 1,
                            m.col + 1,
                        ),
                    };
                    self.presenter
                        .start_opponent_commit(m.row, m.col, groups, speed);
                    self.drain_instant_presentation();
                } else {
                    self.handle_presenter_command(PresenterCommand::CommitOpponentPass);
                }
            }
            PresenterCommand::CommitOpponentPass => {
                if self.game.phase == Phase::Playing && self.game.turn == Player::P2 {
                    let _ = self.exec_pass_move(Player::P2);
                }
                self.handle_presenter_command(PresenterCommand::CheckNextTurn);
            }
            PresenterCommand::RevealFinishedOverlay => {
                self.on_match_finished();
            }
        }
    }

    /// Practice-mode Multi-PV availability guard: never peeks in Hotseat 2P or competitive modes.
    pub fn tabletop_multipv_allowed(&self) -> bool {
        !self.is_hotseat()
            && self.hotseat_curtain.is_none()
            && matches!(
                self.match_kind,
                MatchKind::FullPreset | MatchKind::CustomDeck | MatchKind::DemoShowcase
            )
    }

    pub fn refresh_tabletop_multipv(&mut self) {
        if !self.tabletop_multipv_open
            || !self.tabletop_multipv_allowed()
            || self.game.phase != Phase::Playing
            || self.game.turn != Player::P1
        {
            self.tabletop_multipv_cache = None;
            return;
        }
        // Strict BotView fairness boundary: opponent hand/deck/seed are physically excluded.
        let view: BotView = observe_game(&self.game, Player::P1);
        let opts = BotOptions::for_view(&view, self.ai_difficulty)
            .with_max_nodes(160)
            .with_search_mode(self.multipv_search_mode);
        self.tabletop_multipv_cache = Some(analyze_top_moves(&view, self.catalog, opts, 5));
    }

    pub fn toggle_tabletop_multipv(&mut self) {
        if !self.tabletop_multipv_allowed() {
            self.status_line = tr4(
                self.locale,
                "Top-5 AI 分析面板仅在自由对战 / 样张练习模式可用（热座双人自动禁用防偷看）",
                "Top-5 AI 分析面板僅在自由對戰 / 樣張練習模式可用（熱座雙人自動停用防偷看）",
                "Top-5 Multi-PV panel is available in Free Battle / Demo practice only",
                "Top-5 AI解析はフリー対戦・デモ練習時のみ利用可能です",
            )
            .into();
            return;
        }
        self.tabletop_multipv_open = !self.tabletop_multipv_open;
        if self.tabletop_multipv_open {
            self.deck_tracker_open = false;
            self.deck_tracker_scroll = 0;
            self.refresh_tabletop_multipv();
            self.status_line = tr4(
                self.locale,
                "已开启 Top-5 Multi-PV 公平分析（BotView 隔离 · [F]切换启发式/IS-MCTS）",
                "已開啟 Top-5 Multi-PV 公平分析（BotView 隔離 · [F]切換啟發式/IS-MCTS）",
                "Top-5 Multi-PV ON (fair BotView · press [F] for Heuristic/IS-MCTS)",
                "Top-5 Multi-PV 有効（公正BotView · [F]で探索方式切替）",
            )
            .into();
        } else {
            self.tabletop_multipv_cache = None;
            self.status_line = tr4(
                self.locale,
                "已关闭 Top-5 Multi-PV 分析面板",
                "已關閉 Top-5 Multi-PV 分析面板",
                "Top-5 Multi-PV panel closed",
                "Top-5 Multi-PV パネルを閉じました",
            )
            .into();
        }
    }

    pub fn toggle_multipv_search_mode(&mut self) {
        self.multipv_search_mode = match self.multipv_search_mode {
            SearchMode::Heuristic => SearchMode::IsMcts,
            SearchMode::IsMcts => SearchMode::Heuristic,
        };
        if self.screen == ScreenMode::Tabletop {
            self.refresh_tabletop_multipv();
        } else if self.screen == ScreenMode::Replay
            && let Some(session) = self.replay_session.as_mut()
            && session.multipv_enabled
        {
            session.ensure_step_multipv(self.catalog, self.multipv_search_mode);
        }
        let label =
            crate::widgets::multipv::search_mode_label(self.multipv_search_mode, self.locale);
        self.status_line = match self.locale {
            Locale::ZhCn => format!("Multi-PV 分析引擎切换为：{label}"),
            Locale::ZhTw => format!("Multi-PV 分析引擎切換為：{label}"),
            Locale::En => format!("Multi-PV engine: {label}"),
            Locale::Ja => format!("Multi-PV 探索方式：{label}"),
        };
    }

    pub fn start_demo_showcase(&mut self) {
        self.match_kind = MatchKind::DemoShowcase;
        self.active_opponent_npc_id = None;
        self.active_bot_strategy = BotStrategy::Neutral;
        self.match_archived = false;
        self.pause_menu_open = false;
        self.pass_confirm_open = false;
        self.battle_fx.reset();
        self.pack_opening = None;
        self.pack_ceremony_claimed = false;
        self.deck_tracker_open = false;
        self.deck_tracker_scroll = 0;
        self.match_max_chain = 0;
        self.last_share_card = None;
        self.share_card_copied_feedback = false;
        self.presenter.reset();
        self.game = Game::demo_showcase();
        self.active_replay = Some(Replay::v2(
            &export_position(&self.game),
            RulesVersion::TurnDrawV1,
        ));
        self.screen = ScreenMode::Tabletop;
        self.play_state = PlayInputState::SelectCard;
        self.board_row = 1;
        self.board_col = 1;
        self.hand_cursor = 0;
        self.selected_hand = None;
        self.mulligan_marks = [false; OPENING_HAND_SIZE];
        self.show_finished_overlay = false;
        self.status_line = tr4(
            self.locale,
            "8 卡样张展示残局 · 请选择手牌",
            "8 卡樣張展示殘局 · 請選擇手牌",
            "8-Card Showcase · Select a card",
            "8枚デモ局面 · 手札を選択",
        )
        .into();
        self.refresh_tabletop_multipv();
    }

    #[cfg(test)]
    pub fn start_preset_match(&mut self, increment_seed: bool) {
        let presets = self.catalog.presets();
        if presets.is_empty() {
            self.start_demo_showcase();
            return;
        }
        let p1_idx = self.menu_p1_preset.min(presets.len() - 1);
        self.active_deck = ActiveDeckRef::Preset(p1_idx);
        let p1_cards = presets[p1_idx].cards.clone();
        self.start_match_with_p1_deck(p1_cards, MatchKind::FullPreset, increment_seed);
    }

    /// Launch a Free Battle with the active Codex custom slot (ALWAYS exempt from Career locks).
    pub fn start_custom_deck_match(&mut self, increment_seed: bool) {
        let slot = self.codex_slot.min(CUSTOM_DECK_SLOTS - 1);
        self.set_active_deck(ActiveDeckRef::Custom(slot));
        let deck = match self.validate_active_deck_structural() {
            Ok(d) => d,
            Err(msg) => {
                self.status_line = msg;
                return;
            }
        };
        self.start_match_with_p1_deck(deck, MatchKind::CustomDeck, increment_seed);
    }

    /// Launch a Free Battle using the globally selected `active_deck` (any Custom Slot 1..8 or
    /// Official Preset 1..8). ALWAYS exempt from Career Mode card collection locks!
    /// When `menu_hotseat_2p` is enabled, launches Local 2-Player Hotseat PvP instead of vs AI.
    pub fn start_active_deck_match(&mut self, increment_seed: bool) {
        if self.menu_hotseat_2p {
            self.start_hotseat_match(increment_seed);
            return;
        }
        let deck = match self.validate_active_deck_structural() {
            Ok(d) => d,
            Err(msg) => {
                self.status_line = msg;
                return;
            }
        };
        let kind = match self.active_deck {
            ActiveDeckRef::Custom(_) => MatchKind::CustomDeck,
            ActiveDeckRef::Preset(_) => MatchKind::FullPreset,
        };
        self.start_match_with_p1_deck(deck, kind, increment_seed);
    }

    /// Launch a Local 2-Player Hotseat PvP match (ALWAYS exempt from Career locks).
    /// Both P1 and P2 can freely use any of the 8 Official Presets or 8 valid Custom Deck Slots.
    pub fn start_hotseat_match(&mut self, increment_seed: bool) {
        let p1_deck = match self.validate_active_deck_structural() {
            Ok(d) => d,
            Err(msg) => {
                self.status_line = msg;
                return;
            }
        };
        let p2_deck = self.deck_cards_for(self.p2_deck);
        if validate_deck(&p2_deck, self.catalog).is_err() {
            self.status_line = tr4(
                self.locale,
                "P2 牌组尚未满 15 张或不符合构筑规则，请按 [X] 或 [←/→] 切换合法 P2 牌组",
                "P2 牌組尚未滿 15 張或不符合構築規則，請按 [X] 或 [←/→] 切換合法 P2 牌組",
                "P2 deck is incomplete/invalid (needs 15 legal cards) — press [X] or [Lt/Rt] to switch",
                "P2 デッキが不完全です（15枚必要）— [X] または [←/→] で有効なデッキを選択してください",
            )
            .into();
            return;
        }
        if increment_seed {
            self.match_seed = self.match_seed.wrapping_add(37).max(1);
        }
        let first_player = self.menu_first_player.resolve(self.match_seed);
        match create_game_with_catalog(
            [&p1_deck, &p2_deck],
            self.match_seed,
            first_player,
            RulesVersion::TurnDrawV1,
            self.catalog,
        ) {
            Ok(game) => {
                self.match_kind = MatchKind::Hotseat2P;
                self.active_opponent_npc_id = None;
                self.active_bot_strategy = BotStrategy::Neutral;
                self.match_archived = false;
                self.last_match_rewards = None;
                self.active_replay = Some(Replay::v1(
                    [&p1_deck, &p2_deck],
                    self.match_seed,
                    first_player,
                    RulesVersion::TurnDrawV1,
                ));
                self.game = game;
                self.screen = ScreenMode::Tabletop;
                self.play_state = PlayInputState::SelectCard;
                self.pause_menu_open = false;
                self.pass_confirm_open = false;
                self.battle_fx.reset();
                self.pack_opening = None;
                self.pack_ceremony_claimed = false;
                self.deck_tracker_open = false;
                self.deck_tracker_scroll = 0;
                self.match_max_chain = 0;
                self.last_share_card = None;
                self.share_card_copied_feedback = false;
                self.presenter.reset();
                self.board_row = 1;
                self.board_col = 0;
                self.hand_cursor = 0;
                self.selected_hand = None;
                self.mulligan_cursor = 0;
                self.mulligan_marks = [false; OPENING_HAND_SIZE];
                self.show_finished_overlay = false;
                self.hotseat_mulligan_player = Player::P1;
                self.hotseat_curtain = None;
                self.hotseat_last_revealed_player = Some(Player::P1);
                let first_tag = if first_player == Player::P1 {
                    tr4(self.locale, "P1 先手", "P1 先手", "P1 First", "P1 先攻")
                } else {
                    tr4(self.locale, "P2 先手", "P2 先手", "P2 First", "P2 先攻")
                };
                let p1_label = self.active_deck_label();
                let p2_label = self.p2_deck_label();
                self.status_line = match self.locale {
                    Locale::ZhCn => format!(
                        "本地双人 2P · P1 起手换牌（{p1_label} vs {p2_label} · {first_tag} · Seed {}）",
                        self.match_seed
                    ),
                    Locale::ZhTw => format!(
                        "本地雙人 2P · P1 起手換牌（{p1_label} vs {p2_label} · {first_tag} · Seed {}）",
                        self.match_seed
                    ),
                    Locale::En => format!(
                        "Hotseat 2P · P1 Mulligan ({p1_label} vs {p2_label} · {first_tag} · Seed {})",
                        self.match_seed
                    ),
                    Locale::Ja => format!(
                        "ローカル 2P · P1 マリガン（{p1_label} vs {p2_label}・{first_tag}・Seed {}）",
                        self.match_seed
                    ),
                };
            }
            Err(err) => {
                self.status_line = format!("创建本地双人对局失败：{err}");
            }
        }
    }

    fn start_match_with_p1_deck(
        &mut self,
        p1_deck: Vec<CardId>,
        kind: MatchKind,
        increment_seed: bool,
    ) {
        let presets = self.catalog.presets();
        if presets.is_empty() {
            self.start_demo_showcase();
            return;
        }
        if increment_seed {
            self.match_seed = self.match_seed.wrapping_add(37).max(1);
        }
        let p2_idx = self.menu_p2_preset.min(presets.len() - 1);
        let p2_preset = &presets[p2_idx];
        let first_player = self.menu_first_player.resolve(self.match_seed);

        match create_game_with_catalog(
            [&p1_deck, &p2_preset.cards],
            self.match_seed,
            first_player,
            RulesVersion::TurnDrawV1,
            self.catalog,
        ) {
            Ok(game) => {
                self.match_kind = kind.clone();
                self.active_opponent_npc_id = None;
                self.active_bot_strategy = BotStrategy::Neutral;
                self.match_archived = false;
                self.last_match_rewards = None;
                self.active_replay = Some(Replay::v1(
                    [&p1_deck, &p2_preset.cards],
                    self.match_seed,
                    first_player,
                    RulesVersion::TurnDrawV1,
                ));
                self.game = game;
                self.screen = ScreenMode::Tabletop;
                self.play_state = PlayInputState::SelectCard;
                self.pause_menu_open = false;
                self.pass_confirm_open = false;
                self.battle_fx.reset();
                self.pack_opening = None;
                self.pack_ceremony_claimed = false;
                self.deck_tracker_open = false;
                self.deck_tracker_scroll = 0;
                self.match_max_chain = 0;
                self.last_share_card = None;
                self.share_card_copied_feedback = false;
                self.presenter.reset();
                self.board_row = 1;
                self.board_col = 0;
                self.hand_cursor = 0;
                self.selected_hand = None;
                self.mulligan_cursor = 0;
                self.mulligan_marks = [false; OPENING_HAND_SIZE];
                self.show_finished_overlay = false;
                self.hotseat_curtain = None;
                self.hotseat_last_revealed_player = None;
                self.hotseat_mulligan_player = Player::P1;
                self.active_match_uses_qbi = false;

                let mut qbi_fallback_msg: Option<String> = None;
                let mut qbi_connected_name: Option<String> = None;
                if self.p2_engine_backend != P2EngineBackend::BuiltInAi {
                    match self.ensure_qbi_connected() {
                        Ok(name) => {
                            self.active_match_uses_qbi = true;
                            qbi_connected_name = Some(name);
                        }
                        Err(err) => {
                            self.fallback_qbi_to_builtin(&err);
                            qbi_fallback_msg = Some(self.status_line.clone());
                        }
                    }
                }

                let first_tag = if first_player == Player::P1 {
                    tr4(self.locale, "P1 先手", "P1 先手", "P1 First", "P1 先攻")
                } else {
                    tr4(self.locale, "AI 先手", "AI 先手", "AI First", "AI 先攻")
                };
                let p1_label = self.active_deck_label();
                let diff_tag = if let Some(ref name) = qbi_connected_name {
                    format!("QBI:{name}")
                } else {
                    difficulty_label(self.ai_difficulty, self.locale).to_string()
                };
                if let Some(msg) = qbi_fallback_msg {
                    self.status_line = msg;
                } else {
                    self.status_line = match self.locale {
                        Locale::ZhCn => format!(
                            "开局换牌（{p1_label} vs {}[{diff_tag}] · {first_tag} · Seed {}）",
                            p2_preset.name, self.match_seed
                        ),
                        Locale::ZhTw => format!(
                            "開局換牌（{p1_label} vs {}[{diff_tag}] · {first_tag} · Seed {}）",
                            p2_preset.name, self.match_seed
                        ),
                        Locale::En => format!(
                            "Mulligan ({p1_label} vs {}[{diff_tag}] · {first_tag} · Seed {})",
                            p2_preset.id, self.match_seed
                        ),
                        Locale::Ja => format!(
                            "マリガン（{p1_label} vs {}[{diff_tag}]・{first_tag}・Seed {}）",
                            p2_preset.id, self.match_seed
                        ),
                    };
                }
            }
            Err(err) => {
                self.status_line = format!("创建对局失败：{err}");
            }
        }
    }

    /// Launch a World Tour Challenger or Shadowblood Queen Boss battle.
    pub fn start_tour_match(&mut self, npc_id: &str, increment_seed: bool) {
        let Some(challenger) = tour_find_by_npc_id(npc_id) else {
            return;
        };
        // Enforce sequential region & Boss unlock ladder in Career Mode (Decision 1.A)
        if self.career_mode {
            let unlocked = if challenger.is_boss() {
                is_boss_unlocked(&self.career_progress)
            } else {
                is_region_unlocked(&self.career_progress, challenger.region())
            };
            if !unlocked {
                let stage = CareerCatalog::embedded().region_stage(if challenger.is_boss() {
                    qbt_core::BOSS_PROGRESSION_REGION_ID
                } else {
                    challenger.region()
                });
                let rank_now = self.blood_rank().rank;
                let def_now = self.career_progress.defeated_challenger_count();
                self.status_line = if let Some(st) = stage {
                    match self.locale {
                        Locale::ZhCn => format!(
                            "生涯模式尚未解锁「{}」：需战血 Lv.{} 且击败 {} 位牌手（当前 Lv.{rank_now} · {def_now} 胜）",
                            st.name(self.locale),
                            st.min_rank,
                            st.min_defeated
                        ),
                        Locale::ZhTw => format!(
                            "生涯模式尚未解鎖「{}」：需戰血 Lv.{} 且擊敗 {} 位牌手（目前 Lv.{rank_now} · {def_now} 勝）",
                            st.name(self.locale),
                            st.min_rank,
                            st.min_defeated
                        ),
                        Locale::En => format!(
                            "Career Locked \"{}\": requires Rank {} & {} wins (now Rank {rank_now} · {def_now} wins)",
                            st.name(self.locale),
                            st.min_rank,
                            st.min_defeated
                        ),
                        Locale::Ja => format!(
                            "キャリア未解放「{}」：ランク{}＆{}勝が必要（現在 Lv.{rank_now}・{def_now}勝）",
                            st.name(self.locale),
                            st.min_rank,
                            st.min_defeated
                        ),
                    }
                } else {
                    tr4(
                        self.locale,
                        "生涯模式该区域尚未解锁（可回大厅切换自由模式）",
                        "生涯模式該區域尚未解鎖（可回大廳切換自由模式）",
                        "Region locked in Career Mode (switch to Free Play in Hub)",
                        "キャリア未解放エリアです（ハブでフリーモードに切替可能）",
                    )
                    .into()
                };
                return;
            }
        }

        let p1_deck = match self.validate_active_deck_for_battle() {
            Ok(d) => d,
            Err(msg) => {
                self.status_line = msg;
                return;
            }
        };

        if increment_seed {
            self.match_seed = self.match_seed.wrapping_add(37).max(1);
        }
        let first_player = self.menu_first_player.resolve(self.match_seed);

        let setup_res: Result<(Game, Replay), String> = match challenger {
            TourEntry::Boss(boss) => create_boss_opening_position_with_catalog(
                boss,
                &p1_deck,
                self.match_seed,
                first_player,
                RulesVersion::TurnDrawV1,
                self.catalog,
            )
            .and_then(|pos| {
                let game =
                    create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, self.catalog)?;
                let replay = Replay::v2(&pos, RulesVersion::TurnDrawV1);
                Ok((game, replay))
            })
            .map_err(|e| e.to_string()),
            TourEntry::Challenger(npc) => create_game_with_catalog(
                [&p1_deck, &npc.deck],
                self.match_seed,
                first_player,
                RulesVersion::TurnDrawV1,
                self.catalog,
            )
            .map(|game| {
                let replay = Replay::v1(
                    [&p1_deck, &npc.deck],
                    self.match_seed,
                    first_player,
                    RulesVersion::TurnDrawV1,
                );
                (game, replay)
            })
            .map_err(|e| e.to_string()),
        };

        match setup_res {
            Ok((game, replay)) => {
                let npc_id_owned = challenger.npc_id().to_string();
                let is_boss = challenger.is_boss();
                self.match_kind = MatchKind::WorldTour {
                    npc_id: npc_id_owned.clone(),
                    is_boss,
                };
                self.active_opponent_npc_id = Some(npc_id_owned);
                self.active_bot_strategy = challenger.bot_strategy();
                self.match_archived = false;
                self.last_match_rewards = None;
                self.active_replay = Some(replay);
                self.game = game;
                self.screen = ScreenMode::Tabletop;
                self.play_state = PlayInputState::SelectCard;
                self.pause_menu_open = false;
                self.pass_confirm_open = false;
                self.battle_fx.reset();
                self.pack_opening = None;
                self.pack_ceremony_claimed = false;
                self.deck_tracker_open = false;
                self.deck_tracker_scroll = 0;
                self.match_max_chain = 0;
                self.last_share_card = None;
                self.share_card_copied_feedback = false;
                self.presenter.reset();
                self.board_row = 1;
                self.board_col = 0;
                self.hand_cursor = 0;
                self.selected_hand = None;
                self.mulligan_cursor = 0;
                self.mulligan_marks = [false; OPENING_HAND_SIZE];
                self.show_finished_overlay = false;
                self.hotseat_curtain = None;
                self.hotseat_last_revealed_player = None;
                self.hotseat_mulligan_player = Player::P1;

                let opp_name = challenger.display_name(self.locale);
                let diff_tag = difficulty_label(self.ai_difficulty, self.locale);
                self.status_line = if is_boss {
                    match self.locale {
                        Locale::ZhCn => format!(
                            "★ 终极 Boss 战：{opp_name} [{diff_tag}]（B5 已预置 #145 黑红女王）— 换牌后开战！"
                        ),
                        Locale::ZhTw => format!(
                            "★ 終極 Boss 戰：{opp_name} [{diff_tag}]（B5 已預置 #145 黑紅女王）— 換牌後開戰！"
                        ),
                        Locale::En => format!(
                            "★ Boss Battle: {opp_name} [{diff_tag}] (#145 pre-placed on B5) — Mulligan to begin!"
                        ),
                        Locale::Ja => format!(
                            "★ 最終ボス戦：{opp_name} [{diff_tag}]（B5に#145配置済）— マリガンして開始！"
                        ),
                    }
                } else {
                    match self.locale {
                        Locale::ZhCn => format!(
                            "世界巡回战：vs {opp_name} ({} · {diff_tag}) — [Space/1-5]换牌 [Enter]开局",
                            challenger.strategy_name()
                        ),
                        Locale::ZhTw => format!(
                            "世界巡迴戰：vs {opp_name} ({} · {diff_tag}) — [Space/1-5]換牌 [Enter]開局",
                            challenger.strategy_name()
                        ),
                        Locale::En => format!(
                            "World Tour: vs {opp_name} ({} · {diff_tag}) — [Space/1-5]Mulligan [Enter]Confirm",
                            challenger.strategy_name()
                        ),
                        Locale::Ja => format!(
                            "ワールドツアー：vs {opp_name} ({}・{diff_tag}) — [Space/1-5]マリガン [Enter]開始",
                            challenger.strategy_name()
                        ),
                    }
                };
            }
            Err(err) => {
                self.status_line = format!("世界巡回开局失败：{err}");
            }
        }
    }

    pub fn active_opponent_display_name(&self) -> String {
        match &self.match_kind {
            MatchKind::Hotseat2P => {
                return format!("P2 ({})", self.p2_deck_label());
            }
            MatchKind::Tournament { round, .. } => {
                if let Some(spec) = TournamentCatalog::embedded().round(*round) {
                    return spec.opponent_name(self.locale).to_string();
                }
            }
            MatchKind::GoldSaucerChallenge { challenge_id } => {
                if let Some(ch) = GoldSaucerCatalog::embedded().challenge(challenge_id) {
                    return ch.opponent_name(self.locale).to_string();
                }
            }
            MatchKind::GoldSaucerSurvival {
                challenge_id,
                round,
            } => {
                if let Some(spec) = GoldSaucerCatalog::embedded()
                    .survival(challenge_id)
                    .and_then(|s| s.round(*round))
                {
                    return spec.opponent_name(self.locale).to_string();
                }
            }
            MatchKind::DailyChallenge { date_yyyymmdd, .. } => {
                if let Ok(spec) = generate_daily_challenge(*date_yyyymmdd) {
                    return spec.opponent_name(self.locale).to_string();
                }
            }
            MatchKind::MakoDraft { .. } => {
                if let Some(opp) = self
                    .draft_session
                    .as_ref()
                    .and_then(|s| s.current_opponent())
                {
                    return opp.name(self.locale).to_string();
                }
            }
            _ => {}
        }
        if let Some(ref npc_id) = self.active_opponent_npc_id
            && let Some(ch) = tour_find_by_npc_id(npc_id)
        {
            return ch.display_name(self.locale).to_string();
        }
        if self.is_qbi_match() {
            return self.p2_engine_label();
        }
        self.current_p2_preset_name().to_string()
    }

    pub(super) fn current_match_titles(&self) -> (String, String) {
        match &self.match_kind {
            MatchKind::DemoShowcase => ("8卡样张残局".into(), "Demo Showcase".into()),
            MatchKind::Hotseat2P => (
                format!(
                    "本地双人 2P：{} vs {}",
                    self.deck_label_for(self.active_deck, Locale::ZhCn),
                    self.deck_label_for(self.p2_deck, Locale::ZhCn)
                ),
                format!(
                    "Hotseat 2P: {} vs {}",
                    self.deck_label_for(self.active_deck, Locale::En),
                    self.deck_label_for(self.p2_deck, Locale::En)
                ),
            ),
            MatchKind::CustomDeck | MatchKind::FullPreset => (
                format!(
                    "{} vs {}",
                    self.deck_label_for(self.active_deck, Locale::ZhCn),
                    self.current_p2_preset_name()
                ),
                format!(
                    "{} vs {}",
                    self.deck_label_for(self.active_deck, Locale::En),
                    self.current_p2_preset_name()
                ),
            ),
            MatchKind::WorldTour { npc_id, is_boss } => {
                if let Some(ch) = tour_find_by_npc_id(npc_id) {
                    if *is_boss {
                        (
                            format!("★ Boss战 vs {}", ch.name_zh()),
                            format!("★ Boss vs {}", ch.name_en()),
                        )
                    } else {
                        (
                            format!("巡回战 vs {}", ch.name_zh()),
                            format!("Tour vs {}", ch.name_en()),
                        )
                    }
                } else {
                    (format!("巡回战 vs {npc_id}"), format!("Tour vs {npc_id}"))
                }
            }
            MatchKind::Tournament { round, .. } => {
                if let Some(spec) = TournamentCatalog::embedded().round(*round) {
                    (
                        format!(
                            "神罗丸 R{} vs {}",
                            spec.round,
                            spec.opponent_name(Locale::ZhCn)
                        ),
                        format!(
                            "Shinra-8 R{} vs {}",
                            spec.round,
                            spec.opponent_name(Locale::En)
                        ),
                    )
                } else {
                    (
                        format!("神罗丸锦标赛 R{round}"),
                        format!("Shinra-8 R{round}"),
                    )
                }
            }
            MatchKind::GoldSaucerChallenge { challenge_id } => {
                if let Some(ch) = GoldSaucerCatalog::embedded().challenge(challenge_id) {
                    (
                        format!("金碟挑战·{}", ch.name(Locale::ZhCn)),
                        format!("Gold Saucer: {}", ch.name(Locale::En)),
                    )
                } else {
                    (
                        format!("金碟挑战 {challenge_id}"),
                        format!("Gold Saucer {challenge_id}"),
                    )
                }
            }
            MatchKind::GoldSaucerSurvival {
                challenge_id,
                round,
            } => {
                if let Some(surv) = GoldSaucerCatalog::embedded().survival(challenge_id) {
                    (
                        format!("金碟生存·{} R{round}", surv.name(Locale::ZhCn)),
                        format!("Survival: {} R{round}", surv.name(Locale::En)),
                    )
                } else {
                    (
                        format!("金碟生存 {challenge_id} R{round}"),
                        format!("Survival {challenge_id} R{round}"),
                    )
                }
            }
            MatchKind::DailyChallenge { date_yyyymmdd, .. } => {
                let d = format_daily_date(*date_yyyymmdd);
                (format!("每日挑战 {d}"), format!("Daily Challenge {d}"))
            }
            MatchKind::Expedition => ("魔晄远征".into(), "Mako Expedition".into()),
            MatchKind::MakoDraft { match_index } => (
                format!("魔晄轮抽 第{match_index}战"),
                format!("Mako Draft Match #{match_index}"),
            ),
        }
    }

    pub(super) fn on_match_finished(&mut self) {
        self.show_finished_overlay = true;
        self.finished_cursor = 0;
        if self.expedition_table() {
            self.expedition.bar = Some(0);
            return;
        }
        let score = score_breakdown_with_catalog(&self.game, self.catalog);
        let p1_won = score.winner == Some(Player::P1);
        let mut extra_zh = String::new();
        let mut extra_en = String::new();

        if !self.match_archived {
            let mut rewards = MatchRewardSummary::default();
            match self.match_kind.clone() {
                MatchKind::WorldTour { npc_id, .. } => {
                    if p1_won {
                        let diff = to_challenger_difficulty(self.ai_difficulty);
                        self.storage.mark_challenger_defeated(&npc_id);
                        rewards = self.apply_career_update(|p| {
                            p.record_challenger_win(
                                &npc_id,
                                diff,
                                score.scores[0],
                                score.scores[1],
                            );
                        });
                        extra_zh = " ★已记录击败！".into();
                        extra_en = " ★Victory saved!".into();
                    }
                }
                MatchKind::GoldSaucerChallenge { challenge_id } => {
                    if p1_won {
                        rewards = self.apply_career_update(|p| {
                            p.record_gold_saucer_win(
                                &challenge_id,
                                score.scores[0],
                                score.scores[1],
                            );
                        });
                        extra_zh = " ★金碟挑战达成！".into();
                        extra_en = " ★Challenge cleared!".into();
                    }
                }
                MatchKind::Tournament { .. } => {
                    if let Some(snap) = self.tournament_session.as_ref().map(|s| s.snapshot()) {
                        if matches!(
                            snap.status,
                            TournamentStatus::Champion
                                | TournamentStatus::ExhibitionCleared
                                | TournamentStatus::Eliminated
                        ) {
                            rewards = self.apply_career_update(|p| {
                                p.record_tournament_run(
                                    snap.wins,
                                    snap.championship_won,
                                    snap.exhibition_cleared,
                                );
                            });
                        }
                        rewards.tournament_round_won = snap.round_won;
                        rewards.tournament_status = Some(snap.status);
                        rewards.tournament_can_retry = snap.can_retry;
                        rewards.tournament_can_advance = snap.can_advance;
                        rewards.tournament_can_exhibition = snap.can_start_exhibition;
                    }
                }
                MatchKind::GoldSaucerSurvival { challenge_id, .. } => {
                    if let Some(snap) = self.survival_session.as_ref().map(|s| s.snapshot()) {
                        let rounds_cleared = snap.round_scores.len();
                        let bonus_earned = snap
                            .round_scores
                            .last()
                            .is_some_and(|r| r.bonus_draw_earned);
                        if snap.status.is_finished() {
                            rewards = self.apply_career_update(|p| {
                                p.record_survival_run(
                                    &challenge_id,
                                    snap.status,
                                    snap.cumulative_player_score,
                                    rounds_cleared,
                                );
                            });
                        }
                        rewards.survival_medal = snap.status.medal();
                        rewards.survival_status = Some(snap.status);
                        rewards.survival_cumulative =
                            Some((snap.cumulative_player_score, snap.cumulative_opponent_score));
                        rewards.survival_bonus_earned = bonus_earned;
                        rewards.survival_can_advance = snap.can_advance;
                    }
                }
                MatchKind::DailyChallenge { date_yyyymmdd, .. } => {
                    let medal = generate_daily_challenge(date_yyyymmdd)
                        .ok()
                        .and_then(|spec| {
                            evaluate_daily_medal(p1_won, score.scores[0], spec.targets)
                        });
                    let (_rec, is_new_best) = self.storage.record_daily_attempt(
                        date_yyyymmdd,
                        p1_won,
                        score.scores[0],
                        score.scores[1],
                        medal,
                    );
                    rewards.daily_date = Some(date_yyyymmdd);
                    rewards.daily_medal = medal;
                    rewards.daily_is_new_best = is_new_best;
                    if p1_won {
                        extra_zh = " ★每日挑战通关！".into();
                        extra_en = " ★Daily cleared!".into();
                    }
                }
                MatchKind::MakoDraft { .. } => {
                    if let Some(sess) = self.draft_session.as_mut() {
                        if !sess.snapshot().match_settled {
                            let _ = sess.record_external_match_result(
                                score.scores[0],
                                score.scores[1],
                                score.winner,
                            );
                        }
                        let snap = sess.snapshot();
                        let saved = sess.clone();
                        self.storage.set_active_draft(Some(saved));
                        if snap.status.is_finished() {
                            self.storage.record_draft_run_finished(
                                snap.status == DraftStatus::Cleared,
                                snap.wins,
                                snap.best_score,
                            );
                        }
                        rewards.draft_record = Some((snap.wins, snap.losses));
                        rewards.draft_status = Some(snap.status);
                        rewards.draft_can_advance = snap.can_start_next_match;
                        if snap.status == DraftStatus::Cleared {
                            extra_zh = " ★魔晄轮抽 5 胜制霸！".into();
                            extra_en = " ★Mako Draft 5-Win Clear!".into();
                        }
                    }
                }
                _ => {}
            }

            if let Some(line) = self.active_opponent_banter_result(p1_won) {
                rewards.banter_speaker = Some(self.active_opponent_display_name());
                rewards.banter_line = Some(line.to_string());
            }
            if !rewards.newly_unlocked.is_empty() {
                let n = rewards.newly_unlocked.len();
                extra_zh.push_str(&format!(" ★解锁 {n} 种新卡！"));
                extra_en.push_str(&format!(" ★{n} new cards!"));
            }
            if rewards.rank_up
                && let Some(ref nr) = rewards.new_rank
            {
                extra_zh.push_str(&format!(
                    " ★升段 Lv.{} {}！",
                    nr.rank,
                    nr.title(Locale::ZhCn)
                ));
                extra_en.push_str(&format!(
                    " ★Rank Up Lv.{} {}!",
                    nr.rank,
                    nr.title(Locale::En)
                ));
            }
            self.last_match_rewards = Some(rewards);
            self.pack_ceremony_claimed = false;
            self.deck_tracker_open = false;
            if self.has_unclaimed_pack() {
                self.finished_cursor = 4;
            }

            if let Some(replay) = self.active_replay.clone() {
                let (title_zh, title_en) = self.current_match_titles();
                let step_count = replay.commands.len();
                self.storage.record_replay(SavedReplay {
                    id: 0,
                    title_zh,
                    title_en,
                    p1_score: score.scores[0],
                    p2_score: score.scores[1],
                    winner: score.winner,
                    opponent_npc_id: self.active_opponent_npc_id.clone(),
                    step_count,
                    replay,
                });
            }
            self.match_archived = true;
        }

        self.status_line = match self.locale {
            Locale::ZhCn => format!("对局结束！{extra_zh}"),
            Locale::ZhTw => format!("對局結束！{extra_zh}"),
            Locale::En => format!("Match finished!{extra_en}"),
            Locale::Ja => format!("対戦終了！{extra_en}"),
        };
    }

    pub(super) fn rematch_current_kind(&mut self, increment_seed: bool) {
        match self.match_kind.clone() {
            MatchKind::Expedition => self.expedition.inspect = true,
            MatchKind::DemoShowcase => self.start_demo_showcase(),
            MatchKind::Hotseat2P => self.start_hotseat_match(increment_seed),
            MatchKind::CustomDeck | MatchKind::FullPreset => {
                self.start_active_deck_match(increment_seed)
            }
            MatchKind::WorldTour { npc_id, .. } => self.start_tour_match(&npc_id, increment_seed),
            MatchKind::Tournament { .. } => self.resume_or_advance_tournament(),
            MatchKind::GoldSaucerChallenge { challenge_id } => {
                self.start_gold_saucer_challenge(&challenge_id, increment_seed)
            }
            MatchKind::GoldSaucerSurvival { .. } => self.resume_or_advance_survival(),
            MatchKind::DailyChallenge {
                date_yyyymmdd,
                use_shared_deck,
            } => self.start_daily_challenge(date_yyyymmdd, use_shared_deck),
            MatchKind::MakoDraft { .. } => {
                if self
                    .draft_session
                    .as_ref()
                    .is_some_and(|s| s.snapshot().can_start_next_match)
                {
                    self.draft_primary_action();
                } else {
                    self.open_draft();
                }
            }
        }
    }

    pub fn current_move_preview(&self) -> Option<MovePreview> {
        if self.game.phase != Phase::Playing
            || self.play_state != PlayInputState::PlaceCard
            || self.hotseat_curtain.is_some()
        {
            return None;
        }
        let h = self.selected_hand?;
        let actor = self.active_human_player();
        simulate_move_preview_with_catalog(
            &self.game,
            actor,
            h,
            self.board_row,
            self.board_col,
            self.catalog,
        )
    }

    pub fn is_legal_target(&self, row: usize, col: usize) -> bool {
        if self.game.phase != Phase::Playing
            || self.play_state != PlayInputState::PlaceCard
            || self.hotseat_curtain.is_some()
        {
            return false;
        }
        let Some(h) = self.selected_hand else {
            return false;
        };
        let actor = self.active_human_player();
        legal_moves_with_catalog(&self.game, actor, self.catalog)
            .iter()
            .any(|m| m.hand_index == h && m.row == row && m.col == col)
    }

    pub(super) fn on_tabletop_key(&mut self, key: KeyEvent) {
        let code = key.code;
        if self.hotseat_curtain.is_some() {
            match code {
                KeyCode::Enter | KeyCode::Char(' ') => self.reveal_hotseat_curtain(),
                KeyCode::Esc => {
                    self.pause_menu_open = true;
                    self.pause_menu_cursor = 0;
                }
                _ => {}
            }
            return;
        }
        match self.game.phase {
            Phase::Mulligan => {
                self.on_mulligan_key(code);
                return;
            }
            Phase::Finished => {
                if self.presenter.is_blocking() {
                    if matches!(code, KeyCode::Enter | KeyCode::Char(' ')) {
                        self.skip_presentation_beat();
                    }
                    return;
                }
                self.on_finished_key(code);
                return;
            }
            Phase::Playing => {}
        }

        match code {
            KeyCode::Char('d') | KeyCode::Char('D') => self.toggle_deck_tracker(),
            KeyCode::Char('x') | KeyCode::Char('X') => self.toggle_tabletop_multipv(),
            KeyCode::Char('f') | KeyCode::Char('F') if self.tabletop_multipv_open => {
                self.toggle_multipv_search_mode();
            }
            KeyCode::Char('r') | KeyCode::Char('R') => self.rematch_current_kind(false),
            KeyCode::Char('n') | KeyCode::Char('N') => self.rematch_current_kind(true),
            KeyCode::Char('H') => {
                self.open_menu();
            }
            _ => {}
        }
    }

    pub fn skip_presentation_beat(&mut self) {
        let speed = self.controls.anim_speed;
        if let Some(cmd) = self.presenter.skip_current(speed) {
            self.handle_presenter_command(cmd);
        }
    }

    pub(super) fn execute_human_pass(&mut self, actor: Player) {
        if self.exec_pass_move(actor).is_ok() {
            self.selected_hand = None;
            self.play_state = PlayInputState::SelectCard;
            self.status_line = if self.is_hotseat() {
                let p_tag = if actor == Player::P1 { "P1" } else { "P2" };
                match self.locale {
                    Locale::ZhCn => format!("{p_tag} 选择了 PASS"),
                    Locale::ZhTw => format!("{p_tag} 選擇了 PASS"),
                    Locale::En => format!("{p_tag} passed"),
                    Locale::Ja => format!("{p_tag} がパスしました"),
                }
            } else {
                tr4(
                    self.locale,
                    "你选择了 PASS",
                    "你選擇了 PASS",
                    "You passed",
                    "パスしました",
                )
                .into()
            };
            self.handle_presenter_command(PresenterCommand::CheckNextTurn);
        }
    }

    pub(super) fn on_tabletop_action(&mut self, action: InputAction) {
        if self.hotseat_curtain.is_some() {
            match action {
                InputAction::Confirm | InputAction::SkipAnim | InputAction::NextTab => {
                    self.reveal_hotseat_curtain()
                }
                InputAction::Cancel => {
                    self.pause_menu_open = true;
                    self.pause_menu_cursor = 0;
                }
                _ => {}
            }
            return;
        }
        match self.game.phase {
            Phase::Mulligan => {
                self.on_mulligan_action(action);
                return;
            }
            Phase::Finished => {
                if self.presenter.is_blocking() {
                    if matches!(
                        action,
                        InputAction::Confirm | InputAction::SkipAnim | InputAction::NextTab
                    ) {
                        self.skip_presentation_beat();
                    }
                    return;
                }
                self.on_finished_action(action);
                return;
            }
            Phase::Playing => {}
        }

        // During non-interactive presentation beats (P1 commit/resolve, opponent scan, auto-pass),
        // Confirm/Space/RB fast-forwards the current beat cleanly; Cancel opens pause menu.
        if self.presenter.is_blocking() {
            match action {
                InputAction::Confirm | InputAction::SkipAnim | InputAction::NextTab => {
                    self.skip_presentation_beat()
                }
                InputAction::Cancel => {
                    self.pause_menu_open = true;
                    self.pause_menu_cursor = 0;
                }
                _ => {}
            }
            return;
        }

        // Safety check: in AI modes, if P2 is to act while presenter is idle, kick off CheckNextTurn.
        // In Hotseat 2P, if turn belongs to the other human player not yet revealed, raise Privacy Curtain.
        let actor = self.active_human_player();
        if self.game.turn != actor || (!self.is_hotseat() && self.game.turn != Player::P1) {
            self.handle_presenter_command(PresenterCommand::CheckNextTurn);
            return;
        }
        let hand_len = self.game.hands[actor.index()].len();

        match action {
            InputAction::Rematch => {
                self.rematch_current_kind(false);
                return;
            }
            InputAction::Pass => {
                if self.controls.pass_confirm_enabled {
                    self.pass_confirm_open = true;
                    self.pass_confirm_cursor = 0;
                    self.status_line = tr4(
                        self.locale,
                        "PASS 防误触确认 · 确认过牌或取消继续出牌",
                        "PASS 防誤觸確認 · 確認過牌或取消繼續出牌",
                        "Confirm PASS or cancel to keep playing",
                        "パス確認 · 決定でパス、キャンセルで続行",
                    )
                    .into();
                } else {
                    self.execute_human_pass(actor);
                }
                return;
            }
            InputAction::SelectSlot(idx) => {
                if idx < hand_len {
                    self.select_hand_slot(idx);
                }
                return;
            }
            _ => {}
        }

        match self.play_state {
            PlayInputState::SelectCard => match action {
                // Strictly locked inside hand dock: Up/Down NEVER jump into the board!
                InputAction::MoveLeft => {
                    self.hand_cursor = self.hand_cursor.saturating_sub(1);
                }
                InputAction::MoveRight => {
                    if self.hand_cursor + 1 < hand_len {
                        self.hand_cursor += 1;
                    }
                }
                InputAction::MoveUp | InputAction::MoveDown => {}
                InputAction::Confirm => {
                    if self.hand_cursor < hand_len {
                        self.select_hand_slot(self.hand_cursor);
                    }
                }
                InputAction::InspectBoard => {
                    self.selected_hand = None;
                    self.play_state = PlayInputState::InspectBoard;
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
                    // Never quit match directly on Esc in SelectCard — open lightweight pause menu!
                    self.pause_menu_open = true;
                    self.pause_menu_cursor = 0;
                }
                _ => {}
            },
            PlayInputState::PlaceCard => match action {
                // Strictly locked inside 3x5 board: bottom row Down NEVER drops to hand!
                InputAction::MoveUp => {
                    self.board_row = self.board_row.saturating_sub(1);
                }
                InputAction::MoveDown => {
                    if self.board_row + 1 < ROWS {
                        self.board_row += 1;
                    }
                }
                InputAction::MoveLeft => {
                    self.board_col = self.board_col.saturating_sub(1);
                }
                InputAction::MoveRight => {
                    if self.board_col + 1 < COLS {
                        self.board_col += 1;
                    }
                }
                InputAction::Confirm => {
                    self.try_play_selected(self.board_row, self.board_col);
                }
                InputAction::Cancel => {
                    // Sole exit back to SelectCard, preserving current hand_cursor!
                    self.selected_hand = None;
                    self.play_state = PlayInputState::SelectCard;
                    self.status_line = tr4(
                        self.locale,
                        "已解锁手牌，返回手牌栏",
                        "已解鎖手牌，返回手牌欄",
                        "Card unlocked — returned to hand",
                        "選択を解除し手札へ戻りました",
                    )
                    .into();
                }
                _ => {}
            },
            PlayInputState::InspectBoard => match action {
                InputAction::MoveUp => {
                    self.board_row = self.board_row.saturating_sub(1);
                }
                InputAction::MoveDown => {
                    if self.board_row + 1 < ROWS {
                        self.board_row += 1;
                    }
                }
                InputAction::MoveLeft => {
                    self.board_col = self.board_col.saturating_sub(1);
                }
                InputAction::MoveRight => {
                    if self.board_col + 1 < COLS {
                        self.board_col += 1;
                    }
                }
                InputAction::Cancel | InputAction::InspectBoard => {
                    self.play_state = PlayInputState::SelectCard;
                    self.status_line = tr4(
                        self.locale,
                        "已退出检视棋盘，返回手牌栏",
                        "已退出檢視棋盤，返回手牌欄",
                        "Exited inspect mode — returned to hand",
                        "盤面確認を終了し手札へ戻りました",
                    )
                    .into();
                }
                _ => {}
            },
        }
    }

    pub(super) fn on_mulligan_action(&mut self, action: InputAction) {
        let actor = self.active_human_player();
        let hand_len = self.game.hands[actor.index()].len().min(OPENING_HAND_SIZE);
        if hand_len == 0 {
            if matches!(action, InputAction::Confirm) {
                self.commit_mulligan();
            } else if matches!(action, InputAction::Cancel) {
                self.pause_menu_open = true;
                self.pause_menu_cursor = 0;
            }
            return;
        }
        match action {
            InputAction::Cancel => {
                if self.mulligan_focus_buttons {
                    self.mulligan_focus_buttons = false;
                } else {
                    // Never exit match directly on Cancel — open lightweight pause menu (Contract 5 Red Line 3)
                    self.pause_menu_open = true;
                    self.pause_menu_cursor = 0;
                }
            }
            InputAction::SelectSlot(idx) if idx < hand_len => {
                self.mulligan_focus_buttons = false;
                self.mulligan_cursor = idx;
                self.toggle_mulligan_slot(idx);
            }
            InputAction::MoveUp => {
                self.mulligan_focus_buttons = false;
            }
            InputAction::MoveDown => {
                self.mulligan_focus_buttons = true;
                self.mulligan_btn_cursor = self.mulligan_btn_cursor.min(1);
            }
            InputAction::MoveLeft => {
                if self.mulligan_focus_buttons {
                    self.mulligan_btn_cursor =
                        crate::widgets::button_bar::step_prev(self.mulligan_btn_cursor, 2);
                } else {
                    self.mulligan_cursor = self.mulligan_cursor.saturating_sub(1);
                }
            }
            InputAction::MoveRight => {
                if self.mulligan_focus_buttons {
                    self.mulligan_btn_cursor =
                        crate::widgets::button_bar::step_next(self.mulligan_btn_cursor, 2);
                } else if self.mulligan_cursor + 1 < hand_len {
                    self.mulligan_cursor += 1;
                }
            }
            InputAction::InspectBoard => {
                if self.mulligan_focus_buttons {
                    self.mulligan_btn_cursor = 1 - self.mulligan_btn_cursor.min(1);
                } else {
                    self.toggle_mulligan_slot(self.mulligan_cursor);
                }
            }
            InputAction::Confirm => {
                if self.mulligan_focus_buttons {
                    if self.mulligan_btn_cursor == 0 {
                        self.toggle_mulligan_all();
                    } else {
                        self.commit_mulligan();
                    }
                } else {
                    self.commit_mulligan();
                }
            }
            _ => {}
        }
    }

    pub(super) fn on_mulligan_key(&mut self, code: KeyCode) {
        let actor = self.active_human_player();
        let hand_len = self.game.hands[actor.index()].len().min(OPENING_HAND_SIZE);
        if hand_len == 0 {
            return;
        }
        match code {
            KeyCode::Left => self.on_mulligan_action(InputAction::MoveLeft),
            KeyCode::Right => self.on_mulligan_action(InputAction::MoveRight),
            KeyCode::Up => self.on_mulligan_action(InputAction::MoveUp),
            KeyCode::Down => self.on_mulligan_action(InputAction::MoveDown),
            KeyCode::Char(' ') => {
                if self.mulligan_focus_buttons {
                    self.on_mulligan_action(InputAction::Confirm);
                } else {
                    self.toggle_mulligan_slot(self.mulligan_cursor);
                }
            }
            KeyCode::Char(c) if ('1'..='5').contains(&c) => {
                let idx = (c as usize) - ('1' as usize);
                if idx < hand_len {
                    self.mulligan_focus_buttons = false;
                    self.mulligan_cursor = idx;
                    self.toggle_mulligan_slot(idx);
                }
            }
            KeyCode::Char('a') | KeyCode::Char('A') => {
                self.toggle_mulligan_all();
            }
            KeyCode::Enter => self.on_mulligan_action(InputAction::Confirm),
            KeyCode::Esc | KeyCode::Backspace => self.on_mulligan_action(InputAction::Cancel),
            KeyCode::Char('H') => self.open_menu(),
            _ => {}
        }
    }

    pub(super) fn toggle_mulligan_all(&mut self) {
        let actor = self.active_human_player();
        let hand_len = self.game.hands[actor.index()].len().min(OPENING_HAND_SIZE);
        let all_marked = self.mulligan_marks.iter().take(hand_len).all(|&m| m);
        for mark in self.mulligan_marks.iter_mut().take(hand_len) {
            *mark = !all_marked;
        }
        self.update_mulligan_status();
    }

    pub(super) fn toggle_mulligan_slot(&mut self, idx: usize) {
        if idx < OPENING_HAND_SIZE {
            self.mulligan_marks[idx] = !self.mulligan_marks[idx];
            self.update_mulligan_status();
        }
    }

    pub(super) fn update_mulligan_status(&mut self) {
        let count = self.mulligan_marks.iter().filter(|&&m| m).count();
        let prefix = if self.is_hotseat() {
            if self.hotseat_mulligan_player == Player::P1 {
                "P1 "
            } else {
                "P2 "
            }
        } else {
            ""
        };
        self.status_line = match self.locale {
            Locale::ZhCn => format!("{prefix}开局换牌 · 已勾选 {count}/5 张"),
            Locale::ZhTw => format!("{prefix}開局換牌 · 已勾選 {count}/5 張"),
            Locale::En => format!("{prefix}Mulligan · {count}/5 marked"),
            Locale::Ja => format!("{prefix}マリガン · {count}/5枚選択"),
        };
    }

    pub fn commit_mulligan(&mut self) {
        if self.game.phase != Phase::Mulligan {
            return;
        }
        let chosen_indices: Vec<usize> = self
            .mulligan_marks
            .iter()
            .enumerate()
            .filter_map(|(i, &mark)| if mark { Some(i) } else { None })
            .collect();

        if self.is_hotseat() {
            let actor = self.hotseat_mulligan_player;
            if let Err(err) = self.exec_mulligan_player(actor, &chosen_indices) {
                self.status_line = format!("换牌失败：{err}");
                return;
            }
            let swapped = chosen_indices.len();
            self.mulligan_marks = [false; OPENING_HAND_SIZE];
            self.mulligan_cursor = 0;
            self.mulligan_focus_buttons = false;
            self.mulligan_btn_cursor = 1;

            if actor == Player::P1 {
                self.game
                    .history
                    .push(format!("P1 起手换牌完成（换 {swapped} 张）"));
                self.hotseat_mulligan_player = Player::P2;
                self.deck_tracker_open = false;
                self.hotseat_curtain = Some(HotseatCurtain {
                    next_player: Player::P2,
                    reason: HotseatCurtainReason::OpeningMulligan,
                });
                let g = self.glyphs();
                self.status_line = match self.locale {
                    Locale::ZhCn => {
                        format!("P1 换牌完成 · 请交给 P2，按 {} 翻开起手牌", g.confirm())
                    }
                    Locale::ZhTw => {
                        format!("P1 換牌完成 · 請交給 P2，按 {} 翻開起手牌", g.confirm())
                    }
                    Locale::En => format!("P1 mulligan done · Pass to P2 & press {}", g.confirm()),
                    Locale::Ja => format!("P1 マリガン完了 · P2へ交代し {} で表示", g.confirm()),
                };
                return;
            }

            // P2 finished Mulligan -> Game enters Phase::Playing
            self.game
                .history
                .push(format!("P2 起手换牌完成（换 {swapped} 张）"));
            self.hand_cursor = 0;
            self.selected_hand = None;
            self.play_state = PlayInputState::SelectCard;
            self.show_finished_overlay = false;
            self.board_row = 1;
            self.board_col = if self.game.turn == Player::P1 {
                0
            } else {
                COLS - 1
            };

            if self.game.turn != Player::P2 {
                // Turn belongs to P1 while P2 was just looking at the screen -> raise anti-peek curtain!
                self.deck_tracker_open = false;
                self.hotseat_curtain = Some(HotseatCurtain {
                    next_player: self.game.turn,
                    reason: HotseatCurtainReason::TurnHandoff,
                });
                let g = self.glyphs();
                self.status_line = match self.locale {
                    Locale::ZhCn => {
                        format!("双人换牌完成 · P1 先手，请交给 P1 按 {} 开战", g.confirm())
                    }
                    Locale::ZhTw => {
                        format!("雙人換牌完成 · P1 先手，請交給 P1 按 {} 開戰", g.confirm())
                    }
                    Locale::En => {
                        format!("Mulligan done · P1 first — press {} to begin", g.confirm())
                    }
                    Locale::Ja => format!("マリガン完了 · P1 先攻 — {} で開始", g.confirm()),
                };
            } else {
                // P2 goes first and is already looking at the screen
                self.hotseat_last_revealed_player = Some(Player::P2);
                self.presenter
                    .start_opening_banner(Player::P2, self.controls.anim_speed);
                self.status_line = tr4(
                    self.locale,
                    "双人换牌完成 · P2 先手，请选择手牌",
                    "雙人換牌完成 · P2 先手，請選擇手牌",
                    "Both mulligans done · P2 first",
                    "マリガン完了 · P2 先攻",
                )
                .into();
                self.drain_instant_presentation();
            }
            return;
        }

        if let Err(err) = self.exec_mulligan_player(Player::P1, &chosen_indices) {
            self.status_line = format!("换牌失败：{err}");
            return;
        }

        // Fair AI mulligan using strictly public BotView (AI's own 5 opening cards only)
        let ai_swapped = if self.expedition_table() {
            0
        } else {
            let ai_view = observe_game(&self.game, Player::P2);
            let ai_indices = choose_ai_mulligan_from_view(&ai_view, self.catalog);
            let _ = self.exec_mulligan_player(Player::P2, &ai_indices);
            ai_indices.len()
        };

        self.mulligan_marks = [false; OPENING_HAND_SIZE];
        self.mulligan_focus_buttons = false;
        self.mulligan_btn_cursor = 1;
        self.hand_cursor = 0;
        self.selected_hand = None;
        self.play_state = PlayInputState::SelectCard;
        self.show_finished_overlay = false;
        self.board_row = 1;
        self.board_col = 0;

        let p1_swapped = chosen_indices.len();

        self.game.history.push(format!(
            "开局换牌完成（P1 换 {p1_swapped} 张，AI 换 {ai_swapped} 张）"
        ));

        self.presenter
            .start_opening_banner(self.game.turn, self.controls.anim_speed);
        if self.game.turn == Player::P2 && self.game.phase == Phase::Playing {
            self.status_line = match self.locale {
                Locale::ZhCn => {
                    format!("换牌完成（对手先手）：你换 {p1_swapped} 张，对手换 {ai_swapped} 张")
                }
                Locale::ZhTw => {
                    format!("換牌完成（對手先手）：你換 {p1_swapped} 張，對手換 {ai_swapped} 張")
                }
                Locale::En => format!(
                    "Mulligan done (Opponent first): P1 swapped {p1_swapped}, AI swapped {ai_swapped}"
                ),
                Locale::Ja => {
                    format!("マリガン完了（相手先攻）：P1 {p1_swapped}枚 / AI {ai_swapped}枚交換")
                }
            };
        } else {
            self.status_line = match self.locale {
                Locale::ZhCn => {
                    format!("换牌完成（P1 先手）：你换 {p1_swapped} 张，AI 换 {ai_swapped} 张")
                }
                Locale::ZhTw => {
                    format!("換牌完成（P1 先手）：你換 {p1_swapped} 張，AI 換 {ai_swapped} 張")
                }
                Locale::En => {
                    format!("Mulligan done (P1 first): swapped {p1_swapped}/{ai_swapped}")
                }
                Locale::Ja => format!("マリガン完了（P1先攻）：{p1_swapped}/{ai_swapped}枚交換"),
            };
        }
        self.drain_instant_presentation();
    }

    pub(super) fn exit_finished_to_parent(&mut self) {
        match self.match_kind {
            MatchKind::Tournament { .. } => self.open_tournament(),
            MatchKind::GoldSaucerChallenge { .. } | MatchKind::GoldSaucerSurvival { .. } => {
                self.open_gold_saucer()
            }
            MatchKind::DailyChallenge { .. } => self.open_daily(),
            MatchKind::MakoDraft { .. } => self.open_draft(),
            _ => self.open_menu(),
        }
    }

    /// Format a copy-ready 4-locale Unicode match summary share card and write via OSC 52.
    pub fn copy_match_share_card(&mut self) {
        let breakdown = score_breakdown_with_catalog(&self.game, self.catalog);
        let (title_zh, title_en) = self.current_match_titles();
        let mode_title = match self.locale {
            Locale::ZhCn | Locale::ZhTw => title_zh,
            Locale::En | Locale::Ja => title_en,
        };
        let p1_name = tr4(self.locale, "P1 你", "P1 你", "P1 YOU", "P1 あなた");
        let p2_name = if self.is_hotseat() {
            "P2".to_string()
        } else {
            self.active_opponent_display_name()
        };
        let input = MatchShareCardInput {
            game: &self.game,
            breakdown: &breakdown,
            mode_title: &mode_title,
            p1_name,
            p2_name: &p2_name,
            max_chain: self.match_max_chain,
            locale: self.locale,
        };
        let card_text = format_match_share_card(&input, self.catalog);
        #[cfg(not(test))]
        {
            let osc = format_osc52_clipboard(&card_text);
            let mut out = std::io::stdout();
            let _ = out.write_all(osc.as_bytes());
            let _ = out.flush();
        }
        #[cfg(test)]
        {
            let _ = format_osc52_clipboard(&card_text);
        }
        self.last_share_card = Some(card_text);
        self.share_card_copied_feedback = true;
        self.status_line = tr4(
            self.locale,
            "✓ 精美战报卡已复制至剪贴板（支持直接粘贴分享）",
            "✓ 精美戰報卡已複製至剪貼簿（支援直接貼上分享）",
            "✓ Match Share Card copied to clipboard (ready to paste!)",
            "✓ 戦績シェアカードをクリップボードにコピーしました！",
        )
        .into();
    }

    pub(super) fn execute_finished_button(&mut self, idx: usize) {
        let has_pack = self.has_unclaimed_pack();
        match idx.min(if has_pack { 4 } else { 3 }) {
            0 => self.rematch_current_kind(true),
            1 => self.open_replay(),
            2 => self.exit_finished_to_parent(),
            3 => self.copy_match_share_card(),
            _ => {
                self.open_pack_opening_from_rewards();
            }
        }
    }

    pub(super) fn on_finished_action(&mut self, action: InputAction) {
        let count = if self.has_unclaimed_pack() { 5 } else { 4 };
        match action {
            InputAction::MoveLeft | InputAction::MoveUp => {
                self.finished_cursor =
                    crate::widgets::button_bar::step_prev(self.finished_cursor, count);
            }
            InputAction::MoveRight | InputAction::MoveDown => {
                self.finished_cursor =
                    crate::widgets::button_bar::step_next(self.finished_cursor, count);
            }
            InputAction::Confirm => {
                self.execute_finished_button(self.finished_cursor);
            }
            InputAction::Cancel => {
                self.exit_finished_to_parent();
            }
            InputAction::Rematch => {
                self.finished_cursor = 0;
                self.execute_finished_button(0);
            }
            InputAction::InspectBoard => {
                self.finished_cursor = 1;
                self.execute_finished_button(1);
            }
            _ => {}
        }
    }

    pub(super) fn on_finished_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Left | KeyCode::Up => self.on_finished_action(InputAction::MoveLeft),
            KeyCode::Right | KeyCode::Down => self.on_finished_action(InputAction::MoveRight),
            KeyCode::Enter | KeyCode::Char(' ') => self.on_finished_action(InputAction::Confirm),
            KeyCode::Char('c') | KeyCode::Char('C') => {
                self.finished_cursor = 3;
                self.copy_match_share_card();
            }
            KeyCode::Char('o') | KeyCode::Char('O') if self.has_unclaimed_pack() => {
                self.finished_cursor = 4;
                self.open_pack_opening_from_rewards();
            }
            KeyCode::Char('r') | KeyCode::Char('R') | KeyCode::Char('n') | KeyCode::Char('N') => {
                self.finished_cursor = 0;
                self.execute_finished_button(0);
            }
            KeyCode::Char('v') | KeyCode::Char('V') => {
                self.finished_cursor = 1;
                self.execute_finished_button(1);
            }
            KeyCode::Char('h') | KeyCode::Char('H') | KeyCode::Esc | KeyCode::Backspace => {
                self.exit_finished_to_parent();
            }
            _ => {}
        }
    }

    pub fn select_hand_slot(&mut self, idx: usize) {
        let actor = self.active_human_player();
        if idx >= self.game.hands[actor.index()].len() {
            return;
        }
        self.hand_cursor = idx;
        self.selected_hand = Some(idx);
        self.play_state = PlayInputState::PlaceCard;
        let (sr, sc) = snap_board_cursor_to_legal(
            &self.game,
            self.catalog,
            actor,
            idx,
            self.board_row,
            self.board_col,
        );
        self.board_row = sr;
        self.board_col = sc;
        if let Some(def) = self.game.hands[actor.index()]
            .get(idx)
            .and_then(|&id| self.card_def(id))
        {
            let name = self.card_name(def.id);
            let cost = cost_label(def, self.locale);
            self.status_line = match self.locale {
                Locale::ZhCn => format!("已锁手牌 {}「{name}」({cost} PWR:{})", idx + 1, def.power),
                Locale::ZhTw => format!("已鎖手牌 {}「{name}」({cost} PWR:{})", idx + 1, def.power),
                Locale::En => format!(
                    "Locked card {} \"{name}\" ({cost} PWR:{})",
                    idx + 1,
                    def.power
                ),
                Locale::Ja => format!(
                    "手札 {}「{name}」選択中 ({cost} PWR:{})",
                    idx + 1,
                    def.power
                ),
            };
        }
    }

    fn is_clutch_turn_after_play(&self, before: &qbt_core::ScoreBreakdown) -> bool {
        if self.game.phase != Phase::Playing {
            return false;
        }
        let empty_cells = self
            .game
            .board
            .iter()
            .flatten()
            .filter(|t| t.card.is_none())
            .count();
        let total_hand = self.game.hands[0].len() + self.game.hands[1].len();
        let near_end = empty_cells <= 2 || total_hand <= 4;
        if !near_end {
            return false;
        }
        let after = score_breakdown_with_catalog(&self.game, self.catalog);
        let close_score = (after.scores[0] - after.scores[1]).abs() <= 4;
        let lead_flipped = before.winner != after.winner && after.winner.is_some();
        close_score || lead_flipped
    }

    pub(super) fn try_play_selected(&mut self, row: usize, col: usize) {
        let actor = self.active_human_player();
        if self.game.phase != Phase::Playing
            || self.game.turn != actor
            || self.hotseat_curtain.is_some()
        {
            return;
        }
        let Some(hand_idx) = self.selected_hand else {
            self.status_line = tr4(
                self.locale,
                "请先在手牌栏锁定一张卡牌",
                "請先在手牌欄鎖定一張卡牌",
                "Lock a card from your hand first",
                "先に手札からカードを選択してください",
            )
            .into();
            return;
        };
        let played_card_id = self.game.hands[actor.index()].get(hand_idx).copied();
        let score_before = score_breakdown_with_catalog(&self.game, self.catalog);
        let mut p2_aces_before: Vec<(usize, usize)> = Vec::new();
        if actor == Player::P1 && !self.is_hotseat() {
            for r in 0..ROWS {
                for c in 0..COLS {
                    if let Some(ref card) = self.game.board[r][c].card
                        && card.owner == Player::P2
                    {
                        let is_legendary = self
                            .catalog
                            .get(card.id)
                            .is_some_and(|d| d.rarity == Rarity::Legendary);
                        if is_legendary || card.power >= 4 {
                            p2_aces_before.push((r, c));
                        }
                    }
                }
            }
        }
        let ev_start = self.game.events.len();
        match self.exec_play_move(actor, hand_idx, row, col) {
            Ok(()) => {
                self.selected_hand = None;
                self.play_state = PlayInputState::SelectCard;
                let hand_len = self.game.hands[actor.index()].len();
                if self.hand_cursor >= hand_len {
                    self.hand_cursor = hand_len.saturating_sub(1);
                }
                let played_def = played_card_id.and_then(|id| self.catalog.get(id));
                let chain_n = self.battle_fx.on_play_events(
                    &self.game.events[ev_start..],
                    played_def,
                    self.controls.anim_speed,
                );
                self.match_max_chain = self.match_max_chain.max(chain_n);
                if actor == Player::P1 && !self.is_hotseat() {
                    let ace_destroyed = self.game.events[ev_start..].iter().any(|ev| {
                        ev.kind == qbt_core::EventType::CardDestroyed
                            && ev
                                .row
                                .zip(ev.col)
                                .is_some_and(|pos| p2_aces_before.contains(&pos))
                    });
                    if ace_destroyed {
                        self.trigger_reactive_banter(BanterTrigger::OpponentAceDestroyed);
                    } else if chain_n >= crate::widgets::fx::CHAIN_MIN_EVENTS {
                        self.trigger_reactive_banter(BanterTrigger::PlayerBigChain(chain_n));
                    } else if self.is_clutch_turn_after_play(&score_before) {
                        self.trigger_reactive_banter(BanterTrigger::ClutchFinalTurns);
                    }
                }
                let groups = extract_event_groups(&self.game.events[ev_start..]);
                if actor == Player::P1 {
                    self.presenter
                        .start_p1_commit(row, col, groups, self.controls.anim_speed);
                } else {
                    self.presenter.start_opponent_commit(
                        row,
                        col,
                        groups,
                        self.controls.anim_speed,
                    );
                }
                self.drain_instant_presentation();
            }
            Err(_) => {
                // Flash red error on cell while strictly staying in PlaceCard!
                self.presenter
                    .flash_error(row, col, self.controls.anim_speed);
                let tile = &self.game.board[row][col];
                let card = self.game.hands[actor.index()]
                    .get(hand_idx)
                    .and_then(|&id| self.card_def(id));
                let cancel_key = self.glyphs().cancel().to_string();
                self.status_line = if let Some(def) = card {
                    if def.placement == Placement::Replace {
                        match self.locale {
                            Locale::ZhCn => {
                                format!("替换卡仅可覆盖己方已场上的卡牌（{cancel_key} 退回选牌）")
                            }
                            Locale::ZhTw => {
                                format!("替換卡僅可覆蓋己方已場上的卡牌（{cancel_key} 退回選牌）")
                            }
                            Locale::En => format!(
                                "Replacement cards must replace an allied card ({cancel_key} back)"
                            ),
                            Locale::Ja => format!(
                                "上書きカードは味方カード上のみ配置可（{cancel_key} で戻る）"
                            ),
                        }
                    } else if tile.card.is_some() {
                        match self.locale {
                            Locale::ZhCn => {
                                format!("该格已有卡牌（仅替换卡可覆盖友方卡；{cancel_key} 退回）")
                            }
                            Locale::ZhTw => {
                                format!("該格已有卡牌（僅替換卡可覆蓋友方卡；{cancel_key} 退回）")
                            }
                            Locale::En => format!("Tile occupied ({cancel_key} to unlock)"),
                            Locale::Ja => format!("配置済みマスです（{cancel_key} で手札へ戻る）"),
                        }
                    } else if tile.owner != Some(actor) {
                        match self.locale {
                            Locale::ZhCn => {
                                format!("非法位置：仅可落在己方棋子格（{cancel_key} 退回选牌）")
                            }
                            Locale::ZhTw => {
                                format!("非法位置：僅可落在己方棋子格（{cancel_key} 退回選牌）")
                            }
                            Locale::En => format!(
                                "Illegal tile: must place on allied pawn tile ({cancel_key} back)"
                            ),
                            Locale::Ja => {
                                format!("配置不可：自陣マスのみ配置可（{cancel_key} で戻る）")
                            }
                        }
                    } else {
                        match self.locale {
                            Locale::ZhCn => {
                                format!("棋子等级不足：需要 R{}，当前仅 R{}", def.cost, tile.pawns)
                            }
                            Locale::ZhTw => {
                                format!("棋子等級不足：需要 R{}，目前僅 R{}", def.cost, tile.pawns)
                            }
                            Locale::En => format!(
                                "Insufficient rank: needs R{}, tile is R{}",
                                def.cost, tile.pawns
                            ),
                            Locale::Ja => {
                                format!("陣地ランク不足：必要 R{}、現在 R{}", def.cost, tile.pawns)
                            }
                        }
                    }
                } else {
                    tr4(
                        self.locale,
                        "非法落牌位置",
                        "非法落牌位置",
                        "Illegal move",
                        "配置できないマスです",
                    )
                    .into()
                };
            }
        }
    }
}
