// SPDX-License-Identifier: GPL-3.0-only
use crate::{
    app::{
        App, difficulty_label,
        expedition::{Page, Target, best, wins},
        from_challenger_difficulty,
    },
    renderer::halfblock::{SpriteSize, render_sprite_on_bg},
    widgets::{
        button_bar::{ButtonOrientation, ButtonSpec, render_button_bar},
        cost_short, tr4, truncate_ellipsis,
    },
};
use qbt_core::{
    CardId, Locale, Player, Rarity, analyze_deck_curve_with_catalog, expedition::*,
    localized_rarity,
};
use ratatui::{
    Frame,
    layout::{
        Alignment,
        Constraint::{Length, Min, Percentage},
        Layout, Rect,
    },
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
};
type Hits = Vec<(Target, Rect)>;

pub fn title(l: Locale) -> &'static str {
    tr4(l, "魔晄远征", "魔晄遠征", "Mako Expedition", "魔晄遠征")
}
pub fn deck_label(l: Locale) -> &'static str {
    tr4(
        l,
        "牌组与魔晶石",
        "牌組與魔晶石",
        "Deck & Materia",
        "デッキとマテリア",
    )
}
pub fn ace(app: &App, deck: &[CardId]) -> CardId {
    *deck
        .iter()
        .max_by_key(|id| {
            let d = app.card_def(**id).unwrap();
            (d.rarity == Rarity::Legendary, d.power, d.id)
        })
        .unwrap()
}
pub fn badge(app: &App) -> String {
    let l = app.locale;
    if let Some(s) = &app.storage.data.active_expedition {
        return format!(
            "{} Act {}",
            tr4(l, "续打", "續打", "Resume", "再開"),
            s.act_index + 1
        );
    }
    let n = app.storage.data.expedition_stats.runs_cleared;
    if n == 0 {
        "NEW".into()
    } else {
        match l {
            Locale::ZhCn => format!("通关 {n} 次"),
            Locale::ZhTw => format!("通關 {n} 次"),
            Locale::En => format!("{n} clears"),
            Locale::Ja => format!("{n}回制覇"),
        }
    }
}
pub fn record(app: &App) -> String {
    let s = &app.storage.data.expedition_stats;
    format!(
        "{} Act {} · {}W · {} pts",
        tr4(app.locale, "最佳", "最佳", "Best", "最高"),
        s.best_act,
        s.best_wins,
        s.best_score
    )
}
fn medals(l: Locale) -> [&'static str; 3] {
    [
        tr4(
            l,
            "魔晄征服者",
            "魔晄征服者",
            "Mako Conqueror",
            "魔晄の征服者",
        ),
        tr4(
            l,
            "魔晶石收藏家",
            "魔晶石收藏家",
            "Materia Collector",
            "マテリア収集家",
        ),
        tr4(
            l,
            "无伤远征王",
            "無傷遠征王",
            "Flawless King",
            "無傷の遠征王",
        ),
    ]
}
pub fn honor(f: &mut Frame, app: &App, r: Rect) {
    let t = app.theme.palette();
    let l = app.locale;
    let s = &app.storage.data.expedition_stats;
    let summary = format!(
        " ★ {}  {} {} · Act {} · {} {}/20",
        tr4(
            l,
            "魔晄远征战绩与勋章",
            "魔晄遠征戰績與勳章",
            "Mako Expedition",
            "魔晄遠征戦績"
        ),
        tr4(l, "通关", "通關", "Clears", "制覇"),
        s.runs_cleared,
        s.best_act,
        tr4(l, "魔晶石", "魔晶石", "Materia", "マテリア"),
        s.discovered_relics.len()
    );
    let row = Line::from(
        medals(l)
            .into_iter()
            .zip(s.medals())
            .map(|(name, on)| {
                Span::styled(
                    format!("  {} {name}", if on { "★" } else { "○" }),
                    Style::default().fg(if on { t.accent } else { t.text_muted }),
                )
            })
            .collect::<Vec<_>>(),
    );
    f.render_widget(
        Paragraph::new(vec![Line::from(summary), row])
            .style(Style::default().bg(t.panel_bg).fg(t.accent_alt))
            .centered(),
        r,
    );
}
fn curve(app: &App, deck: &[CardId]) -> String {
    let c = analyze_deck_curve_with_catalog(deck, app.catalog).ranks;
    format!(
        "R1:{} R2:{} R3:{} ⇄:{}",
        c.rank1, c.rank2, c.rank3, c.replace
    )
}
fn card_line(app: &App, id: CardId) -> String {
    let d = app.card_def(id).unwrap();
    format!("{} P{}  {}", cost_short(d), d.power, app.card_name(id))
}
fn row(r: Rect, i: u16) -> Rect {
    Rect::new(r.x, r.y + i, r.width, 1)
}
fn text(f: &mut Frame, r: Rect, value: impl Into<String>, color: Color) {
    f.render_widget(
        Paragraph::new(value.into())
            .style(Style::default().fg(color))
            .wrap(Wrap { trim: true })
            .centered(),
        r,
    )
}
fn panel(f: &mut Frame, app: &App, r: Rect, label: &str, focus: bool, color: Color) -> Rect {
    let t = app.theme.palette();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(if focus {
            BorderType::Double
        } else {
            BorderType::Rounded
        })
        .title(format!(
            " {} ",
            truncate_ellipsis(label, r.width.saturating_sub(4) as usize)
        ))
        .title_alignment(Alignment::Center)
        .style(
            Style::default()
                .bg(if focus { t.card_matte } else { t.panel_bg })
                .fg(t.text),
        )
        .border_style(Style::default().fg(if focus { t.border_focus } else { color }));
    let inner = block.inner(r);
    f.render_widget(block, r);
    inner
}
fn art(f: &mut Frame, app: &App, r: Rect, id: CardId) {
    let d = app.card_def(id).unwrap();
    let spr = app.sprites.resolve(d);
    let (size, w) = if r.height >= 16 && r.width >= 32 {
        (SpriteSize::Detail24, 32)
    } else if r.height >= 12 && r.width >= 24 {
        (SpriteSize::Detail24, 24)
    } else {
        (SpriteSize::Mini12, 12)
    };
    let area = Rect::new(
        r.x + (r.width - w) / 2,
        r.y + (r.height - w / 2) / 2,
        w,
        w / 2,
    );
    render_sprite_on_bg(
        f.buffer_mut(),
        area,
        &spr,
        size,
        app.graphics,
        app.backdrop,
        Some(app.theme.palette().card_matte),
        &d.short_name,
    );
}
fn relic_names(s: &ExpeditionSession, l: Locale) -> String {
    s.relics
        .iter()
        .map(|r| r.name(l))
        .collect::<Vec<_>>()
        .join(" · ")
}
pub fn hud(f: &mut Frame, app: &mut App, r: Rect) {
    let l = app.locale;
    let t = app.theme.palette();
    let s = app.run();
    let region = [
        tr4(l, "东大陆", "東大陸", "East", "東大陸"),
        tr4(l, "西大陆", "西大陸", "West", "西大陸"),
        tr4(l, "魔晄深渊", "魔晄深淵", "Abyss", "魔晄深淵"),
    ][s.act_index];
    let hp = format!(
        " HP {}/{} {}{} ",
        s.hearts,
        s.max_hearts,
        "●".repeat(s.hearts as usize),
        "○".repeat((s.max_hearts - s.hearts) as usize)
    );
    let key = if app.glyphs().is_gamepad() { "" } else { "[R]" };
    let head = Line::from(vec![
        Span::raw(format!(" Act {} {region} │", s.act_index + 1)),
        Span::styled(
            hp,
            Style::default().fg(t.negative).add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!(
            "│ Gil {} │ {} │ {key}{} ×{}",
            s.gil,
            format_expedition_seed(s.seed),
            tr4(l, "魔晶石", "魔晶石", "Materia", "マテリア"),
            s.relics.len()
        )),
    ]);
    let active = app.expedition.hover;
    f.render_widget(
        Paragraph::new(head).centered().style(
            Style::default()
                .fg(if active { t.select_fg } else { t.accent })
                .bg(if active { t.select_bg } else { t.panel_bg }),
        ),
        row(r, 0),
    );
    if app.expedition_table() {
        let flash = app.expedition.flash_ms > 0;
        let phoenix = s
            .last_hook_logs
            .iter()
            .any(|x| x.relic == MateriaRelicId::Phoenix);
        let msg = if flash && phoenix {
            tr4(
                l,
                "★ 凤凰魔晶石护主免死！本战已免费重开",
                "★ 鳳凰魔晶石護主免死！本戰已免費重開",
                "★ Phoenix saved you! Free retry.",
                "★ フェニックス発動！無料で再戦",
            )
            .into()
        } else if flash {
            format!("★ {}", app.expedition.flash)
        } else {
            format!(
                "{}  │  {}",
                app.active_opponent_display_name(),
                relic_names(s, l)
            )
        };
        let style = if flash && (app.expedition.flash_ms / 300).is_multiple_of(2) {
            Style::default().bg(t.accent).fg(t.bg)
        } else {
            Style::default().bg(t.panel_bg).fg(t.accent_alt)
        };
        f.render_widget(
            Paragraph::new(msg)
                .style(style)
                .centered()
                .wrap(Wrap { trim: true }),
            Rect::new(r.x, r.y + 1, r.width, r.height - 1),
        );
    }
    app.expedition.hits = vec![(Target::Hud, r)];
}
fn buttons(app: &App) -> Vec<&'static str> {
    use Page::*;
    let l = app.locale;
    let hub = tr4(l, "返回大厅", "返回大廳", "Hub", "ロビー");
    let back = tr4(l, "取消", "取消", "Cancel", "戻る");
    let save = tr4(
        l,
        "保存并返回大厅",
        "儲存並返回大廳",
        "Save & exit",
        "保存して戻る",
    );
    let go = tr4(l, "继续推进", "繼續推進", "Continue", "進む");
    let pick = tr4(l, "确认选择", "確認選擇", "Choose", "決定");
    let deck = deck_label(l);
    let quit = tr4(l, "放弃远征", "放棄遠征", "Abandon", "遠征放棄");
    match app.expedition_page() {
        Start => vec![
            tr4(l, "开始魔晄远征", "開始魔晄遠征", "Start run", "出発"),
            tr4(
                l,
                "[S] 随机种子",
                "[S] 隨機種子",
                "[S] Reroll",
                "[S] ランダム",
            ),
            tr4(
                l,
                "[I] 输入种子",
                "[I] 輸入種子",
                "[I] Seed code",
                "[I] コード入力",
            ),
            hub,
        ],
        Map => vec![
            tr4(l, "进入该节点", "進入該節點", "Enter node", "進入"),
            deck,
            quit,
            save,
        ],
        Score | Advance => vec![go, deck, save],
        Cards => vec![
            pick,
            tr4(
                l,
                "跳过 +20 Gil",
                "跳過 +20 Gil",
                "Skip +20 Gil",
                "パス +20 Gil",
            ),
            deck,
            save,
        ],
        Relics | Campfire | Story => vec![pick, deck, save],
        Market => vec![
            tr4(l, "离开黑市", "離開黑市", "Leave shop", "退店"),
            deck,
            save,
        ],
        Input | Replace => vec![pick, back],
        Inspect => vec![back],
        Abandon => vec![quit, back],
        End => vec![
            tr4(l, "再来一趟远征", "再來一趟遠征", "New run", "再出発"),
            tr4(l, "复制种子码", "複製種子碼", "Copy seed", "コードをコピー"),
            hub,
        ],
    }
}
pub fn render(f: &mut Frame, app: &mut App, area: Rect) {
    use Page::*;
    let page = app.expedition_page();
    let t = app.theme.palette();
    let l = app.locale;
    let popup = matches!(page, Score | Abandon | Input | Replace | Inspect);
    let r = if popup {
        let w = area.width.min(if matches!(page, Input | Abandon) {
            62
        } else {
            110
        });
        let h = area.height.min(if matches!(page, Input | Abandon) {
            13
        } else {
            32
        });
        Rect::new(
            area.x + (area.width - w) / 2,
            area.y + (area.height - h) / 2,
            w,
            h,
        )
    } else {
        area
    };
    f.render_widget(Clear, r);
    f.render_widget(Block::default().style(Style::default().bg(t.bg)), r);
    let [head, body, bar, foot] =
        Layout::vertical([Length(1), Min(1), Length(3), Length(1)]).areas(r);
    let mut hits = Vec::new();
    if app.storage.data.active_expedition.is_some() && !popup {
        hud(f, app, head);
        hits.push((Target::Hud, head));
    } else {
        text(
            f,
            head,
            format!(
                "══  {}  ·  {}  ══",
                title(l),
                format_expedition_seed(
                    app.storage
                        .data
                        .active_expedition
                        .as_ref()
                        .map_or(app.expedition.seed, |s| s.seed)
                )
            ),
            t.accent,
        );
    }
    match page {
        Start | Cards | Relics | Campfire | Story => choices(f, app, body, &mut hits),
        Map => map(f, app, body, &mut hits),
        Market => market(f, app, body, &mut hits),
        Replace | Inspect | End | Advance => deck(f, app, body, &mut hits),
        Score => score(f, app, body),
        Input | Abandon => {
            let (label, msg) = if page == Input {
                (
                    "MAKO-XXXXXXXX",
                    format!("{}_", app.expedition.seed_input.as_ref().unwrap()),
                )
            } else {
                (
                    title(l),
                    tr4(
                        l,
                        "放弃本次远征并清除断点？",
                        "放棄本次遠征並清除斷點？",
                        "Abandon this run and erase its checkpoint?",
                        "遠征を放棄し、記録を消去しますか？",
                    )
                    .into(),
                )
            };
            let inner = panel(f, app, body, label, true, t.crimson);
            text(f, row(inner, inner.height / 2), msg, t.accent);
        }
    }
    let labels = buttons(app);
    debug_assert_eq!(labels.len(), page.buttons());
    let specs: Vec<_> = labels
        .iter()
        .enumerate()
        .map(|(i, label)| {
            ButtonSpec::new(
                label,
                if (page == Map && i == 2) || (page == Abandon && i == 0) {
                    t.negative
                } else {
                    t.accent
                },
            )
        })
        .collect();
    let u = &app.expedition;
    let rects = render_button_bar(
        f,
        bar,
        &specs,
        u.bar.unwrap_or(0),
        u.bar.is_some(),
        ButtonOrientation::Horizontal,
        1,
        &t,
        &app.glyphs(),
    );
    hits.extend(
        rects
            .into_iter()
            .enumerate()
            .map(|(i, r)| (Target::Bar(i), r)),
    );
    let g = app.glyphs();
    let hint = if u.notice.is_empty() {
        format!(
            "{} {}  ·  {} {}  ·  {} {}  ·  {} {}",
            g.dir_all(),
            tr4(l, "选择", "選擇", "Select", "選択"),
            g.focus_bar_key(),
            tr4(l, "底栏", "底欄", "Actions", "操作"),
            g.confirm(),
            tr4(l, "确认", "確認", "Confirm", "決定"),
            g.cancel(),
            tr4(l, "返回", "返回", "Back", "戻る")
        )
    } else {
        u.notice.clone()
    };
    text(
        f,
        foot,
        hint,
        if u.notice.is_empty() {
            t.text_muted
        } else {
            t.warning
        },
    );
    app.expedition.hits = hits;
}

