// SPDX-License-Identifier: GPL-3.0-only
//! Fair own-deck tracker, AST-derived 5-archetype synergy lens & deck health diagnostics,
//! and 4-locale Unicode match summary share card formatter (Wave 22).

use crate::card::{Ability, Action, Amount, CardDef, CardId, CardStatus, Placement, Trigger};
use crate::catalog::CardCatalog;
use crate::engine::{COLS, DECK_SIZE, Game, Player, ROWS, ScoreBreakdown};
use crate::i18n::Locale;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Maximum display column width for every line of the formatted match share card
/// (inner width 48 + 2 border columns = 50 <= 52).
const SHARE_CARD_INNER_WIDTH: usize = 48;

/// Contract 4 forbidden symbols that must never appear in terminal/chat cards.
const FORBIDDEN_SYMBOLS: [char; 6] = ['♦', '♠', '♥', '♣', '❖', '✦'];

// ---------------------------------------------------------------------------
// 1. Fair Own Remaining Deck Tracker
// ---------------------------------------------------------------------------

/// Aggregated unordered multiset entry for a single card ID remaining in a player's own deck.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemainingDeckEntry {
    pub card_id: CardId,
    pub count: usize,
    /// Next-draw probability in percent (`count / remaining_total * 100.0`),
    /// or `0.0` when the deck is empty or `no_turn_draw` is active.
    pub draw_prob_pct: f64,
    pub cost: u8,
    pub is_replace: bool,
    pub base_power: i64,
}

/// Fair summary of a player's own remaining deck (unordered multiset + next-draw odds).
///
/// Never inspects deck ordering and never accesses the opponent's deck or hidden hand.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnDeckTrackerReport {
    pub player: Player,
    pub remaining_total: usize,
    pub no_turn_draw: bool,
    pub entries: Vec<RemainingDeckEntry>,
    pub rank1_prob_pct: f64,
    pub rank2_prob_pct: f64,
    pub rank3_prob_pct: f64,
    pub replace_prob_pct: f64,
}

/// Compute a strictly fair unordered remaining-deck report for `player`.
///
/// Only reads `game.decks[player.index()]` as a multiset (sorted by `(cost, card_id)`)
/// and `game.no_turn_draw`. Guarantees zero leakage of draw order or opponent hidden state.
pub fn track_own_remaining_deck(
    game: &Game,
    player: Player,
    catalog: &CardCatalog,
) -> OwnDeckTrackerReport {
    let own_deck = &game.decks[player.index()];
    let remaining_total = own_deck.len();
    let no_turn_draw = game.no_turn_draw;

    let mut counts: BTreeMap<CardId, usize> = BTreeMap::new();
    for &card_id in own_deck {
        *counts.entry(card_id).or_insert(0) += 1;
    }

    let can_draw = remaining_total > 0 && !no_turn_draw;
    let total_f = remaining_total as f64;

    let mut rank1_count = 0usize;
    let mut rank2_count = 0usize;
    let mut rank3_count = 0usize;
    let mut replace_count = 0usize;

    let mut entries = Vec::with_capacity(counts.len());
    for (card_id, count) in counts {
        let (cost, is_replace, base_power) = match catalog.get(card_id) {
            Some(def) => (def.cost, def.placement == Placement::Replace, def.power),
            None => (1, false, 0),
        };

        if is_replace {
            replace_count += count;
        } else if cost <= 1 {
            rank1_count += count;
        } else if cost == 2 {
            rank2_count += count;
        } else {
            rank3_count += count;
        }

        let draw_prob_pct = if can_draw {
            (count as f64 / total_f) * 100.0
        } else {
            0.0
        };

        entries.push(RemainingDeckEntry {
            card_id,
            count,
            draw_prob_pct,
            cost,
            is_replace,
            base_power,
        });
    }

    entries.sort_by_key(|e| (e.cost, e.card_id));

    let pct = |n: usize| -> f64 {
        if can_draw {
            (n as f64 / total_f) * 100.0
        } else {
            0.0
        }
    };

    OwnDeckTrackerReport {
        player,
        remaining_total,
        no_turn_draw,
        entries,
        rank1_prob_pct: pct(rank1_count),
        rank2_prob_pct: pct(rank2_count),
        rank3_prob_pct: pct(rank3_count),
        replace_prob_pct: pct(replace_count),
    }
}

// ---------------------------------------------------------------------------
// 2. AST-Derived 5-Archetype Synergy Tags & Deck Health Analysis
// ---------------------------------------------------------------------------

/// Five Queen's Blood tactical synergy archetypes automatically derived from card ASTs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SynergyArchetype {
    /// Destroy actions, `OnDestroy` deathrattles, or `OnCardDestroyed` payoffs.
    Destroy,
    /// Positive power auras/triggers or enhanced-ally scaling.
    Enhance,
    /// Negative power auras/triggers or enfeebled-enemy scaling.
    Enfeeble,
    /// `Placement::Replace` cards and replacement triggers/scaling.
    Replace,
    /// Token spawning/hand-generation, multi-pawn spread, or fast R1 board-flooding.
    Swarm,
}

impl SynergyArchetype {
    pub const ALL: [SynergyArchetype; 5] = [
        SynergyArchetype::Destroy,
        SynergyArchetype::Enhance,
        SynergyArchetype::Enfeeble,
        SynergyArchetype::Replace,
        SynergyArchetype::Swarm,
    ];

