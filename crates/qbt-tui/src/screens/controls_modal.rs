// SPDX-License-Identifier: GPL-3.0-only
//! Unified System Settings Center & Lightweight Match Pause Menu (`screens/controls_modal.rs`):
//! - System Settings Center (reachable from Title Screen -> Settings OR globally via `[K]`):
//!   - Section 1 — Display & Language: Language (4 locales), Color Theme (7 themes live preview),
//!     Graphics Mode (Halfblock/TextOnly), Backdrop (Dark Frame/Transparent), Animation Speed.
//!   - Section 2 — Controls & Multi-Protocol Gamepad: Controller status, Prompt Style
//!     (Auto/Xbox/PS/Switch), Confirm<->Cancel Swap, 9 Rebindable Actions.
//!   - Bottom focusable `ButtonBar`: `[Reset Defaults]` · `[Career Safe Reset]` · `[Save & Close]`.
//! - Match Pause Menu: Resume / Restart / Settings / Return to Hub.

use crate::app::{App, ControlsCaptureMode, PauseMenuOption, ScreenMode};
use crate::input::RebindableAction;
use crate::widgets::{
    button_bar::{ButtonOrientation, ButtonSpec, render_button_bar},
    draw_centered_text, tr4, truncate_ellipsis,
};
use qbt_core::Locale;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    widgets::{Block, BorderType, Borders, Clear},
};

/// Row indices inside the unified System Settings Center:
/// 0 = Locale, 1 = Color Theme, 2 = Graphics Mode, 3 = Backdrop, 4 = Animation Speed,
/// 5 = Gamepad Prompt Style, 6 = Swap Confirm/Cancel,
/// 7..16 = 9 RebindableActions (`RebindableAction::ALL`).
pub const CONTROLS_MODAL_LOCALE_ROW: usize = 0;
pub const CONTROLS_MODAL_THEME_ROW: usize = 1;
pub const CONTROLS_MODAL_GRAPHICS_ROW: usize = 2;
pub const CONTROLS_MODAL_BACKDROP_ROW: usize = 3;
pub const CONTROLS_MODAL_ANIM_ROW: usize = 4;
pub const CONTROLS_MODAL_PROMPT_ROW: usize = 5;
pub const CONTROLS_MODAL_SWAP_ROW: usize = 6;
pub const CONTROLS_MODAL_PASS_CONFIRM_ROW: usize = 7;
pub const CONTROLS_MODAL_REBIND_START: usize = 8;
pub const CONTROLS_MODAL_ROWS: usize = CONTROLS_MODAL_REBIND_START + RebindableAction::ALL.len();

