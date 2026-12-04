//! Evolution triggers and conditions per generation (concept §8.8).

use monforge_domain::{
    ContentId, Creature, DayPhase, Dex, EvolutionCondition as C, EvolutionMethod, EvolutionSpawn,
    EvolutionTrigger as T, Gender, GrowthRate, ItemDef, MoveCategory, MoveDef, MoveTarget,
    SpeciesDef, StatBlock, StatRelation, TimeOfDay, Type,
};
use monforge_rules::evolution::{
    EvolutionContext, apply_evolution, creature_stats, find_evolution, friendship_change,
    friendship_on_faint, friendship_on_level_up, friendship_step_interval, gain_friendship,
    method_generation, spawn_creature,
};
use monforge_rules::{Compatibility, Edition, Rng, RuleProfile, factory::generate};
use std::collections::BTreeMap;

#[derive(Default)]
struct TestDex {
    species: BTreeMap<ContentId, SpeciesDef>,
    moves: BTreeMap<ContentId, MoveDef>,
    items: BTreeMap<ContentId, ItemDef>,
}

impl Dex for TestDex {
    fn species(&self, id: &ContentId) -> Option<&SpeciesDef> {
        self.species.get(id)
    }
    fn move_def(&self, id: &ContentId) -> Option<&MoveDef> {
        self.moves.get(id)
    }
    fn item(&self, id: &ContentId) -> Option<&ItemDef> {
        self.items.get(id)
    }
}

fn id(s: &str) -> ContentId {
    ContentId::new(format!("t:{s}")).unwrap()
}

fn species(name: &str, evolutions: Vec<EvolutionMethod>) -> SpeciesDef {
    SpeciesDef {
        id: id(name),
        name: name.into(),
        types: vec![Type::Normal],
        base_stats: StatBlock::uniform(50),
        growth_rate: GrowthRate::MediumFast,
        base_exp: 50,
        catch_rate: 100,
        female_eighths: Some(4),
        learnset: vec![(1, id("tap"))],
        abilities: vec![],
        evolves_at_level: None,
        evolutions,
        egg_groups: Vec::new(),
        egg_cycles: 20,
        egg_moves: Vec::new(),
        breed_item: None,
        machine_moves: Vec::new(),
        tutor_moves: Vec::new(),
    }
}

fn method(into: &str, trigger: T, conditions: Vec<C>) -> EvolutionMethod {
    EvolutionMethod {
        into: id(into),
        trigger,
        conditions,
        spawn: None,
    }
}

fn dex(evolutions: Vec<EvolutionMethod>) -> TestDex {
    let mut d = TestDex::default();
    d.moves.insert(
        id("tap"),
        MoveDef {
            id: id("tap"),
            name: "tap".into(),
            ty: Type::Normal,
            category: MoveCategory::Physical,
            power: 40,
            accuracy: Some(100),
            pp: 30,
            priority: 0,
            target: MoveTarget::Opponent,
            makes_contact: true,
            sound: false,
            effects: vec![],
            field: None,
        },
    );
    let targets: Vec<String> = evolutions
        .iter()
        .map(|m| m.into.name().to_string())
        .collect();
    d.species.insert(id("base"), species("base", evolutions));
    for t in targets {
        d.species.insert(id(&t), species(&t, vec![]));
    }
    d
}

fn profile(edition: Edition) -> RuleProfile {
    RuleProfile::new(edition, Compatibility::EditionAccurate)
}

fn creature(p: &RuleProfile, d: &TestDex, level: u8) -> Creature {
    generate(p, d, &id("base"), level, &mut Rng::from_seed(3)).unwrap()
}

fn evolves(
    p: &RuleProfile,
    d: &TestDex,
    c: &Creature,
    trigger: &T,
    ctx: &EvolutionContext,
) -> Option<String> {
    find_evolution(p, d, c, trigger, ctx).map(|m| m.into.name().to_string())
}

