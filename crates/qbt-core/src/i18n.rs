// SPDX-License-Identifier: GPL-3.0-only
//! Four-locale (`zh-CN` / `zh-TW` / `en` / `ja`) card localization and declarative `Ability` AST
//! description generator aligned with `FF7QueensBloodClassic/src/i18n/abilities.ts`.

use crate::card::{
    Ability, Action, Amount, CardDef, CardId, CardStatus, Placement, Rarity, ScorePolicy, Selector,
    SelectorScope, Side, Trigger,
};
use crate::catalog::CardCatalog;
use serde::{Deserialize, Serialize};

/// Supported UI / card description locales (`zh-CN` / `zh-TW` / `en` / `ja`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Locale {
    #[default]
    ZhCn,
    ZhTw,
    En,
    Ja,
}

impl Locale {
    pub const ALL: [Locale; 4] = [Locale::ZhCn, Locale::ZhTw, Locale::En, Locale::Ja];

    pub const fn code(self) -> &'static str {
        match self {
            Locale::ZhCn => "zh-CN",
            Locale::ZhTw => "zh-TW",
            Locale::En => "en",
            Locale::Ja => "ja",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Locale::ZhCn => "简体中文",
            Locale::ZhTw => "繁體中文",
            Locale::En => "English",
            Locale::Ja => "日本語",
        }
    }

    /// Cycle through all 4 supported locales: `ZhCn -> ZhTw -> En -> Ja -> ZhCn`.
    pub const fn next(self) -> Self {
        match self {
            Locale::ZhCn => Locale::ZhTw,
            Locale::ZhTw => Locale::En,
            Locale::En => Locale::Ja,
            Locale::Ja => Locale::ZhCn,
        }
    }

    /// Backward-compatible alias for `Locale::next(self)`.
    pub const fn toggle(self) -> Self {
        self.next()
    }

    /// Tolerant BCP-47 / CLI code parser for `--lang` (case-insensitive, accepts `-` or `_`).
    /// Returns `None` for unrecognized language strings.
    pub fn from_code(code: &str) -> Option<Self> {
        let normalized = code.trim().to_ascii_lowercase().replace('_', "-");
        if normalized.is_empty() {
            return None;
        }
        match normalized.as_str() {
            "zh-cn" | "zh-hans" | "zh-sg" | "zh" | "cn" | "sc" => Some(Locale::ZhCn),
            "zh-tw" | "zh-hant" | "zh-hk" | "zh-mo" | "tw" | "tc" => Some(Locale::ZhTw),
            "en" => Some(Locale::En),
            "ja" | "jp" | "jpn" => Some(Locale::Ja),
            _ if normalized.starts_with("zh-hans-") => Some(Locale::ZhCn),
            _ if normalized.starts_with("zh-hant-") => Some(Locale::ZhTw),
            _ if normalized.starts_with("en-") => Some(Locale::En),
            _ if normalized.starts_with("ja-") => Some(Locale::Ja),
            _ => None,
        }
    }

    /// Resolve a BCP-47 language tag (e.g. `"en"`, `"zh-TW"`, `"ja-JP"`), defaulting to `ZhCn`.
    pub fn from_tag(tag: &str) -> Self {
        Self::from_code(tag).unwrap_or(Locale::ZhCn)
    }
}

/// Return the localized display name for `id` in `catalog`, falling back to `"#<id>"` if absent.
pub fn localized_card_name(catalog: &CardCatalog, id: CardId, locale: Locale) -> String {
    let Some(card) = catalog.get(id) else {
        return format!("#{id}");
    };
    card.localized_name(locale).to_string()
}

