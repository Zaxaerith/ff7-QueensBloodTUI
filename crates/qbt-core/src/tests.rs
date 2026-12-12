// SPDX-License-Identifier: GPL-3.0-only
//! Comprehensive boundary, invariant, and FF7QueensBloodClassic interoperability tests
//! for `qbt-core` (catalog, engine, Mulligan, Position, Replay v1/v2, state_check, QBC1).

use crate::*;
use serde_json::json;

/// Build a rich catalog loaded through Contract 1 JSON (`CardCatalog::from_json_str`)
/// containing the FF7QueensBloodClassic cards needed across all rule boundary tests.
fn fixture_catalog() -> CardCatalog {
    let cross = json!([[0, 1], [-1, 0], [1, 0], [0, -1]]);
    let adj = json!([
        [-1, 1],
        [0, 1],
        [1, 1],
        [-1, 0],
        [1, 0],
        [-1, -1],
        [0, -1],
        [1, -1]
    ]);

    let cards = vec![
        json!({ "id": 1, "name": "Security Officer", "cost": 1, "power": 1, "influence": cross, "abilities": [], "rarity": "standard", "placement": "normal", "pawn_boost": 1, "lane_bonus": 0, "score_policy": "normal" }),
        json!({ "id": 4, "name": "J-Unit Sweeper", "cost": 2, "power": 2, "influence": [[0,1],[1,1],[0,-1],[1,-1]], "abilities": [], "rarity": "standard" }),
        json!({ "id": 5, "name": "Queen Bee", "cost": 1, "power": 1, "influence": [[0,2],[0,-2]], "abilities": [], "rarity": "standard" }),
        json!({ "id": 7, "name": "Levrikon", "cost": 1, "power": 2, "influence": [[1,0],[0,-1]], "abilities": [], "rarity": "standard" }),
        json!({ "id": 8, "name": "Grasslands Wolf", "cost": 1, "power": 2, "influence": [[1,0],[0,1]], "abilities": [], "rarity": "standard" }),
        json!({ "id": 9, "name": "Mu", "cost": 2, "power": 1, "influence": [[1,1],[1,0]], "abilities": [
            { "timing": "aura", "target": { "scope": "cells", "side": "ally", "cells": [[0,-1]] }, "amount": 1 }
        ], "rarity": "standard" }),
        json!({ "id": 10, "name": "Mandragora", "cost": 1, "power": 1, "influence": [[1,0],[0,-1]], "abilities": [
            { "timing": "onPlay", "actions": [{ "kind": "addToHand", "cards": [1010] }] }
        ], "rarity": "standard" }),
        json!({ "id": 11, "name": "Elphadunk", "cost": 2, "power": 4, "influence": [[0,1],[-1,0],[0,-1]], "abilities": [], "rarity": "standard" }),
        json!({ "id": 12, "name": "Cactuar", "cost": 1, "power": 1, "influence": [[1,0],[0,-1]], "abilities": [
            { "timing": "aura", "target": { "scope": "cells", "side": "ally", "cells": [[1,-2]] }, "amount": 3 }
        ], "rarity": "standard" }),
        json!({ "id": 13, "name": "Crystalline Crab", "cost": 1, "power": 1, "influence": [[-1,0],[0,1],[1,0]], "abilities": [
            { "timing": "aura", "target": { "scope": "cells", "side": "ally", "cells": [[0,1]] }, "amount": 2 }
        ], "rarity": "standard" }),
        json!({ "id": 14, "name": "Quetzalcoatl", "cost": 2, "power": 3, "influence": [[0,2],[1,1],[1,-1],[0,-2]], "abilities": [], "rarity": "standard" }),
        json!({ "id": 18, "name": "Flan", "cost": 1, "power": 2, "influence": [[-1,1],[-1,0],[-1,-1]], "abilities": [], "rarity": "standard" }),
        json!({ "id": 20, "name": "Archdragon", "cost": 1, "power": 3, "influence": [[-1,1],[-1,-1],[1,0]], "abilities": [
            { "timing": "onPlay", "actions": [{ "kind": "power", "target": { "scope": "cells", "side": "enemy", "cells": [[1,0]] }, "amount": -3 }] }
        ], "rarity": "standard" }),
        json!({ "id": 26, "name": "Capparwire", "cost": 1, "power": 3, "influence": [[0,1],[1,0],[0,-1]], "abilities": [
            { "timing": "onPlay", "actions": [{ "kind": "power", "target": { "scope": "cells", "side": "both", "cells": [[0,1],[0,-1]] }, "amount": -1 }] }
        ], "rarity": "standard" }),
        json!({ "id": 27, "name": "Mindflayer", "cost": 2, "power": 1, "influence": [[0,1],[1,1],[0,-1]], "abilities": [
            { "timing": "aura", "target": { "scope": "cells", "side": "both", "cells": [[0,1],[1,1],[0,-1],[1,-1]] }, "amount": -1 }
        ], "rarity": "standard" }),
        json!({ "id": 31, "name": "Spearhawk", "cost": 1, "power": 1, "influence": [[-1,0],[1,0],[0,-1]], "abilities": [
            { "timing": "aura", "target": { "scope": "cells", "side": "ally", "cells": [[0,-1]] }, "amount": 2 }
        ], "rarity": "standard" }),
        json!({ "id": 32, "name": "Sea Devil", "cost": 3, "power": 1, "influence": [[0,1],[-1,0],[1,0]], "abilities": [
            { "timing": "onCardPlayed", "watch": "ally", "actions": [{ "kind": "power", "target": { "scope": "self", "side": "ally" }, "amount": 1 }] }
        ], "rarity": "standard" }),
        json!({ "id": 35, "name": "Tonberry King", "cost": 2, "power": 1, "influence": [[1,0]], "abilities": [
            { "timing": "onCardDestroyed", "watch": "ally", "actions": [{ "kind": "power", "target": { "scope": "self", "side": "ally" }, "amount": 2 }] }
        ], "rarity": "standard" }),
        json!({ "id": 39, "name": "Cockatrice", "cost": 2, "power": 3, "influence": [[1,0]], "abilities": [
            { "timing": "onPlay", "actions": [{ "kind": "destroy", "target": { "scope": "cells", "side": "both", "cells": [[1,0]] } }] }
        ], "rarity": "standard" }),
        json!({ "id": 40, "name": "Heatseeker", "cost": 1, "power": 1, "influence": cross, "abilities": [
            { "timing": "onDestroy", "actions": [{ "kind": "addToHand", "cards": [1040] }] }
        ], "rarity": "standard" }),
        json!({ "id": 41, "name": "Bomb", "cost": 2, "power": 2, "influence": cross, "abilities": [
            { "timing": "onDestroy", "actions": [{ "kind": "power", "target": { "scope": "cells", "side": "both", "cells": adj }, "amount": -4 }] }
        ], "rarity": "standard" }),
        json!({ "id": 43, "name": "Death Claw", "cost": 1, "power": 2, "influence": [[0,1],[1,0]], "abilities": [
            { "timing": "onCardDestroyed", "watch": "enemy", "actions": [{ "kind": "power", "target": { "scope": "self", "side": "ally" }, "amount": 1 }] }
        ], "rarity": "standard" }),
        json!({ "id": 46, "name": "Chimera", "cost": 2, "power": 4, "influence": [[0,1],[1,0],[0,-1]], "abilities": [
            { "timing": "dynamic", "count": { "scope": "board", "side": "enemy", "status": "enfeebled", "excludeSelf": true }, "amount": 2 }
        ], "rarity": "standard" }),
        json!({ "id": 48, "name": "Amphidex", "cost": 1, "power": 2, "influence": [[0,2],[1,0]], "abilities": [
            { "timing": "firstEnhanced", "actions": [{ "kind": "power", "target": { "scope": "cells", "side": "ally", "cells": [[0,1],[0,2]] }, "amount": 3 }] }
        ], "rarity": "standard" }),
        json!({ "id": 51, "name": "Insectoid Chimera", "cost": 0, "power": 2, "influence": cross, "abilities": [], "rarity": "standard", "placement": "replace" }),
        json!({ "id": 53, "name": "Maloceros", "cost": 3, "power": 5, "influence": [[1,2],[-1,0],[1,0],[1,-2]], "abilities": [], "rarity": "standard", "lane_bonus": 10 }),
        json!({ "id": 56, "name": "Grangalan", "cost": 3, "power": 3, "influence": [[0,1],[1,1],[-1,0],[1,0],[-1,-1],[0,-1]], "abilities": [
            { "timing": "onPlay", "actions": [{ "kind": "addToHand", "cards": [1056] }] }
        ], "rarity": "standard" }),
        json!({ "id": 59, "name": "Griffon", "cost": 0, "power": 1, "influence": [[0,1],[1,0]], "abilities": [
            { "timing": "onPlay", "actions": [{ "kind": "power", "target": { "scope": "cells", "side": "ally", "cells": [[1,1]] }, "amount": "replacedPower" }] }
        ], "rarity": "standard", "placement": "replace" }),
        json!({ "id": 61, "name": "Reapertail", "cost": 1, "power": 3, "influence": [[0,1],[1,0]], "abilities": [
            { "timing": "firstEnfeebled", "actions": [{ "kind": "power", "target": { "scope": "cells", "side": "enemy", "cells": [[1,2],[1,1]] }, "amount": -2 }] }
        ], "rarity": "standard" }),
        json!({ "id": 66, "name": "Two Face", "cost": 2, "power": 3, "influence": [[0,1],[0,-1]], "abilities": [
            { "timing": "aura", "target": { "scope": "cells", "side": "both", "cells": [[0,1],[0,-1]] }, "amount": 4, "condition": { "status": "enhanced" } },
            { "timing": "aura", "target": { "scope": "cells", "side": "both", "cells": [[0,1],[0,-1]] }, "amount": -4, "condition": { "status": "enfeebled" } }
        ], "rarity": "standard" }),
        json!({ "id": 67, "name": "Gi Specter", "cost": 0, "power": 2, "influence": [[0,-1],[1,-1]], "abilities": [
            { "timing": "onPlay", "actions": [{ "kind": "power", "target": { "scope": "cells", "side": "both", "cells": [[1,-1]] }, "amount": { "value": "replacedPower", "factor": -1 } }] }
        ], "rarity": "standard", "placement": "replace" }),
        json!({ "id": 86, "name": "Cloud", "cost": 2, "power": 3, "influence": [[1,0]], "abilities": [
            { "timing": "threshold", "power": 7, "actions": [{ "kind": "power", "target": { "scope": "cells", "side": "ally", "cells": adj }, "amount": 2 }] }
        ], "rarity": "legendary" }),
        json!({ "id": 88, "name": "Tifa", "cost": 1, "power": 1, "influence": [[1,0],[0,-1],[0,-2]], "abilities": [], "rarity": "legendary", "lane_bonus": 5 }),
        json!({ "id": 95, "name": "Ifrit", "cost": 3, "power": 5, "influence": [[0,1],[0,-1]], "abilities": [
            { "timing": "dynamic", "count": { "scope": "board", "side": "ally", "status": "enhanced", "excludeSelf": true }, "amount": 2 }
        ], "rarity": "legendary" }),
        json!({ "id": 96, "name": "Shiva", "cost": 2, "power": 3, "influence": [], "abilities": [
            { "timing": "onPlay", "actions": [{ "kind": "spawn", "cardsByRank": [1961, 1962, 1963] }] }
        ], "rarity": "legendary" }),
        json!({ "id": 98, "name": "Titan", "cost": 2, "power": 5, "influence": [[0,1],[1,0],[0,-1]], "abilities": [], "rarity": "legendary", "pawn_boost": 2 }),
        json!({ "id": 107, "name": "Chocobo & Moogle", "cost": 1, "power": 1, "influence": [[0,1],[1,0],[0,-1]], "abilities": [
            { "timing": "dynamic", "count": { "scope": "board", "side": "ally", "status": "enhanced", "excludeSelf": true }, "amount": 1 }
        ], "rarity": "legendary" }),
        json!({ "id": 123, "name": "Gi Nattak", "cost": 0, "power": 1, "influence": [[0,1],[0,-1]], "abilities": [
            { "timing": "onPlay", "actions": [{ "kind": "power", "target": { "scope": "cells", "side": "ally", "cells": [[0,1],[0,-1]] }, "amount": { "value": "replacedPower", "factor": 1 } }] }
        ], "rarity": "legendary", "placement": "replace" }),
        json!({ "id": 139, "name": "Loveless", "cost": 1, "power": 1, "influence": [], "abilities": [
            { "timing": "onPlay", "actions": [{ "kind": "power", "target": { "scope": "cells", "side": "both", "cells": adj }, "amount": 1 }] }
        ], "rarity": "legendary" }),
        json!({ "id": 142, "name": "Ultimate Party Animal", "cost": 1, "power": 1, "influence": cross, "abilities": [], "rarity": "legendary", "score_policy": "winnerTakesBoth" }),
        json!({ "id": 143, "name": "Sephiroth", "cost": 3, "power": 4, "influence": cross, "abilities": [
            { "timing": "onPlay", "actions": [{ "kind": "destroy", "target": { "scope": "cells", "side": "enemy", "cells": [[0,1],[0,-1]] } }] }
        ], "rarity": "legendary" }),
    ];

    let tokens = vec![
        json!({ "id": 1010, "name": "Mandragora Minion", "cost": 1, "power": 1, "influence": [[0,1],[1,0]], "abilities": [], "rarity": "token", "generated_by": [10] }),
        json!({ "id": 1040, "name": "Heatseeker Minion", "cost": 1, "power": 1, "influence": [[0,1],[1,0],[0,-1]], "abilities": [], "rarity": "token", "generated_by": [40] }),
        json!({ "id": 1056, "name": "Grangalan Junior", "cost": 2, "power": 2, "influence": [[-1,1],[1,1],[-1,-1],[1,-1]], "abilities": [
            { "timing": "onPlay", "actions": [{ "kind": "addToHand", "cards": [2056] }] }
        ], "rarity": "token", "generated_by": [56] }),
        json!({ "id": 2056, "name": "Baby Grangalan", "cost": 1, "power": 1, "influence": adj, "abilities": [
            { "timing": "onDestroy", "actions": [{ "kind": "power", "target": { "scope": "cells", "side": "both", "cells": adj }, "amount": -5 }] }
        ], "rarity": "token", "generated_by": [1056] }),
        json!({ "id": 1961, "name": "Diamond Dust 2", "cost": 0, "power": 2, "influence": [], "abilities": [], "rarity": "token", "generated_by": [96] }),
        json!({ "id": 1962, "name": "Diamond Dust 4", "cost": 0, "power": 4, "influence": [], "abilities": [], "rarity": "token", "generated_by": [96] }),
        json!({ "id": 1963, "name": "Diamond Dust 6", "cost": 0, "power": 6, "influence": [], "abilities": [], "rarity": "token", "generated_by": [96] }),
    ];

    let doc = json!({
        "schema_version": 1,
        "source_project": "FF7QueensBloodClassic",
        "source_version": "1.7.0",
        "rules_version": "qb-classic-turn-draw-v1",
        "cards": cards,
        "tokens": tokens,
        "presets": [
            { "id": "starter", "name": "经典基础", "cards": [1,1,4,5,7,7,8,8,9,11,11,12,13,14,18] },
            { "id": "chain", "name": "摧毁与替换", "cards": [1,1,8,10,10,12,13,20,26,27,35,40,41,43,51] },
            { "id": "summon", "name": "强化与召唤", "cards": [1,1,8,8,10,10,13,13,20,31,40,48,59,96,98] }
        ]
    });

    CardCatalog::from_json_str(&doc.to_string()).expect("fixture catalog JSON must parse cleanly")
}

const STARTER_DECK: [CardId; 15] = [1, 1, 4, 5, 7, 7, 8, 8, 9, 11, 11, 12, 13, 14, 18];
const CHAIN_DECK: [CardId; 15] = [1, 1, 8, 10, 10, 12, 13, 20, 26, 27, 35, 40, 41, 43, 51];
const SUMMON_DECK: [CardId; 15] = [1, 1, 8, 8, 10, 10, 13, 13, 20, 31, 40, 48, 59, 96, 98];

// ===========================================================================
// 1. Contract 1 Catalog Loader Tests
// ===========================================================================