pub fn render_controls_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    app.hit_map.controls_modal_rows.clear();
    app.hit_map.controls_footer_btns.clear();

    let th = app.theme.palette();
    let glyphs = app.glyphs();
    let w = area.width.saturating_sub(4).min(80).max(56.min(area.width));
    let h = area
        .height
        .saturating_sub(2)
        .min(25)
        .max(16.min(area.height));
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    let modal = Rect::new(x, y, w, h);

    frame.render_widget(Clear, modal);
    let title = match app.locale {
        Locale::ZhCn => format!(
            " 系统设置中心 {} · 显示/语言/主题/操控与手柄 ",
            glyphs.controls()
        ),
        Locale::ZhTw => format!(
            " 系統設定中心 {} · 顯示/語言/主題/操控與手把 ",
            glyphs.controls()
        ),
        Locale::En => format!(
            " System Settings {} · Display, Theme & Controls ",
            glyphs.controls()
        ),
        Locale::Ja => format!(
            " システム設定 {} · 表示・テーマ・操作とパッド ",
            glyphs.controls()
        ),
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(th.border_focus))
        .title(truncate_ellipsis(&title, w.saturating_sub(2) as usize));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);
    if inner.height < 6 || inner.width < 28 {
        return;
    }

    let footer_btn_h: u16 = if inner.height >= 16 { 3 } else { 1 };
    let show_wt_tip = (std::env::var_os("WT_SESSION").is_some()
        || app.gamepad_connected_name.is_some())
        && inner.height >= 12;
    let wt_tip_h: u16 = if show_wt_tip { 1 } else { 0 };
    let capture_h: u16 = if app.controls_capture != ControlsCaptureMode::None {
        1
    } else {
        0
    };
    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(wt_tip_h),
            Constraint::Min(4),
            Constraint::Length(capture_h),
            Constraint::Length(footer_btn_h),
        ])
        .split(inner);

    // Connected controller status line at top
    let pad_info = match &app.gamepad_connected_name {
        Some(name) => match app.locale {
            Locale::ZhCn => format!(
                "已连接手柄: {} ({})",
                truncate_ellipsis(name, 26),
                app.gamepad_detected_style.label(app.locale)
            ),
            Locale::ZhTw => format!(
                "已連接手把: {} ({})",
                truncate_ellipsis(name, 26),
                app.gamepad_detected_style.label(app.locale)
            ),
            Locale::En => format!(
                "Controller: {} ({})",
                truncate_ellipsis(name, 26),
                app.gamepad_detected_style.label(app.locale)
            ),
            Locale::Ja => format!(
                "接続コントローラー: {} ({})",
                truncate_ellipsis(name, 26),
                app.gamepad_detected_style.label(app.locale)
            ),
        },
        None => tr4(
            app.locale,
            "手柄状态: 未检测到手柄（即插即用：Xbox / PS4 / PS5 / Switch / HID）",
            "手把狀態: 未偵測到手把（即插即用：Xbox / PS4 / PS5 / Switch / HID）",
            "Controller: None detected (plug & play: Xbox / PS4 / PS5 / Switch / HID)",
            "コントローラー: 未接続（Xbox / PS4 / PS5 / Switch / HID 自動対応）",
        )
        .to_string(),
    };
    frame.buffer_mut().set_string(
        sections[0].x,
        sections[0].y,
        truncate_ellipsis(&pad_info, sections[0].width as usize),
        Style::default().fg(if app.gamepad_connected_name.is_some() {
            th.positive
        } else {
            th.text_dim
        }),
    );

    if show_wt_tip {
        let tip = tr4(
            app.locale,
            "WT防跳焦提示: F11全屏或 Ctrl+Shift+P→Focus Mode 隐藏顶栏；如开 Steam 请关桌面手柄布局",
            "WT防跳焦提示: F11全螢幕或 Ctrl+Shift+P→Focus Mode 隱藏頂欄；如開 Steam 請關桌面手把配置",
            "WT Pad Tip: F11 or Ctrl+Shift+P->Focus Mode hides tab bar; disable Steam Desktop Pad",
            "WTパッド対策: F11全画面/Focus Mode でタブ非表示；Steamデスクトップ配置もOFF推奨",
        );
        frame.buffer_mut().set_string(
            sections[1].x,
            sections[1].y,
            truncate_ellipsis(tip, sections[1].width as usize),
            Style::default().fg(th.warning),
        );
    }

    // Scrollable settings list (Display & Language + Controls & Gamepad)
    let list_area = sections[2];
    let visible = list_area.height as usize;
    let cursor = app.controls_cursor.min(CONTROLS_MODAL_ROWS - 1);
    let scroll = if cursor >= visible && visible > 0 {
        cursor + 1 - visible
    } else {
        0
    };

    for slot in 0..visible {
        let row_idx = scroll + slot;
        if row_idx >= CONTROLS_MODAL_ROWS {
            break;
        }
        let y_pos = list_area.y + slot as u16;
        app.hit_map
            .controls_modal_rows
            .push((row_idx, Rect::new(list_area.x, y_pos, list_area.width, 1)));
        let selected = !app.controls_focus_bar && row_idx == cursor;
        let mark = if selected { "▸ " } else { "  " };

        let (section_tag, label, value_text, accent) = match row_idx {
            CONTROLS_MODAL_LOCALE_ROW => (
                tr4(app.locale, "[显示]", "[顯示]", "[DSP]", "[表示]"),
                if glyphs.is_gamepad() {
                    tr4(app.locale, "界面语言", "介面語言", "Language", "表示言語").to_string()
                } else {
                    tr4(
                        app.locale,
                        "界面语言 [L]",
                        "介面語言 [L]",
                        "Language [L]",
                        "表示言語 [L]",
                    )
                    .to_string()
                },
                format!("< {} >", app.locale.label()),
                th.accent_alt,
            ),
            CONTROLS_MODAL_THEME_ROW => (
                tr4(app.locale, "[显示]", "[顯示]", "[DSP]", "[表示]"),
                if glyphs.is_gamepad() {
                    tr4(
                        app.locale,
                        "终端配色主题",
                        "終端配色主題",
                        "Color Theme",
                        "カラーテーマ",
                    )
                    .to_string()
                } else {
                    tr4(
                        app.locale,
                        "终端配色主题 [T]",
                        "終端配色主題 [T]",
                        "Color Theme [T]",
                        "カラーテーマ [T]",
                    )
                    .to_string()
                },
                format!("< {} >", app.theme.label(app.locale)),
                th.accent,
            ),
            CONTROLS_MODAL_GRAPHICS_ROW => (
                tr4(app.locale, "[显示]", "[顯示]", "[DSP]", "[表示]"),
                if glyphs.is_gamepad() {
                    tr4(
                        app.locale,
                        "图形渲染模式",
                        "圖形渲染模式",
                        "Graphics Mode",
                        "描画モード",
                    )
                    .to_string()
                } else {
                    tr4(
                        app.locale,
                        "图形渲染模式 [M]",
                        "圖形渲染模式 [M]",
                        "Graphics Mode [M]",
                        "描画モード [M]",
                    )
                    .to_string()
                },
                format!("< {} >", app.graphics.label()),
                th.p1,
            ),
            CONTROLS_MODAL_BACKDROP_ROW => (
                tr4(app.locale, "[显示]", "[顯示]", "[DSP]", "[表示]"),
                if glyphs.is_gamepad() {
                    tr4(
                        app.locale,
                        "立绘衬底背景",
                        "立繪襯底背景",
                        "Sprite Backdrop",
                        "立絵背景",
                    )
                    .to_string()
                } else {
                    tr4(
                        app.locale,
                        "立绘衬底背景 [B]",
                        "立繪襯底背景 [B]",
                        "Sprite Backdrop [B]",
                        "立絵背景 [B]",
                    )
                    .to_string()
                },
                format!("< {} >", app.backdrop.label()),
                th.p1,
            ),
            CONTROLS_MODAL_ANIM_ROW => (
                tr4(app.locale, "[演出]", "[演出]", "[FX]", "[演出]"),
                tr4(
                    app.locale,
                    "对局演出速度",
                    "對局演出速度",
                    "Animation Speed",
                    "演出スピード",
                )
                .to_string(),
                format!("< {} >", app.controls.anim_speed.label(app.locale)),
                th.border_focus,
            ),
            CONTROLS_MODAL_PROMPT_ROW => (
                tr4(app.locale, "[手柄]", "[手把]", "[PAD]", "[PAD]"),
                tr4(
                    app.locale,
                    "手柄提示风格",
                    "手把提示風格",
                    "Gamepad Prompts",
                    "パッド表記",
                )
                .to_string(),
                format!("< {} >", app.controls.prompt_style.label(app.locale)),
                th.accent_alt,
            ),
            CONTROLS_MODAL_SWAP_ROW => (
                tr4(app.locale, "[手柄]", "[手把]", "[PAD]", "[PAD]"),
                tr4(
                    app.locale,
                    "确认/取消互换",
                    "確認/取消互換",
                    "Swap Confirm/Cancel",
                    "決定/キャンセル入替",
                )
                .to_string(),
                if app.controls.swap_confirm_cancel {
                    tr4(
                        app.locale,
                        "< 开启 (B/○ 确认) >",
                        "< 開啟 (B/○ 確認) >",
                        "< ON (East Confirm) >",
                        "< ON (○/A 決定) >",
                    )
                    .to_string()
                } else {
                    tr4(
                        app.locale,
                        "< 关闭 (A/× 确认) >",
                        "< 關閉 (A/× 確認) >",
                        "< OFF (South Confirm) >",
                        "< OFF (×/B 決定) >",
                    )
                    .to_string()
                },
                if app.controls.swap_confirm_cancel {
                    th.positive
                } else {
                    th.text_muted
                },
            ),
            CONTROLS_MODAL_PASS_CONFIRM_ROW => (
                tr4(app.locale, "[对局]", "[對局]", "[GAME]", "[対戦]"),
                tr4(
                    app.locale,
                    "PASS 防误触",
                    "PASS 防誤觸",
                    "PASS Confirmation",
                    "PASS 誤操作防止",
                )
                .to_string(),
                if app.controls.pass_confirm_enabled {
                    tr4(
                        app.locale,
                        "< 二次确认 >",
                        "< 二次確認 >",
                        "< Confirm Modal >",
                        "< 二段階確認 >",
                    )
                    .to_string()
                } else {
                    tr4(
                        app.locale,
                        "< 一键直过 >",
                        "< 一鍵直過 >",
                        "< Instant Pass >",
                        "< 即時パス >",
                    )
                    .to_string()
                },
                if app.controls.pass_confirm_enabled {
                    th.positive
                } else {
                    th.warning
                },
            ),
            n => {
                let act = RebindableAction::ALL[n - CONTROLS_MODAL_REBIND_START];
                let kb = app.controls.primary_key_label(act);
                let gp = app.controls.gamepad_label(act, app.gamepad_detected_style);
                let capturing = matches!(
                    app.controls_capture,
                    ControlsCaptureMode::WaitingInput(a) if a == act
                );
                let val = if capturing {
                    tr4(
                        app.locale,
                        "[请按新键盘键或手柄键... Esc取消]",
                        "[請按新鍵盤鍵或手把鍵... Esc取消]",
                        "[Press new key or pad btn... Esc]",
                        "[新しいキー/ボタン入力... Esc取消]",
                    )
                    .to_string()
                } else {
                    format!("KB:[{kb}]  PAD:[{gp}]")
                };
                (
                    tr4(app.locale, "[改键]", "[改鍵]", "[KEY]", "[設定]"),
                    act.label(app.locale).to_string(),
                    val,
                    if capturing { th.negative } else { th.text },
                )
            }
        };

        let left_w = ((list_area.width as usize) * 52 / 100).max(20);
        let left_str = truncate_ellipsis(&format!("{mark}{section_tag} {label}"), left_w);
        let style_left = if selected {
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(th.text)
        };
        let style_right = if selected {
            Style::default().fg(accent).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(accent)
        };

        frame
            .buffer_mut()
            .set_string(list_area.x, y_pos, left_str, style_left);
        let right_x = list_area.x + left_w as u16;
        let right_w = list_area.width.saturating_sub(left_w as u16) as usize;
        if right_w > 0 {
            frame.buffer_mut().set_string(
                right_x,
                y_pos,
                truncate_ellipsis(&value_text, right_w),
                style_right,
            );
        }
    }

    if capture_h > 0 {
        let cap_msg = match app.locale {
            Locale::ZhCn => format!(
                "捕获模式：按任意键盘键重绑键盘，或按手柄按键重绑手柄；{} 取消",
                glyphs.cancel()
            ),
            Locale::ZhTw => format!(
                "捕獲模式：按任意鍵盤鍵重綁鍵盤，或按手把按鍵重綁手把；{} 取消",
                glyphs.cancel()
            ),
            Locale::En => format!(
                "Capture: press any key for KB or gamepad btn for Pad; {} cancel",
                glyphs.cancel()
            ),
            Locale::Ja => format!(
                "入力待機：キーまたはパッドボタンで割当変更；{} キャンセル",
                glyphs.cancel()
            ),
        };
        draw_centered_text(
            frame.buffer_mut(),
            sections[3],
            sections[3].y,
            &cap_msg,
            Style::default()
                .fg(th.border_focus)
                .add_modifier(Modifier::BOLD),
        );
    }

    // Bottom focusable 3-button ButtonBar: [Reset Defaults] · [Career Safe Reset] · [Save & Close]
    let footer_btns = [
        ButtonSpec::new(
            tr4(
                app.locale,
                "[R] 恢复默认",
                "[R] 恢復預設",
                "[R] Reset Defaults",
                "[R] 初期化",
            ),
            th.warning,
        ),
        ButtonSpec::new(
            tr4(
                app.locale,
                "生涯安全重置",
                "生涯安全重置",
                "Reset Career",
                "キャリア初期化",
            ),
            th.negative,
        ),
        ButtonSpec::new(
            tr4(
                app.locale,
                "[Esc] 保存并关闭",
                "[Esc] 儲存並關閉",
                "[Esc] Save & Close",
                "[Esc] 保存して閉じる",
            ),
            th.positive,
        ),
    ];
    let rects = render_button_bar(
        frame,
        sections[4],
        &footer_btns,
        app.controls_btn_cursor,
        app.controls_focus_bar,
        ButtonOrientation::Horizontal,
        1,
        &th,
        &glyphs,
    );
    app.hit_map.controls_footer_btns = rects;
}

