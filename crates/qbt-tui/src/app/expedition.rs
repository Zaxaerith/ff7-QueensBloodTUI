// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::storage::CollectedRelic;
use crate::widgets::button_bar::{step_next, step_prev};
use qbt_core::expedition::{ExpeditionPhase::*, *};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Item(usize),
    Bar(usize),
    Node(usize),
    Relic(usize),
    Slot(usize),
    Hud,
}

#[derive(Default, Debug)]
pub struct ExpeditionUi {
    pub seed: u32,
    pub seed_input: Option<String>,
    pub choice: usize,
    pub bar: Option<usize>,
    pub slot: Option<usize>,
    pub inspect: bool,
    pub relic: usize,
    pub abandon: bool,
    pub preview: Option<usize>,
    pub hits: Vec<(Target, Rect)>,
    pub notice: String,
    pub flash_ms: u64,
    pub flash: String,
    pub hover: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Start,
    Map,
    Score,
    Cards,
    Relics,
    Advance,
    Campfire,
    Market,
    Story,
    End,
    Input,
    Abandon,
    Inspect,
    Replace,
}
impl Page {
    pub fn buttons(self) -> usize {
        use Page::*;
        match self {
            Start | Map | Cards => 4,
            End | Market | Advance | Score | Relics | Campfire | Story => 3,
            Input | Abandon | Replace => 2,
            Inspect => 1,
        }
    }
}
pub fn wins(s: &ExpeditionSession) -> usize {
    s.history
        .iter()
        .filter(|m| m.result.winner == Some(Player::P1))
        .count()
}
pub fn best(s: &ExpeditionSession) -> i64 {
    s.history
        .iter()
        .map(|m| m.result.scores[0])
        .max()
        .unwrap_or_default()
}
fn random_seed() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u32
}

