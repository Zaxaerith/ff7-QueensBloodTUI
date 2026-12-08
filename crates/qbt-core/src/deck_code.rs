// SPDX-License-Identifier: GPL-3.0-only
//! FF7QueensBloodClassic-interoperable `QBC1-` 38-char deck share codes (Base36 + FNV-1a),
//! deck curve & mechanic analysis, and parent <-> derived token dependency graphs.

use crate::card::{
    Ability, Action, Amount, CardDef, CardId, CardStatus, Placement, Rarity, Trigger,
};
use crate::catalog::{CardCatalog, NUMBERED_CARD_MAX, NUMBERED_CARD_MIN};
use crate::engine::{DECK_SIZE, validate_deck};
use crate::replay::fnv1a_32;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use thiserror::Error;

pub const DECK_CODE_PREFIX: &str = "QBC1-";
pub const DECK_CODE_LEN: usize = 38;
const CHECKSUM_MOD: u32 = 36 * 36;
const STANDARD_CARD_MAX: CardId = 85;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DeckCodeError {
    #[error("Empty deck code")]
    Empty,
    #[error("Invalid prefix: expected QBC1-")]
    InvalidPrefix,
    #[error("Invalid deck code format")]
    InvalidFormat,
    #[error("Deck code checksum mismatch")]
    ChecksumMismatch,
    #[error("Invalid card ID #{0}")]
    InvalidCardId(CardId),
    #[error("Deck must contain exactly 15 cards")]
    WrongDeckSize,
    #[error("Card #{0} is out of numbered range 1..145")]
    OutOfNumberedRange(CardId),
    #[error("{0}")]
    InvalidDeck(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankCurve {
    pub rank1: usize,
    pub rank2: usize,
    pub rank3: usize,
    pub replace: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RarityBreakdown {
    pub standard: usize,
    pub legendary: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MechanicCounts {
    pub enhance: usize,
    pub enfeeble: usize,
    pub destroy: usize,
    pub spawn: usize,
    pub replace: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckCurveAnalysis {
    pub total: usize,
    pub ranks: RankCurve,
    pub rarities: RarityBreakdown,
    pub avg_power: f64,
    pub total_power: i64,
    pub mechanics: MechanicCounts,
}

fn to_base36_digit(d: u8) -> char {
    match d {
        0..=9 => (b'0' + d) as char,
        10..=35 => (b'A' + (d - 10)) as char,
        _ => unreachable!("base36 digit must be 0..36"),
    }
}

fn from_base36_digit(b: u8) -> Option<u16> {
    match b {
        b'0'..=b'9' => Some((b - b'0') as u16),
        b'A'..=b'Z' => Some((b - b'A' + 10) as u16),
        _ => None,
    }
}

fn encode_base36_2(value: u16) -> [char; 2] {
    let hi = (value / 36) as u8;
    let lo = (value % 36) as u8;
    [to_base36_digit(hi), to_base36_digit(lo)]
}

fn decode_base36_2(hi: u8, lo: u8) -> Option<u16> {
    Some(from_base36_digit(hi)? * 36 + from_base36_digit(lo)?)
}

fn deck_code_checksum(body: &str) -> [char; 2] {
    let hash = fnv1a_32(body.as_bytes());
    encode_base36_2((hash % CHECKSUM_MOD) as u16)
}

fn validate_numbered_rules_standalone(cards: &[CardId]) -> Result<(), DeckCodeError> {
    if cards.len() != DECK_SIZE {
        return Err(DeckCodeError::WrongDeckSize);
    }
    let mut counts: HashMap<CardId, usize> = HashMap::new();
    for &id in cards {
        if !(NUMBERED_CARD_MIN..=NUMBERED_CARD_MAX).contains(&id) {
            return Err(DeckCodeError::OutOfNumberedRange(id));
        }
        let limit = if id <= STANDARD_CARD_MAX { 2 } else { 1 };
        let count = counts.entry(id).or_insert(0);
        *count += 1;
        if *count > limit {
            return Err(DeckCodeError::InvalidDeck(format!(
                "Too many copies of card #{id}"
            )));
        }
    }
    Ok(())
}

fn validate_numbered_with_catalog(
    cards: &[CardId],
    catalog: &CardCatalog,
) -> Result<(), DeckCodeError> {
    if cards.len() != DECK_SIZE {
        return Err(DeckCodeError::WrongDeckSize);
    }
    for &id in cards {
        if !(NUMBERED_CARD_MIN..=NUMBERED_CARD_MAX).contains(&id) {
            return Err(DeckCodeError::OutOfNumberedRange(id));
        }
    }
    validate_deck(cards, catalog).map_err(|e| DeckCodeError::InvalidDeck(e.to_string()))
}

fn encode_sorted_payload(cards: &[CardId]) -> String {
    let mut sorted = cards.to_vec();
    sorted.sort_unstable();
    let mut body = String::with_capacity(DECK_CODE_LEN);
    body.push_str(DECK_CODE_PREFIX);
    for id in sorted {
        let [hi, lo] = encode_base36_2(id);
        body.push(hi);
        body.push(lo);
    }
    let [c0, c1] = deck_code_checksum(&body);
    body.push('-');
    body.push(c0);
    body.push(c1);
    body
}

/// Encode a legal 15-card numbered deck (`#1..=#145`) into a canonical 38-char `QBC1-` share code
/// (100% interoperable with FF7QueensBloodClassic, order-independent).
pub fn encode_deck_code(cards: &[CardId]) -> Result<String, DeckCodeError> {
    validate_numbered_rules_standalone(cards)?;
    Ok(encode_sorted_payload(cards))
}

/// Encode a legal 15-card numbered deck validated against an explicit `CardCatalog`.
pub fn encode_deck_code_with_catalog(
    cards: &[CardId],
    catalog: &CardCatalog,
) -> Result<String, DeckCodeError> {
    validate_numbered_with_catalog(cards, catalog)?;
    Ok(encode_sorted_payload(cards))
}

fn parse_and_verify_raw(raw: &str) -> Result<Vec<CardId>, DeckCodeError> {
    let normalized: String = raw
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if normalized.is_empty() {
        return Err(DeckCodeError::Empty);
    }
    if !normalized.starts_with(DECK_CODE_PREFIX) {
        return Err(DeckCodeError::InvalidPrefix);
    }
    let bytes = normalized.as_bytes();
    if bytes.len() != DECK_CODE_LEN || bytes[35] != b'-' {
        return Err(DeckCodeError::InvalidFormat);
    }
    let payload = &bytes[5..35];
    let checksum_bytes = &bytes[36..38];
    if !payload
        .iter()
        .chain(checksum_bytes.iter())
        .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
    {
        return Err(DeckCodeError::InvalidFormat);
    }

    let body = &normalized[..35];
    let [e0, e1] = deck_code_checksum(body);
    if checksum_bytes[0] != e0 as u8 || checksum_bytes[1] != e1 as u8 {
        return Err(DeckCodeError::ChecksumMismatch);
    }

    let mut cards = Vec::with_capacity(DECK_SIZE);
    for &[hi, lo] in payload.as_chunks::<2>().0 {
        let id = decode_base36_2(hi, lo).ok_or(DeckCodeError::InvalidFormat)?;
        if !(NUMBERED_CARD_MIN..=NUMBERED_CARD_MAX).contains(&id) {
            return Err(DeckCodeError::InvalidCardId(id));
        }
        cards.push(id);
    }
    Ok(cards)
}

/// Decode and strictly validate a `QBC1-` deck share code (whitespace and case tolerant).
pub fn decode_deck_code(raw: &str) -> Result<Vec<CardId>, DeckCodeError> {
    let cards = parse_and_verify_raw(raw)?;
    validate_numbered_rules_standalone(&cards)?;
    Ok(cards)
}

/// Decode and validate a `QBC1-` deck share code against an explicit `CardCatalog`.
pub fn decode_deck_code_with_catalog(
    raw: &str,
    catalog: &CardCatalog,
) -> Result<Vec<CardId>, DeckCodeError> {
    let cards = parse_and_verify_raw(raw)?;
    validate_numbered_with_catalog(&cards, catalog)?;
    Ok(cards)
}

#[derive(Default)]
struct CardMechanicsFlags {
    enhance: bool,
    enfeeble: bool,
    destroy: bool,
    spawn: bool,
    replace: bool,
}

fn classify_card_mechanics(card: &CardDef) -> CardMechanicsFlags {
    let mut flags = CardMechanicsFlags {
        replace: card.placement == Placement::Replace,
        ..CardMechanicsFlags::default()
    };

    for ability in &card.abilities {
        match ability {
            Ability::Aura { amount, .. } => {
                if *amount > 0 {
                    flags.enhance = true;
                } else if *amount < 0 {
                    flags.enfeeble = true;
                }
            }
            Ability::Dynamic { count, .. } => match count.status {
                Some(CardStatus::Enhanced) => flags.enhance = true,
                Some(CardStatus::Enfeebled) => flags.enfeeble = true,
                _ => {}
            },
            Ability::Threshold { actions, .. } => {
                classify_actions(actions, &mut flags);
            }
            Ability::Triggered {
                timing, actions, ..
            } => {
                match timing {
                    Trigger::FirstEnhanced => flags.enhance = true,
                    Trigger::FirstEnfeebled => flags.enfeeble = true,
                    Trigger::OnDestroy | Trigger::OnCardDestroyed => flags.destroy = true,
                    _ => {}
                }
                classify_actions(actions, &mut flags);
            }
        }
    }

    flags
}

fn classify_actions(actions: &[Action], flags: &mut CardMechanicsFlags) {
    for action in actions {
        match action {
            Action::Destroy { .. } => flags.destroy = true,
            Action::Spawn { .. } | Action::AddToHand { .. } => flags.spawn = true,
            Action::Power { amount, .. } => match *amount {
                Amount::Fixed(n) if n > 0 => flags.enhance = true,
                Amount::Fixed(n) if n < 0 => flags.enfeeble = true,
                Amount::Fixed(_) => {}
                Amount::ReplacedPower { factor } | Amount::SourcePower { factor } => {
                    if factor >= 0 {
                        flags.enhance = true;
                    } else {
                        flags.enfeeble = true;
                    }
                }
            },
        }
    }
}

/// Compute rank curve, rarity breakdown, power stats, and mechanic counts using `catalog`.
pub fn analyze_deck_curve_with_catalog(
    cards: &[CardId],
    catalog: &CardCatalog,
) -> DeckCurveAnalysis {
    let mut total = 0usize;
    let mut ranks = RankCurve::default();
    let mut rarities = RarityBreakdown::default();
    let mut total_power = 0i64;
    let mut mechanics = MechanicCounts::default();

    for &id in cards {
        let Some(card) = catalog.get(id) else {
            continue;
        };
        total += 1;
        total_power += card.power;

        if card.placement == Placement::Replace {
            ranks.replace += 1;
        } else if card.cost == 1 {
            ranks.rank1 += 1;
        } else if card.cost == 2 {
            ranks.rank2 += 1;
        } else if card.cost >= 3 {
            ranks.rank3 += 1;
        }

        match card.rarity {
            Rarity::Legendary => rarities.legendary += 1,
            Rarity::Standard => rarities.standard += 1,
            Rarity::Token => {}
        }

        let m = classify_card_mechanics(card);
        if m.enhance {
            mechanics.enhance += 1;
        }
        if m.enfeeble {
            mechanics.enfeeble += 1;
        }
        if m.destroy {
            mechanics.destroy += 1;
        }
        if m.spawn {
            mechanics.spawn += 1;
        }
        if m.replace {
            mechanics.replace += 1;
        }
    }

    let avg_power = if total > 0 {
        ((total_power as f64 / total as f64) * 100.0).round() / 100.0
    } else {
        0.0
    };

    DeckCurveAnalysis {
        total,
        ranks,
        rarities,
        avg_power,
        total_power,
        mechanics,
    }
}

/// Compute deck curve analysis using the built-in default sample catalog.
pub fn analyze_deck_curve(cards: &[CardId]) -> DeckCurveAnalysis {
    analyze_deck_curve_with_catalog(cards, CardCatalog::embedded())
}

fn build_token_graphs(
    catalog: &CardCatalog,
) -> (HashMap<CardId, Vec<CardId>>, HashMap<CardId, Vec<CardId>>) {
    let mut direct_children: HashMap<CardId, Vec<CardId>> = HashMap::new();
    let mut direct_parents: HashMap<CardId, Vec<CardId>> = HashMap::new();

    for card in catalog.playable_cards().chain(catalog.token_cards()) {
        let mut children = Vec::new();
        let mut seen = HashSet::new();
        for ability in &card.abilities {
            let actions = match ability {
                Ability::Threshold { actions, .. } | Ability::Triggered { actions, .. } => {
                    actions.as_slice()
                }
                Ability::Aura { .. } | Ability::Dynamic { .. } => &[],
            };
            for action in actions {
                let ids: &[CardId] = match action {
                    Action::AddToHand { cards } => cards.as_slice(),
                    Action::Spawn { cards_by_rank } => cards_by_rank.as_slice(),
                    Action::Power { .. } | Action::Destroy { .. } => &[],
                };
                for &child_id in ids {
                    if child_id == card.id || !catalog.contains(child_id) || !seen.insert(child_id)
                    {
                        continue;
                    }
                    children.push(child_id);
                    let parents = direct_parents.entry(child_id).or_default();
                    if !parents.contains(&card.id) {
                        parents.push(card.id);
                    }
                }
            }
        }
        if !children.is_empty() {
            direct_children.insert(card.id, children);
        }
    }

    (direct_children, direct_parents)
}

/// Return all derived token IDs reachable from `card_id` (including multi-generation chains
/// such as `#056 Grangalan -> 1056 Grangalan Junior -> 2056 Baby Grangalan`).
pub fn derived_tokens_for_card_with_catalog(card_id: CardId, catalog: &CardCatalog) -> Vec<CardId> {
    let (direct_children, _) = build_token_graphs(catalog);
    let mut result = Vec::new();
    let mut visited = HashSet::new();
    visited.insert(card_id);
    let mut queue: VecDeque<CardId> = direct_children
        .get(&card_id)
        .cloned()
        .unwrap_or_default()
        .into();

    while let Some(next) = queue.pop_front() {
        if !visited.insert(next) {
            continue;
        }
        result.push(next);
        if let Some(children) = direct_children.get(&next) {
            for &child in children {
                if !visited.contains(&child) {
                    queue.push_back(child);
                }
            }
        }
    }
    result
}

/// Return all ancestor/parent card IDs that can generate or spawn `token_id`, sorted ascending.
pub fn parent_cards_for_token_with_catalog(token_id: CardId, catalog: &CardCatalog) -> Vec<CardId> {
    let (_, direct_parents) = build_token_graphs(catalog);
    let mut result = Vec::new();
    let mut visited = HashSet::new();
    visited.insert(token_id);
    let mut queue: VecDeque<CardId> = direct_parents
        .get(&token_id)
        .cloned()
        .unwrap_or_default()
        .into();

    while let Some(next) = queue.pop_front() {
        if !visited.insert(next) {
            continue;
        }
        result.push(next);
        if let Some(parents) = direct_parents.get(&next) {
            for &parent in parents {
                if !visited.contains(&parent) {
                    queue.push_back(parent);
                }
            }
        }
    }
    result.sort_unstable();
    result
}

pub fn derived_tokens_for_card(card_id: CardId) -> Vec<CardId> {
    derived_tokens_for_card_with_catalog(card_id, CardCatalog::embedded())
}

pub fn parent_cards_for_token(token_id: CardId) -> Vec<CardId> {
    parent_cards_for_token_with_catalog(token_id, CardCatalog::embedded())
}