#[test]
fn level_up_needs_the_level() {
    let d = dex(vec![method(
        "big",
        T::LevelUp,
        vec![C::MinLevel { level: 20 }],
    )]);
    let p = profile(Edition::RedBlue);
    let ctx = EvolutionContext::default();
    assert_eq!(
        evolves(&p, &d, &creature(&p, &d, 19), &T::LevelUp, &ctx),
        None
    );
    assert_eq!(
        evolves(&p, &d, &creature(&p, &d, 20), &T::LevelUp, &ctx).as_deref(),
        Some("big")
    );
    // A level-up method never fires for an item or trade.
    assert_eq!(
        evolves(&p, &d, &creature(&p, &d, 20), &T::Trade, &ctx),
        None
    );
}

#[test]
fn items_must_match() {
    let stone = T::UseItem { item: id("stone") };
    let d = dex(vec![method("lit", stone.clone(), vec![])]);
    let p = profile(Edition::RedBlue);
    let c = creature(&p, &d, 5);
    let ctx = EvolutionContext::default();
    assert_eq!(evolves(&p, &d, &c, &stone, &ctx).as_deref(), Some("lit"));
    let other = T::UseItem { item: id("pebble") };
    assert_eq!(evolves(&p, &d, &c, &other, &ctx), None);
}

#[test]
fn friendship_and_time_exist_from_generation_two() {
    let d = dex(vec![
        method(
            "sun",
            T::LevelUp,
            vec![
                C::MinFriendship { value: 220 },
                C::TimeOfDay {
                    phase: DayPhase::Day,
                },
            ],
        ),
        method(
            "moon",
            T::LevelUp,
            vec![
                C::MinFriendship { value: 220 },
                C::TimeOfDay {
                    phase: DayPhase::Night,
                },
            ],
        ),
    ]);
    let gen2 = profile(Edition::GoldSilver);
    let mut c = creature(&gen2, &d, 10);
    c.friendship = 220;
    let at = |hour| EvolutionContext {
        time: Some(TimeOfDay::from_hour(hour)),
        ..EvolutionContext::default()
    };
    assert_eq!(
        evolves(&gen2, &d, &c, &T::LevelUp, &at(8)).as_deref(),
        Some("sun")
    );
    assert_eq!(
        evolves(&gen2, &d, &c, &T::LevelUp, &at(12)).as_deref(),
        Some("sun")
    );
    assert_eq!(
        evolves(&gen2, &d, &c, &T::LevelUp, &at(18)).as_deref(),
        Some("moon")
    );
    assert_eq!(
        evolves(&gen2, &d, &c, &T::LevelUp, &at(3)).as_deref(),
        Some("moon")
    );
    // Without a clock no time-bound method applies.
    assert_eq!(
        evolves(&gen2, &d, &c, &T::LevelUp, &EvolutionContext::default()),
        None
    );
    c.friendship = 219;
    assert_eq!(evolves(&gen2, &d, &c, &T::LevelUp, &at(12)), None);
    // Generation 1 has neither friendship nor a clock.
    let gen1 = profile(Edition::Yellow);
    let mut old = creature(&gen1, &d, 10);
    old.friendship = 255;
    assert_eq!(evolves(&gen1, &d, &old, &T::LevelUp, &at(12)), None);
}

#[test]
fn time_of_day_uses_generation_two_boundaries() {
    assert_eq!(TimeOfDay::from_hour(3), TimeOfDay::Night);
    assert_eq!(TimeOfDay::from_hour(4), TimeOfDay::Morning);
    assert_eq!(TimeOfDay::from_hour(9), TimeOfDay::Morning);
    assert_eq!(TimeOfDay::from_hour(10), TimeOfDay::Day);
    assert_eq!(TimeOfDay::from_hour(17), TimeOfDay::Day);
    assert_eq!(TimeOfDay::from_hour(18), TimeOfDay::Night);
}