#[test]
fn catalog_parses_all_11_timings_4_actions_and_i18n_overlay() {
    let doc = json!({
        "schema_version": 1,
        "source_project": "FF7QueensBloodClassic",
        "source_version": "1.7.0",
        "rules_version": "qb-classic-turn-draw-v1",
        "cards": [
            {
                "id": 1,
                "name": "Probe Card",
                "cost": 1,
                "power": 2,
                "influence": [[0, 1], [-1, 0]],
                "abilities": [
                    { "timing": "aura", "target": { "scope": "cells", "side": "ally", "cells": [[0,1]] }, "amount": 2, "condition": { "status": "enhanced" } },
                    { "timing": "dynamic", "count": { "scope": "board", "side": "enemy", "status": "enfeebled", "excludeSelf": true }, "amount": 1 },
                    { "timing": "threshold", "power": 7, "actions": [{ "kind": "power", "target": { "scope": "self", "side": "ally" }, "amount": 3 }] },
                    { "timing": "onPlay", "actions": [{ "kind": "power", "target": { "scope": "cells", "side": "ally", "cells": [[1,0]] }, "amount": "replacedPower" }] },
                    { "timing": "onDestroy", "actions": [{ "kind": "destroy", "target": { "scope": "cells", "side": "enemy", "cells": [[0,-1]] } }] },
                    { "timing": "onReplace", "actions": [{ "kind": "power", "target": { "scope": "cells", "side": "both", "cells": [[0,1]] }, "amount": { "value": "sourcePower", "factor": -2 } }] },
                    { "timing": "firstEnhanced", "actions": [{ "kind": "addToHand", "cards": [1010] }] },
                    { "timing": "firstEnfeebled", "actions": [{ "kind": "spawn", "cardsByRank": [1961, 1962, 1963] }] },
                    { "timing": "onCardPlayed", "watch": "ally", "actions": [{ "kind": "power", "target": { "scope": "self", "side": "ally" }, "amount": 1 }] },
                    { "timing": "onCardDestroyed", "watch": "both", "actions": [{ "kind": "power", "target": { "scope": "self", "side": "ally" }, "amount": 2 }] },
                    { "timing": "onCardAddedToHand", "watch": "enemy", "actions": [{ "kind": "power", "target": { "scope": "self", "side": "ally" }, "amount": 1 }] }
                ],
                "rarity": "standard",
                "placement": "replace",
                "pawn_boost": 2,
                "lane_bonus": 5,
                "score_policy": "winnerTakesBoth"
            }
        ],
        "tokens": [
            { "id": 1010, "name": "Tok A", "cost": 1, "power": 1, "influence": [], "abilities": [], "rarity": "token", "generated_by": [1] },
            { "id": 1961, "name": "Dust 2", "cost": 0, "power": 2, "influence": [], "abilities": [], "rarity": "token", "generated_by": [1] },
            { "id": 1962, "name": "Dust 4", "cost": 0, "power": 4, "influence": [], "abilities": [], "rarity": "token", "generated_by": [1] },
            { "id": 1963, "name": "Dust 6", "cost": 0, "power": 6, "influence": [], "abilities": [], "rarity": "token", "generated_by": [1] }
        ],
        "presets": []
    });

    let mut cat = CardCatalog::from_json_str(&doc.to_string()).unwrap();
    assert_eq!(cat.schema_version(), 1);
    assert_eq!(cat.len(), 5);
    assert_eq!(cat.generated_by(1961), &[1]);

    let c = cat.get(1).unwrap();
    assert_eq!(c.abilities.len(), 11);
    assert_eq!(c.placement, Placement::Replace);
    assert_eq!(c.pawn_boost, 2);
    assert_eq!(c.lane_bonus, 5);
    assert_eq!(c.score_policy, ScorePolicy::WinnerTakesBoth);

    cat.apply_zh_names_json(r#"{"1":"探针卡","1961":"钻石星尘 2"}"#)
        .unwrap();
    assert_eq!(cat.get(1).unwrap().name_zh, "探针卡");
    assert_eq!(cat.get(1961).unwrap().name_zh, "钻石星尘 2");
}

#[test]
fn catalog_validates_complete_166_card_schema() {
    let mut cards = Vec::new();
    for id in 1..=145_u16 {
        let rarity = if id >= 86 { "legendary" } else { "standard" };
        cards.push(json!({
            "id": id,
            "name": format!("Card {id}"),
            "cost": 1,
            "power": 1,
            "influence": [[1, 0]],
            "abilities": [],
            "rarity": rarity,
            "placement": "normal",
            "pawn_boost": 1,
            "lane_bonus": 0,
            "score_policy": "normal"
        }));
    }
    let token_ids: [u16; 21] = [
        1010, 1040, 1961, 1962, 1963, 1056, 2056, 1057, 1092, 1093, 1094, 2051, 2052, 2053, 1110,
        2110, 1125, 2125, 1134, 2134, 3134,
    ];
    let tokens: Vec<_> = token_ids
        .iter()
        .map(|&id| {
            json!({
                "id": id,
                "name": format!("Token {id}"),
                "cost": 0,
                "power": 1,
                "influence": [],
                "abilities": [],
                "rarity": "token",
                "generated_by": [1]
            })
        })
        .collect();

    let doc = json!({
        "schema_version": 1,
        "source_project": "FF7QueensBloodClassic",
        "source_version": "1.7.0",
        "rules_version": "qb-classic-turn-draw-v1",
        "cards": cards,
        "tokens": tokens,
        "presets": [{ "id": "starter", "name": "Starter", "cards": STARTER_DECK }]
    });

    let cat = CardCatalog::from_json_str(&doc.to_string()).unwrap();
    assert_eq!(cat.len(), FULL_CATALOG_COUNT);
    assert_eq!(cat.playable_ids().len(), FULL_NUMBERED_COUNT);
    assert_eq!(cat.token_ids().len(), FULL_TOKEN_COUNT);
    cat.validate_full_166().unwrap();
}

#[test]
fn catalog_rejects_bad_schema_duplicates_and_dangling_references() {
    let bad_ver = json!({ "schema_version": 2, "cards": [] });
    assert!(matches!(
        CardCatalog::from_json_str(&bad_ver.to_string()),
        Err(CatalogError::UnsupportedSchemaVersion(2))
    ));

    let dup = json!({
        "schema_version": 1,
        "cards": [
            { "id": 1, "name": "A", "cost": 1, "power": 1, "rarity": "standard" },
            { "id": 1, "name": "B", "cost": 1, "power": 1, "rarity": "standard" }
        ]
    });
    assert!(matches!(
        CardCatalog::from_json_str(&dup.to_string()),
        Err(CatalogError::DuplicateCardId(1))
    ));

    let dangling = json!({
        "schema_version": 1,
        "cards": [
            {
                "id": 10,
                "name": "Mandragora",
                "cost": 1,
                "power": 1,
                "rarity": "standard",
                "abilities": [{ "timing": "onPlay", "actions": [{ "kind": "addToHand", "cards": [1010] }] }]
            }
        ]
    });
    assert!(matches!(
        CardCatalog::from_json_str(&dangling.to_string()),
        Err(CatalogError::MissingReferencedCard {
            card_id: 10,
            target: 1010
        })
    ));
}

// ===========================================================================
// 2. create_game + Mulberry32 JS Golden Vectors + Mulligan Boundaries
// ===========================================================================

#[test]
fn create_game_and_mulligan_match_js_mulberry32_golden_vectors() {
    let cat = fixture_catalog();
    let mut game = create_game_with_catalog(
        [&STARTER_DECK, &STARTER_DECK],
        1234,
        Player::P1,
        RulesVersion::TurnDrawV1,
        &cat,
    )
    .unwrap();

    assert_eq!(game.phase, Phase::Mulligan);
    assert_eq!(game.mulligan_done, [false, false]);
    assert_eq!(game.hands[0], vec![7, 5, 7, 9, 8]);
    assert_eq!(game.decks[0], vec![11, 4, 8, 14, 18, 1, 13, 12, 11, 1]);
    assert_eq!(game.hands[1], vec![11, 4, 14, 1, 18]);
    assert_eq!(game.decks[1], vec![12, 13, 8, 7, 9, 11, 1, 8, 7, 5]);

    // Mulligan indices [1, 3] draws top 2 from deck (11, 4) into slots 1 & 3 BEFORE reinsertion.
    mulligan(&mut game, Player::P1, &[1, 3]).unwrap();
    assert_eq!(game.hands[0], vec![7, 11, 7, 4, 8]);
    assert_eq!(game.decks[0], vec![1, 18, 11, 8, 9, 14, 5, 1, 12, 13]);
    assert_eq!(game.phase, Phase::Mulligan);
    assert_eq!(game.mulligan_done, [true, false]);

    // Confirming P2 transitions to Playing.
    mulligan(&mut game, Player::P2, &[]).unwrap();
    assert_eq!(game.phase, Phase::Playing);
    assert_eq!(game.mulligan_done, [true, true]);
    assert_eq!(game.decks[1], vec![12, 13, 8, 7, 9, 11, 1, 8, 7, 5]);
}

#[test]
fn create_game_rejects_illegal_decks() {
    let cat = fixture_catalog();
    // Wrong size
    assert!(matches!(
        create_game_with_catalog(
            [&[1, 1], &STARTER_DECK],
            1,
            Player::P1,
            RulesVersion::TurnDrawV1,
            &cat
        ),
        Err(EngineError::InvalidDeck(_))
    ));
    // Unknown card
    let mut bad_unknown = STARTER_DECK;
    bad_unknown[0] = 9999;
    assert!(matches!(
        create_game_with_catalog(
            [&bad_unknown, &STARTER_DECK],
            1,
            Player::P1,
            RulesVersion::TurnDrawV1,
            &cat
        ),
        Err(EngineError::UnknownCard(9999))
    ));
    // Token card in deck
    let mut bad_token = STARTER_DECK;
    bad_token[0] = 1010;
    assert!(matches!(
        create_game_with_catalog(
            [&bad_token, &STARTER_DECK],
            1,
            Player::P1,
            RulesVersion::TurnDrawV1,
            &cat
        ),
        Err(EngineError::InvalidDeck(_))
    ));
    // 3 copies of Standard #1
    let mut bad_std = STARTER_DECK;
    bad_std[2] = 1;
    assert!(matches!(
        create_game_with_catalog(
            [&bad_std, &STARTER_DECK],
            1,
            Player::P1,
            RulesVersion::TurnDrawV1,
            &cat
        ),
        Err(EngineError::InvalidDeck(_))
    ));
    // 2 copies of Legendary #96
    let mut bad_leg = STARTER_DECK;
    bad_leg[0] = 96;
    bad_leg[1] = 96;
    assert!(matches!(
        create_game_with_catalog(
            [&bad_leg, &STARTER_DECK],
            1,
            Player::P1,
            RulesVersion::TurnDrawV1,
            &cat
        ),
        Err(EngineError::InvalidDeck(_))
    ));
}

#[test]
fn mulligan_is_order_independent_and_atomic_on_error() {
    let cat = fixture_catalog();
    for seed in [123_u32, 0x8000_0001_u32] {
        let mut a = create_game_with_catalog(
            [&STARTER_DECK, &STARTER_DECK],
            seed,
            Player::P1,
            RulesVersion::TurnDrawV1,
            &cat,
        )
        .unwrap();
        let snapshot = a.clone();

        // Atomic rejections
        assert_eq!(
            mulligan(&mut a, Player::P1, &[0, 0]),
            Err(EngineError::BadMulliganIndices)
        );
        assert_eq!(
            mulligan(&mut a, Player::P1, &[5]),
            Err(EngineError::BadMulliganIndices)
        );
        assert_eq!(a, snapshot);

        let mut b = a.clone();
        // Order A: P1 then P2
        mulligan(&mut a, Player::P1, &[0, 1, 2, 3, 4]).unwrap();
        assert_eq!(
            mulligan(&mut a, Player::P1, &[]),
            Err(EngineError::MulliganUnavailable)
        );
        mulligan(&mut a, Player::P2, &[1, 3]).unwrap();

        // Order B: P2 then P1
        mulligan(&mut b, Player::P2, &[1, 3]).unwrap();
        mulligan(&mut b, Player::P1, &[0, 1, 2, 3, 4]).unwrap();

        assert_eq!(a.hands, b.hands);
        assert_eq!(a.decks, b.decks);
        assert_eq!(a.phase, Phase::Playing);
        assert_eq!(b.phase, Phase::Playing);

        // Deck multiset conservation
        for p in 0..2 {
            let mut combined = a.hands[p].clone();
            combined.extend_from_slice(&a.decks[p]);
            combined.sort_unstable();
            let mut expected = STARTER_DECK.to_vec();
            expected.sort_unstable();
            assert_eq!(combined, expected);
        }
    }
}

// ===========================================================================
// 3. create_position + Terrain tile_bonus + UNSTABLE_AURA Atomic Rollback
// ===========================================================================

#[test]
fn create_position_tile_bonus_persists_across_placement_replacement_and_destruction() {
    let cat = fixture_catalog();
    // P1 Amphidex at (2,0) influences (0,0) and (2,1); P1 Gi Specter (#67) influences downward only
    // (off-board from row 2), leaving P2's rank-3 tile at (1,0) intact for Sephiroth!
    let pos = Position {
        board: Some(vec![
            PositionTile::pawn(2, 0, Player::P1, 1).with_tile_bonus(2),
            PositionTile::pawn(1, 0, Player::P2, 3),
        ]),
        hands: [vec![48, 67], vec![143]], // P1: Amphidex + Gi Specter; P2: Sephiroth
        ..Position::default()
    };

    let mut game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, &cat).unwrap();
    assert_eq!(game.board[2][0].tile_bonus, 2);

    // 1. Placement on +2 High Ground enhances Amphidex (2 + 2 = 4) and fires CardEnhanced!
    play_with_catalog(&mut game, Player::P1, 0, 2, 0, &cat).unwrap();
    let amp = game.board[2][0].card.as_ref().unwrap();
    assert_eq!(amp.power, 4);
    assert_eq!(card_status_with_catalog(amp, &cat), CardStatus::Enhanced);
    assert!(amp.enhanced_once);
    assert_eq!(game.board[2][0].tile_bonus, 2);

    // 2. Replacement on +2 High Ground preserves tile_bonus for the replacing card (2 + 2 = 4)!
    pass_with_catalog(&mut game, Player::P2, &cat).unwrap();
    play_with_catalog(&mut game, Player::P1, 0, 2, 0, &cat).unwrap();
    let specter = game.board[2][0].card.as_ref().unwrap();
    assert_eq!(specter.id, 67);
    assert_eq!(specter.power, 4);
    assert_eq!(game.board[2][0].tile_bonus, 2);

    // 3. Destruction by P2 Sephiroth at (1,0) leaves empty tile with tile_bonus (+2) preserved!
    play_with_catalog(&mut game, Player::P2, 0, 1, 0, &cat).unwrap();
    assert!(game.board[2][0].card.is_none());
    assert_eq!(game.board[2][0].tile_bonus, 2);
}

#[test]
fn unstable_aura_is_rejected_atomically_in_create_position_and_play() {
    let cat = fixture_catalog();

    // 1. Direct create_position with oscillating Two Face pair (+1 vs -1) -> Err(UnstableAura)
    let unstable_pos = Position {
        board: Some(vec![
            PositionTile::card(1, 2, Player::P1, 66).with_permanent_delta(1),
            PositionTile::card(0, 2, Player::P2, 66).with_permanent_delta(-1),
        ]),
        hands: [vec![], vec![]],
        ..Position::default()
    };
    assert_eq!(
        create_position_with_catalog(&unstable_pos, RulesVersion::TurnDrawV1, &cat),
        Err(EngineError::UnstableAura)
    );

    // 2. Playing a card that creates Two Face oscillation rolls back RecordedGame atomically!
    let setup = Position {
        board: Some(vec![
            PositionTile::card(0, 2, Player::P2, 66).with_permanent_delta(-1),
            PositionTile::pawn(1, 2, Player::P1, 2).with_tile_bonus(1),
        ]),
        hands: [vec![66], vec![]],
        ..Position::default()
    };
    let mut rec =
        RecordedGame::create_position_with_catalog(&setup, RulesVersion::TurnDrawV1, &cat).unwrap();
    let before = rec.clone();

    assert_eq!(
        rec.play_with_catalog(Player::P1, 0, 1, 2, &cat),
        Err(EngineError::UnstableAura)
    );
    assert_eq!(rec, before);
    assert!(rec.replay().commands.is_empty());
}

#[test]
fn create_position_validates_bounds_duplicates_and_integer_overflow() {
    let cat = fixture_catalog();

    let bad_coords = Position {
        board: Some(vec![PositionTile::pawn(3, 0, Player::P1, 1)]),
        hands: [vec![], vec![]],
        ..Position::default()
    };
    assert!(matches!(
        create_position_with_catalog(&bad_coords, RulesVersion::TurnDrawV1, &cat),
        Err(EngineError::InvalidPosition(_))
    ));

    let dup = Position {
        board: Some(vec![
            PositionTile::pawn(1, 0, Player::P1, 1),
            PositionTile::pawn(1, 0, Player::P2, 1),
        ]),
        hands: [vec![], vec![]],
        ..Position::default()
    };
    assert!(matches!(
        create_position_with_catalog(&dup, RulesVersion::TurnDrawV1, &cat),
        Err(EngineError::InvalidPosition(_))
    ));

    let overflow = Position {
        board: Some(vec![
            PositionTile::card(0, 0, Player::P1, 11).with_permanent_delta(MAX_SAFE_POWER),
        ]),
        hands: [vec![], vec![]],
        ..Position::default()
    };
    assert_eq!(
        create_position_with_catalog(&overflow, RulesVersion::TurnDrawV1, &cat),
        Err(EngineError::PowerOverflow)
    );
}

// ===========================================================================
// 4. Lethal Wave, Aura Collapse, Dead-Source vs Living-Source, Dynamic, Scoring
// ===========================================================================

#[test]
fn simultaneous_lethal_wave_removes_all_observers_before_destruction_events() {
    let cat = fixture_catalog();
    let pos = Position {
        board: Some(vec![
            PositionTile::pawn(1, 0, Player::P1, 1),
            PositionTile::card(0, 0, Player::P2, 35), // Tonberry King (pwr 1)
            PositionTile::card(2, 0, Player::P2, 40), // Heatseeker (pwr 1, onDestroy -> 1040)
            PositionTile::card(1, 2, Player::P1, 43), // Death Claw (pwr 2, enemy destroy +1)
        ]),
        hands: [vec![26], vec![]], // Capparwire (onPlay: up/down -1)
        ..Position::default()
    };
    let mut game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, &cat).unwrap();
    play_with_catalog(&mut game, Player::P1, 0, 1, 0, &cat).unwrap();

    assert!(game.board[0][0].card.is_none());
    assert!(game.board[2][0].card.is_none());
    assert_eq!(game.board[1][2].card.as_ref().unwrap().power, 4);
    assert_eq!(game.hands[1], vec![1040]);
    assert!(!game.events.iter().any(|e| {
        e.kind == EventType::PowerChanged
            && e.card_id == Some(35)
            && e.reason.as_deref() == Some("onCardDestroyed")
    }));
}

#[test]
fn aura_collapse_triggers_second_lethal_wave_and_opens_tile_for_influence() {
    let cat = fixture_catalog();
    let pos = Position {
        board: Some(vec![
            PositionTile::pawn(1, 0, Player::P1, 1),
            PositionTile::card(1, 1, Player::P2, 13), // Crystalline Crab (+2 aura to (0,1))
            PositionTile::card(0, 1, Player::P2, 7).with_permanent_delta(-2), // 2 - 2 + 2 aura = 2
        ]),
        hands: [vec![20], vec![]], // Archdragon (onPlay: front enemy -3, then spreads right)
        ..Position::default()
    };
    let mut game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, &cat).unwrap();
    assert_eq!(game.board[0][1].card.as_ref().unwrap().power, 2);

    play_with_catalog(&mut game, Player::P1, 0, 1, 0, &cat).unwrap();
    assert!(game.board[1][1].card.is_none());
    assert!(game.board[0][1].card.is_none());
    // Entry destruction happened BEFORE influence spread, so (1,1) is now P1 rank-1!
    assert_eq!(game.board[1][1].owner, Some(Player::P1));
    assert_eq!(game.board[1][1].pawns, 1);

    let destroyed_ids: Vec<CardId> = game
        .events
        .iter()
        .filter(|e| e.kind == EventType::CardDestroyed)
        .filter_map(|e| e.card_id)
        .collect();
    assert_eq!(destroyed_ids, vec![13, 7]);
}

#[test]
fn two_bombs_chain_once_each_and_retain_dead_source_coordinates() {
    let cat = fixture_catalog();
    let pos = Position {
        board: Some(vec![
            PositionTile::pawn(1, 0, Player::P1, 1),
            PositionTile::card(1, 1, Player::P2, 41), // Bomb 1
            PositionTile::card(1, 2, Player::P2, 41), // Bomb 2
            PositionTile::card(0, 4, Player::P2, 35), // Tonberry King
        ]),
        hands: [vec![20], vec![]], // Archdragon kills Bomb 1 -> chains Bomb 2 & Archdragon
        ..Position::default()
    };
    let mut game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, &cat).unwrap();
    play_with_catalog(&mut game, Player::P1, 0, 1, 0, &cat).unwrap();

    assert!(game.board[1][0].card.is_none());
    assert!(game.board[1][1].card.is_none());
    assert!(game.board[1][2].card.is_none());
    assert_eq!(game.board[0][4].card.as_ref().unwrap().power, 5);
    assert_eq!(
        game.events
            .iter()
            .filter(|e| e.kind == EventType::CardDestroyed && e.card_id == Some(41))
            .count(),
        2
    );
}

#[test]
fn lethal_first_enfeebled_is_skipped_while_dead_on_play_still_executes() {
    let cat = fixture_catalog();

    // 1. Reapertail killed immediately by Archdragon: FirstEnfeebled must NOT fire after death.
    let pos1 = Position {
        turn: Some(Player::P2),
        board: Some(vec![
            PositionTile::card(2, 2, Player::P1, 61), // Reapertail (pwr 3, firstEnfeebled -> -2 at (0,3)/(1,3))
            PositionTile::card(0, 3, Player::P2, 11), // Elphadunk (pwr 4)
            PositionTile::pawn(2, 3, Player::P2, 1),
        ]),
        hands: [vec![], vec![20]], // P2 Archdragon hits (2,2) for -3 (lethal)
        ..Position::default()
    };
    let mut g1 = create_position_with_catalog(&pos1, RulesVersion::TurnDrawV1, &cat).unwrap();
    play_with_catalog(&mut g1, Player::P2, 0, 2, 3, &cat).unwrap();
    assert!(g1.board[2][2].card.is_none());
    assert_eq!(g1.board[0][3].card.as_ref().unwrap().power, 4);

    // 2. Mandragora entering Mindflayer -1 aura dies immediately, but OnPlay still adds token 1010!
    let pos2 = Position {
        board: Some(vec![
            PositionTile::card(1, 0, Player::P1, 27), // Mindflayer (-1 aura on (0,0))
            PositionTile::pawn(0, 0, Player::P1, 1),
        ]),
        hands: [vec![10], vec![]], // Mandragora (pwr 1, onPlay -> add 1010)
        ..Position::default()
    };
    let mut g2 = create_position_with_catalog(&pos2, RulesVersion::TurnDrawV1, &cat).unwrap();
    play_with_catalog(&mut g2, Player::P1, 0, 0, 0, &cat).unwrap();
    assert!(g2.board[0][0].card.is_none());
    assert_eq!(g2.hands[0], vec![1010]);
}