pub const fn localized_status(status: CardStatus, locale: Locale) -> &'static str {
    match (locale, status) {
        (Locale::ZhCn, CardStatus::Enhanced) => "强化",
        (Locale::ZhCn, CardStatus::Enfeebled) => "弱化",
        (Locale::ZhCn, CardStatus::Neutral) => "中性",
        (Locale::ZhTw, CardStatus::Enhanced) => "強化",
        (Locale::ZhTw, CardStatus::Enfeebled) => "弱化",
        (Locale::ZhTw, CardStatus::Neutral) => "中性",
        (Locale::En, CardStatus::Enhanced) => "Enhanced",
        (Locale::En, CardStatus::Enfeebled) => "Enfeebled",
        (Locale::En, CardStatus::Neutral) => "Neutral",
        (Locale::Ja, CardStatus::Enhanced) => "強化",
        (Locale::Ja, CardStatus::Enfeebled) => "弱体化",
        (Locale::Ja, CardStatus::Neutral) => "通常",
    }
}

pub const fn localized_rarity(rarity: Rarity, locale: Locale) -> &'static str {
    match (locale, rarity) {
        (Locale::ZhCn, Rarity::Standard) => "标准",
        (Locale::ZhCn, Rarity::Legendary) => "传奇",
        (Locale::ZhCn, Rarity::Token) => "衍生",
        (Locale::ZhTw, Rarity::Standard) => "標準",
        (Locale::ZhTw, Rarity::Legendary) => "傳奇",
        (Locale::ZhTw, Rarity::Token) => "衍生",
        (Locale::En, Rarity::Standard) => "Standard",
        (Locale::En, Rarity::Legendary) => "Legendary",
        (Locale::En, Rarity::Token) => "Token",
        (Locale::Ja, Rarity::Standard) => "スタンダード",
        (Locale::Ja, Rarity::Legendary) => "レジェンド",
        (Locale::Ja, Rarity::Token) => "生成",
    }
}

pub const fn localized_side(side: Side, locale: Locale) -> &'static str {
    match (locale, side) {
        (Locale::ZhCn, Side::Ally) => "友方",
        (Locale::ZhCn, Side::Enemy) => "敌方",
        (Locale::ZhCn, Side::Both) => "双方",
        (Locale::ZhTw, Side::Ally) => "友方",
        (Locale::ZhTw, Side::Enemy) => "敵方",
        (Locale::ZhTw, Side::Both) => "雙方",
        (Locale::En, Side::Ally) => "allied",
        (Locale::En, Side::Enemy) => "enemy",
        (Locale::En, Side::Both) => "allied and enemy",
        (Locale::Ja, Side::Ally) => "味方",
        (Locale::Ja, Side::Enemy) => "相手",
        (Locale::Ja, Side::Both) => "味方・相手",
    }
}

/// Return localized placement rule text (normal rank requirement, replacement, or auto-spawn token).
pub fn localized_placement_help(card: &CardDef, locale: Locale) -> String {
    if card.placement == Placement::Replace {
        return match locale {
            Locale::ZhCn => "替换并摧毁一张己方卡牌，占据其位置。".into(),
            Locale::ZhTw => "替換並摧毀一張己方卡牌，佔據其位置。".into(),
            Locale::En => "Destroy an allied card and take its place.".into(),
            Locale::Ja => "味方カード1枚を消滅させ、そのマスに上書き配置する。".into(),
        };
    }
    if card.cost == 0 {
        return match locale {
            Locale::ZhCn => "自动生成的衍生卡，只能由能力放上棋盘。".into(),
            Locale::ZhTw => "自動生成的衍生卡，只能由能力放上棋盤。".into(),
            Locale::En => "Generated token. An ability places it directly on the board.".into(),
            Locale::Ja => "能力によってのみ盤面へ生成される派生カード。".into(),
        };
    }
    match locale {
        Locale::ZhCn => format!("放在至少有 {} 个己方棋子的空格上。", card.cost),
        Locale::ZhTw => format!("放在至少有 {} 個己方棋子的空格上。", card.cost),
        Locale::En => format!(
            "Place on an empty space with at least {} allied pawns.",
            card.cost
        ),
        Locale::Ja => format!("ランク{}以上の空き自陣マスに配置する。", card.cost),
    }
}

