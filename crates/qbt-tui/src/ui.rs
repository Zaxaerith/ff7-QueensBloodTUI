// SPDX-License-Identifier: GPL-3.0-only
//! Top-level TUI entry point, small-window guard, bilingual status bar, and M2 TestBackend test suite.

use crate::app::{App, PlayInputState, ScreenMode};
use crate::screens::{
    carnival::{CarnivalView, render_carnival},
    codex::render_codex,
    controls_modal::{render_controls_modal, render_pause_menu_modal},
    daily::render_daily,
    draft::render_draft,
    gallery::render_gallery,
    gold_saucer::render_gold_saucer,
    honor::render_honor,
    menu::{render_deck_picker_modal, render_menu},
    replay::render_replay,
    tabletop::{render_pass_confirm_modal, render_tabletop},
    title::render_title,
    tour::render_tour,
    tournament::render_tournament,
    tutorial::{TutorialView, render_tutorial},
    workshop::render_workshop,
};
use crate::widgets::{tr4, truncate_ellipsis};
use qbt_core::{Locale, Phase};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
};
use unicode_width::UnicodeWidthStr;

pub fn render(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    let th = app.theme.palette();
    if th.bg != Color::Reset {
        frame.render_widget(
            Block::default().style(Style::default().bg(th.bg).fg(th.text)),
            area,
        );
    }
    if area.width < 76 || area.height < 22 {
        let msg = Paragraph::new(vec![
            Line::from("Queen's Blood TUI (QBT)"),
            Line::from(format!(
                "{}: {}×{} (min 80×24)",
                tr4(
                    app.locale,
                    "当前终端尺寸",
                    "目前終端尺寸",
                    "Terminal size",
                    "現在の端末サイズ"
                ),
                area.width,
                area.height
            )),
            Line::from(tr4(
                app.locale,
                "请适当拉大 Windows Terminal 窗口或缩小字体。按 [Q] 退出。",
                "請適當拉大 Windows Terminal 視窗或縮小字體。按 [Q] 退出。",
                "Please enlarge your terminal window. Press [Q] to quit.",
                "端末ウィンドウを広げるかフォントを縮小してください。[Q] で終了。",
            )),
        ])
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(th.border))
                .style(Style::default().bg(th.panel_bg).fg(th.text))
                .title(tr4(
                    app.locale,
                    " 窗口过小 ",
                    " 視窗過小 ",
                    " Window Too Small ",
                    " ウィンドウが小さすぎます ",
                )),
        )
        .wrap(Wrap { trim: true });
        frame.render_widget(msg, area);
        return;
    }

    match app.screen {
        ScreenMode::Title => render_title(frame, app, area),
        ScreenMode::Menu => render_menu(frame, app, area),
        ScreenMode::Tabletop => render_tabletop(frame, app, area),
        ScreenMode::Gallery => render_gallery(frame, app, area),
        ScreenMode::Codex => render_codex(frame, app, area),
        ScreenMode::Replay => render_replay(frame, app, area),
        ScreenMode::Carnival => render_carnival(frame, app, area),
        ScreenMode::Tour => render_tour(frame, app, area),
        ScreenMode::Tournament => render_tournament(frame, app, area),
        ScreenMode::GoldSaucer => render_gold_saucer(frame, app, area),
        ScreenMode::Honor => render_honor(frame, app, area),
        ScreenMode::Daily => render_daily(frame, app, area),
        ScreenMode::Expedition => crate::screens::expedition::render(frame, app, area),
        ScreenMode::Draft => render_draft(frame, app, area),
        ScreenMode::Workshop => render_workshop(frame, app, area),
        ScreenMode::Tutorial => render_tutorial(frame, app, area),
    }

    if app.deck_picker_open {
        render_deck_picker_modal(frame, app, area);
    }
    if app.pause_menu_open {
        render_pause_menu_modal(frame, app, area);
    }
    if app.pass_confirm_open {
        render_pass_confirm_modal(frame, app, area);
    }
    if app.pack_opening.is_some() {
        crate::widgets::pack_opening::render_pack_opening_modal(frame, app, area);
    }
    if app.controls_open {
        render_controls_modal(frame, app, area);
    }
}