    pub const fn index(self) -> usize {
        match self {
            SynergyArchetype::Destroy => 0,
            SynergyArchetype::Enhance => 1,
            SynergyArchetype::Enfeeble => 2,
            SynergyArchetype::Replace => 3,
            SynergyArchetype::Swarm => 4,
        }
    }

    pub const fn label(self, locale: Locale) -> &'static str {
        match (self, locale) {
            (SynergyArchetype::Destroy, Locale::ZhCn) => "摧毁流",
            (SynergyArchetype::Destroy, Locale::ZhTw) => "摧毀流",
            (SynergyArchetype::Destroy, Locale::En) => "Destroy",
            (SynergyArchetype::Destroy, Locale::Ja) => "破壊軸",

            (SynergyArchetype::Enhance, Locale::ZhCn) => "强化流",
            (SynergyArchetype::Enhance, Locale::ZhTw) => "強化流",
            (SynergyArchetype::Enhance, Locale::En) => "Enhance",
            (SynergyArchetype::Enhance, Locale::Ja) => "強化軸",

            (SynergyArchetype::Enfeeble, Locale::ZhCn) => "弱化流",
            (SynergyArchetype::Enfeeble, Locale::ZhTw) => "弱化流",
            (SynergyArchetype::Enfeeble, Locale::En) => "Enfeeble",
            (SynergyArchetype::Enfeeble, Locale::Ja) => "弱体軸",

            (SynergyArchetype::Replace, Locale::ZhCn) => "替换流",
            (SynergyArchetype::Replace, Locale::ZhTw) => "替換流",
            (SynergyArchetype::Replace, Locale::En) => "Replace",
            (SynergyArchetype::Replace, Locale::Ja) => "入替軸",

            (SynergyArchetype::Swarm, Locale::ZhCn) => "铺场流",
            (SynergyArchetype::Swarm, Locale::ZhTw) => "鋪場流",
            (SynergyArchetype::Swarm, Locale::En) => "Swarm",
            (SynergyArchetype::Swarm, Locale::Ja) => "展開軸",
        }
    }
}

#[derive(Default)]
struct SynergyFlags {
    destroy: bool,
    enhance: bool,
    enfeeble: bool,
    replace: bool,
    swarm: bool,
}

fn classify_actions_synergy(actions: &[Action], flags: &mut SynergyFlags) {
    for action in actions {
        match action {
            Action::Destroy { .. } => flags.destroy = true,
            Action::Spawn { .. } | Action::AddToHand { .. } => flags.swarm = true,
            Action::Power { amount, .. } => match *amount {
                Amount::Fixed(n) if n > 0 => flags.enhance = true,
                Amount::Fixed(n) if n < 0 => flags.enfeeble = true,
                Amount::Fixed(_) => {}
                Amount::ReplacedPower { factor } => {
                    flags.replace = true;
                    if factor > 0 {
                        flags.enhance = true;
                    } else if factor < 0 {
                        flags.enfeeble = true;
                    }
                }
                Amount::SourcePower { factor } => {
                    if factor > 0 {
                        flags.enhance = true;
                    } else if factor < 0 {
                        flags.enfeeble = true;
                    }
                }
            },
        }
    }
}

fn compute_synergy_flags(card: &CardDef) -> SynergyFlags {
    let mut flags = SynergyFlags {
        replace: card.placement == Placement::Replace,
        ..SynergyFlags::default()
    };

    // High-spread Rank-1 openers (>= 3 influence cells) or multi-pawn boosters drive Swarm.
    if card.pawn_boost >= 2
        || (card.placement == Placement::Normal && card.cost == 1 && card.influence.len() >= 3)
    {
        flags.swarm = true;
    }

    for ability in &card.abilities {
        match ability {
            Ability::Aura { amount, .. } => {
                if *amount > 0 {
                    flags.enhance = true;
                } else if *amount < 0 {
                    flags.enfeeble = true;
                }
            }
            Ability::Dynamic { count, amount } => match count.status {
                Some(CardStatus::Enhanced) => flags.enhance = true,
                Some(CardStatus::Enfeebled) => flags.enfeeble = true,
                Some(CardStatus::Neutral) | None => {
                    if *amount > 0 {
                        flags.swarm = true;
                    } else if *amount < 0 {
                        flags.enfeeble = true;
                    }
                }
            },
            Ability::Threshold { actions, .. } => {
                classify_actions_synergy(actions, &mut flags);
            }
            Ability::Triggered {
                timing, actions, ..
            } => {
                match timing {
                    Trigger::OnDestroy | Trigger::OnCardDestroyed => flags.destroy = true,
                    Trigger::FirstEnhanced => flags.enhance = true,
                    Trigger::FirstEnfeebled => flags.enfeeble = true,
                    Trigger::OnReplace => flags.replace = true,
                    Trigger::OnCardPlayed | Trigger::OnCardAddedToHand => flags.swarm = true,
                    Trigger::OnPlay => {}
                }
                classify_actions_synergy(actions, &mut flags);
            }
        }
    }

    flags
}

/// Automatically derive all matching [`SynergyArchetype`] tags from a card's AST & spread.
pub fn card_synergy_tags(card: &CardDef) -> Vec<SynergyArchetype> {
    let f = compute_synergy_flags(card);
    let mut tags = Vec::with_capacity(5);
    if f.destroy {
        tags.push(SynergyArchetype::Destroy);
    }
    if f.enhance {
        tags.push(SynergyArchetype::Enhance);
    }
    if f.enfeeble {
        tags.push(SynergyArchetype::Enfeeble);
    }
    if f.replace {
        tags.push(SynergyArchetype::Replace);
    }
    if f.swarm {
        tags.push(SynergyArchetype::Swarm);
    }
    tags
}

