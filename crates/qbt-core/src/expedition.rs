// SPDX-License-Identifier: GPL-3.0-only
//! Deterministic Mako Expedition. Save the session as an optional field in the host save.
use crate::challengers::{SHADOWBLOOD_QUEEN_ID, create_boss_game_with_catalog};
use crate::{
    BotView, CardCatalog, CardId, CardStatus, ChallengerCatalog, ChallengerDifficulty, Locale,
    Mulberry32, Placement, Rarity, engine::*, observe_game,
};
use ExpeditionNodeKind::*;
use MateriaRelicId::*;
use Player::{P1, P2};
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum ExpeditionError {
    #[error("Expected eight hexadecimal digits with optional MAKO- prefix")]
    InvalidSeed,
    #[error("Action unavailable in the current phase")]
    WrongPhase,
    #[error("Node is not reachable")]
    Unreachable,
    #[error("Invalid option or deck slot")]
    InvalidChoice,
    #[error("Insufficient gil")]
    InsufficientGil,
    #[error("Already at maximum health")]
    FullHealth,
    #[error("Invalid expedition map")]
    InvalidMap,
    #[error(transparent)]
    Engine(#[from] EngineError),
}
type Result<T> = std::result::Result<T, ExpeditionError>;
pub fn format_expedition_seed(seed: u32) -> String {
    format!("MAKO-{seed:08X}")
}
pub fn parse_expedition_seed(raw: &str) -> Result<u32> {
    let s = raw.trim().to_ascii_uppercase();
    let s = s.strip_prefix("MAKO-").unwrap_or(&s);
    if s.len() != 8 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ExpeditionError::InvalidSeed);
    }
    u32::from_str_radix(s, 16).map_err(|_| ExpeditionError::InvalidSeed)
}

