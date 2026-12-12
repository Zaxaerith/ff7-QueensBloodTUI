// SPDX-License-Identifier: GPL-3.0-only
//! Reusable centered wireframe overlays:
//! - In-game `[K]` Controls & Presentation Settings modal (keyboard/gamepad rebinding,
//!   gamepad prompt style Auto/Xbox/PS/Switch, Confirm<->Cancel swap, animation speed, reset)
//! - Lightweight Match Pause Menu (Resume / Restart / Controls / Return to Menu or Puzzle List)
//!   triggered when pressing Cancel in `SelectCard` to prevent accidental match exits.

use crate::app::{App, ControlsCaptureMode, PauseMenuOption, ScreenMode};
use crate::input::RebindableAction;
use crate::widgets::{draw_centered_text, tr4, truncate_ellipsis};
use qbt_core::Locale;
use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
};

/// Row index of the 6-theme selector inside `[K]` Controls & Presentation modal.
pub const CONTROLS_MODAL_THEME_ROW: usize = 3 + RebindableAction::ALL.len();

/// Total rows in `[K]` Controls & Presentation modal:
/// 0 = AnimSpeed, 1 = GamepadPromptStyle, 2 = SwapConfirmCancel,
/// 3..12 = 9 RebindableActions, 12 = Color Theme (6 retro terminal themes).
pub const CONTROLS_MODAL_ROWS: usize = CONTROLS_MODAL_THEME_ROW + 1;

pub fn render_controls_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    let th = app.theme.palette();
    let w = area.width.saturating_sub(4).min(76).max(52.min(area.width));
    let h = area
        .height
        .saturating_sub(2)
        .min(20)
        .max(15.min(area.height));
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    let modal = Rect::new(x, y, w, h);

    frame.render_widget(Clear, modal);
    let title = tr4(
        app.locale,
        " [K] 操控与演出设置 [↑/↓选择 · Enter改键/切换 · T换主题 · R恢复默认 · Esc关闭] ",
        " [K] 操控與演出設定 [↑/↓選擇 · Enter改鍵/切換 · T換主題 · R恢復預設 · Esc關閉] ",
        " [K] Controls & Presentation [Up/Dn · Enter Edit · T Theme · R Reset · Esc Close] ",
        " [K] 操作・演出設定 [↑/↓選択 · Enter変更 · Tテーマ · R初期化 · Esc閉じる] ",
    );
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .style(Style::default().bg(th.panel_bg).fg(th.text))
        .border_style(Style::default().fg(th.border_focus))
        .title(truncate_ellipsis(title, w.saturating_sub(2) as usize));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);
    if inner.height < 4 || inner.width < 24 {
        return;
    }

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
            "手柄状态: 未检测到手柄（即插即用支持 Xbox / PS4 / PS5 / Switch / HID）",
            "手把狀態: 未偵測到手把（即插即用支援 Xbox / PS4 / PS5 / Switch / HID）",
            "Controller: None detected (plug & play: Xbox / PS4 / PS5 / Switch / HID)",
            "コントローラー: 未接続（Xbox / PS4 / PS5 / Switch / HID 自動対応）",
        )
        .to_string(),
    };
    frame.buffer_mut().set_string(
        inner.x,
        inner.y,
        truncate_ellipsis(&pad_info, inner.width as usize),
        Style::default().fg(if app.gamepad_connected_name.is_some() {
            Color::LightGreen
        } else {
            Color::DarkGray
        }),
    );

    let list_y = inner.y + 1;
    let footer_h: u16 = if app.controls_capture != ControlsCaptureMode::None {
        2
    } else {
        1
    };
    let visible = inner.height.saturating_sub(1 + footer_h) as usize;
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
        let y_pos = list_y + slot as u16;
        let selected = row_idx == cursor;
        let mark = if selected { "> " } else { "  " };

        let (label, value_text, accent) = match row_idx {
            0 => (
                tr4(
                    app.locale,
                    "对局演出速度",
                    "對局演出速度",
                    "Animation Speed",
                    "演出スピード",
                )
                .to_string(),
                format!("< {} >", app.controls.anim_speed.label(app.locale)),
                Color::LightYellow,
            ),
            1 => (
                tr4(
                    app.locale,
                    "手柄提示风格",
                    "手把提示風格",
                    "Gamepad Prompts",
                    "ボタン表記",
                )
                .to_string(),
                format!("< {} >", app.controls.prompt_style.label(app.locale)),
                Color::LightCyan,
            ),
            2 => (
                tr4(
                    app.locale,
                    "手柄确认/取消互换 (A↔B / ×↔○)",
                    "手把確認/取消互換 (A↔B / ×↔○)",
                    "Swap Confirm/Cancel (A<->B)",
                    "決定/キャンセル入替 (A↔B / ×↔○)",
                )
                .to_string(),
                if app.controls.swap_confirm_cancel {
                    tr4(app.locale, "< 开启 ON >", "< 開啟 ON >", "< ON >", "< ON >").to_string()
                } else {
                    tr4(
                        app.locale,
                        "< 关闭 OFF >",
                        "< 關閉 OFF >",
                        "< OFF >",
                        "< OFF >",
                    )
                    .to_string()
                },
                if app.controls.swap_confirm_cancel {
                    Color::LightGreen
                } else {
                    Color::Gray
                },
            ),
            n if n == CONTROLS_MODAL_THEME_ROW => (
                tr4(
                    app.locale,
                    "终端配色主题 [T]",
                    "終端配色主題 [T]",
                    "Color Theme [T]",
                    "カラーテーマ [T]",
                )
                .to_string(),
                format!("< {} >", app.theme.label(app.locale)),
                th.accent,
            ),
            n => {
                let act = RebindableAction::ALL[n - 3];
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
                    act.label(app.locale).to_string(),
                    val,
                    if capturing { th.negative } else { th.text },
                )
            }
        };

        let left_w = (inner.width / 2).max(16) as usize;
        let left_str = truncate_ellipsis(&format!("{mark}{label}"), left_w);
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
            .set_string(inner.x, y_pos, left_str, style_left);
        let right_x = inner.x + left_w as u16;
        let right_w = inner.width.saturating_sub(left_w as u16) as usize;
        if right_w > 0 {
            frame.buffer_mut().set_string(
                right_x,
                y_pos,
                truncate_ellipsis(&value_text, right_w),
                style_right,
            );
        }
    }

    let foot_y = inner.y + inner.height - footer_h;
    if app.controls_capture != ControlsCaptureMode::None {
        draw_centered_text(
            frame.buffer_mut(),
            inner,
            foot_y,
            tr4(
                app.locale,
                "捕获模式：按任意键盘按键重绑键盘，或按手柄按键重绑手柄；[Esc] 取消",
                "捕獲模式：按任意鍵盤按鍵重綁鍵盤，或按手把按鍵重綁手把；[Esc] 取消",
                "Capture: press any key for KB or any gamepad btn for Pad; [Esc] cancel",
                "入力待機：キーまたはパッドボタンを押して割当変更；[Esc] キャンセル",
            ),
            Style::default()
                .fg(Color::LightYellow)
                .add_modifier(Modifier::BOLD),
        );
    }
    draw_centered_text(
        frame.buffer_mut(),
        inner,
        inner.y + inner.height - 1,
        tr4(
            app.locale,
            "[Enter/←/→] 修改/重绑  ·  [T] 切主题  ·  [R] 恢复默认  ·  [Esc/K] 保存并关闭",
            "[Enter/←/→] 修改/重綁  ·  [T] 切主題  ·  [R] 恢復預設  ·  [Esc/K] 儲存並關閉",
            "[Enter/Lt/Rt] Edit  ·  [T] Theme  ·  [R] Reset  ·  [Esc/K] Save & Close",
            "[Enter/←/→] 変更  ·  [T] テーマ  ·  [R] 初期化  ·  [Esc/K] 保存して閉じる",
        ),
        Style::default().fg(th.text_dim),
    );
}