fn story(e: ExpeditionEventId, l: Locale) -> &'static str {
    use ExpeditionEventId::*;
    match e {
        Moogle => tr4(
            l,
            "莫古利摇晃着一只发光的袋子。",
            "莫古利搖晃著一隻發光的袋子。",
            "A moogle shakes a glowing pouch.",
            "モーグリが光る袋を振っている。",
        ),
        MakoSpring => tr4(
            l,
            "泉眼泛起翠绿的涟漪。",
            "泉眼泛起翠綠的漣漪。",
            "Green ripples cross the spring.",
            "泉に緑の波紋が広がる。",
        ),
        Vault => tr4(
            l,
            "金库里仍有警戒机关。",
            "金庫裡仍有警戒機關。",
            "The vault is still trapped.",
            "金庫の罠はまだ生きている。",
        ),
        Cloak => tr4(
            l,
            "斗篷下伸出一只苍白的手。",
            "斗篷下伸出一隻蒼白的手。",
            "A pale hand reaches from the cloak.",
            "外套から白い手が伸びる。",
        ),
        Courier => tr4(
            l,
            "信使带来了密封的卡盒。",
            "信使帶來了密封的卡盒。",
            "A courier brings a sealed card case.",
            "配達人が封印されたカード箱を渡す。",
        ),
        Roulette => tr4(
            l,
            "轮盘缓缓转动，庄家等你下注。",
            "輪盤緩緩轉動，莊家等你下注。",
            "The wheel spins. The dealer waits.",
            "ルーレットが回り、賭けを待つ。",
        ),
        Altar => tr4(
            l,
            "古老的祭坛回应着祈祷。",
            "古老的祭壇回應著祈禱。",
            "The old altar answers your prayer.",
            "古い祭壇が祈りに応える。",
        ),
        Snowfield => tr4(
            l,
            "积雪下露出遗失的补给箱。",
            "積雪下露出遺失的補給箱。",
            "A lost supply crate surfaces in the snow.",
            "雪の中から補給箱が現れた。",
        ),
    }
}
fn choices(f: &mut Frame, app: &App, mut r: Rect, hits: &mut Hits) {
    use Page::*;
    let page = app.expedition_page();
    let l = app.locale;
    let t = app.theme.palette();
    if matches!(page, Campfire | Cards | Relics) {
        let caption = if page == Campfire {
            tr4(l, "魔晄营地", "魔晄營地", "Mako Camp", "魔晄キャンプ").to_owned()
        } else {
            format!(
                "{} · +{} Gil",
                tr4(l, "战利品", "戰利品", "Spoils", "戦利品"),
                app.run().history.last().map_or(0, |m| m.gil_earned)
            )
        };
        text(f, row(r, 0), caption, t.accent);
        r.y += 1;
        r.height -= 1;
    }
    let u = &app.expedition;
    let n = match page {
        Story => {
            let event = app.run().pending_event.unwrap();
            let [intro, options] = Layout::vertical([Length(6), Min(5)]).areas(r);
            r = options;
            let inner = panel(f, app, intro, event.name(l), false, t.accent);
            text(f, row(inner, 1), story(event, l), t.accent_alt);
            2
        }
        Cards | Relics => {
            let b = app.run().pending_reward.as_ref().unwrap();
            if page == Cards {
                b.cards.len()
            } else {
                b.relics.len()
            }
        }
        _ => 3,
    };
    let narrow = page == Start && r.width < 104;
    if narrow {
        let [list, details] = Layout::horizontal([Length(26), Min(1)]).areas(r);
        r = details;
        for (i, id) in ExpeditionStarterId::ALL.iter().enumerate() {
            let a = column_vertical(list, i, 3);
            let inner = panel(f, app, a, id.name(l), i == u.choice, t.border);
            text(
                f,
                row(inner, inner.height / 2),
                id.initial_relic().name(l),
                t.accent_alt,
            );
            hits.push((Target::Item(i), a));
        }
    }
    for i in 0..n {
        if narrow && i != u.choice {
            continue;
        }
        let a = if narrow { r } else { column(r, i, n) };
        let active = i == u.choice && u.bar.is_none();
        hits.push((Target::Item(i), a));
        match page {
            Start => {
                let st = ExpeditionStarterId::ALL[i];
                let d = st.deck();
                let m = st.initial_relic();
                let inner = panel(f, app, a, st.name(l), active, t.border);
                let [pic, stats, desc, name, effect] =
                    Layout::vertical([Min(6), Length(1), Length(3), Length(1), Length(4)])
                        .areas(inner);
                art(f, app, pic, ace(app, &d));
                text(f, stats, curve(app, &d), t.accent);
                text(f, desc, st.desc(l), t.text);
                text(f, name, format!("● {}", m.name(l)), t.positive);
                text(f, effect, m.desc(l), t.accent_alt);
            }
            Cards => {
                let s = app.run();
                let id = s.pending_reward.as_ref().unwrap().cards[i];
                super::draft::render_candidate_card(
                    f,
                    app,
                    a,
                    i,
                    id,
                    active,
                    s.deck.iter().filter(|&&x| x == id).count(),
                    r.height < 26,
                );
            }
            Relics => {
                let m = app.run().pending_reward.as_ref().unwrap().relics[i];
                let color = if m.rarity() == Rarity::Legendary {
                    t.replace_badge
                } else {
                    t.positive
                };
                let inner = panel(f, app, a, m.name(l), active, color);
                let [gem, rarity, effect] =
                    Layout::vertical([Percentage(40), Length(2), Min(4)]).areas(inner);
                text(
                    f,
                    gem,
                    "   /\\   \n  /  \\  \n / ●  \\ \n \\    / \n  \\  /  \n   \\/   ",
                    color,
                );
                text(f, rarity, localized_rarity(m.rarity(), l), color);
                text(f, effect, m.desc(l), t.text);
            }
            Campfire | Story => {
                let (name, desc) = if page == Story {
                    (
                        if i == 0 { "I" } else { "II" },
                        app.run().pending_event.unwrap().options()[i].desc(l),
                    )
                } else {
                    [
                        (tr4(l, "休息", "休息", "Rest", "休息"), "HP +1"),
                        (
                            tr4(l, "升级转化", "升級轉化", "Upgrade", "強化"),
                            ExpeditionEventAction::Salvage.desc(l),
                        ),
                        (
                            tr4(l, "搜集魔晄补给", "蒐集魔晄補給", "Scavenge", "補給"),
                            "+45 Gil",
                        ),
                    ][i]
                };
                let inner = panel(f, app, a, name, active, t.border);
                let [icon, body] = Layout::vertical([Percentage(40), Min(3)]).areas(inner);
                text(
                    f,
                    row(icon, icon.height / 2),
                    if page == Story {
                        "── ? ──"
                    } else {
                        ["── + ──", "── ▲ ──", "── Gil ──"][i]
                    },
                    t.accent,
                );
                text(f, body, desc, t.text);
            }
            _ => unreachable!(),
        }
    }
}
fn column(r: Rect, i: usize, n: usize) -> Rect {
    let x = r.width * i as u16 / n as u16;
    Rect::new(
        r.x + x,
        r.y,
        r.width * (i + 1) as u16 / n as u16 - x,
        r.height,
    )
}
fn column_vertical(r: Rect, i: usize, n: usize) -> Rect {
    let c = column(Rect::new(0, 0, r.height, r.width), i, n);
    Rect::new(r.x, r.y + c.x, r.width, c.width)
}
fn node_info(k: ExpeditionNodeKind, l: Locale) -> (&'static str, &'static str) {
    use ExpeditionNodeKind::*;
    match k {
        Skirmish => (
            tr4(l, "战斗", "戰鬥", "Duel", "対戦"),
            tr4(l, "获胜选卡", "獲勝選卡", "Win a card", "勝利でカード"),
        ),
        Elite => (
            tr4(l, "精英", "菁英", "Elite", "強敵"),
            tr4(
                l,
                "强敌 · 卡牌与魔晶石",
                "強敵 · 卡牌與魔晶石",
                "Tough rival · card and materia",
                "強敵 · カードとマテリア",
            ),
        ),
        Camp => (
            tr4(l, "营地", "營地", "Camp", "野営"),
            tr4(
                l,
                "休息、升级或补给",
                "休息、升級或補給",
                "Heal, upgrade or scavenge",
                "回復・強化・補給",
            ),
        ),
        Shop => (
            tr4(l, "黑市", "黑市", "Shop", "市場"),
            tr4(
                l,
                "交易卡牌、魔晶石或治疗",
                "交易卡牌、魔晶石或治療",
                "Buy cards, materia or healing",
                "カード・マテリア・治療",
            ),
        ),
        Event => (
            tr4(l, "奇遇", "奇遇", "Event", "遭遇"),
            tr4(
                l,
                "一段未知的旅途抉择",
                "一段未知的旅途抉擇",
                "A choice awaits",
                "未知の選択",
            ),
        ),
        Boss => (
            tr4(l, "首领", "首領", "Boss", "ボス"),
            tr4(
                l,
                "幕末决战 · 卡牌与魔晶石",
                "幕末決戰 · 卡牌與魔晶石",
                "Act finale · card and materia",
                "決戦 · カードとマテリア",
            ),
        ),
    }
}
fn map(f: &mut Frame, app: &App, r: Rect, hits: &mut Hits) {
    let s = app.run();
    let l = app.locale;
    let t = app.theme.palette();
    let u = &app.expedition;
    let [left, right] = Layout::horizontal([Percentage(60), Percentage(40)]).areas(r);
    let nodes = &s.acts[s.act_index].nodes;
    let choices = s.available_nodes();
    let focus = u.preview.unwrap_or(choices[u.choice].id);
    let pos = |node: &ExpeditionNode| {
        let count = nodes.iter().filter(|n| n.floor == node.floor).count();
        let i = nodes
            .iter()
            .filter(|n| n.floor == node.floor && n.id < node.id)
            .count();
        let x = left.x + 3 + (left.width - 3) * (2 * i + 1) as u16 / (2 * count) as u16;
        let y = left.y + 1 + (left.height - 3) * (4 - node.floor as u16) / 4;
        (x, y)
    };
    let pulse = if (app.ambient_elapsed_ms / 480).is_multiple_of(2) {
        t.border_focus
    } else {
        t.accent_alt
    };
    for layer in 0..3 {
        for node in nodes {
            let (x, y) = pos(node);
            for next in nodes.iter().filter(|n| node.next.contains(&n.id)) {
                let rank =
                    if s.visited_nodes.contains(&node.id) && s.visited_nodes.contains(&next.id) {
                        2
                    } else if Some(node.id) == s.current_node_id {
                        1
                    } else {
                        0
                    };
                if layer != rank {
                    continue;
                }
                let (xx, yy) = pos(next);
                let style = Style::default().fg([t.border_subtle, pulse, t.accent][rank]);
                let bend = (y + yy) / 2;
                let buf = f.buffer_mut();
                for v in yy + 1..y {
                    buf[(if v < bend { xx } else { x }, v)]
                        .set_symbol("│")
                        .set_style(style);
                }
                for col in x.min(xx)..=x.max(xx) {
                    let ch = if x == xx {
                        "│"
                    } else if col == x {
                        if x < xx { "┌" } else { "┐" }
                    } else if col == xx {
                        if x < xx { "┘" } else { "└" }
                    } else {
                        "─"
                    };
                    buf[(col, bend)].set_symbol(ch).set_style(style);
                }
                buf[(xx, yy + 1)].set_symbol("▲").set_style(style);
            }
        }
    }
    for node in nodes {
        let (x, y) = pos(node);
        let done = s.visited_nodes.contains(&node.id);
        let open = choices.iter().any(|n| n.id == node.id);
        let chosen = focus == node.id;
        let name = node_info(node.kind, l).0;
        let color = if done {
            t.accent
        } else if open {
            pulse
        } else if node.kind == ExpeditionNodeKind::Boss {
            t.crimson
        } else {
            t.text_muted
        };
        let area = Rect::new(x - 5, y, 11, 1);
        let label = if done {
            format!("★ {name}")
        } else if open {
            format!("║ {name} ║")
        } else {
            format!("[{name}]")
        };
        let style = if chosen {
            Style::default().fg(t.select_fg).bg(t.select_bg)
        } else {
            Style::default().fg(color)
        };
        f.render_widget(Paragraph::new(label).centered().style(style), area);
        text(
            f,
            Rect::new(left.x, y, 3, 1),
            format!("F{}", node.floor + 1),
            t.text_muted,
        );
        hits.push((Target::Node(node.id), area));
    }
    let n = nodes.iter().find(|n| n.id == focus).unwrap();
    let (name, desc) = node_info(n.kind, l);
    let inner = panel(
        f,
        app,
        right,
        &format!("F{} · {name}", n.floor + 1),
        false,
        t.accent,
    );
    let mut lines = vec![
        Line::from(""),
        Line::styled(desc, Style::default().fg(t.accent)),
    ];
    if let Some(entry) = n
        .npc_id
        .as_deref()
        .and_then(super::tour::tour_find_by_npc_id)
    {
        lines.push(Line::from(format!(
            "{} · {}",
            entry.display_name(l),
            difficulty_label(from_challenger_difficulty(n.difficulty), l)
        )));
        lines.push(Line::from(format!(
            "+{} Gil",
            match n.kind {
                ExpeditionNodeKind::Boss => 120,
                ExpeditionNodeKind::Elite => 90,
                _ => 60,
            } + if s.relics.contains(&MateriaRelicId::GilUp) {
                35
            } else {
                0
            }
        )));
    }
    if u.preview.is_some() {
        lines.push(Line::styled(
            tr4(
                l,
                "仅预览 · 确认回到分支",
                "僅預覽 · 確認回到分支",
                "Preview · Confirm to return",
                "確認で分岐へ戻る",
            ),
            Style::default().fg(t.warning),
        ))
    }
    lines.extend([
        Line::from(""),
        Line::from(curve(app, &s.deck)),
        Line::from("──── ● ────"),
        Line::styled(relic_names(s, l), Style::default().fg(t.positive)),
    ]);
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: true })
            .centered()
            .style(Style::default().fg(t.text)),
        inner,
    );
}

