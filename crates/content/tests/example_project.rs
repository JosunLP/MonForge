//! The shipped example project must always validate (concept §2.2:
//! every feature ships with an executable example).

use monforge_content::{ContentPack, ProjectConfig};
use std::path::PathBuf;

#[test]
fn starter_adventure_validates() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/starter-adventure");
    let cfg = ProjectConfig::load(&root.join("monforge.toml")).unwrap();
    assert_eq!(cfg.validate(), vec![]);
    let profile = cfg.rule_profile().unwrap();
    let pack = ContentPack::load_dir(&root.join(&cfg.content.dir)).unwrap();
    assert_eq!(pack.validate(&profile), vec![]);
    assert!(pack.species.len() >= 8);
    assert!(pack.abilities.len() >= 8);
    assert!(pack.items.len() >= 10);
    assert!(pack.maps.len() >= 4);
    assert!(pack.trainers.len() >= 2);
    let world = cfg.world.as_ref().expect("example has a world start");
    assert_eq!(pack.validate_start(world), vec![]);
}

#[test]
fn broken_maps_and_trainers_are_reported() {
    let pack = ContentPack::from_documents(&[
        (
            "species.json",
            r#"[{ "id": "x:a", "name": "a", "types": ["normal"],
                  "base_stats": { "hp": 9, "attack": 9, "defense": 9, "sp_attack": 9, "sp_defense": 9, "speed": 9 },
                  "growth_rate": "fast", "base_exp": 1, "catch_rate": 1, "learnset": [] }]"#,
        ),
        (
            "trainers.json",
            r#"[{ "id": "x:t", "name": "T", "double": true, "triple": true, "ai": "smart", "items": ["x:air"],
                  "party": [{ "species": "x:nope", "level": 0 }] }]"#,
        ),
        (
            "maps.json",
            r#"[{ "id": "x:m", "name": "m",
                  "tiles": ["TTTWT", "T..?T", "T.T"],
                  "warps": [{ "at": { "x": 1, "y": 1 }, "map": "x:gone", "to": { "x": 0, "y": 0 } }],
                  "npcs": [
                    { "id": "n", "at": { "x": 2, "y": 1 }, "trainer": "x:missing",
                      "script": [{ "op": "give_item", "item": "x:air" }, { "op": "battle", "trainer": "x:t" }, { "op": "shop", "items": [] },
                                 { "op": "move_tutor", "moves": ["x:gone"] }, { "op": "move_reminder" }] },
                    { "id": "n", "at": { "x": 9, "y": 9 } }
                  ],
                  "encounters": { "rate": 0, "slots": [{ "species": "x:a", "min_level": 5, "max_level": 2, "weight": 0 }] },
                  "connections": [{ "side": "up", "map": "x:void" }, { "side": "up", "map": "x:m" }],
                  "fly_point": { "x": 0, "y": 0 },
                  "encounter_tables": [
                    { "method": "surf", "rate": 5, "slots": [{ "species": "x:a", "min_level": 1, "max_level": 1, "weight": 1, "time": ["night"] }] },
                    { "method": "surf", "rate": 5, "slots": [{ "species": "x:a", "min_level": 1, "max_level": 1, "weight": 1, "swarm": true }] },
                    { "method": "rock_smash", "rate": 5, "slots": [{ "species": "x:a", "min_level": 1, "max_level": 1, "weight": 1 }] },
                    { "method": "headbutt", "rate": 5, "slots": [{ "species": "x:a", "min_level": 1, "max_level": 1, "weight": 1 }] }
                  ] }]"#,
        ),
    ])
    .unwrap();
    let rb = monforge_rules::RuleProfile::new(
        monforge_rules::Edition::RedBlue,
        monforge_rules::Compatibility::EditionAccurate,
    );
    let msgs: Vec<_> = pack.validate(&rb).into_iter().map(|d| d.message).collect();
    let has = |needle: &str| msgs.iter().any(|m| m.contains(needle));
    for needle in [
        "double battle needs at least two",
        "has no double battles",
        "unknown species `x:nope`",
        "level 0",
        "row 2 has a different length",
        "unknown tile `?`",
        "unknown map `x:gone`",
        "duplicate npc id `n`",
        "outside the map",
        "unknown trainer `x:missing`",
        "unknown item `x:air`",
        "encounter rate 0",
        "invalid encounter levels 5..=2",
        "weight must be above 0",
        "no tall grass",
        "a shop needs at least one item",
        "more than one Surf encounter table",
        "Surf encounters but no water",
        "has no time of day for encounter slots",
        "connection leads to unknown map `x:void`",
        "more than one connection to the Up side",
        "cannot connect to itself",
        "trainer bag references unknown item `x:air`",
        "either a double or a triple battle",
        "at least three party members",
        "has no triple battles",
        "has no rock smash encounters",
        "RockSmash encounters but no cracked rock",
        "has no headbutt trees",
        "has no swarms",
        "has no move tutors",
        "has no waterfalls (Gen 2+)",
        "fly point (0, 0) is not walkable",
        "a fly point needs an outdoor map",
        "has no move reminder",
    ] {
        assert!(has(needle), "missing `{needle}` in {msgs:?}");
    }
    assert!(matches!(
        ContentPack::from_documents(&[("monsters.json", "[]")]),
        Err(monforge_content::PackError::UnknownDocument(_))
    ));
}