#[test]
fn dynamic_growth_excluded_from_status_power_and_cloud_threshold_fires_once() {
    let cat = fixture_catalog();

    // Dynamic isolation: Chocobo & Moogle grows from Levrikon(+1), remains Neutral, doesn't feed Ifrit.
    let dyn_pos = Position {
        board: Some(vec![
            PositionTile::card(0, 0, Player::P1, 7).with_permanent_delta(1),
            PositionTile::card(1, 1, Player::P1, 107),
            PositionTile::card(2, 4, Player::P1, 95),
        ]),
        hands: [vec![], vec![]],
        ..Position::default()
    };
    let g_dyn = create_position_with_catalog(&dyn_pos, RulesVersion::TurnDrawV1, &cat).unwrap();
    let choco = g_dyn.board[1][1].card.as_ref().unwrap();
    assert_eq!(choco.power, 2);
    assert_eq!(choco.status_power, 1);
    assert_eq!(choco.dynamic_delta, 1);
    assert_eq!(card_status_with_catalog(choco, &cat), CardStatus::Neutral);
    assert!(!choco.enhanced_once);
    assert_eq!(g_dyn.board[2][4].card.as_ref().unwrap().power, 7);

    // Cloud threshold fires exactly once when crossing 7 and never retriggers at 9.
    let cloud_pos = Position {
        board: Some(vec![
            PositionTile::card(1, 2, Player::P1, 86).with_permanent_delta(3), // 6
            PositionTile::card(0, 2, Player::P1, 7),
            PositionTile::pawn(1, 1, Player::P1, 1),
            PositionTile::pawn(2, 2, Player::P1, 1),
        ]),
        hands: [vec![139, 13], vec![]],
        ..Position::default()
    };
    let mut g_cloud =
        create_position_with_catalog(&cloud_pos, RulesVersion::TurnDrawV1, &cat).unwrap();
    play_with_catalog(&mut g_cloud, Player::P1, 0, 1, 1, &cat).unwrap();
    assert_eq!(g_cloud.board[1][2].card.as_ref().unwrap().power, 7);
    assert_eq!(g_cloud.board[0][2].card.as_ref().unwrap().power, 5);
    assert_eq!(
        g_cloud.board[1][2].card.as_ref().unwrap().thresholds,
        vec![0]
    );

    pass_with_catalog(&mut g_cloud, Player::P2, &cat).unwrap();
    play_with_catalog(&mut g_cloud, Player::P1, 0, 2, 2, &cat).unwrap();
    assert_eq!(g_cloud.board[1][2].card.as_ref().unwrap().power, 9);
    assert_eq!(
        g_cloud.board[1][1].card.as_ref().unwrap().permanent_delta,
        2
    );
    assert_eq!(
        g_cloud
            .events
            .iter()
            .filter(|e| e.kind == EventType::ThresholdReached && e.card_id == Some(86))
            .count(),
        1
    );
}

#[test]
fn ultimate_party_animal_and_lane_bonus_scoring_and_legacy_vs_turn_draw() {
    let cat = fixture_catalog();
    let score_pos = Position {
        board: Some(vec![
            PositionTile::card(0, 0, Player::P1, 142), // pwr 1, winnerTakesBoth
            PositionTile::card(0, 4, Player::P2, 7),   // pwr 2 -> P2 wins row 0: 2 + 1 = 3
            PositionTile::card(1, 0, Player::P1, 7),   // pwr 2 -> tied row 1: 0
            PositionTile::card(1, 4, Player::P2, 7),   // pwr 2
            PositionTile::card(2, 0, Player::P1, 88), // pwr 1, laneBonus +5 (lost, never transfers!)
            PositionTile::card(2, 4, Player::P2, 7),  // pwr 2 -> P2 wins row 2: 2 + 1 = 3
        ]),
        hands: [vec![], vec![]],
        ..Position::default()
    };
    let g_score = create_position_with_catalog(&score_pos, RulesVersion::TurnDrawV1, &cat).unwrap();
    let out = outcome_with_catalog(&g_score, &cat);
    assert_eq!(out.rows, [[1, 2], [2, 2], [1, 2]]);
    assert_eq!(out.scores, [0, 6]);
    assert_eq!(out.winner, Some(Player::P2));

    // LegacyM3V1 draws immediately for acting player; TurnDrawV1 draws for opponent on turn handoff.
    let mut g_legacy = create_game_with_catalog(
        [&STARTER_DECK, &STARTER_DECK],
        701,
        Player::P1,
        RulesVersion::LegacyM3V1,
        &cat,
    )
    .unwrap();
    mulligan(&mut g_legacy, Player::P1, &[]).unwrap();
    mulligan(&mut g_legacy, Player::P2, &[]).unwrap();
    let m = legal_moves_with_catalog(&g_legacy, Player::P1, &cat)[0];
    play_with_catalog(&mut g_legacy, Player::P1, m.hand_index, m.row, m.col, &cat).unwrap();
    assert_eq!(g_legacy.hands[0].len(), 5); // played 1, immediately drew 1
    assert_eq!(g_legacy.hands[1].len(), 5); // P2 has not drawn yet

    let mut g_td = create_game_with_catalog(
        [&STARTER_DECK, &STARTER_DECK],
        701,
        Player::P1,
        RulesVersion::TurnDrawV1,
        &cat,
    )
    .unwrap();
    mulligan(&mut g_td, Player::P1, &[]).unwrap();
    mulligan(&mut g_td, Player::P2, &[]).unwrap();
    let m2 = legal_moves_with_catalog(&g_td, Player::P1, &cat)[0];
    play_with_catalog(&mut g_td, Player::P1, m2.hand_index, m2.row, m2.col, &cat).unwrap();
    assert_eq!(g_td.hands[0].len(), 4);
    assert_eq!(g_td.hands[1].len(), 6);
}

// ===========================================================================
// 5. Replay v1/v2, RecordedGame, state_check, ReplayTimeline, Classic JSON
// ===========================================================================

#[test]
fn replay_v1_idempotency_state_check_and_timeline_scrubbing() {
    let cat = fixture_catalog();
    let mut rec = RecordedGame::create_game_with_catalog(
        [&STARTER_DECK, &CHAIN_DECK],
        701,
        Player::P1,
        RulesVersion::TurnDrawV1,
        &cat,
    )
    .unwrap();

    rec.mulligan(Player::P1, &[1, 3]).unwrap();
    rec.mulligan(Player::P2, &[0, 4]).unwrap();

    // Play a full match deterministically by picking the first legal move each turn.
    for _ in 0..80 {
        if rec.game().phase == Phase::Finished {
            break;
        }
        let p = rec.game().turn;
        let moves = legal_moves_with_catalog(rec.game(), p, &cat);
        if let Some(m) = moves.first().copied() {
            rec.play_with_catalog(p, m.hand_index, m.row, m.col, &cat)
                .unwrap();
        } else {
            rec.pass_with_catalog(p, &cat).unwrap();
        }
    }
    assert_eq!(rec.game().phase, Phase::Finished);

    let replay = export_replay(&rec);
    assert_eq!(replay.version, 1);
    checked_replay(&replay, &cat).unwrap();

    // Classic JSON wire format roundtrip
    let classic_json = replay.to_classic_json_string().unwrap();
    let from_classic = Replay::from_classic_json_str(&classic_json).unwrap();
    assert_eq!(from_classic, replay);

    // Replay idempotency & state_check invariance
    let replayed = replay_match_with_catalog(&from_classic, &cat).unwrap();
    assert_eq!(replayed, *rec.game());

    let check_orig = state_check(rec.game());
    assert_eq!(check_orig.len(), 8);
    assert!(check_orig.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(state_check(&replayed), check_orig);

    // Localized history changes must NOT affect state_check, whereas rule state changes MUST.
    let mut log_only = replayed.clone();
    log_only.history.push("extra log".into());
    assert_eq!(state_check(&log_only), check_orig);

    let mut mutated = replayed.clone();
    mutated.passes = 1;
    assert_ne!(state_check(&mutated), check_orig);

    // Timeline scrubbing verifies every frame and event partition.
    let timeline = ReplayTimeline::new(replay.clone(), &cat).unwrap();
    assert_eq!(timeline.len(), replay.commands.len());
    let f0 = timeline.at(0).unwrap();
    assert!(f0.command.is_none());
    assert_eq!(f0.events.len(), 1);
    assert_eq!(f0.events[0].kind, EventType::MatchStarted);

    let f_end = timeline.at(timeline.len()).unwrap();
    assert_eq!(f_end.game, *rec.game());
    assert_eq!(f_end.command, replay.commands.last().cloned());
    assert!(f_end.events.iter().any(|e| e.kind == EventType::MatchEnded));
    assert!(timeline.at(timeline.len() + 1).is_err());
}

#[test]
fn replay_v2_classic_json_gi_nattak_fixture_reproduces_exact_46_to_0() {
    let cat = fixture_catalog();
    // Exact contents of FF7QueensBloodClassic/tests/fixtures/m2-gi-nattak.json
    let classic_v2 = r#"{
      "version": 2,
      "seed": 20261029,
      "decks": [[], []],
      "firstPlayer": 0,
      "position": {
        "seed": 20261029,
        "turn": 0,
        "hands": [[123], []],
        "board": [
          { "row": 0, "col": 1, "owner": 0, "cardId": 7 },
          { "row": 1, "col": 1, "owner": 0, "cardId": 46, "permanentDelta": 14 },
          { "row": 2, "col": 1, "owner": 0, "cardId": 13 }
        ],
        "phase": "playing",
        "passes": 0,
        "decks": [[], []],
        "discard": [[], []]
      },
      "commands": [
        { "type": "play", "player": 0, "handIndex": 0, "row": 1, "col": 1 },
        { "type": "pass", "player": 1 },
        { "type": "pass", "player": 0 }
      ]
    }"#;

    let replay = Replay::from_classic_json_str(classic_v2).unwrap();
    assert_eq!(replay.version, 2);
    assert_eq!(replay.rules_version, RulesVersion::LegacyM3V1);
    checked_replay(&replay, &cat).unwrap();

    let game = replay_match_with_catalog(&replay, &cat).unwrap();
    let out = outcome_with_catalog(&game, &cat);
    assert_eq!(game.phase, Phase::Finished);
    assert_eq!(out.rows, [[22, 0], [3, 0], [21, 0]]);
    assert_eq!(out.scores, [46, 0]);
    assert_eq!(out.winner, Some(Player::P1));
    assert_eq!(game.events.len(), 15);
    assert_eq!(game.discard[0], vec![46]);
}

#[test]
fn replay_v1_classic_json_ui_chain_701_reproduces_exact_0_to_24_and_155_events() {
    let cat = fixture_catalog();
    // Exact 40-command browser-exported match from FF7QueensBloodClassic/tests/fixtures/ui-chain-701.json
    let classic_v1 = r#"{
      "version": 1,
      "seed": 701,
      "decks": [
        [1,1,8,10,10,12,13,20,26,27,35,40,41,43,51],
        [1,1,8,10,10,12,13,20,26,27,35,40,41,43,51]
      ],
      "firstPlayer": 0,
      "commands": [
        {"type":"mulligan","player":0,"indices":[]},
        {"type":"mulligan","player":1,"indices":[]},
        {"type":"play","player":0,"handIndex":0,"row":1,"col":0},
        {"type":"play","player":1,"handIndex":2,"row":0,"col":4},
        {"type":"play","player":0,"handIndex":5,"row":1,"col":0},
        {"type":"play","player":1,"handIndex":5,"row":1,"col":4},
        {"type":"play","player":0,"handIndex":0,"row":0,"col":0},
        {"type":"play","player":1,"handIndex":2,"row":1,"col":3},
        {"type":"play","player":0,"handIndex":0,"row":0,"col":1},
        {"type":"play","player":1,"handIndex":2,"row":1,"col":2},
        {"type":"play","player":0,"handIndex":0,"row":2,"col":0},
        {"type":"play","player":1,"handIndex":3,"row":1,"col":1},
        {"type":"pass","player":0},
        {"type":"play","player":1,"handIndex":0,"row":1,"col":1},
        {"type":"pass","player":0},
        {"type":"play","player":1,"handIndex":2,"row":1,"col":0},
        {"type":"pass","player":0},
        {"type":"play","player":1,"handIndex":3,"row":2,"col":0},
        {"type":"pass","player":0},
        {"type":"play","player":1,"handIndex":5,"row":0,"col":0},
        {"type":"pass","player":0},
        {"type":"play","player":1,"handIndex":3,"row":0,"col":1},
        {"type":"pass","player":0},
        {"type":"play","player":1,"handIndex":5,"row":0,"col":2},
        {"type":"pass","player":0},
        {"type":"play","player":1,"handIndex":3,"row":0,"col":3},
        {"type":"pass","player":0},
        {"type":"play","player":1,"handIndex":0,"row":1,"col":1},
        {"type":"pass","player":0},
        {"type":"play","player":1,"handIndex":2,"row":2,"col":4},
        {"type":"pass","player":0},
        {"type":"play","player":1,"handIndex":1,"row":1,"col":3},
        {"type":"pass","player":0},
        {"type":"play","player":1,"handIndex":0,"row":2,"col":3},
        {"type":"pass","player":0},
        {"type":"play","player":1,"handIndex":0,"row":1,"col":3},
        {"type":"pass","player":0},
        {"type":"play","player":1,"handIndex":0,"row":0,"col":4},
        {"type":"pass","player":0},
        {"type":"pass","player":1}
      ]
    }"#;

    let replay = Replay::from_classic_json_str(classic_v1).unwrap();
    assert_eq!(replay.version, 1);
    assert_eq!(replay.commands.len(), 40);
    assert_eq!(replay.rules_version, RulesVersion::LegacyM3V1);

    let game = replay_match_with_catalog(&replay, &cat).unwrap();
    assert_eq!(game.phase, Phase::Finished);
    assert_eq!(game.events.len(), 155);
    let out = outcome_with_catalog(&game, &cat);
    assert_eq!(out.rows, [[0, 9], [0, 12], [0, 3]]);
    assert_eq!(out.scores, [0, 24]);
    assert_eq!(out.winner, Some(Player::P2));
    assert_eq!([game.hands[0].len(), game.hands[1].len()], [6, 0]);
    assert_eq!([game.decks[0].len(), game.decks[1].len()], [5, 0]);
    assert!(
        game.events
            .iter()
            .any(|e| e.kind == EventType::CardReplaced)
    );
    assert!(
        game.events
            .iter()
            .any(|e| e.kind == EventType::CardDestroyed)
    );
}

#[test]
fn checked_replay_rejects_bad_version_oversize_and_unfinished_timeline() {
    let cat = fixture_catalog();
    let rec = RecordedGame::create_game_with_catalog(
        [&STARTER_DECK, &STARTER_DECK],
        7,
        Player::P1,
        RulesVersion::TurnDrawV1,
        &cat,
    )
    .unwrap();
    let live_replay = export_replay(&rec);

    // Live (unfinished) replay rejected by ReplayTimeline::new
    assert!(ReplayTimeline::new(live_replay.clone(), &cat).is_err());

    // Unsupported version
    let mut bad_ver = live_replay.clone();
    bad_ver.version = 99;
    assert_eq!(
        checked_replay(&bad_ver, &cat),
        Err(EngineError::UnsupportedReplayVersion(99))
    );
    assert_eq!(
        replay_match_with_catalog(&bad_ver, &cat),
        Err(EngineError::UnsupportedReplayVersion(99))
    );

    // Too many commands
    let mut huge = live_replay.clone();
    huge.commands = vec![Command::Pass { player: Player::P1 }; MAX_REPLAY_COMMANDS + 1];
    assert!(matches!(
        checked_replay(&huge, &cat),
        Err(EngineError::InvalidReplay(_))
    ));

    // Out-of-bounds play coordinates
    let mut bad_coord = live_replay;
    bad_coord.commands.push(Command::Play {
        player: Player::P1,
        hand_index: 0,
        row: 9,
        col: 0,
    });
    assert!(matches!(
        checked_replay(&bad_coord, &cat),
        Err(EngineError::InvalidReplay(_))
    ));
}

// ===========================================================================
// 6. QBC1- Share Code Interoperability, Deck Curve Analysis & Token Graph
// ===========================================================================

#[test]
fn qbc1_matches_ff7qbc_golden_codes_and_order_case_whitespace_invariance() {
    let cat = fixture_catalog();

    // Exact golden codes verified against FF7QueensBloodClassic/src/deck-code.ts
    assert_eq!(
        encode_deck_code(&STARTER_DECK).unwrap(),
        "QBC1-0101040507070808090B0B0C0D0E0I-74"
    );
    assert_eq!(
        encode_deck_code(&CHAIN_DECK).unwrap(),
        "QBC1-0101080A0A0C0D0K0Q0R0Z1415171F-SY"
    );
    assert_eq!(
        encode_deck_code(&SUMMON_DECK).unwrap(),
        "QBC1-010108080A0A0D0D0K0V141C1N2O2Q-12"
    );

    for deck in [&STARTER_DECK, &CHAIN_DECK, &SUMMON_DECK] {
        let code = encode_deck_code_with_catalog(deck, &cat).unwrap();
        assert_eq!(code.len(), DECK_CODE_LEN);

        // Reversed deck encodes identically (canonical sorted encoding).
        let mut rev = deck.to_vec();
        rev.reverse();
        assert_eq!(encode_deck_code(&rev).unwrap(), code);

        // Whitespace and lowercase tolerant decoding.
        let messy = format!("  \n\t{} \r\n ", code.to_lowercase());
        let decoded = decode_deck_code_with_catalog(&messy, &cat).unwrap();
        let mut expected = deck.to_vec();
        expected.sort_unstable();
        assert_eq!(decoded, expected);
    }
}

#[test]
fn qbc1_rejects_tampering_bad_prefix_format_and_illegal_compositions() {
    let valid = encode_deck_code(&STARTER_DECK).unwrap();

    // Tampered checksum
    let last = valid.chars().last().unwrap();
    let flipped_last = if last == '0' { '1' } else { '0' };
    let bad_checksum = format!("{}{}", &valid[..valid.len() - 1], flipped_last);
    assert_eq!(
        decode_deck_code(&bad_checksum),
        Err(DeckCodeError::ChecksumMismatch)
    );

    // Tampered payload
    let mut chars: Vec<char> = valid.chars().collect();
    chars[10] = if chars[10] == 'A' { 'B' } else { 'A' };
    let bad_body: String = chars.into_iter().collect();
    assert_eq!(
        decode_deck_code(&bad_body),
        Err(DeckCodeError::ChecksumMismatch)
    );

    // Structural rejections
    assert_eq!(decode_deck_code(""), Err(DeckCodeError::Empty));
    assert_eq!(decode_deck_code("   \t\n "), Err(DeckCodeError::Empty));
    assert_eq!(
        decode_deck_code(&format!("BAD1-{}", &valid[5..])),
        Err(DeckCodeError::InvalidPrefix)
    );
    assert_eq!(
        decode_deck_code("QBC1-SHORT-00"),
        Err(DeckCodeError::InvalidFormat)
    );

    // Illegal deck encodings
    assert_eq!(
        encode_deck_code(&[1, 2, 3]),
        Err(DeckCodeError::WrongDeckSize)
    );
    let mut with_token = STARTER_DECK;
    with_token[0] = 1010;
    assert_eq!(
        encode_deck_code(&with_token),
        Err(DeckCodeError::OutOfNumberedRange(1010))
    );
    let mut dup_leg = STARTER_DECK;
    dup_leg[0] = 96;
    dup_leg[1] = 96;
    assert!(matches!(
        encode_deck_code(&dup_leg),
        Err(DeckCodeError::InvalidDeck(_))
    ));
    let mut triple_std = STARTER_DECK;
    triple_std[2] = 1;
    assert!(matches!(
        encode_deck_code(&triple_std),
        Err(DeckCodeError::InvalidDeck(_))
    ));
}