/// Returns `true` if `card` participates in `arch` based on pure AST classification.
pub fn card_matches_synergy(card: &CardDef, arch: SynergyArchetype) -> bool {
    let f = compute_synergy_flags(card);
    match arch {
        SynergyArchetype::Destroy => f.destroy,
        SynergyArchetype::Enhance => f.enhance,
        SynergyArchetype::Enfeeble => f.enfeeble,
        SynergyArchetype::Replace => f.replace,
        SynergyArchetype::Swarm => f.swarm,
    }
}

fn card_is_destroy_payoff(card: &CardDef) -> bool {
    card.abilities.iter().any(|ab| {
        matches!(
            ab,
            Ability::Triggered {
                timing: Trigger::OnDestroy | Trigger::OnCardDestroyed,
                ..
            }
        )
    })
}

fn actions_have_destroy_or_enfeeble(actions: &[Action]) -> bool {
    actions.iter().any(|act| match act {
        Action::Destroy { .. } => true,
        Action::Power { amount, .. } => match *amount {
            Amount::Fixed(n) => n < 0,
            Amount::ReplacedPower { factor } | Amount::SourcePower { factor } => factor < 0,
        },
        Action::AddToHand { .. } | Action::Spawn { .. } => false,
    })
}

fn card_is_destroy_enabler(card: &CardDef) -> bool {
    // Replacing an allied unit destroys it and triggers both OnDestroy and OnCardDestroyed.
    if card.placement == Placement::Replace {
        return true;
    }
    card.abilities.iter().any(|ab| match ab {
        Ability::Aura { amount, .. } => *amount < 0,
        Ability::Threshold { actions, .. } => actions_have_destroy_or_enfeeble(actions),
        Ability::Triggered {
            timing, actions, ..
        } => *timing != Trigger::OnDestroy && actions_have_destroy_or_enfeeble(actions),
        Ability::Dynamic { .. } => false,
    })
}

/// Constructive deck-building health warning emitted by [`analyze_deck_synergy`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeckHealthWarning {
    /// Fewer than 5 non-Replace Rank-1 cards (opening hand prone to pawn stall).
    TooFewRank1 { count: usize },
    /// 5 or more non-Replace Rank-3 cards (top-heavy curve).
    TooManyHighCost { count: usize },
    /// 4 or more Replace cards with fewer than 4 Rank-1 sacrifice targets.
    ReplaceWithoutTargets { replace: usize, rank1: usize },
    /// Contains `OnDestroy` / `OnCardDestroyed` payoffs without any active destroy/replace/enfeeble enabler.
    DestroyPayoffWithoutEnablers,
    /// Fewer than 15 cards in the deck.
    IncompleteDeck { count: usize },
}

impl DeckHealthWarning {
    /// Concise 4-locale diagnostic hint for the Deck Builder / Codex UI.
    pub fn message(self, locale: Locale) -> String {
        match (self, locale) {
            (DeckHealthWarning::TooFewRank1 { count }, Locale::ZhCn) => {
                format!("R1 铺场卡偏少 ({count}/5+)，起手易卡格")
            }
            (DeckHealthWarning::TooFewRank1 { count }, Locale::ZhTw) => {
                format!("R1 鋪場卡偏少 ({count}/5+)，起手易卡格")
            }
            (DeckHealthWarning::TooFewRank1 { count }, Locale::En) => {
                format!("Low Rank-1 count ({count}, need 5+): opening hand may stall")
            }
            (DeckHealthWarning::TooFewRank1 { count }, Locale::Ja) => {
                format!("ランク1不足 ({count}/5+): 初動で展開しにくい")
            }

            (DeckHealthWarning::TooManyHighCost { count }, Locale::ZhCn) => {
                format!("R3 高费卡偏重 ({count} 张)，前期易卡手")
            }
            (DeckHealthWarning::TooManyHighCost { count }, Locale::ZhTw) => {
                format!("R3 高費卡偏重 ({count} 張)，前期易卡手")
            }
            (DeckHealthWarning::TooManyHighCost { count }, Locale::En) => {
                format!("Heavy Rank-3 curve ({count} cards): risk of early brick")
            }
            (DeckHealthWarning::TooManyHighCost { count }, Locale::Ja) => {
                format!("ランク3過多 ({count}枚): 序盤に手札事故の恐れ")
            }

            (DeckHealthWarning::ReplaceWithoutTargets { replace, rank1 }, Locale::ZhCn) => {
                format!("替换卡较多 ({replace}) 但 R1 跳板不足 ({rank1})")
            }
            (DeckHealthWarning::ReplaceWithoutTargets { replace, rank1 }, Locale::ZhTw) => {
                format!("替換卡較多 ({replace}) 但 R1 跳板不足 ({rank1})")
            }
            (DeckHealthWarning::ReplaceWithoutTargets { replace, rank1 }, Locale::En) => {
                format!("Many Replace cards ({replace}) with few Rank-1 targets ({rank1})")
            }
            (DeckHealthWarning::ReplaceWithoutTargets { replace, rank1 }, Locale::Ja) => {
                format!("入替カード過多 ({replace})・ランク1土台不足 ({rank1})")
            }

            (DeckHealthWarning::DestroyPayoffWithoutEnablers, Locale::ZhCn) => {
                "含亡语/摧毁收益卡，但缺少主动摧毁/替换/弱化源".to_string()
            }
            (DeckHealthWarning::DestroyPayoffWithoutEnablers, Locale::ZhTw) => {
                "含亡語/摧毀收益卡，但缺少主動摧毀/替換/弱化源".to_string()
            }
            (DeckHealthWarning::DestroyPayoffWithoutEnablers, Locale::En) => {
                "Destroy payoffs present, but no active destroy/replace/enfeeble enablers"
                    .to_string()
            }
            (DeckHealthWarning::DestroyPayoffWithoutEnablers, Locale::Ja) => {
                "破壊時効果あり、能動的な破壊・入替・弱体手段が不足".to_string()
            }

            (DeckHealthWarning::IncompleteDeck { count }, Locale::ZhCn) => {
                format!("牌组未满 {DECK_SIZE} 张（当前 {count}/{DECK_SIZE}）")
            }
            (DeckHealthWarning::IncompleteDeck { count }, Locale::ZhTw) => {
                format!("牌組未滿 {DECK_SIZE} 張（目前 {count}/{DECK_SIZE}）")
            }
            (DeckHealthWarning::IncompleteDeck { count }, Locale::En) => {
                format!("Deck incomplete ({count}/{DECK_SIZE} cards)")
            }
            (DeckHealthWarning::IncompleteDeck { count }, Locale::Ja) => {
                format!("デッキ未完成（現在 {count}/{DECK_SIZE} 枚）")
            }
        }
    }
}