#[test]
fn broken_abilities_and_items_are_reported() {
    let pack = ContentPack::from_documents(&[
        ("moves.json", r#"[{ "id": "x:rocks", "name": "r", "type": "rock", "category": "status",
              "pp": 20, "target": "field",
              "effects": [{ "kind": "set_hazard", "hazard": "stealth_rock" }] },
            { "id": "x:breeze", "name": "br", "type": "flying", "category": "status",
              "pp": 15, "target": "user",
              "effects": [{ "kind": "set_screen", "screen": "tailwind" }] },
            { "id": "x:thorns", "name": "th", "type": "poison", "category": "status",
              "pp": 20, "target": "field",
              "effects": [{ "kind": "set_hazard", "hazard": "toxic_spikes" }] },
            { "id": "x:trick", "name": "t", "type": "psychic", "category": "status",
              "pp": 10, "effects": [{ "kind": "swap_items" }] },
            { "id": "x:gastro", "name": "g", "type": "poison", "category": "status",
              "pp": 10, "effects": [{ "kind": "suppress_ability" }, { "kind": "set_ability", "ability": "x:none" }] }]"#),
        ("abilities.json", r#"[{ "id": "x:empty", "name": "a" },
            { "id": "x:rain", "name": "b", "effects": [{ "kind": "entry_weather", "weather": "hail" }] }]"#),
        ("items.json", r#"[{ "id": "x:orb", "name": "c", "category": "held",
              "held": [{ "kind": "pinch_heal" }] },
            { "id": "x:fake", "name": "d", "category": "medicine", "usable_in_battle": true }]"#),
        ("species.json", r#"[{ "id": "x:a", "name": "a", "types": ["normal"],
              "base_stats": { "hp": 1, "attack": 1, "defense": 1, "sp_attack": 1, "sp_defense": 1, "speed": 1 },
              "growth_rate": "fast", "base_exp": 1, "catch_rate": 1,
              "learnset": [], "abilities": ["x:missing"] }]"#),
    ])
    .unwrap();
    let gs = monforge_rules::RuleProfile::new(
        monforge_rules::Edition::GoldSilver,
        monforge_rules::Compatibility::EditionAccurate,
    );
    let msgs: Vec<_> = pack.validate(&gs).into_iter().map(|d| d.message).collect();
    let has = |needle: &str| msgs.iter().any(|m| m.contains(needle));
    assert!(has("at least one effect"), "{msgs:?}");
    assert!(has("weather Hail does not exist"), "{msgs:?}");
    assert!(has("pinch_heal needs an amount"), "{msgs:?}");
    assert!(has("usable_in_battle requires a use_effect"), "{msgs:?}");
    assert!(has("unknown ability `x:missing`"), "{msgs:?}");
    assert!(has("has no abilities"), "{msgs:?}");
    assert!(has("has no hazard StealthRock"), "{msgs:?}");
    assert!(has("has no hazard ToxicSpikes"), "{msgs:?}");
    assert!(has("has no side field Tailwind"), "{msgs:?}");
    assert!(has("cannot remove or swap items"), "{msgs:?}");
    assert!(has("cannot overwrite abilities"), "{msgs:?}");
}

#[test]
fn broken_references_are_reported() {
    let mut pack = ContentPack::default();
    let species: monforge_domain::SpeciesDef = serde_json::from_str(
        r#"{ "id": "x:a", "name": "a", "types": ["fairy"],
             "base_stats": { "hp": 1, "attack": 1, "defense": 1, "sp_attack": 1, "sp_defense": 1, "speed": 0 },
             "growth_rate": "fast", "base_exp": 1, "catch_rate": 1,
             "learnset": [[1, "x:missing"]], "evolves_at_level": [10, "x:nothing"] }"#,
    )
    .unwrap();
    pack.add_species(species).unwrap();
    let profile = monforge_rules::RuleProfile::new(
        monforge_rules::Edition::GoldSilver,
        monforge_rules::Compatibility::EditionAccurate,
    );
    let msgs: Vec<_> = pack
        .validate(&profile)
        .into_iter()
        .map(|d| d.message)
        .collect();
    assert!(msgs.iter().any(|m| m.contains("Fairy")));
    assert!(msgs.iter().any(|m| m.contains("unknown move `x:missing`")));
    assert!(
        msgs.iter()
            .any(|m| m.contains("unknown species `x:nothing`"))
    );
    assert!(msgs.iter().any(|m| m.contains("Speed")));
}