#[test]
fn deck_curve_analysis_and_token_dependency_graphs_match_ff7qbc() {
    let cat = fixture_catalog();

    let empty = analyze_deck_curve_with_catalog(&[], &cat);
    assert_eq!(empty.total, 0);
    assert_eq!(empty.avg_power, 0.0);

    let starter = analyze_deck_curve_with_catalog(&STARTER_DECK, &cat);
    assert_eq!(starter.total, 15);
    assert_eq!(
        starter.ranks,
        RankCurve {
            rank1: 10,
            rank2: 5,
            rank3: 0,
            replace: 0
        }
    );
    assert_eq!(
        starter.rarities,
        RarityBreakdown {
            standard: 15,
            legendary: 0
        }
    );
    assert_eq!(starter.mechanics.enhance, 3); // #9 Mu, #12 Cactuar, #13 Crystalline Crab
    assert_eq!(starter.mechanics.enfeeble, 0);
    assert_eq!(starter.mechanics.destroy, 0);
    assert_eq!(starter.mechanics.spawn, 0);
    assert_eq!(starter.mechanics.replace, 0);

    let chain = analyze_deck_curve_with_catalog(&CHAIN_DECK, &cat);
    assert_eq!(chain.ranks.replace, 1);
    assert_eq!(chain.mechanics.replace, 1);
    assert!(chain.mechanics.destroy >= 4);
    assert!(chain.mechanics.enfeeble >= 4);
    assert_eq!(chain.mechanics.spawn, 3);

    let summon = analyze_deck_curve_with_catalog(&SUMMON_DECK, &cat);
    assert_eq!(
        summon.rarities,
        RarityBreakdown {
            standard: 13,
            legendary: 2
        }
    );
    assert_eq!(summon.mechanics.spawn, 4);

    // Multi-generation token chain: #56 Grangalan -> 1056 Grangalan Junior -> 2056 Baby Grangalan
    assert_eq!(
        derived_tokens_for_card_with_catalog(56, &cat),
        vec![1056, 2056]
    );
    assert_eq!(derived_tokens_for_card_with_catalog(1056, &cat), vec![2056]);
    assert_eq!(
        derived_tokens_for_card_with_catalog(2056, &cat),
        Vec::<CardId>::new()
    );
    assert_eq!(parent_cards_for_token_with_catalog(1056, &cat), vec![56]);
    assert_eq!(
        parent_cards_for_token_with_catalog(2056, &cat),
        vec![56, 1056]
    );

    // Board-spawn token family: #96 Shiva -> [1961, 1962, 1963]
    assert_eq!(
        derived_tokens_for_card_with_catalog(96, &cat),
        vec![1961, 1962, 1963]
    );
    assert_eq!(parent_cards_for_token_with_catalog(1963, &cat), vec![96]);
    assert_eq!(
        derived_tokens_for_card_with_catalog(1, &cat),
        Vec::<CardId>::new()
    );
}

#[test]
fn real_exported_166_card_catalog_loads_and_validates_if_present() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let data_path = manifest_dir.join("../../assets/data/cards.v1.json");
    if !data_path.exists() {
        return;
    }
    let raw = std::fs::read_to_string(&data_path).expect("read cards.v1.json");
    let mut cat = CardCatalog::from_json_str(&raw).expect("parse real 166-card cards.v1.json");
    cat.validate_full_166().expect("validate all 166 cards");
    assert_eq!(cat.len(), 166);
    assert_eq!(cat.presets().len(), 8);

    let zh_path = manifest_dir.join("../../assets/i18n/cards.zh-CN.json");
    if zh_path.exists() {
        let zh_raw = std::fs::read_to_string(&zh_path).expect("read cards.zh-CN.json");
        cat.apply_zh_names_json(&zh_raw)
            .expect("apply zh-CN card names");
        let card1 = cat.get(1).unwrap();
        assert!(!card1.name_zh.is_empty());
        assert_ne!(card1.name_zh, card1.name);
    }

    // All 8 official presets must pass deck validation, create_game, and QBC1 roundtrip!
    for preset in cat.presets() {
        let game = create_game_with_catalog(
            [&preset.cards, &preset.cards],
            701,
            Player::P1,
            RulesVersion::TurnDrawV1,
            &cat,
        )
        .expect("preset deck must be legal");
        assert_eq!(game.phase, Phase::Mulligan);

        let code =
            encode_deck_code_with_catalog(&preset.cards, &cat).expect("preset must encode to QBC1");
        let decoded =
            decode_deck_code_with_catalog(&code, &cat).expect("preset QBC1 must decode cleanly");
        let mut expected = preset.cards.clone();
        expected.sort_unstable();
        assert_eq!(decoded, expected);
    }

    // Every single one of the 21 tokens must have at least one discoverable parent card!
    for token in cat.token_cards() {
        assert!(
            !parent_cards_for_token_with_catalog(token.id, &cat).is_empty(),
            "token #{} ({}) has no discoverable parent",
            token.id,
            token.name
        );
    }
}

// ===========================================================================
// 7. Embedded 166-Card Default Catalog & Bilingual AST i18n Tests (W2-A1)
// ===========================================================================

#[test]
fn embedded_catalog_contains_all_166_cards_presets_and_powers_default_apis() {
    let cat = CardCatalog::embedded();
    cat.validate_full_166().unwrap();
    assert_eq!(cat.len(), FULL_CATALOG_COUNT);
    assert_eq!(cat.playable_ids().len(), FULL_NUMBERED_COUNT);
    assert_eq!(cat.token_ids().len(), FULL_TOKEN_COUNT);
    assert_eq!(cat.presets().len(), 8);

    // Contract 3 default APIs now see all 166 cards while keeping sample helpers compatible.
    assert_eq!(sample_cards().len(), SAMPLE_CARD_IDS.len());
    assert_eq!(all_sample_cards().len(), 11);
    assert_eq!(CardCatalog::sample_default().len(), 11);
    for id in 1..=145_u16 {
        assert!(card_by_id(id).is_some(), "missing numbered card #{id}");
    }
    assert!(card_by_id(3134).is_some());
    assert!(card_by_id(0).is_none());
    assert!(card_by_id(9999).is_none());

    // Default create_game (without explicit catalog) supports all 8 official presets!
    for preset in cat.presets() {
        let g = create_game(
            [&preset.cards, &preset.cards],
            701,
            Player::P1,
            RulesVersion::TurnDrawV1,
        )
        .unwrap();
        assert_eq!(g.phase, Phase::Mulligan);
        assert_eq!(g.hands[0].len(), 5);
        assert_eq!(g.decks[0].len(), 10);
    }

    // Default token graph helpers work across full 166-card catalog.
    assert_eq!(derived_tokens_for_card(56), vec![1056, 2056]);
    assert_eq!(parent_cards_for_token(2056), vec![56, 1056]);
    assert_eq!(parent_cards_for_token(3134), vec![134]);
}

#[test]
fn i18n_localized_card_names_and_locale_helpers() {
    let cat = CardCatalog::embedded();

    assert_eq!(Locale::default(), Locale::ZhCn);
    assert_eq!(Locale::ZhCn.code(), "zh-CN");
    assert_eq!(Locale::ZhTw.code(), "zh-TW");
    assert_eq!(Locale::En.code(), "en");
    assert_eq!(Locale::Ja.code(), "ja");
    assert_eq!(Locale::ZhCn.toggle(), Locale::ZhTw);
    assert_eq!(Locale::ZhTw.toggle(), Locale::En);
    assert_eq!(Locale::En.toggle(), Locale::Ja);
    assert_eq!(Locale::Ja.toggle(), Locale::ZhCn);
    assert_eq!(Locale::from_tag("en-US"), Locale::En);
    assert_eq!(Locale::from_tag("EN"), Locale::En);
    assert_eq!(Locale::from_tag("zh-CN"), Locale::ZhCn);
    assert_eq!(Locale::from_tag("zh-TW"), Locale::ZhTw);
    assert_eq!(Locale::from_tag("ja-JP"), Locale::Ja);
    assert_eq!(Locale::from_tag("fr-FR"), Locale::ZhCn);

    assert_eq!(localized_card_name(cat, 1, Locale::ZhCn), "警备兵");
    assert_eq!(localized_card_name(cat, 1, Locale::En), "Security Officer");
    assert_eq!(localized_card_name(cat, 86, Locale::ZhCn), "克劳德");
    assert_eq!(localized_card_name(cat, 86, Locale::En), "Cloud");
    assert_eq!(localized_card_name(cat, 145, Locale::ZhCn), "黑红女王");
    assert_eq!(
        localized_card_name(cat, 145, Locale::En),
        "Shadowblood Queen"
    );
    assert_eq!(localized_card_name(cat, 1961, Locale::ZhCn), "钻石星尘 2");
    assert_eq!(localized_card_name(cat, 1961, Locale::En), "Diamond Dust 2");
    assert_eq!(
        localized_card_name(cat, 3134, Locale::ZhCn),
        "乔尼拉拉队 III"
    );
    assert_eq!(
        localized_card_name(cat, 3134, Locale::En),
        "Hype Johnnys III"
    );
    assert_eq!(localized_card_name(cat, 9999, Locale::ZhCn), "#9999");
    assert_eq!(localized_card_name(cat, 9999, Locale::En), "#9999");

    for card in cat.all_cards() {
        assert!(!card.name.is_empty(), "empty en name on #{}", card.id);
        assert!(!card.name_zh.is_empty(), "empty zh name on #{}", card.id);
        assert!(
            !card.description_zh.is_empty(),
            "empty description_zh on #{}",
            card.id
        );
        assert!(
            !card.description_en.is_empty(),
            "empty description_en on #{}",
            card.id
        );
    }
}

#[test]
fn i18n_describe_abilities_covers_every_ast_primitive_and_all_166_cards() {
    let cat = CardCatalog::embedded();

    // 1. Vanilla normal card (#1 Security Officer)
    let c1 = cat.get(1).unwrap();
    assert_eq!(
        describe_abilities(c1, cat, Locale::ZhCn),
        vec!["无特殊能力"]
    );
    assert_eq!(
        describe_abilities(c1, cat, Locale::En),
        vec!["No special ability"]
    );

    // 2. Unconditional aura (#12 Cactuar)
    let c12 = cat.get(12).unwrap();
    assert_eq!(
        describe_abilities(c12, cat, Locale::ZhCn),
        vec!["在场期间：效果格内的友方卡力量 +3"]
    );
    assert_eq!(
        describe_abilities(c12, cat, Locale::En),
        vec!["While in play: Power +3 for allied cards in range"]
    );

    // 3. Conditional aura (#66 Two Face)
    let c66 = cat.get(66).unwrap();
    assert_eq!(
        describe_abilities(c66, cat, Locale::ZhCn),
        vec![
            "自身处于强化状态时：效果格内的双方卡力量 +4",
            "自身处于弱化状态时：效果格内的双方卡力量 -4",
        ]
    );
    assert_eq!(
        describe_abilities(c66, cat, Locale::En),
        vec![
            "While this card is Enhanced: Power +4 for allied and enemy cards in range",
            "While this card is Enfeebled: Power -4 for allied and enemy cards in range",
        ]
    );

    // 4. Dynamic scaler (#145 Shadowblood Queen & #75 Adjudicator dual dynamic)
    let c145 = cat.get(145).unwrap();
    assert_eq!(
        describe_abilities(c145, cat, Locale::ZhCn),
        vec!["每有一张其他处于弱化状态的双方卡，自身力量 +3"]
    );
    assert_eq!(
        describe_abilities(c145, cat, Locale::En),
        vec!["This card's power +3 for each other Enfeebled card among the allied and enemy cards"]
    );
    assert_eq!(
        describe_abilities(cat.get(75).unwrap(), cat, Locale::ZhCn).len(),
        2
    );

    // 5. Threshold (#86 Cloud)
    let c86 = cat.get(86).unwrap();
    assert_eq!(
        describe_abilities(c86, cat, Locale::ZhCn),
        vec!["力量首次达到 7 时：效果格内的友方卡力量 +2"]
    );
    assert_eq!(
        describe_abilities(c86, cat, Locale::En),
        vec!["The first time power reaches 7: Power +2 for allied cards in range"]
    );

    // 6. Global watched trigger (#35 Tonberry King)
    let c35 = cat.get(35).unwrap();
    assert_eq!(
        describe_abilities(c35, cat, Locale::ZhCn),
        vec!["其他卡被摧毁时（监听：友方）：自身力量 +2"]
    );
    assert_eq!(
        describe_abilities(c35, cat, Locale::En),
        vec!["When another card is destroyed (cards: allied): This card's power +2"]
    );

    // 7. Destroy action (#143 Sephiroth)
    let c143 = cat.get(143).unwrap();
    assert_eq!(
        describe_abilities(c143, cat, Locale::ZhCn),
        vec!["入场时：摧毁效果格内的敌方卡"]
    );
    assert_eq!(
        describe_abilities(c143, cat, Locale::En),
        vec!["On play: Destroy enemy cards in range"]
    );

    // 8. Multi-token addToHand (#110 Moogle Trio)
    let c110 = cat.get(110).unwrap();
    assert_eq!(
        describe_abilities(c110, cat, Locale::ZhCn),
        vec!["入场时：将以下卡牌加入手牌：莫古利团2号、莫古利团3号"]
    );
    assert_eq!(
        describe_abilities(c110, cat, Locale::En),
        vec!["On play: Add to your hand: Moogle Mage, Moogle Bard"]
    );

    // 9. Spawn by rank (#96 Shiva)
    let c96 = cat.get(96).unwrap();
    assert_eq!(
        describe_abilities(c96, cat, Locale::ZhCn),
        vec![
            "入场时：在己方空棋子格按等级生成：棋子等级 1：钻石星尘 2、棋子等级 2：钻石星尘 4、棋子等级 3：钻石星尘 6"
        ]
    );
    assert_eq!(
        describe_abilities(c96, cat, Locale::En),
        vec![
            "On play: Generate on empty allied spaces by rank: Rank 1: Diamond Dust 2, Rank 2: Diamond Dust 4, Rank 3: Diamond Dust 6"
        ]
    );

    // 10. Replaced power amount (#59 Griffon & #67 Gi Specter negative factor)
    let c59 = cat.get(59).unwrap();
    assert_eq!(
        describe_abilities(c59, cat, Locale::ZhCn),
        vec!["入场时：效果格内的友方卡力量 被替换卡的力量 × 1"]
    );
    let c67 = cat.get(67).unwrap();
    assert_eq!(
        describe_abilities(c67, cat, Locale::En),
        vec!["On play: Power replaced card's power × -1 for allied and enemy cards in range"]
    );

    // 11. Static modifiers: pawn_boost (#98 Titan), lane_bonus (#53 Maloceros), score_policy (#142)
    assert_eq!(
        describe_abilities(cat.get(98).unwrap(), cat, Locale::ZhCn),
        vec!["占格时，棋子等级增加 2（上限 3）"]
    );
    assert_eq!(
        describe_abilities(cat.get(53).unwrap(), cat, Locale::En),
        vec!["Gain 10 bonus points if you win this lane"]
    );
    assert_eq!(
        describe_abilities(cat.get(142).unwrap(), cat, Locale::ZhCn),
        vec!["此卡在场时，每行败者的力量也计入该行赢家的得分"]
    );

    // 12. Pure replacement (#51 Insectoid Chimera) and vanilla auto-spawn token (1961)
    let c51 = cat.get(51).unwrap();
    assert!(describe_abilities(c51, cat, Locale::ZhCn).is_empty());
    assert!(describe_abilities(c51, cat, Locale::En).is_empty());
    assert_eq!(
        describe_card_summary(c51, cat, Locale::ZhCn),
        "替换并摧毁一张己方卡牌，占据其位置。"
    );
    let t1961 = cat.get(1961).unwrap();
    assert!(describe_abilities(t1961, cat, Locale::ZhCn).is_empty());
    assert_eq!(
        localized_placement_help(t1961, Locale::En),
        "Generated token. An ability places it directly on the board."
    );

    // 13. Smoke-check all 166 embedded cards in both locales for clean non-empty output.
    for card in cat.all_cards() {
        for locale in [Locale::ZhCn, Locale::En] {
            let summary = describe_card_summary(card, cat, locale);
            assert!(
                !summary.is_empty(),
                "empty summary for #{} ({:?})",
                card.id,
                locale
            );
            assert!(
                !summary.contains('⟦') && !summary.contains('⟧') && !summary.contains("{0}"),
                "unresolved template slot in #{} ({:?}): {summary}",
                card.id,
                locale
            );
        }
    }
}

// ===========================================================================
// 8. Card Carnival PuzzleSession, Memoized DFS Solver & QBP1 Share Codes (W3-A1)
// ===========================================================================

fn sample_custom_puzzle_spec() -> CustomPuzzleSpec {
    CustomPuzzleSpec {
        title: "一击必杀残局".into(),
        hand: vec![20, 14, 1010],
        board: vec![
            CustomBoardTile::pawn(1, 1, Player::P1, 1),
            CustomBoardTile::pawn(2, 0, Player::P1, 2),
            CustomBoardTile::card(1, 2, Player::P2, 1),
            CustomBoardTile::card(0, 4, Player::P2, 7),
        ],
    }
}

#[test]
fn qbp1_matches_ff7qbc_golden_codes_unicode_and_whitespace_tolerance() {
    let spec = sample_custom_puzzle_spec();
    let code = encode_puzzle_code(&spec).unwrap();
    // Exact golden QBP1 share code verified against FF7QueensBloodClassic/src/puzzle-code.ts
    assert_eq!(
        code,
        "QBP1-049E9E40SM3RNPDVGNJ9R076LQ5UBCC00C01800E0FP08D000T33E001H8-0G"
    );

    let decoded = decode_puzzle_code(&code).unwrap();
    let mut expected_board = spec.board.clone();
    expected_board.sort_by_key(|t| t.row * COLS + t.col);
    assert_eq!(decoded.spec.title, "一击必杀残局");
    assert_eq!(decoded.spec.hand, vec![20, 14, 1010]);
    assert_eq!(decoded.spec.board, expected_board);
    assert_eq!(decoded.puzzle.id, "cc-custom");
    assert_eq!(
        decoded.puzzle.english_title.as_deref(),
        Some("一击必杀残局")
    );

    // Lowercase + spaces/newlines decode identically.
    let messy = format!(
        "  {} \n\t {}  ",
        code[..10].to_lowercase(),
        code[10..].to_lowercase()
    );
    assert_eq!(decode_puzzle_code(&messy).unwrap(), decoded);

    // Decoded puzzle mounts directly into PuzzleSession.
    let session = PuzzleSession::new(&decoded.puzzle).unwrap();
    assert_eq!(session.snapshot().hand, vec![20, 14, 1010]);
    assert!(!session.moves().is_empty());

    // Blank title defaults to "Custom Puzzle" with exact JS golden code.
    let blank_spec = CustomPuzzleSpec {
        title: "   ".into(),
        hand: vec![1],
        board: vec![CustomBoardTile::pawn(0, 0, Player::P1, 1)],
    };
    let blank_code = encode_puzzle_code(&blank_spec).unwrap();
    assert_eq!(blank_code, "QBP1-046K6TBJEHNMQ82GELT7KR35040020A0-55");
    assert_eq!(
        decode_puzzle_code(&blank_code).unwrap().spec.title,
        DEFAULT_CUSTOM_PUZZLE_TITLE
    );
}

