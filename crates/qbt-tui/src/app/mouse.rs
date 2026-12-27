// SPDX-License-Identifier: GPL-3.0-only
//! Unified mouse hit-testing, click dispatch, and hover focus synchronization across all screens & modals.

use super::*;

impl App {
    pub fn on_mouse(&mut self, mouse: MouseEvent) {
        let pos = Position::new(mouse.column, mouse.row);
        if self.controls_open {
            match mouse.kind {
                MouseEventKind::Moved => {
                    for (idx, rect) in self.hit_map.controls_footer_btns.iter().enumerate() {
                        if rect.contains(pos) {
                            self.controls_focus_bar = true;
                            self.controls_btn_cursor = idx;
                            return;
                        }
                    }
                    for &(row_idx, rect) in &self.hit_map.controls_modal_rows {
                        if rect.contains(pos) {
                            self.controls_focus_bar = false;
                            self.controls_cursor = row_idx;
                            return;
                        }
                    }
                }
                MouseEventKind::Down(MouseButton::Left) => {
                    for (idx, rect) in self.hit_map.controls_footer_btns.iter().enumerate() {
                        if rect.contains(pos) {
                            self.controls_focus_bar = true;
                            self.controls_btn_cursor = idx;
                            self.execute_controls_footer_button(idx);
                            return;
                        }
                    }
                    for &(row_idx, rect) in &self.hit_map.controls_modal_rows {
                        if rect.contains(pos) {
                            self.controls_focus_bar = false;
                            self.controls_cursor = row_idx;
                            self.on_controls_modal_action(InputAction::Confirm);
                            return;
                        }
                    }
                }
                MouseEventKind::Down(MouseButton::Right) => {
                    self.on_controls_modal_action(InputAction::Cancel);
                }
                _ => {}
            }
            return;
        }
        if !self.pause_menu_open
            && !self.pass_confirm_open
            && !self.deck_tracker_open
            && self.expedition_mouse(mouse, pos)
        {
            return;
        }
        if self.pause_menu_open {
            match mouse.kind {
                MouseEventKind::Moved => {
                    for &(idx, rect) in &self.hit_map.pause_menu_rows {
                        if rect.contains(pos) {
                            self.pause_menu_cursor = idx;
                            return;
                        }
                    }
                }
                MouseEventKind::Down(MouseButton::Left) => {
                    for &(idx, rect) in &self.hit_map.pause_menu_rows {
                        if rect.contains(pos) {
                            self.pause_menu_cursor = idx;
                            self.on_pause_menu_action(InputAction::Confirm);
                            return;
                        }
                    }
                }
                MouseEventKind::Down(MouseButton::Right) => {
                    self.on_pause_menu_action(InputAction::Cancel);
                }
                _ => {}
            }
            return;
        }
        if self.pass_confirm_open {
            match mouse.kind {
                MouseEventKind::Moved => {
                    if self
                        .hit_map
                        .pass_confirm_btn_ok
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.pass_confirm_cursor = 0;
                    } else if self
                        .hit_map
                        .pass_confirm_btn_cancel
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.pass_confirm_cursor = 1;
                    }
                }
                MouseEventKind::Down(MouseButton::Left) => {
                    if self
                        .hit_map
                        .pass_confirm_btn_ok
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.pass_confirm_cursor = 0;
                        self.on_pass_confirm_action(InputAction::Confirm);
                        return;
                    }
                    if self
                        .hit_map
                        .pass_confirm_btn_cancel
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.pass_confirm_cursor = 1;
                        self.on_pass_confirm_action(InputAction::Cancel);
                        return;
                    }
                }
                MouseEventKind::Down(MouseButton::Right) => {
                    self.on_pass_confirm_action(InputAction::Cancel);
                }
                _ => {}
            }
            return;
        }
        if self.pack_opening.is_some() {
            match mouse.kind {
                MouseEventKind::Moved => {
                    for (idx, rect) in self.hit_map.pack_btns.iter().enumerate() {
                        if rect.contains(pos) {
                            if let Some(ref mut pack) = self.pack_opening {
                                pack.focus_bar = true;
                                pack.btn_cursor = idx.min(2);
                            }
                            return;
                        }
                    }
                    for (local_i, &(_, rect)) in self.hit_map.pack_cards.iter().enumerate() {
                        if rect.contains(pos) {
                            if let Some(ref mut pack) = self.pack_opening {
                                pack.focus_bar = false;
                                pack.card_cursor = local_i;
                            }
                            return;
                        }
                    }
                }
                MouseEventKind::Down(MouseButton::Left) => {
                    if self.pack_opening.as_ref().is_some_and(|p| p.is_tearing()) {
                        if let Some(ref mut pack) = self.pack_opening {
                            pack.skip_tear();
                        }
                        return;
                    }
                    for (idx, rect) in self.hit_map.pack_btns.iter().enumerate() {
                        if rect.contains(pos) {
                            if let Some(ref mut pack) = self.pack_opening {
                                pack.focus_bar = true;
                                pack.btn_cursor = idx.min(2);
                            }
                            self.execute_pack_bar_button(idx);
                            return;
                        }
                    }
                    let speed = self.controls.anim_speed;
                    for (local_i, &(global_i, rect)) in self.hit_map.pack_cards.iter().enumerate() {
                        if rect.contains(pos) {
                            if let Some(ref mut pack) = self.pack_opening {
                                pack.focus_bar = false;
                                pack.card_cursor = local_i;
                                pack.flip_card(global_i, speed);
                            }
                            return;
                        }
                    }
                }
                MouseEventKind::Down(MouseButton::Right) => {
                    self.on_pack_opening_action(InputAction::Cancel);
                }
                _ => {}
            }
            return;
        }
        if self.screen == ScreenMode::Tabletop && self.deck_tracker_open {
            match mouse.kind {
                MouseEventKind::ScrollUp => self.on_deck_tracker_action(InputAction::MoveUp),
                MouseEventKind::ScrollDown => self.on_deck_tracker_action(InputAction::MoveDown),
                MouseEventKind::Down(MouseButton::Right) => {
                    self.toggle_deck_tracker();
                }
                MouseEventKind::Down(MouseButton::Left)
                    if !self
                        .hit_map
                        .deck_tracker_rect
                        .is_some_and(|r| r.contains(pos)) =>
                {
                    self.toggle_deck_tracker();
                }
                _ => {}
            }
            return;
        }
        if self.honor_reset_confirm_open {
            match mouse.kind {
                MouseEventKind::Moved => {
                    if self
                        .hit_map
                        .honor_reset_btn_cancel
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.honor_reset_confirm_cursor = 0;
                    } else if self
                        .hit_map
                        .honor_reset_btn_confirm
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.honor_reset_confirm_cursor = 1;
                    }
                }
                MouseEventKind::Down(MouseButton::Left) => {
                    if self
                        .hit_map
                        .honor_reset_btn_cancel
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.honor_reset_confirm_cursor = 0;
                        self.on_honor_reset_confirm_action(InputAction::Cancel);
                        return;
                    }
                    if self
                        .hit_map
                        .honor_reset_btn_confirm
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.honor_reset_confirm_cursor = 1;
                        self.confirm_reset_career_progress();
                        return;
                    }
                }
                MouseEventKind::Down(MouseButton::Right) => {
                    self.on_honor_reset_confirm_action(InputAction::Cancel);
                }
                _ => {}
            }
            return;
        }
        if self.draft_abandon_confirm_open {
            match mouse.kind {
                MouseEventKind::Moved => {
                    if self
                        .hit_map
                        .draft_confirm_cancel
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.draft_abandon_confirm_cursor = 0;
                    } else if self
                        .hit_map
                        .draft_confirm_ok
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.draft_abandon_confirm_cursor = 1;
                    }
                }
                MouseEventKind::Down(MouseButton::Left) => {
                    if self
                        .hit_map
                        .draft_confirm_cancel
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.draft_abandon_confirm_cursor = 0;
                        self.on_draft_abandon_confirm_action(InputAction::Cancel);
                        return;
                    }
                    if self
                        .hit_map
                        .draft_confirm_ok
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.draft_abandon_confirm_cursor = 1;
                        self.confirm_abandon_draft();
                        return;
                    }
                }
                MouseEventKind::Down(MouseButton::Right) => {
                    self.on_draft_abandon_confirm_action(InputAction::Cancel);
                }
                _ => {}
            }
            return;
        }
        if self.deck_picker_open {
            match mouse.kind {
                MouseEventKind::Moved => {
                    let entries = self.deck_picker_entries();
                    for &(deck_ref, rect) in &self.hit_map.deck_picker_rows {
                        if rect.contains(pos)
                            && let Some(idx) = entries.iter().position(|&e| e == deck_ref)
                        {
                            self.deck_picker_cursor = idx;
                            return;
                        }
                    }
                }
                MouseEventKind::Down(MouseButton::Left) => {
                    for &(deck_ref, rect) in &self.hit_map.deck_picker_rows {
                        if rect.contains(pos) {
                            if self.deck_picker_for_p2 {
                                self.set_p2_deck(deck_ref);
                            } else {
                                self.set_active_deck(deck_ref);
                            }
                            self.deck_picker_open = false;
                            self.deck_picker_for_p2 = false;
                            return;
                        }
                    }
                }
                MouseEventKind::Down(MouseButton::Right) => {
                    self.deck_picker_open = false;
                    self.deck_picker_for_p2 = false;
                }
                _ => {}
            }
            return;
        }
        match self.screen {
            ScreenMode::Title => match mouse.kind {
                MouseEventKind::Moved => {
                    self.hovered_title_locale = self
                        .hit_map
                        .title_btn_locale
                        .is_some_and(|r| r.contains(pos));
                    for (idx, &(_, rect)) in self.hit_map.title_items.iter().enumerate() {
                        if rect.contains(pos) {
                            self.title_cursor = idx;
                            return;
                        }
                    }
                }
                MouseEventKind::Down(MouseButton::Left) => {
                    if self
                        .hit_map
                        .title_btn_locale
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.toggle_locale();
                        return;
                    }
                    for (idx, &(item, rect)) in self.hit_map.title_items.iter().enumerate() {
                        if rect.contains(pos) {
                            self.title_cursor = idx;
                            self.activate_title_item(item);
                            return;
                        }
                    }
                }
                _ => {}
            },
            ScreenMode::Menu => {
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    if self.menu_history_open {
                        for &(idx, rect) in &self.hit_map.menu_history_rows {
                            if rect.contains(pos) {
                                self.menu_history_cursor = idx;
                                self.open_saved_replay(idx);
                                return;
                            }
                        }
                        return;
                    }
                    for &(cat, rect) in &self.hit_map.hub_category_tabs {
                        if rect.contains(pos) {
                            self.hub_category = cat;
                            self.hub_focus_bar = false;
                            self.sync_menu_cursor_from_hub();
                            return;
                        }
                    }
                    for (idx, &(item, rect)) in self.hit_map.menu_items.iter().enumerate() {
                        if rect.contains(pos) {
                            self.hub_focus_bar = false;
                            let cat_idx = self.hub_category.index();
                            if self.hub_cursors[cat_idx] == idx {
                                self.sync_menu_cursor_from_hub();
                                self.activate_menu_item(item);
                            } else {
                                self.hub_cursors[cat_idx] = idx;
                                self.sync_menu_cursor_from_hub();
                            }
                            return;
                        }
                    }
                    if self
                        .hit_map
                        .menu_btn_career_toggle
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.toggle_career_mode();
                        return;
                    }
                    if self
                        .hit_map
                        .menu_btn_career_starter
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.hub_focus_bar = true;
                        self.hub_btn_cursor = 3;
                        self.equip_career_starter_deck();
                        return;
                    }
                    if self
                        .hit_map
                        .menu_btn_back_title
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.hub_focus_bar = true;
                        self.hub_btn_cursor = 3;
                        self.open_title();
                        return;
                    }
                    if self
                        .hit_map
                        .menu_btn_deck_pick
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.hub_focus_bar = true;
                        self.hub_btn_cursor = 1;
                        self.open_deck_picker();
                        return;
                    }
                    if self
                        .hit_map
                        .menu_btn_deck_edit
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.hub_focus_bar = true;
                        self.hub_btn_cursor = 2;
                        self.edit_active_deck_in_codex();
                        return;
                    }
                    if self.hit_map.menu_btn_start.is_some_and(|r| r.contains(pos)) {
                        self.hub_focus_bar = true;
                        self.hub_btn_cursor = 0;
                        let item = self.current_menu_item();
                        self.activate_menu_item(item);
                        return;
                    }
                    if self.hit_map.menu_btn_first.is_some_and(|r| r.contains(pos)) {
                        self.menu_first_player = self.menu_first_player.next();
                        return;
                    }
                    if self
                        .hit_map
                        .menu_btn_vs_mode
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.toggle_free_battle_hotseat();
                        return;
                    }
                    if self
                        .hit_map
                        .menu_btn_p2_engine
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.cycle_p2_engine_backend();
                        return;
                    }
                    if self
                        .hit_map
                        .menu_btn_ai_deck
                        .is_some_and(|r| r.contains(pos))
                    {
                        if self.menu_hotseat_2p {
                            self.open_p2_deck_picker();
                        } else {
                            self.cycle_p2_deck(1);
                        }
                        return;
                    }
                    if self
                        .hit_map
                        .menu_btn_ai_diff
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.ai_difficulty = next_difficulty(self.ai_difficulty);
                        return;
                    }
                    if self.hit_map.menu_btn_demo.is_some_and(|r| r.contains(pos)) {
                        self.start_demo_showcase();
                    }
                } else if matches!(mouse.kind, MouseEventKind::Moved) {
                    if self.menu_history_open {
                        for &(idx, rect) in &self.hit_map.menu_history_rows {
                            if rect.contains(pos) {
                                self.menu_history_cursor = idx;
                                return;
                            }
                        }
                    } else {
                        self.hovered_hub_tab = self
                            .hit_map
                            .hub_category_tabs
                            .iter()
                            .find(|(_, r)| r.contains(pos))
                            .map(|(cat, _)| *cat);
                        self.hovered_hub_mode_pill = self
                            .hit_map
                            .menu_btn_career_toggle
                            .is_some_and(|r| r.contains(pos));
                        self.hovered_hub_item = None;

                        if self.hit_map.menu_btn_start.is_some_and(|r| r.contains(pos)) {
                            self.hub_focus_bar = true;
                            self.hub_btn_cursor = 0;
                            return;
                        }
                        if self
                            .hit_map
                            .menu_btn_deck_pick
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.hub_focus_bar = true;
                            self.hub_btn_cursor = 1;
                            return;
                        }
                        if self
                            .hit_map
                            .menu_btn_deck_edit
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.hub_focus_bar = true;
                            self.hub_btn_cursor = 2;
                            return;
                        }
                        if self
                            .hit_map
                            .menu_btn_career_starter
                            .is_some_and(|r| r.contains(pos))
                            || self
                                .hit_map
                                .menu_btn_back_title
                                .is_some_and(|r| r.contains(pos))
                        {
                            self.hub_focus_bar = true;
                            self.hub_btn_cursor = 3;
                            return;
                        }
                        for (idx, &(_, rect)) in self.hit_map.menu_items.iter().enumerate() {
                            if rect.contains(pos) {
                                self.hovered_hub_item = Some(idx);
                                self.hub_focus_bar = false;
                                self.hub_cursors[self.hub_category.index()] = idx;
                                self.sync_menu_cursor_from_hub();
                                return;
                            }
                        }
                    }
                } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                    if self.menu_history_open {
                        self.menu_history_open = false;
                    } else {
                        self.open_title();
                    }
                }
            }
            ScreenMode::Carnival => {
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    if self.carnival_view == CarnivalView::Select {
                        for &(filter, rect) in &self.hit_map.carnival_filter_tabs {
                            if rect.contains(pos) {
                                self.carnival_filter = filter;
                                self.carnival_cursor = 0;
                                return;
                            }
                        }
                        if self
                            .hit_map
                            .carnival_btn_start
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.carnival_start_selected();
                            return;
                        }
                        if self
                            .hit_map
                            .carnival_btn_import
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.carnival_import_buf.clear();
                            self.carnival_import_mode = true;
                            return;
                        }
                        let filtered = self.carnival_filtered_indices();
                        for &(p_idx, rect) in &self.hit_map.carnival_rows {
                            if rect.contains(pos)
                                && let Some(c) = filtered.iter().position(|&i| i == p_idx)
                            {
                                self.carnival_cursor = c;
                                return;
                            }
                        }
                    } else {
                        let is_finished = self.carnival_play.as_ref().is_some_and(|p| {
                            p.session.snapshot_with_catalog(self.catalog).phase != Phase::Playing
                        });
                        if is_finished {
                            if let Some(idx) = crate::widgets::button_bar::hover_index(
                                &self.hit_map.carnival_result_btns,
                                pos,
                            ) {
                                if let Some(play) = self.carnival_play.as_mut() {
                                    play.result_cursor = idx;
                                }
                                self.execute_carnival_result_button(idx);
                            }
                            return;
                        }
                        for (idx, rect) in self.hit_map.hand_slots.iter().enumerate() {
                            if rect.contains(pos) {
                                self.carnival_lock_hand_slot(idx);
                                return;
                            }
                        }
                        for r in 0..ROWS {
                            for c in 0..COLS {
                                if self.hit_map.board_cells[r][c].contains(pos) {
                                    let in_place = self
                                        .carnival_play
                                        .as_ref()
                                        .is_some_and(|p| p.play_state == PlayInputState::PlaceCard);
                                    if let Some(play) = self.carnival_play.as_mut() {
                                        play.board_row = r;
                                        play.board_col = c;
                                    }
                                    if in_place {
                                        self.carnival_play_selected(r, c);
                                    }
                                    return;
                                }
                            }
                        }
                    }
                } else if self.carnival_view == CarnivalView::Select {
                    if matches!(mouse.kind, MouseEventKind::Moved) {
                        if self
                            .hit_map
                            .carnival_btn_start
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.carnival_select_focus_bar = true;
                            self.carnival_select_btn_cursor = 0;
                        } else if self
                            .hit_map
                            .carnival_btn_import
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.carnival_select_focus_bar = true;
                            self.carnival_select_btn_cursor = 1;
                        } else {
                            let filtered = self.carnival_filtered_indices();
                            for &(p_idx, rect) in &self.hit_map.carnival_rows {
                                if rect.contains(pos)
                                    && let Some(c) = filtered.iter().position(|&i| i == p_idx)
                                {
                                    self.carnival_select_focus_bar = false;
                                    self.carnival_cursor = c;
                                    break;
                                }
                            }
                        }
                    } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                        self.on_carnival_select_action(InputAction::Cancel);
                    }
                } else if self.carnival_view == CarnivalView::Play {
                    let is_finished = self.carnival_play.as_ref().is_some_and(|p| {
                        p.session.snapshot_with_catalog(self.catalog).phase != Phase::Playing
                    });
                    match mouse.kind {
                        MouseEventKind::Down(MouseButton::Right) => {
                            self.on_carnival_play_action(InputAction::Cancel);
                        }
                        MouseEventKind::Moved if is_finished => {
                            if let Some(idx) = crate::widgets::button_bar::hover_index(
                                &self.hit_map.carnival_result_btns,
                                pos,
                            ) && let Some(play) = self.carnival_play.as_mut()
                            {
                                play.result_cursor = idx;
                            }
                        }
                        MouseEventKind::Moved => {
                            if let Some(play) = self.carnival_play.as_mut()
                                && matches!(
                                    play.play_state,
                                    PlayInputState::PlaceCard | PlayInputState::InspectBoard
                                )
                            {
                                for (r, row_cells) in self.hit_map.board_cells.iter().enumerate() {
                                    for (c, cell) in row_cells.iter().enumerate() {
                                        if cell.contains(pos) {
                                            play.board_row = r;
                                            play.board_col = c;
                                            return;
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            ScreenMode::Tour => {
                if self.tour_view == TourViewMode::WorldMap {
                    match mouse.kind {
                        MouseEventKind::ScrollUp => {
                            if self.hit_map.tour_map_rect.contains(pos) {
                                self.tour_map_zoom_by(1.25);
                            }
                        }
                        MouseEventKind::ScrollDown => {
                            if self.hit_map.tour_map_rect.contains(pos) {
                                self.tour_map_zoom_by(1.0 / 1.25);
                            }
                        }
                        MouseEventKind::Moved => {
                            for (idx, &(_, rect)) in self.hit_map.tour_map_btns.iter().enumerate() {
                                if rect.contains(pos) {
                                    self.tour_focus_bar = true;
                                    self.tour_map_btn_cursor = idx;
                                    return;
                                }
                            }
                            if self.tour_map_drag_anchor.is_none() && !self.tour_map_manual_cam {
                                let hovered = self
                                    .hit_map
                                    .tour_map_nodes
                                    .iter()
                                    .find(|h| h.visible && h.hit_rect.contains(pos))
                                    .map(|h| h.node_idx);
                                if let Some(node_idx) = hovered {
                                    self.tour_focus_bar = false;
                                    if self.tour_map_node_idx != node_idx {
                                        self.select_tour_map_node(node_idx);
                                    }
                                }
                            }
                        }
                        MouseEventKind::Down(MouseButton::Left) => {
                            for (idx, &(action, rect)) in
                                self.hit_map.tour_map_btns.iter().enumerate()
                            {
                                if rect.contains(pos) {
                                    self.tour_map_drag_anchor = None;
                                    self.tour_focus_bar = true;
                                    self.tour_map_btn_cursor = idx;
                                    self.execute_tour_map_button(action);
                                    return;
                                }
                            }
                            if self.hit_map.tour_map_rect.contains(pos) {
                                let (cam_lon, cam_lat) = if self.tour_map_projection
                                    == MapProjection::OrthographicGlobe
                                {
                                    (self.tour_globe_lon, self.tour_globe_lat)
                                } else {
                                    (self.tour_map_pan_lon, self.tour_map_pan_lat)
                                };
                                self.tour_map_drag_anchor =
                                    Some((pos.x, pos.y, cam_lon, cam_lat, false));
                            }
                        }
                        MouseEventKind::Drag(MouseButton::Left) => {
                            if let Some((sx, sy, start_lon, start_lat, mut dragged)) =
                                self.tour_map_drag_anchor
                            {
                                let dx_cells = f64::from(pos.x) - f64::from(sx);
                                let dy_cells = f64::from(pos.y) - f64::from(sy);
                                if !dragged && (dx_cells.abs() > 1.0 || dy_cells.abs() > 1.0) {
                                    dragged = true;
                                }
                                if dragged {
                                    self.tour_map_manual_cam = true;
                                    self.tour_focus_bar = false;
                                    self.tour_map_last_click_node = None;
                                    if self.tour_map_projection == MapProjection::OrthographicGlobe
                                    {
                                        let (rx, ry) = self.hit_map.tour_map_globe_radii;
                                        let rx_cells = (rx * 0.5).max(8.0);
                                        let ry_cells = (ry * 0.5).max(4.0);
                                        let dlon = -dx_cells * (180.0 / rx_cells);
                                        let dlat = dy_cells * (150.0 / ry_cells);
                                        self.tour_globe_lon = wrap_lon(start_lon + dlon);
                                        self.tour_globe_lat = (start_lat + dlat).clamp(-82.0, 82.0);
                                        self.tour_globe_target_lon = self.tour_globe_lon;
                                        self.tour_globe_target_lat = self.tour_globe_lat;
                                    } else {
                                        let map_w = self.hit_map.tour_map_rect.width.max(16) as f64;
                                        let map_h = self.hit_map.tour_map_rect.height.max(8) as f64;
                                        let dlon =
                                            -(dx_cells / map_w) * (360.0 / self.tour_map_zoom);
                                        let dlat =
                                            (dy_cells / map_h) * (170.0 / self.tour_map_zoom);
                                        self.tour_map_pan_lon = wrap_lon(start_lon + dlon);
                                        self.tour_map_pan_lat =
                                            (start_lat + dlat).clamp(-65.0, 65.0);
                                    }
                                }
                                self.tour_map_drag_anchor =
                                    Some((sx, sy, start_lon, start_lat, dragged));
                            }
                        }
                        MouseEventKind::Up(MouseButton::Left) => {
                            if let Some((_, _, _, _, dragged)) = self.tour_map_drag_anchor.take()
                                && !dragged
                            {
                                let clicked = self
                                    .hit_map
                                    .tour_map_nodes
                                    .iter()
                                    .find(|h| h.visible && h.hit_rect.contains(pos))
                                    .map(|h| h.node_idx);
                                if let Some(node_idx) = clicked {
                                    self.tour_focus_bar = false;
                                    if self.tour_map_last_click_node == Some(node_idx)
                                        && self.tour_map_node_idx == node_idx
                                    {
                                        self.tour_map_last_click_node = None;
                                        self.enter_tour_map_region();
                                    } else {
                                        self.select_tour_map_node(node_idx);
                                        self.tour_map_last_click_node = Some(node_idx);
                                    }
                                }
                            }
                        }
                        MouseEventKind::Down(MouseButton::Right) => {
                            self.tour_map_drag_anchor = None;
                            self.on_tour_action(InputAction::Cancel);
                        }
                        _ => {}
                    }
                    return;
                }
                if matches!(mouse.kind, MouseEventKind::Moved) {
                    if self.hit_map.tour_btn_start.is_some_and(|r| r.contains(pos)) {
                        self.tour_focus_bar = true;
                        self.tour_btn_cursor = 0;
                    } else if self.hit_map.tour_btn_deck.is_some_and(|r| r.contains(pos)) {
                        self.tour_focus_bar = true;
                        self.tour_btn_cursor = 1;
                    } else if self
                        .hit_map
                        .tour_btn_edit_deck
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.tour_focus_bar = true;
                        self.tour_btn_cursor = 2;
                    } else {
                        let filtered = self.tour_filtered_indices();
                        for &(entry_idx, rect) in &self.hit_map.tour_rows {
                            if rect.contains(pos)
                                && let Some(c) = filtered.iter().position(|&i| i == entry_idx)
                            {
                                self.tour_focus_bar = false;
                                self.tour_cursor = c;
                                self.sync_tour_difficulty_default();
                                break;
                            }
                        }
                    }
                } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                    self.on_tour_action(InputAction::Cancel);
                } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    for &(tab_idx, rect) in &self.hit_map.tour_region_tabs {
                        if rect.contains(pos) {
                            self.tour_region_idx = tab_idx;
                            self.tour_cursor = 0;
                            self.tour_focus_bar = false;
                            self.sync_tour_difficulty_default();
                            return;
                        }
                    }
                    if self.hit_map.tour_btn_start.is_some_and(|r| r.contains(pos)) {
                        self.tour_focus_bar = true;
                        self.tour_btn_cursor = 0;
                        self.tour_start_selected();
                        return;
                    }
                    if self.hit_map.tour_btn_deck.is_some_and(|r| r.contains(pos)) {
                        self.tour_focus_bar = true;
                        self.tour_btn_cursor = 1;
                        self.open_deck_picker();
                        return;
                    }
                    if self
                        .hit_map
                        .tour_btn_edit_deck
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.tour_focus_bar = true;
                        self.tour_btn_cursor = 2;
                        self.edit_active_deck_in_codex();
                        return;
                    }
                    let filtered = self.tour_filtered_indices();
                    for &(entry_idx, rect) in &self.hit_map.tour_rows {
                        if rect.contains(pos)
                            && let Some(c) = filtered.iter().position(|&i| i == entry_idx)
                        {
                            self.tour_focus_bar = false;
                            self.tour_cursor = c;
                            self.sync_tour_difficulty_default();
                            return;
                        }
                    }
                }
            }
            ScreenMode::Tournament => {
                if matches!(mouse.kind, MouseEventKind::Moved) {
                    if self
                        .hit_map
                        .tournament_btn_primary
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.tournament_focus_bar = true;
                        self.tournament_btn_cursor = 0;
                    } else if self
                        .hit_map
                        .tournament_btn_secondary
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.tournament_focus_bar = true;
                        self.tournament_btn_cursor = 1;
                    } else if self
                        .hit_map
                        .tournament_btn_deck
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.tournament_focus_bar = true;
                        self.tournament_btn_cursor = 2;
                    } else {
                        for &(r_idx, rect) in &self.hit_map.tournament_rows {
                            if rect.contains(pos) {
                                self.tournament_focus_bar = false;
                                self.tournament_cursor = r_idx;
                                break;
                            }
                        }
                    }
                } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                    self.on_tournament_action(InputAction::Cancel);
                } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    for &(r_idx, rect) in &self.hit_map.tournament_rows {
                        if rect.contains(pos) {
                            self.tournament_focus_bar = false;
                            self.tournament_cursor = r_idx;
                            return;
                        }
                    }
                    if self
                        .hit_map
                        .tournament_btn_primary
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.tournament_focus_bar = true;
                        self.tournament_btn_cursor = 0;
                        self.resume_or_advance_tournament();
                        return;
                    }
                    if self
                        .hit_map
                        .tournament_btn_secondary
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.tournament_focus_bar = true;
                        self.tournament_btn_cursor = 1;
                        if self
                            .tournament_session
                            .as_ref()
                            .is_some_and(|s| s.snapshot().can_retry)
                        {
                            self.tournament_concede_current();
                        } else {
                            self.abandon_tournament();
                        }
                        return;
                    }
                    if self
                        .hit_map
                        .tournament_btn_deck
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.tournament_focus_bar = true;
                        self.tournament_btn_cursor = 2;
                        self.open_deck_picker();
                    }
                }
            }
            ScreenMode::GoldSaucer => {
                let has_sec = self.gold_saucer_tab == GoldSaucerTab::Survival;
                if matches!(mouse.kind, MouseEventKind::Moved) {
                    if self
                        .hit_map
                        .gold_saucer_btn_primary
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.gold_saucer_focus_bar = true;
                        self.gold_saucer_btn_cursor = 0;
                    } else if has_sec
                        && self
                            .hit_map
                            .gold_saucer_btn_secondary
                            .is_some_and(|r| r.contains(pos))
                    {
                        self.gold_saucer_focus_bar = true;
                        self.gold_saucer_btn_cursor = 1;
                    } else if self
                        .hit_map
                        .gold_saucer_btn_deck
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.gold_saucer_focus_bar = true;
                        self.gold_saucer_btn_cursor = if has_sec { 2 } else { 1 };
                    } else {
                        for &(idx, rect) in &self.hit_map.gold_saucer_rows {
                            if rect.contains(pos) {
                                self.gold_saucer_focus_bar = false;
                                self.gold_saucer_cursor = idx;
                                break;
                            }
                        }
                    }
                } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                    self.on_gold_saucer_action(InputAction::Cancel);
                } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    for &(tab, rect) in &self.hit_map.gold_saucer_tabs {
                        if rect.contains(pos) {
                            self.gold_saucer_tab = tab;
                            self.gold_saucer_cursor = 0;
                            self.gold_saucer_focus_bar = false;
                            return;
                        }
                    }
                    for &(idx, rect) in &self.hit_map.gold_saucer_rows {
                        if rect.contains(pos) {
                            self.gold_saucer_focus_bar = false;
                            self.gold_saucer_cursor = idx;
                            return;
                        }
                    }
                    if self
                        .hit_map
                        .gold_saucer_btn_primary
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.gold_saucer_focus_bar = true;
                        self.gold_saucer_btn_cursor = 0;
                        self.gold_saucer_launch_selected();
                        return;
                    }
                    if self
                        .hit_map
                        .gold_saucer_btn_secondary
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.gold_saucer_focus_bar = true;
                        self.gold_saucer_btn_cursor = 1;
                        self.abandon_survival();
                        return;
                    }
                    if self
                        .hit_map
                        .gold_saucer_btn_deck
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.gold_saucer_focus_bar = true;
                        self.gold_saucer_btn_cursor = if has_sec { 2 } else { 1 };
                        self.open_deck_picker();
                    }
                }
            }
            ScreenMode::Honor => {
                if matches!(mouse.kind, MouseEventKind::Moved) {
                    if self.hit_map.honor_btn_back.is_some_and(|r| r.contains(pos)) {
                        self.honor_btn_cursor = 0;
                    } else if self
                        .hit_map
                        .honor_btn_reset
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.honor_btn_cursor = 1;
                    }
                } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    if self.hit_map.honor_btn_back.is_some_and(|r| r.contains(pos)) {
                        self.honor_btn_cursor = 0;
                        self.exit_honor_screen();
                    } else if self
                        .hit_map
                        .honor_btn_reset
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.honor_btn_cursor = 1;
                        self.open_honor_reset_confirm();
                    }
                } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                    self.exit_honor_screen();
                }
            }
            ScreenMode::Codex => {
                if matches!(mouse.kind, MouseEventKind::Moved) {
                    self.hovered_codex_synergy = None;
                    for &(arch, rect) in &self.hit_map.codex_synergy_tabs {
                        if rect.contains(pos) {
                            self.hovered_codex_synergy = Some(arch);
                            return;
                        }
                    }
                    self.hovered_codex_btn =
                        if self.hit_map.codex_btn_copy.is_some_and(|r| r.contains(pos)) {
                            Some(0)
                        } else if self
                            .hit_map
                            .codex_btn_import
                            .is_some_and(|r| r.contains(pos))
                        {
                            Some(1)
                        } else if self.hit_map.codex_btn_play.is_some_and(|r| r.contains(pos)) {
                            Some(2)
                        } else {
                            None
                        };
                    return;
                }
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    for &(arch, rect) in &self.hit_map.codex_synergy_tabs {
                        if rect.contains(pos) {
                            self.set_codex_synergy(arch);
                            return;
                        }
                    }
                    for &(target, rect) in &self.hit_map.collection_tabs {
                        if rect.contains(pos) {
                            match target {
                                ScreenMode::Codex => {}
                                ScreenMode::Gallery => self.open_gallery(),
                                _ => {}
                            }
                            return;
                        }
                    }
                    if self
                        .hit_map
                        .codex_btn_career_toggle
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.toggle_career_mode();
                        return;
                    }
                    for &(slot, rect) in &self.hit_map.codex_slot_tabs {
                        if rect.contains(pos) {
                            self.select_codex_slot(slot);
                            return;
                        }
                    }
                    for &(filter, rect) in &self.hit_map.codex_filter_tabs {
                        if rect.contains(pos) {
                            self.codex_filter = filter;
                            self.codex_catalog_cursor = 0;
                            self.clamp_codex_cursors();
                            return;
                        }
                    }
                    if self
                        .hit_map
                        .codex_btn_rename
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.start_codex_rename();
                        return;
                    }
                    if self
                        .hit_map
                        .codex_btn_preset
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.codex_copy_next_preset();
                        return;
                    }
                    if self.hit_map.codex_btn_play.is_some_and(|r| r.contains(pos)) {
                        self.start_custom_deck_match(true);
                        return;
                    }
                    if self.hit_map.codex_btn_copy.is_some_and(|r| r.contains(pos)) {
                        self.codex_copy_share_code();
                        return;
                    }
                    if self
                        .hit_map
                        .codex_btn_import
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.codex_import_buf.clear();
                        self.codex_input_mode = CodexInputMode::ImportCode;
                        return;
                    }
                    if self
                        .hit_map
                        .codex_btn_token
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.codex_jump_related_token_or_parent();
                        return;
                    }
                    let filtered = self.codex_filtered_ids();
                    for &(card_id, rect) in &self.hit_map.codex_catalog_rows {
                        if rect.contains(pos)
                            && let Some(idx) = filtered.iter().position(|&id| id == card_id)
                        {
                            self.codex_focus = CodexFocus::Catalog;
                            self.codex_catalog_cursor = idx;
                            return;
                        }
                    }
                    let grouped = self.codex_grouped_deck();
                    for &(card_id, rect) in &self.hit_map.codex_deck_rows {
                        if rect.contains(pos)
                            && let Some(idx) = grouped.iter().position(|&(id, _)| id == card_id)
                        {
                            self.codex_focus = CodexFocus::Deck;
                            self.codex_deck_cursor = idx;
                            return;
                        }
                    }
                }
            }
            ScreenMode::Replay => {
                let mpv_mode = self.multipv_search_mode;
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left))
                    && let Some(session) = self.replay_session.as_mut()
                {
                    for &(step, rect) in &self.hit_map.replay_coach_moments {
                        if rect.contains(pos) {
                            let max_step = session.max_step();
                            session.step = step.min(max_step);
                            session.event_scroll = 0;
                            session.ensure_step_analysis(self.catalog);
                            session.ensure_step_multipv(self.catalog, mpv_mode);
                            return;
                        }
                    }
                    for (r, row_cells) in self.hit_map.board_cells.iter().enumerate() {
                        for (c, cell) in row_cells.iter().enumerate() {
                            if cell.contains(pos) {
                                session.board_row = r;
                                session.board_col = c;
                                return;
                            }
                        }
                    }
                }
            }
            ScreenMode::Daily => {
                if matches!(mouse.kind, MouseEventKind::Moved) {
                    if self
                        .hit_map
                        .daily_btn_start
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.daily_focus_bar = true;
                        self.daily_btn_cursor = 0;
                    } else if self
                        .hit_map
                        .daily_btn_deck_mode
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.daily_focus_bar = true;
                        self.daily_btn_cursor = 1;
                    } else {
                        for &(date, rect) in &self.hit_map.daily_rows {
                            if rect.contains(pos) {
                                self.daily_focus_bar = false;
                                self.daily_selected_date = date;
                                return;
                            }
                        }
                    }
                } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                    self.on_daily_action(InputAction::Cancel);
                } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    for &(date, rect) in &self.hit_map.daily_rows {
                        if rect.contains(pos) {
                            self.daily_focus_bar = false;
                            self.daily_selected_date = date;
                            return;
                        }
                    }
                    if self
                        .hit_map
                        .daily_btn_prev_day
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.daily_shift_date(-1);
                        return;
                    }
                    if self
                        .hit_map
                        .daily_btn_today
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.daily_jump_today();
                        return;
                    }
                    if self
                        .hit_map
                        .daily_btn_next_day
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.daily_shift_date(1);
                        return;
                    }
                    if self
                        .hit_map
                        .daily_btn_deck_mode
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.daily_focus_bar = true;
                        self.daily_btn_cursor = 1;
                        self.daily_toggle_deck_mode();
                        return;
                    }
                    if self
                        .hit_map
                        .daily_btn_start
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.daily_focus_bar = true;
                        self.daily_btn_cursor = 0;
                        self.start_daily_challenge(
                            self.daily_selected_date,
                            self.daily_use_shared_deck,
                        );
                    }
                }
            }
            ScreenMode::Expedition => {}
            ScreenMode::Draft => {
                if matches!(mouse.kind, MouseEventKind::Moved) {
                    for &(idx, rect) in &self.hit_map.draft_choice_cards {
                        if rect.contains(pos) {
                            self.draft_focus_bar = false;
                            self.draft_choice_cursor = idx;
                            return;
                        }
                    }
                    if self
                        .hit_map
                        .draft_btn_primary
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.draft_focus_bar = true;
                        self.draft_btn_cursor = 0;
                    } else if self
                        .hit_map
                        .draft_btn_abandon
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.draft_focus_bar = true;
                        self.draft_btn_cursor = 1;
                    }
                } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                    self.on_draft_action(InputAction::Cancel);
                } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    for &(idx, rect) in &self.hit_map.draft_choice_cards {
                        if rect.contains(pos) {
                            self.draft_focus_bar = false;
                            if self.draft_choice_cursor == idx {
                                self.draft_pick_choice(idx);
                            } else {
                                self.draft_choice_cursor = idx;
                            }
                            return;
                        }
                    }
                    if self
                        .hit_map
                        .draft_btn_primary
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.draft_focus_bar = true;
                        self.draft_btn_cursor = 0;
                        self.draft_primary_action();
                        return;
                    }
                    if self
                        .hit_map
                        .draft_btn_abandon
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.draft_focus_bar = true;
                        self.draft_btn_cursor = 1;
                        self.open_draft_abandon_confirm();
                    }
                }
            }
            ScreenMode::Workshop => {
                if self.workshop.modal != WorkshopModal::None {
                    if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                        self.workshop.modal = WorkshopModal::None;
                    }
                    return;
                }
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    for (r, row_cells) in self.hit_map.board_cells.iter().enumerate() {
                        for (c, cell) in row_cells.iter().enumerate() {
                            if cell.contains(pos) {
                                self.workshop.row = r;
                                self.workshop.col = c;
                                return;
                            }
                        }
                    }
                    if self
                        .hit_map
                        .workshop_btn_solve
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.workshop_solve();
                        return;
                    }
                    if self
                        .hit_map
                        .workshop_btn_test
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.workshop_test_play();
                        return;
                    }
                    if self
                        .hit_map
                        .workshop_btn_export
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.workshop_export_qbp1();
                        return;
                    }
                    if self
                        .hit_map
                        .workshop_btn_import
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.workshop.modal = WorkshopModal::ImportQbp1 { buf: String::new() };
                        return;
                    }
                    if self
                        .hit_map
                        .workshop_btn_clone
                        .is_some_and(|r| r.contains(pos))
                    {
                        self.workshop.modal = WorkshopModal::OfficialClone { cursor: 0 };
                        return;
                    }
                    if self
                        .hit_map
                        .workshop_btn_save
                        .is_some_and(|r| r.contains(pos))
                    {
                        let slot = self.workshop.slot;
                        self.workshop_save_slot(slot);
                    }
                }
            }
            ScreenMode::Tutorial => {
                if self.tutorial_view == TutorialView::Select {
                    match mouse.kind {
                        MouseEventKind::Moved => {
                            if self
                                .hit_map
                                .tutorial_select_btn_start
                                .is_some_and(|r| r.contains(pos))
                            {
                                self.tutorial_select_focus_bar = true;
                                self.tutorial_select_btn_cursor = 0;
                            } else if self
                                .hit_map
                                .tutorial_select_btn_back
                                .is_some_and(|r| r.contains(pos))
                            {
                                self.tutorial_select_focus_bar = true;
                                self.tutorial_select_btn_cursor = 1;
                            } else {
                                for &(idx, rect) in &self.hit_map.tutorial_select_rows {
                                    if rect.contains(pos) {
                                        self.tutorial_select_focus_bar = false;
                                        self.tutorial_select_cursor = idx;
                                        return;
                                    }
                                }
                            }
                        }
                        MouseEventKind::Down(MouseButton::Right) => {
                            self.on_tutorial_action(InputAction::Cancel);
                        }
                        MouseEventKind::Down(MouseButton::Left) => {
                            for &(idx, rect) in &self.hit_map.tutorial_select_rows {
                                if rect.contains(pos) {
                                    self.tutorial_select_focus_bar = false;
                                    if self.tutorial_select_cursor == idx {
                                        self.open_tutorial_lesson(idx);
                                    } else {
                                        self.tutorial_select_cursor = idx;
                                    }
                                    return;
                                }
                            }
                            if self
                                .hit_map
                                .tutorial_select_btn_start
                                .is_some_and(|r| r.contains(pos))
                            {
                                self.tutorial_select_focus_bar = true;
                                self.tutorial_select_btn_cursor = 0;
                                let idx = self.tutorial_select_cursor;
                                self.open_tutorial_lesson(idx);
                            } else if self
                                .hit_map
                                .tutorial_select_btn_back
                                .is_some_and(|r| r.contains(pos))
                            {
                                self.tutorial_select_focus_bar = true;
                                self.tutorial_select_btn_cursor = 1;
                                self.on_tutorial_action(InputAction::Confirm);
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
                match mouse.kind {
                    MouseEventKind::Down(MouseButton::Right) => {
                        self.on_tutorial_action(InputAction::Cancel);
                    }
                    MouseEventKind::Moved if is_complete => {
                        if let Some(ref mut play) = self.tutorial_play {
                            if self
                                .hit_map
                                .tutorial_btn_primary
                                .is_some_and(|r| r.contains(pos))
                            {
                                play.complete_cursor = 0;
                            } else if self
                                .hit_map
                                .tutorial_btn_retry
                                .is_some_and(|r| r.contains(pos))
                            {
                                play.complete_cursor = 1;
                            } else if self
                                .hit_map
                                .tutorial_btn_menu
                                .is_some_and(|r| r.contains(pos))
                            {
                                play.complete_cursor = 2;
                            }
                        }
                    }
                    MouseEventKind::Moved if !is_complete => {
                        if let Some(ref mut play) = self.tutorial_play
                            && matches!(
                                play.play_state,
                                PlayInputState::PlaceCard | PlayInputState::InspectBoard
                            )
                        {
                            for (r, row_cells) in self.hit_map.board_cells.iter().enumerate() {
                                for (c, cell) in row_cells.iter().enumerate() {
                                    if cell.contains(pos) {
                                        play.board_row = r;
                                        play.board_col = c;
                                        return;
                                    }
                                }
                            }
                        }
                    }
                    MouseEventKind::Down(MouseButton::Left) => {
                        for &(idx, rect) in &self.hit_map.tutorial_lesson_tabs {
                            if rect.contains(pos) {
                                self.open_tutorial_lesson(idx);
                                return;
                            }
                        }
                        if is_complete {
                            if self
                                .hit_map
                                .tutorial_btn_primary
                                .is_some_and(|r| r.contains(pos))
                            {
                                self.tutorial_advance_or_challenge_nene();
                            } else if self
                                .hit_map
                                .tutorial_btn_retry
                                .is_some_and(|r| r.contains(pos))
                            {
                                self.tutorial_retry_lesson();
                            } else if self
                                .hit_map
                                .tutorial_btn_menu
                                .is_some_and(|r| r.contains(pos))
                            {
                                self.open_menu();
                            }
                            return;
                        }
                        if self
                            .hit_map
                            .tutorial_btn_pass
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.tutorial_submit_action(TutorialExpectedAction::Pass);
                            return;
                        }
                        for (idx, rect) in self.hit_map.hand_slots.iter().enumerate() {
                            if rect.contains(pos) {
                                self.tutorial_lock_hand_slot(idx);
                                return;
                            }
                        }
                        for r in 0..ROWS {
                            for c in 0..COLS {
                                if self.hit_map.board_cells[r][c].contains(pos) {
                                    let selected =
                                        self.tutorial_play.as_ref().and_then(|p| p.selected_hand);
                                    if let Some(ref mut play) = self.tutorial_play {
                                        play.board_row = r;
                                        play.board_col = c;
                                    }
                                    if let Some(h_idx) = selected {
                                        self.tutorial_submit_action(make_tutorial_play_action(
                                            h_idx, r, c,
                                        ));
                                    } else if let Some(ref mut play) = self.tutorial_play {
                                        play.play_state = PlayInputState::InspectBoard;
                                    }
                                    return;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            ScreenMode::Gallery => {
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    for &(target, rect) in &self.hit_map.collection_tabs {
                        if rect.contains(pos) {
                            match target {
                                ScreenMode::Codex => self.open_codex(),
                                ScreenMode::Gallery => {}
                                _ => {}
                            }
                            return;
                        }
                    }
                    let ids = self.gallery_card_ids();
                    let page_base = match self.gallery_layout {
                        GalleryLayout::GridAll => (self.gallery_index / 8) * 8,
                        GalleryLayout::SingleDetail => 0,
                    };
                    for (idx, rect) in self.hit_map.gallery_items.iter().enumerate() {
                        let target = page_base + idx;
                        if rect.contains(pos) && target < ids.len() {
                            self.gallery_index = target;
                            return;
                        }
                    }
                } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                    self.exit_collection_screen();
                }
            }
            ScreenMode::Tabletop => {
                if self.hotseat_curtain.is_some() {
                    if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left))
                        && self
                            .hit_map
                            .hotseat_btn_reveal
                            .is_none_or(|r| r.contains(pos))
                    {
                        self.reveal_hotseat_curtain();
                    }
                    return;
                }
                let actor = self.active_human_player();
                let actor_hand_len = self.game.hands[actor.index()].len();
                if self.game.phase == Phase::Mulligan {
                    if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                        for (idx, rect) in self.hit_map.mulligan_cards.iter().enumerate() {
                            if rect.contains(pos) && idx < actor_hand_len {
                                self.mulligan_focus_buttons = false;
                                self.mulligan_cursor = idx;
                                self.toggle_mulligan_slot(idx);
                                return;
                            }
                        }
                        if self
                            .hit_map
                            .mulligan_btn_toggle_all
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.mulligan_focus_buttons = true;
                            self.mulligan_btn_cursor = 0;
                            self.toggle_mulligan_all();
                            return;
                        }
                        if self
                            .hit_map
                            .mulligan_btn_confirm
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.mulligan_focus_buttons = true;
                            self.mulligan_btn_cursor = 1;
                            self.commit_mulligan();
                        }
                    } else if matches!(mouse.kind, MouseEventKind::Moved) {
                        for (idx, rect) in self.hit_map.mulligan_cards.iter().enumerate() {
                            if rect.contains(pos) && idx < actor_hand_len {
                                self.mulligan_focus_buttons = false;
                                self.mulligan_cursor = idx;
                                return;
                            }
                        }
                        if self
                            .hit_map
                            .mulligan_btn_toggle_all
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.mulligan_focus_buttons = true;
                            self.mulligan_btn_cursor = 0;
                        } else if self
                            .hit_map
                            .mulligan_btn_confirm
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.mulligan_focus_buttons = true;
                            self.mulligan_btn_cursor = 1;
                        }
                    } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                        self.on_mulligan_action(InputAction::Cancel);
                    }
                    return;
                }

                if self.game.phase == Phase::Finished && self.show_finished_overlay {
                    if matches!(mouse.kind, MouseEventKind::Moved) {
                        if self
                            .hit_map
                            .finished_btn_rematch
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.finished_cursor = 0;
                        } else if self
                            .hit_map
                            .finished_btn_replay
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.finished_cursor = 1;
                        } else if self
                            .hit_map
                            .finished_btn_menu
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.finished_cursor = 2;
                        } else if self
                            .hit_map
                            .finished_btn_share
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.finished_cursor = 3;
                        } else if self
                            .hit_map
                            .finished_btn_pack
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.finished_cursor = 4;
                        }
                    } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                        if self
                            .hit_map
                            .finished_btn_rematch
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.finished_cursor = 0;
                            self.execute_finished_button(0);
                            return;
                        }
                        if self
                            .hit_map
                            .finished_btn_replay
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.finished_cursor = 1;
                            self.execute_finished_button(1);
                            return;
                        }
                        if self
                            .hit_map
                            .finished_btn_menu
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.finished_cursor = 2;
                            self.execute_finished_button(2);
                            return;
                        }
                        if self
                            .hit_map
                            .finished_btn_share
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.finished_cursor = 3;
                            self.execute_finished_button(3);
                            return;
                        }
                        if self
                            .hit_map
                            .finished_btn_pack
                            .is_some_and(|r| r.contains(pos))
                        {
                            self.finished_cursor = 4;
                            self.execute_finished_button(4);
                        }
                    } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                        self.on_finished_action(InputAction::Cancel);
                    }
                    return;
                }

                if self.presenter.is_blocking() {
                    if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                        self.skip_presentation_beat();
                    }
                    return;
                }

                match mouse.kind {
                    MouseEventKind::Moved => {
                        if matches!(
                            self.play_state,
                            PlayInputState::PlaceCard | PlayInputState::InspectBoard
                        ) {
                            for r in 0..ROWS {
                                for c in 0..COLS {
                                    if self.hit_map.board_cells[r][c].contains(pos) {
                                        self.board_row = r;
                                        self.board_col = c;
                                        return;
                                    }
                                }
                            }
                        }
                    }
                    MouseEventKind::Down(MouseButton::Right) => {
                        self.on_tabletop_action(InputAction::Cancel);
                    }
                    MouseEventKind::Down(MouseButton::Left) => {
                        for (idx, rect) in self.hit_map.hand_slots.iter().enumerate() {
                            if rect.contains(pos) && idx < actor_hand_len {
                                self.select_hand_slot(idx);
                                return;
                            }
                        }
                        for r in 0..ROWS {
                            for c in 0..COLS {
                                if self.hit_map.board_cells[r][c].contains(pos) {
                                    self.board_row = r;
                                    self.board_col = c;
                                    if self.play_state == PlayInputState::PlaceCard {
                                        self.try_play_selected(r, c);
                                    } else {
                                        self.play_state = PlayInputState::InspectBoard;
                                    }
                                    return;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}