fn market(f: &mut Frame, app: &App, r: Rect, hits: &mut Hits) {
    let l = app.locale;
    let t = app.theme.palette();
    let s = app.run();
    let m = s.pending_shop.as_ref().unwrap();
    let [list, detail] = Layout::horizontal([Percentage(51), Percentage(49)]).areas(r);
    let title = tr4(l, "神罗黑市", "神羅黑市", "Shinra Market", "神羅闇市");
    let discount = if s.relics.contains(&MateriaRelicId::LuckPlus) {
        tr4(l, " · 75折", " · 75折", " · -25%", " · 25%引")
    } else {
        ""
    };
    let inner = panel(
        f,
        app,
        list,
        &format!("{title}{discount} · {} Gil", s.gil),
        false,
        t.accent,
    );
    let selected = app.expedition.choice;
    let c = m.cards.len();
    let end = c + m.relics.len();
    let mut y = 0;
    for i in 0..=end {
        if i == 0 || i == c || i == end {
            let label = if i == 0 {
                tr4(l, "卡牌", "卡牌", "Cards", "カード")
            } else if i == c {
                tr4(l, "魔晶石", "魔晶石", "Materia", "マテリア")
            } else {
                tr4(l, "紧急医疗", "緊急醫療", "Medical", "治療")
            };
            text(f, row(inner, y), format!("── {label} ──"), t.accent);
            y += 1;
        }
        let (name, price, sold) = if i < c {
            let a = &m.cards[i];
            (app.card_name(a.item).to_string(), a.price_gil, a.sold)
        } else if i < end {
            let a = &m.relics[i - c];
            (a.item.name(l).into(), a.price_gil, a.sold)
        } else {
            ("HP +1".into(), m.heal_price, false)
        };
        let price = if sold {
            tr4(l, "售罄", "售罄", "Sold", "完売").into()
        } else {
            format!("{price} Gil")
        };
        let focus = i == selected && app.expedition.bar.is_none();
        let style = if !app.market_enabled(i) {
            Style::default().fg(t.text_dim)
        } else if focus {
            Style::default().fg(t.select_fg).bg(t.select_bg)
        } else {
            Style::default().fg(t.text)
        };
        let a = row(inner, y);
        let [left, right] = Layout::horizontal([Min(1), Length(9)]).areas(a);
        f.render_widget(
            Paragraph::new(format!("{} {}", if focus { "▸" } else { " " }, name)).style(style),
            left,
        );
        f.render_widget(Paragraph::new(price).right_aligned().style(style), right);
        hits.push((Target::Item(i), a));
        y += 1;
    }
    if selected < c {
        let id = m.cards[selected].item;
        super::draft::render_candidate_card(
            f,
            app,
            detail,
            selected,
            id,
            true,
            s.deck.iter().filter(|&&x| x == id).count(),
            r.height < 26,
        );
    } else if selected < end {
        let a = m.relics[selected - c].item;
        let inner = panel(f, app, detail, a.name(l), true, t.accent);
        text(
            f,
            inner,
            format!("\n{}\n\n{}", localized_rarity(a.rarity(), l), a.desc(l)),
            t.positive,
        );
    } else {
        text(
            f,
            detail,
            format!("\n\n HP {} / {}  +1", s.hearts, s.max_hearts),
            t.positive,
        );
    }
}
fn replacement(app: &App) -> Option<CardId> {
    let s = app.run();
    let i = app.expedition.choice;
    match s.phase {
        ExpeditionPhase::BattleReward => Some(s.pending_reward.as_ref().unwrap().cards[i]),
        ExpeditionPhase::Shop => Some(s.pending_shop.as_ref().unwrap().cards[i].item),
        _ => None,
    }
}
fn deck(f: &mut Frame, app: &App, r: Rect, hits: &mut Hits) {
    use Page::*;
    let page = app.expedition_page();
    let s = app.run();
    let t = app.theme.palette();
    let l = app.locale;
    let u = &app.expedition;
    let [left, right] = Layout::horizontal([Percentage(46), Percentage(54)]).areas(r);
    let label = if page == Replace {
        tr4(
            l,
            "选择替换槽位",
            "選擇替換欄位",
            "Choose slot",
            "交換するカード",
        )
    } else {
        deck_label(l)
    };
    let inner = panel(f, app, left, &format!("{label} · 15"), false, t.border);
    text(f, row(inner, 0), curve(app, &s.deck), t.accent);
    let offset = (u.slot.unwrap_or(0) + 1).saturating_sub((inner.height - 1) as usize);
    for (i, &id) in s
        .deck
        .iter()
        .enumerate()
        .skip(offset)
        .take((inner.height - 1) as usize)
    {
        let a = row(inner, 1 + (i - offset) as u16);
        let focus = page == Replace && Some(i) == u.slot;
        let style = if focus {
            Style::default().fg(t.select_fg).bg(t.select_bg)
        } else {
            Style::default().fg(t.text)
        };
        f.render_widget(
            Paragraph::new(format!(" {:02}  {}", i + 1, card_line(app, id))).style(style),
            a,
        );
        if page == Replace {
            hits.push((Target::Slot(i), a));
        }
    }
    match page {
        Replace => {
            let slot = u.slot.unwrap();
            let old = s.deck[slot];
            let next = replacement(app);
            let inner = panel(f, app, right, &card_line(app, old), false, t.accent);
            if let Some(id) = next {
                let mut d = s.deck.clone();
                d[slot] = id;
                let [pic, desc] = Layout::vertical([Min(6), Length(6)]).areas(inner);
                art(f, app, pic, id);
                text(
                    f,
                    desc,
                    format!(
                        "{}\n  ↓  \n{}\n\n{}",
                        curve(app, &s.deck),
                        curve(app, &d),
                        card_line(app, id)
                    ),
                    t.accent_alt,
                );
            } else {
                art(f, app, inner, old);
                text(
                    f,
                    row(inner, inner.height - 1),
                    format!(
                        "{} → {}",
                        localized_rarity(Rarity::Standard, l),
                        localized_rarity(Rarity::Legendary, l)
                    ),
                    t.accent,
                );
            }
        }
        Inspect => {
            let inner = panel(
                f,
                app,
                right,
                &format!("● {}/20", s.relics.len()),
                false,
                t.accent,
            );
            let [list, detail] = Layout::vertical([Min(4), Length(6)]).areas(inner);
            let start = (u.relic + 1).saturating_sub(list.height as usize);
            for (i, m) in s
                .relics
                .iter()
                .enumerate()
                .skip(start)
                .take(list.height as usize)
            {
                let a = row(list, (i - start) as u16);
                let style = if i == u.relic {
                    Style::default().fg(t.select_fg).bg(t.select_bg)
                } else {
                    Style::default().fg(t.text)
                };
                f.render_widget(
                    Paragraph::new(format!(
                        " ● {} · {}",
                        m.name(l),
                        localized_rarity(m.rarity(), l)
                    ))
                    .style(style),
                    a,
                );
                hits.push((Target::Relic(i), a));
            }
            text(f, detail, s.relics[u.relic].desc(l), t.positive);
        }
        End | Advance => {
            let win = s.phase == ExpeditionPhase::Victory;
            let name = if page == Advance {
                tr4(
                    l,
                    "战利品已领取",
                    "戰利品已領取",
                    "Spoils collected",
                    "報酬獲得",
                )
            } else if win {
                tr4(l, "★ 远征凯旋", "★ 遠征凱旋", "★ Victory", "★ 遠征制覇")
            } else {
                tr4(l, "远征落败", "遠征落敗", "Defeated", "遠征失敗")
            };
            let color = if win || page == Advance {
                t.accent
            } else {
                t.crimson
            };
            let inner = panel(f, app, right, name, false, color);
            let [stats, relics] = Layout::vertical([Length(6), Min(4)]).areas(inner);
            text(
                f,
                row(stats, 0),
                format!("Act {} · {}W · {} pts", s.act_index + 1, wins(s), best(s)),
                color,
            );
            text(
                f,
                row(stats, 1),
                format_expedition_seed(s.seed),
                t.accent_alt,
            );
            for (i, m) in medals(l).iter().enumerate() {
                if app.storage.data.expedition_stats.new_medals[i] {
                    text(
                        f,
                        row(stats, 2 + i as u16),
                        format!("★ NEW · {m}"),
                        t.accent,
                    )
                }
            }
            text(f, relics, relic_names(s, l), t.positive);
        }
        _ => unreachable!(),
    }
}
fn score(f: &mut Frame, app: &App, r: Rect) {
    let s = app.run();
    let t = app.theme.palette();
    let l = app.locale;
    let result = s.compute_expedition_scores(app.catalog).unwrap();
    let winner = match result.winner {
        Some(Player::P1) => tr4(l, "胜利", "勝利", "Victory", "勝利"),
        Some(Player::P2) => tr4(l, "败北", "敗北", "Defeat", "敗北"),
        None => tr4(l, "平局", "平局", "Draw", "引き分け"),
    };
    let inner = panel(
        f,
        app,
        r,
        &format!("{}  {} : {}", winner, result.scores[0], result.scores[1]),
        true,
        t.accent,
    );
    let bonus = tr4(
        l,
        "魔晶石加分",
        "魔晶石加分",
        "Materia bonus",
        "マテリア加点",
    );
    let mut lines = vec![Line::styled(
        format!("P1  /  P2   ·   {bonus}"),
        Style::default().fg(t.accent),
    )];
    for (i, [a, b]) in result.base.rows.into_iter().enumerate() {
        let [x, y] = result.base.bonuses[i];
        lines.push(Line::from(format!(
            "{}  │  {a:>3} ({x:+})  :  {b:>3} ({y:+})  │  {:+}",
            i + 1,
            result.row_bonus[i]
        )));
    }
    let [a, b] = result.base.scores;
    let [x, y] = result.scores;
    lines.push(Line::styled(
        format!("{a} : {b}   →   {x} : {y}  ({:+})", x - a),
        Style::default().fg(t.accent),
    ));
    for c in result.contributions {
        lines.push(Line::styled(
            format!("● {}  {:+}", c.relic.name(l), c.amount),
            Style::default().fg(t.positive),
        ))
    }
    f.render_widget(
        Paragraph::new(lines)
            .centered()
            .style(Style::default().fg(t.text)),
        inner,
    );
}