#[test]
fn qbp1_rejects_tampering_bad_prefix_format_and_invalid_specs() {
    let valid = encode_puzzle_code(&sample_custom_puzzle_spec()).unwrap();

    // Tampered payload char -> checksum mismatch.
    let mut chars: Vec<char> = valid.chars().collect();
    chars[6] = if chars[6] == 'A' { 'B' } else { 'A' };
    let tampered: String = chars.into_iter().collect();
    assert_eq!(
        decode_puzzle_code(&tampered),
        Err(PuzzleCodeError::ChecksumMismatch)
    );

    // Tampered checksum char -> checksum mismatch.
    let last = valid.chars().last().unwrap();
    let bad_csum = format!(
        "{}{}",
        &valid[..valid.len() - 1],
        if last == '0' { '1' } else { '0' }
    );
    assert_eq!(
        decode_puzzle_code(&bad_csum),
        Err(PuzzleCodeError::ChecksumMismatch)
    );

    // Empty, wrong prefix, invalid Base32Hex char ('Z' outside 0-9A-V).
    assert_eq!(decode_puzzle_code(""), Err(PuzzleCodeError::Empty));
    assert_eq!(decode_puzzle_code(" \n\t "), Err(PuzzleCodeError::Empty));
    assert_eq!(
        decode_puzzle_code("QBC1-010101010101010101010101010101-AA"),
        Err(PuzzleCodeError::InvalidPrefix)
    );
    assert_eq!(
        decode_puzzle_code("QBP1-ZZZZ-00"),
        Err(PuzzleCodeError::InvalidFormat)
    );

    // Invalid spec rejections on encode.
    let base = sample_custom_puzzle_spec();
    assert!(matches!(
        encode_puzzle_code(&CustomPuzzleSpec {
            title: "a".repeat(29),
            ..base.clone()
        }),
        Err(PuzzleCodeError::InvalidSpec(_))
    ));
    assert!(matches!(
        encode_puzzle_code(&CustomPuzzleSpec {
            hand: vec![],
            ..base.clone()
        }),
        Err(PuzzleCodeError::InvalidSpec(_))
    ));
    assert!(matches!(
        encode_puzzle_code(&CustomPuzzleSpec {
            hand: vec![1; 8],
            ..base.clone()
        }),
        Err(PuzzleCodeError::InvalidSpec(_))
    ));
    assert!(matches!(
        encode_puzzle_code(&CustomPuzzleSpec {
            hand: vec![9999],
            ..base.clone()
        }),
        Err(PuzzleCodeError::InvalidSpec(_))
    ));
    assert!(matches!(
        encode_puzzle_code(&CustomPuzzleSpec {
            title: "Bad Coords".into(),
            hand: vec![1],
            board: vec![CustomBoardTile::pawn(3, 0, Player::P1, 1)],
        }),
        Err(PuzzleCodeError::InvalidSpec(_))
    ));
    assert!(matches!(
        encode_puzzle_code(&CustomPuzzleSpec {
            title: "Duplicate".into(),
            hand: vec![1],
            board: vec![
                CustomBoardTile::pawn(0, 0, Player::P1, 1),
                CustomBoardTile::card(0, 0, Player::P2, 1),
            ],
        }),
        Err(PuzzleCodeError::InvalidSpec(_))
    ));
    assert!(matches!(
        encode_puzzle_code(&CustomPuzzleSpec {
            title: "Both Pawns And Card".into(),
            hand: vec![1],
            board: vec![CustomBoardTile {
                row: 0,
                col: 0,
                owner: Player::P1,
                pawns: Some(1),
                card_id: Some(1),
            }],
        }),
        Err(PuzzleCodeError::InvalidSpec(_))
    ));
    let full_enemy: Vec<CustomBoardTile> = (0..15)
        .map(|i| CustomBoardTile::card(i / COLS, i % COLS, Player::P2, 1))
        .collect();
    assert!(matches!(
        encode_puzzle_code(&CustomPuzzleSpec {
            title: "All Enemy Full".into(),
            hand: vec![51],
            board: full_enemy,
        }),
        Err(PuzzleCodeError::InvalidSpec(_))
    ));
}

#[test]
fn puzzle_session_handles_json_play_auto_pass_retry_draw_and_atomic_rollback() {
    // 1. Classic camelCase JSON deserialization of cc-three-card-stud + verified winning route.
    let stud_json = r#"{
      "id": "cc-three-card-stud",
      "englishTitle": "Three-Card Stud",
      "originalRewardCardId": 23,
      "revision": 1,
      "chapter": 6,
      "category": "easy",
      "titleKey": "puzzle.cc-three-card-stud.title",
      "rulesVersion": "qb-classic-turn-draw-v1",
      "actionMode": "fixed-hand-solo",
      "winCondition": "score-win",
      "initial": {
        "seed": 1,
        "hands": [[15, 23, 14], []],
        "board": [
          {"row": 0, "col": 0, "owner": 0, "pawns": 1},
          {"row": 0, "col": 2, "owner": 0, "pawns": 1},
          {"row": 2, "col": 2, "owner": 0, "pawns": 1},
          {"row": 0, "col": 4, "owner": 1, "cardId": 1},
          {"row": 1, "col": 4, "owner": 1, "cardId": 7},
          {"row": 2, "col": 4, "owner": 1, "cardId": 16}
        ]
      }
    }"#;
    let stud = PuzzleDefinition::from_json_str(stud_json).unwrap();
    let mut session = PuzzleSession::new(&stud).unwrap();
    let start = session.snapshot();
    let initial_moves = session.moves();

    // Early finish before any move loses 0:7 (Failed).
    let mut early = PuzzleSession::new(&stud).unwrap();
    let failed = early.finish().unwrap();
    assert_eq!(failed.phase, Phase::Finished);
    assert_eq!(failed.result.as_ref().unwrap().status, PuzzleStatus::Failed);
    assert_eq!(failed.result.as_ref().unwrap().score.scores, [0, 7]);

    // Verified route: #23 @ C3 (2,2), #15 @ A1 (0,0), #14 @ B2 (1,1) -> 5:4 Passed!
    for (card_id, row, col) in [(23_u16, 2usize, 2usize), (15, 0, 0), (14, 1, 1)] {
        let mv = session
            .moves()
            .into_iter()
            .find(|m| m.card_id == card_id && m.row == row && m.col == col)
            .expect("expected legal puzzle move");
        let st = session.play(mv).unwrap();
        assert_eq!(st.phase, Phase::Playing);
        assert!(st.events.iter().all(|e| e.stage != EventStage::Turn));
    }
    assert!(session.moves().is_empty());
    let done = session.finish().unwrap();
    assert_eq!(done.phase, Phase::Finished);
    let res = done.result.as_ref().unwrap();
    assert_eq!(res.status, PuzzleStatus::Passed);
    assert_eq!(res.score.scores, [5, 4]);
    assert_eq!(res.score.awards, [[2, 0], [3, 0], [0, 4]]);

    // Replay v2 reconstruction matches finished PuzzleSession exactly.
    let replay = session.debug_replay();
    assert_eq!(replay.version, 2);
    assert_eq!(replay.commands.len(), 3 * 2 + 1);
    let rebuilt = replay_match(&replay).unwrap();
    assert_eq!(rebuilt.phase, Phase::Finished);
    assert_eq!(rebuilt.board, done.board);

    // Retry resets cleanly back to opening snapshot.
    assert_eq!(session.retry(), start);
    assert_eq!(session.moves(), initial_moves);

    // 2. Draw outcome (1 vs 1 in row 0 -> 0:0 Draw).
    let draw_def = PuzzleDefinition::from_json_str(
        r#"{
          "id": "cc-draw-probe",
          "initial": {
            "hands": [[], []],
            "board": [
              {"row": 0, "col": 0, "owner": 0, "cardId": 1},
              {"row": 0, "col": 4, "owner": 1, "cardId": 1}
            ]
          }
        }"#,
    )
    .unwrap();
    let mut draw_session = PuzzleSession::new(&draw_def).unwrap();
    let draw_done = draw_session.finish().unwrap();
    assert_eq!(
        draw_done.result.as_ref().unwrap().status,
        PuzzleStatus::Draw
    );
    assert_eq!(draw_done.result.as_ref().unwrap().score.scores, [0, 0]);
    assert_eq!(
        draw_session.play(PuzzleMove::new(0, 1, 0, 0)),
        Err(PuzzleError::Finished)
    );

    // 3. Atomic rollback on wrong card_id, illegal move, and UNSTABLE_AURA!
    let aura_fail_def = PuzzleDefinition::from_json_str(
        r#"{
          "id": "cc-aura-failure",
          "initial": {
            "hands": [[66], []],
            "board": [
              {"row": 0, "col": 2, "owner": 1, "cardId": 66, "permanentDelta": -1},
              {"row": 2, "col": 2, "owner": 0, "cardId": 13},
              {"row": 1, "col": 2, "owner": 0, "pawns": 2}
            ]
          }
        }"#,
    )
    .unwrap();
    let mut aura_session = PuzzleSession::new(&aura_fail_def).unwrap();
    let before = aura_session.snapshot();
    let mv = aura_session.moves()[0];
    assert!(matches!(
        aura_session.play(PuzzleMove::new(mv.hand_index, 7, mv.row, mv.col)),
        Err(PuzzleError::CardMismatch { .. })
    ));
    assert!(matches!(
        aura_session.play(PuzzleMove::new(mv.hand_index, mv.card_id, mv.row, 5)),
        Err(PuzzleError::Engine(EngineError::IllegalMove))
    ));
    assert_eq!(
        aura_session.play(mv),
        Err(PuzzleError::Engine(EngineError::UnstableAura))
    );
    assert_eq!(aura_session.snapshot(), before);

    // 4. Invalid puzzle definitions rejected cleanly.
    assert!(
        PuzzleDefinition::from_json_str(
            r#"{"id":"bad-id","initial":{"hands":[[],[]],"board":[]}}"#
        )
        .is_err()
    );
    assert!(
        PuzzleDefinition::from_json_str(
            r#"{"id":"cc-bad-deck","initial":{"hands":[[1],[]],"decks":[[1],[]],"board":[]}}"#
        )
        .is_err()
    );
}

#[test]
fn dfs_solver_finds_winning_lines_on_custom_and_carnival_puzzles_and_rejects_unsolvable() {
    let cat = CardCatalog::embedded();

    // 1. Custom Archdragon destroy puzzle is solvable and winning line verifies in PuzzleSession.
    let spec = sample_custom_puzzle_spec();
    let res = verify_custom_puzzle_solvable(&spec, cat, DEFAULT_PUZZLE_SOLVER_MAX_STATES).unwrap();
    assert!(res.solvable);
    assert!(res.explored_states > 0);
    let moves = res.winning_moves.as_ref().unwrap();
    let scores = res.final_scores.unwrap();
    assert!(scores[0] > scores[1]);

    let mut session = PuzzleSession::new(&spec_to_puzzle_definition(&spec).unwrap()).unwrap();
    for &wm in moves {
        session.play(wm.into()).unwrap();
    }
    let fin = session.finish().unwrap();
    assert_eq!(fin.result.as_ref().unwrap().status, PuzzleStatus::Passed);
    assert_eq!(fin.result.as_ref().unwrap().score.scores, scores);

    // 2. Impossible board (#1 Security Officer power 1 vs #114 Mythril Golem power 8) -> unsolvable.
    let impossible = CustomPuzzleSpec {
        title: "Impossible Wall".into(),
        hand: vec![1],
        board: vec![
            CustomBoardTile::pawn(0, 0, Player::P1, 1),
            CustomBoardTile::card(0, 4, Player::P2, 114),
        ],
    };
    let imp_res = verify_custom_puzzle_solvable(&impossible, cat, 4000).unwrap();
    assert!(!imp_res.solvable);
    assert!(imp_res.winning_moves.is_none());
    assert!(imp_res.final_scores.is_none());
    assert!(imp_res.explored_states > 0);

    // Zero budget immediately returns unsolvable with 0 explored states.
    let zero_res = verify_custom_puzzle_solvable(&spec, cat, 0).unwrap();
    assert!(!zero_res.solvable);
    assert_eq!(zero_res.explored_states, 0);

    // 3. Real Card Carnival puzzles (Go for Choco-Broke & Power-Down Practice) solved by DFS!
    let carnival_json = r#"{
      "schema_version": 1,
      "puzzles": [
        {
          "id": "cc-go-for-choco-broke",
          "english_title": "Go for Choco-Broke",
          "chapter": 6,
          "category": "easy",
          "initial": {
            "seed": 1,
            "hands": [[107, 108, 109], []],
            "board": [
              {"row": 2, "col": 0, "owner": 0, "pawns": 3},
              {"row": 1, "col": 1, "owner": 0, "card_id": 111},
              {"row": 0, "col": 3, "owner": 1, "card_id": 21},
              {"row": 0, "col": 4, "owner": 1, "card_id": 16},
              {"row": 1, "col": 3, "owner": 1, "card_id": 2},
              {"row": 1, "col": 4, "owner": 1, "card_id": 11},
              {"row": 2, "col": 3, "owner": 1, "card_id": 21},
              {"row": 2, "col": 4, "owner": 1, "card_id": 16}
            ]
          }
        },
        {
          "id": "cc-power-down-practice",
          "english_title": "Power-Down Practice",
          "chapter": 6,
          "category": "skill-drill",
          "initial": {
            "seed": 1,
            "hands": [[20, 20, 14], []],
            "board": [
              {"row": 1, "col": 1, "owner": 0, "pawns": 1},
              {"row": 2, "col": 1, "owner": 0, "pawns": 1},
              {"row": 0, "col": 4, "owner": 1, "card_id": 11},
              {"row": 1, "col": 2, "owner": 1, "card_id": 1},
              {"row": 1, "col": 3, "owner": 1, "card_id": 1},
              {"row": 2, "col": 2, "owner": 1, "card_id": 13},
              {"row": 2, "col": 3, "owner": 1, "card_id": 13},
              {"row": 2, "col": 4, "owner": 1, "card_id": 11}
            ]
          }
        }
      ]
    }"#;

    let puzzles = PuzzleDefinition::catalog_from_json_str(carnival_json).unwrap();
    assert_eq!(puzzles.len(), 2);
    for puzzle in &puzzles {
        let solved = verify_puzzle_solvable(puzzle, cat, 4000).unwrap();
        assert!(solved.solvable, "expected {} to be solvable", puzzle.id);
        let mut sess = PuzzleSession::new(puzzle).unwrap();
        for &wm in solved.winning_moves.as_ref().unwrap() {
            sess.play(wm.into()).unwrap();
        }
        let end = sess.finish().unwrap();
        assert_eq!(end.result.as_ref().unwrap().status, PuzzleStatus::Passed);
        assert_eq!(
            end.result.as_ref().unwrap().score.scores,
            solved.final_scores.unwrap()
        );
    }
}

#[test]
fn real_exported_puzzles_catalog_loads_if_present() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = manifest_dir.join("../../assets/data/puzzles.v1.json");
    if !path.exists() {
        return;
    }
    let raw = std::fs::read_to_string(&path).expect("read puzzles.v1.json");
    let puzzles = PuzzleDefinition::catalog_from_json_str(&raw).expect("parse puzzles.v1.json");
    assert_eq!(puzzles.len(), 22);
    for p in &puzzles {
        let session = PuzzleSession::new(p).expect("initialize puzzle session");
        assert_eq!(session.snapshot().phase, Phase::Playing);
    }
}

// ===========================================================================
// 9. Embedded Puzzle Catalog, World Tour Challengers & Boss Opening (W4-A1)
// ===========================================================================

#[test]
fn embedded_puzzle_catalog_has_all_22_puzzles_with_bilingual_titles_hints_and_categories() {
    let puzzles = PuzzleCatalog::embedded();
    assert_eq!(puzzles.schema_version(), PUZZLE_SCHEMA_VERSION);
    assert_eq!(puzzles.len(), FULL_PUZZLE_COUNT);
    assert!(!puzzles.is_empty());

    // Chapter 6 (10 stages) + Chapter 12 (12 stages) = 22 stages.
    let ch6 = puzzles.by_chapter(6);
    let ch12 = puzzles.by_chapter(12);
    assert_eq!(ch6.len() + ch12.len(), FULL_PUZZLE_COUNT);
    assert!(!ch6.is_empty() && !ch12.is_empty());

    // All 4 Card Carnival categories must have bilingual labels and non-empty membership.
    for category in [
        PuzzleCategory::Easy,
        PuzzleCategory::Advanced,
        PuzzleCategory::Collection,
        PuzzleCategory::SkillDrill,
    ] {
        assert!(
            !puzzles.by_category(category).is_empty(),
            "expected puzzles in category {category:?}"
        );
        let en = puzzles.category_label(category, Locale::En);
        let zh = puzzles.category_label(category, Locale::ZhCn);
        assert!(!en.is_empty());
        assert!(!zh.is_empty());
        assert_ne!(en, zh);
    }

    // Every embedded puzzle must be indexed by id and carry non-empty EN + zh-CN titles and hints.
    for def in puzzles.all() {
        assert_eq!(puzzles.get(&def.id), Some(def));
        let en_title = puzzles.title(&def.id, Locale::En);
        let zh_title = puzzles.title(&def.id, Locale::ZhCn);
        assert!(!en_title.is_empty() && en_title != def.id);
        assert!(!zh_title.is_empty() && zh_title != def.id);
        assert_ne!(
            en_title, zh_title,
            "expected localized zh title for {}",
            def.id
        );

        let en_hint = puzzles
            .hint(&def.id, Locale::En)
            .unwrap_or_else(|| panic!("missing EN hint for {}", def.id));
        let zh_hint = puzzles
            .hint(&def.id, Locale::ZhCn)
            .unwrap_or_else(|| panic!("missing zh-CN hint for {}", def.id));
        assert!(!en_hint.is_empty());
        assert!(!zh_hint.is_empty());
        assert_ne!(
            en_hint, zh_hint,
            "expected localized zh hint for {}",
            def.id
        );
    }

    // Spot check UI text lookup and graceful fallback for unknown IDs.
    assert!(puzzles.ui_text("title", Locale::En).is_some());
    assert!(puzzles.ui_text("title", Locale::ZhCn).is_some());
    assert_eq!(
        puzzles.title("cc-unknown-stage", Locale::En),
        "cc-unknown-stage"
    );
    assert_eq!(puzzles.hint("cc-unknown-stage", Locale::ZhCn), None);
}