/// Synergy breakdown and deck-building health report for a card list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckHealthReport {
    /// Card counts per archetype aligned with [`SynergyArchetype::ALL`].
    pub archetype_counts: [usize; 5],
    pub primary_archetype: Option<SynergyArchetype>,
    pub warnings: Vec<DeckHealthWarning>,
}

/// Analyze a deck's 5-archetype synergy distribution and detect curve/combo health warnings.
pub fn analyze_deck_synergy(cards: &[CardId], catalog: &CardCatalog) -> DeckHealthReport {
    let mut archetype_counts = [0usize; 5];
    let mut rank1 = 0usize;
    let mut rank3 = 0usize;
    let mut replace = 0usize;
    let mut destroy_payoffs = 0usize;
    let mut destroy_enablers = 0usize;

    for &id in cards {
        let Some(card) = catalog.get(id) else {
            continue;
        };

        if card.placement == Placement::Replace {
            replace += 1;
        } else if card.cost == 1 {
            rank1 += 1;
        } else if card.cost >= 3 {
            rank3 += 1;
        }

        let flags = compute_synergy_flags(card);
        if flags.destroy {
            archetype_counts[SynergyArchetype::Destroy.index()] += 1;
        }
        if flags.enhance {
            archetype_counts[SynergyArchetype::Enhance.index()] += 1;
        }
        if flags.enfeeble {
            archetype_counts[SynergyArchetype::Enfeeble.index()] += 1;
        }
        if flags.replace {
            archetype_counts[SynergyArchetype::Replace.index()] += 1;
        }
        if flags.swarm {
            archetype_counts[SynergyArchetype::Swarm.index()] += 1;
        }

        if card_is_destroy_payoff(card) {
            destroy_payoffs += 1;
        }
        if card_is_destroy_enabler(card) {
            destroy_enablers += 1;
        }
    }

    let primary_archetype = SynergyArchetype::ALL
        .into_iter()
        .filter(|arch| archetype_counts[arch.index()] > 0)
        .max_by(|a, b| {
            archetype_counts[a.index()]
                .cmp(&archetype_counts[b.index()])
                // Tie-break deterministically in `ALL` order (prefer specialized archetypes over Swarm).
                .then_with(|| b.index().cmp(&a.index()))
        });

    let mut warnings = Vec::new();
    if cards.len() < DECK_SIZE {
        warnings.push(DeckHealthWarning::IncompleteDeck { count: cards.len() });
    }
    if !cards.is_empty() && rank1 < 5 {
        warnings.push(DeckHealthWarning::TooFewRank1 { count: rank1 });
    }
    if rank3 >= 5 {
        warnings.push(DeckHealthWarning::TooManyHighCost { count: rank3 });
    }
    if replace >= 4 && rank1 < 4 {
        warnings.push(DeckHealthWarning::ReplaceWithoutTargets { replace, rank1 });
    }
    if destroy_payoffs > 0 && destroy_enablers == 0 {
        warnings.push(DeckHealthWarning::DestroyPayoffWithoutEnablers);
    }

    DeckHealthReport {
        archetype_counts,
        primary_archetype,
        warnings,
    }
}

// ---------------------------------------------------------------------------
// 3. 4-Locale Unicode Match Summary Share Card
// ---------------------------------------------------------------------------

/// Input bundle for formatting a copy-ready Unicode match summary share card.
#[derive(Debug, Clone, Copy)]
pub struct MatchShareCardInput<'a> {
    pub game: &'a Game,
    pub breakdown: &'a ScoreBreakdown,
    pub mode_title: &'a str,
    pub p1_name: &'a str,
    pub p2_name: &'a str,
    pub max_chain: usize,
    pub locale: Locale,
}

fn char_display_width(ch: char) -> usize {
    let cp = ch as u32;
    let is_wide = matches!(
        cp,
        0x1100..=0x115F
            | 0x2329..=0x232A
            | 0x2E80..=0x303E
            | 0x3040..=0x33FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xA000..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE19
            | 0xFE30..=0xFE6F
            | 0xFF01..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x20000..=0x2FFFD
            | 0x30000..=0x3FFFD
    );
    if is_wide { 2 } else { 1 }
}