#[test]
fn broken_evolution_methods_are_reported() {
    let mut pack = ContentPack::default();
    let species: monforge_domain::SpeciesDef = serde_json::from_str(
        r#"{ "id": "x:a", "name": "a", "types": ["normal"],
             "base_stats": { "hp": 1, "attack": 1, "defense": 1, "sp_attack": 1, "sp_defense": 1, "speed": 1 },
             "growth_rate": "fast", "base_exp": 1, "catch_rate": 1, "learnset": [],
             "evolutions": [
               {"into": "x:a", "trigger": {"kind": "use_item", "item": "x:stone"}},
               {"into": "x:b", "trigger": {"kind": "level_up"},
                "conditions": [{"kind": "min_friendship", "value": 200},
                               {"kind": "knows_move", "move": "x:nope"}]},
               {"into": "x:a2", "trigger": {"kind": "level_up"},
                "spawn": {"species": "x:ghost", "consumes_item": "x:orb"}}
             ] }"#,
    )
    .unwrap();
    pack.add_species(species).unwrap();
    let red = monforge_rules::RuleProfile::new(
        monforge_rules::Edition::RedBlue,
        monforge_rules::Compatibility::EditionAccurate,
    );
    let msgs: Vec<_> = pack.validate(&red).into_iter().map(|d| d.message).collect();
    let has = |needle: &str| msgs.iter().any(|m| m.contains(needle));
    assert!(has("cannot evolve into itself"), "{msgs:?}");
    assert!(has("unknown item `x:stone`"), "{msgs:?}");
    assert!(has("unknown species `x:b`"), "{msgs:?}");
    assert!(has("unknown move `x:nope`"), "{msgs:?}");
    assert!(has("needs generation 4"), "{msgs:?}");
    assert!(has("needs generation 3"), "{msgs:?}");
    assert!(has("spawns unknown species `x:ghost`"), "{msgs:?}");
    assert!(has("unknown item `x:orb`"), "{msgs:?}");
}

#[test]
fn broken_breeding_data_is_reported() {
    let mut pack = ContentPack::default();
    let species: monforge_domain::SpeciesDef = serde_json::from_str(
        r#"{ "id": "x:a", "name": "a", "types": ["normal"],
             "base_stats": { "hp": 1, "attack": 1, "defense": 1, "sp_attack": 1, "sp_defense": 1, "speed": 1 },
             "growth_rate": "fast", "base_exp": 1, "catch_rate": 1, "learnset": [],
             "egg_groups": ["field", "ditto"], "egg_cycles": 0, "egg_moves": ["x:nope"],
             "breed_item": "x:smoke", "machine_moves": ["x:gone"], "tutor_moves": ["x:gone"] }"#,
    )
    .unwrap();
    pack.add_species(species).unwrap();
    let xy = monforge_rules::RuleProfile::new(
        monforge_rules::Edition::XY,
        monforge_rules::Compatibility::EditionAccurate,
    );
    let msgs: Vec<_> = pack.validate(&xy).into_iter().map(|d| d.message).collect();
    let has = |needle: &str| msgs.iter().any(|m| m.contains(needle));
    assert!(has("egg move references unknown move `x:nope`"), "{msgs:?}");
    assert!(has("stand alone"), "{msgs:?}");
    assert!(has("egg_cycles must be at least 1"), "{msgs:?}");
    assert!(has("unknown item `x:smoke`"), "{msgs:?}");
    assert!(has("breed_item needs a species that evolves"), "{msgs:?}");
    assert!(
        has("machine move references unknown move `x:gone`"),
        "{msgs:?}"
    );
    assert!(
        has("tutor move references unknown move `x:gone`"),
        "{msgs:?}"
    );
}

#[test]
fn localisation_is_complete_and_selectable() {
    use monforge_domain::Dex;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/starter-adventure");
    let cfg = ProjectConfig::load(&root.join("monforge.toml")).unwrap();
    let l10n = cfg.localization.clone().expect("example is localised");
    let mut pack = ContentPack::load_dir(&root.join(&cfg.content.dir)).unwrap();
    assert_eq!(pack.validate_strings(&l10n.languages), vec![]);
    assert_eq!(pack.text("map.lab"), None, "no language selected yet");
    pack.set_language("de");
    assert_eq!(pack.text("map.lab"), Some("Labor"));
    pack.set_language("en");
    assert_eq!(pack.text("map.lab"), Some("Lab"));
}