#[test]
fn all_22_embedded_puzzles_are_dfs_solvable_and_verified_in_puzzle_session() {
    let cards = CardCatalog::embedded();
    let puzzles = PuzzleCatalog::embedded();
    assert_eq!(puzzles.len(), FULL_PUZZLE_COUNT);

    for def in puzzles.all() {
        // No puzzle grants a free win if finished immediately without playing.
        let mut immediate = PuzzleSession::new_with_catalog(def, cards)
            .unwrap_or_else(|err| panic!("failed to start session for '{}': {err}", def.id));
        let immediate_end = immediate
            .finish()
            .unwrap_or_else(|err| panic!("immediate finish failed in '{}': {err}", def.id));
        assert_eq!(
            immediate_end.result.as_ref().unwrap().status,
            PuzzleStatus::Failed,
            "puzzle '{}' should not be a free win",
            def.id
        );

        let solved = verify_puzzle_solvable(def, cards, DEFAULT_PUZZLE_SOLVER_MAX_STATES)
            .unwrap_or_else(|err| panic!("solver errored on '{}': {err}", def.id));
        assert!(
            solved.solvable,
            "embedded Card Carnival puzzle '{}' failed solvability within {} states (explored {})",
            def.id, DEFAULT_PUZZLE_SOLVER_MAX_STATES, solved.explored_states
        );
        let winning_moves = solved
            .winning_moves
            .as_ref()
            .unwrap_or_else(|| panic!("missing winning_moves for '{}'", def.id));
        let expected_scores = solved
            .final_scores
            .unwrap_or_else(|| panic!("missing final_scores for '{}'", def.id));
        assert!(
            expected_scores[0] > expected_scores[1],
            "puzzle '{}' winning score {:?} must strictly favor P1",
            def.id,
            expected_scores
        );

        let mut session = PuzzleSession::new_with_catalog(def, cards)
            .unwrap_or_else(|err| panic!("failed to start session for '{}': {err}", def.id));
        for &wm in winning_moves {
            session.play(wm.into()).unwrap_or_else(|err| {
                panic!("winning move {wm:?} rejected in '{}': {err}", def.id)
            });
        }
        let final_state = if session.snapshot().result.is_some() {
            session.snapshot()
        } else {
            session
                .finish()
                .unwrap_or_else(|err| panic!("finish failed in '{}': {err}", def.id))
        };
        let result = final_state
            .result
            .as_ref()
            .unwrap_or_else(|| panic!("missing result after finishing '{}'", def.id));
        assert_eq!(
            result.status,
            PuzzleStatus::Passed,
            "puzzle '{}' did not finish as Passed (scores {:?})",
            def.id,
            result.score.scores
        );
        assert_eq!(result.score.scores, expected_scores);
    }
}

#[test]
fn embedded_challenger_catalog_has_9_regions_33_challengers_1_boss_and_legal_decks() {
    let cards = CardCatalog::embedded();
    let catalog = ChallengerCatalog::embedded();

    assert_eq!(catalog.schema_version(), CHALLENGER_SCHEMA_VERSION);
    assert_eq!(catalog.regions().len(), FULL_REGION_COUNT);
    assert_eq!(catalog.challengers().len(), FULL_CHALLENGER_COUNT);
    assert_eq!(catalog.bosses().len(), FULL_BOSS_COUNT);
    assert!(!catalog.strategies().is_empty());

    // All 33 World Tour challengers + Boss decks must pass 15-card Queen's Blood legality rules.
    catalog
        .validate_decks(cards)
        .expect("all 33 challengers and Boss decks must be legal");

    // Verify region membership totals 33 and every region has bilingual names.
    let mut total_in_regions = 0usize;
    for region in catalog.regions() {
        assert_eq!(catalog.region(&region.id), Some(region));
        assert!(!region.name(Locale::En).is_empty());
        assert!(!region.name(Locale::ZhCn).is_empty());
        let npcs = catalog.challengers_in_region(&region.id);
        assert!(
            !npcs.is_empty(),
            "region '{}' should have at least one challenger",
            region.id
        );
        total_in_regions += npcs.len();
    }
    assert_eq!(total_in_regions, FULL_CHALLENGER_COUNT);

    // Every challenger must resolve by npc_id, carry bilingual names/tactics, valid reward card,
    // and roundtrip cleanly through QBC1 deck codes.
    for npc in catalog.challengers() {
        assert_eq!(catalog.challenger(&npc.npc_id), Some(npc));
        assert!(!npc.name(Locale::En).is_empty());
        assert!(!npc.name(Locale::ZhCn).is_empty());
        assert!(!npc.tactic(Locale::En).is_empty());
        assert!(!npc.tactic(Locale::ZhCn).is_empty());
        assert!(
            cards.get(npc.reward_card_id).is_some(),
            "challenger '{}' reward card #{} missing from catalog",
            npc.npc_id,
            npc.reward_card_id
        );
        let code = encode_deck_code_with_catalog(&npc.deck, cards).unwrap_or_else(|err| {
            panic!("challenger '{}' deck failed QBC1 encode: {err}", npc.npc_id)
        });
        let decoded = decode_deck_code_with_catalog(&code, cards)
            .unwrap_or_else(|err| panic!("challenger '{}' QBC1 failed decode: {err}", npc.npc_id));
        let mut expected = npc.deck.clone();
        expected.sort_unstable();
        assert_eq!(decoded, expected);
    }

    // Shadowblood Queen Boss checks.
    let queen = catalog
        .shadowblood_queen()
        .expect("shadowblood-queen Boss must exist");
    assert_eq!(queen.npc_id, SHADOWBLOOD_QUEEN_ID);
    assert_eq!(queen.tier, ChallengerTier::Boss);
    assert_eq!(queen.difficulty_default, ChallengerDifficulty::Hard);
    assert_eq!(queen.reward_card_id, SHADOWBLOOD_QUEEN_CARD_ID);
    assert_eq!(queen.opening_phase, Phase::Mulligan);
    assert!(!queen.name(Locale::En).is_empty());
    assert!(!queen.name(Locale::ZhCn).is_empty());
    assert!(!queen.rule_summary(Locale::En).is_empty());
    assert!(!queen.rule_summary(Locale::ZhCn).is_empty());
    assert!(!queen.tactic(Locale::En).is_empty());
    assert!(!queen.tactic(Locale::ZhCn).is_empty());
}

#[test]
fn shadowblood_queen_boss_opening_position_and_match_lifecycle() {
    let cards = CardCatalog::embedded();
    let challengers = ChallengerCatalog::embedded();
    let queen = challengers.shadowblood_queen().unwrap();
    let player_deck = &cards.presets()[0].cards;

    // 1. Opening Position matches boss-challengers.ts (deterministic Mulberry32 deal + B5 #145).
    let pos = create_boss_opening_position(
        queen,
        player_deck,
        2026,
        Player::P1,
        RulesVersion::TurnDrawV1,
    )
    .expect("boss opening position must construct");
    assert_eq!(pos.seed, Some(2026));
    assert_eq!(pos.phase, Some(Phase::Mulligan));
    assert_eq!(pos.turn, Some(Player::P1));
    assert_eq!(pos.hands[0].len(), OPENING_HAND_SIZE);
    assert_eq!(pos.hands[1].len(), OPENING_HAND_SIZE);
    assert_eq!(
        pos.decks.as_ref().unwrap()[0].len(),
        DECK_SIZE - OPENING_HAND_SIZE
    );
    assert_eq!(
        pos.decks.as_ref().unwrap()[1].len(),
        DECK_SIZE - OPENING_HAND_SIZE
    );

    // Verify deal matches standard create_game with the same decks & seed.
    let standard = create_game(
        [player_deck.as_slice(), queen.deck.as_slice()],
        2026,
        Player::P1,
        RulesVersion::TurnDrawV1,
    )
    .unwrap();
    assert_eq!(pos.hands, standard.hands);
    assert_eq!(pos.decks.as_ref().unwrap(), &standard.decks);

    // 2. Stabilized Boss Game places #145 Shadowblood Queen on B5 (row 1, col 4) with flanked pawns.
    let mut game = create_boss_game(
        queen,
        player_deck,
        2026,
        Player::P1,
        RulesVersion::TurnDrawV1,
    )
    .unwrap();
    assert_eq!(game.phase, Phase::Mulligan);
    let b5 = &game.board[SHADOWBLOOD_QUEEN_ROW][SHADOWBLOOD_QUEEN_COL];
    let b5_card = b5
        .card
        .as_ref()
        .expect("B5 must hold Shadowblood Queen #145");
    assert_eq!(b5_card.id, SHADOWBLOOD_QUEEN_CARD_ID);
    assert_eq!(b5_card.owner, Player::P2);

    // P1 home column pawns (1 each) and P2 Boss flank pawns (2 at A5/C5, 1 at A4/C4).
    for row in &game.board {
        assert_eq!(row[0].owner, Some(Player::P1));
        assert_eq!(row[0].pawns, 1);
    }
    assert_eq!(game.board[0][4].owner, Some(Player::P2));
    assert_eq!(game.board[0][4].pawns, 2);
    assert_eq!(game.board[2][4].owner, Some(Player::P2));
    assert_eq!(game.board[2][4].pawns, 2);
    assert_eq!(game.board[0][3].owner, Some(Player::P2));
    assert_eq!(game.board[0][3].pawns, 1);
    assert_eq!(game.board[2][3].owner, Some(Player::P2));
    assert_eq!(game.board[2][3].pawns, 1);

    // 3. Mulligan transitions cleanly to Playing and preserves #145 on B5.
    mulligan(&mut game, Player::P1, &[0]).unwrap();
    mulligan(&mut game, Player::P2, &[]).unwrap();
    assert_eq!(game.phase, Phase::Playing);
    assert_eq!(
        game.board[SHADOWBLOOD_QUEEN_ROW][SHADOWBLOOD_QUEEN_COL]
            .card
            .as_ref()
            .unwrap()
            .id,
        SHADOWBLOOD_QUEEN_CARD_ID
    );
    assert!(!legal_moves(&game, Player::P1).is_empty());

    // 4. RecordedGame Boss match exports Replay v2 and replays identically!
    let mut rec = create_boss_recorded_game(
        queen,
        player_deck,
        2026,
        Player::P1,
        RulesVersion::TurnDrawV1,
    )
    .unwrap();
    rec.mulligan(Player::P1, &[0]).unwrap();
    rec.mulligan(Player::P2, &[]).unwrap();
    let first_move = legal_moves(rec.game(), Player::P1)[0];
    rec.play(
        Player::P1,
        first_move.hand_index,
        first_move.row,
        first_move.col,
    )
    .unwrap();
    rec.pass(Player::P2).unwrap();

    let replay = rec.export_replay();
    assert_eq!(replay.version, 2);
    assert!(replay.position.is_some());
    let replayed = replay_match(&replay).expect("Boss Replay v2 must replay identically");
    assert_eq!(state_check(&replayed), state_check(rec.game()));
}

// ===========================================================================
// 10. Wave 8: Banter, Gold Saucer, Tournament, Survival & Career Engine Tests
// ===========================================================================

#[test]
fn embedded_banter_catalog_covers_all_challengers_boss_and_tournament_opponents() {
    let banter = BanterCatalog::embedded();
    assert_eq!(banter.schema_version(), BANTER_SCHEMA_VERSION);
    assert_eq!(banter.len(), FULL_BANTER_COUNT);
    assert!(!banter.is_empty());

    let challengers = ChallengerCatalog::embedded();
    for npc in challengers.challengers() {
        for locale in [Locale::ZhCn, Locale::En] {
            let intro = banter
                .intro(&npc.npc_id, locale)
                .unwrap_or_else(|| panic!("missing intro banter for {}", npc.npc_id));
            let win = banter
                .player_win(&npc.npc_id, locale)
                .unwrap_or_else(|| panic!("missing win banter for {}", npc.npc_id));
            let loss = banter
                .player_loss(&npc.npc_id, locale)
                .unwrap_or_else(|| panic!("missing loss banter for {}", npc.npc_id));
            assert!(!intro.is_empty() && !win.is_empty() && !loss.is_empty());
        }
    }

    // Shadowblood Queen Boss + all 6 Shinra-8 Tournament opponents must have bilingual banter.
    assert!(banter.lines(SHADOWBLOOD_QUEEN_ID, Locale::ZhCn).is_some());
    assert!(banter.lines(SHADOWBLOOD_QUEEN_ID, Locale::En).is_some());
    for round in TournamentCatalog::embedded().rounds() {
        assert!(
            banter.lines(&round.opponent_id, Locale::ZhCn).is_some(),
            "missing zh-CN banter for tournament opponent '{}'",
            round.opponent_id
        );
        assert!(
            banter.lines(&round.opponent_id, Locale::En).is_some(),
            "missing en banter for tournament opponent '{}'",
            round.opponent_id
        );
    }

    assert!(banter.get("nonexistent-npc").is_none());
}

#[test]
fn embedded_gold_saucer_catalog_validates_6_challenges_3_survivals_and_opening_positions() {
    let cards = CardCatalog::embedded();
    let gs = GoldSaucerCatalog::embedded();
    assert_eq!(gs.schema_version(), GOLD_SAUCER_SCHEMA_VERSION);
    assert_eq!(gs.challenges().len(), FULL_GOLD_SAUCER_CHALLENGE_COUNT);
    assert_eq!(
        gs.survival_challenges().len(),
        FULL_SURVIVAL_CHALLENGE_COUNT
    );
    gs.validate_decks(cards)
        .expect("all 6 Gold Saucer and 3 Survival opponent decks must be legal");

    let player_deck = &cards.presets()[0].cards;

    // Verify all 6 Gold Saucer single-match challenges construct stabilized games cleanly.
    for ch in gs.challenges() {
        assert_eq!(gs.challenge(&ch.id), Some(ch));
        assert!(!ch.name(Locale::En).is_empty());
        assert!(!ch.name(Locale::ZhCn).is_empty());
        assert!(!ch.summary(Locale::En).is_empty());
        assert!(!ch.summary(Locale::ZhCn).is_empty());
        assert!(cards.get(ch.reward_card_id).is_some());

        let game =
            create_gold_saucer_game(ch, player_deck, 1101, Player::P1, RulesVersion::TurnDrawV1)
                .unwrap_or_else(|e| panic!("failed to start Gold Saucer '{}': {e}", ch.id));
        assert_eq!(game.phase, Phase::Playing);
        assert_eq!(
            game.hands[0].len(),
            OPENING_HAND_SIZE + ch.bonus_player_hand.len()
        );
        assert_eq!(game.hands[1].len(), OPENING_HAND_SIZE);
        assert_eq!(game.no_turn_draw, ch.no_turn_draw);
        assert!(!legal_moves(&game, Player::P1).is_empty());

        // RecordedGame Replay v2 roundtrip.
        let rec = create_gold_saucer_recorded_game(
            ch,
            player_deck,
            1101,
            Player::P1,
            RulesVersion::TurnDrawV1,
        )
        .unwrap();
        let replayed = replay_match(rec.replay()).unwrap();
        assert_eq!(state_check(&replayed), state_check(rec.game()));
    }

    // Spot check High Ground (+2 center column tile_bonus) & MAI's Here (bonus tokens 1010, 1092).
    let high_ground = gs.challenge("gs-high-ground").unwrap();
    let hg_game = create_gold_saucer_game(
        high_ground,
        player_deck,
        1101,
        Player::P1,
        RulesVersion::TurnDrawV1,
    )
    .unwrap();
    for row in &hg_game.board {
        assert_eq!(row[2].tile_bonus, 2);
    }

    let mais = gs.challenge("gs-mais-here").unwrap();
    assert_eq!(mais.gimmick, GoldSaucerGimmick::SupportHand);
    let mais_pos = create_gold_saucer_opening_position(
        mais,
        player_deck,
        1101,
        Player::P1,
        RulesVersion::TurnDrawV1,
    )
    .unwrap();
    assert_eq!(mais_pos.hands[0].len(), OPENING_HAND_SIZE + 2);
    assert!(mais_pos.hands[0].ends_with(&[1010, 1092]));
}

#[test]
fn tournament_session_drives_5_plus_1_rounds_retry_concede_exhibition_and_saved_resume() {
    let cards = CardCatalog::embedded();
    let tour = TournamentCatalog::embedded();
    assert_eq!(tour.schema_version(), TOURNAMENT_SCHEMA_VERSION);
    assert_eq!(tour.id(), SHINRA_8_TOURNAMENT_ID);
    assert_eq!(tour.main_rounds(), TOURNAMENT_MAIN_ROUNDS);
    assert_eq!(tour.total_rounds(), TOURNAMENT_TOTAL_ROUNDS);
    assert_eq!(tour.retries_per_round(), TOURNAMENT_RETRIES_PER_ROUND);
    tour.validate_decks(cards)
        .expect("all 6 tournament opponent decks must be legal");

    let player_deck = &cards.presets()[0].cards;

    // 1. Start tournament, mulligan, play one card, verify SavedTournament JSON roundtrip + tamper rejection.
    let mut session = TournamentSession::start(player_deck, 501).unwrap();
    let init = session.snapshot();
    assert_eq!(init.current_round, 1);
    assert_eq!(init.status, TournamentStatus::InProgress);
    assert_eq!(init.bracket.len(), 6);
    assert_eq!(init.bracket[0].status, BracketNodeStatus::Active);
    assert_eq!(init.bracket[5].status, BracketNodeStatus::Locked);

    let after_mull = session.mulligan(&[0]).unwrap();
    assert_eq!(after_mull.game.phase, Phase::Playing);
    assert_eq!(
        session.mulligan(&[]),
        Err(TournamentError::MulliganComplete)
    );

    let mv = session.moves()[0];
    session.play(mv.hand_index, mv.row, mv.col).unwrap();

    let saved = session.to_saved();
    let saved_json = serde_json::to_string(&saved).unwrap();
    let decoded_saved: SavedTournament = serde_json::from_str(&saved_json).unwrap();
    let restored = TournamentSession::from_saved(&decoded_saved).unwrap();
    assert_eq!(state_check(restored.game()), state_check(session.game()));

    // Tampered state_check must be rejected cleanly.
    let mut tampered = decoded_saved;
    tampered.state_check = "00000000".into();
    assert!(TournamentSession::from_saved(&tampered).is_err());

    // Direct session JSON serialize/deserialize roundtrip.
    let direct_json = serde_json::to_string(&session).unwrap();
    let direct_restored: TournamentSession = serde_json::from_str(&direct_json).unwrap();
    assert_eq!(direct_restored, session);

    // 2. Test Retry + Concede path: immediate 0-0 draw counts as non-win -> 1 retry -> lose/draw again -> Eliminated.
    let mut elim = TournamentSession::start(player_deck, 777).unwrap();
    elim.mulligan(&[]).unwrap();
    elim.pass().unwrap();
    let after_draw = elim.pass().unwrap();
    assert!(after_draw.round_settled);
    assert_eq!(after_draw.round_won, Some(false));
    assert!(after_draw.can_retry);
    assert_eq!(after_draw.retries_remaining, 1);
    assert_eq!(after_draw.status, TournamentStatus::InProgress);

    let retried = elim.retry_round().unwrap();
    assert!(!retried.round_settled);
    assert_eq!(retried.attempt, 1);
    assert_eq!(retried.retries_remaining, 0);
    assert_eq!(retried.game.phase, Phase::Mulligan);

    elim.mulligan(&[]).unwrap();
    elim.pass().unwrap();
    let eliminated = elim.pass().unwrap();
    assert_eq!(eliminated.status, TournamentStatus::Eliminated);
    assert!(!eliminated.can_retry);
    assert_eq!(eliminated.bracket[0].status, BracketNodeStatus::Lost);
    assert_eq!(eliminated.results[0].retries_used, 1);

    // Concede immediately instead of retrying.
    let mut conceded = TournamentSession::start(player_deck, 778).unwrap();
    conceded.mulligan(&[]).unwrap();
    conceded.pass().unwrap();
    conceded.pass().unwrap();
    let conc_snap = conceded.concede().unwrap();
    assert_eq!(conc_snap.status, TournamentStatus::Eliminated);
    assert_eq!(conc_snap.retries_remaining, 0);

    // 3. Full 5-round championship sweep + Round 6 Red XIII exhibition clear.
    // Helper: P1 plays 1 card, P2 passes, P1 passes -> P1 wins the round cleanly.
    let mut champ = TournamentSession::start(player_deck, 888).unwrap();
    for expected_round in 1..=5 {
        let snap = champ.snapshot();
        assert_eq!(snap.current_round, expected_round);
        champ.mulligan(&[]).unwrap();
        let m = champ.moves()[0];
        champ.play(m.hand_index, m.row, m.col).unwrap();
        champ.pass().unwrap(); // P2 passes
        let done = champ.pass().unwrap(); // P1 passes -> round ends with P1 leading
        assert!(done.round_settled);
        assert_eq!(done.round_won, Some(true));
        if expected_round < 5 {
            assert!(done.can_advance);
            assert!(!done.can_start_exhibition);
            champ.advance_round().unwrap();
        } else {
            assert_eq!(done.status, TournamentStatus::Champion);
            assert!(done.championship_won);
            assert!(done.can_start_exhibition);
            assert!(!done.can_advance);
        }
    }

    // Unlock and clear Round 6 Exhibition (Red XIII · Overfang).
    let ex_start = champ.start_exhibition().unwrap();
    assert_eq!(ex_start.current_round, 6);
    assert_eq!(ex_start.round_spec.stage, TournamentStage::Exhibition);
    assert_eq!(ex_start.round_spec.opponent_id, "red-xiii-overfang");
    assert_eq!(ex_start.status, TournamentStatus::InProgress);

    champ.mulligan(&[]).unwrap();
    let m = champ.moves()[0];
    champ.play(m.hand_index, m.row, m.col).unwrap();
    champ.pass().unwrap();
    let ex_done = champ.pass().unwrap();
    assert_eq!(ex_done.status, TournamentStatus::ExhibitionCleared);
    assert!(ex_done.exhibition_cleared);
    assert_eq!(ex_done.wins, 6);
    assert!(
        ex_done
            .bracket
            .iter()
            .all(|b| b.status == BracketNodeStatus::Won)
    );
}