#[test]
fn held_item_trade_is_consumed() {
    let d = dex(vec![method(
        "coat",
        T::Trade,
        vec![C::HoldsItem { item: id("coat") }],
    )]);
    let p = profile(Edition::Crystal);
    let mut c = creature(&p, &d, 30);
    let ctx = EvolutionContext::default();
    assert_eq!(evolves(&p, &d, &c, &T::Trade, &ctx), None);
    c.held_item = Some(id("coat"));
    let m = find_evolution(&p, &d, &c, &T::Trade, &ctx).unwrap();
    assert!(apply_evolution(&p, &d, &mut c, &m));
    assert_eq!(c.species, id("coat"));
    assert_eq!(c.held_item, None);
}

#[test]
fn stat_branches_follow_attack_and_defense() {
    let d = dex(vec![
        method(
            "atk",
            T::LevelUp,
            vec![
                C::MinLevel { level: 20 },
                C::Stats {
                    relation: StatRelation::AttackHigher,
                },
            ],
        ),
        method(
            "def",
            T::LevelUp,
            vec![
                C::MinLevel { level: 20 },
                C::Stats {
                    relation: StatRelation::DefenseHigher,
                },
            ],
        ),
        method(
            "eq",
            T::LevelUp,
            vec![
                C::MinLevel { level: 20 },
                C::Stats {
                    relation: StatRelation::Equal,
                },
            ],
        ),
    ]);
    let p = profile(Edition::GoldSilver);
    let mut c = creature(&p, &d, 20);
    c.ivs.attack = 15;
    c.ivs.defense = 0;
    let ctx = EvolutionContext::default();
    assert_eq!(
        evolves(&p, &d, &c, &T::LevelUp, &ctx).as_deref(),
        Some("atk")
    );
    c.ivs.attack = 0;
    c.ivs.defense = 15;
    assert_eq!(
        evolves(&p, &d, &c, &T::LevelUp, &ctx).as_deref(),
        Some("def")
    );
    c.ivs.defense = 0;
    c.evs = StatBlock::default();
    assert_eq!(
        evolves(&p, &d, &c, &T::LevelUp, &ctx).as_deref(),
        Some("eq")
    );
}

#[test]
fn personality_branches_from_generation_three() {
    let d = dex(vec![
        method(
            "low",
            T::LevelUp,
            vec![C::MinLevel { level: 7 }, C::PersonalityLow],
        ),
        method(
            "high",
            T::LevelUp,
            vec![C::MinLevel { level: 7 }, C::PersonalityHigh],
        ),
    ]);
    let p = profile(Edition::Emerald);
    let mut c = creature(&p, &d, 7);
    let ctx = EvolutionContext::default();
    c.identity.personality = 4 << 16;
    assert_eq!(
        evolves(&p, &d, &c, &T::LevelUp, &ctx).as_deref(),
        Some("low")
    );
    c.identity.personality = 15 << 16;
    assert_eq!(
        evolves(&p, &d, &c, &T::LevelUp, &ctx).as_deref(),
        Some("high")
    );
    assert_eq!(
        evolves(&profile(Edition::Crystal), &d, &c, &T::LevelUp, &ctx),
        None
    );
}