#[test]
fn missing_translations_are_reported() {
    let pack = ContentPack::from_documents(&[
        (
            "items.json",
            r#"[{ "id": "x:a", "name": "item.a", "category": "other" },
                { "id": "x:b", "name": "item.b", "category": "other" }]"#,
        ),
        ("strings.de.json", r#"{ "item.a": "A" }"#),
        (
            "maps.json",
            r#"[{ "id": "x:m", "name": "item.a", "tiles": ["."],
                  "npcs": [{ "id": "n", "at": { "x": 0, "y": 0 },
                    "script": [{ "op": "say", "text": "text.m.n.1" },
                               { "op": "say", "text": "Plain text needs no key." }] }] }]"#,
        ),
    ])
    .unwrap();
    let msgs: Vec<_> = pack
        .validate_strings(&["de".into(), "fr".into()])
        .into_iter()
        .map(|d| format!("{}: {}", d.location, d.message))
        .collect();
    assert_eq!(
        msgs,
        vec![
            "strings.de.json: missing translation for `item.b`".to_string(),
            "strings.de.json: missing translation for `text.m.n.1`".to_string(),
            "strings.fr.json: no strings file for language `fr`".to_string(),
        ]
    );
    assert!(monforge_content::strings_language("strings.pt-BR.json").is_some());
    assert!(monforge_content::strings_language("strings.german.json").is_none());
    assert!(ContentPack::from_documents(&[("strings.german.json", "{}")]).is_err());

    let mut cfg = ProjectConfig::parse(
        r#"
[game]
id = "org.example.x"
title = "X"
[rules]
profile = "gen6-xy"
[presentation]
profile = "advanced-pixel"
logical_resolution = [384, 216]
[platforms]
enabled = ["linux"]
[localization]
default = "fr"
languages = ["de", "english"]
"#,
    )
    .unwrap();
    let msgs: Vec<_> = cfg.validate().into_iter().map(|d| d.message).collect();
    assert!(
        msgs.iter().any(|m| m.contains("default language `fr`")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter()
            .any(|m| m.contains("`english` is not a language code")),
        "{msgs:?}"
    );
    cfg.localization = None;
    assert!(cfg.validate().is_empty());
}

#[test]
fn broken_aliases_are_reported() {
    let pack = ContentPack::from_documents(&[
        (
            "items.json",
            r#"[{ "id": "x:new", "name": "n", "category": "key" },
                { "id": "x:other", "name": "o", "category": "key" }]"#,
        ),
        (
            "aliases.json",
            r#"[{ "from": "x:other", "to": "x:new" },
                { "from": "x:old", "to": "x:gone" },
                { "from": "x:older", "to": "x:old" },
                { "from": "x:fine", "to": "x:new" }]"#,
        ),
    ])
    .unwrap();
    let profile = monforge_rules::RuleProfile::new(
        monforge_rules::Edition::XY,
        monforge_rules::Compatibility::EditionAccurate,
    );
    let diags = pack.validate(&profile);
    let at = |loc: &str, needle: &str| {
        diags
            .iter()
            .any(|d| d.location == loc && d.message.contains(needle))
    };
    assert!(at("x:other", "must not be existing content"), "{diags:?}");
    assert!(at("x:old", "`x:gone` does not exist"), "{diags:?}");
    assert!(at("x:older", "is itself an alias"), "{diags:?}");
    assert!(!diags.iter().any(|d| d.location == "x:fine"), "{diags:?}");
    assert!(matches!(
        ContentPack::from_documents(&[(
            "aliases.json",
            r#"[{ "from": "x:a", "to": "x:b" }, { "from": "x:a", "to": "x:c" }]"#
        )]),
        Err(monforge_content::PackError::Duplicate(_))
    ));
}

#[test]
fn generation_one_trapping_is_rejected() {
    let pack = ContentPack::from_documents(&[(
        "moves.json",
        r#"[{ "id": "x:wrap", "name": "w", "type": "normal", "category": "physical",
              "power": 15, "pp": 20, "effects": [{ "kind": "trap" }] }]"#,
    )])
    .unwrap();
    let rb = monforge_rules::RuleProfile::new(
        monforge_rules::Edition::RedBlue,
        monforge_rules::Compatibility::EditionAccurate,
    );
    assert!(pack.validate(&rb).iter().any(|d| {
        d.message
            .contains("partial trapping of Gen 1 is not supported")
    }));
}