#[test]
fn survival_session_carries_hands_awards_bonus_draw_enforces_no_turn_draw_grades_medals_and_resumes()
 {
    let cards = CardCatalog::embedded();
    let player_deck = &cards.presets()[0].cards;

    // 1. Boot Camp (3 rounds): verify hand carry-over, bonus_draw_row (+1 extra draw), and checkpoint resume.
    let mut boot = SurvivalSession::start("survival-boot-camp", player_deck, 1101).unwrap();
    let r1 = boot.snapshot();
    assert_eq!(r1.current_round, 1);
    assert_eq!(r1.total_rounds, 3);
    assert_eq!(r1.game.hands[0].len(), 5);
    assert_eq!(r1.game.decks[0].len(), 10);
    assert_eq!(r1.round_spec.bonus_draw_row, Some(1));

    // Play a card onto bonus_draw_row = 1 (row 1, col 0) so P1 wins row 1 and earns +1 bonus draw!
    let r1_bonus_move = boot
        .moves()
        .into_iter()
        .find(|m| m.row == 1)
        .expect("must have legal move on bonus_draw_row 1");
    boot.play(
        r1_bonus_move.hand_index,
        r1_bonus_move.row,
        r1_bonus_move.col,
    )
    .unwrap();
    boot.pass().unwrap(); // P2 passes (P1 draws 1 on turn handoff since no_turn_draw=false)
    let r1_done = boot.pass().unwrap(); // P1 passes -> Round 1 settled
    assert!(r1_done.round_settled);
    assert!(r1_done.can_advance);
    assert_eq!(r1_done.round_scores.len(), 1);
    assert!(r1_done.round_scores[0].bonus_draw_earned);
    let carried_after_r1 = r1_done.carried_player_hand.len();
    let deck_after_r1 = r1_done.remaining_player_deck.len();

    // Advance to Round 2: draw_at_start (2) + bonus_draw (1) = 3 cards drawn from remaining deck!
    let r2 = boot.advance_round().unwrap();
    assert_eq!(r2.current_round, 2);
    assert_eq!(r2.game.hands[0].len(), carried_after_r1 + 3);
    assert_eq!(r2.game.decks[0].len(), deck_after_r1 - 3);

    // Checkpoint SavedSurvival JSON roundtrip + state_check verification.
    let saved = boot.to_saved();
    let json = serde_json::to_string(&saved).unwrap();
    let decoded: SavedSurvival = serde_json::from_str(&json).unwrap();
    let restored = SurvivalSession::from_saved(&decoded).unwrap();
    assert_eq!(state_check(restored.game()), state_check(boot.game()));
    assert_eq!(restored.snapshot().current_round, 2);

    // Tampered checkpoint rejected.
    let mut bad = decoded;
    bad.state_check = "00000000".into();
    assert!(SurvivalSession::from_saved(&bad).is_err());

    // 2. Nightmare Survival (5 rounds): verify no_turn_draw in Rounds 4–5 and Boss #145 in Round 5!
    let mut nightmare = SurvivalSession::start("survival-nightmare", player_deck, 2202).unwrap();
    for round in 1..=5 {
        let snap = nightmare.snapshot();
        assert_eq!(snap.current_round, round);
        assert_eq!(snap.game.no_turn_draw, round >= 4);
        if round == 5 {
            assert_eq!(
                snap.round_spec.boss_id.as_deref(),
                Some(SHADOWBLOOD_QUEEN_ID)
            );
            let b5 = snap.game.board[SHADOWBLOOD_QUEEN_ROW][SHADOWBLOOD_QUEEN_COL]
                .card
                .as_ref()
                .expect("Nightmare Round 5 must pre-place #145 Shadowblood Queen at B5");
            assert_eq!(b5.id, SHADOWBLOOD_QUEEN_CARD_ID);
            assert_eq!(b5.owner, Player::P2);

            // Confirm no_turn_draw prevents drawing on turn handoff in Round 5.
            let hand_before = snap.game.hands[0].len();
            let deck_before = snap.game.decks[0].len();
            if let Some(m) = nightmare.moves().first().copied() {
                nightmare.play(m.hand_index, m.row, m.col).unwrap();
                nightmare.pass().unwrap(); // P2 passes -> back to P1, NO turn draw!
                assert_eq!(nightmare.game().hands[0].len(), hand_before - 1);
                assert_eq!(nightmare.game().decks[0].len(), deck_before);
            }
        }
        // Finish current round cleanly.
        if !nightmare.snapshot().round_settled {
            nightmare.pass().unwrap();
            if !nightmare.snapshot().round_settled {
                nightmare.pass().unwrap();
            }
        }
        if round < 5 {
            nightmare.advance_round().unwrap();
        }
    }
    let final_nightmare = nightmare.snapshot();
    assert!(final_nightmare.status.is_finished());
    assert_eq!(final_nightmare.round_scores.len(), 5);
    assert_eq!(
        nightmare.advance_round(),
        Err(SurvivalError::AlreadyFinalRound)
    );

    // 3. Medal grading boundary check.
    let targets = SurvivalTargets {
        bronze: 30,
        silver: 45,
        gold: 60,
    };
    assert_eq!(
        evaluate_survival_status(29, targets),
        SurvivalStatus::Failed
    );
    assert_eq!(
        evaluate_survival_status(30, targets),
        SurvivalStatus::ClearedBronze
    );
    assert_eq!(
        evaluate_survival_status(45, targets),
        SurvivalStatus::ClearedSilver
    );
    assert_eq!(
        evaluate_survival_status(60, targets),
        SurvivalStatus::ClearedGold
    );
    assert_eq!(
        SurvivalStatus::ClearedBronze.medal(),
        Some(SurvivalMedal::Bronze)
    );
    assert_eq!(
        SurvivalStatus::ClearedSilver.medal(),
        Some(SurvivalMedal::Silver)
    );
    assert_eq!(
        SurvivalStatus::ClearedGold.medal(),
        Some(SurvivalMedal::Gold)
    );
    assert_eq!(SurvivalStatus::Failed.medal(), None);
}

#[test]
fn career_progression_unlocks_9_regions_and_boss_without_deadlock_and_completes_145_cards_230_copies()
 {
    let career_cat = CareerCatalog::embedded();
    let card_cat = CardCatalog::embedded();
    assert_eq!(career_cat.schema_version(), CAREER_SCHEMA_VERSION);
    assert_eq!(career_cat.blood_ranks().len(), FULL_BLOOD_RANK_COUNT);
    assert_eq!(
        career_cat.world_tour_regions().len(),
        FULL_WORLD_TOUR_REGION_COUNT
    );
    assert_eq!(career_cat.starter_deck().len(), DECK_SIZE);
    assert_eq!(career_cat.starter_sideboard().len(), 6);

    // 1. Fresh CareerProgress starts at Rank 1, only Kalm unlocked, Boss locked, starter deck valid.
    let mut progress = CareerProgress::new();
    let r1 = blood_rank_info(&progress);
    assert_eq!(r1.rank, 1);
    assert_eq!(r1.max_rank, 12);
    assert_eq!(r1.points, 0);
    assert!(!r1.is_max_rank);
    assert!(!r1.title(Locale::ZhCn).is_empty());
    assert!(!r1.title(Locale::En).is_empty());

    let initial_regions = unlocked_regions(&progress);
    assert_eq!(initial_regions.len(), 1);
    assert_eq!(initial_regions[0].id, "kalm");
    assert!(is_region_unlocked(&progress, "kalm"));
    assert!(!is_region_unlocked(&progress, "under-junon"));
    assert!(!is_boss_unlocked(&progress));

    let starter_col = compute_career_collection(&progress);
    assert_eq!(starter_col.total_unique, FULL_CAREER_NUMBERED_CARDS);
    assert_eq!(starter_col.total_copies, FULL_CAREER_MAX_COPIES);
    assert_eq!(starter_col.unlocked_unique, 16);
    assert_eq!(starter_col.unlocked_copies, 26);
    assert!(validate_career_deck(career_cat.starter_deck(), &starter_col).ok);

    // 2. Step-by-step region progression: defeating challengers inside currently unlocked regions
    // must monotonically unlock all 9 World Tour regions and then the Boss with zero deadlock!
    loop {
        let mut progressed = false;
        let current_regions: Vec<String> = unlocked_regions(&progress)
            .into_iter()
            .map(|r| r.id.clone())
            .collect();
        for reg_id in current_regions {
            let stage = career_cat.region_stage(&reg_id).unwrap();
            for npc_id in &stage.challenger_ids {
                if !progress.is_challenger_defeated(npc_id) {
                    progress.record_challenger_win(npc_id, ChallengerDifficulty::Normal, 20, 10);
                    progressed = true;
                }
            }
        }
        if !progressed {
            break;
        }
    }

    assert_eq!(
        unlocked_regions(&progress).len(),
        FULL_WORLD_TOUR_REGION_COUNT,
        "all 9 World Tour regions must become reachable without deadlock"
    );
    assert!(
        is_boss_unlocked(&progress),
        "Shadowblood Queen Boss must unlock after clearing World Tour"
    );

    // 3. Defeat Boss, win Tournament + Exhibition, clear all 22 Carnival puzzles, 6 Gold Saucer,
    // and 3 Survival gauntlets -> MUST reach Blood Rank 12 and 145/145 unique + 230/230 max copies!
    progress.record_challenger_win(SHADOWBLOOD_QUEEN_ID, ChallengerDifficulty::Hard, 35, 15);
    progress.record_tournament_run(6, true, true);
    for puzzle in PuzzleCatalog::embedded().all() {
        progress.record_carnival_clear(&puzzle.id, 15, 5);
    }
    for ch in GoldSaucerCatalog::embedded().challenges() {
        progress.record_gold_saucer_win(&ch.id, 25, 10);
    }
    for surv in GoldSaucerCatalog::embedded().survival_challenges() {
        progress.record_survival_run(
            &surv.id,
            SurvivalStatus::ClearedGold,
            100,
            surv.rounds.len(),
        );
    }

    let max_rank = blood_rank_info(&progress);
    assert_eq!(max_rank.rank, 12);
    assert!(max_rank.is_max_rank);
    assert_eq!(max_rank.wins_to_next_rank, 0);

    let full_col = compute_career_collection(&progress);
    assert_eq!(full_col.unlocked_unique, FULL_CAREER_NUMBERED_CARDS);
    assert_eq!(full_col.unlocked_copies, FULL_CAREER_MAX_COPIES);
    for id in NUMBERED_CARD_MIN..=NUMBERED_CARD_MAX {
        let expected_cap = match card_cat.get(id).unwrap().rarity {
            Rarity::Legendary => 1,
            Rarity::Standard => 2,
            Rarity::Token => 0,
        };
        assert_eq!(
            full_col.owned(id),
            expected_cap,
            "card #{id} should reach full cap {expected_cap} at 100% career completion"
        );
    }

    // CareerProgress JSON roundtrip.
    let progress_json = serde_json::to_string(&progress).unwrap();
    let progress_back: CareerProgress = serde_json::from_str(&progress_json).unwrap();
    assert_eq!(progress_back, progress);
}

#[test]
fn career_deck_validation_unlock_sources_and_post_match_diff_work_accurately() {
    let mut progress = CareerProgress::new();
    let before = compute_career_collection(&progress);

    // Every single numbered card #001..#145 must have at least 1 deterministic unlock source!
    for id in NUMBERED_CARD_MIN..=NUMBERED_CARD_MAX {
        let sources = card_unlock_sources(id);
        assert!(
            !sources.is_empty(),
            "card #{id} has no deterministic career unlock source (dead card!)"
        );
    }
    // Token cards have no career unlock sources.
    assert!(card_unlock_sources(TOKEN_DIAMOND_DUST_2).is_empty());

    // Locked card deck validation rejects unowned cards (#145 Shadowblood Queen, 2nd copy of #12 Cactuar).
    let mut locked_deck = CareerCatalog::embedded().starter_deck().to_vec();
    locked_deck[0] = SHADOWBLOOD_QUEEN_CARD_ID;
    locked_deck[1] = 12; // starter_deck already has 1 copy of #12 -> now requesting 2 copies while owning 1
    let val = validate_career_deck(&locked_deck, &before);
    assert!(!val.ok);
    assert_eq!(
        val.locked_cards,
        vec![
            CareerLockedCard {
                card_id: 12,
                needed: 2,
                owned: 1,
            },
            CareerLockedCard {
                card_id: SHADOWBLOOD_QUEEN_CARD_ID,
                needed: 1,
                owned: 0,
            },
        ]
    );

    // Defeat Nene in Kalm (reward #12 + booster [4, 9, 16]) and verify post-match diff!
    progress.record_challenger_win("nene", ChallengerDifficulty::Easy, 18, 6);
    let after = compute_career_collection(&progress);
    let deltas = diff_newly_unlocked_cards(&before, &after);
    assert_eq!(
        deltas,
        vec![
            CardUnlockDelta {
                card_id: 4,
                before_copies: 1,
                after_copies: 2,
                is_new_card: false,
            },
            CardUnlockDelta {
                card_id: 9,
                before_copies: 1,
                after_copies: 2,
                is_new_card: false,
            },
            CardUnlockDelta {
                card_id: 12,
                before_copies: 1,
                after_copies: 2,
                is_new_card: false,
            },
            CardUnlockDelta {
                card_id: 16,
                before_copies: 0,
                after_copies: 2,
                is_new_card: true,
            },
        ]
    );
}

// ===========================================================================
// 11. Wave 11: Four-Locale (zh-CN / zh-TW / en / ja) i18n & Catalog Coverage
// ===========================================================================

fn assert_clean_localized_text(context: &str, text: &str) {
    assert!(
        !text.trim().is_empty(),
        "{context}: expected non-empty localized text"
    );
    assert!(
        !text.contains('\u{FFFD}'),
        "{context}: found Unicode replacement char in '{text}'"
    );
    assert!(
        !text.contains('⟦') && !text.contains('⟧'),
        "{context}: found unrendered template token in '{text}'"
    );
}

#[test]
fn locale_4_way_cycle_codes_labels_and_tolerant_from_code_parsing() {
    assert_eq!(
        Locale::ALL,
        [Locale::ZhCn, Locale::ZhTw, Locale::En, Locale::Ja]
    );
    assert_eq!(Locale::ZhCn.code(), "zh-CN");
    assert_eq!(Locale::ZhTw.code(), "zh-TW");
    assert_eq!(Locale::En.code(), "en");
    assert_eq!(Locale::Ja.code(), "ja");

    assert_eq!(Locale::ZhCn.label(), "简体中文");
    assert_eq!(Locale::ZhTw.label(), "繁體中文");
    assert_eq!(Locale::En.label(), "English");
    assert_eq!(Locale::Ja.label(), "日本語");

    // 4-way cycle returns to start after 4 steps.
    let mut cur = Locale::ZhCn;
    for expected in [Locale::ZhTw, Locale::En, Locale::Ja, Locale::ZhCn] {
        cur = cur.next();
        assert_eq!(cur, expected);
    }

    // Tolerant `--lang` code parsing (case, whitespace, underscore, regional subtags).
    for (input, expected) in [
        ("zh-CN", Some(Locale::ZhCn)),
        ("zh_cn", Some(Locale::ZhCn)),
        ("  ZH-HANS ", Some(Locale::ZhCn)),
        ("zh", Some(Locale::ZhCn)),
        ("cn", Some(Locale::ZhCn)),
        ("zh-TW", Some(Locale::ZhTw)),
        ("zh_tw", Some(Locale::ZhTw)),
        ("ZH-HANT-HK", Some(Locale::ZhTw)),
        ("tw", Some(Locale::ZhTw)),
        ("en", Some(Locale::En)),
        ("EN_US", Some(Locale::En)),
        ("en-GB", Some(Locale::En)),
        ("ja", Some(Locale::Ja)),
        ("JA_JP", Some(Locale::Ja)),
        ("jp", Some(Locale::Ja)),
        ("jpn", Some(Locale::Ja)),
        ("", None),
        ("   ", None),
        ("fr-FR", None),
        ("de", None),
        ("ko-KR", None),
    ] {
        assert_eq!(
            Locale::from_code(input),
            expected,
            "Locale::from_code({input:?}) mismatch"
        );
    }

    // Enum helper labels in all 4 locales.
    for locale in Locale::ALL {
        for status in [
            CardStatus::Enhanced,
            CardStatus::Enfeebled,
            CardStatus::Neutral,
        ] {
            assert_clean_localized_text("status", localized_status(status, locale));
        }
        for rarity in [Rarity::Standard, Rarity::Legendary, Rarity::Token] {
            assert_clean_localized_text("rarity", localized_rarity(rarity, locale));
        }
        for side in [Side::Ally, Side::Enemy, Side::Both] {
            assert_clean_localized_text("side", localized_side(side, locale));
        }
    }
}