pub fn render_pause_menu_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    app.hit_map.pause_menu_rows.clear();
    let th = app.theme.palette();
    let glyphs = app.glyphs();
    let w = area.width.saturating_sub(6).min(48).max(34.min(area.width));
    let h = area
        .height
        .saturating_sub(4)
        .min(11)
        .max(9.min(area.height));
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    let modal = Rect::new(x, y, w, h);

    frame.render_widget(Clear, modal);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(th.accent))
        .title(tr4(
            app.locale,
            " 对局菜单（防误触确认） ",
            " 對局選單（防誤觸確認） ",
            " Match Menu (Confirm Exit) ",
            " 対戦メニュー（終了確認） ",
        ));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);
    if inner.height < 4 || inner.width < 18 {
        return;
    }

    let exit_label = if app.screen == ScreenMode::Carnival {
        tr4(
            app.locale,
            "返回残局选关目录",
            "返回殘局選關目錄",
            "Back to Puzzle List",
            "パズル一覧へ戻る",
        )
    } else {
        tr4(
            app.locale,
            "返回模式大厅（放弃本局）",
            "返回模式大廳（放棄本局）",
            "Return to Play Hub",
            "ハブへ戻る（降参）",
        )
    };

    let settings_lbl = match app.locale {
        Locale::ZhCn => format!("系统设置 {}", glyphs.controls()),
        Locale::ZhTw => format!("系統設定 {}", glyphs.controls()),
        Locale::En => format!("System Settings {}", glyphs.controls()),
        Locale::Ja => format!("システム設定 {}", glyphs.controls()),
    };
    let tracker_lbl = tr4(
        app.locale,
        "查看己方剩余牌库 [D]",
        "查看己方剩餘牌庫 [D]",
        "Own Deck Tracker [D]",
        "自分の残りデッキ [D]",
    );
    let pause_opts = app.pause_menu_options();
    let options: Vec<(PauseMenuOption, &str)> = pause_opts
        .iter()
        .map(|&opt| {
            let lbl = match opt {
                PauseMenuOption::Resume => tr4(
                    app.locale,
                    "继续对局",
                    "繼續對局",
                    "Resume Match",
                    "対戦を続ける",
                ),
                PauseMenuOption::DeckTracker => tracker_lbl,
                PauseMenuOption::ExpeditionDeck => super::expedition::deck_label(app.locale),
                PauseMenuOption::Restart => tr4(
                    app.locale,
                    "重新开局",
                    "重新開局",
                    "Restart Match",
                    "最初からやり直す",
                ),
                PauseMenuOption::Controls => settings_lbl.as_str(),
                PauseMenuOption::ReturnToMenu => exit_label,
            };
            (opt, lbl)
        })
        .collect();

    for (idx, (_, lbl)) in options.iter().enumerate() {
        let row_y = inner.y + idx as u16;
        if row_y >= inner.y + inner.height.saturating_sub(1) {
            break;
        }
        let row_rect = Rect::new(inner.x, row_y, inner.width, 1);
        app.hit_map.pause_menu_rows.push((idx, row_rect));
        let selected = idx == app.pause_menu_cursor;
        let text = if selected {
            format!("▸ {lbl}")
        } else {
            format!("  {lbl}")
        };
        let style = if selected {
            Style::default().fg(th.accent).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(th.text)
        };
        draw_centered_text(frame.buffer_mut(), row_rect, row_y, &text, style);
    }
    if inner.height >= 2 {
        let pause_hint = match app.locale {
            Locale::ZhCn => format!(
                "{}选择  {}确认  {}继续对局",
                glyphs.dir_ud(),
                glyphs.confirm(),
                glyphs.cancel()
            ),
            Locale::ZhTw => format!(
                "{}選擇  {}確認  {}繼續對局",
                glyphs.dir_ud(),
                glyphs.confirm(),
                glyphs.cancel()
            ),
            Locale::En => format!(
                "{}Select  {}Confirm  {}Resume",
                glyphs.dir_ud(),
                glyphs.confirm(),
                glyphs.cancel()
            ),
            Locale::Ja => format!(
                "{}選択  {}決定  {}再開",
                glyphs.dir_ud(),
                glyphs.confirm(),
                glyphs.cancel()
            ),
        };
        draw_centered_text(
            frame.buffer_mut(),
            inner,
            inner.y + inner.height - 1,
            &pause_hint,
            Style::default().fg(th.text_dim),
        );
    }
}