type Text = [&'static str; 4];
fn local(locale: Locale, text: Text) -> &'static str {
    text[match locale {
        Locale::ZhCn => 0,
        Locale::ZhTw => 1,
        Locale::En => 2,
        Locale::Ja => 3,
    }]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExpeditionStarterId {
    BalancedVanguard,
    SacrificeChain,
    SummonAura,
}
impl ExpeditionStarterId {
    pub const ALL: [Self; 3] = [
        Self::BalancedVanguard,
        Self::SacrificeChain,
        Self::SummonAura,
    ];
    pub fn deck(self) -> Vec<CardId> {
        match self {
            Self::BalancedVanguard => vec![1, 1, 4, 5, 7, 7, 8, 8, 9, 11, 11, 12, 13, 14, 18],
            Self::SacrificeChain => vec![1, 1, 8, 10, 10, 12, 13, 20, 26, 27, 35, 40, 41, 43, 51],
            Self::SummonAura => vec![1, 1, 8, 8, 10, 10, 13, 13, 20, 31, 40, 48, 59, 96, 98],
        }
    }
    pub fn initial_relic(self) -> MateriaRelicId {
        match self {
            Self::BalancedVanguard => FirstStrike,
            Self::SacrificeChain => Fire,
            Self::SummonAura => Barrier,
        }
    }
    pub fn name(self, l: Locale) -> &'static str {
        local(
            l,
            match self {
                Self::BalancedVanguard => {
                    ["均衡先锋", "均衡先鋒", "Balanced Vanguard", "均衡の先鋒"]
                }
                Self::SacrificeChain => ["献祭摧毁", "獻祭摧毀", "Sacrifice Chain", "犠牲の連鎖"],
                Self::SummonAura => ["强化召唤", "強化召喚", "Summon Aura", "強化召喚"],
            },
        )
    }
    pub fn desc(self, l: Locale) -> &'static str {
        local(
            l,
            match self {
                Self::BalancedVanguard => [
                    "中路二阶起步，均衡铺场。",
                    "中路二階起步，均衡鋪場。",
                    "Open at rank 2 in the middle and spread out.",
                    "中央ランク2から全列に展開する。",
                ],
                Self::SacrificeChain => [
                    "连锁摧毁敌军，强化友军。",
                    "連鎖摧毀敵軍，強化友軍。",
                    "Chain enemy destruction to empower allies.",
                    "敵を連鎖破壊して味方を強化する。",
                ],
                Self::SummonAura => [
                    "依托两翼地形强化召唤兽。",
                    "依託兩翼地形強化召喚獸。",
                    "Use flank bonuses to empower summons.",
                    "上下の地形効果で召喚獣を強化する。",
                ],
            },
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MateriaRelicId {
    FirstStrike,
    VanguardPawn,
    Haste,
    Fire,
    Ice,
    Lightning,
    Barrier,
    Synergy,
    SummonMaster,
    Phoenix,
    GilUp,
    LuckPlus,
    HpUp,
    Darkside,
    Poison,
    Chocobo,
    ATBBoost,
    Revival,
    BahamutShard,
    ShadowbloodSeal,
}
impl MateriaRelicId {
    pub const ALL: [Self; 20] = [
        FirstStrike,
        VanguardPawn,
        Haste,
        Fire,
        Ice,
        Lightning,
        Barrier,
        Synergy,
        SummonMaster,
        Phoenix,
        GilUp,
        LuckPlus,
        HpUp,
        Darkside,
        Poison,
        Chocobo,
        ATBBoost,
        Revival,
        BahamutShard,
        ShadowbloodSeal,
    ];
    fn info(self) -> (u32, Text, Text) {
        match self {
            FirstStrike => (
                80,
                [
                    "先制魔晶石",
                    "先制魔晶石",
                    "First Strike",
                    "せんせいこうげき",
                ],
                [
                    "开局中行首格升至二阶",
                    "開局中行首格升至二階",
                    "Start at rank 2 on the middle home tile",
                    "中央左端がランク2で開始",
                ],
            ),
            VanguardPawn => (
                140,
                ["突击魔晶石", "突擊魔晶石", "Vanguard Pawn", "突撃"],
                [
                    "开局中行第二格放1枚己方棋子",
                    "開局中行第二格放1枚己方棋子",
                    "Start with a pawn one step ahead in the middle",
                    "中央左から2マス目に自軍のポーン1個",
                ],
            ),
            Haste => (
                120,
                ["加速魔晶石", "加速魔晶石", "Haste", "ヘイスト"],
                [
                    "换牌后额外抽1张",
                    "換牌後額外抽1張",
                    "Draw one extra card after mulligan",
                    "手札交換後に追加で1枚引く",
                ],
            ),
            Fire => (
                80,
                ["火焰魔晶石", "火焰魔晶石", "Fire", "ほのお"],
                [
                    "己方行动摧毁敌军时随机友军永久+1",
                    "己方行動摧毀敵軍時隨機友軍永久+1",
                    "Destroy an enemy on your move to give a random ally +1 permanently",
                    "自分の行動で敵を破壊すると味方1体が永続+1",
                ],
            ),
            Ice => (
                60,
                ["寒冰魔晶石", "寒冰魔晶石", "Ice", "れいき"],
                [
                    "中央格地形+2",
                    "中央格地形+2",
                    "Center tile +2",
                    "中央マスの地形+2",
                ],
            ),
            Lightning => (
                100,
                ["雷电魔晶石", "雷電魔晶石", "Lightning", "いかずち"],
                [
                    "每战首次触发至少2个事件的落牌永久+2",
                    "每戰首次觸發至少2個事件的落牌永久+2",
                    "First play per battle with 2+ events gains +2 permanently",
                    "各戦で初めてイベント2件以上を起こしたカードが永続+2",
                ],
            ),
            Barrier => (
                80,
                ["护盾魔晶石", "護盾魔晶石", "Barrier", "バリア"],
                [
                    "上下行首格地形各+1",
                    "上下行首格地形各+1",
                    "Top and bottom home tiles +1 each",
                    "上下列の左端の地形+1",
                ],
            ),
            Synergy => (
                120,
                ["魔晄增幅", "魔晄增幅", "Synergy", "魔晄増幅"],
                [
                    "结算时每行领先至少5分再加2分",
                    "結算時每行領先至少5分再加2分",
                    "Score +2 per lane led by 5 or more",
                    "5点差以上で勝つ列ごとに+2点",
                ],
            ),
            SummonMaster => (
                160,
                ["召唤魔晶石", "召喚魔晶石", "Summon Master", "しょうかん"],
                [
                    "打出的传奇卡永久+2",
                    "打出的傳奇卡永久+2",
                    "Legendary cards you play gain +2 permanently",
                    "出したレジェンドカードが永続+2",
                ],
            ),
            Phoenix => (
                160,
                ["凤凰魔晶石", "鳳凰魔晶石", "Phoenix", "フェニックス"],
                [
                    "每趟首次持有时战败免扣心重赛一次",
                    "每趟首次持有時戰敗免扣心重賽一次",
                    "Once per run retry a loss without losing a heart",
                    "遠征中1回だけ敗北時にハートを失わず再戦",
                ],
            ),
            GilUp => (
                80,
                ["基尔加成", "基爾加成", "Gil Up", "ギルアップ"],
                [
                    "每胜额外获得35 Gil",
                    "每勝額外獲得35 Gil",
                    "Earn 35 extra gil per win",
                    "勝利ごとに追加で35ギル",
                ],
            ),
            LuckPlus => (
                140,
                ["幸运魔晶石", "幸運魔晶石", "Luck Plus", "ラッキー"],
                [
                    "商店75折，战利品传奇权重翻倍",
                    "商店75折，戰利品傳奇權重翻倍",
                    "25% off shops and double legendary loot weight",
                    "店で25%引き、戦利品のレジェンド抽選重み2倍",
                ],
            ),
            HpUp => (
                100,
                ["体力魔晶石", "體力魔晶石", "HP Up", "HPアップ"],
                [
                    "获得时生命上限与当前生命各+1",
                    "獲得時生命上限與目前生命各+1",
                    "Gain 1 maximum and 1 current heart on pickup",
                    "入手時に最大・現在ハート各+1",
                ],
            ),
            Darkside => (
                120,
                ["暗黑魔晶石", "暗黑魔晶石", "Darkside", "あんこく"],
                [
                    "打出的替换卡永久+2",
                    "打出的替換卡永久+2",
                    "Replacement cards you play gain +2 permanently",
                    "出した上書きカードが永続+2",
                ],
            ),
            Poison => (
                100,
                ["猛毒魔晶石", "猛毒魔晶石", "Poison", "どく"],
                [
                    "第5回合起或对手刚跳过后首次落牌，最强敌军-1",
                    "第5回合起或對手剛跳過後首次落牌，最強敵軍-1",
                    "First play from turn 5 or after an enemy pass weakens the strongest enemy by 1",
                    "5ターン目以降または敵のパス直後の初プレイで最強の敵-1",
                ],
            ),
            Chocobo => (
                80,
                ["陆行鸟魔晶石", "陸行鳥魔晶石", "Chocobo", "チョコボ"],
                [
                    "同行已有2名友军时打出一阶非替换卡永久+1",
                    "同行已有2名友軍時打出一階非替換卡永久+1",
                    "Non-replacement rank 1 plays gain +1 permanently with 2 allies already in lane",
                    "味方2体以上の列に出す通常ランク1が永続+1",
                ],
            ),
            ATBBoost => (
                60,
                ["ATB增幅", "ATB增幅", "ATB Boost", "ATBブースト"],
                ["终局总分+1", "終局總分+1", "Final score +1", "最終得点+1"],
            ),
            Revival => (
                140,
                ["复活魔晶石", "復活魔晶石", "Revival", "そせい"],
                [
                    "每摧毁1名友军，下次落牌永久+1，可累积",
                    "每摧毀1名友軍，下次落牌永久+1，可累積",
                    "Each ally destroyed adds a stacking permanent +1 to your next play",
                    "味方が破壊されるたび次に出すカードに永続+1を蓄積",
                ],
            ),
            BahamutShard => (
                140,
                [
                    "巴哈姆特碎片",
                    "巴哈姆特碎片",
                    "Bahamut Shard",
                    "バハムートの欠片",
                ],
                [
                    "终局至少6名友军则总分+4",
                    "終局至少6名友軍則總分+4",
                    "Score +4 with at least 6 allies at the end",
                    "終了時に味方6体以上で+4点",
                ],
            ),
            ShadowbloodSeal => (
                160,
                ["黑红封印", "黑紅封印", "Shadowblood Seal", "紅き封印"],
                [
                    "获得时失去1心，至少留1心。终局每名强化友军所在行+1分",
                    "獲得時失去1心，至少留1心。終局每名強化友軍所在行+1分",
                    "Lose 1 heart down to 1 on pickup. Each enhanced ally scores +1 in its lane",
                    "入手時ハート-1（最低1）。終了時に強化した味方ごとにその列に+1点",
                ],
            ),
        }
    }
    pub fn price_gil(self) -> u32 {
        self.info().0
    }
    pub fn rarity(self) -> Rarity {
        if self.price_gil() >= 120 {
            Rarity::Legendary
        } else {
            Rarity::Standard
        }
    }
    pub fn name(self, l: Locale) -> &'static str {
        local(l, self.info().1)
    }
    pub fn desc(self, l: Locale) -> &'static str {
        local(l, self.info().2)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExpeditionNodeKind {
    Skirmish,
    Elite,
    Camp,
    Shop,
    Event,
    Boss,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpeditionNode {
    pub id: usize,
    pub floor: usize,
    pub kind: ExpeditionNodeKind,
    pub next: Vec<usize>,
    pub npc_id: Option<String>,
    pub difficulty: ChallengerDifficulty,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpeditionActMap {
    pub act_index: usize,
    pub nodes: Vec<ExpeditionNode>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpeditionMap {
    pub acts: Vec<ExpeditionActMap>,
}
impl ExpeditionMap {
    pub fn generate(seed: u32) -> Self {
        let mut rng = Mulberry32::new(seed);
        let mut acts = vec![];
        for act_index in 0..3 {
            let mut nodes = Vec::<ExpeditionNode>::new();
            let mut previous = 0..0;
            let mut middle = vec![Elite, Camp, Shop, Event, Skirmish, Skirmish];
            rng.shuffle(&mut middle);
            for floor in 0..5 {
                let mut kinds = match floor {
                    0 => vec![Skirmish; 2],
                    4 => vec![Boss],
                    _ => {
                        let mut k = vec![middle.pop().unwrap(), middle.pop().unwrap()];
                        if rng.next_u32() % 2 == 1 {
                            k.push(
                                [Camp, Shop, Event, Elite, Skirmish][rng.next_u32() as usize % 5],
                            );
                        }
                        k
                    }
                };
                rng.shuffle(&mut kinds);
                let start = nodes.len();
                for kind in kinds {
                    let pool: &[&str] = match (act_index, kind) {
                        (0, Boss) => &["regina"],
                        (1, Boss) => &["lidrehl", "wize-3"],
                        (_, Boss) => &[SHADOWBLOOD_QUEEN_ID],
                        (0, Elite) => &["isabelle", "darren-moore"],
                        (0, Skirmish) if floor == 0 => &["nene", "ned", "zahira"],
                        (0, Skirmish) => &["zogan", "devin-moore"],
                        (1, Elite) => &["navalan", "kadina"],
                        (1, Skirmish) => &["biff", "rolf", "bernard", "robin"],
                        (2, Elite) => &["vincent-gatekeeper"],
                        (2, Skirmish) => &["turner", "dale"],
                        _ => &[],
                    };
                    let npc_id = (!pool.is_empty())
                        .then(|| pool[rng.next_u32() as usize % pool.len()].to_owned());
                    let tier = act_index + usize::from(floor >= 3 || kind == Elite);
                    let difficulty = match tier {
                        0 => ChallengerDifficulty::Easy,
                        1 => ChallengerDifficulty::Normal,
                        _ => ChallengerDifficulty::Hard,
                    };
                    nodes.push(ExpeditionNode {
                        id: act_index * 16 + nodes.len(),
                        floor,
                        kind,
                        next: vec![],
                        npc_id,
                        difficulty,
                    });
                }
                let current = start..nodes.len();
                for (i, j) in previous.enumerate() {
                    let n = current.len();
                    let first = i % n;
                    let mut next = vec![nodes[start + first].id];
                    if n > 1 {
                        next.push(nodes[start + (first + 1) % n].id);
                    }
                    nodes[j].next = next;
                }
                previous = current;
            }
            acts.push(ExpeditionActMap { act_index, nodes });
        }
        Self { acts }
    }
    pub fn validate(&self) -> Result<()> {
        if self.acts.len() != 3 {
            return Err(ExpeditionError::InvalidMap);
        }
        for (a, act) in self.acts.iter().enumerate() {
            let nodes = &act.nodes;
            if act.act_index != a
                || [Camp, Shop, Event, Elite]
                    .iter()
                    .any(|k| !nodes.iter().any(|n| n.kind == *k))
            {
                return Err(ExpeditionError::InvalidMap);
            }
            for f in 0..5 {
                let count = nodes.iter().filter(|n| n.floor == f).count();
                if !match f {
                    0 => count == 2,
                    4 => count == 1,
                    _ => (2..=3).contains(&count),
                } {
                    return Err(ExpeditionError::InvalidMap);
                }
            }
            for n in nodes {
                if n.floor > 4
                    || nodes.iter().filter(|m| m.id == n.id).count() != 1
                    || (n.floor == 0 && n.kind != Skirmish)
                    || (n.floor == 4) != (n.kind == Boss)
                    || (a == 2
                        && n.kind == Boss
                        && n.npc_id.as_deref() != Some(SHADOWBLOOD_QUEEN_ID))
                    || (n.floor == 4) != n.next.is_empty()
                    || n.next
                        .iter()
                        .any(|id| !nodes.iter().any(|m| m.id == *id && m.floor == n.floor + 1))
                    || (n.floor > 0 && !nodes.iter().any(|m| m.next.contains(&n.id)))
                {
                    return Err(ExpeditionError::InvalidMap);
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExpeditionPhase {
    ChooseNode,
    InBattle,
    BattleReward,
    Camp,
    Shop,
    Event,
    Victory,
    Defeated,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExpeditionCampAction {
    Heal,
    Upgrade(usize),
    Scavenge,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpeditionCamp {
    pub suggested_slot: usize,
    pub suggested_card: CardId,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpeditionShop {
    pub cards: Vec<Offer<CardId>>,
    pub relics: Vec<Offer<MateriaRelicId>>,
    pub heal_price: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer<T> {
    pub item: T,
    pub price_gil: u32,
    pub sold: bool,
}
impl<T> Offer<T> {
    fn new(item: T, price_gil: u32) -> Self {
        Self {
            item,
            price_gil,
            sold: false,
        }
    }
    fn buy(&mut self, gil: &mut u32) -> Result<()> {
        if self.sold {
            return Err(ExpeditionError::InvalidChoice);
        }
        pay(gil, self.price_gil)?;
        self.sold = true;
        Ok(())
    }
}
fn pay(gil: &mut u32, price: u32) -> Result<()> {
    *gil = gil
        .checked_sub(price)
        .ok_or(ExpeditionError::InsufficientGil)?;
    Ok(())
}
impl ExpeditionShop {
    fn discount(&mut self) {
        for x in &mut self.cards {
            x.price_gil = x.price_gil * 3 / 4;
        }
        for x in &mut self.relics {
            x.price_gil = x.price_gil * 3 / 4;
        }
        self.heal_price = self.heal_price * 3 / 4;
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleReward {
    pub cards: Vec<CardId>,
    pub relics: Vec<MateriaRelicId>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpeditionRelicTrigger {
    pub relic: MateriaRelicId,
    pub amount: i64,
    pub row: Option<usize>,
    pub col: Option<usize>,
}
pub type ExpeditionBattleHookLog = Vec<ExpeditionRelicTrigger>;
impl ExpeditionRelicTrigger {
    fn new(relic: MateriaRelicId, amount: i64) -> Self {
        Self {
            relic,
            amount,
            row: None,
            col: None,
        }
    }
    fn at(mut self, r: usize, c: usize) -> Self {
        self.row = Some(r);
        self.col = Some(c);
        self
    }
    pub fn message(&self, l: Locale) -> String {
        format!("{} · {}", self.relic.name(l), self.relic.desc(l))
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpeditionMoveReport {
    pub events: Vec<RuleEvent>,
    pub triggered_relics: ExpeditionBattleHookLog,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpeditionBattleState {
    pub game: Game,
    pub lightning_used: bool,
    pub poison_used: bool,
    pub revival_charge: i64,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpeditionScoreBreakdown {
    pub base: Outcome,
    pub row_bonus: [i64; 3],
    pub scores: [i64; 2],
    pub winner: Option<Player>,
    pub contributions: ExpeditionBattleHookLog,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpeditionMatchRecord {
    pub node_id: usize,
    pub seed: u32,
    pub result: ExpeditionScoreBreakdown,
    pub gil_earned: u32,
    pub triggered_relics: ExpeditionBattleHookLog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExpeditionEventId {
    Moogle,
    MakoSpring,
    Vault,
    Cloak,
    Courier,
    Roulette,
    Altar,
    Snowfield,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExpeditionEventAction {
    BuyRelic,
    Heal,
    Raid,
    Trade,
    Upgrade,
    Spin,
    Offer,
    Salvage,
    TakeGil,
}
impl ExpeditionEventAction {
    pub fn desc(self, l: Locale) -> &'static str {
        local(
            l,
            match self {
                Self::BuyRelic => [
                    "70 Gil 买一枚随机遗物",
                    "70 Gil 買一枚隨機遺物",
                    "Buy a random relic for 70 gil",
                    "70ギルでランダムな遺物1個",
                ],
                Self::Heal => [
                    "免费回复1心",
                    "免費回復1心",
                    "Restore 1 heart for free",
                    "無料でハート1回復",
                ],
                Self::Raid => [
                    "消耗1心获得120 Gil",
                    "消耗1心獲得120 Gil",
                    "Spend 1 heart for 120 gil",
                    "ハート1消費で120ギル",
                ],
                Self::Trade => [
                    "消耗1心换随机遗物",
                    "消耗1心換隨機遺物",
                    "Spend 1 heart for a random relic",
                    "ハート1消費でランダムな遺物1個",
                ],
                Self::Upgrade => [
                    "30 Gil 将指定标准卡换为随机传奇卡",
                    "30 Gil 將指定標準卡換為隨機傳奇卡",
                    "Pay 30 gil to turn a chosen standard card into a random legendary",
                    "30ギルで指定通常カードをランダムなレジェンドに交換",
                ],
                Self::Spin => [
                    "支付20 Gil，等概率获得0或100 Gil",
                    "支付20 Gil，等機率獲得0或100 Gil",
                    "Pay 20 gil for a 50% chance at 100 gil",
                    "20ギルで50%の確率で100ギル獲得",
                ],
                Self::Offer => [
                    "支付40 Gil 回复1心",
                    "支付40 Gil 回復1心",
                    "Pay 40 gil to restore 1 heart",
                    "40ギルでハート1回復",
                ],
                Self::Salvage => [
                    "免费将指定标准卡换为随机传奇卡",
                    "免費將指定標準卡換為隨機傳奇卡",
                    "Turn a chosen standard card into a random legendary for free",
                    "無料で指定通常カードをランダムなレジェンドに交換",
                ],
                Self::TakeGil => [
                    "免费获得25 Gil",
                    "免費獲得25 Gil",
                    "Collect 25 gil for free",
                    "無料で25ギル獲得",
                ],
            },
        )
    }
}
impl ExpeditionEventId {
    pub const ALL: [Self; 8] = [
        Self::Moogle,
        Self::MakoSpring,
        Self::Vault,
        Self::Cloak,
        Self::Courier,
        Self::Roulette,
        Self::Altar,
        Self::Snowfield,
    ];
    pub fn name(self, l: Locale) -> &'static str {
        local(
            l,
            match self {
                Self::Moogle => [
                    "莫古利行商",
                    "莫古利行商",
                    "Moogle Merchant",
                    "モーグリの行商",
                ],
                Self::MakoSpring => [
                    "古老魔晄泉",
                    "古老魔晄泉",
                    "Ancient Mako Spring",
                    "古い魔晄泉",
                ],
                Self::Vault => ["神罗密库", "神羅密庫", "Shinra Vault", "神羅の秘密金庫"],
                Self::Cloak => [
                    "黑斗篷交易",
                    "黑斗篷交易",
                    "Black Robe Bargain",
                    "黒マントとの取引",
                ],
                Self::Courier => [
                    "陆行鸟快运",
                    "陸行鳥快運",
                    "Chocobo Express",
                    "チョコボ急便",
                ],
                Self::Roulette => [
                    "金碟轮盘",
                    "金碟輪盤",
                    "Gold Saucer Roulette",
                    "ゴールドソーサーのルーレット",
                ],
                Self::Altar => ["古代祭坛", "古代祭壇", "Ancient Altar", "古代の祭壇"],
                Self::Snowfield => ["雪原拾遗", "雪原拾遺", "Snowfield Finds", "雪原の拾い物"],
            },
        )
    }
    pub fn options(self) -> [ExpeditionEventAction; 2] {
        use ExpeditionEventAction::*;
        [
            match self {
                Self::Moogle => BuyRelic,
                Self::MakoSpring => Heal,
                Self::Vault => Raid,
                Self::Cloak => Trade,
                Self::Courier => Upgrade,
                Self::Roulette => Spin,
                Self::Altar => Offer,
                Self::Snowfield => Salvage,
            },
            TakeGil,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpeditionSession {
    pub seed: u32,
    pub starter: ExpeditionStarterId,
    pub act_index: usize,
    pub current_node_id: Option<usize>,
    pub visited_nodes: Vec<usize>,
    pub acts: Vec<ExpeditionActMap>,
    pub hearts: u8,
    pub max_hearts: u8,
    pub gil: u32,
    pub deck: Vec<CardId>,
    pub relics: Vec<MateriaRelicId>,
    #[serde(default)]
    pub phoenix_used: bool,
    pub phase: ExpeditionPhase,
    pub active_battle: Option<ExpeditionBattleState>,
    pub pending_reward: Option<BattleReward>,
    pub pending_camp: Option<ExpeditionCamp>,
    pub pending_shop: Option<ExpeditionShop>,
    pub pending_event: Option<ExpeditionEventId>,
    #[serde(default)]
    pub last_suggestion: Option<ExpeditionCamp>,
    pub history: Vec<ExpeditionMatchRecord>,
    #[serde(default)]
    pub last_hook_logs: ExpeditionBattleHookLog,
}
fn choice<T>(items: &[T], idx: usize) -> Result<&T> {
    items.get(idx).ok_or(ExpeditionError::InvalidChoice)
}
impl ExpeditionSession {
    pub fn start(seed: u32, starter: ExpeditionStarterId) -> Result<Self> {
        let map = ExpeditionMap::generate(seed);
        map.validate()?;
        let deck = starter.deck();
        validate_deck(&deck, CardCatalog::embedded())?;
        Ok(Self {
            seed,
            starter,
            act_index: 0,
            current_node_id: None,
            visited_nodes: vec![],
            acts: map.acts,
            hearts: 3,
            max_hearts: 3,
            gil: 0,
            deck,
            relics: vec![starter.initial_relic()],
            phoenix_used: false,
            phase: ExpeditionPhase::ChooseNode,
            active_battle: None,
            pending_reward: None,
            pending_camp: None,
            pending_shop: None,
            pending_event: None,
            last_suggestion: None,
            history: vec![],
            last_hook_logs: vec![],
        })
    }
    fn has(&self, r: MateriaRelicId) -> bool {
        self.relics.contains(&r)
    }
    fn node(&self) -> &ExpeditionNode {
        self.acts[self.act_index]
            .nodes
            .iter()
            .find(|n| Some(n.id) == self.current_node_id)
            .unwrap()
    }
    pub fn available_nodes(&self) -> Vec<&ExpeditionNode> {
        if self.phase != ExpeditionPhase::ChooseNode {
            return vec![];
        }
        self.acts[self.act_index]
            .nodes
            .iter()
            .filter(|n| match self.current_node_id {
                None => n.floor == 0,
                Some(_) => self.node().next.contains(&n.id),
            })
            .collect()
    }
    fn advance(&mut self) {
        self.visited_nodes.push(self.node().id);
        self.phase = ExpeditionPhase::ChooseNode;
        if self.node().kind == Boss {
            if self.act_index == 2 {
                self.phase = ExpeditionPhase::Victory
            } else {
                self.act_index += 1;
                self.current_node_id = None
            }
        }
    }
    fn rng(&self, node_id: usize) -> Mulberry32 {
        Mulberry32::new(self.seed ^ (node_id as u32 + 1).wrapping_mul(0x9e3779b9))
    }
    fn relic_choices(&self, rng: &mut Mulberry32) -> Vec<MateriaRelicId> {
        let mut pool: Vec<_> = MateriaRelicId::ALL
            .into_iter()
            .filter(|&r| !self.has(r))
            .collect();
        rng.shuffle(&mut pool);
        pool.truncate(3);
        pool
    }
    fn cards(&self, rng: &mut Mulberry32, lucky: bool, legendary_only: bool) -> Vec<CardId> {
        let mut pool = vec![];
        for card in CardCatalog::embedded().playable_cards() {
            let legendary = card.rarity == Rarity::Legendary;
            if legendary_only && !legendary {
                continue;
            }
            if self.deck.iter().filter(|&&id| id == card.id).count()
                >= if legendary { 1 } else { 2 }
            {
                continue;
            }
            pool.push(card.id);
            if legendary && lucky {
                pool.push(card.id)
            }
        }
        rng.shuffle(&mut pool);
        let mut picks = vec![];
        for id in pool {
            if !picks.contains(&id) {
                picks.push(id);
                if picks.len() == 3 {
                    break;
                }
            }
        }
        picks
    }
    pub fn enter_node(&mut self, node_id: usize, catalog: &CardCatalog) -> Result<()> {
        let node = self
            .available_nodes()
            .into_iter()
            .find(|n| n.id == node_id)
            .ok_or(ExpeditionError::Unreachable)?
            .clone();
        let mut rng = self.rng(node_id);
        let mut logs = vec![];
        self.phase = match node.kind {
            Skirmish | Elite | Boss => {
                self.active_battle = Some(self.open_battle(&node, 0, catalog, &mut logs)?);
                ExpeditionPhase::InBattle
            }
            Camp => {
                let mut slots: Vec<_> = self
                    .deck
                    .iter()
                    .enumerate()
                    .filter(|(_, id)| catalog.get(**id).unwrap().rarity == Rarity::Standard)
                    .map(|(i, _)| i)
                    .collect();
                rng.shuffle(&mut slots);
                let slot = slots
                    .first()
                    .copied()
                    .unwrap_or_else(|| rng.next_u32() as usize % 15);
                self.pending_camp = Some(ExpeditionCamp {
                    suggested_slot: slot,
                    suggested_card: self.cards(&mut rng, false, true)[0],
                });
                ExpeditionPhase::Camp
            }
            Shop => {
                let mut shop = ExpeditionShop {
                    cards: self
                        .cards(&mut rng, false, false)
                        .into_iter()
                        .map(|id| {
                            Offer::new(
                                id,
                                if catalog.get(id).unwrap().rarity == Rarity::Legendary {
                                    80
                                } else {
                                    40
                                },
                            )
                        })
                        .collect(),
                    relics: self
                        .relic_choices(&mut rng)
                        .into_iter()
                        .map(|r| Offer::new(r, r.price_gil()))
                        .collect(),
                    heal_price: 40,
                };
                if self.has(LuckPlus) {
                    shop.discount();
                    logs.push(ExpeditionRelicTrigger::new(LuckPlus, 25))
                }
                self.pending_shop = Some(shop);
                ExpeditionPhase::Shop
            }
            Event => {
                self.pending_event = Some(ExpeditionEventId::ALL[rng.next_u32() as usize % 8]);
                ExpeditionPhase::Event
            }
        };
        self.current_node_id = Some(node_id);
        self.last_hook_logs = logs;
        Ok(())
    }
    fn open_battle(
        &self,
        node: &ExpeditionNode,
        attempt: u32,
        catalog: &CardCatalog,
        logs: &mut ExpeditionBattleHookLog,
    ) -> Result<ExpeditionBattleState> {
        let seed = self.rng(node.id).next_u32() ^ attempt.wrapping_mul(0x85ebca6b);
        let id = node.npc_id.as_deref().unwrap();
        let npcs = ChallengerCatalog::embedded();
        let mut game = if id == SHADOWBLOOD_QUEEN_ID {
            create_boss_game_with_catalog(
                npcs.shadowblood_queen().unwrap(),
                &self.deck,
                seed,
                P1,
                RulesVersion::TurnDrawV1,
                catalog,
            )?
        } else {
            create_game_with_catalog(
                [&self.deck, &npcs.challenger(id).unwrap().deck],
                seed,
                P1,
                RulesVersion::TurnDrawV1,
                catalog,
            )?
        };
        for (r, row, col, amount) in [
            (FirstStrike, 1, 0, 1),
            (VanguardPawn, 1, 1, 1),
            (Ice, 1, 2, 2),
            (Barrier, 0, 0, 1),
            (Barrier, 2, 0, 1),
        ] {
            if self.has(r) {
                let tile = &mut game.board[row][col];
                match r {
                    FirstStrike => tile.pawns = 2,
                    VanguardPawn => {
                        tile.owner = Some(P1);
                        tile.pawns = 1
                    }
                    _ => tile.tile_bonus += amount,
                }
                logs.push(ExpeditionRelicTrigger::new(r, amount.into()).at(row, col))
            }
        }
        Ok(ExpeditionBattleState {
            game,
            lightning_used: false,
            poison_used: false,
            revival_charge: 0,
        })
    }
    pub fn game(&self) -> Option<&Game> {
        self.active_battle.as_ref().map(|b| &b.game)
    }
    pub fn battle_bot_view(&self) -> Option<BotView> {
        self.game().map(|g| observe_game(g, P2))
    }
    pub fn complete_mulligan(&mut self, indices: &[usize], _catalog: &CardCatalog) -> Result<()> {
        let haste = self.has(Haste);
        let game = &mut self
            .active_battle
            .as_mut()
            .ok_or(ExpeditionError::WrongPhase)?
            .game;
        mulligan(game, P1, indices)?;
        mulligan(game, P2, &[])?;
        self.last_hook_logs.clear();
        if haste && !game.decks[0].is_empty() {
            game.hands[0].push(game.decks[0].remove(0));
            self.last_hook_logs
                .push(ExpeditionRelicTrigger::new(Haste, 1))
        }
        Ok(())
    }

    /// Pass None for PASS, or a Move for a placement.
    pub fn apply_player_move(
        &mut self,
        mv: impl Into<Option<Move>>,
        catalog: &CardCatalog,
    ) -> Result<ExpeditionMoveReport> {
        self.apply_move_with_catalog(P1, mv.into(), catalog)
    }
    pub fn apply_opponent_move(
        &mut self,
        mv: impl Into<Option<Move>>,
        catalog: &CardCatalog,
    ) -> Result<ExpeditionMoveReport> {
        self.apply_move_with_catalog(P2, mv.into(), catalog)
    }
    fn apply_move_with_catalog(
        &mut self,
        player: Player,
        mv: Option<Move>,
        catalog: &CardCatalog,
    ) -> Result<ExpeditionMoveReport> {
        let mut battle = self
            .active_battle
            .clone()
            .ok_or(ExpeditionError::WrongPhase)?;
        let g = &mut battle.game;
        let start = g.events.len();
        let passed = g.passes > 0;
        let mut logs = vec![];
        if let Some(m) = mv {
            play_with_catalog(g, player, m.hand_index, m.row, m.col, catalog)?;
            if player == P1 {
                let (r, c) = (m.row, m.col);
                let played = g.events[start..]
                    .iter()
                    .find(|e| e.kind == EventType::CardPlayed)
                    .unwrap();
                let def = catalog.get(played.card_id.unwrap()).unwrap();
                let old = &self.game().unwrap().board[r];
                let allies = old
                    .iter()
                    .filter(|t| t.card.as_ref().is_some_and(|x| x.owner == P1))
                    .count();
                let lightning =
                    self.has(Lightning) && !battle.lightning_used && g.events.len() - start >= 2;
                battle.lightning_used |= lightning;
                let charge = std::mem::take(&mut battle.revival_charge);
                if let Some(card) = g.board[r][c]
                    .card
                    .as_mut()
                    .filter(|x| Some(x.instance_id) == played.instance_id)
                {
                    for (relic, condition, amount) in [
                        (Lightning, lightning, 2),
                        (SummonMaster, def.rarity == Rarity::Legendary, 2),
                        (Darkside, def.placement == Placement::Replace, 2),
                        (
                            Chocobo,
                            def.cost == 1 && def.placement == Placement::Normal && allies >= 2,
                            1,
                        ),
                        (Revival, charge > 0, charge),
                    ] {
                        if condition && self.has(relic) {
                            card.permanent_delta += amount;
                            logs.push(ExpeditionRelicTrigger::new(relic, amount).at(r, c))
                        }
                    }
                }
                let turn = g.events[..start]
                    .iter()
                    .filter(|e| matches!(e.kind, EventType::CardPlayed | EventType::TurnPassed))
                    .count()
                    + 1;
                if self.has(Poison) && !battle.poison_used && (passed || turn >= 5) {
                    battle.poison_used = true;
                    if let Some((row, col, _)) = g
                        .cards_on_board()
                        .into_iter()
                        .filter(|(_, _, x)| x.owner == P2)
                        .max_by_key(|(_, _, x)| x.power)
                    {
                        g.board[row][col].card.as_mut().unwrap().permanent_delta -= 1;
                        logs.push(ExpeditionRelicTrigger::new(Poison, -1).at(row, col))
                    }
                }
                if !logs.is_empty() {
                    stabilize(g, catalog)?
                }
            }
        } else {
            pass_with_catalog(g, player, catalog)?
        }
        if player == P1
            && self.has(Fire)
            && g.events[start..]
                .iter()
                .any(|e| e.kind == EventType::CardDestroyed && e.player == Some(P2))
        {
            let mut allies: Vec<_> = g
                .cards_on_board()
                .into_iter()
                .filter(|(_, _, x)| x.owner == P1)
                .map(|(r, c, _)| (r, c))
                .collect();
            Mulberry32::new(g.seed ^ start as u32).shuffle(&mut allies);
            if let Some(&(r, c)) = allies.first() {
                g.board[r][c].card.as_mut().unwrap().permanent_delta += 1;
                stabilize(g, catalog)?;
                logs.push(ExpeditionRelicTrigger::new(Fire, 1).at(r, c))
            }
        }
        if self.has(Revival) {
            let count = g.events[start..]
                .iter()
                .filter(|e| e.kind == EventType::CardDestroyed && e.player == Some(P1))
                .count() as i64;
            if count > 0 {
                battle.revival_charge += count;
                logs.push(ExpeditionRelicTrigger::new(Revival, count))
            }
        }
        let events = g.events[start..].to_vec();
        self.active_battle = Some(battle);
        self.last_hook_logs = logs.clone();
        Ok(ExpeditionMoveReport {
            events,
            triggered_relics: logs,
        })
    }
    pub fn compute_expedition_scores(
        &self,
        catalog: &CardCatalog,
    ) -> Option<ExpeditionScoreBreakdown> {
        let g = self.game()?;
        let base = outcome_with_catalog(g, catalog);
        let mut scores = base.scores;
        let mut row_bonus = [0; 3];
        let mut contributions = vec![];
        let cards = g.cards_on_board();
        let allies: Vec<_> = cards.iter().filter(|(_, _, x)| x.owner == P1).collect();
        for (r, bonus) in row_bonus.iter_mut().enumerate() {
            let enhanced = allies
                .iter()
                .filter(|(row, _, x)| {
                    *row == r && card_status_with_catalog(x, catalog) == CardStatus::Enhanced
                })
                .count() as i64;
            for (relic, amount) in [
                (
                    Synergy,
                    if base.rows[r][0] - base.rows[r][1] >= 5 {
                        2
                    } else {
                        0
                    },
                ),
                (ShadowbloodSeal, enhanced),
            ] {
                if self.has(relic) && amount > 0 {
                    *bonus += amount;
                    let mut log = ExpeditionRelicTrigger::new(relic, amount);
                    log.row = Some(r);
                    contributions.push(log)
                }
            }
        }
        for (relic, amount) in [
            (ATBBoost, 1),
            (BahamutShard, if allies.len() >= 6 { 4 } else { 0 }),
        ] {
            if self.has(relic) && amount > 0 {
                contributions.push(ExpeditionRelicTrigger::new(relic, amount))
            }
        }
        scores[0] += contributions.iter().map(|x| x.amount).sum::<i64>();
        let winner = match scores[0].cmp(&scores[1]) {
            std::cmp::Ordering::Greater => Some(P1),
            std::cmp::Ordering::Less => Some(P2),
            std::cmp::Ordering::Equal => None,
        };
        Some(ExpeditionScoreBreakdown {
            base,
            row_bonus,
            scores,
            winner,
            contributions,
        })
    }
    /// Draws and nonfatal losses restart this encounter with a new deterministic deal.
    pub fn settle_battle(&mut self, catalog: &CardCatalog) -> Result<ExpeditionMatchRecord> {
        let g = self
            .game()
            .filter(|g| g.phase == Phase::Finished)
            .ok_or(ExpeditionError::WrongPhase)?;
        let seed = g.seed;
        let node = self.node().clone();
        let result = self.compute_expedition_scores(catalog).unwrap();
        let mut logs = result.contributions.clone();
        let mut gil_earned = 0;
        if result.winner == Some(P1) {
            let mut rng = self.rng(node.id);
            gil_earned = match node.kind {
                Boss => 120,
                Elite => 90,
                _ => 60,
            };
            if self.has(GilUp) {
                gil_earned += 35;
                logs.push(ExpeditionRelicTrigger::new(GilUp, 35))
            }
            let lucky = self.has(LuckPlus);
            if lucky {
                logs.push(ExpeditionRelicTrigger::new(LuckPlus, 2))
            }
            self.pending_reward = Some(BattleReward {
                cards: self.cards(&mut rng, lucky, false),
                relics: if node.kind == Skirmish {
                    vec![]
                } else {
                    self.relic_choices(&mut rng)
                },
            });
            self.gil += gil_earned;
            self.active_battle = None;
            self.phase = ExpeditionPhase::BattleReward;
        } else {
            let loss = result.winner == Some(P2);
            let phoenix = loss && self.has(Phoenix) && !self.phoenix_used;
            let hearts = self.hearts - u8::from(loss && !phoenix);
            if phoenix {
                logs.push(ExpeditionRelicTrigger::new(Phoenix, 1))
            }
            if hearts == 0 {
                self.phase = ExpeditionPhase::Defeated;
                self.active_battle = None
            } else {
                let attempt =
                    self.history.iter().filter(|m| m.node_id == node.id).count() as u32 + 1;
                self.active_battle = Some(self.open_battle(&node, attempt, catalog, &mut logs)?);
            }
            self.phoenix_used |= phoenix;
            self.hearts = hearts;
        }
        let record = ExpeditionMatchRecord {
            node_id: node.id,
            seed,
            result,
            gil_earned,
            triggered_relics: logs.clone(),
        };
        self.history.push(record.clone());
        self.last_hook_logs = logs;
        Ok(record)
    }
    fn acquire(&mut self, r: MateriaRelicId) {
        self.relics.push(r);
        self.last_hook_logs.clear();
        let amount = match r {
            HpUp => {
                self.max_hearts += 1;
                self.hearts += 1;
                1
            }
            ShadowbloodSeal if self.hearts > 1 => {
                self.hearts -= 1;
                -1
            }
            LuckPlus if self.pending_shop.is_some() => {
                self.pending_shop.as_mut().unwrap().discount();
                25
            }
            _ => return,
        };
        self.last_hook_logs
            .push(ExpeditionRelicTrigger::new(r, amount))
    }
    fn replace(&mut self, slot: usize, id: CardId) -> Result<()> {
        let mut deck = self.deck.clone();
        *deck.get_mut(slot).ok_or(ExpeditionError::InvalidChoice)? = id;
        validate_deck(&deck, CardCatalog::embedded())?;
        self.deck = deck;
        Ok(())
    }
    pub fn claim_reward_card(&mut self, idx: usize, slot: usize) -> Result<()> {
        let reward = self
            .pending_reward
            .as_ref()
            .ok_or(ExpeditionError::WrongPhase)?;
        let id = *choice(&reward.cards, idx)?;
        self.replace(slot, id)?;
        self.pending_reward.as_mut().unwrap().cards.clear();
        Ok(())
    }
    pub fn skip_reward_card(&mut self) -> Result<()> {
        let reward = self
            .pending_reward
            .as_mut()
            .ok_or(ExpeditionError::WrongPhase)?;
        if reward.cards.is_empty() {
            return Err(ExpeditionError::InvalidChoice);
        }
        reward.cards.clear();
        self.gil += 20;
        Ok(())
    }
    pub fn claim_reward_relic(&mut self, idx: usize) -> Result<()> {
        let reward = self
            .pending_reward
            .as_mut()
            .ok_or(ExpeditionError::WrongPhase)?;
        let r = *choice(&reward.relics, idx)?;
        reward.relics.clear();
        self.acquire(r);
        Ok(())
    }
    pub fn finish_reward(&mut self) -> Result<()> {
        let reward = self
            .pending_reward
            .as_ref()
            .ok_or(ExpeditionError::WrongPhase)?;
        if !reward.cards.is_empty() || !reward.relics.is_empty() {
            return Err(ExpeditionError::InvalidChoice);
        }
        self.pending_reward = None;
        self.advance();
        Ok(())
    }
    fn heal(&mut self, price: u32) -> Result<()> {
        if self.hearts == self.max_hearts {
            return Err(ExpeditionError::FullHealth);
        }
        pay(&mut self.gil, price)?;
        self.hearts += 1;
        Ok(())
    }
    fn upgrade(&mut self, slot: usize, price: u32) -> Result<()> {
        let id = *choice(&self.deck, slot)?;
        if CardCatalog::embedded().get(id).unwrap().rarity != Rarity::Standard {
            return Err(ExpeditionError::InvalidChoice);
        }
        let card = self.cards(&mut self.rng(self.node().id), false, true)[0];
        pay(&mut self.gil, price)?;
        self.deck[slot] = card;
        Ok(())
    }
    pub fn choose_camp_option(&mut self, action: ExpeditionCampAction) -> Result<()> {
        let camp = self
            .pending_camp
            .as_ref()
            .ok_or(ExpeditionError::WrongPhase)?;
        match action {
            ExpeditionCampAction::Heal => self.heal(0)?,
            ExpeditionCampAction::Upgrade(slot) => self.upgrade(slot, 0)?,
            ExpeditionCampAction::Scavenge => {
                self.last_suggestion = Some(camp.clone());
                self.gil += 45
            }
        }
        self.pending_camp = None;
        self.advance();
        Ok(())
    }
    pub fn shop_buy_card(&mut self, idx: usize, slot: usize) -> Result<()> {
        let shop = self
            .pending_shop
            .as_mut()
            .ok_or(ExpeditionError::WrongPhase)?;
        let offer = shop
            .cards
            .get_mut(idx)
            .ok_or(ExpeditionError::InvalidChoice)?;
        let mut purchase = offer.clone();
        let mut gil = self.gil;
        purchase.buy(&mut gil)?;
        let id = purchase.item;
        self.replace(slot, id)?;
        self.gil = gil;
        self.pending_shop.as_mut().unwrap().cards[idx] = purchase;
        Ok(())
    }
    pub fn shop_buy_relic(&mut self, idx: usize) -> Result<()> {
        let shop = self
            .pending_shop
            .as_mut()
            .ok_or(ExpeditionError::WrongPhase)?;
        let offer = shop
            .relics
            .get_mut(idx)
            .ok_or(ExpeditionError::InvalidChoice)?;
        offer.buy(&mut self.gil)?;
        let r = offer.item;
        self.acquire(r);
        Ok(())
    }
    pub fn shop_buy_heal(&mut self) -> Result<()> {
        let price = self
            .pending_shop
            .as_ref()
            .ok_or(ExpeditionError::WrongPhase)?
            .heal_price;
        self.heal(price)
    }
    pub fn leave_shop(&mut self) -> Result<()> {
        self.pending_shop
            .take()
            .ok_or(ExpeditionError::WrongPhase)?;
        self.advance();
        Ok(())
    }
    pub fn choose_event_option(&mut self, idx: usize, slot: Option<usize>) -> Result<()> {
        use ExpeditionEventAction::*;
        let event = self.pending_event.ok_or(ExpeditionError::WrongPhase)?;
        let action = *choice(&event.options(), idx)?;
        let mut rng = self.rng(self.node().id);
        rng.next_u32();
        match action {
            BuyRelic | Trade => {
                let r = *choice(&self.relic_choices(&mut rng), 0)?;
                if action == Trade {
                    if self.hearts == 1 {
                        return Err(ExpeditionError::InvalidChoice);
                    }
                    self.hearts -= 1
                } else {
                    pay(&mut self.gil, 70)?
                }
                self.acquire(r)
            }
            Heal => self.heal(0)?,
            Offer => self.heal(40)?,
            Raid => {
                if self.hearts == 1 {
                    return Err(ExpeditionError::InvalidChoice);
                }
                self.hearts -= 1;
                self.gil += 120
            }
            Upgrade | Salvage => self.upgrade(
                slot.ok_or(ExpeditionError::InvalidChoice)?,
                if action == Upgrade { 30 } else { 0 },
            )?,
            Spin => {
                pay(&mut self.gil, 20)?;
                if rng.next_u32() % 2 == 1 {
                    self.gil += 100
                }
            }
            TakeGil => self.gil += 25,
        }
        self.pending_event = None;
        self.advance();
        Ok(())
    }
}

// The position API runs the standard aura, threshold and destruction solver.
// Its temporary row-major instance IDs must never leak into the live game.
fn stabilize(game: &mut Game, catalog: &CardCatalog) -> Result<()> {
    let mut ids = vec![0];
    ids.extend(game.cards_on_board().iter().map(|(_, _, x)| x.instance_id));
    let mut resolved =
        create_position_with_catalog(&export_position(game), game.rules_version, catalog)?;
    while ids.len() < resolved.next_instance_id as usize {
        ids.push(game.next_instance_id);
        game.next_instance_id += 1;
    }
    for card in resolved
        .board
        .iter_mut()
        .flatten()
        .filter_map(|t| t.card.as_mut())
    {
        card.instance_id = ids[card.instance_id as usize];
    }
    for mut event in resolved.events.into_iter().skip(1) {
        event.instance_id = event.instance_id.map(|i| ids[i as usize]);
        event.seq = game.events.len() + 1;
        game.events.push(event);
    }
    game.board = resolved.board;
    game.hands = resolved.hands;
    game.decks = resolved.decks;
    game.discard = resolved.discard;
    game.history.extend(resolved.history);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ExpeditionStarterId::*;
    fn cat() -> &'static CardCatalog {
        CardCatalog::embedded()
    }
    fn run() -> ExpeditionSession {
        ExpeditionSession::start(17, BalancedVanguard).unwrap()
    }
    fn battle(relics: &[MateriaRelicId]) -> ExpeditionSession {
        let mut s = run();
        s.relics = relics.to_vec();
        s.enter_node(0, cat()).unwrap();
        s
    }
    fn position(
        relics: &[MateriaRelicId],
        turn: Player,
        board: Vec<PositionTile>,
        hands: [Vec<CardId>; 2],
    ) -> ExpeditionSession {
        let mut s = battle(relics);
        s.active_battle.as_mut().unwrap().game = create_position_with_catalog(
            &Position {
                turn: Some(turn),
                board: Some(board),
                hands,
                ..Position::default()
            },
            RulesVersion::TurnDrawV1,
            cat(),
        )
        .unwrap();
        s
    }
    fn mv(row: usize, col: usize) -> Move {
        Move {
            hand_index: 0,
            row,
            col,
        }
    }
    fn resume(s: &mut ExpeditionSession) {
        let json = serde_json::to_vec(s).unwrap();
        let restored: ExpeditionSession = serde_json::from_slice(&json).unwrap();
        assert_eq!(*s, restored);
        *s = restored
    }
    fn delta(s: &ExpeditionSession, r: usize, c: usize) -> i64 {
        s.game().unwrap().board[r][c]
            .card
            .as_ref()
            .unwrap()
            .permanent_delta
    }
    fn finish(s: &mut ExpeditionSession) -> ExpeditionMatchRecord {
        s.apply_player_move(None, cat()).unwrap();
        s.apply_opponent_move(None, cat()).unwrap();
        s.settle_battle(cat()).unwrap()
    }
    #[test]
    fn seeds_maps_and_decks() {
        for starter in ExpeditionStarterId::ALL {
            validate_deck(&starter.deck(), cat()).unwrap()
        }
        assert_eq!(parse_expedition_seed(" mako-ffFFffff ").unwrap(), u32::MAX);
        assert_eq!(parse_expedition_seed("00000000").unwrap(), 0);
        for bad in ["+1234567", "MAKO-12", "ffffffff0", "MAKO-Z0000000"] {
            assert!(parse_expedition_seed(bad).is_err())
        }
        let mut rng = Mulberry32::new(42);
        for _ in 0..20 {
            let seed = rng.next_u32();
            assert_eq!(
                parse_expedition_seed(&format_expedition_seed(seed)).unwrap(),
                seed
            );
            let map = ExpeditionMap::generate(seed);
            map.validate().unwrap();
            assert_eq!(
                serde_json::to_vec(&map).unwrap(),
                serde_json::to_vec(&ExpeditionMap::generate(seed)).unwrap()
            );
            for act in map.acts {
                let mut reachable = vec![];
                for n in act.nodes {
                    assert!(n.floor == 0 || reachable.contains(&n.id));
                    assert_eq!(n.next.is_empty(), n.kind == Boss);
                    if n.kind == Boss && act.act_index == 2 {
                        assert_eq!(n.npc_id.as_deref(), Some("shadowblood-queen"))
                    }
                    reachable.extend(n.next)
                }
            }
        }
    }
    #[test]
    fn opening_and_haste() {
        let mut s = battle(&[FirstStrike, VanguardPawn, Ice, Barrier, Haste]);
        let g = s.game().unwrap();
        assert_eq!(g.board[1][0].pawns, 2);
        assert_eq!((g.board[1][1].owner, g.board[1][1].pawns), (Some(P1), 1));
        assert_eq!(g.board[1][2].tile_bonus, 2);
        for r in [0, 2] {
            assert_eq!(g.board[r][0].tile_bonus, 1)
        }
        let mut standard = g.clone();
        mulligan(&mut standard, P1, &[2]).unwrap();
        mulligan(&mut standard, P2, &[]).unwrap();
        let extra = standard.decks[0][0];
        s.complete_mulligan(&[2], cat()).unwrap();
        assert_eq!(s.game().unwrap().hands[0][5], extra);
        assert_eq!(s.battle_bot_view().unwrap().enemy_hand_count, 6);
        assert!(s.complete_mulligan(&[], cat()).is_err());
    }
    #[test]
    fn lightning_summon_then_darkside_revival() {
        let mut s = position(
            &[Lightning, SummonMaster, Darkside, Revival],
            P1,
            vec![
                PositionTile::pawn(1, 0, P1, 2),
                PositionTile::pawn(2, 0, P1, 1),
            ],
            [vec![86, 59, 1], vec![]],
        );
        s.apply_player_move(mv(1, 0), cat()).unwrap();
        assert_eq!(delta(&s, 1, 0), 4);
        s.apply_opponent_move(None, cat()).unwrap();
        s.apply_player_move(mv(1, 0), cat()).unwrap();
        assert_eq!(delta(&s, 1, 0), 2);
        assert_eq!(s.active_battle.as_ref().unwrap().revival_charge, 1);
        resume(&mut s);
        s.apply_opponent_move(None, cat()).unwrap();
        s.apply_player_move(mv(2, 0), cat()).unwrap();
        assert_eq!(delta(&s, 2, 0), 1);
        assert_eq!(s.active_battle.unwrap().revival_charge, 0)
    }
    #[test]
    fn opponent_destruction_charges_revival() {
        let mut s = position(
            &[Revival],
            P2,
            vec![
                PositionTile::pawn(0, 4, P2, 3),
                PositionTile::card(1, 3, P1, 1),
                PositionTile::pawn(0, 0, P1, 1),
            ],
            [vec![1], vec![60]],
        );
        s.apply_opponent_move(mv(0, 4), cat()).unwrap();
        assert_eq!(s.active_battle.as_ref().unwrap().revival_charge, 1);
        s.apply_player_move(mv(0, 0), cat()).unwrap();
        assert_eq!(delta(&s, 0, 0), 1)
    }
    #[test]
    fn poison_after_pass_and_chocobo() {
        let mut s = position(
            &[Poison, Chocobo],
            P2,
            vec![
                PositionTile::card(1, 0, P1, 1),
                PositionTile::card(1, 1, P1, 1),
                PositionTile::pawn(1, 2, P1, 1),
                PositionTile::card(1, 4, P2, 1),
                PositionTile::card(0, 4, P2, 11),
            ],
            [vec![1], vec![]],
        );
        s.apply_opponent_move(None, cat()).unwrap();
        s.apply_player_move(mv(1, 2), cat()).unwrap();
        assert_eq!(delta(&s, 1, 2), 1);
        assert_eq!(delta(&s, 0, 4), -1);
        assert_eq!(delta(&s, 1, 4), 0)
    }
    #[test]
    fn poison_kill_fires_once() {
        let mut s = position(
            &[Fire, Poison],
            P2,
            vec![
                PositionTile::pawn(0, 0, P1, 1),
                PositionTile::card(2, 4, P2, 1),
            ],
            [vec![1], vec![]],
        );
        s.apply_opponent_move(None, cat()).unwrap();
        let report = s.apply_player_move(mv(0, 0), cat()).unwrap();
        assert!(s.game().unwrap().board[2][4].card.is_none());
        assert_eq!(delta(&s, 0, 0), 1);
        assert_eq!(
            report
                .events
                .iter()
                .filter(|e| e.kind == EventType::CardDestroyed)
                .count(),
            1
        )
    }
    #[test]
    fn seal_hp_and_score_contributions() {
        let mut board = vec![];
        for r in 0..3 {
            for c in 0..2 {
                board.push(PositionTile::card(r, c, P1, 1))
            }
        }
        board[0] = board[0].clone().with_permanent_delta(3);
        let mut s = position(
            &[Synergy, ATBBoost, BahamutShard],
            P1,
            board,
            [vec![], vec![]],
        );
        s.acquire(HpUp);
        assert_eq!((s.hearts, s.max_hearts), (4, 4));
        s.acquire(ShadowbloodSeal);
        assert_eq!(s.hearts, 3);
        let score = finish(&mut s).result;
        assert_eq!(score.row_bonus, [3, 0, 0]);
        assert_eq!(score.scores, [17, 0]);
        for (id, value) in [
            (Synergy, 2),
            (ATBBoost, 1),
            (BahamutShard, 4),
            (ShadowbloodSeal, 1),
        ] {
            assert!(
                score
                    .contributions
                    .iter()
                    .any(|x| x.relic == id && x.amount == value)
            )
        }
    }
    #[test]
    fn phoenix_draw_retry_and_defeat() {
        let mut s = battle(&[Phoenix]);
        s.complete_mulligan(&[], cat()).unwrap();
        assert_eq!(finish(&mut s).result.winner, None);
        assert!(!s.phoenix_used);
        for hearts in [3, 2, 1, 0] {
            s.complete_mulligan(&[], cat()).unwrap();
            s.apply_player_move(None, cat()).unwrap();
            let g = s.active_battle.as_mut().unwrap();
            g.game.hands[1][0] = 1;
            s.apply_opponent_move(mv(0, 4), cat()).unwrap();
            finish(&mut s);
            assert!(s.phoenix_used);
            assert_eq!(s.hearts, hearts);
            if hearts > 0 {
                assert_eq!(s.game().unwrap().phase, Phase::Mulligan);
                resume(&mut s)
            }
        }
        assert_eq!(s.phase, ExpeditionPhase::Defeated)
    }
    fn enter_kind(s: &mut ExpeditionSession, kind: ExpeditionNodeKind) {
        let id = s.acts[0].nodes.iter().find(|n| n.kind == kind).unwrap().id;
        s.acts[0].nodes[0].next = vec![id];
        s.current_node_id = Some(0);
        s.enter_node(id, cat()).unwrap()
    }
    #[test]
    fn gil_luck_and_shop_transactions() {
        let mut s = battle(&[GilUp, LuckPlus, ATBBoost]);
        s.complete_mulligan(&[], cat()).unwrap();
        assert_eq!(finish(&mut s).gil_earned, 95);
        s.skip_reward_card().unwrap();
        assert!(s.skip_reward_card().is_err());
        assert_eq!(s.gil, 115);
        s.finish_reward().unwrap();
        enter_kind(&mut s, Shop);
        let expected = s.pending_shop.as_ref().unwrap();
        for offer in &expected.relics {
            assert_eq!(offer.price_gil, offer.item.price_gil() * 3 / 4)
        }
        for offer in &expected.cards {
            assert_eq!(
                offer.price_gil,
                if cat().get(offer.item).unwrap().rarity == Rarity::Legendary {
                    60
                } else {
                    30
                }
            )
        }
        assert_eq!(expected.heal_price, 30);
        s.hearts = 2;
        s.shop_buy_heal().unwrap();
        assert_eq!(s.gil, 85);
        s.shop_buy_card(0, 0).unwrap();
        assert!(s.shop_buy_card(0, 1).is_err());
        s.gil = 200;
        s.shop_buy_relic(0).unwrap();
        assert!(s.shop_buy_relic(0).is_err());
        let count = |lucky| {
            (0..100)
                .flat_map(|seed| s.cards(&mut Mulberry32::new(seed), lucky, false))
                .filter(|&id| cat().get(id).unwrap().rarity == Rarity::Legendary)
                .count()
        };
        assert!(count(true) > count(false))
    }
    #[test]
    fn camp_events_and_translations() {
        for locale in [Locale::ZhCn, Locale::ZhTw, Locale::En, Locale::Ja] {
            for r in MateriaRelicId::ALL {
                assert!(!r.name(locale).is_empty() && !r.desc(locale).is_empty())
            }
            for event in ExpeditionEventId::ALL {
                assert!(!event.name(locale).is_empty());
                for a in event.options() {
                    assert!(!a.desc(locale).is_empty())
                }
            }
        }
        for event in ExpeditionEventId::ALL {
            let mut s = run();
            s.hearts = 2;
            s.gil = 100;
            enter_kind(&mut s, Event);
            s.pending_event = Some(event);
            s.choose_event_option(0, Some(0)).unwrap();
            assert_eq!(s.phase, ExpeditionPhase::ChooseNode);
            validate_deck(&s.deck, cat()).unwrap()
        }
        let mut s = run();
        enter_kind(&mut s, Camp);
        s.choose_camp_option(ExpeditionCampAction::Upgrade(0))
            .unwrap();
        assert_eq!(cat().get(s.deck[0]).unwrap().rarity, Rarity::Legendary);
    }

    #[test]
    fn three_acts_with_resume() {
        let mut s = run();
        assert!(s.enter_node(16, cat()).is_err());
        let mut seen = vec![];
        while s.phase != ExpeditionPhase::Victory {
            let node = s
                .available_nodes()
                .into_iter()
                .min_by_key(|n| {
                    (
                        seen.contains(&n.kind),
                        match n.kind {
                            Camp => 0,
                            Event => 1,
                            Shop => 2,
                            Elite => 3,
                            _ => 4,
                        },
                    )
                })
                .unwrap();
            let (id, kind) = (node.id, node.kind);
            seen.push(kind);
            s.enter_node(id, cat()).unwrap();
            resume(&mut s);
            match kind {
                Camp => s
                    .choose_camp_option(ExpeditionCampAction::Scavenge)
                    .unwrap(),
                Shop => {
                    s.shop_buy_card(0, 14).unwrap();
                    s.leave_shop().unwrap()
                }
                Event => s.choose_event_option(1, None).unwrap(),
                _ => {
                    s.complete_mulligan(&[], cat()).unwrap();
                    loop {
                        let g = s.game().unwrap();
                        if g.phase == Phase::Finished {
                            break;
                        }
                        if g.turn == P1 {
                            let next = legal_moves_with_catalog(g, P1, cat()).into_iter().next();
                            s.apply_player_move(next, cat()).unwrap();
                        } else {
                            resume(&mut s);
                            s.apply_opponent_move(None, cat()).unwrap();
                        }
                    }
                    assert_eq!(s.settle_battle(cat()).unwrap().result.winner, Some(P1));
                    resume(&mut s);
                    s.claim_reward_card(0, 14).unwrap();
                    if kind != Skirmish {
                        assert_eq!(s.pending_reward.as_ref().unwrap().relics.len(), 3);
                        s.claim_reward_relic(0).unwrap()
                    }
                    s.finish_reward().unwrap()
                }
            }
            validate_deck(&s.deck, cat()).unwrap();
        }
        assert_eq!(s.visited_nodes.len(), 15);
        assert_eq!(s.node().npc_id.as_deref(), Some(SHADOWBLOOD_QUEEN_ID));
        for kind in [Shop, Event, Camp] {
            assert!(seen.contains(&kind))
        }
    }
}