/// Generate structured localized ability description lines directly from a card's `Ability` AST
/// and static modifiers (`pawn_boost`, `lane_bonus`, `score_policy`).
///
/// Mirrors `FF7QueensBloodClassic/src/i18n/abilities.ts::describeAbilities`:
/// - Every `Ability` renders one line
/// - `pawn_boost > 1`, `lane_bonus != 0`, and `ScorePolicy::WinnerTakesBoth` each append a line
/// - Normal non-replace cards (`cost > 0`) with no abilities/modifiers emit a "No special ability" line
/// - Pure replacement cards and `cost == 0` vanilla tokens return an empty `Vec` (their placement
///   behavior is described by `localized_placement_help`)
pub fn describe_abilities(card: &CardDef, catalog: &CardCatalog, locale: Locale) -> Vec<String> {
    let mut lines = Vec::new();

    for ability in &card.abilities {
        match ability {
            Ability::Aura {
                target,
                amount,
                condition,
            } => {
                let when = match condition {
                    Some(cond) => {
                        let status = localized_status(cond.status, locale);
                        match locale {
                            Locale::ZhCn => format!("自身处于{status}状态时"),
                            Locale::ZhTw => format!("自身處於{status}狀態時"),
                            Locale::En => format!("While this card is {status}"),
                            Locale::Ja => format!("このカードが{status}状態の間"),
                        }
                    }
                    None => match locale {
                        Locale::ZhCn => "在场期间".into(),
                        Locale::ZhTw => "在場期間".into(),
                        Locale::En => "While in play".into(),
                        Locale::Ja => "配置されている間".into(),
                    },
                };
                let effect = format_power_modify(target, Amount::Fixed(*amount), locale);
                lines.push(format_amount_line(&when, &effect, locale));
            }
            Ability::Dynamic { count, amount } => {
                let status = localized_status(count.status.unwrap_or(CardStatus::Neutral), locale);
                let side = localized_side(count.side, locale);
                let delta = signed_i64(*amount);
                let line = match locale {
                    Locale::ZhCn => {
                        format!("每有一张其他处于{status}状态的{side}卡，自身力量 {delta}")
                    }
                    Locale::ZhTw => {
                        format!("每有一張其他處於{status}狀態的{side}卡，自身力量 {delta}")
                    }
                    Locale::En => format!(
                        "This card's power {delta} for each other {status} card among the {side} cards"
                    ),
                    Locale::Ja => {
                        format!("他の{status}状態の{side}カード1枚につき、自身のパワー {delta}")
                    }
                };
                lines.push(line);
            }
            Ability::Threshold { power, actions } => {
                let when = match locale {
                    Locale::ZhCn => format!("力量首次达到 {power} 时"),
                    Locale::ZhTw => format!("力量首次達到 {power} 時"),
                    Locale::En => format!("The first time power reaches {power}"),
                    Locale::Ja => format!("パワーが初めて{power}以上になったとき"),
                };
                let effects = format_actions(actions, catalog, locale);
                lines.push(format_amount_line(&when, &effects, locale));
            }
            Ability::Triggered {
                timing,
                watch,
                actions,
            } => {
                let base_trigger = trigger_label(*timing, locale);
                let when = match watch {
                    Some(side) => {
                        let side_text = localized_side(*side, locale);
                        match locale {
                            Locale::ZhCn => format!("{base_trigger}（监听：{side_text}）"),
                            Locale::ZhTw => format!("{base_trigger}（監聽：{side_text}）"),
                            Locale::En => format!("{base_trigger} (cards: {side_text})"),
                            Locale::Ja => format!("{base_trigger}（対象：{side_text}）"),
                        }
                    }
                    None => base_trigger.to_string(),
                };
                let effects = format_actions(actions, catalog, locale);
                lines.push(format_amount_line(&when, &effects, locale));
            }
        }
    }

    if card.pawn_boost > 1 {
        lines.push(match locale {
            Locale::ZhCn => format!("占格时，棋子等级增加 {}（上限 3）", card.pawn_boost),
            Locale::ZhTw => format!("佔格時，棋子等級增加 {}（上限 3）", card.pawn_boost),
            Locale::En => format!(
                "Raise claimed tiles by {} ranks (maximum 3)",
                card.pawn_boost
            ),
            Locale::Ja => format!("陣地ランクを{}上げる（最大3）", card.pawn_boost),
        });
    }
    if card.lane_bonus != 0 {
        lines.push(match locale {
            Locale::ZhCn => format!("赢得本行时，额外获得 {} 分", card.lane_bonus),
            Locale::ZhTw => format!("贏得本行時，額外獲得 {} 分", card.lane_bonus),
            Locale::En => format!("Gain {} bonus points if you win this lane", card.lane_bonus),
            Locale::Ja => format!("この列で勝利すると、{}ポイント追加", card.lane_bonus),
        });
    }
    if card.score_policy == ScorePolicy::WinnerTakesBoth {
        lines.push(match locale {
            Locale::ZhCn => "此卡在场时，每行败者的力量也计入该行赢家的得分".into(),
            Locale::ZhTw => "此卡在場時，每行敗者的力量也計入該行贏家的得分".into(),
            Locale::En => {
                "While in play, each lane winner also scores the losing side's power".into()
            }
            Locale::Ja => "配置中、各列の勝者は敗者側のパワーも得点に加える".into(),
        });
    }
    if lines.is_empty() && card.placement != Placement::Replace && card.cost != 0 {
        lines.push(match locale {
            Locale::ZhCn => "无特殊能力".into(),
            Locale::ZhTw => "無特殊能力".into(),
            Locale::En => "No special ability".into(),
            Locale::Ja => "特殊能力なし".into(),
        });
    }

    lines
}

