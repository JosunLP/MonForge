//! Property-style invariant checks: random legal play in every edition
//! (concept §16.2). Uses the engine's own PCG32 for reproducible cases.

use monforge_battle::{Battle, BattleFormat, BattleKind, ai::auto_replace};
use monforge_content::{ContentPack, ProjectConfig};
use monforge_domain::{ContentId, Creature};
use monforge_rules::{Compatibility, Edition, Rng, RuleProfile, factory::generate};
use std::path::PathBuf;

fn pack() -> ContentPack {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/starter-adventure");
    let cfg = ProjectConfig::load(&root.join("monforge.toml")).unwrap();
    ContentPack::load_dir(&root.join(&cfg.content.dir)).unwrap()
}

fn party(profile: &RuleProfile, pack: &ContentPack, rng: &mut Rng) -> Vec<Creature> {
    let species: Vec<&ContentId> = pack.species.keys().collect();
    let n = 1 + rng.below(4) as usize;
    (0..n)
        .map(|_| {
            let s = species[rng.below(species.len() as u32) as usize];
            let level = 1 + rng.below(60) as u8;
            generate(profile, pack, s, level, rng).unwrap()
        })
        .collect()
}

/// Checks every state invariant of a battle.
fn check(battle: &Battle, ctx: &str) {
    for side in 0..2u8 {
        let s = battle.side(side);
        for (i, c) in s.party.iter().enumerate() {
            assert!(c.hp() <= c.max_hp(), "{ctx}: hp above max at {side}/{i}");
            assert!(c.max_hp() > 0, "{ctx}: zero max hp");
            for m in &c.creature.moves {
                assert!(m.pp <= m.max_pp, "{ctx}: pp above max");
            }
            for st in c.stages {
                assert!((-6..=6).contains(&st), "{ctx}: stage {st} out of range");
            }
            for (_, layers) in &s.hazards {
                assert!(*layers <= 3, "{ctx}: too many hazard layers");
            }
        }
        let mut active = s.active.clone();
        active.sort_unstable();
        active.dedup();
        assert_eq!(
            active.len(),
            s.active.len(),
            "{ctx}: duplicate active member"
        );
    }
}

fn play(profile: &RuleProfile, pack: &ContentPack, seed: u64) -> Vec<String> {
    let mut rng = Rng::from_seed(seed);
    let format = match rng.below(3) {
        1 if profile.has_double_battles() => BattleFormat::Double,
        2 if profile.has_triple_battles() => BattleFormat::Triple,
        _ => BattleFormat::Single,
    };
    let mut a = party(profile, pack, &mut rng);
    let mut b = party(profile, pack, &mut rng);
    while a.len() < format.slots() {
        a.extend(party(profile, pack, &mut rng));
    }
    while b.len() < format.slots() {
        b.extend(party(profile, pack, &mut rng));
    }
    a.truncate(6);
    b.truncate(6);
    let (mut battle, events) = Battle::with_format(
        profile.clone(),
        pack,
        BattleKind::Trainer,
        format,
        [("A".into(), a), ("B".into(), b)],
        seed,
    )
    .unwrap();
    let mut log: Vec<String> = events.iter().map(|e| format!("{e:?}")).collect();
    let ctx = format!("{} seed {seed}", profile.edition);
    for _ in 0..150 {
        if battle.is_over() {
            break;
        }
        check(&battle, &ctx);
        let mut choices = Vec::new();
        for side in 0..2u8 {
            for pos in battle.live_slots(side) {
                let legal = battle.legal_actions(pos);
                if legal.is_empty() {
                    continue;
                }
                // Prefer moves so that battles progress.
                let moves: Vec<_> = legal
                    .iter()
                    .filter(|a| !matches!(a, monforge_battle::Action::Switch { .. }))
                    .cloned()
                    .collect();
                let pool = if moves.is_empty() || rng.below(10) == 0 {
                    &legal
                } else {
                    &moves
                };
                choices.push((pos, pool[rng.below(pool.len() as u32) as usize].clone()));
            }
        }
        let events = battle
            .play_turn_with(pack, choices)
            .unwrap_or_else(|e| panic!("{ctx}: legal action rejected: {e}"));
        log.extend(events.iter().map(|e| format!("{e:?}")));
        log.extend(
            auto_replace(&mut battle, 0)
                .iter()
                .map(|e| format!("{e:?}")),
        );
        log.extend(
            auto_replace(&mut battle, 1)
                .iter()
                .map(|e| format!("{e:?}")),
        );
        check(&battle, &ctx);
        // The battle state survives a save/load round trip unchanged.
        let json = serde_json::to_string(&battle).unwrap();
        let back: Battle = serde_json::from_str(&json).unwrap();
        assert_eq!(back, battle, "{ctx}: serde round trip changed the battle");
    }
    log
}

#[test]
fn random_battles_keep_state_invariants_in_every_edition() {
    let pack = pack();
    for edition in Edition::ALL {
        let profile = RuleProfile::new(edition, Compatibility::EditionAccurate);
        for seed in 0..16 {
            let log = play(&profile, &pack, seed);
            assert_eq!(
                log,
                play(&profile, &pack, seed),
                "{edition}: not deterministic"
            );
        }
    }
}
