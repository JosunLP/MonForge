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
}

#[test]
fn broken_abilities_and_items_are_reported() {
    let pack = ContentPack::from_json(
        "",
        r#"[{ "id": "x:empty", "name": "a" },
            { "id": "x:rain", "name": "b", "effects": [{ "kind": "entry_weather", "weather": "hail" }] }]"#,
        r#"[{ "id": "x:orb", "name": "c", "category": "held",
              "held": [{ "kind": "pinch_heal" }] },
            { "id": "x:fake", "name": "d", "category": "medicine", "usable_in_battle": true }]"#,
        r#"[{ "id": "x:a", "name": "a", "types": ["normal"],
              "base_stats": { "hp": 1, "attack": 1, "defense": 1, "sp_attack": 1, "sp_defense": 1, "speed": 1 },
              "growth_rate": "fast", "base_exp": 1, "catch_rate": 1,
              "learnset": [], "abilities": ["x:missing"] }]"#,
    )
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