fn str_display_width(s: &str) -> usize {
    s.chars().map(char_display_width).sum()
}

fn sanitize_safe_text(s: &str) -> String {
    s.chars()
        .map(|ch| {
            if FORBIDDEN_SYMBOLS.contains(&ch) {
                '◆'
            } else if ch == '\n' || ch == '\r' || ch == '\t' {
                ' '
            } else {
                ch
            }
        })
        .collect()
}

fn truncate_display_width(s: &str, max_width: usize) -> String {
    if str_display_width(s) <= max_width {
        return s.to_string();
    }
    if max_width == 0 {
        return String::new();
    }
    if max_width <= 2 {
        let mut out = String::new();
        let mut used = 0;
        for ch in s.chars() {
            let w = char_display_width(ch);
            if used + w > max_width {
                break;
            }
            out.push(ch);
            used += w;
        }
        return out;
    }

    let limit = max_width - 1;
    let mut out = String::new();
    let mut used = 0;
    for ch in s.chars() {
        let w = char_display_width(ch);
        if used + w > limit {
            break;
        }
        out.push(ch);
        used += w;
    }
    out.push('…');
    out
}

fn frame_line(content: &str) -> String {
    let max_content = SHARE_CARD_INNER_WIDTH - 2;
    let fitted = truncate_display_width(content, max_content);
    let pad = max_content.saturating_sub(str_display_width(&fitted));
    format!("║ {fitted}{} ║", " ".repeat(pad))
}

fn frame_split_line(left: &str, right: &str) -> String {
    let max_content = SHARE_CARD_INNER_WIDTH - 2;
    let right_w = str_display_width(right);
    if right_w >= max_content {
        return frame_line(right);
    }
    let left_budget = max_content.saturating_sub(right_w + 1);
    let fitted_left = truncate_display_width(left, left_budget);
    let gap = max_content.saturating_sub(str_display_width(&fitted_left) + right_w);
    format!("║ {fitted_left}{}{right} ║", " ".repeat(gap))
}

fn format_board_cell(game: &Game, row: usize, col: usize) -> String {
    match &game.board[row][col].card {
        None => "[ · ]".to_string(),
        Some(card) => {
            let sym = match card.owner {
                Player::P1 => '●',
                Player::P2 => '◆',
            };
            format!("[{sym}{:>2}]", card.power)
        }
    }
}

fn find_p1_mvp(game: &Game) -> Option<(CardId, i64)> {
    let mut best: Option<(i64, usize, usize, CardId)> = None;
    for (r, row_tiles) in game.board.iter().enumerate() {
        for (c, tile) in row_tiles.iter().enumerate() {
            if let Some(card) = &tile.card
                && card.owner == Player::P1
            {
                let replace = match best {
                    None => true,
                    Some((best_pow, _, _, _)) => card.power > best_pow,
                };
                if replace {
                    best = Some((card.power, r, c, card.id));
                }
            }
        }
    }
    best.map(|(pow, _, _, id)| (id, pow))
}