#[test]
fn broken_ball_bonuses_are_reported() {
    let pack = ContentPack::from_documents(&[(
        "items.json",
        r#"[{ "id": "x:orb", "name": "o", "category": "ball", "usable_in_battle": true,
              "use_effect": { "kind": "ball", "modifier": 4096, "bonus": [
                { "kind": "target_type", "types": [], "modifier": 8192 },
                { "kind": "turns", "per_turn": 0, "max": 16384 },
                { "kind": "setting", "settings": [], "modifier": 8192 },
                { "kind": "caught", "modifier": 12288 } ] } },
            { "id": "x:cozy", "name": "c", "category": "ball", "usable_in_battle": true,
              "use_effect": { "kind": "ball", "modifier": 4096,
                "after_catch": [{ "kind": "heal" }] } },
            { "id": "x:master", "name": "m", "category": "ball", "usable_in_battle": true,
              "use_effect": { "kind": "ball", "bonus": [
                { "kind": "first_turn", "modifier": 8192 } ] } }]"#,
    )])
    .unwrap();
    let messages: Vec<String> = pack
        .validate(&monforge_rules::RuleProfile::new(
            monforge_rules::Edition::XY,
            monforge_rules::Compatibility::EditionAccurate,
        ))
        .into_iter()
        .map(|d| d.message)
        .collect();
    for expected in [
        "type bonus needs at least one type",
        "turn bonus needs per_turn > 0",
        "a ball that always catches cannot have bonuses",
        "setting bonus needs at least one setting",
    ] {
        assert!(
            messages.iter().any(|m| m.contains(expected)),
            "{expected}: {messages:?}"
        );
    }
    let rb = monforge_rules::RuleProfile::new(
        monforge_rules::Edition::RedBlue,
        monforge_rules::Compatibility::EditionAccurate,
    );
    assert!(
        pack.validate(&rb)
            .iter()
            .any(|d| d.message.contains("ball bonuses are not supported"))
    );
    assert!(
        pack.validate(&rb).iter().any(
            |d| d.location == "x:cozy" && d.message.contains("catch effects are not supported")
        )
    );
    let gs = monforge_rules::RuleProfile::new(
        monforge_rules::Edition::GoldSilver,
        monforge_rules::Compatibility::EditionAccurate,
    );
    assert!(
        pack.validate(&gs)
            .iter()
            .any(|d| d.message.contains("caught-species bonus needs Gen 3+"))
    );
}

#[test]
fn volatile_moves_are_rejected_before_their_generation() {
    let pack = ContentPack::from_documents(&[(
        "moves.json",
        r#"[{ "id": "x:taunt", "name": "t", "type": "dark", "category": "status",
              "power": 0, "pp": 20, "effects": [{ "kind": "taunt" }] },
            { "id": "x:torment", "name": "t", "type": "dark", "category": "status",
              "power": 0, "pp": 15, "effects": [{ "kind": "torment" }] },
            { "id": "x:curse", "name": "c", "type": "ghost", "category": "status",
              "power": 0, "pp": 10, "target": "user", "effects": [{ "kind": "curse" }] },
            { "id": "x:disable", "name": "d", "type": "normal", "category": "status",
              "power": 0, "pp": 20, "effects": [{ "kind": "disable" }] },
            { "id": "x:glare", "name": "g", "type": "normal", "category": "status",
              "power": 0, "pp": 5, "effects": [{ "kind": "block_escape" }] },
            { "id": "x:imprison", "name": "i", "type": "psychic", "category": "status",
              "power": 0, "pp": 10, "target": "user", "effects": [{ "kind": "imprison" }] },
            { "id": "x:root", "name": "r", "type": "grass", "category": "status",
              "power": 0, "pp": 20, "target": "user", "effects": [{ "kind": "root" }] },
            { "id": "x:spin", "name": "s", "type": "normal", "category": "physical",
              "power": 20, "pp": 40, "effects": [{ "kind": "clear_hazards" }] }]"#,
    )])
    .unwrap();
    let messages = |e| -> Vec<String> {
        pack.validate(&monforge_rules::RuleProfile::new(
            e,
            monforge_rules::Compatibility::EditionAccurate,
        ))
        .into_iter()
        .map(|d| d.message)
        .collect()
    };
    let rb = messages(monforge_rules::Edition::RedBlue);
    for expected in [
        "no taunt",
        "no torment",
        "no curse",
        "no imprison",
        "no rooting",
        "no hazard clearing",
        "no escape blocking",
    ] {
        assert!(
            rb.iter().any(|m| m.contains(expected)),
            "{expected}: {rb:?}"
        );
    }
    let gs = messages(monforge_rules::Edition::GoldSilver);
    assert!(gs.iter().any(|m| m.contains("no taunt")));
    assert!(!gs.iter().any(|m| m.contains("no curse")));
    assert!(messages(monforge_rules::Edition::RubySapphire).is_empty());
}

