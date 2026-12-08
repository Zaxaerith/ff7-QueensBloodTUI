// SPDX-License-Identifier: GPL-3.0-only
//! Card definitions and declarative ability AST matching FF7QueensBloodClassic.

use crate::i18n::Locale;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub type CardId = u16;

pub const TOKEN_DIAMOND_DUST_2: CardId = 1961;
pub const TOKEN_DIAMOND_DUST_4: CardId = 1962;
pub const TOKEN_DIAMOND_DUST_6: CardId = 1963;

/// First 8 visual & gameplay research sample cards.
pub const SAMPLE_CARD_IDS: [CardId; 8] = [1, 4, 12, 35, 41, 86, 96, 143];

/// Coordinates viewed from Player 1 (left side): dx = right, dy = up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Offset {
    pub dx: i8,
    pub dy: i8,
}

impl Offset {
    pub const fn new(dx: i8, dy: i8) -> Self {
        Self { dx, dy }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rarity {
    Standard,
    Legendary,
    Token,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Ally,
    Enemy,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardStatus {
    Enhanced,
    Enfeebled,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SelectorScope {
    SelfCard,
    Cells,
    Board,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selector {
    pub scope: SelectorScope,
    pub side: Side,
    pub cells: Vec<Offset>,
    pub status: Option<CardStatus>,
    pub exclude_self: bool,
}

impl Selector {
    pub fn self_card() -> Self {
        Self {
            scope: SelectorScope::SelfCard,
            side: Side::Ally,
            cells: Vec::new(),
            status: None,
            exclude_self: false,
        }
    }

    pub fn cells(side: Side, offsets: &[Offset]) -> Self {
        Self {
            scope: SelectorScope::Cells,
            side,
            cells: offsets.to_vec(),
            status: None,
            exclude_self: false,
        }
    }

    pub fn board(side: Side, status: Option<CardStatus>, exclude_self: bool) -> Self {
        Self {
            scope: SelectorScope::Board,
            side,
            cells: Vec::new(),
            status,
            exclude_self,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Condition {
    pub status: CardStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Amount {
    Fixed(i64),
    ReplacedPower { factor: i64 },
    SourcePower { factor: i64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Power { target: Selector, amount: Amount },
    Destroy { target: Selector },
    AddToHand { cards: Vec<CardId> },
    Spawn { cards_by_rank: [CardId; 3] },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trigger {
    OnPlay,
    OnDestroy,
    OnReplace,
    FirstEnhanced,
    FirstEnfeebled,
    OnCardPlayed,
    OnCardDestroyed,
    OnCardAddedToHand,
}

impl Trigger {
    /// Canonical FF7QueensBloodClassic timing string used in RuleEvent reasons and JSON schemas.
    pub const fn as_str(self) -> &'static str {
        match self {
            Trigger::OnPlay => "onPlay",
            Trigger::OnDestroy => "onDestroy",
            Trigger::OnReplace => "onReplace",
            Trigger::FirstEnhanced => "firstEnhanced",
            Trigger::FirstEnfeebled => "firstEnfeebled",
            Trigger::OnCardPlayed => "onCardPlayed",
            Trigger::OnCardDestroyed => "onCardDestroyed",
            Trigger::OnCardAddedToHand => "onCardAddedToHand",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ability {
    Aura {
        target: Selector,
        amount: i64,
        condition: Option<Condition>,
    },
    Dynamic {
        count: Selector,
        amount: i64,
    },
    Threshold {
        power: i64,
        actions: Vec<Action>,
    },
    Triggered {
        timing: Trigger,
        watch: Option<Side>,
        actions: Vec<Action>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Placement {
    Normal,
    Replace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScorePolicy {
    Normal,
    WinnerTakesBoth,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardDef {
    pub id: CardId,
    pub name: String,
    pub name_zh: String,
    #[serde(default)]
    pub name_zh_tw: String,
    #[serde(default)]
    pub name_ja: String,
    pub short_name: String,
    pub cost: u8,
    pub power: i64,
    pub influence: Vec<Offset>,
    pub abilities: Vec<Ability>,
    pub description_zh: String,
    pub description_en: String,
    pub rarity: Rarity,
    pub placement: Placement,
    pub pawn_boost: u8,
    pub lane_bonus: i64,
    pub score_policy: ScorePolicy,
}

impl CardDef {
    /// Return the localized card name for `locale` with graceful fallback.
    pub fn localized_name(&self, locale: Locale) -> &str {
        match locale {
            Locale::ZhCn => {
                if !self.name_zh.is_empty() {
                    &self.name_zh
                } else {
                    &self.name
                }
            }
            Locale::ZhTw => {
                if !self.name_zh_tw.is_empty() {
                    &self.name_zh_tw
                } else if !self.name_zh.is_empty() {
                    &self.name_zh
                } else {
                    &self.name
                }
            }
            Locale::En => &self.name,
            Locale::Ja => {
                if !self.name_ja.is_empty() {
                    &self.name_ja
                } else {
                    &self.name
                }
            }
        }
    }
}

const CROSS: [Offset; 4] = [
    Offset::new(0, 1),
    Offset::new(-1, 0),
    Offset::new(1, 0),
    Offset::new(0, -1),
];

const ADJACENT: [Offset; 8] = [
    Offset::new(-1, 1),
    Offset::new(0, 1),
    Offset::new(1, 1),
    Offset::new(-1, 0),
    Offset::new(1, 0),
    Offset::new(-1, -1),
    Offset::new(0, -1),
    Offset::new(1, -1),
];

fn build_sample_catalog() -> Vec<CardDef> {
    vec![
        CardDef {
            id: 1,
            name: "Security Officer".into(),
            name_zh: "神罗保安兵".into(),
            name_zh_tw: "警備兵".into(),
            name_ja: "警備兵".into(),
            short_name: "SecOff".into(),
            cost: 1,
            power: 1,
            influence: CROSS.to_vec(),
            abilities: vec![],
            description_zh: "无特殊能力（十字四向占格）".into(),
            description_en: "No special ability (cross pawn spread).".into(),
            rarity: Rarity::Standard,
            placement: Placement::Normal,
            pawn_boost: 1,
            lane_bonus: 0,
            score_policy: ScorePolicy::Normal,
        },
        CardDef {
            id: 4,
            name: "J-Unit Sweeper".into(),
            name_zh: "J型清扫机".into(),
            name_zh_tw: "清掃機".into(),
            name_ja: "スイーパー".into(),
            short_name: "Sweeper".into(),
            cost: 2,
            power: 2,
            influence: vec![
                Offset::new(0, 1),
                Offset::new(1, 1),
                Offset::new(0, -1),
                Offset::new(1, -1),
            ],
            abilities: vec![],
            description_zh: "无特殊能力（前翼四格推进占格）".into(),
            description_en: "No special ability (forward-wing pawn spread).".into(),
            rarity: Rarity::Standard,
            placement: Placement::Normal,
            pawn_boost: 1,
            lane_bonus: 0,
            score_policy: ScorePolicy::Normal,
        },
        CardDef {
            id: 12,
            name: "Cactuar".into(),
            name_zh: "仙人掌怪".into(),
            name_zh_tw: "仙人掌怪".into(),
            name_ja: "サボテンダー".into(),
            short_name: "Cactuar".into(),
            cost: 1,
            power: 1,
            influence: vec![Offset::new(1, 0), Offset::new(0, -1)],
            abilities: vec![Ability::Aura {
                target: Selector::cells(Side::Ally, &[Offset::new(1, -2)]),
                amount: 3,
                condition: None,
            }],
            description_zh: "持续：右一、下二的友方力量 +3".into(),
            description_en: "Aura: Ally at (+1, -2) gains +3 power.".into(),
            rarity: Rarity::Standard,
            placement: Placement::Normal,
            pawn_boost: 1,
            lane_bonus: 0,
            score_policy: ScorePolicy::Normal,
        },
        CardDef {
            id: 35,
            name: "Tonberry King".into(),
            name_zh: "冬贝利王".into(),
            name_zh_tw: "冬貝利王".into(),
            name_ja: "トンベリキング".into(),
            short_name: "Tonberry".into(),
            cost: 2,
            power: 1,
            influence: vec![Offset::new(1, 0)],
            abilities: vec![Ability::Triggered {
                timing: Trigger::OnCardDestroyed,
                watch: Some(Side::Ally),
                actions: vec![Action::Power {
                    target: Selector::self_card(),
                    amount: Amount::Fixed(2),
                }],
            }],
            description_zh: "其他友方牌摧毁时：自身力量 +2".into(),
            description_en: "When another allied card is destroyed: +2 power.".into(),
            rarity: Rarity::Standard,
            placement: Placement::Normal,
            pawn_boost: 1,
            lane_bonus: 0,
            score_policy: ScorePolicy::Normal,
        },
        CardDef {
            id: 41,
            name: "Bomb".into(),
            name_zh: "爆弹怪".into(),
            name_zh_tw: "爆彈怪".into(),
            name_ja: "ボム".into(),
            short_name: "Bomb".into(),
            cost: 2,
            power: 2,
            influence: CROSS.to_vec(),
            abilities: vec![Ability::Triggered {
                timing: Trigger::OnDestroy,
                watch: None,
                actions: vec![Action::Power {
                    target: Selector::cells(Side::Both, &ADJACENT),
                    amount: Amount::Fixed(-4),
                }],
            }],
            description_zh: "摧毁时：周围八格双方力量 -4".into(),
            description_en: "On destroy: All cards in 8 adjacent tiles lose 4 power.".into(),
            rarity: Rarity::Standard,
            placement: Placement::Normal,
            pawn_boost: 1,
            lane_bonus: 0,
            score_policy: ScorePolicy::Normal,
        },
        CardDef {
            id: 86,
            name: "Cloud".into(),
            name_zh: "克劳德".into(),
            name_zh_tw: "克勞德".into(),
            name_ja: "クラウド".into(),
            short_name: "Cloud".into(),
            cost: 2,
            power: 3,
            influence: vec![Offset::new(1, 0)],
            abilities: vec![Ability::Threshold {
                power: 7,
                actions: vec![Action::Power {
                    target: Selector::cells(Side::Ally, &ADJACENT),
                    amount: Amount::Fixed(2),
                }],
            }],
            description_zh: "力量首次达到 7：周围八格友方力量 +2".into(),
            description_en: "First time power reaches 7: Adjacent allies gain +2 power.".into(),
            rarity: Rarity::Legendary,
            placement: Placement::Normal,
            pawn_boost: 1,
            lane_bonus: 0,
            score_policy: ScorePolicy::Normal,
        },
        CardDef {
            id: 96,
            name: "Shiva".into(),
            name_zh: "希瓦".into(),
            name_zh_tw: "濕婆".into(),
            name_ja: "シヴァ".into(),
            short_name: "Shiva".into(),
            cost: 2,
            power: 3,
            influence: vec![],
            abilities: vec![Ability::Triggered {
                timing: Trigger::OnPlay,
                watch: None,
                actions: vec![Action::Spawn {
                    cards_by_rank: [
                        TOKEN_DIAMOND_DUST_2,
                        TOKEN_DIAMOND_DUST_4,
                        TOKEN_DIAMOND_DUST_6,
                    ],
                }],
            }],
            description_zh: "入场：在己方空棋子格按等级生成力量 2/4/6 的钻石星尘".into(),
            description_en: "On play: Spawn Diamond Dust (power 2/4/6) on empty allied pawn tiles."
                .into(),
            rarity: Rarity::Legendary,
            placement: Placement::Normal,
            pawn_boost: 1,
            lane_bonus: 0,
            score_policy: ScorePolicy::Normal,
        },
        CardDef {
            id: 143,
            name: "Sephiroth".into(),
            name_zh: "萨菲罗斯".into(),
            name_zh_tw: "賽菲羅斯".into(),
            name_ja: "セフィロス".into(),
            short_name: "Sephir.".into(),
            cost: 3,
            power: 4,
            influence: CROSS.to_vec(),
            abilities: vec![Ability::Triggered {
                timing: Trigger::OnPlay,
                watch: None,
                actions: vec![Action::Destroy {
                    target: Selector::cells(Side::Enemy, &[Offset::new(0, 1), Offset::new(0, -1)]),
                }],
            }],
            description_zh: "入场：直接摧毁上、下方的敌方牌".into(),
            description_en: "On play: Destroy enemy cards directly above and below.".into(),
            rarity: Rarity::Legendary,
            placement: Placement::Normal,
            pawn_boost: 1,
            lane_bonus: 0,
            score_policy: ScorePolicy::Normal,
        },
        // Derived Diamond Dust tokens (so Shiva works end-to-end in M0!)
        CardDef {
            id: TOKEN_DIAMOND_DUST_2,
            name: "Diamond Dust 2".into(),
            name_zh: "钻石星尘 2".into(),
            name_zh_tw: "鑽石星塵 2".into(),
            name_ja: "ダイヤモンドダスト 2".into(),
            short_name: "Dust 2".into(),
            cost: 0,
            power: 2,
            influence: vec![],
            abilities: vec![],
            description_zh: "衍生牌：由希瓦在 1 级空棋子格自动生成".into(),
            description_en: "Token spawned by Shiva on a rank-1 tile.".into(),
            rarity: Rarity::Token,
            placement: Placement::Normal,
            pawn_boost: 1,
            lane_bonus: 0,
            score_policy: ScorePolicy::Normal,
        },
        CardDef {
            id: TOKEN_DIAMOND_DUST_4,
            name: "Diamond Dust 4".into(),
            name_zh: "钻石星尘 4".into(),
            name_zh_tw: "鑽石星塵 4".into(),
            name_ja: "ダイヤモンドダスト 4".into(),
            short_name: "Dust 4".into(),
            cost: 0,
            power: 4,
            influence: vec![],
            abilities: vec![],
            description_zh: "衍生牌：由希瓦在 2 级空棋子格自动生成".into(),
            description_en: "Token spawned by Shiva on a rank-2 tile.".into(),
            rarity: Rarity::Token,
            placement: Placement::Normal,
            pawn_boost: 1,
            lane_bonus: 0,
            score_policy: ScorePolicy::Normal,
        },
        CardDef {
            id: TOKEN_DIAMOND_DUST_6,
            name: "Diamond Dust 6".into(),
            name_zh: "钻石星尘 6".into(),
            name_zh_tw: "鑽石星塵 6".into(),
            name_ja: "ダイヤモンドダスト 6".into(),
            short_name: "Dust 6".into(),
            cost: 0,
            power: 6,
            influence: vec![],
            abilities: vec![],
            description_zh: "衍生牌：由希瓦在 3 级空棋子格自动生成".into(),
            description_en: "Token spawned by Shiva on a rank-3 tile.".into(),
            rarity: Rarity::Token,
            placement: Placement::Normal,
            pawn_boost: 1,
            lane_bonus: 0,
            score_policy: ScorePolicy::Normal,
        },
    ]
}

static CATALOG: OnceLock<Vec<CardDef>> = OnceLock::new();

pub fn all_sample_cards() -> &'static [CardDef] {
    CATALOG.get_or_init(build_sample_catalog)
}

pub fn sample_cards() -> Vec<&'static CardDef> {
    SAMPLE_CARD_IDS
        .iter()
        .filter_map(|&id| card_by_id(id))
        .collect()
}

pub fn card_by_id(id: CardId) -> Option<&'static CardDef> {
    crate::catalog::CardCatalog::embedded().get(id)
}