pub fn render_pause_menu_modal(frame: &mut Frame, app: &App, area: Rect) {
    let th = app.theme.palette();
    let w = area.width.saturating_sub(6).min(48).max(34.min(area.width));
    let h = area
        .height
        .saturating_sub(4)
        .min(10)
        .max(8.min(area.height));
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
            "返回主菜单（放弃本局）",
            "返回主選單（放棄本局）",
            "Return to Main Menu",
            "ロビーへ戻る（降参）",
        )
    };

    let options = [
        (
            PauseMenuOption::Resume,
            tr4(
                app.locale,
                "继续对局",
                "繼續對局",
                "Resume Match",
                "対戦を続ける",
            ),
        ),
        (
            PauseMenuOption::Restart,
            tr4(
                app.locale,
                "重新开局",
                "重新開局",
                "Restart Match",
                "最初からやり直す",
            ),
        ),
        (
            PauseMenuOption::Controls,
            tr4(
                app.locale,
                "操控与演出设置 [K]",
                "操控與演出設定 [K]",
                "Controls & Presentation [K]",
                "操作・演出設定 [K]",
            ),
        ),
        (PauseMenuOption::ReturnToMenu, exit_label),
    ];

    let mut lines = Vec::with_capacity(options.len() + 2);
    for (idx, (_, lbl)) in options.iter().enumerate() {
        let selected = idx == app.pause_menu_cursor;
        let prefix = if selected { "> " } else { "  " };
        let style = if selected {
            Style::default()
                .fg(Color::LightYellow)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::White)
        };
        lines.push(Line::from(Span::styled(format!("{prefix}{lbl}"), style)));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        tr4(
            app.locale,
            "[↑/↓]选择  [Enter]确认  [Esc]继续对局",
            "[↑/↓]選擇  [Enter]確認  [Esc]繼續對局",
            "[Up/Dn]Select  [Enter]Confirm  [Esc]Resume",
            "[↑/↓]選択  [Enter]決定  [Esc]再開",
        ),
        Style::default().fg(Color::DarkGray),
    )));

    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        inner,
    );
}