#[test]
fn weather_heal_abilities_are_checked() {
    let pack = ContentPack::from_documents(&[(
        "abilities.json",
        r#"[{ "id": "x:dish", "name": "d", "effects": [
              { "kind": "weather_heal", "weather": "rain", "denominator": 0 } ] },
            { "id": "x:musk", "name": "m", "effects": [
              { "kind": "encounter_rate", "percent": 0 } ] }]"#,
    )])
    .unwrap();
    let messages: Vec<String> = pack
        .validate(&monforge_rules::RuleProfile::new(
            monforge_rules::Edition::XY,
            monforge_rules::Compatibility::EditionAccurate,
        ))
        .into_iter()
        .map(|d| d.message)
        .collect();
    assert!(
        messages
            .iter()
            .any(|m| m.contains("weather heal denominator must not be 0")),
        "{messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|m| m.contains("encounter rate percent must be > 0")),
        "{messages:?}"
    );
}

#[test]
fn charging_moves_are_checked() {
    let pack = ContentPack::from_documents(&[(
        "moves.json",
        r#"[{ "id": "x:calm", "name": "c", "type": "normal", "category": "status",
              "power": 0, "pp": 10, "effects": [{ "kind": "charge" }] },
            { "id": "x:beam", "name": "b", "type": "grass", "category": "special",
              "power": 120, "pp": 10, "effects": [{ "kind": "charge", "skip_in": "sun" }] },
            { "id": "x:dive", "name": "d", "type": "water", "category": "physical",
              "power": 80, "pp": 10, "effects": [{ "kind": "charge", "vanish": "underwater" }] },
            { "id": "x:gust", "name": "g", "type": "flying", "category": "special",
              "power": 40, "pp": 35, "effects": [{ "kind": "hits_vanished", "vanish": "air", "double": true }] }]"#,
    )])
    .unwrap();
    let messages = |e| -> Vec<String> {
        pack.validate(&monforge_rules::RuleProfile::new(
            e,
            monforge_rules::Compatibility::EditionAccurate,
        ))
        .into_iter()
        .map(|d| d.message)
        .collect()
    };
    let xy = messages(monforge_rules::Edition::XY);
    assert!(
        xy.iter()
            .any(|m| m.contains("a charging move must deal damage"))
    );
    assert_eq!(xy.len(), 1, "{xy:?}");
    let rb = messages(monforge_rules::Edition::RedBlue);
    assert!(
        rb.iter().any(|m| m.contains("weather Sun does not exist")),
        "{rb:?}"
    );
    assert!(
        rb.iter().any(|m| m.contains("reach vanished creatures")),
        "{rb:?}"
    );
    let gs = messages(monforge_rules::Edition::GoldSilver);
    assert!(gs.iter().any(|m| m.contains("no diving")), "{gs:?}");
    assert!(!gs.iter().any(|m| m.contains("reach vanished")), "{gs:?}");
}

#[test]
fn field_clearing_needs_generation_four() {
    let pack = ContentPack::from_documents(&[(
        "moves.json",
        r#"[{ "id": "x:fog", "name": "f", "type": "flying", "category": "status",
              "power": 0, "pp": 15, "effects": [{ "kind": "clear_field" }] },
            { "id": "x:chase", "name": "c", "type": "normal", "category": "physical",
              "power": 40, "pp": 20, "effects": [{ "kind": "pursuit" }] }]"#,
    )])
    .unwrap();
    let messages = |e| -> Vec<String> {
        pack.validate(&monforge_rules::RuleProfile::new(
            e,
            monforge_rules::Compatibility::EditionAccurate,
        ))
        .into_iter()
        .map(|d| d.message)
        .collect()
    };
    assert!(
        messages(monforge_rules::Edition::RubySapphire)
            .iter()
            .any(|m| m.contains("no field clearing"))
    );
    assert!(messages(monforge_rules::Edition::DiamondPearl).is_empty());
    assert!(
        messages(monforge_rules::Edition::RedBlue)
            .iter()
            .any(|m| m.contains("no pursuit moves"))
    );
}

#[test]
fn broken_random_and_wait_steps_are_reported() {
    let pack = ContentPack::from_documents(&[(
        "maps.json",
        r#"[{ "id": "x:room", "name": "r", "tiles": ["..", ".."], "npcs": [
              { "id": "a", "at": { "x": 0, "y": 0 }, "script": [
                { "op": "random_var", "var": "v", "min": 5, "max": 1 },
                { "op": "wait", "millis": 0 },
                { "op": "reset_trainer", "trainer": "x:nobody" },
                { "op": "friendship", "amount": 0 },
                { "op": "if_time" },
                { "op": "if_time", "seasons": ["winter"] } ] } ] }]"#,
    )])
    .unwrap();
    let messages: Vec<String> = pack
        .validate(&monforge_rules::RuleProfile::new(
            monforge_rules::Edition::XY,
            monforge_rules::Compatibility::EditionAccurate,
        ))
        .into_iter()
        .map(|d| d.message)
        .collect();
    for expected in [
        "random_var needs min ≤ max",
        "if_time needs times, weekdays or seasons",
        "has no seasons",
        "wait needs 1 to 60000",
        "unknown trainer `x:nobody`",
        "a friendship change must not be 0",
    ] {
        assert!(
            messages.iter().any(|m| m.contains(expected)),
            "{expected}: {messages:?}"
        );
    }
}

