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
    tabletop::render_tabletop,
    tour::render_tour,
    tournament::render_tournament,
    tutorial::render_tutorial,
    workshop::render_workshop,
};
use crate::widgets::{tr4, truncate_width};
use qbt_core::Phase;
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
        .block(Block::default().borders(Borders::ALL).title(tr4(
            app.locale,
            " 窗口过小 ",
            " 視窗過小 ",
            " Window Too Small ",
            " ウィンドウが小さすぎます ",
        )))
        .wrap(Wrap { trim: true });
        frame.render_widget(msg, area);
        return;
    }

    match app.screen {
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
    if app.controls_open {
        render_controls_modal(frame, app, area);
    }
}

pub fn render_status_bar(frame: &mut Frame, app: &App, area: Rect) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let hotkeys = match app.screen {
        ScreenMode::Menu => tr4(
            app.locale,
            " │ [↑/↓]模式 [Enter]进 [Tab]生涯↔自由 [D]换牌 [?]教学 [Y]每日 [U]轮抽 [N]工坊 [L]语 [Q]退",
            " │ [↑/↓]模式 [Enter]進 [Tab]生涯↔自由 [D]換牌 [?]教學 [Y]每日 [U]輪抽 [N]工坊 [L]語 [Q]退",
            " │ [Up/Dn]Mode [Enter]Go [Tab]Pool [D]Deck [?]Tut [Y]Daily [U]Draft [N]Shop [L]Lang [Q]Quit",
            " │ [↑/↓]選択 [Enter]決定 [Tab]切替 [D]デッキ [?]入門 [Y]日替 [U]ドラフト [N]工房 [L]語 [Q]終了",
        ),
        ScreenMode::Codex => tr4(
            app.locale,
            " │ [Tab]生涯↔自由 [←/→]切焦 [1-8]槽位 [/]搜 [+/-]编组 [U]出战 [S]开战 [Esc]返回",
            " │ [Tab]生涯↔自由 [←/→]切焦 [1-8]槽位 [/]搜 [+/-]編組 [U]出戰 [S]開戰 [Esc]返回",
            " │ [Tab]Career/Free [Lt/Rt]Focus [1-8]Slot [/]Find [+/-]Edit [U]Equip [S]Play [Esc]Back",
            " │ [Tab]プール切替 [←/→]移動 [1-8]枠 [/]検索 [+/-]編集 [U]装備 [S]対戦 [Esc]戻る",
        ),
        ScreenMode::Carnival => match app.carnival_view {
            CarnivalView::Select => tr4(
                app.locale,
                " │ [↑/↓]选关 [F]章节 [Enter]挑战 [I]导入QBP1 [K]设置 [L]语言 [Esc]菜单",
                " │ [↑/↓]選關 [F]章節 [Enter]挑戰 [I]匯入QBP1 [K]設定 [L]語言 [Esc]選單",
                " │ [Up/Dn]Select [F]Ch [Enter]Play [I]QBP1 [K]Ctrl [L]Lang [Esc]Menu",
                " │ [↑/↓]選択 [F]章 [Enter]挑戦 [I]QBP1 [K]設定 [L]言語 [Esc]戻る",
            ),
            CarnivalView::Play => match app
                .carnival_play
                .as_ref()
                .map(|p| p.play_state)
                .unwrap_or(PlayInputState::SelectCard)
            {
                PlayInputState::SelectCard => tr4(
                    app.locale,
                    " │ [←/→]选牌 [Enter/1-7]锁牌 [Tab]检视 [H]提示 [R]重开 [E]QBP1 [K]设置",
                    " │ [←/→]選牌 [Enter/1-7]鎖牌 [Tab]檢視 [H]提示 [R]重開 [E]QBP1 [K]設定",
                    " │ [Lt/Rt]Hand [Enter/1-7]Lock [Tab]Insp [H]Hint [R]Retry [E]QBP1 [K]Ctrl",
                    " │ [←/→]手札 [Enter/1-7]選択 [Tab]確認 [H]ヒント [R]再挑戦 [E]QBP1 [K]設定",
                ),
                PlayInputState::PlaceCard => tr4(
                    app.locale,
                    " │ [方向键]棋盘选格 [Enter]落牌 [Esc/右键]退回选牌 [H]提示 [R]重开 [K]设置",
                    " │ [方向鍵]棋盤選格 [Enter]落牌 [Esc/右鍵]退回選牌 [H]提示 [R]重開 [K]設定",
                    " │ [Arrows]Aim [Enter]Play [Esc/RClick]Back [H]Hint [R]Retry [K]Ctrl",
                    " │ [矢印]位置 [Enter]配置 [Esc/右クリック]戻る [H]ヒント [R]再挑戦 [K]設定",
                ),
                PlayInputState::InspectBoard => tr4(
                    app.locale,
                    " │ [检视棋盘 · 按 Esc/Tab 返回选牌] [方向键]查看卡牌 [K]设置",
                    " │ [檢視棋盤 · 按 Esc/Tab 返回選牌] [方向鍵]檢視卡牌 [K]設定",
                    " │ [InspectBoard · Esc/Tab Return] [Arrows]Inspect [K]Ctrl",
                    " │ [盤面確認 · Esc/Tab で戻る] [矢印]詳細確認 [K]設定",
                ),
            },
        },
        ScreenMode::Tour => tr4(
            app.locale,
            " │ [←/→]区域 [↑/↓]挑战者 [D]换出战牌组 [E]编辑 [A]难度 [Enter]迎战 [Esc]菜单",
            " │ [←/→]區域 [↑/↓]挑戰者 [D]換出戰牌組 [E]編輯 [A]難度 [Enter]迎戰 [Esc]選單",
            " │ [Lt/Rt]Region [Up/Dn]NPC [D]Deck [E]Edit [A]Diff [Enter]Battle [Esc]Menu",
            " │ [←/→]エリア [↑/↓]相手 [D]デッキ [E]編集 [A]難度 [Enter]対戦 [Esc]戻る",
        ),
        ScreenMode::Tournament => tr4(
            app.locale,
            " │ [↑/↓]轮次 [Enter]开始/继续/晋级 [D]换牌组 [Z]新手牌 [X]认输/清档 [Esc]大厅",
            " │ [↑/↓]輪次 [Enter]開始/繼續/晉級 [D]換牌組 [Z]新手牌 [X]認輸/清檔 [Esc]大廳",
            " │ [Up/Dn]Round [Enter]Play/Next [D]Deck [Z]Starter [X]Concede/Reset [Esc]Lobby",
            " │ [↑/↓]回戦 [Enter]開始/次戦 [D]デッキ [Z]初期 [X]棄権/消去 [Esc]ロビー",
        ),
        ScreenMode::GoldSaucer => tr4(
            app.locale,
            " │ [Tab/←/→]挑战↔生存 [↑/↓]选择 [Enter]开战/续打 [D]换牌组 [X]清档 [Esc]大厅",
            " │ [Tab/←/→]挑戰↔生存 [↑/↓]選擇 [Enter]開戰/續打 [D]換牌組 [X]清檔 [Esc]大廳",
            " │ [Tab/Lt/Rt]Ch/Surv [Up/Dn]Select [Enter]Play/Resume [D]Deck [X]Clear [Esc]Lobby",
            " │ [Tab/←/→]挑戦↔生存 [↑/↓]選択 [Enter]開始/再開 [D]デッキ [X]消去 [Esc]ロビー",
        ),
        ScreenMode::Honor => tr4(
            app.locale,
            " │ [Shift+R]重置生涯 [L]语言 [M]图形 [B]衬底 [K]设置 [Esc]大厅 [Q]退出",
            " │ [Shift+R]重置生涯 [L]語言 [M]圖形 [B]襯底 [K]設定 [Esc]大廳 [Q]退出",
            " │ [Shift+R]Reset Career [L]Lang [M]Gfx [B]Backdrop [K]Ctrl [Esc]Lobby [Q]Quit",
            " │ [Shift+R]キャリア初期化 [L]言語 [M]表示 [B]背景 [K]設定 [Esc]ロビー [Q]終了",
        ),
        ScreenMode::Daily => tr4(
            app.locale,
            " │ [←/→]切日期 [T]今日 [U]统一/自选牌组 [Enter]开始挑战 [L]语言 [Esc]大厅",
            " │ [←/→]切日期 [T]今日 [U]統一/自選牌組 [Enter]開始挑戰 [L]語言 [Esc]大廳",
            " │ [Lt/Rt]Date [T]Today [U]Deck Mode [Enter]Start [L]Lang [Esc]Lobby",
            " │ [←/→]日付 [T]本日 [U]デッキ切替 [Enter]開始 [L]言語 [Esc]ロビー",
        ),
        ScreenMode::Draft => tr4(
            app.locale,
            " │ [←/→/1-3]三选一 [Enter]确认/出战 [X]放弃进度 [L]语言 [Esc]保留断点返回",
            " │ [←/→/1-3]三選一 [Enter]確認/出戰 [X]放棄進度 [L]語言 [Esc]保留斷點返回",
            " │ [Lt/Rt/1-3]Pick [Enter]Confirm/Play [X]Abandon [L]Lang [Esc]Save & Lobby",
            " │ [←/→/1-3]3択 [Enter]決定/対戦 [X]放棄 [L]言語 [Esc]保存して戻る",
        ),
        ScreenMode::Workshop => tr4(
            app.locale,
            " │ [1-3]棋子 [P]放卡 [A]手牌 [F]P1/P2 [+/-]地形 [Z]撤销 [V]求解 [T]试玩 [E/I]QBP1 [O]克隆 [W/S]存取",
            " │ [1-3]棋子 [P]放卡 [A]手牌 [F]P1/P2 [+/-]地形 [Z]復原 [V]求解 [T]試玩 [E/I]QBP1 [O]複製 [W/S]存取",
            " │ [1-3]Pawn [P]Card [A]Hand [F]Side [+/-]Bonus [Z]Undo [V]Solve [T]Test [E/I]QBP1 [O]Clone [W/S]Slot",
            " │ [1-3]陣地 [P]配置 [A]手札 [F]陣営 [+/-]地形 [Z]戻す [V]解析 [T]試遊 [E/I]QBP1 [O]複製 [W/S]保存",
        ),
        ScreenMode::Tutorial => {
            let play = app.tutorial_play.as_ref();
            if play.is_some_and(|p| p.session.is_lesson_complete()) {
                tr4(
                    app.locale,
                    " │ [Enter]下一课/卡姆首战 [R]重练本课 [1-5]切课 [L]语言 [Esc]大厅",
                    " │ [Enter]下一課/卡姆首戰 [R]重練本課 [1-5]切課 [L]語言 [Esc]大廳",
                    " │ [Enter]Next/Kalm Debut [R]Retry [1-5]Lesson [L]Lang [Esc]Lobby",
                    " │ [Enter]次へ/カーム初戦 [R]再挑戦 [1-5]課切替 [L]言語 [Esc]ロビー",
                )
            } else {
                match play
                    .map(|p| p.play_state)
                    .unwrap_or(PlayInputState::SelectCard)
                {
                    PlayInputState::SelectCard => tr4(
                        app.locale,
                        " │ [←/→]选牌 [Enter/1-5]锁牌 [P]过牌 [Tab]检视 [R]重开 [[/]]切课 [Esc]大厅",
                        " │ [←/→]選牌 [Enter/1-5]鎖牌 [P]過牌 [Tab]檢視 [R]重開 [[/]]切課 [Esc]大廳",
                        " │ [Lt/Rt]Hand [Enter/1-5]Lock [P]Pass [Tab]Insp [R]Retry [[/]]Lesson [Esc]Lobby",
                        " │ [←/→]手札 [Enter/1-5]選択 [P]パス [Tab]確認 [R]再挑戦 [[/]]課 [Esc]ロビー",
                    ),
                    PlayInputState::PlaceCard => tr4(
                        app.locale,
                        " │ [方向键]移至★目标格 [Enter]落牌 [Esc/右键]退回选牌 [R]重开 [K]设置",
                        " │ [方向鍵]移至★目標格 [Enter]落牌 [Esc/右鍵]退回選牌 [R]重開 [K]設定",
                        " │ [Arrows]Aim ★Cell [Enter]Play [Esc/RClick]Back [R]Retry [K]Ctrl",
                        " │ [矢印]★マス移動 [Enter]配置 [Esc/右クリック]戻る [R]再挑戦 [K]設定",
                    ),
                    PlayInputState::InspectBoard => tr4(
                        app.locale,
                        " │ [检视棋盘 · Esc/Tab 返回选牌] [方向键]查看卡牌 [R]重开 [K]设置",
                        " │ [檢視棋盤 · Esc/Tab 返回選牌] [方向鍵]檢視卡牌 [R]重開 [K]設定",
                        " │ [InspectBoard · Esc/Tab Return] [Arrows]Inspect [R]Retry [K]Ctrl",
                        " │ [盤面確認 · Esc/Tab で戻る] [矢印]詳細確認 [R]再挑戦 [K]設定",
                    ),
                }
            }
        }
        ScreenMode::Replay => tr4(
            app.locale,
            " │ [←/→]步进 [A]Coach [T]Top5分析 [S]引擎 [1-3]失误 [Home/End]首尾 [Esc]返回",
            " │ [←/→]步進 [A]Coach [T]Top5分析 [S]引擎 [1-3]失誤 [Home/End]首尾 [Esc]返回",
            " │ [Lt/Rt]Step [A]Coach [T]Top5 [S]Mode [1-3]Jump [Home/End]Bounds [Esc]Back",
            " │ [←/→]コマ送 [A]コーチ [T]Top5 [S]方式 [1-3]移動 [Home/End]端 [Esc]戻る",
        ),
        ScreenMode::Tabletop => {
            if app.hotseat_curtain.is_some() {
                tr4(
                    app.locale,
                    " │ [Enter/Space]翻开手牌 [K]设置 [L]语言 [Esc]对局菜单",
                    " │ [Enter/Space]翻開手牌 [K]設定 [L]語言 [Esc]對局選單",
                    " │ [Enter/Space]Reveal Hand [K]Ctrl [L]Lang [Esc]Menu",
                    " │ [Enter/Space]手札を表示 [K]設定 [L]言語 [Esc]メニュー",
                )
            } else {
                match app.game.phase {
                    Phase::Mulligan => tr4(
                        app.locale,
                        " │ [Space/1-5]勾选 [A]全选 [Enter]确认 [K]设置 [L]语言 [Esc]主菜单",
                        " │ [Space/1-5]勾選 [A]全選 [Enter]確認 [K]設定 [L]語言 [Esc]主選單",
                        " │ [Space/1-5]Toggle [A]All [Enter]Confirm [K]Ctrl [L]Lang [Esc]Menu",
                        " │ [Space/1-5]選択 [A]全選択 [Enter]開始 [K]設定 [L]言語 [Esc]ロビー",
                    ),
                    Phase::Finished => tr4(
                        app.locale,
                        " │ [V]本局回放 [Enter/R]再来一局 [H/Esc]主菜单 [K]设置 [L]语言 [Q]退出",
                        " │ [V]本局回放 [Enter/R]再來一局 [H/Esc]主選單 [K]設定 [L]語言 [Q]退出",
                        " │ [V]Replay [Enter/R]Rematch [H/Esc]Menu [K]Ctrl [L]Lang [Q]Quit",
                        " │ [V]リプレイ [Enter/R]再戦 [H/Esc]ロビー [K]設定 [L]言語 [Q]終了",
                    ),
                    Phase::Playing => {
                        if app.presenter.is_blocking() {
                            tr4(
                                app.locale,
                                " │ [Space/Enter]快进演出 [K]速度设置 [Esc]对局菜单 [Q]退出",
                                " │ [Space/Enter]快轉演出 [K]速度設定 [Esc]對局選單 [Q]退出",
                                " │ [Space/Enter]Skip Anim [K]Speed/Controls [Esc]Menu [Q]Quit",
                                " │ [Space/Enter]演出スキップ [K]速度設定 [Esc]メニュー [Q]終了",
                            )
                        } else {
                            match app.play_state {
                                PlayInputState::SelectCard => {
                                    if app.tabletop_multipv_allowed() {
                                        tr4(
                                            app.locale,
                                            " │ [←/→]选牌 [Enter/1-9]锁牌 [Tab/I]检视 [P]过牌 [X]Top5分析 [K]设置 [Esc]菜单",
                                            " │ [←/→]選牌 [Enter/1-9]鎖牌 [Tab/I]檢視 [P]過牌 [X]Top5分析 [K]設定 [Esc]選單",
                                            " │ [Lt/Rt]Hand [Enter/1-9]Lock [Tab/I]Insp [P]Pass [X]Top5 [K]Ctrl [Esc]Menu",
                                            " │ [←/→]手札 [Enter/1-9]選択 [Tab/I]確認 [P]パス [X]Top5 [K]設定 [Esc]メニュー",
                                        )
                                    } else {
                                        tr4(
                                            app.locale,
                                            " │ [←/→]选牌 [Enter/1-9]锁牌 [Tab/I]检视 [P]过牌 [K]设置 [Esc]对局菜单",
                                            " │ [←/→]選牌 [Enter/1-9]鎖牌 [Tab/I]檢視 [P]過牌 [K]設定 [Esc]對局選單",
                                            " │ [Lt/Rt]Hand [Enter/1-9]Lock [Tab/I]Inspect [P]Pass [K]Ctrl [Esc]Menu",
                                            " │ [←/→]手札 [Enter/1-9]選択 [Tab/I]確認 [P]パス [K]設定 [Esc]メニュー",
                                        )
                                    }
                                }
                                PlayInputState::PlaceCard => tr4(
                                    app.locale,
                                    " │ [方向键]棋盘选格 [Enter]落牌 [Esc/右键]退回选牌 [K]设置 [L]语言",
                                    " │ [方向鍵]棋盤選格 [Enter]落牌 [Esc/右鍵]退回選牌 [K]設定 [L]語言",
                                    " │ [Arrows]Aim [Enter]Play [Esc/RClick]Back to Hand [K]Ctrl [L]Lang",
                                    " │ [矢印]マス移動 [Enter]配置 [Esc/右クリック]手札へ戻る [K]設定 [L]言語",
                                ),
                                PlayInputState::InspectBoard => tr4(
                                    app.locale,
                                    " │ [检视棋盘 · 按 取消/Tab 返回选牌] [方向键]查看卡牌 [K]设置",
                                    " │ [檢視棋盤 · 按 取消/Tab 返回選牌] [方向鍵]檢視卡牌 [K]設定",
                                    " │ [InspectBoard · Cancel/Tab Return] [Arrows]Inspect [K]Ctrl",
                                    " │ [盤面確認 · キャンセル/Tab で戻る] [矢印]詳細確認 [K]設定",
                                ),
                            }
                        }
                    }
                }
            }
        }
        ScreenMode::Gallery => tr4(
            app.locale,
            " │ [S]4×2网格 [L]语言 [M]模式 [B]衬底 [Ctrl+R]重载 [G]返回 [Q]退出",
            " │ [S]4×2網格 [L]語言 [M]模式 [B]襯底 [Ctrl+R]重載 [G]返回 [Q]退出",
            " │ [S]4x2 Grid [L]Lang [M]Mode [B]Backdrop [Ctrl+R]Reload [G]Back [Q]Quit",
            " │ [S]4×2一覧 [L]言語 [M]表示 [B]背景 [Ctrl+R]再読込 [G]戻る [Q]終了",
        ),
    };
    let th = app.theme.palette();
    let total_w = area.width as usize;
    let hk_w = hotkeys.width();

    if total_w > hk_w + 12 {
        let msg_budget = total_w - hk_w - 1;
        let msg = truncate_width(&app.status_line, msg_budget);
        let pad = msg_budget.saturating_sub(msg.width());
        let line = Line::from(vec![
            Span::raw(" "),
            Span::styled(msg, Style::default().fg(th.status_fg)),
            Span::raw(" ".repeat(pad)),
            Span::styled(hotkeys, Style::default().fg(th.text_dim)),
        ]);
        frame.render_widget(Paragraph::new(line), area);
    } else {
        let text = format!(" {}{}", app.status_line, hotkeys);
        let line = Line::from(Span::styled(
            truncate_width(&text, total_w),
            Style::default().fg(th.status_fg),
        ));
        frame.render_widget(Paragraph::new(line), area);
    }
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

            assert_eq!(app.screen, ScreenMode::Menu);
            terminal.draw(|f| render(f, &mut app)).unwrap();
            let menu_snap = buffer_to_string(terminal.backend());
            assert_no_banned_symbols(&menu_snap, &format!("Menu at ({w},{h})"));
            assert_eq!(
                app.hit_map.menu_items.len(),
                crate::app::MenuItem::ALL.len()
            );
            assert!(app.hit_map.menu_btn_start.is_some());
            assert!(app.hit_map.menu_btn_deck_pick.is_some());
            assert!(app.hit_map.menu_btn_deck_edit.is_some());

            // Select Free Battle (mode #5), render Free Battle setup chips, toggle First Player, launch!
            app.on_key(KeyEvent::new(KeyCode::Char('5'), KeyModifiers::NONE));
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

        terminal.draw(|f| render(f, &mut app)).unwrap();
        let free_battle_row = app.hit_map.menu_items[4].1;
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: free_battle_row.x + 1,
            row: free_battle_row.y,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.menu_cursor, 4);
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
        app.career_mode = false;
        app.on_key(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Tour);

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

        // Open [K] Controls modal, cycle speed -> Fast, style -> PlayStation, swap A<->B -> ON
        app.on_key(KeyEvent::new(KeyCode::Char('k'), KeyModifiers::NONE));
        assert!(app.controls_open);
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE)); // row 0: AnimSpeed -> Fast
        assert_eq!(app.controls.anim_speed, AnimSpeed::Fast);
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)); // row 1: PromptStyle -> Xbox -> PS
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.controls.prompt_style, GamepadPromptStyle::PlayStation);
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)); // row 2: swap_confirm_cancel -> true
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert!(app.controls.swap_confirm_cancel);

        // Rebind Confirm (row 3 + 4 = 7) to 'z' via live capture
        app.controls_cursor = 3 + 4; // RebindableAction::Confirm
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::NONE));
        assert_eq!(
            app.controls
                .keyboard
                .get(&RebindableAction::Confirm)
                .unwrap()[0],
            KeyToken::Char('z')
        );

        // Rebind Cancel (row 3 + 5 = 8) gamepad button via live gamepad capture
        app.controls_cursor = 3 + 5; // RebindableAction::Cancel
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
        app.on_key(KeyEvent::new(KeyCode::Char('5'), KeyModifiers::NONE));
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

        // 1. Lobby [Tab] toggles Career <-> Free Play and renders cleanly across all 6 sizes
        for (w, h) in REQUIRED_SIZES {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Career Lobby ({w}x{h})"));
            assert!(snap.contains("生涯卡池") || snap.contains("★生涯(锁)"));
        }
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert!(!app.career_mode);
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert!(app.career_mode);

        // 2. World Tour blocks locked Boss #145 in Career Mode with clear requirement message
        app.open_tour();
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
        assert!(
            snap.contains("猎血者升段"),
            "Must celebrate rank-up: {snap}"
        );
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
        app.controls.anim_speed = crate::input::AnimSpeed::Instant;

        // Open Shinra-8 Tournament screen via [T] and render 5+1 bracket across all 6 sizes
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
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

        // Enter Honor & Stats Hall via Menu hotkey `[H]`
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
                        assert!(snap.contains("血之女王已破"));
                        assert!(snap.contains("赤牙通关") || snap.contains("赤牙表演赛通关"));
                        assert!(snap.contains("[★金]"));
                        assert!(snap.contains("[●银]"));
                        assert!(snap.contains("[·铜]"));
                    }
                    Locale::ZhTw => {
                        assert!(snap.contains("血之女王已破"));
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

        // Open Honor Hall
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

        // Select Free Battle (mode #5) in Main Menu and render at 120x40
        app.on_key(KeyEvent::new(KeyCode::Char('5'), KeyModifiers::NONE));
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

            // 1. Main Menu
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
        assert_eq!(app.theme, ThemeId::Wireframe);
        app.open_controls_modal();
        app.controls_cursor = CONTROLS_MODAL_THEME_ROW;
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.theme, ThemeId::FF7Classic);
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        assert_eq!(app.theme, ThemeId::Mako);
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));

        let reloaded = App::new_with_dirs_and_opts(None, Some(dir.clone()), None, None);
        assert_eq!(reloaded.theme, ThemeId::Mako);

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

        // Navigate to FreeBattle and toggle Hotseat 2P via [V]
        app.menu_cursor = MenuItem::ALL
            .iter()
            .position(|&m| m == MenuItem::FreeBattle)
            .unwrap();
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

        app.menu_cursor = MenuItem::ALL
            .iter()
            .position(|&m| m == MenuItem::FreeBattle)
            .unwrap();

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

        // 1. Lobby menu briefing for KalmTutorial renders cleanly across sizes & 4 locales
        app.menu_cursor = MenuItem::ALL
            .iter()
            .position(|&m| m == MenuItem::KalmTutorial)
            .unwrap();
        for locale in Locale::ALL {
            app.locale = locale;
            let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
            term.draw(|f| render(f, &mut app)).unwrap();
            let snap = buffer_to_string(term.backend());
            assert_no_banned_symbols(&snap, &format!("Tutorial Lobby {locale:?}"));
        }
        app.locale = Locale::ZhCn;

        // 2. Press '?' from lobby to enter Lesson 1/5
        app.on_key(KeyEvent::new(KeyCode::Char('?'), KeyModifiers::NONE));
        assert_eq!(app.screen, ScreenMode::Tutorial);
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
}