/// Produce a single-string summary for compact displays (such as `CardDef::description_zh` /
/// `description_en`), falling back to `localized_placement_help` when `describe_abilities` is empty.
pub fn describe_card_summary(card: &CardDef, catalog: &CardCatalog, locale: Locale) -> String {
    let lines = describe_abilities(card, catalog, locale);
    if lines.is_empty() {
        return localized_placement_help(card, locale);
    }
    let sep = match locale {
        Locale::ZhCn | Locale::ZhTw | Locale::Ja => "；",
        Locale::En => "; ",
    };
    lines.join(sep)
}

fn signed_i64(n: i64) -> String {
    if n > 0 {
        format!("+{n}")
    } else {
        n.to_string()
    }
}

fn format_list(items: &[String], locale: Locale) -> String {
    let sep = match locale {
        Locale::ZhCn | Locale::ZhTw | Locale::Ja => "、",
        Locale::En => ", ",
    };
    items.join(sep)
}

fn format_amount_line(when: &str, effect: &str, locale: Locale) -> String {
    match locale {
        Locale::ZhCn | Locale::ZhTw | Locale::Ja => format!("{when}：{effect}"),
        Locale::En => format!("{when}: {effect}"),
    }
}

fn format_amount(amount: Amount, locale: Locale) -> String {
    match amount {
        Amount::Fixed(n) => signed_i64(n),
        Amount::ReplacedPower { factor } => match locale {
            Locale::ZhCn => format!("被替换卡的力量 × {factor}"),
            Locale::ZhTw => format!("被替換卡的力量 × {factor}"),
            Locale::En => format!("replaced card's power × {factor}"),
            Locale::Ja => format!("上書きされたカードのパワー × {factor}"),
        },
        Amount::SourcePower { factor } => match locale {
            Locale::ZhCn => format!("本卡的力量 × {factor}"),
            Locale::ZhTw => format!("本卡的力量 × {factor}"),
            Locale::En => format!("this card's power × {factor}"),
            Locale::Ja => format!("自身のパワー × {factor}"),
        },
    }
}

