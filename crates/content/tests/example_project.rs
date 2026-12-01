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