#[test]
fn generation_four_conditions() {
    let d = dex(vec![
        method(
            "moved",
            T::LevelUp,
            vec![
                C::KnowsMove { r#move: id("tap") },
                C::Gender {
                    gender: Gender::Female,
                },
            ],
        ),
        method(
            "cave",
            T::LevelUp,
            vec![C::AtLocation {
                map: "t:cave*".into(),
            }],
        ),
        method(
            "pal",
            T::LevelUp,
            vec![C::PartyHas {
                species: id("friend"),
            }],
        ),
    ]);
    let p = profile(Edition::Platinum);
    let mut c = creature(&p, &d, 10);
    c.identity.gender = Gender::Male;
    let mut ctx = EvolutionContext::default();
    assert_eq!(evolves(&p, &d, &c, &T::LevelUp, &ctx), None);
    ctx.location = Some("t:cave_b2");
    assert_eq!(
        evolves(&p, &d, &c, &T::LevelUp, &ctx).as_deref(),
        Some("cave")
    );
    ctx.location = Some("t:field");
    ctx.party = vec![(id("friend"), vec![Type::Water])];
    assert_eq!(
        evolves(&p, &d, &c, &T::LevelUp, &ctx).as_deref(),
        Some("pal")
    );
    c.identity.gender = Gender::Female;
    assert_eq!(
        evolves(&p, &d, &c, &T::LevelUp, &ctx).as_deref(),
        Some("moved")
    );
    // Not before generation 4.
    assert_eq!(
        evolves(&profile(Edition::Emerald), &d, &c, &T::LevelUp, &ctx),
        None
    );
}

#[test]
fn paired_trade_and_move_types_from_generation_five() {
    let pair = method(
        "pair",
        T::Trade,
        vec![C::TradedFor {
            species: id("partner"),
        }],
    );
    let fairy = method(
        "fae",
        T::LevelUp,
        vec![C::KnowsMoveOfType {
            r#type: Type::Fairy,
        }],
    );
    assert_eq!(method_generation(&pair), 5);
    assert_eq!(method_generation(&fairy), 6);
    let d = dex(vec![pair]);
    let p = profile(Edition::BlackWhite);
    let c = creature(&p, &d, 10);
    let mut ctx = EvolutionContext::default();
    assert_eq!(evolves(&p, &d, &c, &T::Trade, &ctx), None);
    ctx.traded_for = Some(id("partner"));
    assert_eq!(
        evolves(&p, &d, &c, &T::Trade, &ctx).as_deref(),
        Some("pair")
    );
    assert_eq!(
        evolves(&profile(Edition::Platinum), &d, &c, &T::Trade, &ctx),
        None
    );
}

#[test]
fn friendship_grows_on_level_up_from_generation_two() {
    let gen1 = profile(Edition::RedBlue);
    let gen3 = profile(Edition::Emerald);
    assert_eq!(friendship_on_level_up(&gen1, 70), 70);
    assert_eq!(friendship_on_level_up(&gen3, 70), 75);
    assert_eq!(friendship_on_level_up(&gen3, 150), 153);
    assert_eq!(friendship_on_level_up(&gen3, 254), 255);
}

#[test]
fn friendship_follows_steps_fainting_and_items() {
    let gen1 = profile(Edition::RedBlue);
    let gen2 = profile(Edition::GoldSilver);
    let gen3 = profile(Edition::Emerald);
    assert_eq!(friendship_step_interval(&gen1), None);
    assert_eq!(friendship_step_interval(&gen2), Some(512));
    assert_eq!(friendship_step_interval(&gen3), Some(128));
    assert_eq!(friendship_on_faint(&gen1, 70), 70);
    assert_eq!(friendship_on_faint(&gen3, 70), 69);
    assert_eq!(friendship_on_faint(&gen3, 0), 0);
    assert_eq!(friendship_change(&gen1, 70, 10), 70);
    assert_eq!(friendship_change(&gen3, 70, 10), 80);
    assert_eq!(friendship_change(&gen3, 250, 10), 255);
    assert_eq!(friendship_change(&gen3, 5, -10), 0);
}

#[test]
fn balls_and_held_items_boost_friendship_gains_from_generation_three() {
    let mut d = dex(vec![]);
    let items: Vec<ItemDef> = serde_json::from_str(
        r#"[
        {"id": "t:cozy", "name": "c", "category": "ball",
         "use_effect": {"kind": "ball", "after_catch": [{"kind": "friendship_bonus", "amount": 1}]}},
        {"id": "t:bell", "name": "b", "category": "held", "held": [{"kind": "friendship_boost", "percent": 150}]}
    ]"#,
    )
    .unwrap();
    for i in items {
        d.items.insert(i.id.clone(), i);
    }
    let gen2 = profile(Edition::GoldSilver);
    let gen3 = profile(Edition::Emerald);
    let mut c = creature(&gen3, &d, 10);
    c.friendship = 70;
    // No boosts: plain gain.
    gain_friendship(&gen3, &d, &mut c, 5);
    assert_eq!(c.friendship, 75);
    // Bell: 5 × 150 % = 7 (rounded down); 1 × 150 % = 1.
    c.held_item = Some(id("bell"));
    gain_friendship(&gen3, &d, &mut c, 5);
    assert_eq!(c.friendship, 82);
    gain_friendship(&gen3, &d, &mut c, 1);
    assert_eq!(c.friendship, 83);
    // Ball adds 1 on top: 2 × 150 % + 1 = 4.
    c.origin.ball = Some(id("cozy"));
    gain_friendship(&gen3, &d, &mut c, 2);
    assert_eq!(c.friendship, 87);
    // Losses are not scaled.
    gain_friendship(&gen3, &d, &mut c, -10);
    assert_eq!(c.friendship, 77);
    // Gen 2: no boosts.
    gain_friendship(&gen2, &d, &mut c, 5);
    assert_eq!(c.friendship, 82);
}