fn format_power_modify(target: &Selector, amount: Amount, locale: Locale) -> String {
    let value = format_amount(amount, locale);
    if target.scope == SelectorScope::SelfCard {
        return match locale {
            Locale::ZhCn | Locale::ZhTw => format!("自身力量 {value}"),
            Locale::En => format!("This card's power {value}"),
            Locale::Ja => format!("自身のパワー {value}"),
        };
    }
    let side = localized_side(target.side, locale);
    match (locale, target.scope) {
        (Locale::ZhCn, SelectorScope::Cells) => format!("效果格内的{side}卡力量 {value}"),
        (Locale::ZhCn, SelectorScope::Board) => format!("场上的{side}卡力量 {value}"),
        (Locale::ZhTw, SelectorScope::Cells) => format!("效果格內的{side}卡力量 {value}"),
        (Locale::ZhTw, SelectorScope::Board) => format!("場上的{side}卡力量 {value}"),
        (Locale::En, SelectorScope::Cells) => format!("Power {value} for {side} cards in range"),
        (Locale::En, SelectorScope::Board) => {
            format!("Power {value} for {side} cards on the board")
        }
        (Locale::Ja, SelectorScope::Cells) => format!("効果マスの{side}カードのパワー {value}"),
        (Locale::Ja, SelectorScope::Board) => format!("盤面の{side}カードのパワー {value}"),
        (_, SelectorScope::SelfCard) => unreachable!(),
    }
}

fn format_action(action: &Action, catalog: &CardCatalog, locale: Locale) -> String {
    match action {
        Action::Power { target, amount } => format_power_modify(target, *amount, locale),
        Action::Destroy { target } => {
            if target.scope == SelectorScope::SelfCard {
                return match locale {
                    Locale::ZhCn => "摧毁自身".into(),
                    Locale::ZhTw => "摧毀自身".into(),
                    Locale::En => "Destroy this card".into(),
                    Locale::Ja => "自身を消滅させる".into(),
                };
            }
            let side = localized_side(target.side, locale);
            match (locale, target.scope) {
                (Locale::ZhCn, SelectorScope::Board) => format!("摧毁场上的{side}卡"),
                (Locale::ZhCn, _) => format!("摧毁效果格内的{side}卡"),
                (Locale::ZhTw, SelectorScope::Board) => format!("摧毀場上的{side}卡"),
                (Locale::ZhTw, _) => format!("摧毀效果格內的{side}卡"),
                (Locale::En, SelectorScope::Board) => format!("Destroy {side} cards on the board"),
                (Locale::En, _) => format!("Destroy {side} cards in range"),
                (Locale::Ja, SelectorScope::Board) => format!("盤面の{side}カードを消滅させる"),
                (Locale::Ja, _) => format!("効果マスの{side}カードを消滅させる"),
            }
        }
        Action::AddToHand { cards } => {
            let names: Vec<String> = cards
                .iter()
                .map(|&id| localized_card_name(catalog, id, locale))
                .collect();
            let joined = format_list(&names, locale);
            match locale {
                Locale::ZhCn => format!("将以下卡牌加入手牌：{joined}"),
                Locale::ZhTw => format!("將以下卡牌加入手牌：{joined}"),
                Locale::En => format!("Add to your hand: {joined}"),
                Locale::Ja => format!("手札に追加：{joined}"),
            }
        }
        Action::Spawn { cards_by_rank } => {
            let tiers: Vec<String> = cards_by_rank
                .iter()
                .enumerate()
                .map(|(i, &id)| {
                    let rank = i + 1;
                    let name = localized_card_name(catalog, id, locale);
                    match locale {
                        Locale::ZhCn => format!("棋子等级 {rank}：{name}"),
                        Locale::ZhTw => format!("棋子等級 {rank}：{name}"),
                        Locale::En => format!("Rank {rank}: {name}"),
                        Locale::Ja => format!("ランク{rank}：{name}"),
                    }
                })
                .collect();
            let joined = format_list(&tiers, locale);
            match locale {
                Locale::ZhCn => format!("在己方空棋子格按等级生成：{joined}"),
                Locale::ZhTw => format!("在己方空棋子格按等級生成：{joined}"),
                Locale::En => format!("Generate on empty allied spaces by rank: {joined}"),
                Locale::Ja => format!("空き自陣にランクに応じて生成：{joined}"),
            }
        }
    }
}