impl App {
    pub fn run(&self) -> &ExpeditionSession {
        self.storage.data.active_expedition.as_ref().unwrap()
    }
    pub fn expedition_table(&self) -> bool {
        self.screen == ScreenMode::Tabletop && self.match_kind == MatchKind::Expedition
    }
    pub fn expedition_overlay(&self) -> bool {
        self.expedition_table() && (self.expedition.inspect || self.show_finished_overlay)
    }
    pub fn expedition_page(&self) -> Page {
        let u = &self.expedition;
        if u.inspect {
            return Page::Inspect;
        }
        if u.abandon {
            return Page::Abandon;
        }
        if u.seed_input.is_some() {
            return Page::Input;
        }
        if u.slot.is_some() {
            return Page::Replace;
        }
        let Some(s) = &self.storage.data.active_expedition else {
            return Page::Start;
        };
        match s.phase {
            ChooseNode => Page::Map,
            InBattle => Page::Score,
            BattleReward => {
                let r = s.pending_reward.as_ref().unwrap();
                if !r.cards.is_empty() {
                    Page::Cards
                } else if !r.relics.is_empty() {
                    Page::Relics
                } else {
                    Page::Advance
                }
            }
            Camp => Page::Campfire,
            Shop => Page::Market,
            Event => Page::Story,
            Victory | Defeated => Page::End,
        }
    }
    fn expedition_count(&self) -> usize {
        use Page::*;
        match self.expedition_page() {
            Start | Campfire => 3,
            Map => self.run().available_nodes().len(),
            Cards => self.run().pending_reward.as_ref().unwrap().cards.len(),
            Relics => self.run().pending_reward.as_ref().unwrap().relics.len(),
            Market => {
                let m = self.run().pending_shop.as_ref().unwrap();
                m.cards.len() + m.relics.len() + 1
            }
            Story => 2,
            Replace => 15,
            Inspect => self.run().relics.len(),
            _ => 0,
        }
    }
    pub fn open_expedition(&mut self) {
        self.expedition = ExpeditionUi {
            seed: random_seed(),
            ..Default::default()
        };
        self.expedition_resume()
    }
    fn expedition_resume(&mut self) {
        self.screen = ScreenMode::Expedition;
        if self
            .storage
            .data
            .active_expedition
            .as_ref()
            .is_some_and(|s| s.phase == InBattle)
        {
            let s = self.run();
            let node = s.acts[s.act_index]
                .nodes
                .iter()
                .find(|n| Some(n.id) == s.current_node_id)
                .unwrap();
            let id = node.npc_id.clone();
            let diff = node.difficulty;
            self.game = s.game().unwrap().clone();
            self.active_opponent_npc_id = id;
            self.ai_difficulty = from_challenger_difficulty(diff);
            self.active_bot_strategy = BotStrategy::Neutral;
            self.match_kind = MatchKind::Expedition;
            self.match_seed = self.game.seed;
            self.screen = ScreenMode::Tabletop;
            self.play_state = PlayInputState::SelectCard;
            self.active_replay = None;
            self.last_match_rewards = None;
            self.match_archived = false;
            self.tabletop_multipv_cache = None;
            self.tabletop_multipv_open = false;
            self.hotseat_curtain = None;
            self.pause_menu_open = false;
            self.deck_tracker_open = false;
            self.presenter.reset();
            self.battle_fx = Default::default();
            self.match_max_chain = 0;
            self.hand_cursor = 0;
            self.selected_hand = None;
            self.board_row = 1;
            self.board_col = 0;
            self.mulligan_marks = [false; OPENING_HAND_SIZE];
            self.mulligan_focus_buttons = false;
            self.mulligan_cursor = 0;
            self.mulligan_btn_cursor = 1;
            self.show_finished_overlay = false;
            self.status_line = self.active_opponent_display_name();
            self.expedition_flash();
            match self.game.phase {
                Phase::Playing => {
                    self.presenter
                        .start_opening_banner(self.game.turn, self.controls.anim_speed);
                    self.drain_instant_presentation();
                }
                Phase::Finished => self.on_match_finished(),
                Phase::Mulligan => {}
            }
        } else if self.expedition_count() == 0 {
            self.expedition.bar = Some(0);
        }
    }
    fn expedition_flash(&mut self) {
        let logs = &self.run().last_hook_logs;
        if !logs.is_empty() {
            self.expedition.flash = logs
                .iter()
                .map(|t| t.message(self.locale))
                .collect::<Vec<_>>()
                .join(" · ");
            self.expedition.flash_ms = 3600;
        }
    }
    fn expedition_sync(&mut self) -> Result<(), String> {
        self.game = self.run().game().unwrap().clone();
        self.expedition_flash();
        if let Err(err) = self.storage.save() {
            self.expedition.flash = err;
            self.expedition.flash_ms = 8000;
        }
        Ok(())
    }
    pub(super) fn expedition_mulligan(&mut self, indices: &[usize]) -> Result<(), String> {
        self.storage
            .data
            .active_expedition
            .as_mut()
            .unwrap()
            .complete_mulligan(indices, self.catalog)
            .map_err(|e| e.to_string())?;
        self.expedition_sync()
    }
    pub(super) fn expedition_move(
        &mut self,
        p: Player,
        m: Option<qbt_core::Move>,
    ) -> Result<(), String> {
        let s = self.storage.data.active_expedition.as_mut().unwrap();
        let report = if p == Player::P1 {
            s.apply_player_move(m, self.catalog)
        } else {
            s.apply_opponent_move(m, self.catalog)
        }
        .map_err(|e| e.to_string())?;
        debug_assert_eq!(report.triggered_relics, s.last_hook_logs);
        self.expedition_sync()
    }
    pub(super) fn expedition_key(&mut self, k: KeyEvent) -> bool {
        if self.screen != ScreenMode::Expedition && !self.expedition_table() {
            return false;
        }
        if let Some(a) = self.controls.resolve_custom_rebound_key(k) {
            self.on_action(a);
            return true;
        }
        let page = self.expedition_page();
        match k.code {
            KeyCode::Char('s' | 'S') if page == Page::Start => self.expedition.seed = random_seed(),
            KeyCode::Char('i' | 'I') if page == Page::Start => self.seed_dialog(),
            KeyCode::Char('r' | 'R')
                if !matches!(page, Page::Start | Page::Abandon | Page::Input) =>
            {
                if page == Page::Inspect {
                    self.expedition_back()
                } else {
                    self.expedition.inspect = true;
                    self.expedition.bar = None
                }
            }
            _ if self.expedition_overlay() => {
                if let Some(a) = self.controls.resolve_overlay_key(k) {
                    self.expedition_action(a)
                }
            }
            _ => return false,
        }
        true
    }
    fn seed_dialog(&mut self) {
        self.expedition.seed_input = Some(String::new());
        self.expedition.bar = Some(0);
    }
    pub(super) fn expedition_text(&mut self, k: KeyEvent) {
        let input = self.expedition.seed_input.as_mut().unwrap();
        match k.code {
            KeyCode::Backspace => {
                input.pop();
            }
            KeyCode::Char(c) if c.is_ascii_alphanumeric() || c == '-' => {
                input.push(c.to_ascii_uppercase())
            }
            _ => {
                if let Some(a) = self.controls.resolve_screen_nav_key(k) {
                    self.expedition_action(a)
                }
            }
        }
    }
    pub(super) fn expedition_mouse(&mut self, m: MouseEvent, pos: Position) -> bool {
        let modal = self.screen == ScreenMode::Expedition || self.expedition_overlay();
        if !modal && !self.expedition_table() {
            return false;
        }
        if modal && m.kind == MouseEventKind::Down(MouseButton::Right) {
            self.expedition_action(InputAction::Cancel);
            return true;
        }
        if !matches!(
            m.kind,
            MouseEventKind::Moved | MouseEventKind::Down(MouseButton::Left)
        ) {
            return modal;
        }
        let click = m.kind == MouseEventKind::Down(MouseButton::Left);
        let u = &mut self.expedition;
        u.hover = false;
        let Some(&(target, _)) = u.hits.iter().rev().find(|(_, r)| r.contains(pos)) else {
            return modal;
        };
        match target {
            Target::Hud => {
                u.hover = true;
                if click {
                    u.inspect = true;
                    u.bar = None;
                }
                return true;
            }
            Target::Bar(i) => u.bar = Some(i),
            Target::Item(i) => {
                u.choice = i;
                u.bar = None;
            }
            Target::Slot(i) => {
                u.slot = Some(i);
                u.bar = None;
            }
            Target::Relic(i) => {
                u.relic = i;
                u.bar = None;
            }
            Target::Node(id) => {
                let available = self.run().available_nodes().iter().position(|n| n.id == id);
                self.expedition.bar = None;
                self.expedition.preview = available.is_none().then_some(id);
                if let Some(i) = available {
                    self.expedition.choice = i
                } else {
                    return true;
                }
            }
        }
        if click {
            self.expedition_action(InputAction::Confirm)
        }
        true
    }
    fn expedition_back(&mut self) {
        use Page::*;
        let page = self.expedition_page();
        let u = &mut self.expedition;
        u.notice.clear();
        match page {
            Inspect => {
                u.inspect = false;
                if self.expedition_count() == 0 {
                    self.expedition.bar = Some(0)
                } else {
                    self.expedition.bar = None
                }
            }
            Replace => {
                u.slot = None;
                u.bar = None;
            }
            Abandon => {
                u.abandon = false;
                u.bar = None;
            }
            Input => {
                u.seed_input = None;
                u.bar = None;
            }
            End => {
                self.storage.data.active_expedition = None;
                self.save_run();
                self.open_menu()
            }
            _ => {
                self.save_run();
                self.open_menu()
            }
        }
    }
    fn save_run(&mut self) {
        if let Err(e) = self.storage.save() {
            self.expedition.notice = e;
        }
    }
    pub(super) fn expedition_action(&mut self, a: InputAction) {
        use InputAction::*;
        use Page::*;
        let page = self.expedition_page();
        let count = self.expedition_count();
        let u = &mut self.expedition;
        u.notice.clear();
        match a {
            Cancel => self.expedition_back(),
            InspectBoard | NextTab | PrevTab if count > 0 => {
                u.bar = if u.bar.is_none() { Some(0) } else { None };
            }
            MoveUp | MoveDown | MoveLeft | MoveRight => {
                let prev = matches!(a, MoveLeft | MoveUp);
                let step = if prev { step_prev } else { step_next };
                if let Some(i) = u.bar {
                    u.bar = if count > 0 && a == MoveUp {
                        None
                    } else {
                        Some(step(i, page.buttons()))
                    };
                } else if page == Map && matches!(a, MoveUp | MoveDown) {
                    let s = self.storage.data.active_expedition.as_ref().unwrap();
                    let nodes = &s.acts[s.act_index].nodes;
                    let id = u.preview.unwrap_or(s.available_nodes()[u.choice].id);
                    let node = nodes.iter().find(|n| n.id == id).unwrap();
                    let floor = (node.floor + if prev { 1 } else { 4 }) % 5;
                    let n = nodes.iter().find(|n| n.floor == floor).unwrap();
                    u.preview = Some(n.id);
                    if let Some(i) = s.available_nodes().iter().position(|a| a.id == n.id) {
                        u.choice = i;
                        u.preview = None;
                    }
                } else if page == Map && u.preview.is_some() {
                    let s = self.storage.data.active_expedition.as_ref().unwrap();
                    let nodes = &s.acts[s.act_index].nodes;
                    let floor = nodes
                        .iter()
                        .find(|n| Some(n.id) == u.preview)
                        .unwrap()
                        .floor;
                    let row: Vec<_> = nodes.iter().filter(|n| n.floor == floor).collect();
                    let i = row.iter().position(|n| Some(n.id) == u.preview).unwrap();
                    let id = row[step(i, row.len())].id;
                    u.preview = Some(id);
                    if let Some(i) = s.available_nodes().iter().position(|a| a.id == id) {
                        u.choice = i;
                        u.preview = None;
                    }
                } else if page == Inspect {
                    u.relic = step(u.relic, count)
                } else if let Some(i) = u.slot {
                    u.slot = Some(step(i, count))
                } else if a == MoveDown && u.choice + 1 == count {
                    u.bar = Some(0)
                } else {
                    u.choice = step(u.choice, count);
                }
            }
            Confirm => {
                if let Err(e) = self.expedition_confirm() {
                    self.expedition.notice = e;
                }
            }
            _ => {}
        }
    }
    pub fn market_enabled(&self, i: usize) -> bool {
        let s = self.run();
        let m = s.pending_shop.as_ref().unwrap();
        if let Some(c) = m.cards.get(i) {
            !c.sold && s.gil >= c.price_gil
        } else if let Some(r) = m.relics.get(i - m.cards.len()) {
            !r.sold && s.gil >= r.price_gil
        } else {
            s.gil >= m.heal_price && s.hearts < s.max_hearts
        }
    }
    fn expedition_confirm(&mut self) -> Result<(), String> {
        use Page::*;
        let page = self.expedition_page();
        let i = self.expedition.choice;
        let button = self.expedition.bar.unwrap_or(0);
        let l = self.locale;
        if page == Inspect || button + 1 == page.buttons() {
            self.expedition_back();
            return Ok(());
        }
        if button == 1 && !matches!(page, Start | End | Abandon | Cards) {
            self.expedition.inspect = true;
            self.expedition.bar = None;
            return Ok(());
        }
        if page == Cards && button == 2 {
            self.expedition.inspect = true;
            self.expedition.bar = None;
            return Ok(());
        }
        match page {
            Input => {
                self.expedition.seed = parse_expedition_seed(
                    self.expedition.seed_input.as_ref().unwrap(),
                )
                .map_err(|_| {
                    tr4(
                        l,
                        "请输入八位十六进制种子",
                        "請輸入八位十六進位種子",
                        "Enter eight hexadecimal digits",
                        "16進数8桁を入力",
                    )
                })?;
                self.expedition_back();
                return Ok(());
            }
            Start if button == 1 => {
                self.expedition.seed = random_seed();
                return Ok(());
            }
            Start if button == 2 => {
                self.seed_dialog();
                return Ok(());
            }
            End if button == 1 => {
                let code = format_expedition_seed(self.run().seed);
                #[cfg(not(test))]
                {
                    let mut out = std::io::stdout();
                    out.write_all(format_osc52_clipboard(&code).as_bytes())
                        .and_then(|_| out.flush())
                        .map_err(|e| e.to_string())?;
                }
                self.expedition.notice = format!("✓ {code}");
                return Ok(());
            }
            End | Abandon => {
                self.storage.data.active_expedition = None;
                self.storage.save()?;
                self.open_expedition();
                return Ok(());
            }
            Map if button == 2 => {
                self.expedition.abandon = true;
                self.expedition.bar = Some(1);
                return Ok(());
            }
            Map if self.expedition.preview.is_some() => {
                self.expedition.preview = None;
                return Ok(());
            }
            _ => {}
        }
        let market_leave = page == Market && self.expedition.bar.is_some();
        if page == Market && !market_leave && !self.market_enabled(i) {
            return Ok(());
        }
        let data = &mut self.storage.data;
        let stats = &mut data.expedition_stats;
        let before = stats.medals();
        if page == Start {
            data.active_expedition = Some(
                ExpeditionSession::start(self.expedition.seed, ExpeditionStarterId::ALL[i])
                    .map_err(|e| e.to_string())?,
            );
            stats.runs_started += 1;
            stats.lost_hp = false;
            stats.new_medals = [false; 3];
        }
        let s = data.active_expedition.as_mut().unwrap();
        let hp = s.hearts;
        let slot = self.expedition.slot;
        let needs_slot = match s.phase {
            BattleReward => page == Cards && button == 0,
            Camp => i == 1,
            Shop => !market_leave && i < s.pending_shop.as_ref().unwrap().cards.len(),
            Event => matches!(
                s.pending_event.unwrap().options()[i],
                ExpeditionEventAction::Upgrade | ExpeditionEventAction::Salvage
            ),
            _ => false,
        };
        if needs_slot && slot.is_none() {
            self.expedition.slot = Some(0);
            self.expedition.bar = None;
            return Ok(());
        }
        let result = match s.phase {
            ChooseNode if page == Start => Ok(()),
            ChooseNode => s.enter_node(s.available_nodes()[i].id, self.catalog),
            InBattle => s.settle_battle(self.catalog).map(|_| ()),
            BattleReward => match page {
                Replace => s.claim_reward_card(i, slot.unwrap()),
                Cards => s.skip_reward_card(),
                Relics => s.claim_reward_relic(i),
                _ => s.finish_reward(),
            },
            Camp => s.choose_camp_option(match i {
                0 => ExpeditionCampAction::Heal,
                1 => ExpeditionCampAction::Upgrade(slot.unwrap()),
                _ => ExpeditionCampAction::Scavenge,
            }),
            Shop if market_leave => s.leave_shop(),
            Shop => {
                let m = s.pending_shop.as_ref().unwrap();
                let c = m.cards.len();
                if i < c {
                    s.shop_buy_card(i, slot.unwrap())
                } else if i < c + m.relics.len() {
                    s.shop_buy_relic(i - c)
                } else {
                    s.shop_buy_heal()
                }
            }
            Event => s.choose_event_option(i, slot),
            _ => unreachable!(),
        };
        result.map_err(|e| match e {
            ExpeditionError::FullHealth => {
                tr4(l, "生命已满", "生命已滿", "HP full", "HP満タン").to_owned()
            }
            _ => tr4(
                l,
                "无法选择，请检查费用、稀有度与同名上限",
                "無法選擇，請檢查費用、稀有度與同名上限",
                "Check cost, rarity and deck copy limits",
                "コスト・レア度・枚数制限を確認",
            )
            .to_owned(),
        })?;
        stats.lost_hp |= s.hearts < hp;
        stats.best_act = stats.best_act.max(s.act_index + 1);
        stats.best_wins = stats.best_wins.max(wins(s));
        stats.best_score = stats.best_score.max(best(s));
        stats
            .discovered_relics
            .extend(s.relics.iter().copied().map(CollectedRelic));
        if s.phase == Victory {
            stats.runs_cleared += 1;
            if !stats.lost_hp || s.phoenix_used {
                stats.flawless_clears += 1
            }
        }
        for (j, earned) in stats.medals().into_iter().enumerate() {
            stats.new_medals[j] |= earned && !before[j];
        }
        self.expedition = Default::default();
        self.expedition_resume();
        self.storage.save()
    }
}