#[test]
fn all_166_cards_and_all_embedded_catalogs_render_non_empty_mojibake_free_4_locale_text() {
    let cards = CardCatalog::embedded();
    let challengers = ChallengerCatalog::embedded();
    let puzzles = PuzzleCatalog::embedded();
    let gs = GoldSaucerCatalog::embedded();
    let tour = TournamentCatalog::embedded();
    let career = CareerCatalog::embedded();
    let banter = BanterCatalog::embedded();

    // 1. All 166 cards (names, placement help, AST ability lines & summaries) + 8 official presets.
    assert_eq!(cards.len(), FULL_CATALOG_COUNT);
    for card in cards.all_cards() {
        for locale in Locale::ALL {
            let ctx = format!("card#{} ({})", card.id, locale.code());
            let name = localized_card_name(cards, card.id, locale);
            assert_clean_localized_text(&format!("{ctx} name"), &name);
            assert_ne!(name, format!("#{}", card.id));

            let help = localized_placement_help(card, locale);
            assert_clean_localized_text(&format!("{ctx} placement"), &help);

            let summary = describe_card_summary(card, cards, locale);
            assert_clean_localized_text(&format!("{ctx} summary"), &summary);

            for (idx, line) in describe_abilities(card, cards, locale).iter().enumerate() {
                assert_clean_localized_text(&format!("{ctx} ability[{idx}]"), line);
            }
        }
    }

    // Spot-check distinct Traditional Chinese & Japanese card names + AST output.
    assert_eq!(localized_card_name(cards, 86, Locale::ZhTw), "克勞德");
    assert_eq!(localized_card_name(cards, 86, Locale::Ja), "クラウド");
    assert_eq!(localized_card_name(cards, 145, Locale::ZhTw), "黑紅女王");
    assert_eq!(localized_card_name(cards, 145, Locale::Ja), "黒紅の女王");
    assert!(describe_card_summary(cards.get(86).unwrap(), cards, Locale::Ja).contains("パワー"));
    assert!(
        describe_card_summary(cards.get(96).unwrap(), cards, Locale::Ja)
            .contains("ダイヤモンドダスト")
    );
    assert!(describe_card_summary(cards.get(143).unwrap(), cards, Locale::ZhTw).contains("摧毀"));

    for preset in cards.presets() {
        for locale in Locale::ALL {
            assert_clean_localized_text(
                &format!("preset:{} ({})", preset.id, locale.code()),
                preset.localized_name(locale),
            );
        }
    }

    // 2. Challengers (9 regions, 33 challengers, Shadowblood Queen Boss).
    for region in challengers.regions() {
        for locale in Locale::ALL {
            assert_clean_localized_text(
                &format!("region:{} ({})", region.id, locale.code()),
                region.name(locale),
            );
        }
    }
    for npc in challengers.challengers() {
        for locale in Locale::ALL {
            assert_clean_localized_text(
                &format!("npc:{}.name ({})", npc.npc_id, locale.code()),
                npc.name(locale),
            );
            assert_clean_localized_text(
                &format!("npc:{}.tactic ({})", npc.npc_id, locale.code()),
                npc.tactic(locale),
            );
        }
    }
    let queen = challengers.shadowblood_queen().unwrap();
    for locale in Locale::ALL {
        assert_clean_localized_text("boss.name", queen.name(locale));
        assert_clean_localized_text("boss.tactic", queen.tactic(locale));
        assert_clean_localized_text("boss.rule_summary", queen.rule_summary(locale));
    }

    // 3. Card Carnival 22 puzzles + 4 category labels.
    for def in puzzles.all() {
        for locale in Locale::ALL {
            let title = puzzles.title(&def.id, locale);
            assert_clean_localized_text(
                &format!("puzzle:{}.title ({})", def.id, locale.code()),
                title,
            );
            assert_ne!(title, def.id);
            let hint = puzzles
                .hint(&def.id, locale)
                .unwrap_or_else(|| panic!("missing hint for {} ({})", def.id, locale.code()));
            assert_clean_localized_text(
                &format!("puzzle:{}.hint ({})", def.id, locale.code()),
                hint,
            );
        }
    }
    for cat in [
        PuzzleCategory::Easy,
        PuzzleCategory::Advanced,
        PuzzleCategory::Collection,
        PuzzleCategory::SkillDrill,
    ] {
        for locale in Locale::ALL {
            assert_clean_localized_text(
                &format!("puzzle_cat:{cat:?} ({})", locale.code()),
                puzzles.category_label(cat, locale),
            );
        }
    }

    // 4. Gold Saucer (6 challenges + 3 survival gauntlets & all rounds).
    for ch in gs.challenges() {
        for locale in Locale::ALL {
            assert_clean_localized_text("gs.name", ch.name(locale));
            assert_clean_localized_text("gs.summary", ch.summary(locale));
            assert_clean_localized_text("gs.opponent", ch.opponent_name(locale));
        }
    }
    for surv in gs.survival_challenges() {
        for locale in Locale::ALL {
            assert_clean_localized_text("surv.name", surv.name(locale));
            assert_clean_localized_text("surv.summary", surv.summary(locale));
            for round in &surv.rounds {
                assert_clean_localized_text("surv.round.opp", round.opponent_name(locale));
            }
        }
    }

    // 5. Shinra-8 Tournament + all 6 rounds.
    for locale in Locale::ALL {
        assert_clean_localized_text("tour.name", tour.name(locale));
        for round in tour.rounds() {
            assert_clean_localized_text("tour.stage", round.stage_name(locale));
            assert_clean_localized_text("tour.opp", round.opponent_name(locale));
        }
    }

    // 6. Career (12 Blood Ranks, 10 progression stages, and BloodRankInfo).
    let rank_info = blood_rank_info(&CareerProgress::new());
    for locale in Locale::ALL {
        assert_clean_localized_text("rank_info.title", rank_info.title(locale));
    }
    for rank in career.blood_ranks() {
        for locale in Locale::ALL {
            assert_clean_localized_text("blood_rank.title", rank.title(locale));
        }
    }
    for stage in career.region_progression() {
        for locale in Locale::ALL {
            assert_clean_localized_text("career_region.name", stage.name(locale));
        }
    }

    // 7. Banter (all 38 opponents in all 4 locales + legacy 2-locale JSON backward compatibility).
    for npc_id in banter.npc_ids() {
        let entry = banter.get(npc_id).unwrap();
        assert!(entry.zh_tw.is_some(), "banter '{npc_id}' missing zh-TW");
        assert!(entry.ja.is_some(), "banter '{npc_id}' missing ja");
        for locale in Locale::ALL {
            assert_clean_localized_text(
                &format!("banter:{npc_id}.intro ({})", locale.code()),
                banter.intro(npc_id, locale).unwrap(),
            );
            assert_clean_localized_text(
                &format!("banter:{npc_id}.win ({})", locale.code()),
                banter.player_win(npc_id, locale).unwrap(),
            );
            assert_clean_localized_text(
                &format!("banter:{npc_id}.loss ({})", locale.code()),
                banter.player_loss(npc_id, locale).unwrap(),
            );
        }
    }

    // Legacy 2-locale banter JSON without zh-TW/ja must still parse and fall back cleanly.
    let legacy_banter = BanterCatalog::from_json_str(
        r#"{
          "schema_version": 1,
          "entries": {
            "nene": {
              "zh-CN": { "intro": "你好", "player_win": "赢了", "player_loss": "输了" },
              "en": { "intro": "Hi", "player_win": "Won", "player_loss": "Lost" }
            }
          }
        }"#,
    )
    .expect("legacy 2-locale banter JSON must remain backward-compatible");
    assert_eq!(legacy_banter.intro("nene", Locale::ZhTw), Some("你好"));
    assert_eq!(legacy_banter.intro("nene", Locale::Ja), Some("Hi"));
}

// ===========================================================================
// 12. Wave 12: Offline Daily Seeded Challenge & Mako Draft Arena Tests
// ===========================================================================

#[test]
fn daily_challenge_date_validation_determinism_variety_4_locale_and_opening_games() {
    let cards = CardCatalog::embedded();
    let challengers = ChallengerCatalog::embedded();

    // 1. Calendar date validation (including leap-year edge cases).
    assert_eq!(validate_daily_date(20240229), Ok((2024, 2, 29)));
    assert_eq!(validate_daily_date(20000229), Ok((2000, 2, 29)));
    assert_eq!(validate_daily_date(20261208), Ok((2026, 12, 8)));
    assert_eq!(format_daily_date(20261208), "2026-12-08");

    for bad in [
        0, 19691231, 20260001, 20261301, 20260229, 21000229, 20260431, 20260631, 20260931,
        20261131, 20260100, 20260132,
    ] {
        assert_eq!(
            validate_daily_date(bad),
            Err(DailyError::InvalidDate(bad)),
            "expected date {bad} to be rejected"
        );
        assert!(generate_daily_challenge(bad).is_err());
    }

    // 2. Bit-for-bit determinism for the same date.
    let spec_a = generate_daily_challenge(20261208).unwrap();
    let spec_b = generate_daily_challenge(20261208).unwrap();
    assert_eq!(spec_a, spec_b);
    assert_eq!(spec_a.formatted_date(), "2026-12-08");

    let rec_a = create_daily_recorded_game_with_catalog(
        &spec_a,
        None,
        Player::P1,
        RulesVersion::TurnDrawV1,
        cards,
    )
    .unwrap();
    let rec_b = create_daily_recorded_game_with_catalog(
        &spec_b,
        None,
        Player::P1,
        RulesVersion::TurnDrawV1,
        cards,
    )
    .unwrap();
    assert_eq!(state_check(rec_a.game()), state_check(rec_b.game()));

    // Custom deck override works cleanly while keeping the day's board & opponent.
    let custom_deck = &cards.presets()[0].cards;
    let custom_game = create_daily_game(
        &spec_a,
        Some(custom_deck.as_slice()),
        Player::P1,
        RulesVersion::TurnDrawV1,
    )
    .unwrap();
    assert_eq!(custom_game.phase, Phase::Playing);
    assert!(!legal_moves(&custom_game, Player::P1).is_empty());

    // 3. Sweep 60 valid dates: verify variety across all 6 modifiers, legal decks, stabilized
    // openings, Replay v2 roundtrip, and non-empty 4-locale titles/summaries/opponent names.
    let mut seen_modifiers = std::collections::BTreeSet::new();
    let mut seen_opponents = std::collections::BTreeSet::new();
    let mut seen_decks = std::collections::BTreeSet::new();
    let mut dates = Vec::new();
    for day in 1..=31 {
        dates.push(20260100 + day);
    }
    for day in 1..=28 {
        dates.push(20260200 + day);
    }
    dates.push(20260301);

    for date in dates {
        let spec = generate_daily_challenge_with_catalog(date, cards, challengers).unwrap();
        seen_modifiers.insert(spec.modifier);
        seen_opponents.insert(spec.opponent_npc_id.clone());
        seen_decks.insert(spec.shared_deck.clone());

        validate_deck(&spec.shared_deck, cards)
            .unwrap_or_else(|e| panic!("date {date} shared_deck invalid: {e}"));
        validate_deck(&spec.opponent_deck, cards)
            .unwrap_or_else(|e| panic!("date {date} opponent_deck invalid: {e}"));
        assert!(
            spec.targets.bronze < spec.targets.silver && spec.targets.silver < spec.targets.gold
        );

        for locale in Locale::ALL {
            assert_clean_localized_text("daily.title", spec.title(locale));
            assert_clean_localized_text("daily.summary", spec.summary(locale));
            assert_clean_localized_text("daily.opponent", spec.opponent_name(locale));
        }

        let pos = create_daily_opening_position_with_catalog(
            &spec,
            None,
            Player::P1,
            RulesVersion::TurnDrawV1,
            cards,
        )
        .unwrap();
        let game = create_position_with_catalog(&pos, RulesVersion::TurnDrawV1, cards).unwrap();
        assert_eq!(game.phase, Phase::Playing);
        assert_eq!(game.no_turn_draw, spec.no_turn_draw);
        assert_eq!(
            game.hands[0].len(),
            OPENING_HAND_SIZE + spec.extra_opening_draws + spec.bonus_player_hand.len()
        );
        assert!(!legal_moves(&game, Player::P1).is_empty());

        let rec = create_daily_recorded_game_with_catalog(
            &spec,
            None,
            Player::P1,
            RulesVersion::TurnDrawV1,
            cards,
        )
        .unwrap();
        let replayed = replay_match_with_catalog(rec.replay(), cards).unwrap();
        assert_eq!(state_check(&replayed), state_check(rec.game()));
    }

    assert_eq!(
        seen_modifiers.len(),
        DailyModifierKind::ALL.len(),
        "expected all 6 daily modifiers to appear across 60 dates"
    );
    assert!(seen_opponents.len() >= 15);
    assert_eq!(seen_decks.len(), 60);

    // 4. Medal grading thresholds (requires victory).
    let targets = DailyTargets {
        bronze: 14,
        silver: 24,
        gold: 36,
    };
    assert_eq!(evaluate_daily_medal(false, 40, targets), None);
    assert_eq!(evaluate_daily_medal(true, 13, targets), None);
    assert_eq!(
        evaluate_daily_medal(true, 14, targets),
        Some(DailyMedal::Bronze)
    );
    assert_eq!(
        evaluate_daily_medal(true, 24, targets),
        Some(DailyMedal::Silver)
    );
    assert_eq!(
        evaluate_daily_medal(true, 36, targets),
        Some(DailyMedal::Gold)
    );
}

#[test]
fn draft_session_15_round_drafting_always_produces_legal_balanced_decks_across_many_seeds() {
    let cards = CardCatalog::embedded();

    // Determinism check: identical seed produces identical opening choices.
    let s1 = DraftSession::start(4242).unwrap();
    let s2 = DraftSession::start(4242).unwrap();
    assert_eq!(s1.snapshot(), s2.snapshot());
    assert_eq!(s1.current_choices().len(), DRAFT_CHOICES_PER_PICK);

    // Invalid choice index rejected without mutating state.
    let mut bad = DraftSession::start(4242).unwrap();
    assert_eq!(bad.pick(3), Err(DraftError::InvalidChoiceIndex(3)));
    assert_eq!(bad.drafted_deck().len(), 0);

    // Sweep 24 seeds × 4 pick policies = 96 full 15-round drafts!
    for seed_idx in 0..24_u32 {
        let seed = 1000 + seed_idx * 97;
        for policy in 0..4_usize {
            let mut session = DraftSession::start(seed).unwrap();
            for round in 1..=DRAFT_DECK_SIZE {
                let snap = session.snapshot();
                assert_eq!(snap.phase, DraftPhase::Drafting);
                assert_eq!(snap.status, DraftStatus::Drafting);
                assert_eq!(snap.pick_round, round);
                assert_eq!(snap.current_choices.len(), DRAFT_CHOICES_PER_PICK);
                // All 3 choices must be distinct numbered cards.
                assert_ne!(snap.current_choices[0], snap.current_choices[1]);
                assert_ne!(snap.current_choices[1], snap.current_choices[2]);
                assert_ne!(snap.current_choices[0], snap.current_choices[2]);
                for &cid in &snap.current_choices {
                    assert!(
                        (NUMBERED_CARD_MIN..=NUMBERED_CARD_MAX).contains(&cid),
                        "draft choice #{cid} outside numbered range"
                    );
                }

                let choice = match policy {
                    0 => 0,
                    1 => 1,
                    2 => 2,
                    _ => (round - 1) % DRAFT_CHOICES_PER_PICK,
                };
                session.pick(choice).unwrap();
            }

            let done_draft = session.snapshot();
            assert_eq!(done_draft.phase, DraftPhase::Battling);
            assert_eq!(done_draft.status, DraftStatus::InRun);
            assert_eq!(done_draft.drafted_deck.len(), DRAFT_DECK_SIZE);
            assert!(done_draft.current_choices.is_empty());
            assert!(done_draft.current_opponent.is_some());
            assert!(done_draft.game.is_some());

            // Must pass full Queen's Blood 15-card deck validation (Standard<=2, Legendary<=1).
            validate_deck(&done_draft.drafted_deck, cards).unwrap_or_else(|e| {
                panic!("drafted deck for seed={seed} policy={policy} failed validation: {e}")
            });

            // Balanced curve check: every drafted deck has at least 2 Rank-1 openings.
            let rank1_count = done_draft
                .drafted_deck
                .iter()
                .filter(|&&id| {
                    cards
                        .get(id)
                        .is_some_and(|c| c.placement == Placement::Normal && c.cost == 1)
                })
                .count();
            assert!(
                rank1_count >= 2,
                "seed={seed} policy={policy} drafted too few Rank-1 cards ({rank1_count})"
            );

            // Picking after drafting phase is rejected.
            assert_eq!(session.pick(0), Err(DraftError::NotDrafting));
        }
    }
}

#[test]
fn draft_session_5_win_clear_2_loss_elimination_and_serde_checkpoint_resume() {
    // Helper to finish the 15-round draft cleanly.
    fn finish_draft(seed: u32) -> DraftSession {
        let mut s = DraftSession::start(seed).unwrap();
        for i in 0..DRAFT_DECK_SIZE {
            if i == 7 {
                // Verify mid-draft checkpoint serialization & restoration!
                let json = serde_json::to_string(&s).unwrap();
                let restored: DraftSession = serde_json::from_str(&json).unwrap();
                assert_eq!(restored, s);
                s = restored;
            }
            s.pick(i % DRAFT_CHOICES_PER_PICK).unwrap();
        }
        s
    }

    // 1. Complete 5-Win Cleared path (driving games via mulligan/play/pass + mid-run serde resume).
    let mut champ = finish_draft(7001);
    let mut faced = std::collections::BTreeSet::new();
    for win_idx in 1..=DRAFT_TARGET_WINS {
        let opp = champ.current_opponent().unwrap().clone();
        assert_eq!(opp.match_index, win_idx);
        assert!(
            faced.insert(opp.npc_id.clone()),
            "draft run should not repeat opponent '{}'",
            opp.npc_id
        );
        for locale in Locale::ALL {
            assert_clean_localized_text("draft.opp.name", opp.name(locale));
        }

        // Verify fresh external match builder produces identical opening state_check.
        let fresh_rec = champ.create_current_match_recorded_game().unwrap();
        assert_eq!(
            state_check(fresh_rec.game()),
            state_check(champ.game().unwrap())
        );

        champ.mulligan(&[]).unwrap();
        assert_eq!(champ.mulligan(&[]), Err(DraftError::MulliganComplete));

        // P1 plays 1 legal card, then verify mid-battle serde checkpoint resume!
        let m = champ.moves()[0];
        champ.play(m.hand_index, m.row, m.col).unwrap();
        if win_idx == 2 {
            let json = serde_json::to_string(&champ).unwrap();
            let restored: DraftSession = serde_json::from_str(&json).unwrap();
            assert_eq!(restored, champ);
            assert_eq!(
                state_check(restored.game().unwrap()),
                state_check(champ.game().unwrap())
            );
            champ = restored;
        }

        // P2 passes, then P1 passes -> P1 wins the match!
        champ.pass().unwrap();
        let settled = champ.pass().unwrap();
        assert!(settled.match_settled);
        assert_eq!(settled.last_match_won, Some(true));
        assert_eq!(settled.wins, win_idx);
        assert_eq!(settled.losses, 0);
        assert!(settled.best_score > 0);
        assert_eq!(settled.history.len(), win_idx);

        if win_idx < DRAFT_TARGET_WINS {
            assert_eq!(settled.status, DraftStatus::InRun);
            assert!(settled.can_start_next_match);
            champ.start_next_match().unwrap();
        } else {
            assert_eq!(settled.status, DraftStatus::Cleared);
            assert_eq!(settled.phase, DraftPhase::Finished);
            assert!(!settled.can_start_next_match);
            assert_eq!(champ.start_next_match(), Err(DraftError::RunFinished));
        }
    }

    // 2. Complete 2-Loss Eliminated path (1 win + 2 losses via external result recording).
    let mut elim = finish_draft(8002);
    let s1 = elim
        .record_external_match_result(18, 12, Some(Player::P1))
        .unwrap();
    assert_eq!(s1.wins, 1);
    assert_eq!(s1.losses, 0);
    assert_eq!(s1.best_score, 18);
    assert_eq!(s1.status, DraftStatus::InRun);
    elim.start_next_match().unwrap();

    let s2 = elim
        .record_external_match_result(8, 22, Some(Player::P2))
        .unwrap();
    assert_eq!(s2.wins, 1);
    assert_eq!(s2.losses, 1);
    assert_eq!(s2.status, DraftStatus::InRun);
    elim.start_next_match().unwrap();

    // Draw also counts as non-win (2nd loss -> Eliminated).
    let s3 = elim.record_external_match_result(10, 10, None).unwrap();
    assert_eq!(s3.wins, 1);
    assert_eq!(s3.losses, 2);
    assert_eq!(s3.best_score, 18);
    assert_eq!(s3.status, DraftStatus::Eliminated);
    assert_eq!(s3.phase, DraftPhase::Finished);
    assert!(!s3.can_start_next_match);
    assert_eq!(s3.history.len(), 3);
    assert_eq!(elim.start_next_match(), Err(DraftError::RunFinished));

    // Final eliminated session serializes & restores cleanly.
    let final_json = serde_json::to_string(&elim).unwrap();
    let final_restored: DraftSession = serde_json::from_str(&final_json).unwrap();
    assert_eq!(final_restored, elim);
}