/// Format a copy-ready 4-locale Unicode match summary share card (box width `<= 52`, zero
/// Contract 4 forbidden symbols) suitable for pasting into chat apps, Discord, or GitHub.
pub fn format_match_share_card(input: &MatchShareCardInput<'_>, catalog: &CardCatalog) -> String {
    let border_bar = "═".repeat(SHARE_CARD_INNER_WIDTH);
    let top = format!("╔{border_bar}╗");
    let mid = format!("╠{border_bar}╣");
    let bot = format!("╚{border_bar}╝");

    let header_title = match (input.breakdown.winner, input.locale) {
        (Some(Player::P1), Locale::ZhCn) => "女王之血 · 胜利",
        (Some(Player::P2), Locale::ZhCn) => "女王之血 · 惜败",
        (None, Locale::ZhCn) => "女王之血 · 平局",

        (Some(Player::P1), Locale::ZhTw) => "女王之血 · 勝利",
        (Some(Player::P2), Locale::ZhTw) => "女王之血 · 落敗",
        (None, Locale::ZhTw) => "女王之血 · 平手",

        (Some(Player::P1), Locale::En) => "QUEEN'S BLOOD · VICTORY",
        (Some(Player::P2), Locale::En) => "QUEEN'S BLOOD · DEFEAT",
        (None, Locale::En) => "QUEEN'S BLOOD · DRAW",

        (Some(Player::P1), Locale::Ja) => "クイーンズ・ブラッド · 勝利",
        (Some(Player::P2), Locale::Ja) => "クイーンズ・ブラッド · 敗北",
        (None, Locale::Ja) => "クイーンズ・ブラッド · 引分",
    };

    let total_score = format!(
        "{} : {}",
        input.breakdown.scores[0], input.breakdown.scores[1]
    );
    let line_header = frame_split_line(header_title, &total_score);

    let mode_label = match input.locale {
        Locale::ZhCn | Locale::ZhTw => "模式",
        Locale::En => "Mode",
        Locale::Ja => "モード",
    };
    let mode_clean = sanitize_safe_text(input.mode_title);
    let p1_clean = sanitize_safe_text(input.p1_name);
    let p2_clean = sanitize_safe_text(input.p2_name);
    let line_meta = frame_line(&format!(
        "{mode_label}: {mode_clean} | {p1_clean} vs {p2_clean}"
    ));

    let mut lane_lines = Vec::with_capacity(ROWS);
    for r in 0..ROWS {
        let p1_row = input.breakdown.rows[r][0];
        let p2_row = input.breakdown.rows[r][1];
        let (p1_star, p2_star) = if p1_row > p2_row {
            ('★', ' ')
        } else if p2_row > p1_row {
            (' ', '★')
        } else {
            (' ', ' ')
        };
        let mut cells = String::with_capacity(COLS * 6);
        for c in 0..COLS {
            cells.push_str(&format_board_cell(input.game, r, c));
        }
        let lane_text = format!(
            "L{} {}{:>2}:{:>2}{} {cells}",
            r + 1,
            p1_star,
            p1_row,
            p2_row,
            p2_star
        );
        lane_lines.push(frame_line(&lane_text));
    }

    let chain_badge = format!("CHAIN ×{}", input.max_chain);
    let max_content = SHARE_CARD_INNER_WIDTH - 2;
    let footer_left = match find_p1_mvp(input.game) {
        Some((card_id, power)) => {
            let raw_name = catalog
                .get(card_id)
                .map(|c| c.localized_name(input.locale))
                .unwrap_or("Card");
            let name_clean = sanitize_safe_text(raw_name);
            let prefix = format!("MVP: #{card_id} ");
            let suffix = format!(" ({power})");
            let fixed_w = str_display_width(&prefix)
                + str_display_width(&suffix)
                + 1
                + str_display_width(&chain_badge);
            let name_budget = max_content.saturating_sub(fixed_w);
            let fitted_name = truncate_display_width(&name_clean, name_budget);
            format!("{prefix}{fitted_name}{suffix}")
        }
        None => {
            let none_word = match input.locale {
                Locale::ZhCn => "无",
                Locale::ZhTw => "無",
                Locale::En => "None",
                Locale::Ja => "なし",
            };
            format!("MVP: {none_word}")
        }
    };
    let line_footer = frame_split_line(&footer_left, &chain_badge);

    let mut out = Vec::with_capacity(10);
    out.push(top);
    out.push(line_header);
    out.push(line_meta);
    out.push(mid.clone());
    out.extend(lane_lines);
    out.push(mid);
    out.push(line_footer);
    out.push(bot);
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{
        Position, PositionTile, RulesVersion, create_position_with_catalog,
        score_breakdown_with_catalog,
    };

    #[test]
    fn own_deck_tracker_is_order_independent_opponent_blind_and_accurate() {
        let catalog = CardCatalog::embedded();
        let p1_order_a = vec![86, 1, 12, 1, 4, 51, 35, 10, 10, 40];
        let p1_order_b = vec![40, 10, 51, 1, 35, 86, 10, 4, 1, 12];

        let mut pos_a = Position {
            hands: [vec![1, 4, 7, 8, 9], vec![1, 4, 7, 8, 9]],
            decks: Some([p1_order_a, vec![143, 145, 86, 96, 98]]),
            no_turn_draw: Some(false),
            ..Position::default()
        };
        let game_a =
            create_position_with_catalog(&pos_a, RulesVersion::TurnDrawV1, catalog).expect("pos_a");

        pos_a.decks = Some([p1_order_b, vec![1, 1, 1, 1, 1, 1, 1, 1, 1, 1]]);
        pos_a.hands[1] = vec![143, 145];
        let game_b =
            create_position_with_catalog(&pos_a, RulesVersion::TurnDrawV1, catalog).expect("pos_b");

        let report_a = track_own_remaining_deck(&game_a, Player::P1, catalog);
        let report_b = track_own_remaining_deck(&game_b, Player::P1, catalog);

        // Strict byte-identical JSON serialization regardless of deck shuffle or opponent state!
        let json_a = serde_json::to_string(&report_a).expect("serialize a");
        let json_b = serde_json::to_string(&report_b).expect("serialize b");
        assert_eq!(json_a, json_b);
        assert_eq!(report_a, report_b);

        assert_eq!(report_a.player, Player::P1);
        assert_eq!(report_a.remaining_total, 10);
        assert!(!report_a.no_turn_draw);

        // Sorted ascending by (cost, card_id).
        assert!(
            report_a
                .entries
                .windows(2)
                .all(|w| (w[0].cost, w[0].card_id) <= (w[1].cost, w[1].card_id))
        );

        // Sum of entry probabilities strictly equals 100.0%, as does sum of rank bucket probabilities.
        let sum_entries: f64 = report_a.entries.iter().map(|e| e.draw_prob_pct).sum();
        assert!((sum_entries - 100.0).abs() < 1e-9, "sum={sum_entries}");
        let sum_ranks = report_a.rank1_prob_pct
            + report_a.rank2_prob_pct
            + report_a.rank3_prob_pct
            + report_a.replace_prob_pct;
        assert!((sum_ranks - 100.0).abs() < 1e-9, "rank_sum={sum_ranks}");
        assert!((report_a.replace_prob_pct - 10.0).abs() < 1e-9); // 1/10 (#51 Insectoid Chimera)

        // When no_turn_draw is active, entries are still listed but all probabilities are 0.0.
        let mut no_draw_game = game_a.clone();
        no_draw_game.no_turn_draw = true;
        let report_no_draw = track_own_remaining_deck(&no_draw_game, Player::P1, catalog);
        assert!(report_no_draw.no_turn_draw);
        assert_eq!(report_no_draw.remaining_total, 10);
        assert_eq!(report_no_draw.entries.len(), report_a.entries.len());
        assert!(
            report_no_draw
                .entries
                .iter()
                .all(|e| e.draw_prob_pct == 0.0)
        );
        assert_eq!(report_no_draw.rank1_prob_pct, 0.0);
        assert_eq!(report_no_draw.rank2_prob_pct, 0.0);
        assert_eq!(report_no_draw.rank3_prob_pct, 0.0);
        assert_eq!(report_no_draw.replace_prob_pct, 0.0);

        // Empty deck produces empty entries and 0.0 probabilities.
        let mut empty_game = game_a;
        empty_game.decks[Player::P1.index()].clear();
        let report_empty = track_own_remaining_deck(&empty_game, Player::P1, catalog);
        assert_eq!(report_empty.remaining_total, 0);
        assert!(report_empty.entries.is_empty());
        assert_eq!(report_empty.rank1_prob_pct, 0.0);
    }

    #[test]
    fn synergy_archetypes_cover_166_cards_all_8_presets_and_health_warnings() {
        let catalog = CardCatalog::embedded();

        // All 5 archetypes have substantial hits across the full 166-card catalog.
        let mut catalog_counts = [0usize; 5];
        for card in catalog.playable_cards().chain(catalog.token_cards()) {
            let tags = card_synergy_tags(card);
            for arch in SynergyArchetype::ALL {
                assert_eq!(tags.contains(&arch), card_matches_synergy(card, arch));
                if tags.contains(&arch) {
                    catalog_counts[arch.index()] += 1;
                }
            }
        }
        assert!(catalog_counts[SynergyArchetype::Destroy.index()] >= 20);
        assert!(catalog_counts[SynergyArchetype::Enhance.index()] >= 40);
        assert!(catalog_counts[SynergyArchetype::Enfeeble.index()] >= 35);
        assert!(catalog_counts[SynergyArchetype::Replace.index()] >= 8);
        assert!(catalog_counts[SynergyArchetype::Swarm.index()] >= 30);

        // All 8 official presets resolve a valid primary archetype with zero health warnings.
        assert_eq!(catalog.presets().len(), 8);
        for preset in catalog.presets() {
            let report = analyze_deck_synergy(&preset.cards, catalog);
            assert!(
                report.primary_archetype.is_some(),
                "preset '{}' should have a primary archetype",
                preset.id
            );
            assert!(
                report.warnings.is_empty(),
                "official preset '{}' triggered unexpected warnings: {:?}",
                preset.id,
                report.warnings
            );
            match preset.id.as_str() {
                "deathrattle" => {
                    assert_eq!(report.primary_archetype, Some(SynergyArchetype::Destroy))
                }
                "enfeeble" => {
                    assert_eq!(report.primary_archetype, Some(SynergyArchetype::Enfeeble))
                }
                "swarm" => assert_eq!(report.primary_archetype, Some(SynergyArchetype::Swarm)),
                "dynamic" => assert_eq!(report.primary_archetype, Some(SynergyArchetype::Enhance)),
                _ => {}
            }
        }

        // Health warning: incomplete deck.
        let short = analyze_deck_synergy(&[1, 1, 4], catalog);
        assert!(
            short
                .warnings
                .contains(&DeckHealthWarning::IncompleteDeck { count: 3 })
        );
        assert!(
            short
                .warnings
                .contains(&DeckHealthWarning::TooFewRank1 { count: 2 })
        );

        // Health warning: all Rank-3 cards -> TooFewRank1 + TooManyHighCost.
        let r3_ids: Vec<CardId> = catalog
            .playable_cards()
            .filter(|c| c.placement == Placement::Normal && c.cost >= 3)
            .take(15)
            .map(|c| c.id)
            .collect();
        assert_eq!(r3_ids.len(), 15);
        let heavy = analyze_deck_synergy(&r3_ids, catalog);
        assert!(
            heavy
                .warnings
                .contains(&DeckHealthWarning::TooFewRank1 { count: 0 })
        );
        assert!(
            heavy
                .warnings
                .contains(&DeckHealthWarning::TooManyHighCost { count: 15 })
        );

        // Health warning: many Replace cards without enough Rank-1 targets.
        let replace_ids: Vec<CardId> = catalog
            .playable_cards()
            .filter(|c| c.placement == Placement::Replace)
            .take(5)
            .map(|c| c.id)
            .collect();
        let r2_ids: Vec<CardId> = catalog
            .playable_cards()
            .filter(|c| c.placement == Placement::Normal && c.cost == 2)
            .take(10)
            .map(|c| c.id)
            .collect();
        let mut bad_replace = replace_ids;
        bad_replace.extend(r2_ids);
        let rep_report = analyze_deck_synergy(&bad_replace, catalog);
        assert!(
            rep_report
                .warnings
                .contains(&DeckHealthWarning::ReplaceWithoutTargets {
                    replace: 5,
                    rank1: 0,
                })
        );

        // Health warning: destroy payoffs without any destroy/replace/enfeeble enabler.
        // #35 Tonberry King + #40 Heatseeker + #47 Joker + vanilla R1 cards (#1, #7, #8).
        let no_enabler_deck = vec![35, 35, 40, 40, 47, 47, 1, 1, 7, 7, 8, 8, 5, 5, 9];
        let payoff_report = analyze_deck_synergy(&no_enabler_deck, catalog);
        assert!(
            payoff_report
                .warnings
                .contains(&DeckHealthWarning::DestroyPayoffWithoutEnablers)
        );

        // Verify 4-locale labels and warning messages are non-empty and free of forbidden chars.
        for locale in [Locale::ZhCn, Locale::ZhTw, Locale::En, Locale::Ja] {
            for arch in SynergyArchetype::ALL {
                let lbl = arch.label(locale);
                assert!(!lbl.is_empty());
                assert!(!lbl.chars().any(|c| FORBIDDEN_SYMBOLS.contains(&c)));
            }
            for warn in [
                DeckHealthWarning::TooFewRank1 { count: 2 },
                DeckHealthWarning::TooManyHighCost { count: 6 },
                DeckHealthWarning::ReplaceWithoutTargets {
                    replace: 4,
                    rank1: 2,
                },
                DeckHealthWarning::DestroyPayoffWithoutEnablers,
                DeckHealthWarning::IncompleteDeck { count: 10 },
            ] {
                let msg = warn.message(locale);
                assert!(!msg.is_empty());
                assert!(!msg.chars().any(|c| FORBIDDEN_SYMBOLS.contains(&c)));
            }
        }
    }

    #[test]
    fn format_match_share_card_covers_win_loss_draw_4_locales_and_zero_forbidden_chars() {
        let catalog = CardCatalog::embedded();

        // Build three positions: P1 victory, P1 defeat, and Draw.
        let pos_win = Position {
            board: Some(vec![
                PositionTile::card(0, 0, Player::P1, 86).with_permanent_delta(5), // Cloud -> 8
                PositionTile::card(0, 1, Player::P1, 1).with_permanent_delta(3), // Sec Officer -> 4
                PositionTile::card(0, 4, Player::P2, 4),                         // J-Unit -> 3
                PositionTile::card(1, 0, Player::P1, 1),                         // 1
                PositionTile::card(1, 4, Player::P2, 86),                        // 3
                PositionTile::card(2, 0, Player::P1, 143).with_permanent_delta(2), // Sephiroth -> 6
            ]),
            hands: [vec![], vec![]],
            ..Position::default()
        };
        let game_win = create_position_with_catalog(&pos_win, RulesVersion::TurnDrawV1, catalog)
            .expect("pos_win");
        let bd_win = score_breakdown_with_catalog(&game_win, catalog);
        assert_eq!(bd_win.winner, Some(Player::P1));

        let pos_loss = Position {
            board: Some(vec![
                PositionTile::card(0, 0, Player::P1, 1),
                PositionTile::card(0, 4, Player::P2, 86).with_permanent_delta(6),
                PositionTile::card(2, 4, Player::P2, 4),
            ]),
            hands: [vec![], vec![]],
            ..Position::default()
        };
        let game_loss = create_position_with_catalog(&pos_loss, RulesVersion::TurnDrawV1, catalog)
            .expect("pos_loss");
        let bd_loss = score_breakdown_with_catalog(&game_loss, catalog);
        assert_eq!(bd_loss.winner, Some(Player::P2));

        let pos_draw = Position {
            board: Some(vec![
                PositionTile::card(0, 0, Player::P1, 1),
                PositionTile::card(0, 4, Player::P2, 1),
            ]),
            hands: [vec![], vec![]],
            ..Position::default()
        };
        let game_draw = create_position_with_catalog(&pos_draw, RulesVersion::TurnDrawV1, catalog)
            .expect("pos_draw");
        let bd_draw = score_breakdown_with_catalog(&game_draw, catalog);
        assert_eq!(bd_draw.winner, None);

        let scenarios = [
            (&game_win, &bd_win, 4usize, Some(86u16)),
            (&game_loss, &bd_loss, 1usize, Some(1u16)),
            (&game_draw, &bd_draw, 0usize, Some(1u16)),
        ];

        for locale in [Locale::ZhCn, Locale::ZhTw, Locale::En, Locale::Ja] {
            for &(game, bd, chain, expected_mvp) in &scenarios {
                let card = format_match_share_card(
                    &MatchShareCardInput {
                        game,
                        breakdown: bd,
                        mode_title: "World Tour",
                        p1_name: "Cloud",
                        p2_name: "Regina",
                        max_chain: chain,
                        locale,
                    },
                    catalog,
                );

                // Zero Contract 4 forbidden symbols anywhere in the card!
                for forbidden in FORBIDDEN_SYMBOLS {
                    assert!(
                        !card.contains(forbidden),
                        "share card contained forbidden char '{forbidden}':\n{card}"
                    );
                }

                // Every line stays within <= 52 display columns and uses safe box borders.
                let lines: Vec<&str> = card.lines().collect();
                assert_eq!(lines.len(), 10, "expected 10 lines:\n{card}");
                for line in &lines {
                    assert!(
                        str_display_width(line) <= 52,
                        "line exceeded 52 cols (width={}): {line}",
                        str_display_width(line)
                    );
                }

                // Contains 3 lane rows, total score, CHAIN badge, and MVP card ID.
                assert!(card.contains("L1 "));
                assert!(card.contains("L2 "));
                assert!(card.contains("L3 "));
                assert!(card.contains(&format!("{} : {}", bd.scores[0], bd.scores[1])));
                assert!(card.contains(&format!("CHAIN ×{chain}")));
                if let Some(mvp_id) = expected_mvp {
                    assert!(
                        card.contains(&format!("#{mvp_id} ")),
                        "missing MVP #{mvp_id} in:\n{card}"
                    );
                }
            }
        }
    }
}