pub fn render_status_bar(frame: &mut Frame, app: &App, area: Rect) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let g = app.glyphs();
    let gp = g.is_gamepad();
    let loc = app.locale;
    let wide = area.width >= 112;

    let hotkeys: String = match app.screen {
        ScreenMode::Title => {
            if gp {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}选择 {}进入 {}设置",
                        g.dir_ud(),
                        g.confirm(),
                        g.controls()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}選擇 {}進入 {}設定",
                        g.dir_ud(),
                        g.confirm(),
                        g.controls()
                    ),
                    Locale::En => format!(
                        " │ {}Select {}Open {}Settings",
                        g.dir_ud(),
                        g.confirm(),
                        g.controls()
                    ),
                    Locale::Ja => format!(
                        " │ {}選択 {}決定 {}設定",
                        g.dir_ud(),
                        g.confirm(),
                        g.controls()
                    ),
                }
            } else if wide {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}选择 {}进入 [L]切换语言 {}系统设置 [Q]退出",
                        g.dir_ud(),
                        g.confirm(),
                        g.controls()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}選擇 {}進入 [L]切換語言 {}系統設定 [Q]退出",
                        g.dir_ud(),
                        g.confirm(),
                        g.controls()
                    ),
                    Locale::En => format!(
                        " │ {}Select {}Open [L]Language {}Settings [Q]Quit",
                        g.dir_ud(),
                        g.confirm(),
                        g.controls()
                    ),
                    Locale::Ja => format!(
                        " │ {}選択 {}決定 [L]言語切替 {}設定 [Q]終了",
                        g.dir_ud(),
                        g.confirm(),
                        g.controls()
                    ),
                }
            } else {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}选 {}进 [L]语言 {}设置 [Q]退出",
                        g.dir_ud(),
                        g.confirm(),
                        g.controls()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}選 {}進 [L]語言 {}設定 [Q]退出",
                        g.dir_ud(),
                        g.confirm(),
                        g.controls()
                    ),
                    Locale::En => format!(
                        " │ {}Move {}Go [L]Lang {}Set [Q]Quit",
                        g.dir_ud(),
                        g.confirm(),
                        g.controls()
                    ),
                    Locale::Ja => format!(
                        " │ {}選択 {}決定 [L]言語 {}設定 [Q]終了",
                        g.dir_ud(),
                        g.confirm(),
                        g.controls()
                    ),
                }
            }
        }
        ScreenMode::Menu => {
            if gp {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}分类 {}模式 {}进入 {}底栏 {}设置 {}标题",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.confirm(),
                        g.focus_bar_key(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}分類 {}模式 {}進入 {}底欄 {}設定 {}標題",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.confirm(),
                        g.focus_bar_key(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Tab {}Mode {}Open {}Bar {}Set {}Title",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.confirm(),
                        g.focus_bar_key(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}分類 {}選択 {}決定 {}操作 {}設定 {}戻る",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.confirm(),
                        g.focus_bar_key(),
                        g.controls(),
                        g.cancel()
                    ),
                }
            } else if wide {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}分类 {}模式 {}底栏 [T]主题 [D]换牌组 {}进入 {}标题",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}分類 {}模式 {}底欄 [T]主題 [D]換牌組 {}進入 {}標題",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Tab {}Mode {}Bar [T]Theme [D]Deck {}Open {}Title",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}分類 {}選択 {}操作 [T]テーマ [D]デッキ {}決定 {}戻る",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                }
            } else {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}类 {}选 {}底栏 [T]主题 {}进 {}标题",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}類 {}選 {}底欄 [T]主題 {}進 {}標題",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Tab {}Pick {}Bar [T]Theme {}Go {}Title",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}分類 {}選 {}欄 [T]テーマ {}決 {}戻る",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                }
            }
        }
        ScreenMode::Codex => {
            if gp {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}选卡 {}切焦 {}筛选 {}加减 {}切池 {}返回",
                        g.dir_ud(),
                        g.dir_lr(),
                        g.prev_next_tab(),
                        g.confirm(),
                        g.inspect(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}選卡 {}切焦 {}篩選 {}加減 {}切池 {}返回",
                        g.dir_ud(),
                        g.dir_lr(),
                        g.prev_next_tab(),
                        g.confirm(),
                        g.inspect(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Card {}Focus {}Filter {}Edit {}Pool {}Back",
                        g.dir_ud(),
                        g.dir_lr(),
                        g.prev_next_tab(),
                        g.confirm(),
                        g.inspect(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}選択 {}移動 {}絞込 {}編集 {}切替 {}戻る",
                        g.dir_ud(),
                        g.dir_lr(),
                        g.prev_next_tab(),
                        g.confirm(),
                        g.inspect(),
                        g.cancel()
                    ),
                }
            } else if wide {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}生涯↔自由 [G]鉴赏 [Y]流派 {}切焦 [1-8]槽 [/]搜 [+/-]编组 {}返回",
                        g.inspect(),
                        g.dir_lr(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}生涯↔自由 [G]鑑賞 [Y]流派 {}切焦 [1-8]槽 [/]搜 [+/-]編組 {}返回",
                        g.inspect(),
                        g.dir_lr(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Pool [G]Gal [Y]Synergy {}Focus [1-8]Slot [/]Find [+/-]Edit {}Back",
                        g.inspect(),
                        g.dir_lr(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}切替 [G]鑑賞 [Y]軸 {}移動 [1-8]枠 [/]検索 [+/-]編集 {}戻る",
                        g.inspect(),
                        g.dir_lr(),
                        g.cancel()
                    ),
                }
            } else {
                match loc {
                    Locale::ZhCn => format!(
                        " │ [G]鉴赏 {}卡池 [/]搜 [+/-]编组 {}返回",
                        g.inspect(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ [G]鑑賞 {}卡池 [/]搜 [+/-]編組 {}返回",
                        g.inspect(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ [G]Gallery {}Pool [/]Find [+/-]Edit {}Back",
                        g.inspect(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ [G]鑑賞 {}切替 [/]検索 [+/-]編集 {}戻る",
                        g.inspect(),
                        g.cancel()
                    ),
                }
            }
        }
        ScreenMode::Carnival => match app.carnival_view {
            CarnivalView::Select => {
                if gp {
                    match loc {
                        Locale::ZhCn => format!(
                            " │ {}选关 {}章节 {}底栏 {}挑战 {}设置 {}返回",
                            g.dir_ud(),
                            g.prev_next_tab(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                        Locale::ZhTw => format!(
                            " │ {}選關 {}章節 {}底欄 {}挑戰 {}設定 {}返回",
                            g.dir_ud(),
                            g.prev_next_tab(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                        Locale::En => format!(
                            " │ {}Puzzle {}Ch {}Bar {}Play {}Set {}Back",
                            g.dir_ud(),
                            g.prev_next_tab(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                        Locale::Ja => format!(
                            " │ {}選択 {}章 {}操作 {}挑戦 {}設定 {}戻る",
                            g.dir_ud(),
                            g.prev_next_tab(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                    }
                } else {
                    match loc {
                        Locale::ZhCn => format!(
                            " │ {}选关 {}底栏 [F]章节 {}挑战 [I]导入QBP1 {}设置 {}返回",
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                        Locale::ZhTw => format!(
                            " │ {}選關 {}底欄 [F]章節 {}挑戰 [I]匯入QBP1 {}設定 {}返回",
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                        Locale::En => format!(
                            " │ {}Select {}Bar [F]Ch {}Play [I]QBP1 {}Ctrl {}Back",
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                        Locale::Ja => format!(
                            " │ {}選択 {}操作 [F]章 {}挑戦 [I]QBP1 {}設定 {}戻る",
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                    }
                }
            }
            CarnivalView::Play => {
                let done = app.carnival_play.as_ref().is_some_and(|p| {
                    p.session.snapshot_with_catalog(app.catalog).phase != Phase::Playing
                });
                if done {
                    if gp {
                        match loc {
                            Locale::ZhCn => format!(
                                " │ {}按钮 {}确认 {}设置 {}返回",
                                g.dir_lr(),
                                g.confirm(),
                                g.controls(),
                                g.cancel()
                            ),
                            Locale::ZhTw => format!(
                                " │ {}按鈕 {}確認 {}設定 {}返回",
                                g.dir_lr(),
                                g.confirm(),
                                g.controls(),
                                g.cancel()
                            ),
                            Locale::En => format!(
                                " │ {}Button {}Confirm {}Set {}Back",
                                g.dir_lr(),
                                g.confirm(),
                                g.controls(),
                                g.cancel()
                            ),
                            Locale::Ja => format!(
                                " │ {}ボタン {}決定 {}設定 {}戻る",
                                g.dir_lr(),
                                g.confirm(),
                                g.controls(),
                                g.cancel()
                            ),
                        }
                    } else {
                        match loc {
                            Locale::ZhCn => format!(
                                " │ {}按钮 {}确认 [R]重开 [E]QBP1 {}返回",
                                g.dir_lr(),
                                g.confirm(),
                                g.cancel()
                            ),
                            Locale::ZhTw => format!(
                                " │ {}按鈕 {}確認 [R]重開 [E]QBP1 {}返回",
                                g.dir_lr(),
                                g.confirm(),
                                g.cancel()
                            ),
                            Locale::En => format!(
                                " │ {}Button {}Confirm [R]Retry [E]QBP1 {}Back",
                                g.dir_lr(),
                                g.confirm(),
                                g.cancel()
                            ),
                            Locale::Ja => format!(
                                " │ {}ボタン {}決定 [R]再挑戦 [E]QBP1 {}戻る",
                                g.dir_lr(),
                                g.confirm(),
                                g.cancel()
                            ),
                        }
                    }
                } else {
                    match app
                        .carnival_play
                        .as_ref()
                        .map(|p| p.play_state)
                        .unwrap_or(PlayInputState::SelectCard)
                    {
                        PlayInputState::SelectCard => {
                            if gp {
                                match loc {
                                    Locale::ZhCn => format!(
                                        " │ {}选牌 {}锁牌 {}检视 {}提示 {}设置 {}菜单",
                                        g.dir_lr(),
                                        g.confirm(),
                                        g.inspect(),
                                        g.pass(),
                                        g.controls(),
                                        g.cancel()
                                    ),
                                    Locale::ZhTw => format!(
                                        " │ {}選牌 {}鎖牌 {}檢視 {}提示 {}設定 {}選單",
                                        g.dir_lr(),
                                        g.confirm(),
                                        g.inspect(),
                                        g.pass(),
                                        g.controls(),
                                        g.cancel()
                                    ),
                                    Locale::En => format!(
                                        " │ {}Hand {}Lock {}Inspect {}Hint {}Set {}Menu",
                                        g.dir_lr(),
                                        g.confirm(),
                                        g.inspect(),
                                        g.pass(),
                                        g.controls(),
                                        g.cancel()
                                    ),
                                    Locale::Ja => format!(
                                        " │ {}手札 {}選択 {}確認 {}ヒント {}設定 {}メニュー",
                                        g.dir_lr(),
                                        g.confirm(),
                                        g.inspect(),
                                        g.pass(),
                                        g.controls(),
                                        g.cancel()
                                    ),
                                }
                            } else {
                                match loc {
                                    Locale::ZhCn => format!(
                                        " │ {}选牌 {}锁牌 {}检视 [H]提示 [R]重开 [E]QBP1 {}设置",
                                        g.dir_lr(),
                                        g.confirm_or_slots(7),
                                        g.inspect(),
                                        g.controls()
                                    ),
                                    Locale::ZhTw => format!(
                                        " │ {}選牌 {}鎖牌 {}檢視 [H]提示 [R]重開 [E]QBP1 {}設定",
                                        g.dir_lr(),
                                        g.confirm_or_slots(7),
                                        g.inspect(),
                                        g.controls()
                                    ),
                                    Locale::En => format!(
                                        " │ {}Hand {}Lock {}Insp [H]Hint [R]Retry [E]QBP1 {}Ctrl",
                                        g.dir_lr(),
                                        g.confirm_or_slots(7),
                                        g.inspect(),
                                        g.controls()
                                    ),
                                    Locale::Ja => format!(
                                        " │ {}手札 {}選択 {}確認 [H]ヒント [R]再挑戦 [E]QBP1 {}設定",
                                        g.dir_lr(),
                                        g.confirm_or_slots(7),
                                        g.inspect(),
                                        g.controls()
                                    ),
                                }
                            }
                        }
                        PlayInputState::PlaceCard => {
                            if gp {
                                match loc {
                                    Locale::ZhCn => format!(
                                        " │ {}选格 {}落牌 {}退回选牌 {}设置",
                                        g.dir_all(),
                                        g.confirm(),
                                        g.cancel(),
                                        g.controls()
                                    ),
                                    Locale::ZhTw => format!(
                                        " │ {}選格 {}落牌 {}退回選牌 {}設定",
                                        g.dir_all(),
                                        g.confirm(),
                                        g.cancel(),
                                        g.controls()
                                    ),
                                    Locale::En => format!(
                                        " │ {}Aim {}Play {}Back {}Set",
                                        g.dir_all(),
                                        g.confirm(),
                                        g.cancel(),
                                        g.controls()
                                    ),
                                    Locale::Ja => format!(
                                        " │ {}位置 {}配置 {}戻る {}設定",
                                        g.dir_all(),
                                        g.confirm(),
                                        g.cancel(),
                                        g.controls()
                                    ),
                                }
                            } else {
                                match loc {
                                    Locale::ZhCn => format!(
                                        " │ {}棋盘选格 {}落牌 {}退回选牌 [H]提示 [R]重开 {}设置",
                                        g.dir_all(),
                                        g.confirm(),
                                        g.cancel_or_rclick(),
                                        g.controls()
                                    ),
                                    Locale::ZhTw => format!(
                                        " │ {}棋盤選格 {}落牌 {}退回選牌 [H]提示 [R]重開 {}設定",
                                        g.dir_all(),
                                        g.confirm(),
                                        g.cancel_or_rclick(),
                                        g.controls()
                                    ),
                                    Locale::En => format!(
                                        " │ {}Aim {}Play {}Back [H]Hint [R]Retry {}Ctrl",
                                        g.dir_all(),
                                        g.confirm(),
                                        g.cancel_or_rclick(),
                                        g.controls()
                                    ),
                                    Locale::Ja => format!(
                                        " │ {}位置 {}配置 {}戻る [H]ヒント [R]再挑戦 {}設定",
                                        g.dir_all(),
                                        g.confirm(),
                                        g.cancel_or_rclick(),
                                        g.controls()
                                    ),
                                }
                            }
                        }
                        PlayInputState::InspectBoard => match loc {
                            Locale::ZhCn => format!(
                                " │ {}查看卡牌 {}/{}返回选牌 {}设置",
                                g.dir_all(),
                                g.cancel(),
                                g.inspect(),
                                g.controls()
                            ),
                            Locale::ZhTw => format!(
                                " │ {}檢視卡牌 {}/{}返回選牌 {}設定",
                                g.dir_all(),
                                g.cancel(),
                                g.inspect(),
                                g.controls()
                            ),
                            Locale::En => format!(
                                " │ {}Inspect {}/{}Return {}Set",
                                g.dir_all(),
                                g.cancel(),
                                g.inspect(),
                                g.controls()
                            ),
                            Locale::Ja => format!(
                                " │ {}詳細確認 {}/{}戻る {}設定",
                                g.dir_all(),
                                g.cancel(),
                                g.inspect(),
                                g.controls()
                            ),
                        },
                    }
                }
            }
        },
        ScreenMode::Tour => match app.tour_view {
            crate::app::TourViewMode::WorldMap => {
                if gp {
                    match loc {
                        Locale::ZhCn => format!(
                            " │ {}寻点 {}顺序 {}底栏 {}进入 {}设置 {}返回",
                            g.dir_all(),
                            g.prev_next_tab(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                        Locale::ZhTw => format!(
                            " │ {}尋點 {}順序 {}底欄 {}進入 {}設定 {}返回",
                            g.dir_all(),
                            g.prev_next_tab(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                        Locale::En => format!(
                            " │ {}Aim {}Seq {}Bar {}Open {}Set {}Back",
                            g.dir_all(),
                            g.prev_next_tab(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                        Locale::Ja => format!(
                            " │ {}移動 {}順 {}操作 {}進入 {}設定 {}戻る",
                            g.dir_all(),
                            g.prev_next_tab(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                    }
                } else if wide {
                    match loc {
                        Locale::ZhCn => format!(
                            " │ {}寻点 {}底栏 [J]投影 [M]列表 {}进入 {}返回",
                            g.dir_all(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.cancel()
                        ),
                        Locale::ZhTw => format!(
                            " │ {}尋點 {}底欄 [J]投影 [M]列表 {}進入 {}返回",
                            g.dir_all(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.cancel()
                        ),
                        Locale::En => format!(
                            " │ {}Move {}Bar [J]Proj [M]List {}Open {}Back",
                            g.dir_all(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.cancel()
                        ),
                        Locale::Ja => format!(
                            " │ {}移動 {}操作 [J]投影 [M]一覧 {}進入 {}戻る",
                            g.dir_all(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.cancel()
                        ),
                    }
                } else {
                    match loc {
                        Locale::ZhCn => {
                            format!(" │ [J]投影 [M]列表 {}进 {}返回", g.confirm(), g.cancel())
                        }
                        Locale::ZhTw => {
                            format!(" │ [J]投影 [M]列表 {}進 {}返回", g.confirm(), g.cancel())
                        }
                        Locale::En => {
                            format!(" │ [J]Proj [M]List {}Go {}Back", g.confirm(), g.cancel())
                        }
                        Locale::Ja => {
                            format!(" │ [J]投影 [M]一覧 {}決 {}戻る", g.confirm(), g.cancel())
                        }
                    }
                }
            }
            crate::app::TourViewMode::RegionDossier => {
                if gp {
                    match loc {
                        Locale::ZhCn => format!(
                            " │ {}区域 {}对手 {}底栏 {}迎战 {}设置 {}地图",
                            g.prev_next_tab(),
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                        Locale::ZhTw => format!(
                            " │ {}區域 {}對手 {}底欄 {}迎戰 {}設定 {}地圖",
                            g.prev_next_tab(),
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                        Locale::En => format!(
                            " │ {}Region {}NPC {}Bar {}Battle {}Set {}Map",
                            g.prev_next_tab(),
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                        Locale::Ja => format!(
                            " │ {}エリア {}相手 {}操作 {}対戦 {}設定 {}地図",
                            g.prev_next_tab(),
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                    }
                } else if wide {
                    match loc {
                        Locale::ZhCn => format!(
                            " │ {}区域 {}对手 {}底栏 [M]地图 [D]牌组 [A]难度 {}迎战 {}地图",
                            g.prev_next_tab(),
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.cancel()
                        ),
                        Locale::ZhTw => format!(
                            " │ {}區域 {}對手 {}底欄 [M]地圖 [D]牌組 [A]難度 {}迎戰 {}地圖",
                            g.prev_next_tab(),
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.cancel()
                        ),
                        Locale::En => format!(
                            " │ {}Region {}NPC {}Bar [M]Map [D]Deck [A]Diff {}Battle {}Map",
                            g.prev_next_tab(),
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.cancel()
                        ),
                        Locale::Ja => format!(
                            " │ {}エリア {}相手 {}操作 [M]地図 [D]デッキ [A]難度 {}対戦 {}地図",
                            g.prev_next_tab(),
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.cancel()
                        ),
                    }
                } else {
                    match loc {
                        Locale::ZhCn => format!(
                            " │ {}区 {}选 [M]地图 {}战 {}地图",
                            g.prev_next_tab(),
                            g.dir_ud(),
                            g.confirm(),
                            g.cancel()
                        ),
                        Locale::ZhTw => format!(
                            " │ {}區 {}選 [M]地圖 {}戰 {}地圖",
                            g.prev_next_tab(),
                            g.dir_ud(),
                            g.confirm(),
                            g.cancel()
                        ),
                        Locale::En => format!(
                            " │ {}Reg {}Pick [M]Map {}Go {}Map",
                            g.prev_next_tab(),
                            g.dir_ud(),
                            g.confirm(),
                            g.cancel()
                        ),
                        Locale::Ja => format!(
                            " │ {}区 {}選 [M]地図 {}戦 {}地図",
                            g.prev_next_tab(),
                            g.dir_ud(),
                            g.confirm(),
                            g.cancel()
                        ),
                    }
                }
            }
        },
        ScreenMode::Tournament => {
            if gp {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}轮次 {}底栏 {}开始/继续 {}设置 {}返回",
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}輪次 {}底欄 {}開始/繼續 {}設定 {}返回",
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Round {}Bar {}Play/Next {}Set {}Back",
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}回戦 {}操作 {}開始/次戦 {}設定 {}戻る",
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                }
            } else {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}轮次 {}底栏 {}开始/晋级 [D]牌组 [X]清档 {}返回",
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}輪次 {}底欄 {}開始/晉級 [D]牌組 [X]清檔 {}返回",
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Round {}Bar {}Play/Next [D]Deck [X]Reset {}Back",
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}回戦 {}操作 {}開始/次戦 [D]デッキ [X]消去 {}戻る",
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                }
            }
        }
        ScreenMode::GoldSaucer => {
            if gp {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}挑战↔生存 {}选择 {}底栏 {}开战 {}设置 {}返回",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}挑戰↔生存 {}選擇 {}底欄 {}開戰 {}設定 {}返回",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Mode {}Select {}Bar {}Play {}Set {}Back",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}切替 {}選択 {}操作 {}開始 {}設定 {}戻る",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                }
            } else {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}挑战↔生存 {}选择 {}底栏 {}开战 [D]牌组 {}返回",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}挑戰↔生存 {}選擇 {}底欄 {}開戰 [D]牌組 {}返回",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Ch/Surv {}Select {}Bar {}Play [D]Deck {}Back",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}挑戦↔生存 {}選択 {}操作 {}開始 [D]デッキ {}戻る",
                        g.prev_next_tab(),
                        g.dir_ud(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                }
            }
        }
        ScreenMode::Honor => {
            if gp {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}按钮 {}确认 {}设置 {}返回",
                        g.dir_lr(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}按鈕 {}確認 {}設定 {}返回",
                        g.dir_lr(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Button {}Confirm {}Set {}Back",
                        g.dir_lr(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}ボタン {}決定 {}設定 {}戻る",
                        g.dir_lr(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                }
            } else {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}按钮 {}确认 [Shift+R]重置生涯 [L]语言 {}设置 {}返回",
                        g.dir_lr(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}按鈕 {}確認 [Shift+R]重置生涯 [L]語言 {}設定 {}返回",
                        g.dir_lr(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Button {}Confirm [Shift+R]Reset [L]Lang {}Ctrl {}Back",
                        g.dir_lr(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}ボタン {}決定 [Shift+R]初期化 [L]言語 {}設定 {}戻る",
                        g.dir_lr(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                }
            }
        }
        ScreenMode::Daily => {
            if gp {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}日期 {}底栏 {}挑战 {}设置 {}返回",
                        g.dir_lr(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}日期 {}底欄 {}挑戰 {}設定 {}返回",
                        g.dir_lr(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Date {}Bar {}Start {}Set {}Back",
                        g.dir_lr(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}日付 {}操作 {}開始 {}設定 {}戻る",
                        g.dir_lr(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                }
            } else {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}日期 {}底栏 [T]今日 [U]牌组模式 {}开战 {}返回",
                        g.dir_lr(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}日期 {}底欄 [T]今日 [U]牌組模式 {}開戰 {}返回",
                        g.dir_lr(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Date {}Bar [T]Today [U]Deck {}Start {}Back",
                        g.dir_lr(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}日付 {}操作 [T]本日 [U]デッキ {}開始 {}戻る",
                        g.dir_lr(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                }
            }
        }
        ScreenMode::Expedition => String::new(),
        ScreenMode::Draft => {
            if gp {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}三选一 {}底栏 {}确认/出战 {}设置 {}存盘返回",
                        g.dir_lr(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}三選一 {}底欄 {}確認/出戰 {}設定 {}存檔返回",
                        g.dir_lr(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Pick {}Bar {}Confirm/Play {}Set {}Save&Back",
                        g.dir_lr(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}3択 {}操作 {}決定/対戦 {}設定 {}保存戻る",
                        g.dir_lr(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                }
            } else {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}三选一 {}底栏 {}确认/出战 [X]放弃 {}存盘返回",
                        g.dir_lr(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}三選一 {}底欄 {}確認/出戰 [X]放棄 {}存檔返回",
                        g.dir_lr(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Pick {}Bar {}Confirm/Play [X]Abandon {}Save&Back",
                        g.dir_lr(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}3択 {}操作 {}決定/対戦 [X]放棄 {}保存戻る",
                        g.dir_lr(),
                        g.focus_bar_key(),
                        g.confirm(),
                        g.cancel()
                    ),
                }
            }
        }
        ScreenMode::Workshop => {
            if gp {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}移动 {}编辑 {}切区 {}设置 {}返回",
                        g.dir_all(),
                        g.confirm(),
                        g.inspect(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}移動 {}編輯 {}切區 {}設定 {}返回",
                        g.dir_all(),
                        g.confirm(),
                        g.inspect(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Move {}Edit {}Switch {}Set {}Back",
                        g.dir_all(),
                        g.confirm(),
                        g.inspect(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}移動 {}編集 {}切替 {}設定 {}戻る",
                        g.dir_all(),
                        g.confirm(),
                        g.inspect(),
                        g.controls(),
                        g.cancel()
                    ),
                }
            } else {
                match loc {
                    Locale::ZhCn => format!(
                        " │ [1-3]棋子 [P]放卡 [A]手牌 [F]阵营 [+/-]地形 [Z]撤销 [V]求解 [T]试玩 [E/I]QBP1 {}返回",
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ [1-3]棋子 [P]放卡 [A]手牌 [F]陣營 [+/-]地形 [Z]復原 [V]求解 [T]試玩 [E/I]QBP1 {}返回",
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ [1-3]Pawn [P]Card [A]Hand [F]Side [+/-]Bonus [Z]Undo [V]Solve [T]Test [E/I]QBP1 {}Back",
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ [1-3]陣地 [P]配置 [A]手札 [F]陣営 [+/-]地形 [Z]戻す [V]解析 [T]試遊 [E/I]QBP1 {}戻る",
                        g.cancel()
                    ),
                }
            }
        }
        ScreenMode::Tutorial => {
            if app.tutorial_view == TutorialView::Select {
                if gp {
                    match loc {
                        Locale::ZhCn => format!(
                            " │ {}选课 {}底栏 {}开始演练 {}设置 {}大厅",
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                        Locale::ZhTw => format!(
                            " │ {}選課 {}底欄 {}開始演練 {}設定 {}大廳",
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                        Locale::En => format!(
                            " │ {}Lesson {}Bar {}Start {}Set {}Hub",
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                        Locale::Ja => format!(
                            " │ {}課選択 {}操作 {}開始 {}設定 {}ロビー",
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.controls(),
                            g.cancel()
                        ),
                    }
                } else {
                    match loc {
                        Locale::ZhCn => format!(
                            " │ {}选课 {}底栏 {}开始演练 [1-5]直达 {}大厅",
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.cancel()
                        ),
                        Locale::ZhTw => format!(
                            " │ {}選課 {}底欄 {}開始演練 [1-5]直達 {}大廳",
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.cancel()
                        ),
                        Locale::En => format!(
                            " │ {}Lesson {}Bar {}Start [1-5]Jump {}Hub",
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.cancel()
                        ),
                        Locale::Ja => format!(
                            " │ {}課選択 {}操作 {}開始 [1-5]直行 {}ロビー",
                            g.dir_ud(),
                            g.focus_bar_key(),
                            g.confirm(),
                            g.cancel()
                        ),
                    }
                }
            } else {
                let play = app.tutorial_play.as_ref();
                if play.is_some_and(|p| p.session.is_lesson_complete()) {
                    if gp {
                        match loc {
                            Locale::ZhCn => format!(
                                " │ {}按钮 {}确认 {}设置 {}大厅",
                                g.dir_lr(),
                                g.confirm(),
                                g.controls(),
                                g.cancel()
                            ),
                            Locale::ZhTw => format!(
                                " │ {}按鈕 {}確認 {}設定 {}大廳",
                                g.dir_lr(),
                                g.confirm(),
                                g.controls(),
                                g.cancel()
                            ),
                            Locale::En => format!(
                                " │ {}Button {}Confirm {}Set {}Hub",
                                g.dir_lr(),
                                g.confirm(),
                                g.controls(),
                                g.cancel()
                            ),
                            Locale::Ja => format!(
                                " │ {}ボタン {}決定 {}設定 {}ロビー",
                                g.dir_lr(),
                                g.confirm(),
                                g.controls(),
                                g.cancel()
                            ),
                        }
                    } else {
                        match loc {
                            Locale::ZhCn => format!(
                                " │ {}按钮 {}确认 [R]重练 [1-5]切课 {}大厅",
                                g.dir_lr(),
                                g.confirm(),
                                g.cancel()
                            ),
                            Locale::ZhTw => format!(
                                " │ {}按鈕 {}確認 [R]重練 [1-5]切課 {}大廳",
                                g.dir_lr(),
                                g.confirm(),
                                g.cancel()
                            ),
                            Locale::En => format!(
                                " │ {}Button {}Confirm [R]Retry [1-5]Lesson {}Hub",
                                g.dir_lr(),
                                g.confirm(),
                                g.cancel()
                            ),
                            Locale::Ja => format!(
                                " │ {}ボタン {}決定 [R]再挑戦 [1-5]課 {}ロビー",
                                g.dir_lr(),
                                g.confirm(),
                                g.cancel()
                            ),
                        }
                    }
                } else {
                    match play
                        .map(|p| p.play_state)
                        .unwrap_or(PlayInputState::SelectCard)
                    {
                        PlayInputState::SelectCard => {
                            if gp {
                                match loc {
                                    Locale::ZhCn => format!(
                                        " │ {}选牌 {}锁牌 {}过牌 {}检视 {}设置 {}大厅",
                                        g.dir_lr(),
                                        g.confirm(),
                                        g.pass(),
                                        g.inspect(),
                                        g.controls(),
                                        g.cancel()
                                    ),
                                    Locale::ZhTw => format!(
                                        " │ {}選牌 {}鎖牌 {}過牌 {}檢視 {}設定 {}大廳",
                                        g.dir_lr(),
                                        g.confirm(),
                                        g.pass(),
                                        g.inspect(),
                                        g.controls(),
                                        g.cancel()
                                    ),
                                    Locale::En => format!(
                                        " │ {}Hand {}Lock {}Pass {}Inspect {}Set {}Hub",
                                        g.dir_lr(),
                                        g.confirm(),
                                        g.pass(),
                                        g.inspect(),
                                        g.controls(),
                                        g.cancel()
                                    ),
                                    Locale::Ja => format!(
                                        " │ {}手札 {}選択 {}パス {}確認 {}設定 {}ロビー",
                                        g.dir_lr(),
                                        g.confirm(),
                                        g.pass(),
                                        g.inspect(),
                                        g.controls(),
                                        g.cancel()
                                    ),
                                }
                            } else {
                                match loc {
                                    Locale::ZhCn => format!(
                                        " │ {}选牌 {}锁牌 {}过牌 {}检视 [R]重开 {}大厅",
                                        g.dir_lr(),
                                        g.confirm_or_slots(5),
                                        g.pass(),
                                        g.inspect(),
                                        g.cancel()
                                    ),
                                    Locale::ZhTw => format!(
                                        " │ {}選牌 {}鎖牌 {}過牌 {}檢視 [R]重開 {}大廳",
                                        g.dir_lr(),
                                        g.confirm_or_slots(5),
                                        g.pass(),
                                        g.inspect(),
                                        g.cancel()
                                    ),
                                    Locale::En => format!(
                                        " │ {}Hand {}Lock {}Pass {}Insp [R]Retry {}Hub",
                                        g.dir_lr(),
                                        g.confirm_or_slots(5),
                                        g.pass(),
                                        g.inspect(),
                                        g.cancel()
                                    ),
                                    Locale::Ja => format!(
                                        " │ {}手札 {}選択 {}パス {}確認 [R]再挑戦 {}ロビー",
                                        g.dir_lr(),
                                        g.confirm_or_slots(5),
                                        g.pass(),
                                        g.inspect(),
                                        g.cancel()
                                    ),
                                }
                            }
                        }
                        PlayInputState::PlaceCard => match loc {
                            Locale::ZhCn => format!(
                                " │ {}移至★目标格 {}落牌 {}退回选牌 {}设置",
                                g.dir_all(),
                                g.confirm(),
                                g.cancel_or_rclick(),
                                g.controls()
                            ),
                            Locale::ZhTw => format!(
                                " │ {}移至★目標格 {}落牌 {}退回選牌 {}設定",
                                g.dir_all(),
                                g.confirm(),
                                g.cancel_or_rclick(),
                                g.controls()
                            ),
                            Locale::En => format!(
                                " │ {}Aim ★Cell {}Play {}Back {}Set",
                                g.dir_all(),
                                g.confirm(),
                                g.cancel_or_rclick(),
                                g.controls()
                            ),
                            Locale::Ja => format!(
                                " │ {}★マス移動 {}配置 {}戻る {}設定",
                                g.dir_all(),
                                g.confirm(),
                                g.cancel_or_rclick(),
                                g.controls()
                            ),
                        },
                        PlayInputState::InspectBoard => match loc {
                            Locale::ZhCn => format!(
                                " │ {}查看卡牌 {}/{}返回选牌 {}设置",
                                g.dir_all(),
                                g.cancel(),
                                g.inspect(),
                                g.controls()
                            ),
                            Locale::ZhTw => format!(
                                " │ {}檢視卡牌 {}/{}返回選牌 {}設定",
                                g.dir_all(),
                                g.cancel(),
                                g.inspect(),
                                g.controls()
                            ),
                            Locale::En => format!(
                                " │ {}Inspect {}/{}Return {}Set",
                                g.dir_all(),
                                g.cancel(),
                                g.inspect(),
                                g.controls()
                            ),
                            Locale::Ja => format!(
                                " │ {}詳細確認 {}/{}戻る {}設定",
                                g.dir_all(),
                                g.cancel(),
                                g.inspect(),
                                g.controls()
                            ),
                        },
                    }
                }
            }
        }
        ScreenMode::Replay => {
            if gp {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}步进 {}跳失误 {}Coach {}Top5 {}设置 {}返回",
                        g.dir_lr(),
                        g.prev_next_tab(),
                        g.inspect(),
                        g.pass(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}步進 {}跳失誤 {}Coach {}Top5 {}設定 {}返回",
                        g.dir_lr(),
                        g.prev_next_tab(),
                        g.inspect(),
                        g.pass(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Step {}Jump {}Coach {}Top5 {}Set {}Back",
                        g.dir_lr(),
                        g.prev_next_tab(),
                        g.inspect(),
                        g.pass(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}コマ送 {}移動 {}コーチ {}Top5 {}設定 {}戻る",
                        g.dir_lr(),
                        g.prev_next_tab(),
                        g.inspect(),
                        g.pass(),
                        g.controls(),
                        g.cancel()
                    ),
                }
            } else {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}步进 [A]Coach [T]Top5分析 [S]引擎 [1-3]失误 {}返回",
                        g.dir_lr(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}步進 [A]Coach [T]Top5分析 [S]引擎 [1-3]失誤 {}返回",
                        g.dir_lr(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Step [A]Coach [T]Top5 [S]Mode [1-3]Jump {}Back",
                        g.dir_lr(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}コマ送 [A]コーチ [T]Top5 [S]方式 [1-3]移動 {}戻る",
                        g.dir_lr(),
                        g.cancel()
                    ),
                }
            }
        }
        ScreenMode::Tabletop => {
            if app.hotseat_curtain.is_some() {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}翻开手牌 {}设置 {}对局菜单",
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}翻開手牌 {}設定 {}對局選單",
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Reveal Hand {}Set {}Menu",
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}手札表示 {}設定 {}メニュー",
                        g.confirm(),
                        g.controls(),
                        g.cancel()
                    ),
                }
            } else {
                match app.game.phase {
                    Phase::Mulligan => {
                        if gp {
                            match loc {
                                Locale::ZhCn => format!(
                                    " │ {}选牌 {}底栏 {}勾选/确认 {}设置 {}暂停",
                                    g.dir_lr(),
                                    g.dir_down(),
                                    g.confirm(),
                                    g.controls(),
                                    g.cancel()
                                ),
                                Locale::ZhTw => format!(
                                    " │ {}選牌 {}底欄 {}勾選/確認 {}設定 {}暫停",
                                    g.dir_lr(),
                                    g.dir_down(),
                                    g.confirm(),
                                    g.controls(),
                                    g.cancel()
                                ),
                                Locale::En => format!(
                                    " │ {}Card {}Bar {}Mark/Go {}Set {}Pause",
                                    g.dir_lr(),
                                    g.dir_down(),
                                    g.confirm(),
                                    g.controls(),
                                    g.cancel()
                                ),
                                Locale::Ja => format!(
                                    " │ {}選択 {}ボタン {}切替/決定 {}設定 {}停止",
                                    g.dir_lr(),
                                    g.dir_down(),
                                    g.confirm(),
                                    g.controls(),
                                    g.cancel()
                                ),
                            }
                        } else {
                            match loc {
                                Locale::ZhCn => format!(
                                    " │ {}选牌 {}底栏 [Space/1-5]勾选 {}确认 {}暂停",
                                    g.dir_lr(),
                                    g.dir_down(),
                                    g.confirm(),
                                    g.cancel()
                                ),
                                Locale::ZhTw => format!(
                                    " │ {}選牌 {}底欄 [Space/1-5]勾選 {}確認 {}暫停",
                                    g.dir_lr(),
                                    g.dir_down(),
                                    g.confirm(),
                                    g.cancel()
                                ),
                                Locale::En => format!(
                                    " │ {}Card {}Bar [Space/1-5]Mark {}Go {}Pause",
                                    g.dir_lr(),
                                    g.dir_down(),
                                    g.confirm(),
                                    g.cancel()
                                ),
                                Locale::Ja => format!(
                                    " │ {}選択 {}ボタン [Space/1-5]切替 {}決定 {}一時停止",
                                    g.dir_lr(),
                                    g.dir_down(),
                                    g.confirm(),
                                    g.cancel()
                                ),
                            }
                        }
                    }
                    Phase::Finished => {
                        if gp {
                            match loc {
                                Locale::ZhCn => format!(
                                    " │ {}选按钮 {}确认 {}返回 {}设置",
                                    g.dir_lr(),
                                    g.confirm(),
                                    g.cancel(),
                                    g.controls()
                                ),
                                Locale::ZhTw => format!(
                                    " │ {}選按鈕 {}確認 {}返回 {}設定",
                                    g.dir_lr(),
                                    g.confirm(),
                                    g.cancel(),
                                    g.controls()
                                ),
                                Locale::En => format!(
                                    " │ {}Button {}Confirm {}Back {}Set",
                                    g.dir_lr(),
                                    g.confirm(),
                                    g.cancel(),
                                    g.controls()
                                ),
                                Locale::Ja => format!(
                                    " │ {}ボタン {}決定 {}戻る {}設定",
                                    g.dir_lr(),
                                    g.confirm(),
                                    g.cancel(),
                                    g.controls()
                                ),
                            }
                        } else {
                            match loc {
                                Locale::ZhCn => format!(
                                    " │ {}选按钮 {}确认 [R]再战 [V]回放 {}返回 {}设置",
                                    g.dir_lr(),
                                    g.confirm(),
                                    g.cancel(),
                                    g.controls()
                                ),
                                Locale::ZhTw => format!(
                                    " │ {}選按鈕 {}確認 [R]再戰 [V]回放 {}返回 {}設定",
                                    g.dir_lr(),
                                    g.confirm(),
                                    g.cancel(),
                                    g.controls()
                                ),
                                Locale::En => format!(
                                    " │ {}Button {}Confirm [R]Rematch [V]Replay {}Back",
                                    g.dir_lr(),
                                    g.confirm(),
                                    g.cancel()
                                ),
                                Locale::Ja => format!(
                                    " │ {}ボタン選択 {}決定 [R]再戦 [V]リプレイ {}戻る",
                                    g.dir_lr(),
                                    g.confirm(),
                                    g.cancel()
                                ),
                            }
                        }
                    }
                    Phase::Playing => {
                        if app.presenter.is_blocking() {
                            match loc {
                                Locale::ZhCn => format!(
                                    " │ {}快进演出 {}速度设置 {}对局菜单",
                                    g.confirm(),
                                    g.controls(),
                                    g.cancel()
                                ),
                                Locale::ZhTw => format!(
                                    " │ {}快轉演出 {}速度設定 {}對局選單",
                                    g.confirm(),
                                    g.controls(),
                                    g.cancel()
                                ),
                                Locale::En => format!(
                                    " │ {}Skip Anim {}Speed/Set {}Menu",
                                    g.confirm(),
                                    g.controls(),
                                    g.cancel()
                                ),
                                Locale::Ja => format!(
                                    " │ {}演出スキップ {}速度設定 {}メニュー",
                                    g.confirm(),
                                    g.controls(),
                                    g.cancel()
                                ),
                            }
                        } else {
                            match app.play_state {
                                PlayInputState::SelectCard => {
                                    if !gp && app.tabletop_multipv_allowed() {
                                        match loc {
                                            Locale::ZhCn => format!(
                                                " │ {}选牌 {}锁牌 {}检视 {}过牌 [D]余牌 [X]Top5 {}设置 {}菜单",
                                                g.dir_lr(),
                                                g.confirm_or_slots(9),
                                                g.inspect(),
                                                g.pass(),
                                                g.controls(),
                                                g.cancel()
                                            ),
                                            Locale::ZhTw => format!(
                                                " │ {}選牌 {}鎖牌 {}檢視 {}過牌 [D]餘牌 [X]Top5 {}設定 {}選單",
                                                g.dir_lr(),
                                                g.confirm_or_slots(9),
                                                g.inspect(),
                                                g.pass(),
                                                g.controls(),
                                                g.cancel()
                                            ),
                                            Locale::En => format!(
                                                " │ {}Hand {}Lock {}Insp {}Pass [D]Deck [X]Top5 {}Ctrl {}Menu",
                                                g.dir_lr(),
                                                g.confirm_or_slots(9),
                                                g.inspect(),
                                                g.pass(),
                                                g.controls(),
                                                g.cancel()
                                            ),
                                            Locale::Ja => format!(
                                                " │ {}手札 {}選択 {}確認 {}パス [D]山札 [X]Top5 {}設定 {}メニュー",
                                                g.dir_lr(),
                                                g.confirm_or_slots(9),
                                                g.inspect(),
                                                g.pass(),
                                                g.controls(),
                                                g.cancel()
                                            ),
                                        }
                                    } else {
                                        match loc {
                                            Locale::ZhCn => format!(
                                                " │ {}选牌 {}锁牌 {}检视 {}过牌 {}设置 {}菜单",
                                                g.dir_lr(),
                                                g.confirm_or_slots(9),
                                                g.inspect(),
                                                g.pass(),
                                                g.controls(),
                                                g.cancel()
                                            ),
                                            Locale::ZhTw => format!(
                                                " │ {}選牌 {}鎖牌 {}檢視 {}過牌 {}設定 {}選單",
                                                g.dir_lr(),
                                                g.confirm_or_slots(9),
                                                g.inspect(),
                                                g.pass(),
                                                g.controls(),
                                                g.cancel()
                                            ),
                                            Locale::En => format!(
                                                " │ {}Hand {}Lock {}Inspect {}Pass {}Set {}Menu",
                                                g.dir_lr(),
                                                g.confirm_or_slots(9),
                                                g.inspect(),
                                                g.pass(),
                                                g.controls(),
                                                g.cancel()
                                            ),
                                            Locale::Ja => format!(
                                                " │ {}手札 {}選択 {}確認 {}パス {}設定 {}メニュー",
                                                g.dir_lr(),
                                                g.confirm_or_slots(9),
                                                g.inspect(),
                                                g.pass(),
                                                g.controls(),
                                                g.cancel()
                                            ),
                                        }
                                    }
                                }
                                PlayInputState::PlaceCard => match loc {
                                    Locale::ZhCn => format!(
                                        " │ {}棋盘选格 {}落牌 {}退回选牌 {}设置",
                                        g.dir_all(),
                                        g.confirm(),
                                        g.cancel_or_rclick(),
                                        g.controls()
                                    ),
                                    Locale::ZhTw => format!(
                                        " │ {}棋盤選格 {}落牌 {}退回選牌 {}設定",
                                        g.dir_all(),
                                        g.confirm(),
                                        g.cancel_or_rclick(),
                                        g.controls()
                                    ),
                                    Locale::En => format!(
                                        " │ {}Aim {}Play {}Back {}Set",
                                        g.dir_all(),
                                        g.confirm(),
                                        g.cancel_or_rclick(),
                                        g.controls()
                                    ),
                                    Locale::Ja => format!(
                                        " │ {}マス移動 {}配置 {}戻る {}設定",
                                        g.dir_all(),
                                        g.confirm(),
                                        g.cancel_or_rclick(),
                                        g.controls()
                                    ),
                                },
                                PlayInputState::InspectBoard => match loc {
                                    Locale::ZhCn => format!(
                                        " │ {}查看卡牌 {}/{}返回选牌 {}设置",
                                        g.dir_all(),
                                        g.cancel(),
                                        g.inspect(),
                                        g.controls()
                                    ),
                                    Locale::ZhTw => format!(
                                        " │ {}檢視卡牌 {}/{}返回選牌 {}設定",
                                        g.dir_all(),
                                        g.cancel(),
                                        g.inspect(),
                                        g.controls()
                                    ),
                                    Locale::En => format!(
                                        " │ {}Inspect {}/{}Return {}Set",
                                        g.dir_all(),
                                        g.cancel(),
                                        g.inspect(),
                                        g.controls()
                                    ),
                                    Locale::Ja => format!(
                                        " │ {}詳細確認 {}/{}戻る {}設定",
                                        g.dir_all(),
                                        g.cancel(),
                                        g.inspect(),
                                        g.controls()
                                    ),
                                },
                            }
                        }
                    }
                }
            }
        }
        ScreenMode::Gallery => {
            if gp {
                match loc {
                    Locale::ZhCn => format!(
                        " │ {}翻页 {}切换视图 {}设置 {}返回",
                        g.dir_lr(),
                        g.prev_next_tab(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ {}翻頁 {}切換視圖 {}設定 {}返回",
                        g.dir_lr(),
                        g.prev_next_tab(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ {}Browse {}View {}Set {}Back",
                        g.dir_lr(),
                        g.prev_next_tab(),
                        g.controls(),
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ {}切替 {}表示 {}設定 {}戻る",
                        g.dir_lr(),
                        g.prev_next_tab(),
                        g.controls(),
                        g.cancel()
                    ),
                }
            } else if wide {
                match loc {
                    Locale::ZhCn => format!(
                        " │ [C]牌组图鉴 [S]4×2网格 [L]语言 [M]模式 [B]衬底 [Ctrl+R]重载 {}返回",
                        g.cancel()
                    ),
                    Locale::ZhTw => format!(
                        " │ [C]牌組圖鑑 [S]4×2網格 [L]語言 [M]模式 [B]襯底 [Ctrl+R]重載 {}返回",
                        g.cancel()
                    ),
                    Locale::En => format!(
                        " │ [C]Codex [S]4x2 Grid [L]Lang [M]Mode [B]Backdrop [Ctrl+R]Reload {}Back",
                        g.cancel()
                    ),
                    Locale::Ja => format!(
                        " │ [C]図鑑 [S]4×2一覧 [L]言語 [M]表示 [B]背景 [Ctrl+R]再読込 {}戻る",
                        g.cancel()
                    ),
                }
            } else {
                match loc {
                    Locale::ZhCn => format!(" │ [C]图鉴 [S]网格 [L]语言 {}返回", g.cancel()),
                    Locale::ZhTw => format!(" │ [C]圖鑑 [S]網格 [L]語言 {}返回", g.cancel()),
                    Locale::En => format!(" │ [C]Codex [S]Grid [L]Lang {}Back", g.cancel()),
                    Locale::Ja => format!(" │ [C]図鑑 [S]一覧 [L]言語 {}戻る", g.cancel()),
                }
            }
        }
    };
    let th = app.theme.palette();
    let total_w = area.width as usize;

    // Fit hotkey tokens cleanly on whole-token boundaries so narrow windows never clip mid-key like `[Q]退`.
    let fitted_hotkeys = fit_status_hotkeys(&hotkeys, total_w.saturating_sub(14));
    let hk_w = fitted_hotkeys.width();

    if hk_w > 0 && total_w > hk_w + 10 {
        let msg_budget = total_w - hk_w - 1;
        let msg = fit_status_message(&app.status_line, msg_budget);
        let pad = msg_budget.saturating_sub(msg.width());
        let line = Line::from(vec![
            Span::raw(" "),
            Span::styled(msg, Style::default().fg(th.status_fg)),
            Span::raw(" ".repeat(pad)),
            Span::styled(fitted_hotkeys, Style::default().fg(th.text_dim)),
        ]);
        frame.render_widget(Paragraph::new(line), area);
    } else {
        let msg = fit_status_message(&app.status_line, total_w.saturating_sub(1));
        let line = Line::from(vec![
            Span::raw(" "),
            Span::styled(msg, Style::default().fg(th.status_fg)),
        ]);
        frame.render_widget(Paragraph::new(line), area);
    }
}

/// Safely clip the left status message so it never exceeds `max_width` AND never leaves an
/// orphan unclosed `[` stub (e.g. `"... [Tab]底栏 ["`).
fn fit_status_message(msg: &str, max_width: usize) -> String {
    if max_width == 0 {
        return String::new();
    }
    if msg.width() <= max_width {
        return msg.to_string();
    }
    let mut clipped = truncate_ellipsis(msg, max_width);
    if let Some(open_idx) = clipped.rfind('[')
        && !clipped[open_idx..].contains(']')
    {
        let prefix = clipped[..open_idx].trim_end();
        clipped = if prefix.is_empty() {
            String::new()
        } else if prefix.width() < max_width {
            format!("{prefix}…")
        } else {
            truncate_ellipsis(prefix, max_width)
        };
    }
    clipped
}

/// Drops trailing space-separated hotkey segments cleanly when the status bar is narrow,
/// preventing truncated stubs such as `[Q]退` or orphan `[`.
fn fit_status_hotkeys(hotkeys: &str, max_width: usize) -> String {
    if hotkeys.width() <= max_width {
        return hotkeys.to_string();
    }
    let trimmed = hotkeys.strip_prefix(" │ ").unwrap_or(hotkeys);
    let mut out = String::from(" │ ");
    let mut used = out.width();
    let mut any = false;
    for token in trimmed.split(' ') {
        if token.is_empty() {
            continue;
        }
        let sep_w = usize::from(any);
        let tok_w = token.width();
        if used + sep_w + tok_w > max_width {
            break;
        }
        if any {
            out.push(' ');
            used += 1;
        }
        out.push_str(token);
        used += tok_w;
        any = true;
    }
    if any { out } else { String::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{CodexFilter, FirstPlayerChoice, GalleryLayout};
    use crate::renderer::{
        halfblock::GraphicsMode,
        sprite_loader::{SpriteOrigin, SpriteRegistry},
    };
    use crate::widgets::{
        BANNED_SYMBOLS,
        board::{MAX_CELL_H, MAX_CELL_W},
        format_osc52_clipboard,
        pattern5x5::{PatternCell, build_pattern_grid},
    };
    use crossterm::event::{
        KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
    };
    use qbt_ai::BotDifficulty;
    use qbt_core::{
        COLS, CardCatalog, Command, FULL_CATALOG_COUNT, Locale, Phase, Player, ROWS,
        encode_deck_code_with_catalog, pass_with_catalog,
    };
    use ratatui::{Terminal, backend::TestBackend};
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};
    use unicode_width::UnicodeWidthChar;

    const REQUIRED_SIZES: [(u16, u16); 6] = [
        (80, 24),
        (100, 30),
        (120, 40),
        (160, 50),
        (121, 41),
        (137, 38),
    ];

    fn rect_to_text(buf: &ratatui::buffer::Buffer, area: Rect) -> String {
        let mut out = String::new();
        for y in area.y..area.y + area.height {
            let mut x = area.x;
            while x < area.x + area.width {
                let sym = buf[(x, y)].symbol();
                out.push_str(sym);
                let step = sym.width().max(1) as u16;
                x = x.saturating_add(step);
            }
            out.push('\n');
        }
        out
    }

    fn buffer_to_string(backend: &TestBackend) -> String {
        let buf = backend.buffer();
        rect_to_text(buf, buf.area)
    }

    fn assert_no_banned_symbols(snap: &str, context: &str) {
        for bad in BANNED_SYMBOLS {
            assert!(
                !snap.contains(bad),
                "{context} emitted banned symbol '{bad}'"
            );
        }
    }

    fn assert_uniform_board(app: &App, w: u16, h: u16) {
        let cells = app.hit_map.board_cells;
        let expected_w = cells[0][0].width;
        let expected_h = cells[0][0].height;
        assert!(
            expected_w >= 8 && expected_h >= 4,
            "size ({w},{h}) produced unexpectedly tiny board cell: {expected_w}x{expected_h}"
        );
        assert!(
            expected_w <= MAX_CELL_W && expected_h <= MAX_CELL_H,
            "size ({w},{h}) exceeded compact upper bound ({MAX_CELL_W}x{MAX_CELL_H}): {expected_w}x{expected_h}"
        );

        for (r, row) in cells.iter().enumerate() {
            for (c, &cell) in row.iter().enumerate() {
                assert_eq!(
                    cell.width, expected_w,
                    "size ({w},{h}) cell ({r},{c}) width {} != {}",
                    cell.width, expected_w
                );
                assert_eq!(
                    cell.height, expected_h,
                    "size ({w},{h}) cell ({r},{c}) height {} != {}",
                    cell.height, expected_h
                );
                assert_eq!(
                    cell.y, cells[r][0].y,
                    "size ({w},{h}) row {r} misaligned vertically"
                );
                assert_eq!(
                    cell.x, cells[0][c].x,
                    "size ({w},{h}) col {c} misaligned horizontally"
                );
                assert!(
                    cell.x + cell.width <= w && cell.y + cell.height <= h,
                    "size ({w},{h}) cell ({r},{c}) out of terminal bounds"
                );
            }
            for c in 0..COLS - 1 {
                assert_eq!(
                    row[c].x + row[c].width,
                    row[c + 1].x,
                    "size ({w},{h}) row {r} gap/overlap between col {c} and {}",
                    c + 1
                );
            }
        }
        for r in 0..ROWS - 1 {
            assert_eq!(
                cells[r][0].y + cells[r][0].height,
                cells[r + 1][0].y,
                "size ({w},{h}) gap/overlap between row {r} and {}",
                r + 1
            );
        }

        if (w, h) == (120, 40) || (w, h) == (160, 50) {
            assert!(
                expected_w >= 14 && expected_h >= 9,
                "size ({w},{h}) must comfortably fit 12x12 mini sprite + name, got {expected_w}x{expected_h}"
            );
        }
    }

    #[test]
    fn embedded_full_166_catalog_and_8_presets_load_cleanly() {
        let catalog = CardCatalog::embedded();
        catalog
            .validate_full_166()
            .expect("embedded 166-card catalog must validate");
        assert_eq!(catalog.len(), FULL_CATALOG_COUNT);
        assert_eq!(catalog.presets().len(), 8);
        assert_eq!(catalog.get(86).unwrap().name_zh, "克劳德");
        assert_eq!(catalog.get(1).unwrap().name, "Security Officer");
    }

    #[test]
    fn locale_toggle_and_three_ai_difficulties_work_end_to_end() {
        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
        let mut app = App::new();
        app.open_menu();

        // Toggle AI difficulty Easy -> Normal -> Hard -> Easy
        assert_eq!(app.ai_difficulty, BotDifficulty::Normal);
        app.on_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));
        assert_eq!(app.ai_difficulty, BotDifficulty::Hard);
        app.on_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));
        assert_eq!(app.ai_difficulty, BotDifficulty::Easy);
        app.on_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));
        assert_eq!(app.ai_difficulty, BotDifficulty::Normal);

        // Cycle Locale via [L] (ZhCn -> ZhTw -> En) and verify English UI + AST ability descriptions render
        app.on_key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE));
        assert_eq!(app.locale, Locale::ZhTw);
        app.on_key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE));
        assert_eq!(app.locale, Locale::En);
        app.start_demo_showcase();
        terminal.draw(|f| render(f, &mut app)).unwrap();
        let en_snap = buffer_to_string(terminal.backend());
        assert_no_banned_symbols(&en_snap, "Tabletop EN");
        assert!(en_snap.contains("Cloud") && en_snap.contains("Inspector"));

        // Run a real Hard AI turn on 166-card preset match (Instant speed for synchronous check)
        app.controls.anim_speed = crate::input::AnimSpeed::Instant;
        app.ai_difficulty = BotDifficulty::Hard;
        app.menu_first_player = FirstPlayerChoice::Ai;
        app.start_preset_match(true);
        app.commit_mulligan();
        assert_eq!(app.game.phase, Phase::Playing);
        assert_eq!(app.game.turn, Player::P1);
        assert!(
            app.active_replay
                .as_ref()
                .is_some_and(|r| r.commands.len() >= 3),
            "Hard AI turn 1 must be recorded into active_replay"
        );
    }

    #[test]
    fn codex_search_filter_deck_builder_qbc1_token_jump_and_sizes() {
        for (w, h) in REQUIRED_SIZES {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            let mut app = App::new();
            app.open_codex();
            assert_eq!(app.screen, ScreenMode::Codex);

            terminal.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(terminal.backend());
            assert_no_banned_symbols(&snap, &format!("Codex at ({w},{h})"));
        }

        // Functional tests on Codex (Free Play): search, filter, [T] parent<->token jump, QBC1- export/import, play
        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
        let mut app = App::new();
        app.career_mode = false;
        app.open_codex();

        // Filter cycling
        app.on_key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::NONE));
        assert_eq!(app.codex_filter, CodexFilter::Rank1);
        app.codex_filter = CodexFilter::All;

        // Live search for Shiva (#096) and press [T] to jump to Diamond Dust token (#1961), then [T] back!
        app.on_key(KeyEvent::new(KeyCode::Char('/'), KeyModifiers::NONE));
        for ch in "shiva".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.codex_selected_card_id(), Some(96));

        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        assert_eq!(app.codex_selected_card_id(), Some(1961));
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        assert_eq!(app.codex_selected_card_id(), Some(96));

        // Remove 1 card, add 1 card, export QBC1-, verify OSC 52 payload, clear, then import QBC1- back!
        app.codex_remove_card(1);
        assert_eq!(app.current_codex_deck().len(), 14);
        app.codex_add_card(96);
        assert_eq!(app.current_codex_deck().len(), 15);
        let expected_code =
            encode_deck_code_with_catalog(app.current_codex_deck(), app.catalog).unwrap();
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE));
        assert_eq!(
            app.last_copied_code.as_deref(),
            Some(expected_code.as_str())
        );
        let osc = format_osc52_clipboard(&expected_code);
        assert!(osc.starts_with("\x1b]52;c;") && osc.ends_with('\x07'));

        app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        assert!(app.current_codex_deck().is_empty());

        // Open import modal (`I`), render it cleanly, type QBC1 code, press Enter!
        app.on_key(KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE));
        terminal.draw(|f| render(f, &mut app)).unwrap();
        assert_no_banned_symbols(&buffer_to_string(terminal.backend()), "Codex Import Modal");
        for ch in expected_code.chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.current_codex_deck().len(), 15);

        // Press [S] to launch match with Custom Deck -> enters Mulligan!
        app.on_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Tabletop);
        assert_eq!(app.game.phase, Phase::Mulligan);
    }

    #[test]
    fn replay_timeline_renders_uniform_board_and_steps_cleanly_across_sizes() {
        for (w, h) in REQUIRED_SIZES {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            let mut app = App::new();
            app.controls.anim_speed = crate::input::AnimSpeed::Instant;
            app.menu_first_player = FirstPlayerChoice::Ai;
            app.start_preset_match(true);
            app.commit_mulligan();

            // Finish match via consecutive passes (recording into active_replay)
            pass_with_catalog(&mut app.game, Player::P1, app.catalog).unwrap();
            if let Some(rep) = app.active_replay.as_mut() {
                rep.commands.push(Command::Pass { player: Player::P1 });
            }
            if app.game.phase != Phase::Finished {
                pass_with_catalog(&mut app.game, Player::P2, app.catalog).unwrap();
                if let Some(rep) = app.active_replay.as_mut() {
                    rep.commands.push(Command::Pass { player: Player::P2 });
                }
            }
            assert_eq!(app.game.phase, Phase::Finished);

            // Press [V] on Finished Scoreboard -> opens Replay Timeline screen!
            app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
            assert_eq!(app.screen, ScreenMode::Replay);
            let max_step = app.replay_session.as_ref().unwrap().max_step();
            assert!(max_step >= 4);

            // Render final step, assert uniform 3x5 board & zero banned symbols
            terminal.draw(|f| render(f, &mut app)).unwrap();
            let snap_end = buffer_to_string(terminal.backend());
            assert_no_banned_symbols(&snap_end, &format!("Replay end at ({w},{h})"));
            assert_uniform_board(&app, w, h);

            // Step backward with Left & jump to Home (step 0)
            app.on_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE));
            assert_eq!(app.replay_session.as_ref().unwrap().step, max_step - 1);
            app.on_key(KeyEvent::new(KeyCode::Home, KeyModifiers::NONE));
            assert_eq!(app.replay_session.as_ref().unwrap().step, 0);
            terminal.draw(|f| render(f, &mut app)).unwrap();
            assert_uniform_board(&app, w, h);
        }
    }

    #[test]
    fn standalone_embedded_sprites_cover_all_166_cards_without_external_assets() {
        use std::collections::BTreeSet;

        let catalog = CardCatalog::embedded();
        let catalog_ids: BTreeSet<u16> = catalog.all_cards().map(|c| c.id).collect();
        assert_eq!(catalog_ids.len(), FULL_CATALOG_COUNT);

        // 1. Strict embedded-only mode (zero filesystem access)
        let reg_embedded = SpriteRegistry::load_embedded_only();
        let summary = reg_embedded.last_summary();
        assert!(summary.sprites_dir.is_none());
        assert_eq!(summary.disk_loaded_count, 0);
        assert_eq!(summary.disk_errors, 0);
        assert_eq!(summary.embedded_count, FULL_CATALOG_COUNT);
        assert_eq!(summary.total_px_count, FULL_CATALOG_COUNT);

        let embedded_ids: BTreeSet<u16> = reg_embedded.loaded_px_ids().into_iter().collect();
        assert_eq!(
            embedded_ids, catalog_ids,
            "Embedded .px sprite IDs must match CardCatalog::embedded() 1:1"
        );

        let mut fallback_count = 0usize;
        for def in catalog.all_cards() {
            assert!(
                reg_embedded.has_px(def.id),
                "Card #{} ({}) missing embedded .px sprite",
                def.id,
                def.name
            );
            let spr = reg_embedded.resolve(def);
            if spr.origin != SpriteOrigin::EmbeddedPx {
                fallback_count += 1;
            }
            let non_empty_detail = spr.detail.non_empty_count();
            let non_empty_mini = spr.mini.non_empty_count();
            assert!(
                non_empty_detail > 20,
                "card #{} detail sprite empty",
                def.id
            );
            assert!(non_empty_mini > 10, "card #{} mini sprite empty", def.id);
        }
        assert_eq!(
            fallback_count, 0,
            "All 166 cards must hit embedded .px art with 0 procedural emblem fallbacks"
        );

        // 2. Simulating qbt.exe copied to an empty directory without assets/
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let nonexistent = std::env::temp_dir().join(format!("qbt_no_assets_dir_{stamp}"));
        let reg_portable = SpriteRegistry::load(Some(nonexistent));
        assert!(reg_portable.last_summary().sprites_dir.is_none());
        assert_eq!(
            reg_portable.last_summary().embedded_count,
            FULL_CATALOG_COUNT
        );
        assert_eq!(reg_portable.last_summary().disk_loaded_count, 0);
        assert_eq!(
            reg_portable.last_summary().total_px_count,
            FULL_CATALOG_COUNT
        );
    }

    #[test]
    fn hybrid_sprite_loader_hot_reloads_disk_override_and_keeps_emblem_fallback() {
        let catalog = CardCatalog::embedded();

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_root = std::env::temp_dir().join(format!("qbt_px_test_{stamp}"));
        let cards_dir = temp_root.join("sprites").join("cards");
        fs::create_dir_all(&cards_dir).unwrap();

        let mut reg = SpriteRegistry::load(Some(temp_root.clone()));
        assert_eq!(reg.last_summary().embedded_count, FULL_CATALOG_COUNT);
        assert_eq!(reg.last_summary().disk_loaded_count, 0);
        assert_eq!(reg.get_px(2).unwrap().origin, SpriteOrigin::EmbeddedPx);

        // Hot-override card #2 from external --assets-dir via reload()
        let custom_px = format!(
            "# SPDX-License-Identifier: GPL-3.0-only\nid: 2\nslug: riot_trooper_override\nstyle: FFRK Chibi\n---24x24---\n{}---12x12---\n{}",
            ".........KKKKKK.........\n".repeat(24),
            "...KKKKKK...\n".repeat(12),
        );
        fs::write(cards_dir.join("002_riot_trooper.px"), custom_px).unwrap();

        let summary = reg.reload();
        assert_eq!(summary.embedded_count, FULL_CATALOG_COUNT);
        assert_eq!(summary.disk_loaded_count, 1);
        assert_eq!(summary.disk_errors, 0);
        assert_eq!(summary.total_px_count, FULL_CATALOG_COUNT);
        let overridden = reg.get_px(2).unwrap();
        assert_eq!(overridden.origin, SpriteOrigin::DiskPx);
        assert_eq!(overridden.slug, "riot_trooper_override");

        // Procedural emblem fallback still works for synthetic unknown card IDs
        let mut synthetic = catalog.get(1).unwrap().clone();
        synthetic.id = 9999;
        let fallback = reg.resolve(&synthetic);
        assert_eq!(fallback.origin, SpriteOrigin::ProceduralEmblem);

        let _ = fs::remove_dir_all(&temp_root);
    }

    #[test]
    fn board_cells_are_strictly_uniform_across_all_target_and_odd_sizes() {
        let mut sizes = REQUIRED_SIZES.to_vec();
        sizes.extend_from_slice(&[(76, 22), (145, 43)]);

        for (w, h) in sizes {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            let mut app = App::new_demo();
            terminal.draw(|f| render(f, &mut app)).unwrap();
            assert_uniform_board(&app, w, h);
        }
    }

    #[test]
    fn menu_mulligan_playing_and_finished_scoreboard_flow_across_sizes() {
        for (w, h) in REQUIRED_SIZES {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            let mut app = App::new();
            app.controls.anim_speed = crate::input::AnimSpeed::Instant;
            app.open_menu();

            assert_eq!(app.screen, ScreenMode::Menu);
            terminal.draw(|f| render(f, &mut app)).unwrap();
            let menu_snap = buffer_to_string(terminal.backend());
            assert_no_banned_symbols(&menu_snap, &format!("Menu at ({w},{h})"));
            assert_eq!(app.hit_map.menu_items.len(), app.hub_category.items().len());
            assert!(app.hit_map.menu_btn_start.is_some());
            assert!(app.hit_map.menu_btn_deck_pick.is_some());
            assert!(app.hit_map.menu_btn_deck_edit.is_some());

            // Switch to Free & Arcade category -> Free Battle, toggle First Player, launch!
            app.select_hub_item(crate::app::MenuItem::FreeBattle);
            assert_eq!(app.current_menu_item(), crate::app::MenuItem::FreeBattle);
            terminal.draw(|f| render(f, &mut app)).unwrap();
            assert!(app.hit_map.menu_btn_ai_diff.is_some());
            app.on_key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::NONE));
            assert_eq!(app.menu_first_player, FirstPlayerChoice::Ai);
            app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
            assert_eq!(app.screen, ScreenMode::Tabletop);
            assert_eq!(app.game.phase, Phase::Mulligan);

            terminal.draw(|f| render(f, &mut app)).unwrap();
            let mull_snap = buffer_to_string(terminal.backend());
            assert_no_banned_symbols(&mull_snap, &format!("Mulligan at ({w},{h})"));
            assert_uniform_board(&app, w, h);
            assert_eq!(app.hit_map.mulligan_cards.len(), 5);

            app.on_key(KeyEvent::new(KeyCode::Char('1'), KeyModifiers::NONE));
            app.on_key(KeyEvent::new(KeyCode::Char('3'), KeyModifiers::NONE));
            assert!(app.mulligan_marks[0] && app.mulligan_marks[2]);
            app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
            assert_eq!(app.game.phase, Phase::Playing);
            assert_eq!(app.game.turn, Player::P1);

            terminal.draw(|f| render(f, &mut app)).unwrap();
            let play_snap = buffer_to_string(terminal.backend());
            assert_no_banned_symbols(&play_snap, &format!("Playing at ({w},{h})"));
            assert_uniform_board(&app, w, h);

            pass_with_catalog(&mut app.game, Player::P1, app.catalog).unwrap();
            if app.game.phase != Phase::Finished {
                pass_with_catalog(&mut app.game, Player::P2, app.catalog).unwrap();
            }
            assert_eq!(app.game.phase, Phase::Finished);
            app.show_finished_overlay = true;
            terminal.draw(|f| render(f, &mut app)).unwrap();
            let fin_snap = buffer_to_string(terminal.backend());
            assert_no_banned_symbols(&fin_snap, &format!("Finished at ({w},{h})"));
            assert_uniform_board(&app, w, h);
            assert!(fin_snap.contains("终局计分板"));
            assert!(app.hit_map.finished_btn_replay.is_some());

            app.on_key(KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE));
            assert_eq!(app.screen, ScreenMode::Menu);
        }
    }

    #[test]
    fn gallery_grid_tiles_are_strictly_uniform_across_all_sizes() {
        for (w, h) in REQUIRED_SIZES {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            let mut app = App::new();
            app.open_gallery();
            app.gallery_layout = GalleryLayout::GridAll;
            terminal.draw(|f| render(f, &mut app)).unwrap();

            assert_eq!(app.hit_map.gallery_items.len(), 8);
            let first = app.hit_map.gallery_items[0];
            for (idx, rect) in app.hit_map.gallery_items.iter().enumerate() {
                assert_eq!(rect.width, first.width, "gallery tile {idx} width mismatch");
                assert_eq!(
                    rect.height, first.height,
                    "gallery tile {idx} height mismatch"
                );
            }
        }
    }

    #[test]
    fn rendered_buffers_and_status_lines_contain_zero_banned_symbols() {
        for (w, h) in REQUIRED_SIZES {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            let mut app = App::new_demo();

            terminal.draw(|f| render(f, &mut app)).unwrap();
            assert_no_banned_symbols(
                &buffer_to_string(terminal.backend()),
                &format!("Tabletop Halfblock at ({w},{h})"),
            );

            app.graphics = GraphicsMode::TextOnly;
            terminal.draw(|f| render(f, &mut app)).unwrap();
            assert_no_banned_symbols(
                &buffer_to_string(terminal.backend()),
                &format!("Tabletop TextOnly at ({w},{h})"),
            );

            app.graphics = GraphicsMode::Halfblock;
            app.open_gallery();
            app.gallery_layout = GalleryLayout::SingleDetail;
            terminal.draw(|f| render(f, &mut app)).unwrap();
            assert_no_banned_symbols(
                &buffer_to_string(terminal.backend()),
                &format!("Gallery SingleDetail at ({w},{h})"),
            );

            app.gallery_layout = GalleryLayout::GridAll;
            terminal.draw(|f| render(f, &mut app)).unwrap();
            assert_no_banned_symbols(
                &buffer_to_string(terminal.backend()),
                &format!("Gallery GridAll at ({w},{h})"),
            );
        }

        let mut app = App::new_demo();
        app.on_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL));
        assert_no_banned_symbols(&app.status_line, "Ctrl+R reload status_line");
        for ch in ['1', '2', '3', 'l', 'm', 'b', 'g', 's', 'g', 'r', 'n'] {
            app.on_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
            assert_no_banned_symbols(&app.status_line, &format!("status_line after '{ch}'"));
        }
    }

    #[test]
    fn hand_cards_visible_on_80x24_and_selected_card_lifts_on_120x40() {
        let mut term80 = Terminal::new(TestBackend::new(80, 24)).unwrap();
        let mut app80 = App::new_demo();
        term80.draw(|f| render(f, &mut app80)).unwrap();
        assert_eq!(app80.hit_map.hand_slots.len(), app80.game.hands[0].len());
        let slot0 = app80.hit_map.hand_slots[0];
        let slot0_text = rect_to_text(term80.backend().buffer(), slot0);
        assert!(
            slot0_text.contains("克劳德") && slot0_text.contains("P:3"),
            "80x24 hand slot 0 should display card name '克劳德' and power 'P:3', got: {slot0_text:?}"
        );

        let mut term120 = Terminal::new(TestBackend::new(120, 40)).unwrap();
        let mut app120 = App::new_demo();
        term120.draw(|f| render(f, &mut app120)).unwrap();
        assert!(app120.hit_map.hand_slots.len() >= 2);
        let s0 = app120.hit_map.hand_slots[0];
        let s1 = app120.hit_map.hand_slots[1];
        let buf120 = term120.backend().buffer();
        assert_eq!(buf120[(s0.x, s0.y)].symbol(), "╔");
        assert_eq!(buf120[(s1.x, s1.y + 1)].symbol(), "╭");
    }

    #[test]
    fn safe_symbols_have_single_column_width_and_pattern_mirrors_for_p2() {
        for sym in ['●', '◆', '■', '#', '·', '↑', '↓', '✕', 'C', '⇄'] {
            assert_eq!(sym.width(), Some(1), "symbol '{sym}' must have width 1");
        }

        let catalog = CardCatalog::embedded();
        let cactuar = catalog.get(12).expect("Cactuar card in embedded catalog");
        let g_p1 = build_pattern_grid(cactuar, Player::P1);
        let g_p2 = build_pattern_grid(cactuar, Player::P2);

        assert_eq!(g_p1[2][2], PatternCell::Center);
        assert_eq!(g_p1[2][3], PatternCell::Influence);
        assert_eq!(g_p1[4][3], PatternCell::Effect);

        assert_eq!(g_p2[2][2], PatternCell::Center);
        assert_eq!(g_p2[2][1], PatternCell::Influence);
        assert_eq!(g_p2[4][1], PatternCell::Effect);
    }

    #[test]
    fn hotkeys_and_mouse_hit_testing_work_across_all_screens() {
        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
        let mut app = App::new();
        app.open_menu();
        app.hub_category = crate::app::HubCategory::Arcade;
        app.hub_cursors[crate::app::HubCategory::Arcade.index()] = 1;

        terminal.draw(|f| render(f, &mut app)).unwrap();
        let free_battle_row = app.hit_map.menu_items[0].1;
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: free_battle_row.x + 1,
            row: free_battle_row.y,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.current_menu_item(), crate::app::MenuItem::FreeBattle);
        terminal.draw(|f| render(f, &mut app)).unwrap();

        let start_btn = app.hit_map.menu_btn_start.unwrap();
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: start_btn.x + 2,
            row: start_btn.y + 1,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.screen, ScreenMode::Tabletop);
        assert_eq!(app.game.phase, Phase::Mulligan);

        terminal.draw(|f| render(f, &mut app)).unwrap();
        let m_card1 = app.hit_map.mulligan_cards[1];
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: m_card1.x + 1,
            row: m_card1.y + 1,
            modifiers: KeyModifiers::NONE,
        });
        assert!(app.mulligan_marks[1]);

        let confirm_btn = app.hit_map.mulligan_btn_confirm.unwrap();
        app.controls.anim_speed = crate::input::AnimSpeed::Instant;
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: confirm_btn.x + 2,
            row: confirm_btn.y + 1,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.game.phase, Phase::Playing);

        terminal.draw(|f| render(f, &mut app)).unwrap();
        let slot1 = app.hit_map.hand_slots[1];
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: slot1.x + 1,
            row: slot1.y + 1,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.selected_hand, Some(1));

        let cell02 = app.hit_map.board_cells[0][2];
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Moved,
            column: cell02.x + 1,
            row: cell02.y + 1,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!((app.board_row, app.board_col), (0, 2));

        app.on_key(KeyEvent::new(KeyCode::Char('g'), KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Gallery);
        app.on_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));
        assert_eq!(app.gallery_layout, GalleryLayout::GridAll);
        app.gallery_index = 0;
        terminal.draw(|f| render(f, &mut app)).unwrap();

        let tile3 = app.hit_map.gallery_items[3];
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: tile3.x + 1,
            row: tile3.y + 1,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.gallery_index, 3);
    }

    #[test]
    fn carnival_22_puzzles_solver_hint_qbp1_and_uniform_grid() {
        use crate::screens::carnival::CarnivalView;
        use qbt_core::PuzzleCatalog;

        let puz_cat = PuzzleCatalog::embedded();
        assert_eq!(puz_cat.len(), 22);

        let mut app = App::new();
        app.open_menu();
        app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Carnival);
        assert_eq!(app.carnival_view, CarnivalView::Select);

        // Render Select screen at all 6 required sizes with zero banned symbols
        for (w, h) in REQUIRED_SIZES {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            terminal.draw(|f| render(f, &mut app)).unwrap();
            let text = rect_to_text(terminal.backend().buffer(), Rect::new(0, 0, w, h));
            for sym in BANNED_SYMBOLS {
                assert!(
                    !text.contains(sym),
                    "Banned symbol '{sym}' in Carnival Select {w}x{h}"
                );
            }
        }

        // Launch puzzle 1 and trigger [H] DFS solver hint
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.carnival_view, CarnivalView::Play);
        app.on_key(KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE));
        let hint = app
            .carnival_play
            .as_ref()
            .and_then(|p| p.hint_move)
            .expect("First Card Carnival puzzle must yield a verified DFS winning move hint");

        // Render Play screen across all 6 sizes and assert strict 15-cell uniform geometry
        for (w, h) in REQUIRED_SIZES {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            terminal.draw(|f| render(f, &mut app)).unwrap();
            let first = app.hit_map.board_cells[0][0];
            assert!(first.width > 0 && first.height > 0);
            for (r, row) in app.hit_map.board_cells.iter().enumerate() {
                for (c, cell) in row.iter().enumerate() {
                    assert_eq!(
                        (cell.width, cell.height),
                        (first.width, first.height),
                        "Carnival board cell ({r},{c}) mismatch at {w}x{h}"
                    );
                }
            }
            let text = rect_to_text(terminal.backend().buffer(), Rect::new(0, 0, w, h));
            for sym in BANNED_SYMBOLS {
                assert!(
                    !text.contains(sym),
                    "Banned symbol '{sym}' in Carnival Play {w}x{h}"
                );
            }
        }

        // Play the hinted move (cursor was auto-aimed), then retry with [R]
        assert_eq!(
            (
                app.carnival_play.as_ref().unwrap().board_row,
                app.carnival_play.as_ref().unwrap().board_col
            ),
            (hint.row, hint.col)
        );
        let before_hand = app.carnival_play.as_ref().unwrap().session.game().hands[0].len();
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(
            app.carnival_play.as_ref().unwrap().session.game().hands[0].len(),
            before_hand - 1
        );
        app.on_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE));
        assert_eq!(
            app.carnival_play.as_ref().unwrap().session.game().hands[0].len(),
            before_hand
        );

        // Export QBP1- code and re-import via import helper
        app.on_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE));
        let exported = app
            .carnival_play
            .as_ref()
            .and_then(|p| p.last_export_code.clone())
            .expect("Puzzle 1 should export a valid QBP1- code");
        assert!(exported.starts_with("QBP1-"));

        app.carnival_import_qbp1(&exported);
        assert!(app.carnival_play.as_ref().unwrap().is_custom);
        assert_eq!(
            app.carnival_play.as_ref().unwrap().session.game().hands[0].len(),
            before_hand
        );
    }

    #[test]
    fn world_tour_33_challengers_plus_boss_shadowblood_queen_b5_setup() {
        use crate::screens::tour::tour_tab_count;
        use qbt_ai::BotStrategy;
        use qbt_core::ChallengerCatalog;

        let tour = ChallengerCatalog::embedded();
        assert_eq!(tour.challengers().len(), 33);
        assert_eq!(tour.bosses().len(), 1);
        assert_eq!(tour_tab_count(), 11); // All + 9 regions + Boss

        let mut app = App::new();
        app.open_menu();
        app.career_mode = false;
        app.on_key(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Tour);
        // Switch from default Gaia World Map into classic Region Dossier list via [M]
        app.on_key(KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE));

        // Navigate left once from "All" -> wraps to "Boss" tab
        app.on_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE));
        assert_eq!(app.tour_filtered_indices().len(), 1);

        // Render Tour screen across all 6 sizes with zero banned symbols
        for (w, h) in REQUIRED_SIZES {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            terminal.draw(|f| render(f, &mut app)).unwrap();
            let text = rect_to_text(terminal.backend().buffer(), Rect::new(0, 0, w, h));
            for sym in BANNED_SYMBOLS {
                assert!(
                    !text.contains(sym),
                    "Banned symbol '{sym}' in World Tour {w}x{h}"
                );
            }
        }

        // Launch Boss Shadowblood Queen match and verify B5 (row=1, col=4) pre-placement of #145
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Tabletop);
        assert_eq!(app.active_bot_strategy, BotStrategy::Queen);
        assert_eq!(app.game.phase, Phase::Mulligan);
        let queen_card = app.game.board[1][4]
            .card
            .as_ref()
            .expect("Boss Shadowblood Queen #145 must be pre-placed at B5 (1,4)");
        assert_eq!(queen_card.id, 145);
        assert_eq!(queen_card.owner, Player::P2);

        // Confirm mulligan and verify uniform 15-cell board across all 6 sizes
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.game.phase, Phase::Playing);
        for (w, h) in REQUIRED_SIZES {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            terminal.draw(|f| render(f, &mut app)).unwrap();
            let first = app.hit_map.board_cells[0][0];
            for row in &app.hit_map.board_cells {
                for cell in row {
                    assert_eq!((cell.width, cell.height), (first.width, first.height));
                }
            }
        }
    }

    #[test]
    fn replay_ai_coach_and_menu_replay_history_work_across_all_sizes() {
        let mut app = App::new();
        app.controls.anim_speed = crate::input::AnimSpeed::Instant;
        app.menu_first_player = FirstPlayerChoice::P1;
        app.start_preset_match(false);
        app.commit_mulligan();
        assert_eq!(app.game.phase, Phase::Playing);

        // Play one legal move by P1 so Replay Coach has a real decision to analyze, then finish
        let moves = qbt_core::legal_moves_with_catalog(&app.game, Player::P1, app.catalog);
        if let Some(m) = moves.first() {
            app.hand_cursor = m.hand_index;
            app.selected_hand = Some(m.hand_index);
            app.board_row = m.row;
            app.board_col = m.col;
            app.play_state = PlayInputState::PlaceCard;
            app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        }

        // Pass until match finishes (triggers auto-archive into storage.recent_replays)
        app.controls.pass_confirm_enabled = false;
        let mut guard = 0;
        while app.game.phase != Phase::Finished && guard < 30 {
            if app.game.turn == Player::P1 {
                app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
            }
            guard += 1;
        }
        assert_eq!(app.game.phase, Phase::Finished);
        assert_eq!(app.storage.data.recent_replays.len(), 1);

        // Return to Menu, open Replay History modal [R], render it, then open saved replay [Enter]
        app.open_menu();
        app.on_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE));
        assert!(app.menu_history_open);
        {
            let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
            terminal.draw(|f| render(f, &mut app)).unwrap();
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Replay);
        assert!(!app.menu_history_open);

        // Press [A] to toggle live AI Coach (`scan_replay_coach` + `analyze_decision`)
        app.on_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));
        let session = app.replay_session.as_ref().unwrap();
        assert!(session.coach_enabled);
        assert!(session.coach_report.is_some());

        // Render Replay + AI Coach across all 6 sizes with zero banned symbols & uniform board
        for (w, h) in REQUIRED_SIZES {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            terminal.draw(|f| render(f, &mut app)).unwrap();
            let first = app.hit_map.board_cells[0][0];
            assert!(first.width > 0 && first.height > 0);
            for row in &app.hit_map.board_cells {
                for cell in row {
                    assert_eq!((cell.width, cell.height), (first.width, first.height));
                }
            }
            let text = rect_to_text(terminal.backend().buffer(), Rect::new(0, 0, w, h));
            for sym in BANNED_SYMBOLS {
                assert!(
                    !text.contains(sym),
                    "Banned symbol '{sym}' in Replay Coach {w}x{h}"
                );
            }
        }
    }

    #[test]
    fn rebirth_two_stage_input_lock_and_pause_menu_prevent_accidental_jumps() {
        use crate::screens::carnival::CarnivalView;

        // --- A. Tabletop two-stage input lock ---
        let mut app = App::new();
        app.controls.anim_speed = crate::input::AnimSpeed::Instant;
        app.menu_first_player = FirstPlayerChoice::P1;
        app.start_preset_match(false);
        app.commit_mulligan();
        assert_eq!(app.play_state, PlayInputState::SelectCard);
        assert_eq!(app.selected_hand, None);

        // Up/Down in SelectCard MUST NOT jump to board!
        let (orig_r, orig_c) = (app.board_row, app.board_col);
        app.on_key(KeyEvent::new(KeyCode::Up, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));
        assert_eq!(app.play_state, PlayInputState::SelectCard);
        assert_eq!((app.board_row, app.board_col), (orig_r, orig_c));

        // Left/Right strictly move hand_cursor
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.hand_cursor, 1);
        app.on_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE));
        assert_eq!(app.hand_cursor, 0);

        // Pressing Esc in SelectCard MUST open pause confirmation menu, NEVER exit directly to Menu!
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Tabletop);
        assert!(app.pause_menu_open);
        // Pressing Esc again closes pause menu and resumes match
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(!app.pause_menu_open);
        assert_eq!(app.screen, ScreenMode::Tabletop);

        // Explicit InspectBoard via Tab/I, and Cancel returns immediately to SelectCard
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert_eq!(app.play_state, PlayInputState::InspectBoard);
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.play_state, PlayInputState::SelectCard);

        // Confirm locks hand slot -> PlaceCard & auto-snaps cursor to a legal tile (if any)
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        let locked_idx = app.hand_cursor;
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.play_state, PlayInputState::PlaceCard);
        assert_eq!(app.selected_hand, Some(locked_idx));
        let has_legal = qbt_core::legal_moves_with_catalog(&app.game, Player::P1, app.catalog)
            .iter()
            .any(|m| m.hand_index == locked_idx);
        if has_legal {
            assert!(app.is_legal_target(app.board_row, app.board_col));
        }

        // Bottom row Down in PlaceCard MUST NOT drop back to hand!
        app.board_row = ROWS - 1;
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        assert_eq!(app.play_state, PlayInputState::PlaceCard);
        assert_eq!(app.board_row, ROWS - 1);

        // Attempting to play on an illegal cell (enemy column 4) stays in PlaceCard!
        app.board_col = COLS - 1;
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.play_state, PlayInputState::PlaceCard);
        assert_eq!(app.selected_hand, Some(locked_idx));

        // Cancel (Backspace / Esc) unlocks card back to SelectCard preserving hand_cursor!
        app.on_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
        assert_eq!(app.play_state, PlayInputState::SelectCard);
        assert_eq!(app.selected_hand, None);
        assert_eq!(app.hand_cursor, locked_idx);

        // --- B. Carnival shares the exact same two-stage lock ---
        app.open_carnival();
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.carnival_view, CarnivalView::Play);
        assert_eq!(
            app.carnival_play.as_ref().unwrap().play_state,
            PlayInputState::SelectCard
        );
        app.on_key(KeyEvent::new(KeyCode::Up, KeyModifiers::NONE));
        assert_eq!(
            app.carnival_play.as_ref().unwrap().play_state,
            PlayInputState::SelectCard
        );
        // Esc in Carnival SelectCard opens pause confirmation menu instead of exiting puzzle
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(app.pause_menu_open);
        assert_eq!(app.carnival_view, CarnivalView::Play);
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(!app.pause_menu_open);
        // Lock slot 0 -> PlaceCard, bottom row Down stays in PlaceCard, Backspace returns to SelectCard
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(
            app.carnival_play.as_ref().unwrap().play_state,
            PlayInputState::PlaceCard
        );
        app.carnival_play.as_mut().unwrap().board_row = ROWS - 1;
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        assert_eq!(
            app.carnival_play.as_ref().unwrap().play_state,
            PlayInputState::PlaceCard
        );
        assert_eq!(app.carnival_play.as_ref().unwrap().board_row, ROWS - 1);
        app.on_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
        assert_eq!(
            app.carnival_play.as_ref().unwrap().play_state,
            PlayInputState::SelectCard
        );
    }

    #[test]
    fn custom_controls_rebind_gamepad_actions_and_storage_persistence() {
        use crate::input::{
            AnimSpeed, ControlConfig, GamepadButtonToken, GamepadPromptStyle, KeyToken,
            RebindableAction,
        };
        use crate::storage::SaveStore;

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("qbt_controls_test_{}_{stamp}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        let mut app = App::new_with_dirs(None, Some(dir.clone()));
        assert_eq!(app.controls.anim_speed, AnimSpeed::Normal);

        // Open [K] System Settings modal, cycle speed -> Fast, style -> PlayStation, swap A<->B -> ON
        app.on_key(KeyEvent::new(KeyCode::Char('k'), KeyModifiers::NONE));
        assert!(app.controls_open);
        app.controls_cursor = crate::screens::controls_modal::CONTROLS_MODAL_ANIM_ROW;
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE)); // AnimSpeed -> Fast
        assert_eq!(app.controls.anim_speed, AnimSpeed::Fast);
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)); // PromptStyle -> Xbox -> PS
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.controls.prompt_style, GamepadPromptStyle::PlayStation);
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)); // swap_confirm_cancel -> true
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert!(app.controls.swap_confirm_cancel);

        // Rebind Confirm (REBIND_START + 4) to 'z' via live capture
        app.controls_cursor = crate::screens::controls_modal::CONTROLS_MODAL_REBIND_START + 4;
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::NONE));
        assert_eq!(
            app.controls
                .keyboard
                .get(&RebindableAction::Confirm)
                .unwrap()[0],
            KeyToken::Char('z')
        );

        // Rebind Cancel (REBIND_START + 5) gamepad button via live gamepad capture
        app.controls_cursor = crate::screens::controls_modal::CONTROLS_MODAL_REBIND_START + 5;
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_gamepad_button(GamepadButtonToken::LeftBumper);
        assert_eq!(
            app.controls.gamepad.get(&RebindableAction::Cancel).copied(),
            Some(GamepadButtonToken::LeftBumper)
        );

        // Close modal and verify persistence in save.v1.json
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(!app.controls_open);

        let reloaded = SaveStore::load(Some(dir.clone()));
        assert_eq!(reloaded.data.controls.anim_speed, AnimSpeed::Fast);
        assert_eq!(
            reloaded.data.controls.prompt_style,
            GamepadPromptStyle::PlayStation
        );
        assert!(reloaded.data.controls.swap_confirm_cancel);
        assert_eq!(
            reloaded
                .data
                .controls
                .keyboard
                .get(&RebindableAction::Confirm)
                .unwrap()[0],
            KeyToken::Char('z')
        );

        // Verify swapped gamepad Confirm/Cancel dispatch in Tabletop gameplay
        app.controls = ControlConfig::default();
        app.controls.swap_confirm_cancel = true;
        app.controls.anim_speed = AnimSpeed::Instant;
        app.menu_first_player = FirstPlayerChoice::P1;
        app.start_preset_match(false);
        app.commit_mulligan();
        assert_eq!(app.play_state, PlayInputState::SelectCard);
        // With swap ON, East acts as Confirm -> locks card into PlaceCard!
        app.on_gamepad_button(GamepadButtonToken::East);
        assert_eq!(app.play_state, PlayInputState::PlaceCard);
        // With swap ON, South acts as Cancel -> returns to SelectCard!
        app.on_gamepad_button(GamepadButtonToken::South);
        assert_eq!(app.play_state, PlayInputState::SelectCard);
        // West acts as InspectBoard!
        app.on_gamepad_button(GamepadButtonToken::West);
        assert_eq!(app.play_state, PlayInputState::InspectBoard);
        app.on_gamepad_button(GamepadButtonToken::West);
        assert_eq!(app.play_state, PlayInputState::SelectCard);

        // Verify [R] inside [K] modal resets all defaults cleanly
        app.open_controls_modal();
        app.on_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE));
        assert_eq!(app.controls, ControlConfig::default());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn full_board_auto_pass_banner_chains_to_finished_match() {
        use crate::presenter::PresentationPhase;
        use qbt_core::{Position, PositionTile, RulesVersion, create_position_with_catalog};
        use std::time::Duration;

        // Fill all 15 tiles with standard cards; give both hands non-replace Rank-1 cards
        // so NEITHER player has any legal move!
        let mut tiles = Vec::with_capacity(ROWS * COLS);
        for r in 0..ROWS {
            for c in 0..COLS {
                let owner = if c < 3 { Player::P1 } else { Player::P2 };
                tiles.push(PositionTile {
                    row: r,
                    col: c,
                    owner: Some(owner),
                    pawns: None,
                    card_id: Some(1),
                    permanent_delta: None,
                    tile_bonus: None,
                    enhanced_once: None,
                    enfeebled_once: None,
                    thresholds: None,
                });
            }
        }
        let pos = Position {
            board: Some(tiles),
            hands: [vec![1], vec![1]],
            decks: Some([Vec::new(), Vec::new()]),
            discard: Some([Vec::new(), Vec::new()]),
            turn: Some(Player::P1),
            phase: Some(Phase::Playing),
            seed: Some(42),
            passes: Some(0),
            no_turn_draw: Some(true),
        };

        let mut app = App::new();
        assert_eq!(app.controls.anim_speed, crate::input::AnimSpeed::Normal);
        app.screen = ScreenMode::Tabletop;
        app.game =
            create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, app.catalog).unwrap();
        app.active_replay = Some(qbt_core::Replay::v2(&pos, RulesVersion::TurnDrawV1));
        app.show_finished_overlay = false;
        assert!(qbt_core::legal_moves_with_catalog(&app.game, Player::P1, app.catalog).is_empty());

        // Start opening banner -> ticks into CheckNextTurn -> must trigger AutoPassNotice for P1!
        app.presenter
            .start_opening_banner(Player::P1, app.controls.anim_speed);
        app.tick(Duration::from_millis(300));
        assert!(
            matches!(
                app.presenter.phase,
                PresentationPhase::AutoPassNotice {
                    player: Player::P1,
                    ..
                }
            ),
            "Full board must trigger AutoPassNotice for P1, got {:?}",
            app.presenter.phase
        );
        assert!(app.presenter.banner(app.locale, "AI").is_some());

        // Advance deterministically with 100ms ticks until finished overlay reveals
        let mut saw_p2_auto_pass = false;
        let mut saw_end_banner = false;
        for _ in 0..50 {
            if matches!(
                app.presenter.phase,
                PresentationPhase::AutoPassNotice {
                    player: Player::P2,
                    ..
                }
            ) {
                saw_p2_auto_pass = true;
            }
            if matches!(
                app.presenter.phase,
                PresentationPhase::MatchEndBanner { .. }
            ) {
                saw_end_banner = true;
            }
            app.tick(Duration::from_millis(100));
        }

        assert!(saw_p2_auto_pass, "Must also auto-pass P2 on full board");
        assert!(
            saw_end_banner,
            "Must show MatchEndBanner on consecutive auto-pass"
        );
        assert_eq!(app.game.phase, Phase::Finished);
        assert!(app.show_finished_overlay);
        assert_eq!(
            app.active_replay.as_ref().unwrap().commands,
            vec![
                Command::Pass { player: Player::P1 },
                Command::Pass { player: Player::P2 },
            ]
        );
    }

    #[test]
    fn opponent_scan_from_top_left_lane_scoring_and_skip_anim() {
        use crate::presenter::PresentationPhase;
        use std::time::Duration;

        let mut app = App::new();
        assert_eq!(app.controls.anim_speed, crate::input::AnimSpeed::Normal);
        app.menu_first_player = FirstPlayerChoice::Ai;
        app.start_preset_match(false);
        app.commit_mulligan();
        assert_eq!(app.game.phase, Phase::Playing);
        assert_eq!(app.game.turn, Player::P2);

        // Advance past OpeningBanner & OpponentThink -> observe OpponentScan starting at (0,0)
        let mut scan_coords: Vec<(usize, usize)> = Vec::new();
        let mut saw_locked = false;
        for _ in 0..80 {
            if let Some((r, c, locked)) = app.presenter.opponent_scan_cursor() {
                if scan_coords.last().copied() != Some((r, c)) {
                    scan_coords.push((r, c));
                }
                if locked {
                    saw_locked = true;
                }
            }
            if matches!(
                app.presenter.phase,
                PresentationPhase::OpponentCommit { .. }
            ) {
                break;
            }
            app.tick(Duration::from_millis(50));
        }

        assert!(
            !scan_coords.is_empty(),
            "Opponent play must animate OpponentScan path"
        );
        assert_eq!(
            scan_coords[0],
            (0, 0),
            "Opponent scan cursor must start at top-left (0, 0)"
        );
        for win in scan_coords.windows(2) {
            let manhattan = win[0].0.abs_diff(win[1].0) + win[0].1.abs_diff(win[1].1);
            assert_eq!(
                manhattan, 1,
                "Opponent scan must step 1 orthogonal cell at a time: {:?}",
                scan_coords
            );
        }
        assert!(
            saw_locked,
            "Opponent scan must lock on target cell before commit"
        );

        // Test SkipAnim fast-forwards remaining opponent commit/resolve back to P1 Idle
        app.on_action(crate::input::InputAction::SkipAnim);
        for _ in 0..10 {
            if !app.presenter.is_blocking() {
                break;
            }
            app.on_action(crate::input::InputAction::SkipAnim);
        }
        assert!(!app.presenter.is_blocking());
        assert_eq!(app.game.turn, Player::P1);
        assert_eq!(app.play_state, PlayInputState::SelectCard);

        // Now trigger MatchEnd -> observe L1 (0) -> L2 (1) -> L3 (2) lane scoring sequence!
        pass_with_catalog(&mut app.game, Player::P1, app.catalog).unwrap();
        if app.game.phase != Phase::Finished {
            pass_with_catalog(&mut app.game, Player::P2, app.catalog).unwrap();
        }
        assert_eq!(app.game.phase, Phase::Finished);
        let final_score = qbt_core::score_breakdown_with_catalog(&app.game, app.catalog);
        app.show_finished_overlay = false;
        app.presenter
            .start_match_end(final_score.clone(), app.controls.anim_speed);

        let mut scored_lanes = Vec::new();
        let mut saw_tally = false;
        for _ in 0..40 {
            if let Some(view) = app.presenter.lane_scoring_view()
                && let Some(l) = view.active_lane
                && scored_lanes.last().copied() != Some(l)
            {
                scored_lanes.push(l);
                // Render each lane scoring frame at 120x40 & 80x24 and verify zero banned symbols
                for &(w, h) in &[(80, 24), (120, 40)] {
                    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                    term.draw(|f| render(f, &mut app)).unwrap();
                    assert_uniform_board(&app, w, h);
                    let snap = buffer_to_string(term.backend());
                    assert_no_banned_symbols(&snap, &format!("LaneScoring L{} ({w}x{h})", l + 1));
                }
            }
            if matches!(app.presenter.phase, PresentationPhase::TotalTally { .. }) {
                saw_tally = true;
            }
            app.tick(Duration::from_millis(100));
        }

        assert_eq!(
            scored_lanes,
            vec![0, 1, 2],
            "End-of-match scoring must illuminate L1 -> L2 -> L3 in exact order"
        );
        assert!(saw_tally);
        assert!(app.show_finished_overlay);
    }

    #[test]
    fn controls_and_pause_modals_render_uniformly_with_zero_banned_symbols() {
        let mut app = App::new();
        app.controls.anim_speed = crate::input::AnimSpeed::Instant;
        app.start_preset_match(false);
        app.commit_mulligan();

        // 1. Pause menu overlay across all 6 sizes
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(app.pause_menu_open);
        for (w, h) in REQUIRED_SIZES {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            assert_uniform_board(&app, w, h);
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Pause modal ({w}x{h})"));
        }

        // 2. [K] Controls & Presentation modal (normal + capture mode) across all 6 sizes
        app.on_key(KeyEvent::new(KeyCode::Char('k'), KeyModifiers::NONE));
        assert!(app.controls_open);
        app.controls_cursor = 7;
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        for (w, h) in REQUIRED_SIZES {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            assert_uniform_board(&app, w, h);
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Controls modal ({w}x{h})"));
        }
    }

    #[test]
    fn rb_mode_lobby_8_deck_slots_and_unified_deck_picker_work_across_modes() {
        use crate::storage::{ActiveDeckRef, SaveStore};

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("qbt_w7_lobby_test_{}_{stamp}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        let mut app = App::new_with_dirs(None, Some(dir.clone()));
        app.open_menu();
        app.career_mode = false;
        app.controls.anim_speed = crate::input::AnimSpeed::Instant;

        // 1. Open Codex Workshop, switch to Custom Slot 2, copy an official preset into it, and rename it
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Codex);
        app.on_key(KeyEvent::new(KeyCode::Char('2'), KeyModifiers::NONE));
        assert_eq!(app.codex_slot, 1);
        assert!(app.current_codex_deck().is_empty());

        // Copy preset #1 (starter), then press [P] again to copy preset #2 (chain)
        app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
        assert_eq!(app.current_codex_deck().len(), 15);
        let expected_slot2_cards = app.current_codex_deck().to_vec();
        assert_eq!(expected_slot2_cards, app.catalog.presets()[1].cards);

        // Open [N] rename modal, render it across sizes, clear default name, type "连锁神抽", save!
        app.on_key(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE));
        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            assert_no_banned_symbols(&buffer_to_string(term.backend()), "Codex Rename Modal");
        }
        for _ in 0..16 {
            app.on_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
        }
        for ch in "连锁神抽".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.current_codex_deck_name(), "连锁神抽");

        // Verify persistence on disk immediately
        let reloaded = SaveStore::load(Some(dir.clone()));
        assert_eq!(reloaded.data.custom_decks[1].name, "连锁神抽");
        assert_eq!(reloaded.data.custom_decks[1].cards, expected_slot2_cards);

        // 2. Return to RB Mode Lobby, open unified [D] Deck Picker, render across all 6 sizes
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Menu);
        app.on_key(KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE));
        assert!(app.deck_picker_open);
        for (w, h) in REQUIRED_SIZES {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Deck Picker Modal ({w}x{h})"));
            assert!(!app.hit_map.deck_picker_rows.is_empty());
        }

        // Select Custom Slot 2 (cursor index 1 in deck_picker_entries) and press Enter!
        app.deck_picker_cursor = 1;
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(!app.deck_picker_open);
        assert_eq!(app.active_deck, ActiveDeckRef::Custom(1));
        assert!(app.active_deck_label().contains("连锁神抽"));

        // 3. Launch Free Battle from Lobby with Custom Slot 2 and confirm all 15 cards match!
        app.select_hub_item(crate::app::MenuItem::FreeBattle);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Tabletop);
        assert_eq!(app.game.phase, Phase::Mulligan);
        let mut p1_free_cards = app.game.hands[0].clone();
        p1_free_cards.extend_from_slice(&app.game.decks[0]);
        p1_free_cards.sort();
        let mut expected_sorted = expected_slot2_cards.clone();
        expected_sorted.sort();
        assert_eq!(
            p1_free_cards, expected_sorted,
            "Free Battle must use Custom Slot 2's exact 15 cards"
        );

        // 4. Open World Tour, verify active deck carries over, open Deck Picker inside Tour, then launch Tour match!
        app.open_menu();
        app.on_key(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Tour);
        // Switch to Region Dossier list view via [M] to inspect active deck & launch match
        app.on_key(KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE));
        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert!(
                snap.contains("连锁神抽"),
                "World Tour must display unified Active Battle Deck name"
            );
            assert_no_banned_symbols(&snap, "World Tour with Custom Slot 2");
        }
        // Open Deck Picker directly from Tour via [D] and close via [Esc]
        app.on_key(KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE));
        assert!(app.deck_picker_open);
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(!app.deck_picker_open);

        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Tabletop);
        let mut p1_tour_cards = app.game.hands[0].clone();
        p1_tour_cards.extend_from_slice(&app.game.decks[0]);
        p1_tour_cards.sort();
        assert_eq!(
            p1_tour_cards, expected_sorted,
            "World Tour must also launch with Custom Slot 2's exact 15 cards"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn career_mode_locks_regions_and_cards_shows_sources_and_celebrates_unlocks_and_rank_up() {
        use qbt_core::{ChallengerDifficulty, is_boss_unlocked, is_region_unlocked};

        let mut app = App::new();
        app.open_menu();
        app.controls.anim_speed = crate::input::AnimSpeed::Instant;
        assert!(app.career_mode);
        assert_eq!(app.blood_rank().rank, 1);
        assert!(is_region_unlocked(&app.career_progress, "kalm"));
        assert!(!is_region_unlocked(&app.career_progress, "nibel"));
        assert!(!is_boss_unlocked(&app.career_progress));
        assert!(
            app.validate_active_deck_for_battle().is_ok(),
            "Fresh Career profile must start with an immediately usable starter deck"
        );

        // 1. Lobby Mode Capsule / [BackTab] toggles Career <-> Free Play and renders cleanly across all 6 sizes
        for (w, h) in REQUIRED_SIZES {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Career Lobby ({w}x{h})"));
            assert!(snap.contains("生涯卡池") || snap.contains("★生涯(锁)"));
        }
        app.on_key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT));
        assert!(!app.career_mode);
        app.on_key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT));
        assert!(app.career_mode);

        // 2. World Tour blocks locked Boss #145 in Career Mode with clear requirement message
        app.open_tour();
        app.on_key(KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE)); // switch to Region Dossier list
        app.on_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE)); // wrap to Boss tab
        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert!(snap.contains("生涯未解锁") || snap.contains("解锁条件"));
            assert_no_banned_symbols(&snap, "Career Locked Boss Tour");
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(
            app.screen,
            ScreenMode::Tour,
            "Locked Boss must NOT launch in Career Mode"
        );

        // 3. Codex enforces owned copies lock and displays `card_unlock_sources` for locked Shiva (#96)
        app.open_codex();
        app.codex_remove_card(1);
        assert_eq!(app.current_codex_deck().len(), 14);
        assert_eq!(app.career_collection().owned(96), 0);
        app.codex_add_card(96);
        assert_eq!(
            app.current_codex_deck().len(),
            14,
            "Locked card #96 must be rejected in Career Mode"
        );
        // Inspect #96 in Codex and verify unlock source renders
        app.on_key(KeyEvent::new(KeyCode::Char('/'), KeyModifiers::NONE));
        for ch in "shiva".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.codex_selected_card_id(), Some(96));
        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert!(snap.contains("生涯拥有 0/1") && snap.contains("来源:"));
            assert_no_banned_symbols(&snap, "Career Codex Locked Card Sources");
        }

        // 4. Winning 2 Kalm challengers triggers newly unlocked cards + Blood Hunter Rank Up Lv.1 -> Lv.2!
        let r1 = app.apply_career_update(|p| {
            p.record_challenger_win("nene", ChallengerDifficulty::Easy, 20, 5);
        });
        assert!(!r1.newly_unlocked.is_empty());
        let mut r2 = app.apply_career_update(|p| {
            p.record_challenger_win("zogan", ChallengerDifficulty::Easy, 22, 8);
        });
        assert!(
            r2.rank_up,
            "2 wins must promote Blood Hunter Rank Lv.1 -> Lv.2"
        );
        assert_eq!(r2.new_rank.as_ref().unwrap().rank, 2);
        assert!(!r2.newly_unlocked.is_empty());

        // Render Finished Overlay with Rank-Up + Newly Unlocked Cards + Banter quote
        r2.banter_speaker = Some("佐根".into());
        r2.banter_line = Some(
            qbt_core::BanterCatalog::embedded()
                .player_win("zogan", Locale::ZhCn)
                .unwrap()
                .to_string(),
        );
        app.start_demo_showcase();
        pass_with_catalog(&mut app.game, Player::P1, app.catalog).unwrap();
        pass_with_catalog(&mut app.game, Player::P2, app.catalog).unwrap();
        app.show_finished_overlay = true;
        app.last_match_rewards = Some(r2);
        let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
        term.draw(|f| render(f, &mut app)).unwrap();
        let snap = buffer_to_string(term.backend());
        assert!(snap.contains("战血升段"), "Must celebrate rank-up: {snap}");
        assert!(
            snap.contains("获得新卡"),
            "Must display unlocked cards: {snap}"
        );
        assert_no_banned_symbols(&snap, "Career Finished Rewards Overlay");
    }

    #[test]
    fn shinra8_tournament_bracket_retry_resume_and_banter_across_sizes() {
        use qbt_core::{BanterCatalog, TournamentStatus};

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "qbt_w9_tourney_test_{}_{stamp}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);

        let mut app = App::new_with_dirs(None, Some(dir.clone()));
        app.open_menu();
        app.controls.anim_speed = crate::input::AnimSpeed::Instant;

        // Open Shinra-8 Tournament screen and render 5+1 bracket across all 6 sizes
        app.open_tournament();
        assert_eq!(app.screen, ScreenMode::Tournament);
        for (w, h) in REQUIRED_SIZES {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Tournament Bracket ({w}x{h})"));
            assert!(!app.hit_map.tournament_rows.is_empty());
        }
        // Verify Aerith (Round 2) bilingual banter intro renders in dossier
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            let r2_id = &qbt_core::TournamentCatalog::embedded()
                .round(2)
                .unwrap()
                .opponent_id;
            let aerith_quote = BanterCatalog::embedded()
                .intro(r2_id, Locale::ZhCn)
                .unwrap();
            assert!(
                snap.contains(&aerith_quote.chars().take(8).collect::<String>()),
                "Tournament dossier must show Aerith banter intro"
            );
        }

        // Start Round 1 (Felix), commit mulligan, verify checkpoint saved on disk and restores cleanly!
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Tabletop);
        assert_eq!(app.game.phase, Phase::Mulligan);
        app.commit_mulligan();
        assert_eq!(app.game.phase, Phase::Playing);

        let restored = App::new_with_dirs(None, Some(dir.clone()));
        assert!(
            restored.tournament_session.is_some(),
            "Active Tournament checkpoint must reload from disk"
        );
        assert_eq!(
            restored
                .tournament_session
                .as_ref()
                .unwrap()
                .current_round(),
            1
        );

        // Pass out Round 1 at 0:0 (non-win) -> verify retry charge becomes available, then retry!
        app.controls.pass_confirm_enabled = false;
        let mut guard = 0;
        while app.game.phase != Phase::Finished && guard < 20 {
            if app.game.turn == Player::P1 {
                app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
            }
            guard += 1;
        }
        assert_eq!(app.game.phase, Phase::Finished);
        let snap = app.tournament_session.as_ref().unwrap().snapshot();
        assert_eq!(snap.status, TournamentStatus::InProgress);
        if snap.can_retry {
            app.tournament_retry_current();
            let after_retry = app.tournament_session.as_ref().unwrap().snapshot();
            assert_eq!(after_retry.attempt, 1);
            assert_eq!(after_retry.retries_remaining, 0);
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn gold_saucer_challenges_tile_bonus_and_survival_carryover_bonus_lane_resume() {
        use crate::app::GoldSaucerTab;

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("qbt_w9_gs_test_{}_{stamp}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        let mut app = App::new_with_dirs(None, Some(dir.clone()));
        app.open_menu();
        app.controls.anim_speed = crate::input::AnimSpeed::Instant;

        // 1. Open Gold Saucer [S], render both Challenges (6) & Survival (3) tabs across all 6 sizes
        app.on_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::GoldSaucer);
        assert_eq!(app.gold_saucer_tab, GoldSaucerTab::Challenges);
        for (w, h) in REQUIRED_SIZES {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Gold Saucer Challenges ({w}x{h})"));
        }

        // Launch Challenge #1 ("high-ground") and verify tile_bonus (+2) renders on uniform board!
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Tabletop);
        assert_eq!(app.game.phase, Phase::Playing);
        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            assert_uniform_board(&app, 120, 40);
            let snap = buffer_to_string(term.backend());
            assert!(
                snap.contains("地形+2") || snap.contains("+2"),
                "High Ground challenge must render +2 tile_bonus badge on board"
            );
            assert_no_banned_symbols(&snap, "Gold Saucer High Ground Tabletop");
        }

        // 2. Switch to Survival tab, select Extreme Survival (4 rounds: R1-R3 bonus lanes, R4 no_turn_draw)
        app.open_gold_saucer();
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert_eq!(app.gold_saucer_tab, GoldSaucerTab::Survival);
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)); // Extreme Survival
        for (w, h) in REQUIRED_SIZES {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Gold Saucer Survival ({w}x{h})"));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Tabletop);
        assert!(app.active_survival_bonus_row().is_some());
        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            assert_uniform_board(&app, 120, 40);
            let snap = buffer_to_string(term.backend());
            assert!(
                snap.contains("★+抽") || snap.contains("★+1抽"),
                "Survival Round 1 must display bonus-draw lane badge"
            );
            assert_no_banned_symbols(&snap, "Survival Round 1 Tabletop");
        }

        // Finish Round 1 -> advance to Round 2 -> verify disk checkpoint restores at Round 2!
        app.controls.pass_confirm_enabled = false;
        let mut guard = 0;
        while app.game.phase != Phase::Finished && guard < 20 {
            if app.game.turn == Player::P1 {
                app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
            }
            guard += 1;
        }
        assert_eq!(app.game.phase, Phase::Finished);
        assert!(
            app.survival_session
                .as_ref()
                .unwrap()
                .snapshot()
                .can_advance
        );

        app.resume_or_advance_survival();
        assert_eq!(app.survival_session.as_ref().unwrap().current_round(), 2);

        let restored = App::new_with_dirs(None, Some(dir.clone()));
        assert!(restored.survival_session.is_some());
        assert_eq!(
            restored.survival_session.as_ref().unwrap().current_round(),
            2,
            "Active Survival checkpoint must reload at Round 2 from disk"
        );

        // Advance through Round 2 & Round 3 to Round 4 (`no_turn_draw == true`) and verify `[无抽牌]` renders!
        for target_round in [3usize, 4usize] {
            let mut g = 0;
            while app.game.phase != Phase::Finished && g < 20 {
                if app.game.turn == Player::P1 {
                    app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
                }
                g += 1;
            }
            app.resume_or_advance_survival();
            assert_eq!(
                app.survival_session.as_ref().unwrap().current_round(),
                target_round
            );
        }
        assert!(app.game.no_turn_draw);
        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            assert_uniform_board(&app, 120, 40);
            let snap = buffer_to_string(term.backend());
            assert!(
                snap.contains("[无抽牌]"),
                "Survival final round must show [无抽牌] indicator in top bar"
            );
            assert_no_banned_symbols(&snap, "Survival Round 4 No-Draw");
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn honor_hall_renders_12_ranks_9_regions_medals_and_collection_across_sizes() {
        use qbt_core::{
            CareerCatalog, ChallengerDifficulty, RulesVersion, SHADOWBLOOD_QUEEN_ID, SurvivalStatus,
        };

        let mut app = App::new();
        // Seed rich career stats: multiple regions, Boss, Tournament + Red XIII, Gold Saucer,
        // all 3 Survival medals (Gold/Silver/Bronze), Carnival clears, and replay history.
        let mut progress = app.career_progress.clone();
        progress.record_challenger_win("nene", ChallengerDifficulty::Normal, 28, 12);
        progress.record_challenger_win("zogan", ChallengerDifficulty::Hard, 35, 10);
        progress.record_challenger_win(SHADOWBLOOD_QUEEN_ID, ChallengerDifficulty::Hard, 42, 18);
        progress.record_tournament_run(5, true, true);
        progress.record_gold_saucer_win("high-ground", 31, 14);
        progress.record_gold_saucer_win("outflanked", 27, 11);
        progress.record_survival_run("survival-boot-camp", SurvivalStatus::ClearedGold, 74, 3);
        progress.record_survival_run("survival-extreme", SurvivalStatus::ClearedSilver, 68, 4);
        progress.record_survival_run("survival-nightmare", SurvivalStatus::ClearedBronze, 55, 5);
        let puz_ids: Vec<String> = qbt_core::PuzzleCatalog::embedded()
            .all()
            .iter()
            .take(2)
            .map(|p| p.id.clone())
            .collect();
        progress.record_carnival_clear(&puz_ids[0], 15, 0);
        progress.record_carnival_clear(&puz_ids[1], 22, 0);
        app.career_progress = progress.clone();
        app.storage.save_career_progress(progress);

        let starter = app.catalog.presets()[0].cards.clone();
        let opp = app.catalog.presets()[1].cards.clone();
        let rep = qbt_core::Replay::v1([&starter, &opp], 901, Player::P1, RulesVersion::TurnDrawV1);
        app.storage.record_replay(crate::storage::SavedReplay {
            id: 1,
            title_zh: "自由对战 1".into(),
            title_en: "Free Battle 1".into(),
            p1_score: 48,
            p2_score: 12,
            winner: Some(Player::P1),
            opponent_npc_id: None,
            step_count: 10,
            replay: rep.clone(),
        });
        app.storage.record_replay(crate::storage::SavedReplay {
            id: 2,
            title_zh: "自由对战 2".into(),
            title_en: "Free Battle 2".into(),
            p1_score: 15,
            p2_score: 24,
            winner: Some(Player::P2),
            opponent_npc_id: None,
            step_count: 12,
            replay: rep,
        });

        // Enter Honor & Stats Hall via Play Hub hotkey `[H]`
        app.open_menu();
        app.on_key(KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Honor);

        let expected_rank = app.blood_rank();
        let expected_col = app.career_collection();
        assert!(expected_rank.rank >= 2);

        for locale in Locale::ALL {
            app.locale = locale;
            for (w, h) in REQUIRED_SIZES {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut app)).unwrap();
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(&snap, &format!("Honor ({locale:?}) at ({w},{h})"));
                assert!(
                    app.hit_map.honor_btn_reset.is_some(),
                    "Honor reset button hitbox missing at ({w},{h})"
                );

                // Verify rank, collection, tournament, carnival & survival medals appear
                assert!(
                    snap.contains(&format!("Lv.{}", expected_rank.rank)),
                    "Honor at ({w},{h}) missing current Blood Rank"
                );
                assert!(
                    snap.contains(&format!(
                        "{}/{}",
                        expected_col.unlocked_unique, expected_col.total_unique
                    )),
                    "Honor at ({w},{h}) missing collection ratio"
                );
                assert!(
                    snap.contains("2/22"),
                    "Honor at ({w},{h}) missing Card Carnival 2/22 progress"
                );
                assert!(
                    snap.contains("48"),
                    "Honor at ({w},{h}) missing highest score 48"
                );
                match locale {
                    Locale::ZhCn => {
                        assert!(snap.contains("黑红女王已破"));
                        assert!(snap.contains("赤牙通关") || snap.contains("赤牙表演赛通关"));
                        assert!(snap.contains("[★金]"));
                        assert!(snap.contains("[●银]"));
                        assert!(snap.contains("[·铜]"));
                    }
                    Locale::ZhTw => {
                        assert!(snap.contains("黑紅女王已破"));
                        assert!(snap.contains("赤牙通關") || snap.contains("赤牙表演賽通關"));
                        assert!(snap.contains("[★金]"));
                        assert!(snap.contains("[●銀]"));
                        assert!(snap.contains("[·銅]"));
                    }
                    Locale::En => {
                        assert!(snap.contains("QUEEN DEFEATED"));
                        assert!(snap.contains("Red XIII OK") || snap.contains("Red XIII Cleared"));
                        assert!(snap.contains("[★GLD]"));
                        assert!(snap.contains("[●SLV]"));
                        assert!(snap.contains("[·BRZ]"));
                    }
                    Locale::Ja => {
                        assert!(snap.contains("EX突破") || snap.contains("レッドXIII突破"));
                        assert!(snap.contains("[★金]"));
                        assert!(snap.contains("[●銀]"));
                        assert!(snap.contains("[·銅]"));
                    }
                }
                // Verify all 9 regions have entries rendered
                let regions = CareerCatalog::embedded().world_tour_regions();
                assert_eq!(regions.len(), 9);
                let kalm_prefix: String = regions[0].name(locale).chars().take(2).collect();
                let nibel_prefix: String = regions[8].name(locale).chars().take(2).collect();
                assert!(
                    snap.contains(&kalm_prefix) && snap.contains(&nibel_prefix),
                    "Honor at ({w},{h}) missing 9-region ladder endpoints ({kalm_prefix} / {nibel_prefix})"
                );
            }
        }

        // `[Esc]` returns cleanly to Main Menu
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Menu);
    }

    #[test]
    fn honor_hall_career_reset_two_step_guard_preserves_custom_decks_replays_and_settings() {
        use crate::input::AnimSpeed;
        use crate::renderer::halfblock::BackdropMode;
        use qbt_core::{
            ChallengerDifficulty, RulesVersion, SurvivalSession, SurvivalStatus, TournamentSession,
        };

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "qbt_w10_honor_reset_{}_{nanos}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);

        let mut app = App::new_with_dirs(None, Some(dir.clone()));
        let starter = app.catalog.presets()[0].cards.clone();
        let chain = app.catalog.presets()[1].cards.clone();

        // Populate Career progress + active Tournament & Survival runs
        let mut progress = app.career_progress.clone();
        progress.record_challenger_win("nene", ChallengerDifficulty::Normal, 30, 10);
        progress.record_carnival_clear("cc-three-card-stud", 18, 0);
        progress.record_gold_saucer_win("high-ground", 26, 12);
        progress.record_survival_run("survival-boot-camp", SurvivalStatus::ClearedGold, 66, 3);
        progress.record_tournament_run(5, true, true);
        app.career_progress = progress.clone();
        app.storage.save_career_progress(progress);

        let t_sess = TournamentSession::start(&starter, 501).unwrap();
        app.storage.set_active_tournament(Some(t_sess.to_saved()));
        app.tournament_session = Some(t_sess);
        let s_sess = SurvivalSession::start("survival-boot-camp", &starter, 502).unwrap();
        app.storage.set_active_survival(Some(s_sess.to_saved()));
        app.survival_session = Some(s_sess);

        // Populate user data that MUST be preserved: Custom Deck Slot 2, Replay, Controls, Display Prefs
        app.custom_decks[1].name = "雷霆爆破定制".into();
        app.custom_decks[1].cards = chain.clone();
        app.storage
            .rename_custom_deck_slot(1, "雷霆爆破定制".into());
        app.storage.set_custom_deck_slot(1, chain.clone());

        let rep =
            qbt_core::Replay::v1([&starter, &chain], 77, Player::P1, RulesVersion::TurnDrawV1);
        app.storage.record_replay(crate::storage::SavedReplay {
            id: 99,
            title_zh: "珍藏回放".into(),
            title_en: "Saved Match".into(),
            p1_score: 40,
            p2_score: 10,
            winner: Some(Player::P1),
            opponent_npc_id: None,
            step_count: 8,
            replay: rep,
        });

        app.controls.anim_speed = AnimSpeed::Fast;
        app.controls.swap_confirm_cancel = true;
        app.storage.set_controls(app.controls.clone());

        app.on_key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::NONE));
        assert_eq!(app.locale, Locale::En);
        assert_eq!(app.graphics, GraphicsMode::TextOnly);
        assert_eq!(app.backdrop, BackdropMode::TerminalNative);

        // Open Honor Hall from Play Hub
        app.open_menu();
        app.on_key(KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Honor);

        // Step 1 guard: lowercase 'r' must NOT trigger reset or open confirm modal
        app.on_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE));
        assert!(!app.honor_reset_confirm_open);
        assert_eq!(app.career_progress.defeated_challenger_count(), 1);

        // Press Shift+R -> opens two-step confirmation modal with Cancel focused by default (0)
        app.on_key(KeyEvent::new(KeyCode::Char('R'), KeyModifiers::SHIFT));
        assert!(app.honor_reset_confirm_open);
        assert_eq!(app.honor_reset_confirm_cursor, 0);

        for (w, h) in [(80, 24), (120, 40)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Honor Reset Confirm Modal at ({w},{h})"));
            assert!(app.hit_map.honor_reset_btn_cancel.is_some());
            assert!(app.hit_map.honor_reset_btn_confirm.is_some());
        }

        // Pressing Enter on default Cancel focus MUST NOT wipe Career progress!
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(!app.honor_reset_confirm_open);
        assert_eq!(app.career_progress.defeated_challenger_count(), 1);
        assert!(app.tournament_session.is_some());
        assert!(app.survival_session.is_some());

        // Now explicitly open modal, move Right to Confirm (1), and press Enter
        app.on_key(KeyEvent::new(KeyCode::Char('R'), KeyModifiers::SHIFT));
        assert!(app.honor_reset_confirm_open);
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.honor_reset_confirm_cursor, 1);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));

        // Career progress & active checkpoints MUST be cleared
        assert!(!app.honor_reset_confirm_open);
        assert_eq!(app.career_progress.defeated_challenger_count(), 0);
        assert!(app.career_progress.carnival.is_empty());
        assert!(app.career_progress.gold_saucer.is_empty());
        assert!(app.career_progress.survival.is_empty());
        assert_eq!(app.career_progress.tournament.championships, 0);
        assert!(app.storage.data.defeated_challengers.is_empty());
        assert!(app.storage.data.cleared_puzzles.is_empty());
        assert!(app.tournament_session.is_none());
        assert!(app.survival_session.is_none());
        assert!(app.storage.data.active_tournament.is_none());
        assert!(app.storage.data.active_survival.is_none());

        // Custom deck slots, replays, controls, and display/language prefs MUST be strictly preserved!
        assert_eq!(app.custom_decks[1].name, "雷霆爆破定制");
        assert_eq!(app.custom_decks[1].cards, chain);
        assert_eq!(app.storage.data.recent_replays.len(), 1);
        assert_eq!(app.storage.data.recent_replays[0].id, 99);
        assert_eq!(app.controls.anim_speed, AnimSpeed::Fast);
        assert!(app.controls.swap_confirm_cancel);
        assert_eq!(app.locale, Locale::En);
        assert_eq!(app.graphics, GraphicsMode::TextOnly);
        assert_eq!(app.backdrop, BackdropMode::TerminalNative);

        // Reload fresh App from disk and verify both the reset and preserved data persisted cleanly
        let reloaded = App::new_with_dirs(None, Some(dir.clone()));
        assert_eq!(reloaded.career_progress.defeated_challenger_count(), 0);
        assert!(reloaded.tournament_session.is_none());
        assert!(reloaded.survival_session.is_none());
        assert_eq!(reloaded.custom_decks[1].name, "雷霆爆破定制");
        assert_eq!(reloaded.custom_decks[1].cards, chain);
        assert_eq!(reloaded.storage.data.recent_replays.len(), 1);
        assert_eq!(reloaded.controls.anim_speed, AnimSpeed::Fast);
        assert!(reloaded.controls.swap_confirm_cancel);
        assert_eq!(reloaded.locale, Locale::En);
        assert_eq!(reloaded.graphics, GraphicsMode::TextOnly);
        assert_eq!(reloaded.backdrop, BackdropMode::TerminalNative);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn free_battle_always_exempt_from_career_lock_even_when_career_mode_enabled() {
        let mut app = App::new();
        app.open_menu();
        // Brand-new profile starts in Career Mode with only Starter + Sideboard owned.
        assert!(app.career_mode);

        // Equip Official Preset #5 (dynamic: Cloud/Ifrit, definitely NOT owned in fresh Career)
        let dynamic_idx = app
            .catalog
            .presets()
            .iter()
            .position(|p| p.id == "dynamic")
            .unwrap_or(4);
        app.set_active_deck(crate::storage::ActiveDeckRef::Preset(dynamic_idx));
        assert!(
            !app.career_deck_validation(&app.active_deck_cards()).ok,
            "Fresh career should not own the dynamic preset cards"
        );

        // Select Free Battle in Play Hub (Free & Arcade tab) and render at 120x40
        app.select_hub_item(crate::app::MenuItem::FreeBattle);
        assert_eq!(app.current_menu_item(), crate::app::MenuItem::FreeBattle);
        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, "Menu FreeBattle with Career ON");
            assert!(
                snap.contains("自由对战免锁"),
                "Free Battle active deck card must clarify Career lock exemption"
            );
        }

        // Launch Free Battle -> MUST succeed directly without Career interception!
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(
            app.screen,
            ScreenMode::Tabletop,
            "Free Battle must ALWAYS launch with any valid preset even when career_mode == true"
        );
        assert_eq!(app.game.phase, Phase::Mulligan);

        // Also verify launching a custom deck containing unowned cards from Codex [S] succeeds!
        app.open_menu();
        let chain_cards = app.catalog.presets()[1].cards.clone();
        app.custom_decks[2].cards = chain_cards;
        app.codex_slot = 2;
        app.start_custom_deck_match(true);
        assert_eq!(
            app.screen,
            ScreenMode::Tabletop,
            "Codex [S] Free Battle must also launch any legal custom deck even in career_mode"
        );
    }

    #[test]
    fn free_play_mode_unlocks_all_145_cards_in_codex_and_all_modes_with_tab_toggle() {
        let mut app = App::new();
        assert!(app.career_mode);

        // Open Codex & clear Slot 3 so we can test adding an unowned Legendary (#086 Cloud)
        app.open_codex();
        app.select_codex_slot(2);
        app.custom_decks[2].cards.clear();

        // While career_mode == true, adding #086 Cloud is blocked with a clear [Tab] hint
        app.codex_add_card(86);
        assert!(app.custom_decks[2].cards.is_empty());
        assert!(app.status_line.contains("[Tab]"));

        // Press [Tab] directly inside Codex -> switches immediately to Free Pool!
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert!(
            !app.career_mode,
            "[Tab] inside Codex must toggle to Free Pool"
        );

        // Render Codex header and verify clickable Career/Free Pool badge exists & shows Free Pool
        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, "Codex Free Pool");
            assert!(app.hit_map.codex_btn_career_toggle.is_some());
            assert!(snap.contains("自由卡池") || snap.contains("自由(全开)"));
        }

        // Now adding ANY numbered card (#086 Cloud, #145 Shadowblood Queen, etc.) succeeds!
        app.codex_add_card(86);
        app.codex_add_card(145);
        assert_eq!(app.custom_decks[2].cards, vec![86, 145]);

        // And in Free Play mode, World Tour / Boss / Tournament / Gold Saucer are 100% unlocked!
        let dynamic_idx = app
            .catalog
            .presets()
            .iter()
            .position(|p| p.id == "dynamic")
            .unwrap_or(4);
        app.set_active_deck(crate::storage::ActiveDeckRef::Preset(dynamic_idx));
        assert!(app.validate_active_deck_for_battle().is_ok());
        app.start_tour_match(qbt_core::SHADOWBLOOD_QUEEN_ID, true);
        assert_eq!(app.screen, ScreenMode::Tabletop);
    }

    #[test]
    fn four_locales_render_cleanly_across_menu_tabletop_and_codex_with_uniform_board() {
        let sizes = [(80, 24), (100, 30), (120, 40), (160, 50)];
        for locale in Locale::ALL {
            let mut app = App::new();
            app.locale = locale;

            // 1. Play Hub (Main Menu)
            app.open_menu();
            for (w, h) in sizes {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut app)).unwrap();
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(&snap, &format!("Menu {locale:?} ({w},{h})"));
                assert!(
                    snap.contains(locale.code()),
                    "Menu ({w},{h}) should display locale code {}",
                    locale.code()
                );
            }

            // 2. Codex & Deck Workshop
            app.open_codex();
            for (w, h) in sizes {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut app)).unwrap();
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(&snap, &format!("Codex {locale:?} ({w},{h})"));
            }

            // 3. Tabletop with strictly uniform 3x5 board
            app.start_demo_showcase();
            for (w, h) in sizes {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut app)).unwrap();
                assert_uniform_board(&app, w, h);
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(&snap, &format!("Tabletop {locale:?} ({w},{h})"));
            }
        }
    }

    #[test]
    fn cli_lang_flag_parsing_override_and_four_locale_persistence() {
        use crate::parse_cli_args;

        // 1. Verify --lang parsing for all 4 locales (space & '=' forms) + invalid rejection
        let o_ja = parse_cli_args(["--lang", "ja"]).unwrap();
        assert_eq!(o_ja.lang, Some(Locale::Ja));
        let o_tw = parse_cli_args(["--lang", "zh-TW"]).unwrap();
        assert_eq!(o_tw.lang, Some(Locale::ZhTw));
        let o_en = parse_cli_args(["--lang=en"]).unwrap();
        assert_eq!(o_en.lang, Some(Locale::En));
        let o_cn = parse_cli_args(["--lang", "zh-CN"]).unwrap();
        assert_eq!(o_cn.lang, Some(Locale::ZhCn));
        assert!(parse_cli_args(["--lang", "invalid-xx"]).is_err());

        // 2. Verify [L] cycles ZhCn -> ZhTw -> En -> Ja -> ZhCn and persists to save.v1.json,
        //    and --lang overrides startup locale when passed.
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "qbt_w11_lang_persist_{}_{nanos}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);

        let mut app = App::new_with_dirs_and_lang(None, Some(dir.clone()), None);
        assert_eq!(app.locale, Locale::ZhCn);
        app.on_key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE));
        assert_eq!(app.locale, Locale::ZhTw);

        // Reload without --lang -> restores persisted ZhTw
        let reloaded_tw = App::new_with_dirs_and_lang(None, Some(dir.clone()), None);
        assert_eq!(reloaded_tw.locale, Locale::ZhTw);

        // Cycle to En -> Ja and persist Ja
        app.on_key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE));
        assert_eq!(app.locale, Locale::En);
        app.on_key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE));
        assert_eq!(app.locale, Locale::Ja);

        let reloaded_ja = App::new_with_dirs_and_lang(None, Some(dir.clone()), None);
        assert_eq!(reloaded_ja.locale, Locale::Ja);

        // Startup with --lang zh-TW overrides persisted Ja for that session
        let overridden = App::new_with_dirs_and_lang(None, Some(dir.clone()), Some(Locale::ZhTw));
        assert_eq!(overridden.locale, Locale::ZhTw);

        // Cycle once more Ja -> ZhCn
        app.on_key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE));
        assert_eq!(app.locale, Locale::ZhCn);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cli_theme_flag_and_six_themes_render_cleanly_with_uniform_board() {
        use crate::parse_cli_args;
        use crate::screens::controls_modal::CONTROLS_MODAL_THEME_ROW;
        use crate::theme::ThemeId;

        // 1. Verify --theme CLI parsing for all 6 themes (both space & '=' forms) + invalid rejection
        assert_eq!(
            parse_cli_args(["--theme", "wireframe"]).unwrap().theme,
            Some(ThemeId::Wireframe)
        );
        assert_eq!(
            parse_cli_args(["--theme", "ff7"]).unwrap().theme,
            Some(ThemeId::FF7Classic)
        );
        assert_eq!(
            parse_cli_args(["--theme=mako"]).unwrap().theme,
            Some(ThemeId::Mako)
        );
        assert_eq!(
            parse_cli_args(["--theme", "gold-saucer"]).unwrap().theme,
            Some(ThemeId::GoldSaucer)
        );
        assert_eq!(
            parse_cli_args(["--theme=amber"]).unwrap().theme,
            Some(ThemeId::AmberCrt)
        );
        assert_eq!(
            parse_cli_args(["--theme", "queens-blood"]).unwrap().theme,
            Some(ThemeId::QueensBlood)
        );
        assert_eq!(
            parse_cli_args(["--theme=qb"]).unwrap().theme,
            Some(ThemeId::QueensBlood)
        );
        assert_eq!(
            parse_cli_args(["--theme", "mono"]).unwrap().theme,
            Some(ThemeId::Mono)
        );
        assert!(parse_cli_args(["--theme", "not-a-theme"]).is_err());

        // 2. Verify [K] Controls modal theme cycling & disk persistence + CLI override
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "qbt_w12_theme_persist_{}_{nanos}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);

        let mut app = App::new_with_dirs_and_opts(None, Some(dir.clone()), None, None);
        assert_eq!(app.theme, ThemeId::QueensBlood);
        app.open_controls_modal();
        app.controls_cursor = CONTROLS_MODAL_THEME_ROW;
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.theme, ThemeId::Wireframe);
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        assert_eq!(app.theme, ThemeId::FF7Classic);
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));

        let reloaded = App::new_with_dirs_and_opts(None, Some(dir.clone()), None, None);
        assert_eq!(reloaded.theme, ThemeId::FF7Classic);

        let overridden =
            App::new_with_dirs_and_opts(None, Some(dir.clone()), None, Some(ThemeId::GoldSaucer));
        assert_eq!(overridden.theme, ThemeId::GoldSaucer);

        // 3. Render Menu, [K] Controls modal, and Tabletop Demo across all 6 themes & 4 sizes
        let sizes = [(80, 24), (100, 30), (120, 40), (160, 50)];
        for theme in ThemeId::ALL {
            let mut themed = App::new();
            themed.theme = theme;
            for (w, h) in sizes {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut themed)).unwrap();
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(&snap, &format!("Menu {theme:?} ({w},{h})"));
            }

            themed.open_controls_modal();
            {
                let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
                term.draw(|f| render(f, &mut themed)).unwrap();
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(&snap, &format!("Controls {theme:?}"));
                assert!(
                    snap.contains(theme.label(themed.locale)),
                    "Controls modal should display active theme label for {theme:?}"
                );
            }
            themed.controls_open = false;

            themed.start_demo_showcase();
            for (w, h) in sizes {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut themed)).unwrap();
                assert_uniform_board(&themed, w, h);
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(&snap, &format!("Tabletop {theme:?} ({w},{h})"));
            }
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn hotseat_2p_dual_mulligan_privacy_curtain_p2_mirror_play_and_finish() {
        use crate::app::{FirstPlayerChoice, HotseatCurtainReason, MatchKind, MenuItem};
        use crate::input::AnimSpeed;
        use crate::storage::ActiveDeckRef;
        use qbt_core::{COLS, Player, legal_moves_with_catalog};

        let mut app = App::new();
        assert!(app.career_mode);
        app.controls.anim_speed = AnimSpeed::Instant;
        app.menu_first_player = FirstPlayerChoice::P1;

        // Pick an unowned preset for P1 and a custom slot (seeded with legal starter) for P2
        // to prove Hotseat 2P is ALWAYS exempt from Career Mode locks and supports both Presets & Custom slots!
        let dynamic_idx = app
            .catalog
            .presets()
            .iter()
            .position(|p| p.id == "dynamic")
            .unwrap_or(4);
        app.set_active_deck(ActiveDeckRef::Preset(dynamic_idx));
        app.set_p2_deck(ActiveDeckRef::Custom(0));

        // Navigate to FreeBattle in Play Hub and toggle Hotseat 2P via [V]
        app.open_menu();
        app.select_hub_item(MenuItem::FreeBattle);
        app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
        assert!(app.menu_hotseat_2p);

        // Render FreeBattle Hotseat menu across sizes
        for (w, h) in [(80, 24), (120, 40)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Hotseat Menu ({w},{h})"));
            assert!(app.hit_map.menu_btn_vs_mode.is_some());
        }

        // Launch Hotseat 2P directly from Menu via [Enter]
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Tabletop);
        assert_eq!(app.match_kind, MatchKind::Hotseat2P);
        assert_eq!(app.game.phase, Phase::Mulligan);
        assert_eq!(app.hotseat_mulligan_player, Player::P1);
        assert!(app.hotseat_curtain.is_none());

        // 1. P1 toggles slot 0 and commits Mulligan -> Privacy Curtain rises for P2 Mulligan!
        app.on_key(KeyEvent::new(KeyCode::Char('1'), KeyModifiers::NONE));
        assert!(app.mulligan_marks[0]);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.game.phase, Phase::Mulligan);
        assert_eq!(app.hotseat_mulligan_player, Player::P2);
        assert_eq!(
            app.hotseat_curtain.map(|c| (c.next_player, c.reason)),
            Some((Player::P2, HotseatCurtainReason::OpeningMulligan))
        );
        assert!(app.inspected_card_id().is_none());

        // Verify Privacy Curtain hides ALL P2 hand card names from the rendered buffer!
        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, "Hotseat P2 Mulligan Curtain");
            assert_uniform_board(&app, 120, 40);
            assert!(app.hit_map.hand_slots.is_empty());
            assert!(app.hit_map.hotseat_btn_reveal.is_some());
            for &cid in &app.game.hands[1] {
                let cname = app.card_name(cid);
                assert!(
                    !snap.contains(&cname),
                    "Privacy curtain MUST NOT leak P2 card name '{cname}' before reveal!"
                );
            }
        }

        // 2. P2 reveals curtain & commits Mulligan -> TurnHandoff curtain rises for P1 (first player)!
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.hotseat_curtain.is_none());
        assert_eq!(app.active_human_player(), Player::P2);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.game.phase, Phase::Playing);
        assert_eq!(app.game.turn, Player::P1);
        assert_eq!(
            app.hotseat_curtain.map(|c| (c.next_player, c.reason)),
            Some((Player::P1, HotseatCurtainReason::TurnHandoff))
        );

        // Verify TurnHandoff Curtain hides ALL P1 hand card names from P2!
        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, "Hotseat P1 Turn Curtain");
            for &cid in &app.game.hands[0] {
                let cname = app.card_name(cid);
                assert!(
                    !snap.contains(&cname),
                    "Privacy curtain MUST NOT leak P1 card name '{cname}' before reveal!"
                );
            }
        }

        // 3. P1 reveals curtain and plays a legal card onto P1's side -> TurnHandoff Curtain rises for P2!
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.hotseat_curtain.is_none());
        assert_eq!(app.active_human_player(), Player::P1);

        let p1_legal = legal_moves_with_catalog(&app.game, Player::P1, app.catalog)[0];
        app.select_hand_slot(p1_legal.hand_index);
        assert_eq!(app.play_state, PlayInputState::PlaceCard);
        app.board_row = p1_legal.row;
        app.board_col = p1_legal.col;
        assert!(app.current_move_preview().is_some());
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.game.turn, Player::P2);
        assert_eq!(
            app.hotseat_curtain.map(|c| (c.next_player, c.reason)),
            Some((Player::P2, HotseatCurtainReason::TurnHandoff))
        );

        // Verify TurnHandoff Curtain hides ALL P2 hand card names!
        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, "Hotseat P2 Turn Curtain");
            for &cid in &app.game.hands[1] {
                let cname = app.card_name(cid);
                assert!(
                    !snap.contains(&cname),
                    "Privacy curtain MUST NOT leak P2 card name '{cname}'!"
                );
            }
        }

        // 4. P2 reveals curtain, locks a legal card (snaps to P2 col 4), verifies mirrored preview, and plays!
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.hotseat_curtain.is_none());
        assert_eq!(app.active_human_player(), Player::P2);

        let p2_legal = legal_moves_with_catalog(&app.game, Player::P2, app.catalog)[0];
        assert_eq!(p2_legal.col, COLS - 1);
        app.select_hand_slot(p2_legal.hand_index);
        assert_eq!(app.play_state, PlayInputState::PlaceCard);
        assert_eq!(app.board_col, COLS - 1);
        app.board_row = p2_legal.row;
        app.board_col = p2_legal.col;
        assert!(app.current_move_preview().is_some());

        // Render P2's PlaceCard view across sizes & assert uniform board + zero banned symbols
        for (w, h) in [(80, 24), (100, 30), (120, 40), (160, 50)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            assert_uniform_board(&app, w, h);
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Hotseat P2 PlaceCard ({w},{h})"));
        }

        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.game.board[p2_legal.row][p2_legal.col].card.is_some());
        assert_eq!(app.game.turn, Player::P1);
        assert_eq!(app.hotseat_curtain.map(|c| c.next_player), Some(Player::P1));

        // 5. Both players pass -> Finished Scoreboard & Replay archived!
        app.controls.pass_confirm_enabled = false;
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // reveal P1
        app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE)); // P1 pass
        assert_eq!(app.hotseat_curtain.map(|c| c.next_player), Some(Player::P2));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // reveal P2
        app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE)); // P2 pass -> Finished!
        assert_eq!(app.game.phase, Phase::Finished);
        assert!(app.show_finished_overlay);
        assert!(app.match_archived);
        assert_eq!(app.storage.data.recent_replays.len(), 1);

        // Render Finished overlay across locales & verify clean P1/P2 wording (no banned symbols)
        for locale in Locale::ALL {
            app.locale = locale;
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Hotseat Finished {locale:?}"));
            assert!(!snap.contains("AI WINS") && !snap.contains("AI 赢得对局"));
        }
    }

    #[test]
    fn px_v2_custom_16_color_palette_32x32_16x16_parsing_scaling_and_full_size_rendering() {
        use crate::app::GalleryLayout;
        use crate::renderer::halfblock::{BackdropMode, GraphicsMode, SpriteSize, render_sprite};
        use crate::renderer::sprite_loader::{Palette, Rgb, SpriteOrigin, parse_px_str};
        use ratatui::buffer::Buffer;
        use ratatui::style::Color;

        // Build a complete inline `.px v2` asset with 16 custom Hex colors, 32x32 detail, and 16x16 mini
        let palette_keys: [(char, &str, Rgb); 16] = [
            ('K', "#141824", Rgb(0x14, 0x18, 0x24)),
            ('Y', "#F8E24C", Rgb(0xF8, 0xE2, 0x4C)),
            ('G', "#D4AF37", Rgb(0xD4, 0xAF, 0x37)),
            ('S', "#F2C9A0", Rgb(0xF2, 0xC9, 0xA0)),
            ('B', "#1E3A5F", Rgb(0x1E, 0x3A, 0x5F)),
            ('C', "#48CAE4", Rgb(0x48, 0xCA, 0xE4)),
            ('M', "#90E0EF", Rgb(0x90, 0xE0, 0xEF)),
            ('A', "#7A828E", Rgb(0x7A, 0x82, 0x8E)),
            ('L', "#C8D0DC", Rgb(0xC8, 0xD0, 0xDC)),
            ('D', "#3A3F4B", Rgb(0x3A, 0x3F, 0x4B)),
            ('W', "#FAFBFD", Rgb(0xFA, 0xFB, 0xFD)),
            ('R', "#E63946", Rgb(0xE6, 0x39, 0x46)),
            ('P', "#5A189A", Rgb(0x5A, 0x18, 0x9A)),
            ('N', "#6C4A32", Rgb(0x6C, 0x4A, 0x32)),
            ('T', "#2A9D8F", Rgb(0x2A, 0x9D, 0x8F)),
            ('O', "#F4A261", Rgb(0xF4, 0xA2, 0x61)),
        ];

        let mut px_v2 = String::from(
            "# SPDX-License-Identifier: GPL-3.0-only\n\
             id: 86\n\
             slug: cloud_v2_test\n\
             style: FFRK Chibi v2\n\
             ---palette---\n",
        );
        for (ch, hex, _) in palette_keys {
            px_v2.push_str(&format!("{ch}={hex}\n"));
        }
        px_v2.push_str("---32x32---\n");
        for r in 0..32usize {
            for c in 0..32usize {
                if r == 0 || r == 31 || c == 0 || c == 31 {
                    px_v2.push('.');
                } else if r == 1 && c == 1 {
                    px_v2.push('K');
                } else if r == 2 && c == 2 {
                    px_v2.push('Y');
                } else if r == 3 && c == 3 {
                    px_v2.push('C');
                } else {
                    let key = palette_keys[(r + c) % palette_keys.len()].0;
                    px_v2.push(key);
                }
            }
            px_v2.push('\n');
        }
        px_v2.push_str("---16x16---\n");
        for r in 0..16usize {
            for c in 0..16usize {
                if r == 0 || r == 15 || c == 0 || c == 15 {
                    px_v2.push('.');
                } else if r == 1 && c == 1 {
                    px_v2.push('Y');
                } else if r == 2 && c == 2 {
                    px_v2.push('R');
                } else {
                    let key = palette_keys[(r * 2 + c) % palette_keys.len()].0;
                    px_v2.push(key);
                }
            }
            px_v2.push('\n');
        }

        // 1. Parse `.px v2` and assert exact dimensions, custom palette flag, and exact RGB pixels
        let global_palette = Palette::embedded_default();
        let spr = parse_px_str(&px_v2, &global_palette, SpriteOrigin::DiskPx)
            .expect("valid .px v2 must parse cleanly");
        assert_eq!(spr.id, 86);
        assert_eq!(spr.detail_dims(), (32, 32));
        assert_eq!(spr.mini_dims(), (16, 16));
        assert!(spr.has_custom_palette);
        assert_eq!(spr.detail.get(0, 0), None);
        assert_eq!(spr.detail.get(1, 1), Some(Rgb(0x14, 0x18, 0x24)));
        assert_eq!(spr.detail.get(2, 2), Some(Rgb(0xF8, 0xE2, 0x4C)));
        assert_eq!(spr.detail.get(3, 3), Some(Rgb(0x48, 0xCA, 0xE4)));
        assert_eq!(spr.mini.get(0, 0), None);
        assert_eq!(spr.mini.get(1, 1), Some(Rgb(0xF8, 0xE2, 0x4C)));
        assert_eq!(spr.mini.get(2, 2), Some(Rgb(0xE6, 0x39, 0x46)));

        // Exceeding 16 custom colors in ---palette--- must be rejected cleanly
        let too_many_colors = px_v2.replacen("---32x32---", "Z=#112233\n---32x32---", 1);
        assert!(parse_px_str(&too_many_colors, &global_palette, SpriteOrigin::DiskPx).is_err());

        // 2. Direct render_sprite checks:
        //    (a) 1:1 native 32x16 blit preserves exact custom RGB colors
        let mut buf_32 = Buffer::empty(Rect::new(0, 0, 32, 16));
        render_sprite(
            &mut buf_32,
            Rect::new(0, 0, 32, 16),
            &spr,
            SpriteSize::Detail24,
            GraphicsMode::Halfblock,
            BackdropMode::SubtleFrame,
            "Cloud",
        );
        // Pixel (1, 1) is the bottom half of cell (1, 0) while (1, 0) is transparent -> "▄" with fg = K
        assert_eq!(buf_32[(1, 0)].symbol(), "▄");
        assert_eq!(buf_32[(1, 0)].fg, Color::Rgb(0x14, 0x18, 0x24));
        // Pixel (2, 2) is top half of cell (2, 1) -> fg = Y
        assert_eq!(buf_32[(2, 1)].symbol(), "▀");
        assert_eq!(buf_32[(2, 1)].fg, Color::Rgb(0xF8, 0xE2, 0x4C));

        //    (b) Aspect-preserving nearest-neighbor scaling at 24x12 (detail) & 10x5 (mini) renders Halfblocks
        for (w, h, sz) in [
            (24u16, 12u16, SpriteSize::Detail24),
            (12, 6, SpriteSize::Mini12),
            (10, 5, SpriteSize::Mini12),
        ] {
            let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
            render_sprite(
                &mut buf,
                Rect::new(0, 0, w, h),
                &spr,
                sz,
                GraphicsMode::Halfblock,
                BackdropMode::SubtleFrame,
                "Cloud",
            );
            let halfblocks = (0..h)
                .flat_map(|y| (0..w).map(move |x| (x, y)))
                .filter(|&(x, y)| matches!(buf[(x, y)].symbol(), "▀" | "▄"))
                .count();
            assert!(
                halfblocks >= (w as usize * h as usize) / 2,
                "scaled ({w}x{h}) should render crisp halfblock pixels, got {halfblocks}"
            );
        }

        //    (c) Tiny area (8x4 < 10x5) falls back smoothly to text
        let mut buf_tiny = Buffer::empty(Rect::new(0, 0, 8, 4));
        render_sprite(
            &mut buf_tiny,
            Rect::new(0, 0, 8, 4),
            &spr,
            SpriteSize::Mini12,
            GraphicsMode::Halfblock,
            BackdropMode::SubtleFrame,
            "Cloud",
        );
        let mut tiny_txt = String::new();
        for y in 0..4 {
            for x in 0..8 {
                tiny_txt.push_str(buf_tiny[(x, y)].symbol());
            }
        }
        assert!(tiny_txt.contains("Cloud") || tiny_txt.contains("#086"));

        // 3. Hot-load `.px v2` via temp `--assets-dir` over #086 Cloud alongside all 165 embedded `.px v1`,
        //    and render Tabletop, Gallery (SingleDetail & 4x2 Grid), and Codex at all 4 target sizes!
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_assets =
            std::env::temp_dir().join(format!("qbt_art_v2_test_{}_{nanos}", std::process::id()));
        let cards_dir = temp_assets.join("sprites").join("cards");
        fs::create_dir_all(&cards_dir).unwrap();
        fs::write(cards_dir.join("086_cloud.px"), &px_v2).unwrap();

        let mut app = App::new_with_dirs_and_opts(Some(temp_assets.clone()), None, None, None);
        assert_eq!(app.sprites.last_summary().total_px_count, 166);
        let loaded_cloud = app.sprites.get_px(86).expect("Cloud #86 loaded");
        assert_eq!(loaded_cloud.origin, SpriteOrigin::DiskPx);
        assert_eq!(loaded_cloud.detail_dims(), (32, 32));
        assert_eq!(loaded_cloud.mini_dims(), (16, 16));
        assert!(loaded_cloud.has_custom_palette);
        // Embedded cards may be either `.px v1` (24x24/12x12) or upgraded `.px v2` (32x32/16x16)
        let loaded_card1 = app.sprites.get_px(1).expect("Security Officer #1 loaded");
        assert!(matches!(loaded_card1.detail_dims(), (24, 24) | (32, 32)));
        assert!(matches!(loaded_card1.mini_dims(), (12, 12) | (16, 16)));
        // Explicitly verify legacy `.px v1` (24x24 + 12x12 + global palette) still parses cleanly
        let mut px_v1 = String::from(
            "# SPDX-License-Identifier: GPL-3.0-only\nid: 1\nslug: legacy_v1_test\nstyle: FFRK\n---24x24---\n",
        );
        for _ in 0..24 {
            px_v1.push_str("..KKKKKKKKKKKKKKKKKKKK..\n");
        }
        px_v1.push_str("---12x12---\n");
        for _ in 0..12 {
            px_v1.push_str(".KKKKKKKKKK.\n");
        }
        let spr_v1 = parse_px_str(&px_v1, &global_palette, SpriteOrigin::DiskPx)
            .expect("legacy .px v1 must remain 100% compatible");
        assert_eq!(spr_v1.detail_dims(), (24, 24));
        assert_eq!(spr_v1.mini_dims(), (12, 12));
        assert!(!spr_v1.has_custom_palette);

        let sizes = [(160, 50), (120, 40), (100, 30), (80, 24)];

        // Tabletop (Demo Showcase features #086 Cloud on board!)
        app.start_demo_showcase();
        for (w, h) in sizes {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            assert_uniform_board(&app, w, h);
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Tabletop px_v2 ({w},{h})"));
        }

        // Gallery SingleDetail (focused on #086 Cloud) & 4x2 GridAll
        app.open_gallery();
        if let Some(idx) = app.gallery_card_ids().iter().position(|&id| id == 86) {
            app.gallery_index = idx;
        }
        for layout in [GalleryLayout::SingleDetail, GalleryLayout::GridAll] {
            app.gallery_layout = layout;
            for (w, h) in sizes {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut app)).unwrap();
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(&snap, &format!("Gallery {layout:?} px_v2 ({w},{h})"));
                if layout == GalleryLayout::SingleDetail && w == 160 && h == 50 {
                    assert!(
                        snap.contains("32×32") || snap.contains("32x32"),
                        "160x50 Gallery should show 32x32 HD portrait header for .px v2"
                    );
                }
            }
        }

        // Codex detail view
        app.open_codex();
        for (w, h) in sizes {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Codex px_v2 ({w},{h})"));
        }

        let _ = fs::remove_dir_all(&temp_assets);
    }

    #[test]
    fn daily_challenge_screen_launch_and_local_record_across_sizes() {
        let mut app = App::new();
        app.open_menu();
        app.controls.anim_speed = crate::input::AnimSpeed::Instant;

        // Open Daily Challenge via Menu hotkey [Y]
        app.on_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Daily);
        let initial_date = app.daily_selected_date;

        // Date navigation & shared/practice deck toggle
        app.on_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE));
        assert_ne!(app.daily_selected_date, initial_date);
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        assert_eq!(app.daily_selected_date, initial_date);
        assert!(app.daily_use_shared_deck);
        app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
        assert!(!app.daily_use_shared_deck);
        app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
        assert!(app.daily_use_shared_deck);

        for (w, h) in [(80, 24), (120, 40)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Daily at ({w},{h})"));
            assert!(app.hit_map.daily_btn_start.is_some());
        }

        // Launch Daily Challenge into Tabletop
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Tabletop);
        assert!(matches!(
            app.match_kind,
            crate::app::MatchKind::DailyChallenge { .. }
        ));
        let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
        term.draw(|f| render(f, &mut app)).unwrap();
        assert_uniform_board(&app, 100, 30);
    }

    #[test]
    fn mako_draft_15_round_picking_gauntlet_and_abandon_confirm_flow() {
        let mut app = App::new();
        app.open_menu();
        app.controls.anim_speed = crate::input::AnimSpeed::Instant;

        // Open Mako Draft via Menu hotkey [U]
        app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Draft);
        assert!(app.draft_session.is_none());

        // Start a fresh 15-round draft run
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.draft_session.is_some());

        // Render picking screen across 80x24 and 120x40
        for (w, h) in [(80, 24), (120, 40)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Draft Pick at ({w},{h})"));
            assert_eq!(app.hit_map.draft_choice_cards.len(), 3);
        }

        // Test 2-step abandon confirmation cancel preserves active draft
        app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        assert!(app.draft_abandon_confirm_open);
        {
            let mut term = Terminal::new(TestBackend::new(80, 24)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            assert!(app.hit_map.draft_confirm_cancel.is_some());
            assert!(app.hit_map.draft_confirm_ok.is_some());
        }
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(!app.draft_abandon_confirm_open);
        assert!(app.draft_session.is_some());

        // Complete all 15 picks -> builds legal 15-card deck and enters Match #1!
        for round in 0..qbt_core::DRAFT_DECK_SIZE {
            let key = match round % 3 {
                0 => KeyCode::Char('1'),
                1 => KeyCode::Char('2'),
                _ => KeyCode::Char('3'),
            };
            app.on_key(KeyEvent::new(key, KeyModifiers::NONE));
        }
        assert_eq!(app.screen, ScreenMode::Tabletop);
        assert!(matches!(
            app.match_kind,
            crate::app::MatchKind::MakoDraft { match_index: 1 }
        ));
        assert_eq!(
            app.draft_session.as_ref().unwrap().drafted_deck().len(),
            qbt_core::DRAFT_DECK_SIZE
        );

        // Return to Draft Hub and confirm abandon clears run
        app.open_draft();
        {
            let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, "Draft Gauntlet Hub");
        }
        app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.draft_session.is_none());
    }

    #[test]
    fn multipv_panel_works_in_practice_and_replay_with_strict_bot_view_isolation() {
        let mut app = App::new_demo();
        app.controls.anim_speed = crate::input::AnimSpeed::Instant;
        assert!(app.tabletop_multipv_allowed());

        // Toggle Multi-PV ON via [X]
        app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        assert!(app.tabletop_multipv_open);
        let first_report = app
            .tabletop_multipv_cache
            .clone()
            .expect("Multi-PV report computed on P1 turn");
        assert!(!first_report.candidates.is_empty());
        assert!(first_report.candidates.len() <= 5);

        // BotView fairness isolation: mutating P2's hidden hand MUST NOT alter P1 Multi-PV output
        if !app.game.hands[1].is_empty() {
            app.game.hands[1][0] = 143;
        }
        app.refresh_tabletop_multipv();
        let after_secret_change = app.tabletop_multipv_cache.clone().unwrap();
        assert_eq!(first_report.candidates, after_secret_change.candidates);

        // Switch Heuristic <-> IS-MCTS via [F] and render at 80x24 and 120x40
        app.on_key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::NONE));
        assert_eq!(app.multipv_search_mode, qbt_ai::SearchMode::IsMcts);
        for (w, h) in [(80, 24), (120, 40)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Tabletop Multi-PV ({w},{h})"));
            assert_uniform_board(&app, w, h);
        }

        // Open Replay screen and toggle [T] Multi-PV + [S] engine switch
        app.open_replay();
        assert_eq!(app.screen, ScreenMode::Replay);
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        assert!(app.replay_session.as_ref().unwrap().multipv_enabled);
        for (w, h) in [(80, 24), (120, 40)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Replay Multi-PV ({w},{h})"));
        }

        // Hotseat 2P must disallow Tabletop Multi-PV to protect hidden hands
        app.open_menu();
        app.menu_hotseat_2p = true;
        app.start_hotseat_match(false);
        assert!(!app.tabletop_multipv_allowed());
    }

    #[test]
    fn puzzle_workshop_edit_solve_non_destructive_test_play_clone_and_qbp1_flow() {
        let mut app = App::new();
        app.open_menu();

        // Open Puzzle Workshop via Menu hotkey [N]
        app.on_key(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Workshop);

        // Render uniform 3x5 board across 80x24 and 120x40 with zero banned symbols
        for (w, h) in [(80, 24), (120, 40)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            assert_uniform_board(&app, w, h);
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Workshop at ({w},{h})"));
        }

        // Clear board, set P1 rank-1 pawn at (1,0), add card #1 to P1 hand, test undo
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('1'), KeyModifiers::NONE));
        assert_eq!(app.workshop.draft.board[1][0].pawns, 1);
        assert_eq!(app.workshop.draft.board[1][0].owner, Some(Player::P1));

        // Add terrain bonus +2 then undo back to 0
        app.on_key(KeyEvent::new(KeyCode::Char('+'), KeyModifiers::NONE));
        assert_eq!(app.workshop.draft.board[1][0].tile_bonus, 1);
        app.on_key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::NONE));
        assert_eq!(app.workshop.draft.board[1][0].tile_bonus, 0);

        // Add #1 Security Officer to P1 fixed hand via Card Picker modal
        app.on_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));
        {
            let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, "Workshop Card Picker");
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.workshop.draft.hands[0], vec![1]);

        // Run DFS solver -> Solved!
        app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
        let solve = app.workshop.last_solve.as_ref().expect("solver ran");
        assert_eq!(solve.status, qbt_core::WorkshopSolveStatus::Solved);

        // Export QBP1- code & snapshot original draft before Test Play
        app.on_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE));
        let exported = app
            .workshop
            .last_export_code
            .clone()
            .expect("shareable draft exported QBP1-");
        assert!(exported.starts_with(qbt_core::PUZZLE_CODE_PREFIX));
        let draft_before_play = app.workshop.draft.clone();

        // Enter 1-key Test Play, play a card in the isolated session, return -> draft untouched!
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Carnival);
        assert!(app.carnival_return_to_workshop);
        app.carnival_play
            .as_mut()
            .unwrap()
            .session
            .play(qbt_core::PuzzleMove::new(0, 1, 1, 0))
            .unwrap();
        let _ = app.carnival_play.as_mut().unwrap().session.finish();
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Workshop);
        assert_eq!(app.workshop.draft, draft_before_play);

        // Save to local slot #1 & clone official puzzle #1 without altering official catalog
        app.on_key(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE));
        assert_eq!(app.storage.workshop_draft_slot(0), Some(&draft_before_play));

        let official_before = qbt_core::PuzzleCatalog::embedded().all()[0].clone();
        app.on_key(KeyEvent::new(KeyCode::Char('o'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(
            app.workshop.draft.source_puzzle_id.as_deref(),
            Some(official_before.id.as_str())
        );
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE));
        assert_eq!(
            qbt_core::PuzzleCatalog::embedded().all()[0],
            official_before
        );

        // Re-import exported QBP1- code cleanly
        app.workshop_import_qbp1(&exported);
        assert_eq!(app.workshop.draft.hands[0], vec![1]);
        assert_eq!(app.workshop.draft.board[1][0].pawns, 1);
    }

    #[test]
    fn qbi_cli_flag_lobby_selector_and_graceful_fallback_to_builtin_ai() {
        use crate::app::{FirstPlayerChoice, MenuItem, P2EngineBackend};
        use crate::input::AnimSpeed;
        use crate::parse_cli_args;
        use qbt_core::Player;

        // 1. CLI --engine-p2 parsing (both space and '=' forms, rejecting empty values)
        let o1 = parse_cli_args(["--engine-p2", "python tools/sample_qbi_bot.py"]).unwrap();
        assert_eq!(
            o1.engine_p2.as_deref(),
            Some("python tools/sample_qbi_bot.py")
        );
        let o2 = parse_cli_args(["--engine-p2=target/release/qbt-engine.exe qbi"]).unwrap();
        assert_eq!(
            o2.engine_p2.as_deref(),
            Some("target/release/qbt-engine.exe qbi")
        );
        assert!(parse_cli_args(["--engine-p2"]).is_err());
        assert!(parse_cli_args(["--engine-p2="]).is_err());

        // 2. App initialized with custom --engine-p2 defaults to CustomQbi & renders cleanly in 4 locales
        let mut app = App::new_with_cli_opts(
            None,
            None,
            Some(Locale::ZhCn),
            None,
            Some("nonexistent_qbi_bot_binary_xyz_999 qbi".into()),
        );
        app.controls.anim_speed = AnimSpeed::Instant;
        app.local_qbt_engine_cmd = Some("mock-local-qbt-engine qbi".into());
        assert!(matches!(
            app.p2_engine_backend,
            P2EngineBackend::CustomQbi { .. }
        ));

        app.open_menu();
        app.select_hub_item(MenuItem::FreeBattle);

        for locale in Locale::ALL {
            app.locale = locale;
            for (w, h) in [(80, 24), (100, 30), (120, 40), (160, 50)] {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut app)).unwrap();
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(&snap, &format!("QBI Menu {locale:?} ({w},{h})"));
                assert!(app.hit_map.menu_btn_p2_engine.is_some());
            }
        }
        app.locale = Locale::ZhCn;

        // 3. [I] cycles cleanly: CustomQbi -> BuiltInAi -> LocalQbtEngine -> CustomQbi
        app.on_key(KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE));
        assert_eq!(app.p2_engine_backend, P2EngineBackend::BuiltInAi);
        app.on_key(KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE));
        assert!(matches!(
            app.p2_engine_backend,
            P2EngineBackend::LocalQbtEngine { .. }
        ));
        app.on_key(KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE));
        assert!(matches!(
            app.p2_engine_backend,
            P2EngineBackend::CustomQbi { .. }
        ));

        // 4. Launching Free Battle against nonexistent QBI binary must NOT panic or hang:
        //    automatically falls back to built-in fair AI with a clear status warning!
        app.menu_first_player = FirstPlayerChoice::Ai;
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Tabletop);
        assert!(!app.active_match_uses_qbi);
        assert!(app.qbi_client.is_none());
        assert!(app.status_line.contains("回退内置 AI"));

        // Commit Mulligan -> P2 (built-in AI fallback) takes turn cleanly without hanging!
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.game.phase, Phase::Playing);
        assert_eq!(app.game.turn, Player::P1);

        let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
        term.draw(|f| render(f, &mut app)).unwrap();
        assert_uniform_board(&app, 120, 40);
        let snap = buffer_to_string(term.backend());
        assert_no_banned_symbols(&snap, "QBI Fallback Tabletop");
    }

    #[test]
    fn kalm_tutorial_five_lessons_guided_lock_hint_persistence_and_uniform_grid() {
        use crate::app::{MenuItem, PlayInputState};
        use crate::storage::SaveStore;
        use crate::theme::ThemeId;
        use qbt_core::{TUTORIAL_LESSON_COUNT, TutorialExpectedAction};
        use std::time::{Duration, SystemTime, UNIX_EPOCH};

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let data_dir = std::env::temp_dir().join(format!(
            "qbt_tui_kalm_tutorial_{}_{}",
            std::process::id(),
            nanos
        ));
        let _ = std::fs::remove_dir_all(&data_dir);
        std::fs::create_dir_all(&data_dir).unwrap();

        let mut app =
            App::new_with_cli_opts(None, Some(data_dir.clone()), Some(Locale::ZhCn), None, None);

        // 1. Play Hub briefing for KalmTutorial renders cleanly across sizes & 4 locales
        app.open_menu();
        app.select_hub_item(MenuItem::KalmTutorial);
        for locale in Locale::ALL {
            app.locale = locale;
            let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Tutorial Lobby {locale:?}"));
        }
        app.locale = Locale::ZhCn;

        // 2. Press '?' from lobby -> opens RB Tutorial Select syllabus -> Enter starts Lesson 1/5
        app.on_key(KeyEvent::new(KeyCode::Char('?'), KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Tutorial);
        assert_eq!(app.tutorial_view, TutorialView::Select);
        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, "Tutorial Select Dossier");
            assert_eq!(
                app.hit_map.tutorial_select_rows.len(),
                TUTORIAL_LESSON_COUNT
            );
            assert!(app.hit_map.tutorial_select_btn_start.is_some());
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.tutorial_view, TutorialView::Play);
        assert_eq!(
            app.tutorial_play.as_ref().unwrap().session.lesson_index(),
            0
        );

        // 3. Deviating from guided action triggers a gentle TutorialHint WITHOUT mutating Game state
        let game_before_deviation = app.tutorial_play.as_ref().unwrap().session.game().clone();
        app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
        {
            let play = app.tutorial_play.as_ref().unwrap();
            assert!(
                play.last_hint.is_some(),
                "Passing during Lesson 1 step 1 must yield a gentle TutorialHint"
            );
            assert_eq!(
                play.session.game(),
                &game_before_deviation,
                "Deviation must not mutate underlying tutorial Game"
            );
            assert_eq!(play.session.step_index(), 0);
        }

        // Render with active hint banner and verify zero banned symbols & uniform board
        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            assert_uniform_board(&app, 120, 40);
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, "Tutorial Active Hint");
        }

        // Also test Rebirth two-stage input lock: in SelectCard, Up/Down never jumps into board
        assert_eq!(
            app.tutorial_play.as_ref().unwrap().play_state,
            PlayInputState::SelectCard
        );
        app.on_key(KeyEvent::new(KeyCode::Up, KeyModifiers::NONE));
        assert_eq!(
            app.tutorial_play.as_ref().unwrap().play_state,
            PlayInputState::SelectCard
        );

        // 4. Play through ALL 5 official Kalm Tutorial lessons strictly via keyboard interaction
        for expected_lesson in 0..TUTORIAL_LESSON_COUNT {
            assert_eq!(app.screen, ScreenMode::Tutorial);
            assert_eq!(
                app.tutorial_play.as_ref().unwrap().session.lesson_index(),
                expected_lesson
            );

            // Multi-size (including 80x24 & odd 121x41) uniform board + zero banned symbols check
            for (w, h) in [(80, 24), (100, 30), (120, 40), (160, 50), (121, 41)] {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut app)).unwrap();
                assert_uniform_board(&app, w, h);
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(
                    &snap,
                    &format!("Tutorial L{} ({w},{h})", expected_lesson + 1),
                );
            }

            // Execute each guided step in this lesson
            while !app
                .tutorial_play
                .as_ref()
                .unwrap()
                .session
                .is_lesson_complete()
            {
                let expected = app
                    .tutorial_play
                    .as_ref()
                    .unwrap()
                    .session
                    .current_step()
                    .unwrap()
                    .expected;
                match expected {
                    TutorialExpectedAction::Play {
                        hand_index,
                        row,
                        col,
                    } => {
                        // Select the guided hand slot and lock into PlaceCard
                        app.tutorial_play.as_mut().unwrap().hand_cursor = hand_index;
                        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
                        assert_eq!(
                            app.tutorial_play.as_ref().unwrap().play_state,
                            PlayInputState::PlaceCard
                        );
                        // Verify PlaceCard bottom-row Down lock never drops back to SelectCard
                        app.tutorial_play.as_mut().unwrap().board_row = 2;
                        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
                        assert_eq!(
                            app.tutorial_play.as_ref().unwrap().play_state,
                            PlayInputState::PlaceCard
                        );
                        // Aim at target cell and confirm play
                        {
                            let play = app.tutorial_play.as_mut().unwrap();
                            play.board_row = row;
                            play.board_col = col;
                        }
                        app.tick(Duration::from_millis(500));
                        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
                        assert!(
                            app.tutorial_play.as_ref().unwrap().last_hint.is_none(),
                            "Guided play in lesson {} should succeed cleanly",
                            expected_lesson + 1
                        );
                    }
                    TutorialExpectedAction::Pass => {
                        app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
                    }
                }
            }

            // Lesson clear overlay renders cleanly across all 4 locales & 6 themes
            assert!(
                app.storage.is_tutorial_lesson_completed(expected_lesson),
                "Lesson {} completion must persist immediately",
                expected_lesson + 1
            );
            for locale in Locale::ALL {
                app.locale = locale;
                let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
                term.draw(|f| render(f, &mut app)).unwrap();
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(
                    &snap,
                    &format!("Tutorial Clear L{} {locale:?}", expected_lesson + 1),
                );
            }
            app.locale = Locale::ZhCn;

            if expected_lesson == TUTORIAL_LESSON_COUNT - 1 {
                // Lesson 5 final score matches spec (P1 8 vs P2 5)
                let score = app.tutorial_play.as_ref().unwrap().session.score();
                assert_eq!(score.scores, [8, 5]);
                // Check all 6 retro themes on the graduation overlay
                for theme in ThemeId::ALL {
                    app.theme = theme;
                    let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
                    term.draw(|f| render(f, &mut app)).unwrap();
                    let snap = buffer_to_string(term.backend());
                    assert_no_banned_symbols(&snap, &format!("Tutorial Grad {theme:?}"));
                }
                app.theme = ThemeId::Wireframe;
            }

            // Press Enter: Lessons 1..4 advance to next lesson; Lesson 5 jumps to Kalm opener vs Nene!
            app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        }

        // 5. After graduating Lesson 5, Enter launched the Kalm World Tour debut match vs Nene
        assert_eq!(
            app.storage.tutorial_completed_count(),
            TUTORIAL_LESSON_COUNT
        );
        assert!(app.storage.is_tutorial_all_completed());
        assert_eq!(app.screen, ScreenMode::Tabletop);
        assert_eq!(
            app.active_opponent_npc_id.as_deref(),
            Some("nene"),
            "Graduation CTA must launch Kalm World Tour debut match against Nene"
        );

        // 6. Reload save.v1.json from disk and verify 5/5 completion persisted
        let reloaded = SaveStore::load(Some(data_dir.clone()));
        assert!(reloaded.last_error.is_none());
        assert_eq!(reloaded.tutorial_completed_count(), TUTORIAL_LESSON_COUNT);
        assert!(reloaded.is_tutorial_all_completed());

        let _ = std::fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn finished_overlay_three_buttons_keyboard_gamepad_and_mouse_hover() {
        use crate::input::{AnimSpeed, GamepadButtonToken};
        use crossterm::event::{MouseEvent, MouseEventKind};

        fn enter_finished_match(app: &mut App) {
            app.controls.anim_speed = AnimSpeed::Instant;
            app.start_preset_match(true);
            app.commit_mulligan();
            pass_with_catalog(&mut app.game, Player::P1, app.catalog).unwrap();
            if app.game.phase != Phase::Finished {
                pass_with_catalog(&mut app.game, Player::P2, app.catalog).unwrap();
            }
            assert_eq!(app.game.phase, Phase::Finished);
            app.show_finished_overlay = true;
            app.finished_cursor = 0;
        }

        // 1. Pure keyboard: MoveRight -> Confirm enters Replay!
        let mut app = App::new();
        enter_finished_match(&mut app);
        for (w, h) in [(80, 24), (100, 30), (120, 40), (160, 50), (121, 41)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            assert_uniform_board(&app, w, h);
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Finished ButtonBar ({w},{h})"));
        }
        assert_eq!(app.finished_cursor, 0);
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.finished_cursor, 1);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(
            app.screen,
            ScreenMode::Replay,
            "Finished overlay button #1 must enter Replay via pure keyboard"
        );

        // 2. Pure keyboard: MoveRight twice -> Confirm returns to Menu!
        enter_finished_match(&mut app);
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.finished_cursor, 2);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(
            app.screen,
            ScreenMode::Menu,
            "Finished overlay button #2 must return to Menu via pure keyboard"
        );

        // 3. Multi-protocol gamepad: DPadRight -> South enters Replay!
        enter_finished_match(&mut app);
        app.on_gamepad_button(GamepadButtonToken::DPadRight);
        assert_eq!(app.finished_cursor, 1);
        app.on_gamepad_button(GamepadButtonToken::South);
        assert_eq!(
            app.screen,
            ScreenMode::Replay,
            "Gamepad DPadRight + South on Finished overlay must enter Replay"
        );

        // 4. Mouse hover over buttons #1 and #2 syncs `finished_cursor` live!
        enter_finished_match(&mut app);
        let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
        term.draw(|f| render(f, &mut app)).unwrap();
        let r_replay = app.hit_map.finished_btn_replay.unwrap();
        let r_menu = app.hit_map.finished_btn_menu.unwrap();
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Moved,
            column: r_replay.x + 1,
            row: r_replay.y + 1,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.finished_cursor, 1);
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Moved,
            column: r_menu.x + 1,
            row: r_menu.y + 1,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.finished_cursor, 2);
    }

    #[test]
    fn carnival_result_and_tutorial_complete_button_bars_keyboard_and_hover() {
        use crate::screens::carnival::CarnivalView;
        use crossterm::event::{MouseEvent, MouseEventKind};
        use qbt_core::TutorialExpectedAction;

        // 1. Card Carnival result overlay 4-button ButtonBar (Retry / Next / QBP1 / List)
        let mut app = App::new();
        app.open_carnival();
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.carnival_view, CarnivalView::Play);

        // Pass immediately -> Failed result overlay with cursor on 0 (Retry)
        app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, "Carnival Result ButtonBar");
            assert_eq!(app.hit_map.carnival_result_btns.len(), 4);
        }
        assert_eq!(app.carnival_play.as_ref().unwrap().result_cursor, 0);

        // Navigate Right twice -> button #2 (Export QBP1) -> Confirm exports valid QBP1-
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.carnival_play.as_ref().unwrap().result_cursor, 1);
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.carnival_play.as_ref().unwrap().result_cursor, 2);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(
            app.carnival_play
                .as_ref()
                .and_then(|p| p.last_export_code.as_deref())
                .is_some_and(|c| c.starts_with("QBP1-"))
        );

        // Navigate Right -> button #3 (Back to List) -> Confirm returns to Carnival Select!
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.carnival_play.as_ref().unwrap().result_cursor, 3);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.carnival_view, CarnivalView::Select);

        // 2. Kalm Tutorial Lesson Complete overlay 3-button ButtonBar + hover sync
        app.open_tutorial();
        while !app
            .tutorial_play
            .as_ref()
            .unwrap()
            .session
            .is_lesson_complete()
        {
            let exp = app
                .tutorial_play
                .as_ref()
                .unwrap()
                .session
                .current_step()
                .unwrap()
                .expected;
            if let TutorialExpectedAction::Play {
                hand_index,
                row,
                col,
            } = exp
            {
                app.tutorial_play.as_mut().unwrap().hand_cursor = hand_index;
                app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
                {
                    let play = app.tutorial_play.as_mut().unwrap();
                    play.board_row = row;
                    play.board_col = col;
                }
                app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
            }
        }
        assert_eq!(app.tutorial_play.as_ref().unwrap().complete_cursor, 0);
        // Right -> button #1 (Retry) -> Confirm resets Lesson 1 to step 0!
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.tutorial_play.as_ref().unwrap().complete_cursor, 1);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(
            !app.tutorial_play
                .as_ref()
                .unwrap()
                .session
                .is_lesson_complete()
        );
        assert_eq!(app.tutorial_play.as_ref().unwrap().session.step_index(), 0);

        // Complete Lesson 1 again, hover button #2 (Lobby), confirm -> Menu!
        while !app
            .tutorial_play
            .as_ref()
            .unwrap()
            .session
            .is_lesson_complete()
        {
            let exp = app
                .tutorial_play
                .as_ref()
                .unwrap()
                .session
                .current_step()
                .unwrap()
                .expected;
            app.tutorial_submit_action(exp);
        }
        let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
        term.draw(|f| render(f, &mut app)).unwrap();
        let r_menu = app.hit_map.tutorial_btn_menu.unwrap();
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Moved,
            column: r_menu.x + 1,
            row: r_menu.y + 1,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.tutorial_play.as_ref().unwrap().complete_cursor, 2);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Menu);
    }

    #[test]
    fn mulligan_pure_keyboard_and_gamepad_button_bar_flow() {
        use crate::input::{AnimSpeed, GamepadButtonToken};

        let mut app = App::new();
        app.controls.anim_speed = AnimSpeed::Instant;
        app.start_preset_match(true);
        assert_eq!(app.game.phase, Phase::Mulligan);
        assert!(!app.mulligan_focus_buttons);

        // Cancel during Mulligan opens Pause Menu (no accidental exit!)
        app.on_gamepad_button(GamepadButtonToken::East);
        assert!(app.pause_menu_open);
        app.on_gamepad_button(GamepadButtonToken::East);
        assert!(!app.pause_menu_open);
        assert_eq!(app.game.phase, Phase::Mulligan);

        // Down steps into bottom 2-button ButtonBar (default cursor 1 = Confirm)
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        assert!(app.mulligan_focus_buttons);
        assert_eq!(app.mulligan_btn_cursor, 1);

        // Left -> button #0 (Select All) -> Confirm marks all 5 cards!
        app.on_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE));
        assert_eq!(app.mulligan_btn_cursor, 0);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.mulligan_marks.iter().all(|&m| m));

        // Render focused bottom ButtonBar across sizes with zero banned symbols
        for (w, h) in [(80, 24), (120, 40)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            assert_uniform_board(&app, w, h);
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Mulligan ButtonBar ({w},{h})"));
            assert!(app.hit_map.mulligan_btn_toggle_all.is_some());
            assert!(app.hit_map.mulligan_btn_confirm.is_some());
        }

        // Right -> button #1 (Commit Mulligan) -> Gamepad South starts Playing!
        app.on_gamepad_button(GamepadButtonToken::DPadRight);
        assert_eq!(app.mulligan_btn_cursor, 1);
        app.on_gamepad_button(GamepadButtonToken::South);
        assert_eq!(app.game.phase, Phase::Playing);
    }

    #[test]
    fn custom_rebind_end_to_end_across_finished_tour_mulligan_and_pause() {
        use crate::input::{AnimSpeed, KeyToken, RebindableAction};

        let mut app = App::new();
        app.controls.anim_speed = AnimSpeed::Instant;
        // Rebind Confirm -> 'z', Cancel -> 'x', MoveRight -> 'o', MoveDown -> 'u'
        app.controls
            .rebind_keyboard(RebindableAction::Confirm, KeyToken::Char('z'));
        app.controls
            .rebind_keyboard(RebindableAction::Cancel, KeyToken::Char('x'));
        app.controls
            .rebind_keyboard(RebindableAction::MoveRight, KeyToken::Char('o'));
        app.controls
            .rebind_keyboard(RebindableAction::MoveDown, KeyToken::Char('u'));

        // 1. World Tour (classic dossier): custom MoveRight ('o') switches region; custom Cancel ('x') returns to Map -> Menu
        app.open_tour();
        assert_eq!(app.screen, ScreenMode::Tour);
        app.on_key(KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE));
        let region_before = app.tour_region_idx;
        app.on_key(KeyEvent::new(KeyCode::Char('o'), KeyModifiers::NONE));
        assert_ne!(
            app.tour_region_idx, region_before,
            "Custom MoveRight must work on World Tour"
        );
        app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        assert_eq!(
            app.tour_view,
            crate::app::TourViewMode::WorldMap,
            "Custom Cancel in Region Dossier must return to Gaia World Map"
        );
        app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        assert_eq!(
            app.screen,
            ScreenMode::Menu,
            "Custom Cancel on World Map must return from World Tour to Menu"
        );

        // 2. Mulligan: custom MoveDown ('u') -> custom Confirm ('z') starts match!
        app.start_preset_match(true);
        assert_eq!(app.game.phase, Phase::Mulligan);
        app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
        assert!(app.mulligan_focus_buttons);
        app.on_key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::NONE));
        assert_eq!(
            app.game.phase,
            Phase::Playing,
            "Custom MoveDown + Confirm must commit Mulligan"
        );

        // 3. Pause Menu: custom Cancel ('x') opens pause, custom MoveDown ('u') navigates, 'x' closes!
        app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        assert!(app.pause_menu_open);
        assert_eq!(app.pause_menu_cursor, 0);
        app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
        assert_eq!(app.pause_menu_cursor, 1);
        app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        assert!(!app.pause_menu_open);

        // 4. Finished Overlay: custom MoveRight ('o') -> button #1 (Replay) -> custom Confirm ('z')!
        pass_with_catalog(&mut app.game, Player::P1, app.catalog).unwrap();
        if app.game.phase != Phase::Finished {
            pass_with_catalog(&mut app.game, Player::P2, app.catalog).unwrap();
        }
        assert_eq!(app.game.phase, Phase::Finished);
        app.show_finished_overlay = true;
        app.finished_cursor = 0;
        app.on_key(KeyEvent::new(KeyCode::Char('o'), KeyModifiers::NONE));
        assert_eq!(app.finished_cursor, 1);
        app.on_key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::NONE));
        assert_eq!(
            app.screen,
            ScreenMode::Replay,
            "Custom MoveRight + Confirm on Finished overlay must enter Replay"
        );
    }

    #[test]
    fn title_screen_five_items_play_hub_three_categories_and_cancel_back() {
        use crate::app::{HubCategory, MenuItem, TitleItem};
        use crate::input::GamepadButtonToken;
        use crate::theme::ThemeId;

        let mut app = App::new();
        assert_eq!(
            app.screen,
            ScreenMode::Title,
            "Default launch must open ceremonial Title Screen"
        );
        assert_eq!(TitleItem::ALL.len(), 5);

        // 1. Render Title Screen across all 4 target sizes, 4 locales & 6 themes
        for locale in Locale::ALL {
            app.locale = locale;
            for (w, h) in [(80, 24), (100, 30), (120, 40), (160, 50)] {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut app)).unwrap();
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(&snap, &format!("Title {locale:?} ({w},{h})"));
                assert_eq!(app.hit_map.title_items.len(), 5);
                assert!(app.hit_map.title_btn_locale.is_some());
                assert!(snap.contains("QUEEN'S BLOOD"));
            }
        }
        app.locale = Locale::ZhCn;
        for theme in ThemeId::ALL {
            app.theme = theme;
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Title {theme:?}"));
        }
        app.theme = ThemeId::Wireframe;

        // 2. Pure keyboard/gamepad cycle across all 5 Title items & enter Play Hub
        for expected in [1, 2, 3, 4, 0] {
            app.on_gamepad_button(GamepadButtonToken::DPadDown);
            assert_eq!(app.title_cursor, expected);
        }
        app.on_gamepad_button(GamepadButtonToken::South);
        assert_eq!(app.screen, ScreenMode::Menu);
        assert_eq!(app.hub_category, HubCategory::Story);

        // 3. Cycle all 3 Play Hub categories via Right / RB / LB and check clean item counts & zero legacy clutter
        let expected_tabs = [
            (HubCategory::Story, 5usize),
            (HubCategory::Arcade, 4usize),
            (HubCategory::Workshop, 2usize),
        ];
        for (idx, (cat, expected_len)) in expected_tabs.iter().enumerate() {
            assert_eq!(app.hub_category, *cat);
            for (w, h) in [(80, 24), (100, 30), (120, 40), (160, 50)] {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut app)).unwrap();
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(&snap, &format!("PlayHub {cat:?} ({w},{h})"));
                assert_eq!(app.hit_map.hub_category_tabs.len(), 3);
                assert_eq!(app.hit_map.menu_items.len(), *expected_len);
                assert!(
                    !snap.contains("[0]样张") && !snap.contains("5+..."),
                    "PlayHub {cat:?} ({w},{h}) must not contain legacy clutter"
                );
            }
            if idx + 1 < expected_tabs.len() {
                app.on_gamepad_button(GamepadButtonToken::RightBumper);
            }
        }

        // Switch back to Arcade -> select DailyChallenge -> enter -> Esc returns to Play Hub preserving Arcade!
        app.on_gamepad_button(GamepadButtonToken::LeftBumper);
        assert_eq!(app.hub_category, HubCategory::Arcade);
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        assert_eq!(app.current_menu_item(), MenuItem::DailyChallenge);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Daily);
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Menu);
        assert_eq!(app.hub_category, HubCategory::Arcade);
        assert_eq!(app.current_menu_item(), MenuItem::DailyChallenge);

        // Press Cancel (Gamepad East) from Play Hub -> returns cleanly to Title Screen!
        app.on_gamepad_button(GamepadButtonToken::East);
        assert_eq!(app.screen, ScreenMode::Title);
    }

    #[test]
    fn codex_and_gallery_dual_tab_switch_and_return_to_title() {
        use crate::input::GamepadButtonToken;

        let mut app = App::new();
        assert_eq!(app.screen, ScreenMode::Title);

        // Move to item #1 ("Decks & Codex") and open
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Codex);

        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            assert_eq!(app.hit_map.collection_tabs.len(), 2);
            assert_no_banned_symbols(&buffer_to_string(term.backend()), "Codex DualTab");
        }

        // Switch Codex -> Gallery via Gamepad RB (NextTab)
        app.on_gamepad_button(GamepadButtonToken::RightBumper);
        assert_eq!(app.screen, ScreenMode::Gallery);

        let codex_tab_rect = {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            assert_eq!(app.hit_map.collection_tabs.len(), 2);
            assert_no_banned_symbols(&buffer_to_string(term.backend()), "Gallery DualTab");
            app.hit_map.collection_tabs[0].1
        };

        // Click Codex tab to return to Codex
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: codex_tab_rect.x + 1,
            row: codex_tab_rect.y,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.screen, ScreenMode::Codex);

        // Press Esc -> returns straight back to Title Screen!
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Title);
    }

    #[test]
    fn title_settings_center_live_theme_locale_anim_and_persistence() {
        use crate::input::AnimSpeed;
        use crate::renderer::halfblock::{BackdropMode, GraphicsMode};
        use crate::storage::SaveStore;
        use crate::theme::ThemeId;

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("qbt_w16_settings_{}_{stamp}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        let mut app = App::new_with_dirs(None, Some(dir.clone()));
        assert_eq!(app.screen, ScreenMode::Title);

        // Select item #3 ("Settings") on Title Screen and confirm
        app.title_cursor = 3;
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.controls_open);

        // Row 0: Locale ZhCn -> ZhTw
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.locale, Locale::ZhTw);
        // Row 1: Theme QueensBlood -> Wireframe -> FF7Classic
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.theme, ThemeId::Wireframe);
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.theme, ThemeId::FF7Classic);
        // Row 2: Graphics Halfblock -> TextOnly
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.graphics, GraphicsMode::TextOnly);
        // Row 3: Backdrop SubtleFrame -> TerminalNative
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.backdrop, BackdropMode::TerminalNative);
        // Row 4: AnimSpeed Normal -> Fast
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.controls.anim_speed, AnimSpeed::Fast);

        // Render unified Settings Center across all 4 sizes with 3 footer buttons & zero banned symbols
        for (w, h) in [(80, 24), (100, 30), (120, 40), (160, 50)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Settings Center ({w},{h})"));
            assert_eq!(app.hit_map.controls_footer_btns.len(), 3);
        }

        // Tab to footer ButtonBar -> default Save & Close (btn 2) -> Enter closes cleanly
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert!(app.controls_focus_bar);
        assert_eq!(app.controls_btn_cursor, 2);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(!app.controls_open);

        // Verify all 5 settings persisted cleanly to save.v1.json!
        let reloaded = SaveStore::load(Some(dir.clone()));
        assert_eq!(reloaded.data.locale, Locale::ZhTw);
        assert_eq!(reloaded.data.theme, ThemeId::FF7Classic);
        assert_eq!(reloaded.data.graphics, GraphicsMode::TextOnly);
        assert_eq!(reloaded.data.backdrop, BackdropMode::TerminalNative);
        assert_eq!(reloaded.data.controls.anim_speed, AnimSpeed::Fast);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_bar_never_clips_mid_token_and_replace_badge_high_contrast() {
        use crate::theme::ThemeId;
        use ratatui::style::Color;

        // Every theme must use a high-contrast color for `⇄` (never dark ANSI Magenta or Black)
        for theme in ThemeId::ALL {
            let pal = theme.palette();
            assert_ne!(
                pal.replace_badge,
                Color::Magenta,
                "Theme {theme:?} replace_badge must not use dark ANSI Magenta"
            );
            assert_ne!(pal.replace_badge, Color::Black);
        }

        let mut app = App::new();
        for locale in Locale::ALL {
            app.locale = locale;
            for (w, h) in [(80, 24), (100, 30), (120, 40), (160, 50)] {
                // Check Title Screen and Play Hub status bars for zero mid-token clipping
                for open_hub in [false, true] {
                    if open_hub {
                        app.open_menu();
                    } else {
                        app.open_title();
                    }
                    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                    term.draw(|f| render(f, &mut app)).unwrap();
                    let last_row = rect_to_text(term.backend().buffer(), Rect::new(0, h - 1, w, 1));
                    let trimmed = last_row.trim_end();
                    assert!(
                        !trimmed.ends_with("[Q]退") && !trimmed.ends_with("[Esc]返"),
                        "Status bar at ({w},{h}) {locale:?} clipped mid-token: {trimmed:?}"
                    );
                    assert_no_banned_symbols(trimmed, &format!("StatusBar ({w},{h})"));
                }
            }
        }
    }

    #[test]
    fn royal_title_screen_showcase_card_sync_no_debug_log_and_ember_clock() {
        use crate::input::AnimSpeed;
        use crate::theme::ThemeId;
        use std::time::Duration;

        let mut app = App::new();
        assert_eq!(app.screen, ScreenMode::Title);
        assert_eq!(app.theme, ThemeId::QueensBlood);
        let qb = ThemeId::QueensBlood.palette();

        // 1. Stepping through all 5 Title menu items dynamically swaps the right physical showcase card
        let expected_cards = ["#145", "#", "#143", "#012", "#086"];
        for (idx, expected_id_marker) in expected_cards.iter().enumerate() {
            app.title_cursor = idx;
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let buf = term.backend().buffer();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Royal Title item {idx}"));
            // Multi-row solid block logo must be present (not single plain line)
            assert!(
                snap.contains("▄███▄"),
                "Title Screen must render solid halfblock QUEEN'S BLOOD logo"
            );
            // Must NEVER leak startup debug log onto Title Screen
            assert!(
                !snap.contains("已加载 166 卡") && !snap.contains("Loaded 166"),
                "Title Screen must NEVER emit debug sprite count log"
            );
            // Focused row must paint full-row royal crimson inverted highlight strip + gold left bar `▌`
            let row_rect = app.hit_map.title_items[idx].1;
            assert_eq!(buf[(row_rect.x, row_rect.y)].symbol(), "▌");
            assert_eq!(buf[(row_rect.x, row_rect.y)].bg, qb.select_bg);
            assert_eq!(
                buf[(row_rect.x + row_rect.width - 1, row_rect.y)].bg,
                qb.select_bg
            );
            // Right physical showcase card displays expected card #ID
            assert!(
                snap.contains(expected_id_marker),
                "Title focus {idx} showcase card must contain {expected_id_marker}"
            );
        }

        // 2. All 4 target sizes (80x24 .. 160x50) × 7 themes render cleanly with zero debug log & zero banned symbols
        for theme in ThemeId::ALL {
            app.theme = theme;
            for (w, h) in [(80, 24), (100, 30), (120, 40), (160, 50)] {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut app)).unwrap();
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(&snap, &format!("Royal Title {theme:?} ({w},{h})"));
                assert!(
                    snap.contains("▄███▄"),
                    "Even {w}x{h} must render block logo"
                );
                assert!(
                    !snap.contains("已加载 166 卡"),
                    "Title ({w},{h}) must never leak debug status_line"
                );
            }
        }

        // 3. Ambient ember clock advances in Normal speed and stays frozen in Instant speed
        app.theme = ThemeId::QueensBlood;
        app.controls.anim_speed = AnimSpeed::Normal;
        assert_eq!(app.ambient_elapsed_ms, 0);
        app.tick(Duration::from_millis(240));
        assert_eq!(app.ambient_elapsed_ms, 240);
        app.controls.anim_speed = AnimSpeed::Instant;
        app.tick(Duration::from_millis(500));
        assert_eq!(
            app.ambient_elapsed_ms, 240,
            "Ambient ember clock must freeze when AnimSpeed::Instant"
        );
    }

    #[test]
    fn wave17_six_modes_rb_dossier_7_themes_4_locales_and_odd_sizes() {
        use crate::app::GoldSaucerTab;
        use crate::theme::ThemeId;

        let sizes = [
            (80, 24),
            (85, 25),
            (100, 30),
            (111, 33),
            (120, 40),
            (160, 50),
        ];

        let mut app = App::new();
        app.career_mode = false;

        // 1. Verify all 6 modes render cleanly across all 7 themes & 6 sizes (incl. 80x24 & odd)
        for theme in ThemeId::ALL {
            app.theme = theme;
            let pal = theme.palette();

            // World Tour (Region Dossier view)
            app.open_tour();
            app.toggle_tour_view_mode();
            for &(w, h) in &sizes {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut app)).unwrap();
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(&snap, &format!("W17 Tour {theme:?} ({w},{h})"));
                assert!(!app.hit_map.tour_rows.is_empty());
                assert!(app.hit_map.tour_btn_start.is_some());
                assert!(app.hit_map.tour_btn_deck.is_some());
                assert!(app.hit_map.tour_btn_edit_deck.is_some());
                if (w, h) == (120, 40) {
                    // Full-row highlight bar + First-Victory Reward Card section
                    let row0 = app.hit_map.tour_rows[0].1;
                    assert_eq!(term.backend().buffer()[(row0.x, row0.y)].symbol(), "▌");
                    assert_eq!(term.backend().buffer()[(row0.x, row0.y)].bg, pal.select_bg);
                    assert!(
                        snap.contains("首次获胜战利品") && snap.contains("#"),
                        "Tour dossier must render reward card section"
                    );
                }
            }

            // Gold Saucer (both Challenges & Survival tabs)
            app.open_gold_saucer();
            for tab in [GoldSaucerTab::Challenges, GoldSaucerTab::Survival] {
                app.gold_saucer_tab = tab;
                app.gold_saucer_cursor = 0;
                for &(w, h) in &sizes {
                    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                    term.draw(|f| render(f, &mut app)).unwrap();
                    let snap = buffer_to_string(term.backend());
                    assert_no_banned_symbols(
                        &snap,
                        &format!("W17 GoldSaucer {tab:?} {theme:?} ({w},{h})"),
                    );
                    assert!(!app.hit_map.gold_saucer_rows.is_empty());
                    assert!(app.hit_map.gold_saucer_btn_primary.is_some());
                    assert!(app.hit_map.gold_saucer_btn_deck.is_some());
                    if (w, h) == (120, 40) {
                        assert!(
                            snap.contains("战利品") && snap.contains("#"),
                            "Gold Saucer {tab:?} dossier must show reward card section"
                        );
                    }
                }
            }

            // Card Carnival Select
            app.open_carnival();
            for &(w, h) in &sizes {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut app)).unwrap();
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(&snap, &format!("W17 Carnival {theme:?} ({w},{h})"));
                assert!(!app.hit_map.carnival_rows.is_empty());
                assert!(app.hit_map.carnival_btn_start.is_some());
                assert!(app.hit_map.carnival_btn_import.is_some());
                if (w, h) == (120, 40) {
                    assert!(
                        snap.contains("战利品") && snap.contains("#"),
                        "Carnival select dossier must show reward card preview"
                    );
                }
            }

            // Shinra-8 Tournament
            app.open_tournament();
            for &(w, h) in &sizes {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut app)).unwrap();
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(&snap, &format!("W17 Tournament {theme:?} ({w},{h})"));
                assert_eq!(app.hit_map.tournament_rows.len(), 6);
                assert!(app.hit_map.tournament_btn_primary.is_some());
                assert!(app.hit_map.tournament_btn_secondary.is_some());
                assert!(app.hit_map.tournament_btn_deck.is_some());
                if (w, h) == (120, 40) {
                    assert!(
                        snap.contains("夺冠战利品") && snap.contains("#"),
                        "Tournament dossier must show championship reward card"
                    );
                }
            }

            // Daily Challenge
            app.open_daily();
            for &(w, h) in &sizes {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut app)).unwrap();
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(&snap, &format!("W17 Daily {theme:?} ({w},{h})"));
                assert!(!app.hit_map.daily_rows.is_empty());
                assert!(app.hit_map.daily_btn_start.is_some());
                assert!(app.hit_map.daily_btn_deck_mode.is_some());
            }

            // Kalm Tutorial Select
            app.open_tutorial();
            assert_eq!(app.tutorial_view, TutorialView::Select);
            for &(w, h) in &sizes {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut app)).unwrap();
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(&snap, &format!("W17 TutorialSel {theme:?} ({w},{h})"));
                assert_eq!(
                    app.hit_map.tutorial_select_rows.len(),
                    qbt_core::TUTORIAL_LESSON_COUNT
                );
                assert!(app.hit_map.tutorial_select_btn_start.is_some());
                assert!(app.hit_map.tutorial_select_btn_back.is_some());
            }
        }

        // 2. Verify all 4 locales render cleanly across all 6 modes without mid-token clipping
        app.theme = ThemeId::QueensBlood;
        for locale in Locale::ALL {
            app.locale = locale;
            let open_fns: [fn(&mut App); 6] = [
                App::open_tour,
                App::open_gold_saucer,
                App::open_carnival,
                App::open_tournament,
                App::open_daily,
                App::open_tutorial,
            ];
            for open_fn in open_fns {
                open_fn(&mut app);
                for (w, h) in [(80, 24), (100, 30), (120, 40)] {
                    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                    term.draw(|f| render(f, &mut app)).unwrap();
                    let snap = buffer_to_string(term.backend());
                    assert_no_banned_symbols(&snap, &format!("W17 4-Locale {locale:?} ({w},{h})"));
                    let last = rect_to_text(term.backend().buffer(), Rect::new(0, h - 1, w, 1));
                    let trimmed = last.trim_end();
                    assert!(
                        !trimmed.ends_with("[Q]退") && !trimmed.ends_with("[Esc]返"),
                        "Status bar clipped mid-token at ({w},{h}) {locale:?}: {trimmed:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn wave17_contract5_six_modes_mouseless_keyboard_gamepad_and_hitbox_sync() {
        use crate::app::GoldSaucerTab;
        use crate::input::{AnimSpeed, GamepadButtonToken};

        let mut app = App::new();
        app.career_mode = false;
        app.controls.anim_speed = AnimSpeed::Instant;
        let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();

        // 1. World Tour (Region Dossier view): Tab -> ButtonBar -> Right -> Confirm (Deck Picker) -> Cancel -> Mouse click Deck
        app.open_tour();
        app.toggle_tour_view_mode();
        term.draw(|f| render(f, &mut app)).unwrap();
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert!(app.tour_focus_bar);
        app.on_gamepad_button(GamepadButtonToken::DPadRight);
        assert_eq!(app.tour_btn_cursor, 1);
        app.on_gamepad_button(GamepadButtonToken::South);
        assert!(app.deck_picker_open);
        app.on_gamepad_button(GamepadButtonToken::East);
        assert!(!app.deck_picker_open);
        // RB switches region even while ButtonBar was focused
        let prev_reg = app.tour_region_idx;
        app.on_gamepad_button(GamepadButtonToken::RightBumper);
        assert_ne!(app.tour_region_idx, prev_reg);
        // Mouse click rendered tour_btn_deck opens Deck Picker cleanly
        term.draw(|f| render(f, &mut app)).unwrap();
        let deck_rect = app.hit_map.tour_btn_deck.unwrap();
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: deck_rect.x + 1,
            row: deck_rect.y + 1,
            modifiers: KeyModifiers::NONE,
        });
        assert!(app.deck_picker_open);
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));

        // 2. Gold Saucer: RB -> Survival -> Down past 3 rows -> focus ButtonBar -> Right -> Confirm (Deck Picker)
        app.open_gold_saucer();
        assert_eq!(app.gold_saucer_tab, GoldSaucerTab::Challenges);
        app.on_gamepad_button(GamepadButtonToken::RightBumper);
        assert_eq!(app.gold_saucer_tab, GoldSaucerTab::Survival);
        for _ in 0..3 {
            app.on_gamepad_button(GamepadButtonToken::DPadDown);
        }
        assert!(app.gold_saucer_focus_bar);
        app.on_gamepad_button(GamepadButtonToken::DPadRight);
        assert_eq!(app.gold_saucer_btn_cursor, 1);
        app.on_gamepad_button(GamepadButtonToken::South);
        assert!(app.deck_picker_open);
        app.on_gamepad_button(GamepadButtonToken::East);
        assert!(!app.deck_picker_open);

        // 3. Card Carnival Select: Tab -> Right (Import QBP1) -> Confirm -> Cancel -> Left -> Confirm (Play)
        app.open_carnival();
        term.draw(|f| render(f, &mut app)).unwrap();
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert!(app.carnival_select_focus_bar);
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.carnival_select_btn_cursor, 1);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.carnival_import_mode);
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(!app.carnival_import_mode);
        app.on_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(
            app.carnival_view,
            crate::screens::carnival::CarnivalView::Play
        );

        // 4. Shinra-8 Tournament: Tab -> ButtonBar -> Right x2 (Deck) -> Confirm -> Cancel -> Mouse click Start
        app.open_tournament();
        term.draw(|f| render(f, &mut app)).unwrap();
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert!(app.tournament_focus_bar);
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.tournament_btn_cursor, 2);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.deck_picker_open);
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        let pri_rect = app.hit_map.tournament_btn_primary.unwrap();
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: pri_rect.x + 1,
            row: pri_rect.y + 1,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.screen, ScreenMode::Tabletop);

        // 5. Daily Challenge: click date row -> Tab -> ButtonBar -> Right -> Confirm (toggles deck) -> Left -> Confirm (Start)
        app.open_daily();
        term.draw(|f| render(f, &mut app)).unwrap();
        let (target_date, date_rect) = app.hit_map.daily_rows[0];
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: date_rect.x + 1,
            row: date_rect.y,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.daily_selected_date, target_date);
        let shared_before = app.daily_use_shared_deck;
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert!(app.daily_focus_bar);
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.daily_btn_cursor, 1);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_ne!(app.daily_use_shared_deck, shared_before);
        app.on_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Tabletop);

        // 6. Kalm Tutorial Select: Down -> Lesson 2 -> Tab -> Right (Back) -> Confirm -> Play Hub;
        //    reopen -> Mouse click Start button -> TutorialView::Play!
        app.open_tutorial();
        assert_eq!(app.tutorial_view, TutorialView::Select);
        app.on_gamepad_button(GamepadButtonToken::DPadDown);
        assert_eq!(app.tutorial_select_cursor, 1);
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert!(app.tutorial_select_focus_bar);
        app.on_gamepad_button(GamepadButtonToken::DPadRight);
        assert_eq!(app.tutorial_select_btn_cursor, 1);
        app.on_gamepad_button(GamepadButtonToken::South);
        assert_eq!(app.screen, ScreenMode::Menu);

        app.open_tutorial();
        term.draw(|f| render(f, &mut app)).unwrap();
        let start_rect = app.hit_map.tutorial_select_btn_start.unwrap();
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: start_rect.x + 1,
            row: start_rect.y + 1,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.tutorial_view, TutorialView::Play);
    }

    #[test]
    fn wave18_v2_full_matrix_all_screens_7_themes_and_5_sizes() {
        use crate::app::{GoldSaucerTab, HubCategory, MatchKind};
        use crate::input::AnimSpeed;
        use crate::screens::carnival::CarnivalView;
        use crate::theme::ThemeId;

        const MATRIX_SIZES: [(u16, u16); 5] = [(80, 24), (85, 25), (100, 30), (120, 40), (160, 50)];

        // 1. Verify initial status line across all 4 locales leaks ZERO dev debug load logs
        for loc in Locale::ALL {
            let app = App::new_with_dirs_and_lang(None, None, Some(loc));
            for forbidden in ["已加载 166", "已載入 166", "Loaded 166", "166枚読込"] {
                assert!(
                    !app.status_line.contains(forbidden),
                    "startup status_line leaked dev string `{forbidden}` for {loc:?}: {}",
                    app.status_line
                );
            }
        }

        // 2. Verify Pixel Art Iron Rule: opaque .px v2 RGB pixels are NEVER tinted across themes
        {
            let app = App::new();
            let cloud = app.card_def(86).expect("card #086 Cloud exists");
            let spr = app.sprites.resolve(cloud);
            let mut bufs = Vec::new();
            for theme_id in [ThemeId::QueensBlood, ThemeId::Mako, ThemeId::AmberCrt] {
                let th = theme_id.palette();
                let mut buf = ratatui::buffer::Buffer::empty(Rect::new(0, 0, 32, 16));
                crate::renderer::halfblock::render_sprite_on_bg(
                    &mut buf,
                    Rect::new(0, 0, 32, 16),
                    &spr,
                    crate::renderer::halfblock::SpriteSize::Detail24,
                    GraphicsMode::Halfblock,
                    crate::renderer::halfblock::BackdropMode::SubtleFrame,
                    Some(th.card_matte),
                    &cloud.short_name,
                );
                bufs.push((theme_id, buf));
            }
            // Compare all cells where symbol is '▀' or '▄' and both top/bottom pixels are opaque (non-matte):
            // Specifically check the center of the sprite has identical truecolor fg/bg across themes!
            let mut checked_opaque = 0usize;
            for y in 0..16u16 {
                for x in 0..32u16 {
                    let top_px = spr.detail.get(x as usize, (y * 2) as usize);
                    let bot_px = spr.detail.get(x as usize, (y * 2 + 1) as usize);
                    if let (Some(t), Some(b)) = (top_px, bot_px) {
                        let exp_fg = Color::Rgb(t.0, t.1, t.2);
                        let exp_bg = Color::Rgb(b.0, b.1, b.2);
                        for (tid, buf) in &bufs {
                            let cell = &buf[(x, y)];
                            assert_eq!(
                                (cell.fg, cell.bg),
                                (exp_fg, exp_bg),
                                "pixel ({x},{y}) tinted under theme {tid:?}!"
                            );
                        }
                        checked_opaque += 1;
                    }
                }
            }
            assert!(
                checked_opaque > 50,
                "expected >50 opaque sprite pixels verified, got {checked_opaque}"
            );
        }

        // 3. Full Screen × 7 Themes × 5 Sizes Matrix Sweep
        let assert_uniform_cells = |app: &App, label: &str| {
            let first = app.hit_map.board_cells[0][0];
            assert!(
                first.width > 0 && first.height > 0,
                "{label}: board cell (0,0) collapsed to {first:?}"
            );
            assert!(
                first.width <= MAX_CELL_W && first.height <= MAX_CELL_H,
                "{label}: board cell exceeded bounds {first:?}"
            );
            for (r, row_cells) in app.hit_map.board_cells.iter().enumerate().take(ROWS) {
                for (c, &cell) in row_cells.iter().enumerate().take(COLS) {
                    assert_eq!(
                        (cell.width, cell.height),
                        (first.width, first.height),
                        "{label}: tile ({r},{c})={cell:?} != tile (0,0)={first:?}"
                    );
                }
            }
        };

        let check_screen = |app: &mut App, name: &str, check_board: bool| {
            for &theme in &ThemeId::ALL {
                app.theme = theme;
                for &(w, h) in &MATRIX_SIZES {
                    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                    term.draw(|f| render(f, app)).unwrap();
                    let snap = buffer_to_string(term.backend());
                    let ctx = format!("{name} theme={theme:?} {w}x{h}");
                    assert_no_banned_symbols(&snap, &ctx);
                    for bad_leak in ["已加载 166", "已載入 166", "Loaded 166", "166枚読込"]
                    {
                        assert!(
                            !snap.contains(bad_leak),
                            "{ctx}: leaked forbidden dev string `{bad_leak}`"
                        );
                    }
                    let bottom_line = snap.lines().last().unwrap_or("").trim_end();
                    for bad_stub in ["[Q]退", "[Esc]返", "[Esc]退", "[K]设", "[L]语"] {
                        assert!(
                            !bottom_line.ends_with(bad_stub),
                            "{ctx}: bottom status bar clipped mid-token `{bad_stub}` in `{bottom_line}`"
                        );
                    }
                    if check_board {
                        assert_uniform_cells(app, &ctx);
                    }
                }
            }
        };

        let mut app = App::new();
        app.career_mode = false;
        app.controls.anim_speed = AnimSpeed::Instant;

        // 1. Title Screen
        app.screen = ScreenMode::Title;
        check_screen(&mut app, "Title", false);

        // 2. Play Hub (Menu) across categories
        app.screen = ScreenMode::Menu;
        app.hub_category = HubCategory::Story;
        check_screen(&mut app, "PlayHub::Story", false);
        app.hub_category = HubCategory::Arcade;
        check_screen(&mut app, "PlayHub::Arcade", false);

        // 3. Tabletop (Playing demo showcase)
        app.start_demo_showcase();
        check_screen(&mut app, "Tabletop::Playing", true);

        // 4. Tabletop (Mulligan)
        app.start_preset_match(false);
        assert_eq!(app.game.phase, Phase::Mulligan);
        check_screen(&mut app, "Tabletop::Mulligan", true);

        // 5. Tabletop (Finished 3-button scoreboard)
        app.commit_mulligan();
        app.match_kind = MatchKind::FullPreset;
        app.game.phase = Phase::Finished;
        app.show_finished_overlay = true;
        check_screen(&mut app, "Tabletop::Finished", true);

        // 6. World Tour
        app.open_tour();
        check_screen(&mut app, "WorldTour", false);

        // 7. Shinra-8 Tournament
        app.open_tournament();
        check_screen(&mut app, "Tournament", false);

        // 8 & 9. Gold Saucer (Challenges + Survival)
        app.open_gold_saucer();
        app.gold_saucer_tab = GoldSaucerTab::Challenges;
        check_screen(&mut app, "GoldSaucer::Challenges", false);
        app.gold_saucer_tab = GoldSaucerTab::Survival;
        check_screen(&mut app, "GoldSaucer::Survival", false);

        // 10 & 11. Card Carnival (Select + Play)
        app.open_carnival();
        assert_eq!(app.carnival_view, CarnivalView::Select);
        check_screen(&mut app, "Carnival::Select", false);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.carnival_view, CarnivalView::Play);
        check_screen(&mut app, "Carnival::Play", true);

        // 12. Daily Challenge
        app.open_daily();
        check_screen(&mut app, "Daily", false);

        // 13. Mako Draft
        app.open_draft();
        check_screen(&mut app, "MakoDraft", false);

        // 14. Puzzle Workshop
        app.open_workshop();
        check_screen(&mut app, "PuzzleWorkshop", true);

        // 15 & 16. Kalm Tutorial (Select + Play)
        app.open_tutorial();
        assert_eq!(app.tutorial_view, TutorialView::Select);
        check_screen(&mut app, "Tutorial::Select", false);
        app.open_tutorial_lesson(0);
        assert_eq!(app.tutorial_view, TutorialView::Play);
        check_screen(&mut app, "Tutorial::Play", true);

        // 17. Codex & Deck Builder
        app.open_codex();
        check_screen(&mut app, "Codex", false);

        // 18. Pixel Gallery (SingleDetail + GridAll)
        app.open_gallery();
        app.gallery_layout = GalleryLayout::SingleDetail;
        check_screen(&mut app, "Gallery::Single", false);
        app.gallery_layout = GalleryLayout::GridAll;
        check_screen(&mut app, "Gallery::Grid", false);

        // 19. Honor & Stats Hall
        app.open_honor();
        check_screen(&mut app, "Honor", false);

        // 20. Replay Timeline
        app.start_demo_showcase();
        app.open_replay();
        check_screen(&mut app, "Replay", true);

        // 21. Unified System Settings Modal over Title Screen
        app.screen = ScreenMode::Title;
        app.open_controls_modal();
        check_screen(&mut app, "SystemSettingsModal", false);
    }

    #[test]
    fn expedition_legacy_save_preserves_existing_data() {
        let mut data = crate::storage::SaveData::default();
        data.draft_stats.best_score = 123;
        data.defeated_challengers.insert("nene".to_owned());
        let mut old = serde_json::to_value(&data).unwrap();
        let obj = old.as_object_mut().unwrap();
        obj.remove("active_expedition");
        obj.remove("expedition_stats");
        assert_eq!(
            serde_json::from_value::<crate::storage::SaveData>(old).unwrap(),
            data
        );
    }

    #[test]
    fn expedition_all_phases_themes_locales_and_geometry() {
        use crate::{input::InputAction::*, theme::ThemeId};
        use qbt_core::expedition::*;
        fn check(a: &mut App) {
            for l in Locale::ALL {
                a.locale = l;
                for theme in ThemeId::ALL {
                    a.theme = theme;
                    for (w, h) in [(80, 24), (100, 30), (120, 40), (160, 50)] {
                        let snap = render_to_string(a, w, h);
                        assert_no_banned_symbols(&snap, "expedition");
                        if a.expedition_table() {
                            assert_uniform_board(a, w, h);
                        } else {
                            assert!(!snap.contains("] ["), "{snap}");
                        }
                    }
                }
            }
        }
        let mut a = App::new();
        a.open_expedition();
        check(&mut a);
        a.expedition.seed = 43;
        a.on_action(Confirm);
        check(&mut a);
        let base = a.run().clone();
        a.on_action(Confirm);
        assert!(a.expedition.flash_ms > 0);
        check(&mut a);
        a.on_action(Confirm);
        check(&mut a);
        for kind in [
            ExpeditionNodeKind::Camp,
            ExpeditionNodeKind::Shop,
            ExpeditionNodeKind::Event,
            ExpeditionNodeKind::Elite,
        ] {
            let mut s = base.clone();
            s.acts[0].nodes[0].kind = kind;
            s.enter_node(0, a.catalog).unwrap();
            a.storage.data.active_expedition = Some(s);
            a.open_expedition();
            check(&mut a);
        }
        let s = a.storage.data.active_expedition.as_mut().unwrap();
        s.relics.push(MateriaRelicId::ATBBoost);
        s.complete_mulligan(&[], a.catalog).unwrap();
        s.apply_player_move(None, a.catalog).unwrap();
        s.apply_opponent_move(None, a.catalog).unwrap();
        a.open_expedition();
        check(&mut a);
        a.on_action(Confirm);
        check(&mut a);
        a.on_action(Confirm);
        assert_eq!(a.expedition.slot, Some(0));
        check(&mut a);
        for k in [Cancel, InspectBoard, MoveRight, Confirm] {
            a.on_action(k)
        }
        assert_eq!(a.expedition_page(), crate::app::expedition::Page::Relics);
        check(&mut a);
        a.on_action(Confirm);
        check(&mut a);
        a.on_action(MoveRight);
        a.on_action(Confirm);
        check(&mut a);
        for phase in [ExpeditionPhase::Victory, ExpeditionPhase::Defeated] {
            a.storage.data.active_expedition.as_mut().unwrap().phase = phase;
            a.open_expedition();
            check(&mut a);
        }
    }
    #[test]
    fn expedition_pad_checkpoint_and_medals() {
        use crate::{
            input::{GamepadPromptStyle, InputAction::*},
            storage::SaveStore,
        };
        use qbt_core::expedition::*;
        let path = std::env::temp_dir().join(format!(
            "qbt-expedition-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut a = App::new();
        a.storage = SaveStore::load(Some(path.clone()));
        a.open_menu();
        for action in [MoveRight, MoveDown, MoveDown, MoveDown, Confirm] {
            a.on_action(action);
        }
        assert_eq!(a.screen, ScreenMode::Expedition);
        for style in [
            GamepadPromptStyle::Xbox,
            GamepadPromptStyle::PlayStation,
            GamepadPromptStyle::Switch,
        ] {
            a.sync_gamepad_status(style, Some("pad".into()));
            a.on_action(InspectBoard);
            let snap = render_to_string(&mut a, 120, 40);
            assert!(
                snap.contains(a.glyphs().confirm())
                    && !snap.contains("[Enter]")
                    && !snap.contains("] ["),
                "{snap}"
            );
            a.on_action(InspectBoard);
        }
        for action in [MoveRight, Confirm, MoveRight, Confirm, Confirm] {
            a.on_action(action);
        }
        assert!(a.expedition_table());
        assert_eq!(a.run().starter, ExpeditionStarterId::SacrificeChain);
        let saved = a.run().clone();
        assert_eq!(saved.current_node_id, Some(1));
        a.on_action(Cancel);
        a.on_action(MoveUp);
        a.on_action(Confirm);
        assert_eq!(a.screen, ScreenMode::Menu);
        let mut b = App::new();
        b.storage = SaveStore::load(Some(path.clone()));
        b.open_expedition();
        assert_eq!(&saved, b.run());
        assert_eq!(Some(&b.game), saved.game());
        for kind in [
            ExpeditionNodeKind::Camp,
            ExpeditionNodeKind::Shop,
            ExpeditionNodeKind::Event,
        ] {
            let mut s =
                ExpeditionSession::start(41, ExpeditionStarterId::BalancedVanguard).unwrap();
            s.acts[0].nodes[0].kind = kind;
            s.gil = 200;
            b.storage.data.active_expedition = Some(s);
            b.open_expedition();
            b.on_action(Confirm);
            match kind {
                ExpeditionNodeKind::Camp => {
                    b.on_action(MoveRight);
                    b.on_action(MoveRight);
                }
                ExpeditionNodeKind::Shop => {
                    b.on_action(InspectBoard);
                }
                _ => b.on_action(MoveRight),
            }
            b.on_action(Confirm);
            assert_eq!(b.run().phase, ExpeditionPhase::ChooseNode);
            assert_eq!(
                SaveStore::load(Some(path.clone()))
                    .data
                    .active_expedition
                    .as_ref(),
                Some(b.run())
            );
        }
        let s = b.storage.data.active_expedition.as_mut().unwrap();
        s.act_index = 2;
        s.current_node_id = Some(s.acts[2].nodes.last().unwrap().id);
        s.phase = ExpeditionPhase::BattleReward;
        s.pending_reward = Some(BattleReward {
            cards: vec![],
            relics: vec![],
        });
        s.relics = MateriaRelicId::ALL[..10].to_vec();
        b.open_expedition();
        b.on_action(Confirm);
        assert_eq!(b.run().phase, ExpeditionPhase::Victory);
        assert_eq!(b.storage.data.expedition_stats.medals(), [true; 3]);
        b.on_action(MoveRight);
        b.on_action(Confirm);
        assert!(b.expedition.notice.contains("MAKO-"));
        b.on_action(MoveRight);
        b.on_action(Confirm);
        assert_eq!(b.screen, ScreenMode::Menu);
        b.locale = Locale::ZhCn;
        b.open_honor();
        let snap = render_to_string(&mut b, 80, 24);
        for name in ["魔晄征服者", "魔晶石收藏家", "无伤远征王"] {
            assert!(snap.contains(name), "{snap}");
        }
        fs::remove_dir_all(path).unwrap();
    }

    fn render_to_string(app: &mut App, w: u16, h: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        terminal.draw(|f| render(f, app)).unwrap();
        buffer_to_string(terminal.backend())
    }

    #[test]
    fn wave19_dynamic_device_and_rebind_prompts_across_kb_xbox_ps_switch() {
        use crate::app::MatchKind;
        use crate::input::{
            ActiveInputDevice, AnimSpeed, GamepadButtonToken, GamepadPromptStyle, KeyToken,
            RebindableAction,
        };

        let mut app = App::new();
        app.career_mode = false;
        app.controls.anim_speed = AnimSpeed::Instant;
        assert_eq!(app.active_device, ActiveInputDevice::KeyboardMouse);

        // 1. Auto-switch transitions: None -> Some => Gamepad, Key => KB, PadBtn => Gamepad, Some -> None => KB
        app.sync_gamepad_status(GamepadPromptStyle::Xbox, Some("Xbox Controller".into()));
        assert_eq!(app.active_device, ActiveInputDevice::Gamepad);
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        assert_eq!(app.active_device, ActiveInputDevice::KeyboardMouse);
        app.on_gamepad_button(GamepadButtonToken::DPadUp);
        assert_eq!(app.active_device, ActiveInputDevice::Gamepad);
        app.sync_gamepad_status(GamepadPromptStyle::Xbox, None);
        assert_eq!(app.active_device, ActiveInputDevice::KeyboardMouse);

        // 2. Keyboard custom rebind live propagation (Confirm -> F, Pass -> V)
        app.controls
            .rebind_keyboard(RebindableAction::Confirm, KeyToken::Char('f'));
        app.controls
            .rebind_keyboard(RebindableAction::Pass, KeyToken::Char('v'));
        app.screen = ScreenMode::Title;
        let kb_title = render_to_string(&mut app, 120, 40);
        assert!(
            kb_title.contains("[F]"),
            "Title screen should display live rebound Confirm key [F]:\n{kb_title}"
        );
        app.open_tutorial();
        app.tutorial_select_focus_bar = true;
        let kb_tut = render_to_string(&mut app, 120, 40);
        assert!(
            kb_tut.contains("[F]"),
            "Tutorial Select bar & status should display live rebound Confirm key [F]:\n{kb_tut}"
        );

        // 3. Gamepad modes: Xbox, PlayStation, Switch (with swap_confirm_cancel = true)
        app.controls.reset_defaults();
        let profiles = [
            (
                "Xbox",
                GamepadPromptStyle::Xbox,
                false,
                "[A]",
                "[Y]",
                "[Menu]",
            ),
            (
                "PlayStation",
                GamepadPromptStyle::PlayStation,
                false,
                "[×]",
                "[△]",
                "[Opt]",
            ),
            (
                "SwitchSwapped",
                GamepadPromptStyle::Switch,
                true,
                "[A]",
                "[X]",
                "[+]",
            ),
        ];

        for (label, style, swap, expected_confirm, expected_pass, _expected_ctrl) in profiles {
            app.controls.prompt_style = style;
            app.controls.swap_confirm_cancel = swap;
            app.sync_gamepad_status(style, Some(format!("{label} Pad")));
            app.active_device = ActiveInputDevice::Gamepad;

            // Title screen
            app.screen = ScreenMode::Title;
            let title_snap = render_to_string(&mut app, 120, 40);
            assert!(
                !title_snap.contains("[Enter]"),
                "{label} Title must not contain [Enter]:\n{title_snap}"
            );
            assert!(
                title_snap.contains(expected_confirm),
                "{label} Title must show {expected_confirm}:\n{title_snap}"
            );

            // Play Hub (Menu)
            app.open_menu();
            app.hub_focus_bar = true;
            let hub_snap = render_to_string(&mut app, 120, 40);
            assert!(
                !hub_snap.contains("[Enter]"),
                "{label} Play Hub must not contain [Enter]:\n{hub_snap}"
            );
            assert!(
                hub_snap.contains(expected_confirm),
                "{label} Play Hub must show {expected_confirm}:\n{hub_snap}"
            );

            // Tutorial Select + Lesson 5 (PASS step)
            app.open_tutorial();
            app.tutorial_select_focus_bar = true;
            let tut_sel = render_to_string(&mut app, 120, 40);
            assert!(
                !tut_sel.contains("[Enter]"),
                "{label} Tutorial Select must not contain [Enter]:\n{tut_sel}"
            );
            assert!(
                tut_sel.contains(expected_confirm),
                "{label} Tutorial Select focused button must show {expected_confirm}:\n{tut_sel}"
            );
            // Lesson 5 step 0 requires Pass -> verify inline pass glyph adapts!
            app.open_tutorial_lesson(4);
            let tut_pass = render_to_string(&mut app, 120, 40);
            assert!(
                !tut_pass.contains("[Enter]"),
                "{label} Tutorial Lesson 5 must not contain [Enter]:\n{tut_pass}"
            );
            assert!(
                tut_pass.contains(expected_pass),
                "{label} Tutorial Lesson 5 must show dynamic Pass glyph {expected_pass}:\n{tut_pass}"
            );

            // World Tour
            app.open_tour();
            app.tour_focus_bar = true;
            let tour_snap = render_to_string(&mut app, 120, 40);
            assert!(
                !tour_snap.contains("[Enter]"),
                "{label} World Tour must not contain [Enter]:\n{tour_snap}"
            );
            assert!(
                tour_snap.contains(expected_confirm),
                "{label} World Tour must show {expected_confirm}:\n{tour_snap}"
            );

            // Tabletop Finished 3-button overlay + ButtonBar
            app.start_preset_match(false);
            app.commit_mulligan();
            app.match_kind = MatchKind::FullPreset;
            app.game.phase = Phase::Finished;
            app.show_finished_overlay = true;
            app.finished_cursor = 1;
            let fin_snap = render_to_string(&mut app, 120, 40);
            assert!(
                !fin_snap.contains("[Enter]"),
                "{label} Tabletop Finished must not contain [Enter]:\n{fin_snap}"
            );
            assert!(
                fin_snap.contains(expected_confirm),
                "{label} Tabletop Finished focused button must show {expected_confirm}:\n{fin_snap}"
            );
            assert!(
                !fin_snap.contains("[R] "),
                "{label} Tabletop Finished unfocused buttons must hide KB [R] prefix:\n{fin_snap}"
            );
        }
    }

    #[test]
    fn wave19_all_16_screens_status_bar_no_orphan_bracket_and_tutorial_polish() {
        use crate::input::{ActiveInputDevice, AnimSpeed, GamepadPromptStyle};

        let assert_clean_status_bar = |app: &mut App, label: &str| {
            for (w, h) in [(80, 24), (100, 30), (120, 40), (160, 50)] {
                let snap = render_to_string(app, w, h);
                assert_no_banned_symbols(&snap, &format!("{label}@{w}x{h}"));
                let bottom = snap.lines().last().unwrap_or("").trim_end();
                // Verify zero unclosed `[` anywhere on the status bar!
                let mut open_depth: i32 = 0;
                for ch in bottom.chars() {
                    if ch == '[' {
                        open_depth += 1;
                    } else if ch == ']' {
                        open_depth = (open_depth - 1).max(0);
                    }
                }
                assert_eq!(
                    open_depth, 0,
                    "{label}@{w}x{h}: orphan unclosed `[` in bottom bar: `{bottom}`"
                );
                // Left side before ` │ ` must never duplicate hotkey walls
                if let Some((left_part, _right_part)) = bottom.split_once(" │ ") {
                    assert!(
                        !left_part.contains("[↑/↓]")
                            && !left_part.contains("[Tab]底栏")
                            && !left_part.contains("[Enter]"),
                        "{label}@{w}x{h}: left status_line duplicated hotkeys: `{left_part}`"
                    );
                }
            }
        };

        let mut app = App::new();
        app.career_mode = false;
        app.controls.anim_speed = AnimSpeed::Instant;

        // Sweep all 16 screen states in both KB and Gamepad modalities
        for device in [ActiveInputDevice::KeyboardMouse, ActiveInputDevice::Gamepad] {
            app.active_device = device;
            if device == ActiveInputDevice::Gamepad {
                app.controls.prompt_style = GamepadPromptStyle::Xbox;
            }
            let tag = if device == ActiveInputDevice::Gamepad {
                "GP"
            } else {
                "KB"
            };

            app.screen = ScreenMode::Title;
            assert_clean_status_bar(&mut app, &format!("Title-{tag}"));
            app.open_menu();
            assert_clean_status_bar(&mut app, &format!("Menu-{tag}"));
            app.open_tour();
            assert_clean_status_bar(&mut app, &format!("Tour-{tag}"));
            app.open_tournament();
            assert_clean_status_bar(&mut app, &format!("Tournament-{tag}"));
            app.open_gold_saucer();
            assert_clean_status_bar(&mut app, &format!("GoldSaucer-{tag}"));
            app.open_carnival();
            assert_clean_status_bar(&mut app, &format!("CarnivalSelect-{tag}"));
            app.carnival_start_selected();
            assert_clean_status_bar(&mut app, &format!("CarnivalPlay-{tag}"));
            app.open_daily();
            assert_clean_status_bar(&mut app, &format!("Daily-{tag}"));
            app.open_draft();
            assert_clean_status_bar(&mut app, &format!("Draft-{tag}"));
            app.open_workshop();
            assert_clean_status_bar(&mut app, &format!("Workshop-{tag}"));
            app.open_tutorial();
            assert_clean_status_bar(&mut app, &format!("TutorialSelect-{tag}"));
            app.open_tutorial_lesson(0);
            assert_clean_status_bar(&mut app, &format!("TutorialPlay-{tag}"));
            app.open_codex();
            assert_clean_status_bar(&mut app, &format!("Codex-{tag}"));
            app.open_gallery();
            assert_clean_status_bar(&mut app, &format!("Gallery-{tag}"));
            app.open_honor();
            assert_clean_status_bar(&mut app, &format!("Honor-{tag}"));
            app.start_demo_showcase();
            assert_clean_status_bar(&mut app, &format!("Tabletop-{tag}"));
            app.open_replay();
            assert_clean_status_bar(&mut app, &format!("Replay-{tag}"));
        }

        // Kalm Tutorial 120x40 screenshot-proven polish checks across all 4 locales
        app.active_device = ActiveInputDevice::KeyboardMouse;
        let expected_zh_titles = [
            "占格扩张与阵地归属",
            "R1 → R3 棋子升阶与抢格",
            "强化、弱化与摧毁效果",
            "紫色替换卡与力量传承",
            "过牌（PASS）与逐行计分",
        ];
        for loc in [Locale::ZhCn, Locale::ZhTw, Locale::En, Locale::Ja] {
            app.locale = loc;
            app.open_tutorial();
            app.tutorial_select_cursor = 4; // Lesson 5
            let snap = render_to_string(&mut app, 120, 40);
            if loc != Locale::En {
                assert!(
                    !snap.contains("Lesson "),
                    "CJK locale {loc:?} must not leak English `Lesson `:\n{snap}"
                );
            }
            if loc == Locale::ZhCn {
                for t in expected_zh_titles {
                    assert!(
                        snap.contains(t),
                        "Tutorial 120x40 must show complete lesson title `{t}` without ellipsis:\n{snap}"
                    );
                }
                // Verify top quote (overview) != step 1 instruction (zero duplication)
                let lesson5 = qbt_core::TutorialCatalog::embedded().get(4).unwrap();
                let step1 = lesson5.steps[0].instruction(loc);
                let step1_occurrences = snap.matches(&step1[..step1.len().min(24)]).count();
                assert_eq!(
                    step1_occurrences, 1,
                    "Step 1 instruction must not be duplicated in top quote:\n{snap}"
                );
            }
        }

        // Regression check for extra bugs caught in Wave 19:
        // 1) Carnival Select `[F]` cycles chapter filter (not bottom bar focus)
        app.open_carnival();
        let before_filter = app.carnival_filter;
        app.on_key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::NONE));
        assert_ne!(
            app.carnival_filter, before_filter,
            "Pressing [F] on Carnival Select must cycle chapter filter"
        );
        // 2) Tutorial Select `[W]` jumps to World Tour (not hijacked by overlay MoveUp)
        for i in 0..qbt_core::TUTORIAL_LESSON_COUNT {
            app.storage.mark_tutorial_lesson_completed(i);
        }
        app.open_tutorial();
        app.on_key(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE));
        assert_eq!(
            app.screen,
            ScreenMode::Tour,
            "Pressing [W] on Tutorial Select must open World Tour"
        );
    }

    #[test]
    fn wave20_world_map_4_projections_7_themes_4_sizes_and_textonly_matrix() {
        use crate::app::TourViewMode;
        use crate::input::AnimSpeed;
        use crate::theme::ThemeId;
        use crate::widgets::world_map::{MapProjection, biome_rgb};
        use qbt_core::{GaiaBiome, GaiaMapCatalog};

        const MAP_SIZES: [(u16, u16); 4] = [(80, 24), (100, 30), (120, 40), (160, 50)];

        // Verify all 7 themes have clear sea-vs-land contrast across 14 biomes
        for theme in ThemeId::ALL {
            let sea = biome_rgb(theme, GaiaBiome::DeepSea);
            let grass = biome_rgb(theme, GaiaBiome::Grass);
            let snow = biome_rgb(theme, GaiaBiome::Snow);
            let midgar = biome_rgb(theme, GaiaBiome::Midgar);
            assert_ne!(sea, grass, "{theme:?}: DeepSea and Grass must contrast");
            assert_ne!(sea, snow, "{theme:?}: DeepSea and Snow must contrast");
            assert_ne!(sea, midgar, "{theme:?}: DeepSea and Midgar must contrast");
        }

        let mut app = App::new();
        app.career_mode = false;
        app.controls.anim_speed = AnimSpeed::Instant;
        app.open_tour();
        assert_eq!(app.tour_view, TourViewMode::WorldMap);

        // 1. Halfblock matrix: 4 projections × 7 themes × 4 sizes
        for proj in MapProjection::ALL {
            app.tour_map_projection = proj;
            for theme in ThemeId::ALL {
                app.theme = theme;
                app.graphics = GraphicsMode::Halfblock;
                for &(w, h) in &MAP_SIZES {
                    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                    term.draw(|f| render(f, &mut app)).unwrap();
                    let snap = buffer_to_string(term.backend());
                    let ctx = format!("W20 Halfblock {proj:?} {theme:?} ({w}x{h})");
                    assert_no_banned_symbols(&snap, &ctx);
                    // Must draw actual 2x2 Quadrant block terrain cells (`U+2580..=U+259F`) & visible node hitboxes
                    let quad_count = snap
                        .chars()
                        .filter(|&c| ('\u{2580}'..='\u{259F}').contains(&c))
                        .count();
                    assert!(
                        quad_count > 60,
                        "{ctx}: expected >60 Quadrant block terrain cells, got {quad_count}"
                    );
                    assert_eq!(
                        app.hit_map.tour_map_nodes.len(),
                        GaiaMapCatalog::embedded().nodes().len(),
                        "{ctx}: expected all 10 nodes recorded in hit_map"
                    );
                    assert!(
                        app.hit_map
                            .tour_map_nodes
                            .iter()
                            .any(|n| n.node_idx == app.tour_map_node_idx && n.visible),
                        "{ctx}: focused node must be visible"
                    );
                    assert!(
                        app.hit_map.tour_map_btns.len() >= 3,
                        "{ctx}: WorldMap ButtonBar must have at least 3 buttons"
                    );
                }
            }
        }

        // 2. TextOnly fallback across all 4 projections & 4 sizes
        app.theme = ThemeId::QueensBlood;
        app.graphics = GraphicsMode::TextOnly;
        for proj in MapProjection::ALL {
            app.tour_map_projection = proj;
            for &(w, h) in &MAP_SIZES {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut app)).unwrap();
                let snap = buffer_to_string(term.backend());
                let ctx = format!("W20 TextOnly {proj:?} ({w}x{h})");
                assert_no_banned_symbols(&snap, &ctx);
                let terrain_chars = snap
                    .chars()
                    .filter(|c| matches!(c, '~' | '.' | '"' | 'T' | '^' | ':' | '*' | 'M'))
                    .count();
                assert!(
                    terrain_chars > 80,
                    "{ctx}: expected >80 TextOnly terrain glyphs, got {terrain_chars}"
                );
            }
        }
    }

    #[test]
    fn wave20_world_map_2d_nav_projection_cycle_list_toggle_landmarks_and_globe() {
        use crate::app::{TourMapButtonAction, TourViewMode};
        use crate::input::{AnimSpeed, GamepadButtonToken};
        use crate::widgets::world_map::MapProjection;
        use qbt_core::{GaiaLandmarkMode, GaiaMapCatalog};
        use std::time::Duration;

        let map = GaiaMapCatalog::embedded();
        let mut app = App::new();
        app.career_mode = false;
        app.controls.anim_speed = AnimSpeed::Instant;
        app.open_tour();
        assert_eq!(app.screen, ScreenMode::Tour);
        assert_eq!(app.tour_view, TourViewMode::WorldMap);
        assert_eq!(app.tour_map_node_idx, 0); // Kalm

        let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
        term.draw(|f| render(f, &mut app)).unwrap();

        // 1. 2D spatial direction navigation from Kalm (NE) -> West / South
        let start_idx = app.tour_map_node_idx;
        app.on_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE));
        assert_ne!(
            app.tour_map_node_idx, start_idx,
            "Left from Kalm must navigate spatially to a western node"
        );
        // Sequential roam via gamepad RB/LB traverses 1..=10
        let before_rb = app.tour_map_node_idx;
        app.on_gamepad_button(GamepadButtonToken::RightBumper);
        assert_eq!(
            app.tour_map_node_idx,
            (before_rb + 1) % map.nodes().len(),
            "RB must advance sequentially along tour order"
        );
        app.on_gamepad_button(GamepadButtonToken::LeftBumper);
        assert_eq!(app.tour_map_node_idx, before_rb);

        // 2. [J] cycles all 4 GIS projections and persists preference
        assert_eq!(app.tour_map_projection, MapProjection::Mercator);
        for expected in [
            MapProjection::Equirectangular,
            MapProjection::Robinson,
            MapProjection::OrthographicGlobe,
            MapProjection::Mercator,
        ] {
            app.on_key(KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE));
            assert_eq!(app.tour_map_projection, expected);
            assert_eq!(app.storage.data.map_projection, expected);
        }

        // 3. [M] toggles WorldMap <-> RegionDossier cleanly; Cancel in RegionDossier returns to WorldMap
        app.on_key(KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE));
        assert_eq!(app.tour_view, TourViewMode::RegionDossier);
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.tour_view, TourViewMode::WorldMap);
        assert_eq!(app.screen, ScreenMode::Tour);

        // Enter on unlocked map node enters that region's RegionDossier; Esc returns to WorldMap
        let corel_idx = map.node_index_by_region("corel").unwrap();
        app.select_tour_map_node(corel_idx);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.tour_view, TourViewMode::RegionDossier);
        assert_eq!(app.tour_region_idx, corel_idx + 1);
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.tour_view, TourViewMode::WorldMap);
        assert_eq!(app.tour_map_node_idx, corel_idx);

        // 4. Mouseless ButtonBar landmark jumps for all 4 landmarks (Kalm / Shinra-8 / Costa / Corel)
        let landmarks = [
            ("kalm", GaiaLandmarkMode::Tutorial, ScreenMode::Tutorial),
            (
                "shinra-8",
                GaiaLandmarkMode::Tournament,
                ScreenMode::Tournament,
            ),
            (
                "costa-del-sol",
                GaiaLandmarkMode::Carnival,
                ScreenMode::Carnival,
            ),
            (
                "corel",
                GaiaLandmarkMode::GoldSaucer,
                ScreenMode::GoldSaucer,
            ),
        ];
        for (region_id, expected_lm, expected_screen) in landmarks {
            app.open_tour();
            let idx = map.node_index_by_region(region_id).unwrap();
            app.select_tour_map_node(idx);
            let btns = app.tour_map_buttons();
            assert_eq!(
                btns.get(1),
                Some(&TourMapButtonAction::OpenLandmark(expected_lm))
            );
            // Pure mouseless: Tab -> ButtonBar -> Right (button 1 = Landmark) -> Confirm
            app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
            assert!(app.tour_focus_bar);
            app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
            assert_eq!(app.tour_map_btn_cursor, 1);
            app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
            assert_eq!(
                app.screen, expected_screen,
                "Mouseless ButtonBar from {region_id} must launch {expected_screen:?}"
            );
        }

        // 5. OrthographicGlobe smooth rotation (Normal speed) vs instant snap (Instant speed)
        app.open_tour();
        app.tour_map_projection = MapProjection::OrthographicGlobe;
        app.controls.anim_speed = AnimSpeed::Normal;
        let kalm = map.node_by_region("kalm").unwrap();
        let nibel_idx = map.node_index_by_region("nibel").unwrap();
        let nibel = map.node_by_region("nibel").unwrap();
        app.select_tour_map_node(0);
        app.tour_globe_lon = kalm.lon;
        app.tour_globe_lat = kalm.lat;
        app.select_tour_map_node(nibel_idx);
        assert!((app.tour_globe_target_lon - nibel.lon).abs() < 1e-6);
        assert!((app.tour_globe_target_lat - nibel.lat).abs() < 1e-6);
        let lon_before = app.tour_globe_lon;
        app.tick(Duration::from_millis(66));
        assert_ne!(
            app.tour_globe_lon, lon_before,
            "OrthographicGlobe must smoothly interpolate longitude toward target on tick()"
        );
        // Under AnimSpeed::Instant, switching node snaps immediately
        app.controls.anim_speed = AnimSpeed::Instant;
        app.select_tour_map_node(0);
        assert!((app.tour_globe_lon - kalm.lon).abs() < 1e-6);
        assert!((app.tour_globe_lat - kalm.lat).abs() < 1e-6);

        // 6. Career Mode locked Boss region blocks entry & renders unlock requirement
        app.career_mode = true;
        let boss_idx = map.node_index_by_region("boss").unwrap();
        app.select_tour_map_node(boss_idx);
        term.draw(|f| render(f, &mut app)).unwrap();
        let locked_snap = buffer_to_string(term.backend());
        assert!(
            locked_snap.contains("需战血") || locked_snap.contains("未解锁"),
            "Locked region preview must explain Career unlock condition"
        );
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(
            app.tour_view,
            TourViewMode::WorldMap,
            "Locked region must NOT enter RegionDossier in Career Mode"
        );
    }

    #[test]
    fn wave20_world_map_dynamic_gamepad_icons_and_clean_status_bar_across_4_locales() {
        use crate::input::{ActiveInputDevice, AnimSpeed, GamepadPromptStyle};
        use crate::widgets::world_map::MapProjection;

        let mut app = App::new();
        app.career_mode = false;
        app.controls.anim_speed = AnimSpeed::Instant;
        app.open_tour();
        app.tour_focus_bar = true;

        let profiles = [
            ("Xbox", GamepadPromptStyle::Xbox, false, "[A]"),
            ("PlayStation", GamepadPromptStyle::PlayStation, false, "[×]"),
            ("SwitchSwapped", GamepadPromptStyle::Switch, true, "[A]"),
        ];

        for (label, style, swap, expected_confirm) in profiles {
            app.controls.prompt_style = style;
            app.controls.swap_confirm_cancel = swap;
            app.sync_gamepad_status(style, Some(format!("{label} Pad")));
            app.active_device = ActiveInputDevice::Gamepad;

            for loc in Locale::ALL {
                app.locale = loc;
                for proj in [MapProjection::Mercator, MapProjection::OrthographicGlobe] {
                    app.tour_map_projection = proj;
                    for (w, h) in [(80, 24), (100, 30), (120, 40), (160, 50)] {
                        let snap = render_to_string(&mut app, w, h);
                        let ctx = format!("W20 GP {label} {loc:?} {proj:?} ({w}x{h})");
                        assert_no_banned_symbols(&snap, &ctx);
                        assert!(
                            !snap.contains("[Enter]"),
                            "{ctx}: Gamepad mode WorldMap must NEVER contain [Enter]:\n{snap}"
                        );
                        assert!(
                            snap.contains(expected_confirm),
                            "{ctx}: Gamepad mode WorldMap must show {expected_confirm}:\n{snap}"
                        );
                        // Verify zero orphan unclosed `[` on bottom status bar
                        let bottom = snap.lines().last().unwrap_or("").trim_end();
                        let mut depth: i32 = 0;
                        for ch in bottom.chars() {
                            if ch == '[' {
                                depth += 1;
                            } else if ch == ']' {
                                depth = (depth - 1).max(0);
                            }
                        }
                        assert_eq!(
                            depth, 0,
                            "{ctx}: orphan unclosed `[` in bottom status bar: `{bottom}`"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn wave20_rework_true_circle_quadrant_drag_zoom_spoils_portrait_no_double_prefix_and_official_terms()
     {
        use crate::app::TourViewMode;
        use crate::input::AnimSpeed;
        use crate::widgets::world_map::{DEFAULT_CELL_ASPECT, MapProjection, MapViewport};
        use qbt_core::GaiaMapCatalog;

        // 1. True-circle OrthographicGlobe calibration at default cell_aspect = 2.32
        let map = GaiaMapCatalog::embedded();
        assert_eq!(map.width(), 480);
        assert_eq!(map.height(), 240);
        let vp = MapViewport::new(
            180,
            64,
            MapProjection::OrthographicGlobe,
            map,
            DEFAULT_CELL_ASPECT,
            1.0,
            0.0,
            0.0,
            20.0,
            -20.0,
        );
        let (rx, ry) = vp.globe_radii();
        assert!(
            (rx / ry - DEFAULT_CELL_ASPECT).abs() < 0.02,
            "OrthographicGlobe rx/ry ({:.4}) must match DEFAULT_CELL_ASPECT ({DEFAULT_CELL_ASPECT})",
            rx / ry
        );

        let mut app = App::new();
        app.career_mode = false;
        app.controls.anim_speed = AnimSpeed::Instant;
        app.open_tour();
        assert!((app.cell_aspect - DEFAULT_CELL_ASPECT).abs() < 1e-6);

        // 2. Render 140x42 OrthographicGlobe & verify 2x2 Quadrant glyphs beyond plain Halfblock
        app.tour_map_projection = MapProjection::OrthographicGlobe;
        let mut term = Terminal::new(TestBackend::new(140, 42)).unwrap();
        term.draw(|f| render(f, &mut app)).unwrap();
        let globe_snap = buffer_to_string(term.backend());
        assert_no_banned_symbols(&globe_snap, "W20-Rework 140x42 Globe");
        let (r_rx, r_ry) = app.hit_map.tour_map_globe_radii;
        assert!(
            (r_rx / r_ry - DEFAULT_CELL_ASPECT).abs() < 0.02,
            "Rendered globe radii ({r_rx:.2}, {r_ry:.2}) must maintain true-circle aspect"
        );
        let sub_quad_chars = globe_snap
            .chars()
            .filter(|c| {
                matches!(
                    c,
                    '▘' | '▝'
                        | '▖'
                        | '▌'
                        | '▞'
                        | '▛'
                        | '▗'
                        | '▚'
                        | '▐'
                        | '▜'
                        | '▙'
                        | '▟'
                )
            })
            .count();
        assert!(
            sub_quad_chars > 20,
            "2x2 Quadrant renderer must emit sub-character quadrant masks, got {sub_quad_chars}"
        );

        // 3. Mouse drag on OrthographicGlobe rotates globe & does NOT accidentally enter/select node
        let map_rect = app.hit_map.tour_map_rect;
        let start_x = map_rect.x + map_rect.width / 2;
        let start_y = map_rect.y + map_rect.height / 2;
        let globe_lon0 = app.tour_globe_lon;
        let globe_lat0 = app.tour_globe_lat;
        let node_before = app.tour_map_node_idx;
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: start_x,
            row: start_y,
            modifiers: KeyModifiers::NONE,
        });
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Drag(MouseButton::Left),
            column: start_x + 10,
            row: start_y + 4,
            modifiers: KeyModifiers::NONE,
        });
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Up(MouseButton::Left),
            column: start_x + 10,
            row: start_y + 4,
            modifiers: KeyModifiers::NONE,
        });
        assert!(app.tour_map_manual_cam);
        assert!(
            (app.tour_globe_lon - globe_lon0).abs() > 1.0,
            "Mouse drag must rotate globe longitude"
        );
        assert!(
            (app.tour_globe_lat - globe_lat0).abs() > 1.0,
            "Mouse drag must rotate globe latitude"
        );
        assert_eq!(app.tour_map_node_idx, node_before);
        assert_eq!(app.tour_view, TourViewMode::WorldMap);

        // 4. Mouse drag on Mercator pans flat map seamlessly
        app.tour_map_projection = MapProjection::Mercator;
        app.tour_map_reset_camera();
        term.draw(|f| render(f, &mut app)).unwrap();
        let pan_lon0 = app.tour_map_pan_lon;
        let pan_lat0 = app.tour_map_pan_lat;
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: start_x,
            row: start_y,
            modifiers: KeyModifiers::NONE,
        });
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Drag(MouseButton::Left),
            column: start_x.saturating_sub(12),
            row: start_y + 3,
            modifiers: KeyModifiers::NONE,
        });
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Up(MouseButton::Left),
            column: start_x.saturating_sub(12),
            row: start_y + 3,
            modifiers: KeyModifiers::NONE,
        });
        assert!(
            (app.tour_map_pan_lon - pan_lon0).abs() > 1.0,
            "Mouse drag on Mercator must update pan_lon"
        );
        assert!(
            (app.tour_map_pan_lat - pan_lat0).abs() > 1.0,
            "Mouse drag on Mercator must update pan_lat"
        );

        // 5. Scroll wheel zoom & [0] reset + Shift+Arrow camera nudge
        assert!((app.tour_map_zoom - 1.0).abs() < 1e-6);
        for _ in 0..8 {
            app.on_mouse(MouseEvent {
                kind: MouseEventKind::ScrollUp,
                column: start_x,
                row: start_y,
                modifiers: KeyModifiers::NONE,
            });
        }
        assert!(
            (app.tour_map_zoom - 4.0).abs() < 1e-6,
            "Zoom must clamp cleanly at 4.0x, got {}",
            app.tour_map_zoom
        );
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::ScrollDown,
            column: start_x,
            row: start_y,
            modifiers: KeyModifiers::NONE,
        });
        assert!(app.tour_map_zoom < 4.0 && app.tour_map_zoom > 1.0);
        app.on_key(KeyEvent::new(KeyCode::Char('0'), KeyModifiers::NONE));
        assert!((app.tour_map_zoom - 1.0).abs() < 1e-6);
        assert!(!app.tour_map_manual_cam);
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::SHIFT));
        assert!(app.tour_map_manual_cam);
        app.on_key(KeyEvent::new(KeyCode::Char('0'), KeyModifiers::NONE));
        assert!(!app.tour_map_manual_cam);

        // 6. Screenshot Bug Regression #1: Spoils portrait on 140x42 renders real Halfblock art (never text fallback!)
        for region_id in ["kalm", "corel", "boss"] {
            let idx = map.node_index_by_region(region_id).unwrap();
            app.select_tour_map_node(idx);
            term.draw(|f| render(f, &mut app)).unwrap();
            let buf = term.backend().buffer();
            // Right preview panel starts after body[0] (~92 cols)
            let right_text = rect_to_text(buf, Rect::new(92, 3, 48, 35));
            let sprite_blocks = right_text.chars().filter(|&c| c == '▀' || c == '▄').count();
            assert!(
                sprite_blocks >= 24,
                "140x42 spoils preview for {region_id} must render real Halfblock pixel art, got {sprite_blocks}:\n{right_text}"
            );
            assert!(
                !right_text.contains("Sandhog.") && !right_text.contains("Shadowb."),
                "Spoils preview for {region_id} must NOT degrade to truncated English fallback text:\n{right_text}"
            );
        }

        // 7. Screenshot Bug Regression #2: Zero double hotkey prefix `] [` on focused ButtonBar buttons
        app.select_tour_map_node(0); // Kalm (4 buttons: Enter, Landmark, Projection, List)
        app.tour_focus_bar = true;
        let btn_n = app.tour_map_buttons().len();
        for cursor in 0..btn_n {
            app.tour_map_btn_cursor = cursor;
            term.draw(|f| render(f, &mut app)).unwrap();
            let bar_text = rect_to_text(term.backend().buffer(), Rect::new(0, 38, 140, 3));
            assert!(
                !bar_text.contains("] ["),
                "Focused ButtonBar button #{cursor} must never show double prefix `] [`:\n{bar_text}"
            );
        }

        // 8. Official FF7RB terminology sweep: zero legacy terms across WorldMap, Dossier, Honor, Menu, Title
        let forbidden = [
            "科雷尔",
            "科雷爾",
            "血之女王",
            "猎血者",
            "獵血者",
            "尼布尔海姆",
        ];
        app.locale = Locale::ZhCn;
        app.career_mode = true;
        app.open_tour();
        for idx in 0..map.nodes().len() {
            app.select_tour_map_node(idx);
            let snap = render_to_string(&mut app, 140, 42);
            for bad in forbidden {
                assert!(
                    !snap.contains(bad),
                    "WorldMap node #{idx} leaked legacy term `{bad}`"
                );
            }
        }
        // Verify official terms appear on Corel & Nibel & Boss
        let corel_idx = map.node_index_by_region("corel").unwrap();
        app.select_tour_map_node(corel_idx);
        assert!(render_to_string(&mut app, 140, 42).contains("科雷陆"));
        let nibel_idx = map.node_index_by_region("nibel").unwrap();
        app.select_tour_map_node(nibel_idx);
        assert!(render_to_string(&mut app, 140, 42).contains("尼福尔海姆"));
        let boss_idx = map.node_index_by_region("boss").unwrap();
        app.select_tour_map_node(boss_idx);
        assert!(render_to_string(&mut app, 140, 42).contains("黑红女王"));

        for check_fn in [
            |a: &mut App| {
                a.open_tour();
                a.toggle_tour_view_mode();
            },
            |a: &mut App| a.open_honor(),
            |a: &mut App| a.open_menu(),
            |a: &mut App| a.open_title(),
        ] {
            check_fn(&mut app);
            let snap = render_to_string(&mut app, 140, 42);
            for bad in forbidden {
                assert!(
                    !snap.contains(bad),
                    "Screen {:?} leaked legacy term `{bad}`",
                    app.screen
                );
            }
        }
    }

    #[test]
    fn wave21a_halfblock_strict_clipping_never_overflows_narrow_frames() {
        use crate::renderer::halfblock::{BackdropMode, SpriteSize, render_sprite_on_bg};
        use ratatui::buffer::Buffer;
        use ratatui::style::Color;

        let app = App::new_with_dirs(None, None);
        for card_id in [18u16, 86u16, 145u16] {
            let def = app.card_def(card_id).expect("card def must exist");
            let sprite = app.sprites.resolve(def);
            for size in [SpriteSize::Mini12, SpriteSize::Detail24] {
                for (w, h) in [(14u16, 7u16), (12u16, 6u16), (8u16, 4u16)] {
                    let mut buf = Buffer::empty(Rect::new(0, 0, 24, 14));
                    for y in 0..14 {
                        for x in 0..24 {
                            buf[(x, y)].set_symbol("#");
                        }
                    }
                    let inner = Rect::new(2, 2, w, h);
                    render_sprite_on_bg(
                        &mut buf,
                        inner,
                        &sprite,
                        size,
                        GraphicsMode::Halfblock,
                        BackdropMode::SubtleFrame,
                        Some(Color::Black),
                        "test",
                    );

                    // 1. Every cell strictly outside `inner` must remain untouched '#'
                    for y in 0..14 {
                        for x in 0..24 {
                            let inside = x >= inner.x
                                && x < inner.x + inner.width
                                && y >= inner.y
                                && y < inner.y + inner.height;
                            if !inside {
                                assert_eq!(
                                    buf[(x, y)].symbol(),
                                    "#",
                                    "Sprite #{card_id} ({size:?}) overflowed outer frame at ({x},{y}) for inner {inner:?}"
                                );
                            }
                        }
                    }
                    // 2. Inside `inner` must contain genuine halfblock pixel glyphs for non-tiny frames
                    if w >= 12 && h >= 6 {
                        let mut halfblocks = 0usize;
                        for y in inner.y..(inner.y + inner.height) {
                            for x in inner.x..(inner.x + inner.width) {
                                let s = buf[(x, y)].symbol();
                                if s == "▀" || s == "▄" {
                                    halfblocks += 1;
                                }
                            }
                        }
                        assert!(
                            halfblocks >= 8,
                            "Expected real Halfblock art inside {inner:?} for #{card_id}, got {halfblocks}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn wave21a_play_hub_redesign_focus_flow_mode_capsule_zero_legacy_names_and_no_double_prefix() {
        let mut app = App::new_with_dirs(None, None);
        app.locale = Locale::ZhCn;
        app.controls.anim_speed = crate::input::AnimSpeed::Instant;

        // 1. Title Screen: [T] cycles theme + hover over locale pill sets hovered_title_locale
        app.open_title();
        let initial_theme = app.theme;
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        assert_eq!(app.theme, initial_theme.next());
        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            if let Some(loc_rect) = app.hit_map.title_btn_locale {
                app.on_mouse(MouseEvent {
                    kind: MouseEventKind::Moved,
                    column: loc_rect.x + 1,
                    row: loc_rect.y,
                    modifiers: KeyModifiers::NONE,
                });
                assert!(app.hovered_title_locale);
            }
        }

        // 2. Play Hub: 3 categories x 7 themes x 3 sizes: zero panic, zero banned, zero legacy "神罗号", zero `] [`
        app.open_menu();
        let menu_theme_before = app.theme;
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        assert_eq!(app.theme, menu_theme_before.next());

        for cat in crate::app::HubCategory::ALL {
            app.hub_category = cat;
            app.hub_cursors[cat.index()] = 0;
            app.hub_focus_bar = false;
            for theme in crate::theme::ThemeId::ALL {
                app.theme = theme;
                for (w, h) in [(80, 24), (120, 40), (160, 50)] {
                    let snap = render_to_string(&mut app, w, h);
                    assert_no_banned_symbols(&snap, &format!("Hub {cat:?} {theme:?} ({w}x{h})"));
                    assert!(
                        !snap.contains("第八神罗号")
                            && !snap.contains("神罗号")
                            && !snap.contains("第八神羅號"),
                        "Play Hub leaked legacy term in {cat:?} ({w}x{h})"
                    );
                    assert!(
                        !snap.contains("] ["),
                        "Play Hub rendered double hotkey prefix `] [` in {cat:?} ({w}x{h})"
                    );
                }
            }
        }

        // 3. Right showcase renders genuine Halfblock pixel art on 120x40
        app.theme = crate::theme::ThemeId::QueensBlood;
        app.hub_category = crate::app::HubCategory::Story;
        app.hub_cursors[0] = 0;
        let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
        term.draw(|f| render(f, &mut app)).unwrap();
        let right_text = rect_to_text(term.backend().buffer(), Rect::new(48, 3, 72, 30));
        let blocks = right_text.chars().filter(|&c| c == '▀' || c == '▄').count();
        assert!(
            blocks >= 24,
            "Play Hub right showcase must render real Halfblock art on 120x40, got {blocks}"
        );

        // 4. Smooth focus flow: MoveDown past last list item -> hub_focus_bar == true -> MoveUp returns; Tab toggles
        let cat_len = app.hub_category.items().len();
        app.hub_cursors[0] = cat_len - 1;
        app.hub_focus_bar = false;
        app.on_action(crate::input::InputAction::MoveDown);
        assert!(
            app.hub_focus_bar,
            "MoveDown from last item must enter bottom ButtonBar"
        );
        for btn_idx in 0..4 {
            app.hub_btn_cursor = btn_idx;
            term.draw(|f| render(f, &mut app)).unwrap();
            let bar_text = rect_to_text(term.backend().buffer(), Rect::new(0, 36, 120, 3));
            assert!(
                !bar_text.contains("] ["),
                "Focused Play Hub ButtonBar #{btn_idx} must not show double prefix:\n{bar_text}"
            );
        }
        app.on_action(crate::input::InputAction::MoveUp);
        assert!(
            !app.hub_focus_bar,
            "MoveUp from bottom ButtonBar must return to list"
        );
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert!(
            app.hub_focus_bar,
            "Tab must toggle focus into bottom ButtonBar"
        );
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert!(
            !app.hub_focus_bar,
            "Tab again must toggle focus back to list"
        );

        // 5. Hover & click mode capsule toggles career_mode
        term.draw(|f| render(f, &mut app)).unwrap();
        let pill = app
            .hit_map
            .menu_btn_career_toggle
            .expect("Play Hub mode capsule hitbox must exist");
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Moved,
            column: pill.x + 1,
            row: pill.y,
            modifiers: KeyModifiers::NONE,
        });
        assert!(app.hovered_hub_mode_pill);
        let career_before = app.career_mode;
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: pill.x + 1,
            row: pill.y,
            modifiers: KeyModifiers::NONE,
        });
        assert_ne!(app.career_mode, career_before);
    }

    #[test]
    fn wave21a_pass_confirm_modal_guard_toggle_and_legacy_save_compat() {
        use std::time::{SystemTime, UNIX_EPOCH};

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "qbt_w21a_pass_guard_{}_{stamp}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // 1. Legacy save.v1.json missing `pass_confirm_enabled` loads cleanly with default `true`
        let legacy_json = serde_json::json!({
            "schema_version": 1,
            "custom_deck": [],
            "cleared_puzzles": [],
            "defeated_challengers": [],
            "recent_replays": [],
            "controls": {
                "anim_speed": "instant"
            }
        });
        std::fs::write(
            dir.join("save.v1.json"),
            serde_json::to_string_pretty(&legacy_json).unwrap(),
        )
        .unwrap();
        let mut app = App::new_with_dirs(None, Some(dir.clone()));
        assert_eq!(app.controls.anim_speed, crate::input::AnimSpeed::Instant);
        assert!(
            app.controls.pass_confirm_enabled,
            "Legacy save without pass_confirm_enabled must default to true"
        );
        app.locale = Locale::ZhCn;

        // 2. Default ON: pressing Pass opens modal without committing PASS; Cancel safely aborts
        app.menu_first_player = crate::app::FirstPlayerChoice::P1;
        app.start_active_deck_match(false);
        app.commit_mulligan();
        assert_eq!(app.game.phase, Phase::Playing);
        if app.game.turn != Player::P1 {
            app.game.turn = Player::P1;
        }
        app.game.passes = 0;
        app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
        assert!(app.pass_confirm_open);
        assert_eq!(app.game.passes, 0);

        for (w, h) in [(80, 24), (120, 40)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Pass Confirm Modal ({w}x{h})"));
            assert!(snap.contains("L1") && snap.contains("L2") && snap.contains("L3"));
            assert!(app.hit_map.pass_confirm_btn_ok.is_some());
            assert!(app.hit_map.pass_confirm_btn_cancel.is_some());
        }

        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(!app.pass_confirm_open);
        assert_eq!(app.game.phase, Phase::Playing);
        assert_eq!(app.game.passes, 0);

        // 3. Opponent already passed -> modal displays final-round warning, Confirm finishes match
        app.game.passes = 1;
        app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
        assert!(app.pass_confirm_open);
        let warn_snap = render_to_string(&mut app, 120, 40);
        assert!(
            warn_snap.contains("立即结束本局"),
            "Final-round PASS confirm modal must warn about ending the match:\n{warn_snap}"
        );
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(!app.pass_confirm_open);
        assert_eq!(app.game.phase, Phase::Finished);

        // 4. Toggle OFF via [K] System Settings row -> instant PASS & persisted across reload
        app.open_controls_modal();
        app.controls_focus_bar = false;
        app.controls_cursor = crate::screens::controls_modal::CONTROLS_MODAL_PASS_CONFIRM_ROW;
        app.on_action(crate::input::InputAction::Confirm);
        assert!(!app.controls.pass_confirm_enabled);
        app.on_action(crate::input::InputAction::Cancel);

        app.start_active_deck_match(false);
        app.commit_mulligan();
        assert_eq!(app.game.phase, Phase::Playing);
        if app.game.turn != Player::P1 {
            app.game.turn = Player::P1;
        }
        app.game.passes = 1;
        app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
        assert!(!app.pass_confirm_open);
        assert_eq!(app.game.phase, Phase::Finished);

        let reloaded = App::new_with_dirs(None, Some(dir.clone()));
        assert!(
            !reloaded.controls.pass_confirm_enabled,
            "pass_confirm_enabled=false must persist across restart"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wave21b_fx_floats_sparks_shake_chain_rolling_scores_and_instant_speed() {
        use crate::input::AnimSpeed;
        use crate::widgets::fx::{BattleFxState, CHAIN_MIN_EVENTS, ease_out_i64};
        use qbt_core::{EventStage, EventType, RuleEvent, SHADOWBLOOD_QUEEN_CARD_ID};
        use std::time::Duration;

        let make_ev = |kind: EventType, r: usize, c: usize, amount: Option<i64>| RuleEvent {
            seq: 1,
            stage: EventStage::Ability,
            kind,
            player: Some(Player::P1),
            card_id: None,
            instance_id: None,
            row: Some(r),
            col: Some(c),
            amount,
            power: None,
            reason: None,
        };

        let mut app = App::new_with_dirs(None, None);
        app.locale = Locale::ZhCn;
        app.controls.anim_speed = AnimSpeed::Normal;
        app.start_demo_showcase();
        let queen_def = qbt_core::CardCatalog::embedded()
            .get(SHADOWBLOOD_QUEEN_CARD_ID)
            .expect("Shadowblood Queen must exist");

        // 1. Chain below threshold (< 3) does NOT spawn chain badge
        let small_events = vec![
            make_ev(EventType::CardEnhanced, 0, 1, Some(2)),
            make_ev(EventType::CardEnfeebled, 1, 2, Some(-1)),
        ];
        let small_n = app
            .battle_fx
            .on_play_events(&small_events, None, AnimSpeed::Normal);
        assert_eq!(small_n, 2);
        assert!(app.battle_fx.chain_badge.is_none());
        assert_eq!(app.battle_fx.floats.len(), 2);
        assert_eq!(app.battle_fx.shake_offset_x(), 0);

        // 2. Chain >= 3 + Boss Legendary play spawns floats, destroy sparks, micro-shake & CHAIN badge
        app.battle_fx.reset();
        let big_events = vec![
            make_ev(EventType::CardEnhanced, 0, 1, Some(3)),
            make_ev(EventType::CardEnfeebled, 1, 2, Some(-2)),
            make_ev(EventType::CardDestroyed, 2, 3, None),
        ];
        let big_n = app
            .battle_fx
            .on_play_events(&big_events, Some(queen_def), AnimSpeed::Normal);
        assert!(big_n >= CHAIN_MIN_EVENTS);
        assert_eq!(app.battle_fx.floats.len(), 3);
        assert_eq!(app.battle_fx.bursts.len(), 1);
        assert!(app.battle_fx.chain_badge.is_some());
        assert_ne!(
            app.battle_fx.shake_offset_x(),
            0,
            "Active Legendary/Boss shake must produce non-zero micro-offset"
        );

        // Render active FX across sizes: zero banned symbols, strictly uniform 3x5 board geometry!
        for (w, h) in [(80, 24), (120, 40)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            assert_uniform_board(&app, w, h);
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Tabletop Active BattleFx ({w}x{h})"));
            if w >= 120 {
                assert!(
                    snap.contains("连锁 ×3!"),
                    "120x40 Tabletop must render CHAIN badge:\n{snap}"
                );
            }
        }

        // 3. Deterministic expiration: shake -> 0 after 150ms, bursts after 250ms, floats after 600ms, chain after 950ms
        app.battle_fx.tick(Duration::from_millis(150));
        assert_eq!(app.battle_fx.shake_offset_x(), 0);
        assert!(app.battle_fx.shake.is_none());
        app.battle_fx.tick(Duration::from_millis(120));
        assert!(app.battle_fx.bursts.is_empty());
        app.battle_fx.tick(Duration::from_millis(350));
        assert!(app.battle_fx.floats.is_empty());
        app.battle_fx.tick(Duration::from_millis(400));
        assert!(app.battle_fx.chain_badge.is_none());
        assert!(!app.battle_fx.has_active_combat_fx());

        // 4. Ease-out rolling counter exact endpoints & monotonic ramp + Presenter LaneScoring roll
        assert_eq!(ease_out_i64(0, 15, 0.0), 0);
        let mid = ease_out_i64(0, 15, 0.5);
        assert!(
            mid > 7 && mid < 15,
            "Cubic ease-out mid should be > linear half, got {mid}"
        );
        assert_eq!(ease_out_i64(0, 15, 1.0), 15);

        let bd = qbt_core::score_breakdown_with_catalog(&app.game, app.catalog);
        app.presenter.start_match_end(bd.clone(), AnimSpeed::Normal);
        app.presenter
            .tick(Duration::from_millis(500), AnimSpeed::Normal); // -> LaneScoring L1
        let sv = app
            .presenter
            .lane_scoring_view()
            .expect("Must enter LaneScoring");
        assert_eq!(sv.active_lane, Some(0));
        app.presenter
            .tick(Duration::from_millis(180), AnimSpeed::Normal);
        let sv_mid = app.presenter.lane_scoring_view().unwrap();
        assert!(sv_mid.roll_progress > 0.0 && sv_mid.roll_progress < 1.0);
        // Advance through remaining lanes to TotalTally -> final display_totals exact match!
        for _ in 0..8 {
            app.presenter
                .tick(Duration::from_millis(300), AnimSpeed::Normal);
            if let Some(v) = app.presenter.lane_scoring_view()
                && v.active_lane.is_none()
            {
                assert_eq!(v.display_totals, bd.scores);
                break;
            }
        }

        // 5. AnimSpeed::Instant skips all visual FX timers cleanly (zero blocking/delay)
        let mut instant_fx = BattleFxState::new();
        let n_inst = instant_fx.on_play_events(&big_events, Some(queen_def), AnimSpeed::Instant);
        assert_eq!(n_inst, 3);
        assert!(!instant_fx.has_active_combat_fx());
        assert_eq!(instant_fx.shake_offset_x(), 0);
    }

    #[test]
    fn wave21b_royal_booster_pack_opening_ceremony_mouseless_pagination_and_sizes() {
        use crate::input::{AnimSpeed, InputAction};
        use qbt_core::CardUnlockDelta;
        use std::time::Duration;

        let make_unlock = |id: u16, is_new: bool| CardUnlockDelta {
            card_id: id,
            before_copies: if is_new { 0 } else { 1 },
            after_copies: if is_new { 1 } else { 2 },
            is_new_card: is_new,
        };

        let mut app = App::new_with_dirs(None, None);
        app.locale = Locale::ZhCn;
        app.controls.anim_speed = AnimSpeed::Normal;

        // 1. Test 1-card, 3-card, and 5-card (2 pages) packs across 80x24 and 120x40
        for pack_cards in [
            vec![make_unlock(86, true)],
            vec![
                make_unlock(1, true),
                make_unlock(18, false),
                make_unlock(86, true),
            ],
            vec![
                make_unlock(1, true),
                make_unlock(12, true),
                make_unlock(18, false),
                make_unlock(86, true),
                make_unlock(145, true),
            ],
        ] {
            let n = pack_cards.len();
            assert!(app.open_pack_opening_with_unlocks(format!("测试卡包 ({n})"), &pack_cards));
            assert!(app.pack_opening.as_ref().unwrap().is_tearing());

            // Render tear intro across 80x24 & 120x40 (zero panic, zero banned symbols)
            for (w, h) in [(80, 24), (120, 40)] {
                let snap = render_to_string(&mut app, w, h);
                assert_no_banned_symbols(&snap, &format!("Pack Tear ({n} cards, {w}x{h})"));
                assert!(
                    !snap.contains("] ["),
                    "No double hotkey prefix in pack tear"
                );
            }

            // Advance past 280ms tear -> card pedestal
            app.tick(Duration::from_millis(320));
            assert!(!app.pack_opening.as_ref().unwrap().is_tearing());

            // Mouseless: flip first card via Confirm
            app.on_action(InputAction::Confirm);
            assert_eq!(app.pack_opening.as_ref().unwrap().revealed_count(), 1);
            app.tick(Duration::from_millis(260)); // complete 220ms flip animation

            // If 5-card pack, verify pagination (page 1/2 -> NextTab -> page 2/2)
            if n == 5 {
                assert_eq!(app.pack_opening.as_ref().unwrap().page_count(), 2);
                app.on_action(InputAction::NextTab);
                assert_eq!(app.pack_opening.as_ref().unwrap().page, 1);
                app.on_action(InputAction::Confirm); // flip card #4 on page 2
                app.tick(Duration::from_millis(260));
                assert_eq!(app.pack_opening.as_ref().unwrap().revealed_count(), 2);
                let snap_p2 = render_to_string(&mut app, 120, 40);
                assert!(
                    snap_p2.contains("2/2"),
                    "Page indicator 2/2 must appear:\n{snap_p2}"
                );
            }

            // Mouseless: MoveDown -> focus ButtonBar -> MoveRight to Reveal All -> Confirm -> Collect Spoils
            app.on_action(InputAction::MoveDown);
            assert!(app.pack_opening.as_ref().unwrap().focus_bar);
            if !app.pack_opening.as_ref().unwrap().all_revealed() {
                app.pack_opening.as_mut().unwrap().btn_cursor = 1; // Reveal All
                app.on_action(InputAction::Confirm);
                assert!(app.pack_opening.as_ref().unwrap().all_revealed());
            }
            app.tick(Duration::from_millis(260));

            // Render revealed cards on 80x24 & 120x40: verify Halfblock art, ★ NEW!, zero double prefix
            for (w, h) in [(80, 24), (120, 40)] {
                let snap = render_to_string(&mut app, w, h);
                assert_no_banned_symbols(&snap, &format!("Pack Revealed ({n} cards, {w}x{h})"));
                assert!(!snap.contains("] ["), "No double hotkey prefix in pack bar");
                if w >= 120 {
                    assert!(snap.contains("NEW!"), "New card badge must appear:\n{snap}");
                    let blocks = snap.chars().filter(|&c| c == '▀' || c == '▄').count();
                    assert!(
                        blocks >= 16,
                        "Revealed booster cards on 120x40 must render Halfblock pixel art, got {blocks}"
                    );
                }
            }

            // Confirm on Collect Spoils (btn_cursor == 2) closes modal cleanly
            assert_eq!(app.pack_opening.as_ref().unwrap().btn_cursor, 2);
            app.on_action(InputAction::Confirm);
            assert!(app.pack_opening.is_none());
            assert!(app.pack_ceremony_claimed);
        }

        // 2. Under AnimSpeed::Instant, opening a pack skips tear, reveals all immediately, 1-Confirm collects!
        app.controls.anim_speed = AnimSpeed::Instant;
        let instant_cards = vec![make_unlock(86, true), make_unlock(143, true)];
        assert!(app.open_pack_opening_with_unlocks("极速卡包".into(), &instant_cards));
        {
            let p = app.pack_opening.as_ref().unwrap();
            assert!(!p.is_tearing());
            assert!(p.all_revealed());
            assert!(p.focus_bar);
            assert_eq!(p.btn_cursor, 2);
        }
        app.on_action(InputAction::Confirm);
        assert!(app.pack_opening.is_none());
    }

    #[test]
    fn wave21b_in_match_reactive_banter_all_4_triggers_4_locales_timeout_and_zero_board_occlusion()
    {
        use crate::widgets::fx::{BanterAura, BanterTrigger};
        use std::time::Duration;

        let mut app = App::new_with_dirs(None, None);
        app.controls.anim_speed = crate::input::AnimSpeed::Instant;
        app.start_demo_showcase();

        let triggers = [
            (BanterTrigger::PlayerBigChain(4), BanterAura::CrimsonShock),
            (
                BanterTrigger::OpponentAceDestroyed,
                BanterAura::CrimsonShock,
            ),
            (BanterTrigger::OpponentAcePlayed, BanterAura::GoldConfidence),
            (BanterTrigger::ClutchFinalTurns, BanterAura::CrimsonShock),
        ];

        // Baseline board geometry WITHOUT reactive banter
        {
            let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
        }
        let baseline_cells = app.hit_map.board_cells;

        // Test all 4 triggers x all 4 locales x iconic & generic opponents
        for npc in [
            Some("shadowblood_queen"),
            Some("cloud"),
            Some("zogan"),
            None,
        ] {
            app.active_opponent_npc_id = npc.map(str::to_string);
            for locale in Locale::ALL {
                app.locale = locale;
                for (trigger, expected_aura) in triggers {
                    app.trigger_reactive_banter(trigger);
                    let b = app
                        .battle_fx
                        .active_banter()
                        .expect("Reactive banter must be active immediately");
                    assert!(!b.text.trim().is_empty());
                    assert_eq!(b.aura, expected_aura);
                    assert_eq!(b.trigger, trigger);

                    for (w, h) in [(80, 24), (120, 40)] {
                        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                        term.draw(|f| render(f, &mut app)).unwrap();
                        assert_uniform_board(&app, w, h);
                        let snap = buffer_to_string(term.backend());
                        assert_no_banned_symbols(
                            &snap,
                            &format!("ReactiveBanter {npc:?} {locale:?} {trigger:?} ({w}x{h})"),
                        );
                        // Zero board occlusion: 120x40 board cells remain 100% identical to baseline!
                        if w == 120 && h == 40 {
                            assert_eq!(
                                app.hit_map.board_cells, baseline_cells,
                                "Reactive banter bubble must NEVER shift or occlude 3x5 board cells!"
                            );
                        }
                    }
                }
            }
        }

        // Timeout auto-fade: ticking past 2400ms clears reactive banter cleanly
        app.locale = Locale::ZhCn;
        app.trigger_reactive_banter(BanterTrigger::PlayerBigChain(3));
        assert!(app.battle_fx.active_banter().is_some());
        app.tick(Duration::from_millis(1200));
        assert!(app.battle_fx.active_banter().is_some());
        app.tick(Duration::from_millis(1300));
        assert!(
            app.battle_fx.active_banter().is_none(),
            "Reactive banter must auto-fade after 2400ms"
        );
    }

    #[test]
    fn wave22_tabletop_deck_tracker_drawer_scroll_pause_access_and_7_theme_matrix() {
        use crate::input::{AnimSpeed, InputAction};
        use crate::theme::ThemeId;

        let mut app = App::new_with_dirs(None, None);
        app.locale = Locale::ZhCn;
        app.controls.anim_speed = AnimSpeed::Instant;
        app.menu_first_player = crate::app::FirstPlayerChoice::P1;
        app.start_preset_match(true);
        app.commit_mulligan();
        assert_eq!(app.game.phase, Phase::Playing);

        // 1. [D] toggles fair Own Deck Tracker open (mutually exclusive with Multi-PV)
        app.tabletop_multipv_open = true;
        app.on_key(KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE));
        assert!(app.deck_tracker_open);
        assert!(
            !app.tabletop_multipv_open,
            "Opening Deck Tracker must close Multi-PV to prevent overlap"
        );

        // 2. Render across all 7 themes x (80,24) and (120,40): zero panic, zero banned symbols
        for theme in ThemeId::ALL {
            app.theme = theme;
            for (w, h) in [(80, 24), (120, 40)] {
                let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
                term.draw(|f| render(f, &mut app)).unwrap();
                assert_uniform_board(&app, w, h);
                let snap = buffer_to_string(term.backend());
                assert_no_banned_symbols(&snap, &format!("DeckTracker {theme:?} ({w}x{h})"));
                assert!(app.hit_map.deck_tracker_rect.is_some());
                assert!(snap.contains("%"), "Must show draw odds %:\n{snap}");
                assert!(
                    snap.contains("剩余") && snap.contains("无序余牌"),
                    "Must show remaining count and fair-play disclaimer:\n{snap}"
                );
            }
        }

        // 3. Scroll down & up cleanly, verify no_turn_draw notice, and Esc closes drawer
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        assert_eq!(app.deck_tracker_scroll, 1);
        app.on_key(KeyEvent::new(KeyCode::Up, KeyModifiers::NONE));
        assert_eq!(app.deck_tracker_scroll, 0);

        app.game.no_turn_draw = true;
        let no_draw_snap = render_to_string(&mut app, 120, 40);
        assert!(
            no_draw_snap.contains("禁抽牌"),
            "Must clearly badge no_turn_draw mode:\n{no_draw_snap}"
        );
        app.game.no_turn_draw = false;

        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(!app.deck_tracker_open);

        // 4. Mouseless / Gamepad access via Pause Menu -> DeckTracker item!
        app.on_action(InputAction::Cancel);
        assert!(app.pause_menu_open);
        assert_eq!(app.pause_menu_cursor, 0);
        app.on_action(InputAction::MoveDown); // PauseMenuOption::DeckTracker (index 1)
        assert_eq!(app.pause_menu_cursor, 1);
        app.on_action(InputAction::Confirm);
        assert!(!app.pause_menu_open);
        assert!(
            app.deck_tracker_open,
            "Pause Menu must allow pure gamepad/mouseless access to Own Deck Tracker"
        );
    }

    #[test]
    fn wave22_codex_synergy_lens_filter_click_and_deck_health_diagnostics() {
        use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
        use qbt_core::{SynergyArchetype, card_matches_synergy};

        let mut app = App::new_with_dirs(None, None);
        app.locale = Locale::ZhCn;
        app.career_mode = false;
        app.open_codex();
        let full_count = app.codex_filtered_ids().len();
        assert_eq!(full_count, qbt_core::FULL_CATALOG_COUNT);

        // 1. Pressing [Y] cycles through all 5 SynergyArchetypes accurately & returns to None
        for expected in SynergyArchetype::ALL {
            app.on_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE));
            assert_eq!(app.codex_synergy, Some(expected));
            let filtered = app.codex_filtered_ids();
            assert!(
                !filtered.is_empty() && filtered.len() < full_count,
                "Synergy {expected:?} must filter to a non-empty strict subset of 166"
            );
            for cid in &filtered {
                let def = app.card_def(*cid).unwrap();
                assert!(
                    card_matches_synergy(def, expected),
                    "Card #{cid} did not match {expected:?}"
                );
            }
        }
        app.on_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE));
        assert_eq!(app.codex_synergy, None);

        // 2. Clicking a Synergy Lens pill in hit_map.codex_synergy_tabs activates that archetype
        let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
        term.draw(|f| render(f, &mut app)).unwrap();
        let destroy_rect = app
            .hit_map
            .codex_synergy_tabs
            .iter()
            .find(|(a, _)| *a == Some(SynergyArchetype::Destroy))
            .map(|(_, r)| *r)
            .expect("Destroy synergy tab pill must have a hitbox");
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: destroy_rect.x,
            row: destroy_rect.y,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.codex_synergy, Some(SynergyArchetype::Destroy));

        // 3. Health diagnostics: Rank-1-deficient deck displays warning; balanced starter shows healthy check!
        let heavy_cards: Vec<u16> = app
            .catalog
            .all_cards()
            .filter(|c| c.rarity == qbt_core::Rarity::Standard && c.cost >= 2)
            .take(15)
            .map(|c| c.id)
            .collect();
        app.custom_decks[0].cards = heavy_cards;
        app.codex_slot = 0;
        app.set_codex_synergy(None);
        let warn_snap = render_to_string(&mut app, 120, 40);
        assert_no_banned_symbols(&warn_snap, "Codex Warning Diagnostics");
        assert!(
            warn_snap.contains("R1 铺场卡偏少"),
            "Deck with 0 Rank-1 cards must show TooFewRank1 warning:\n{warn_snap}"
        );

        let balanced = app
            .catalog
            .presets()
            .iter()
            .find(|p| p.id == "starter")
            .unwrap()
            .cards
            .clone();
        app.custom_decks[0].cards = balanced;
        for (w, h) in [(80, 24), (120, 40)] {
            let ok_snap = render_to_string(&mut app, w, h);
            assert_no_banned_symbols(&ok_snap, &format!("Codex Healthy ({w}x{h})"));
            assert!(
                !ok_snap.contains("] ["),
                "Codex ({w}x{h}) must never show double prefix:\n{}",
                ok_snap
                    .lines()
                    .filter(|l| l.contains("] ["))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            if w >= 120 {
                assert!(
                    ok_snap.contains("✓ 曲线均衡"),
                    "Balanced 15/15 starter deck must show green health badge:\n{ok_snap}"
                );
            }
        }
    }

    #[test]
    fn wave22_finished_overlay_copy_share_card_mouseless_hotkey_max_chain_and_no_double_prefix() {
        use crate::input::{AnimSpeed, InputAction};

        let mut app = App::new_with_dirs(None, None);
        app.locale = Locale::ZhCn;
        app.controls.anim_speed = AnimSpeed::Instant;
        app.start_preset_match(true);
        app.commit_mulligan();
        app.match_max_chain = 4;

        pass_with_catalog(&mut app.game, Player::P1, app.catalog).unwrap();
        if app.game.phase != Phase::Finished {
            pass_with_catalog(&mut app.game, Player::P2, app.catalog).unwrap();
        }
        assert_eq!(app.game.phase, Phase::Finished);
        app.show_finished_overlay = true;
        app.finished_cursor = 0;

        // 1. Render all 4 buttons focused -> zero `] [` double prefix, zero banned symbols
        for cur in 0..4 {
            app.finished_cursor = cur;
            let snap = render_to_string(&mut app, 120, 40);
            assert_no_banned_symbols(&snap, &format!("Finished Overlay cursor {cur}"));
            assert!(
                !snap.contains("] ["),
                "Finished ButtonBar cursor {cur} must not have double prefix:\n{snap}"
            );
            assert!(app.hit_map.finished_btn_share.is_some());
        }

        // 2. Pure mouseless navigation: cursor 0 -> Right x3 -> Confirm copies share card!
        app.finished_cursor = 0;
        app.on_action(InputAction::MoveRight);
        app.on_action(InputAction::MoveRight);
        app.on_action(InputAction::MoveRight);
        assert_eq!(app.finished_cursor, 3);
        app.on_action(InputAction::Confirm);

        let card = app
            .last_share_card
            .as_ref()
            .expect("Confirming Share Card button must populate last_share_card");
        assert!(!card.trim().is_empty());
        assert_no_banned_symbols(card, "Match Share Card Text");
        assert!(
            card.contains("L1") && card.contains("L2") && card.contains("L3"),
            "Share card must contain 3-lane scores:\n{card}"
        );
        assert!(
            card.contains("4"),
            "Share card must include tracked match_max_chain (4):\n{card}"
        );
        assert!(app.share_card_copied_feedback);

        let copied_snap = render_to_string(&mut app, 120, 40);
        assert!(
            copied_snap.contains("已复制至剪贴板"),
            "Finished overlay must show clipboard copy confirmation:\n{copied_snap}"
        );

        // 3. [C] hotkey works across all 4 locales with zero banned symbols
        for locale in Locale::ALL {
            app.locale = locale;
            app.last_share_card = None;
            app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE));
            let text = app
                .last_share_card
                .as_ref()
                .expect("Hotkey [C] must generate share card");
            assert!(!text.is_empty());
            assert_no_banned_symbols(text, &format!("Share Card {locale:?}"));
        }
    }
}