#[test]
fn methods_deserialize_from_content_json() {
    let json = r#"[
        {"into": "t:lit", "trigger": {"kind": "use_item", "item": "t:stone"}},
        {"into": "t:sun", "trigger": {"kind": "level_up"},
         "conditions": [{"kind": "min_friendship", "value": 220},
                        {"kind": "time_of_day", "phase": "day"},
                        {"kind": "knows_move", "move": "t:tap"}]}
    ]"#;
    let methods: Vec<EvolutionMethod> = serde_json::from_str(json).unwrap();
    assert_eq!(methods[1].conditions.len(), 3);
    assert_eq!(methods[1].conditions[2], C::KnowsMove { r#move: id("tap") });
}

#[test]
fn spawned_creature_copies_the_parents_values() {
    let p = profile(Edition::RubySapphire);
    let mut m = method("husk", T::LevelUp, vec![C::MinLevel { level: 20 }]);
    m.spawn = Some(EvolutionSpawn {
        species: id("husk"),
        consumes_item: Some(id("ball")),
    });
    assert_eq!(method_generation(&m), 3);
    let d = dex(vec![m.clone()]);
    let mut parent = creature(&p, &d, 21);
    parent.evs.attack = 12;
    let spawned = spawn_creature(
        &p,
        &d,
        &parent,
        m.spawn.as_ref().unwrap(),
        &mut Rng::from_seed(9),
    )
    .unwrap();
    assert_eq!(spawned.species, id("husk"));
    assert_eq!(spawned.level, 21);
    assert_eq!(spawned.ivs, parent.ivs);
    assert_eq!(spawned.evs.attack, 12);
    assert_eq!(spawned.identity.nature, parent.identity.nature);
    assert_eq!(spawned.origin.ball, Some(id("ball")));
    let stats = creature_stats(&p, &d, &spawned).unwrap();
    assert_eq!(spawned.current_hp, stats.hp);
}

#[test]
fn rain_evolutions_need_rain_on_the_map_from_gen_six() {
    let d = dex(vec![method("big", T::LevelUp, vec![C::Raining])]);
    let p = profile(Edition::XY);
    let c = creature(&p, &d, 30);
    let dry = EvolutionContext::default();
    let wet = EvolutionContext {
        raining: true,
        ..EvolutionContext::default()
    };
    assert_eq!(evolves(&p, &d, &c, &T::LevelUp, &dry), None);
    assert_eq!(
        evolves(&p, &d, &c, &T::LevelUp, &wet).as_deref(),
        Some("big")
    );
    // Not available before generation 6.
    let old = profile(Edition::Black2White2);
    let c = creature(&old, &d, 30);
    assert_eq!(evolves(&old, &d, &c, &T::LevelUp, &wet), None);
}

#[test]
fn upside_down_evolutions_follow_the_reported_orientation() {
    let d = dex(vec![method("big", T::LevelUp, vec![C::UpsideDown])]);
    let p = profile(Edition::XY);
    let c = creature(&p, &d, 30);
    let flipped = EvolutionContext {
        upside_down: true,
        ..EvolutionContext::default()
    };
    assert_eq!(
        evolves(&p, &d, &c, &T::LevelUp, &EvolutionContext::default()),
        None
    );
    assert_eq!(
        evolves(&p, &d, &c, &T::LevelUp, &flipped).as_deref(),
        Some("big")
    );
}