fn format_actions(actions: &[Action], catalog: &CardCatalog, locale: Locale) -> String {
    let rendered: Vec<String> = actions
        .iter()
        .map(|a| format_action(a, catalog, locale))
        .collect();
    format_list(&rendered, locale)
}

const fn trigger_label(timing: Trigger, locale: Locale) -> &'static str {
    match (locale, timing) {
        (Locale::ZhCn, Trigger::OnPlay) => "入场时",
        (Locale::ZhCn, Trigger::OnDestroy) => "被摧毁时",
        (Locale::ZhCn, Trigger::OnReplace) => "被替换时",
        (Locale::ZhCn, Trigger::FirstEnhanced) => "首次强化时",
        (Locale::ZhCn, Trigger::FirstEnfeebled) => "首次弱化时",
        (Locale::ZhCn, Trigger::OnCardPlayed) => "其他卡从手牌打出时",
        (Locale::ZhCn, Trigger::OnCardDestroyed) => "其他卡被摧毁时",
        (Locale::ZhCn, Trigger::OnCardAddedToHand) => "其他卡加入手牌时",
        (Locale::ZhTw, Trigger::OnPlay) => "入場時",
        (Locale::ZhTw, Trigger::OnDestroy) => "被摧毀時",
        (Locale::ZhTw, Trigger::OnReplace) => "被替換時",
        (Locale::ZhTw, Trigger::FirstEnhanced) => "首次強化時",
        (Locale::ZhTw, Trigger::FirstEnfeebled) => "首次弱化時",
        (Locale::ZhTw, Trigger::OnCardPlayed) => "其他卡從手牌打出時",
        (Locale::ZhTw, Trigger::OnCardDestroyed) => "其他卡被摧毀時",
        (Locale::ZhTw, Trigger::OnCardAddedToHand) => "其他卡加入手牌時",
        (Locale::En, Trigger::OnPlay) => "On play",
        (Locale::En, Trigger::OnDestroy) => "When destroyed",
        (Locale::En, Trigger::OnReplace) => "When replaced",
        (Locale::En, Trigger::FirstEnhanced) => "When first enhanced",
        (Locale::En, Trigger::FirstEnfeebled) => "When first enfeebled",
        (Locale::En, Trigger::OnCardPlayed) => "When another card is played from hand",
        (Locale::En, Trigger::OnCardDestroyed) => "When another card is destroyed",
        (Locale::En, Trigger::OnCardAddedToHand) => "When another card is added to hand",
        (Locale::Ja, Trigger::OnPlay) => "配置時",
        (Locale::Ja, Trigger::OnDestroy) => "消滅時",
        (Locale::Ja, Trigger::OnReplace) => "上書きされたとき",
        (Locale::Ja, Trigger::FirstEnhanced) => "初回強化時",
        (Locale::Ja, Trigger::FirstEnfeebled) => "初回弱体化時",
        (Locale::Ja, Trigger::OnCardPlayed) => "他のカードが手札から配置されたとき",
        (Locale::Ja, Trigger::OnCardDestroyed) => "他のカードが消滅したとき",
        (Locale::Ja, Trigger::OnCardAddedToHand) => "他のカードが手札に加わったとき",
    }
}