#[test]
fn broken_friendship_items_are_reported() {
    let pack = ContentPack::from_documents(&[(
        "items.json",
        r#"[{ "id": "x:empty_treat", "name": "t", "category": "other",
              "use_effect": { "kind": "treat" } },
            { "id": "x:loose", "name": "l", "category": "other", "friendship": 5 }]"#,
    )])
    .unwrap();
    let messages = |e| -> Vec<String> {
        pack.validate(&monforge_rules::RuleProfile::new(
            e,
            monforge_rules::Compatibility::EditionAccurate,
        ))
        .into_iter()
        .map(|d| d.message)
        .collect()
    };
    let xy = messages(monforge_rules::Edition::XY);
    for expected in [
        "a treat needs a friendship change",
        "a friendship change needs a use effect",
    ] {
        assert!(
            xy.iter().any(|m| m.contains(expected)),
            "{expected}: {xy:?}"
        );
    }
    let rb = messages(monforge_rules::Edition::RedBlue);
    assert!(rb.iter().any(|m| m.contains("has no friendship")), "{rb:?}");
}

#[test]
fn free_switch_items_need_generation_four() {
    let pack = ContentPack::from_documents(&[(
        "items.json",
        r#"[{ "id": "x:shell", "name": "s", "category": "held",
              "held": [{ "kind": "free_switch" }] }]"#,
    )])
    .unwrap();
    let messages = |e| -> Vec<String> {
        pack.validate(&monforge_rules::RuleProfile::new(
            e,
            monforge_rules::Compatibility::EditionAccurate,
        ))
        .into_iter()
        .map(|d| d.message)
        .collect()
    };
    assert!(
        messages(monforge_rules::Edition::Emerald)
            .iter()
            .any(|m| m.contains("no free_switch items"))
    );
    assert!(messages(monforge_rules::Edition::DiamondPearl).is_empty());
}

#[test]
fn friendship_boosts_need_generation_three() {
    let pack = ContentPack::from_documents(&[(
        "items.json",
        r#"[{ "id": "x:bell", "name": "b", "category": "held",
              "held": [{ "kind": "friendship_boost", "percent": 150 }] },
            { "id": "x:cozy", "name": "c", "category": "ball",
              "use_effect": { "kind": "ball",
                "after_catch": [{ "kind": "friendship_bonus", "amount": 1 }] } },
            { "id": "x:mute", "name": "m", "category": "held",
              "held": [{ "kind": "friendship_boost", "percent": 0 }] }]"#,
    )])
    .unwrap();
    let messages = |e| -> Vec<String> {
        pack.validate(&monforge_rules::RuleProfile::new(
            e,
            monforge_rules::Compatibility::EditionAccurate,
        ))
        .into_iter()
        .map(|d| d.message)
        .collect()
    };
    let gs = messages(monforge_rules::Edition::GoldSilver);
    for expected in ["no friendship boost items", "no friendship bonus balls"] {
        assert!(
            gs.iter().any(|m| m.contains(expected)),
            "{expected}: {gs:?}"
        );
    }
    let em = messages(monforge_rules::Edition::Emerald);
    assert_eq!(em.len(), 1, "{em:?}");
    assert!(em[0].contains("percent must be above 0"));
}

#[test]
fn pivot_moves_need_generation_four_and_damage() {
    let pack = ContentPack::from_documents(&[(
        "moves.json",
        r#"[{ "id": "x:zip", "name": "z", "type": "bug", "category": "physical",
              "power": 70, "pp": 20, "effects": [{ "kind": "pivot" }] },
            { "id": "x:hop", "name": "h", "type": "normal", "category": "status",
              "power": 0, "pp": 20, "effects": [{ "kind": "pivot" }] }]"#,
    )])
    .unwrap();
    let messages = |e| -> Vec<String> {
        pack.validate(&monforge_rules::RuleProfile::new(
            e,
            monforge_rules::Compatibility::EditionAccurate,
        ))
        .into_iter()
        .map(|d| d.message)
        .collect()
    };
    let em = messages(monforge_rules::Edition::Emerald);
    assert_eq!(
        em.iter().filter(|m| m.contains("no pivot moves")).count(),
        2,
        "{em:?}"
    );
    let dp = messages(monforge_rules::Edition::DiamondPearl);
    assert_eq!(dp.len(), 1, "{dp:?}");
    assert!(dp[0].contains("a pivot move must deal damage"));
}

#[test]
fn friendship_steps_need_generation_two() {
    let pack = ContentPack::from_documents(&[(
        "maps.json",
        r#"[{ "id": "x:room", "name": "r", "tiles": ["..", ".."], "npcs": [
              { "id": "a", "at": { "x": 0, "y": 0 }, "script": [
                { "op": "friendship", "amount": 3 } ] } ] }]"#,
    )])
    .unwrap();
    let messages = |e| -> Vec<String> {
        pack.validate(&monforge_rules::RuleProfile::new(
            e,
            monforge_rules::Compatibility::EditionAccurate,
        ))
        .into_iter()
        .map(|d| d.message)
        .collect()
    };
    let rb = messages(monforge_rules::Edition::RedBlue);
    assert!(rb.iter().any(|m| m.contains("no friendship")), "{rb:?}");
    assert!(messages(monforge_rules::Edition::GoldSilver).is_empty());
}

#[test]
fn fixed_abilities_cannot_be_handed_out() {
    let pack = ContentPack::from_documents(&[
        (
            "moves.json",
            r#"[{ "id": "x:entrain", "name": "e", "type": "normal", "category": "status",
                  "pp": 10, "effects": [{ "kind": "set_ability", "ability": "x:core" }] }]"#,
        ),
        (
            "abilities.json",
            r#"[{ "id": "x:core", "name": "k", "fixed": true,
                  "effects": [{ "kind": "crit_immunity" }] }]"#,
        ),
    ])
    .unwrap();
    let messages: Vec<String> = pack
        .validate(&monforge_rules::RuleProfile::new(
            monforge_rules::Edition::XY,
            monforge_rules::Compatibility::EditionAccurate,
        ))
        .into_iter()
        .map(|d| d.message)
        .collect();
    assert!(
        messages
            .iter()
            .any(|m| m.contains("fixed ability `x:core` cannot be handed out")),
        "{messages:?}"
    );
}

#[test]
fn egg_charms_need_black2_white2() {
    let pack = ContentPack::from_documents(&[(
        "items.json",
        r#"[{ "id": "x:charm", "name": "c", "category": "key", "charms": ["eggs"] }]"#,
    )])
    .unwrap();
    let messages = |e| -> Vec<String> {
        pack.validate(&monforge_rules::RuleProfile::new(
            e,
            monforge_rules::Compatibility::EditionAccurate,
        ))
        .into_iter()
        .map(|d| d.message)
        .collect()
    };
    let bw = messages(monforge_rules::Edition::BlackWhite);
    assert!(bw.iter().any(|m| m.contains("charms are not")), "{bw:?}");
    let b2 = messages(monforge_rules::Edition::Black2White2);
    assert!(!b2.iter().any(|m| m.contains("charms are not")), "{b2:?}");
}

#[test]
fn broken_key_bindings_are_reported() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/starter-adventure");
    let mut cfg = ProjectConfig::load(&root.join("monforge.toml")).unwrap();
    assert!(cfg.validate().is_empty());
    let keys = &mut cfg.input.keys;
    keys.insert("jump".into(), vec!["Space".into()]);
    keys.insert("confirm".into(), vec!["KeyK".into(), "Hyper".into()]);
    keys.insert("back".into(), vec!["KeyK".into()]);
    keys.insert("up".into(), vec![]);
    let msgs: Vec<_> = cfg.validate().into_iter().map(|d| d.message).collect();
    let has = |needle: &str| msgs.iter().any(|m| m.contains(needle));
    assert!(has("unknown action `jump`"), "{msgs:?}");
    assert!(has("unknown key `Hyper`"), "{msgs:?}");
    assert!(has("bound to both `back` and `confirm`"), "{msgs:?}");
    assert!(has("`up` needs at least one key"), "{msgs:?}");
}

#[test]
fn dark_maps_exist_only_until_gen_four() {
    let pack = ContentPack::from_documents(&[(
        "maps.json",
        r#"[{ "id": "x:cave", "name": "c", "tiles": ["..."], "dark": true, "weather": "rain" }]"#,
    )])
    .unwrap();
    let check = |edition| {
        let p = monforge_rules::RuleProfile::new(
            edition,
            monforge_rules::Compatibility::EditionAccurate,
        );
        pack.validate(&p)
            .into_iter()
            .any(|d| d.message.contains("has no dark maps"))
    };
    assert!(!check(monforge_rules::Edition::Platinum));
    assert!(check(monforge_rules::Edition::BlackWhite));
    let p = monforge_rules::RuleProfile::new(
        monforge_rules::Edition::Crystal,
        monforge_rules::Compatibility::EditionAccurate,
    );
    assert!(
        pack.validate(&p)
            .iter()
            .any(|d| d.message.contains("has no overworld weather (Gen 3+)"))
    );
}
