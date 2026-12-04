use super::*;
use monforge_domain::{
    AbilityDef, EvolutionCondition, EvolutionMethod, EvolutionTrigger, GrowthRate, ItemCategory,
    ItemDef, MoveCategory, MoveDef, MoveTarget, StatBlock, Type,
};
use monforge_rules::Compatibility;
use std::collections::BTreeMap;

#[derive(Default)]
struct TestDex {
    species: BTreeMap<ContentId, SpeciesDef>,
    moves: BTreeMap<ContentId, MoveDef>,
    items: BTreeMap<ContentId, ItemDef>,
    abilities: BTreeMap<ContentId, AbilityDef>,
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
    fn ability(&self, id: &ContentId) -> Option<&AbilityDef> {
        self.abilities.get(id)
    }
    fn pre_evolution(&self, id: &ContentId) -> Option<ContentId> {
        self.species
            .values()
            .find(|s| s.evolution_methods().iter().any(|m| &m.into == id))
            .map(|s| s.id.clone())
    }
}

fn id(s: &str) -> ContentId {
    ContentId::new(format!("t:{s}")).unwrap()
}

fn species(name: &str, groups: Vec<EggGroup>, female_eighths: Option<u8>) -> SpeciesDef {
    SpeciesDef {
        id: id(name),
        name: name.into(),
        types: vec![Type::Normal],
        base_stats: StatBlock::uniform(50),
        growth_rate: GrowthRate::MediumFast,
        base_exp: 50,
        catch_rate: 100,
        female_eighths,
        learnset: vec![(1, id("tap")), (3, id("nudge")), (20, id("slam"))],
        abilities: vec![id("calm"), id("warm")],
        evolves_at_level: None,
        evolutions: vec![],
        egg_groups: groups,
        egg_cycles: 10,
        egg_moves: vec![id("trick")],
        breed_item: None,
        machine_moves: vec![id("beam")],
        tutor_moves: Vec::new(),
    }
}

fn dex() -> TestDex {
    let mut d = TestDex::default();
    for (name, pp) in [
        ("tap", 35),
        ("nudge", 30),
        ("slam", 20),
        ("trick", 10),
        ("beam", 15),
    ] {
        d.moves.insert(
            id(name),
            MoveDef {
                id: id(name),
                name: name.into(),
                ty: Type::Normal,
                category: MoveCategory::Physical,
                power: 40,
                accuracy: Some(100),
                pp,
                priority: 0,
                target: MoveTarget::Opponent,
                makes_contact: true,
                sound: false,
                effects: vec![],
                field: None,
            },
        );
    }
    let mut kit = species("kit", vec![EggGroup::Field], Some(4));
    kit.evolutions.push(EvolutionMethod {
        into: id("cat"),
        trigger: EvolutionTrigger::LevelUp,
        conditions: vec![EvolutionCondition::MinLevel { level: 20 }],
        spawn: None,
    });
    for s in [
        kit,
        species("cat", vec![EggGroup::Field], Some(4)),
        species("pup", vec![EggGroup::Field, EggGroup::Monster], Some(4)),
        species("fish", vec![EggGroup::Water1], Some(4)),
        species("blob", vec![EggGroup::Ditto], None),
        species("rock", vec![EggGroup::Mineral], None),
        species("relic", vec![EggGroup::Undiscovered], None),
    ] {
        d.species.insert(s.id.clone(), s);
    }
    for (name, effects) in [
        ("calm", vec![]),
        ("warm", vec![AbilityEffect::FasterHatching]),
    ] {
        d.abilities.insert(
            id(name),
            AbilityDef {
                id: id(name),
                name: name.into(),
                effects,
                fixed: name == "bedrock",
            },
        );
    }
    for (name, held) in [
        ("everstone", vec![HeldEffect::BreedNature]),
        (
            "power_speed",
            vec![HeldEffect::BreedStat { stat: Stat::Speed }],
        ),
        ("knot", vec![HeldEffect::BreedIvCount { count: 5 }]),
    ] {
        d.items.insert(
            id(name),
            ItemDef {
                id: id(name),
                name: name.into(),
                category: ItemCategory::Held,
                price: 0,
                usable_in_battle: false,
                use_effect: None,
                held,
                friendship: 0,
                charms: vec![],
            },
        );
    }
    d
}

fn profile(edition: Edition) -> RuleProfile {
    RuleProfile::new(edition, Compatibility::EditionAccurate)
}

fn make(p: &RuleProfile, d: &TestDex, name: &str, gender: Gender, seed: u64) -> Creature {
    let mut c = generate(p, d, &id(name), 30, &mut Rng::from_seed(seed)).unwrap();
    c.identity.gender = gender;
    c.origin.trainer_id = 1;
    c
}

#[test]
fn compatibility_follows_groups_gender_and_trainer() {
    let p = profile(Edition::XY);
    let d = dex();
    let f = make(&p, &d, "cat", Gender::Female, 1);
    let m = make(&p, &d, "cat", Gender::Male, 2);
    assert_eq!(compatibility(&d, &f, &m), 50, "same species, same trainer");
    let mut traded = m.clone();
    traded.origin.trainer_id = 2;
    assert_eq!(
        compatibility(&d, &f, &traded),
        70,
        "same species, other trainer"
    );
    let pup = make(&p, &d, "pup", Gender::Male, 3);
    assert_eq!(
        compatibility(&d, &f, &pup),
        20,
        "shared group, same trainer"
    );
    let mut other = pup.clone();
    other.origin.trainer_id = 9;
    assert_eq!(compatibility(&d, &f, &other), 50);
    // Same gender, no shared group, undiscovered.
    let f2 = make(&p, &d, "pup", Gender::Female, 4);
    assert_eq!(compatibility(&d, &f, &f2), 0);
    assert_eq!(
        compatibility(&d, &f, &make(&p, &d, "fish", Gender::Male, 5)),
        0
    );
    let relic = make(&p, &d, "relic", Gender::Genderless, 6);
    let blob = make(&p, &d, "blob", Gender::Genderless, 7);
    assert_eq!(compatibility(&d, &relic, &blob), 0);
    // The universal partner breeds with genderless and either gender, but
    // not with itself.
    let rock = make(&p, &d, "rock", Gender::Genderless, 8);
    assert_eq!(compatibility(&d, &rock, &blob), 20);
    assert_eq!(compatibility(&d, &m, &blob), 20);
    assert_eq!(compatibility(&d, &blob, &blob.clone()), 0);
    assert_eq!(compatibility(&d, &rock, &rock.clone()), 0);
}

#[test]
fn offspring_is_the_base_form_of_the_species_parent() {
    let p = profile(Edition::Platinum);
    let d = dex();
    let mother = make(&p, &d, "cat", Gender::Female, 1);
    let father = make(&p, &d, "pup", Gender::Male, 2);
    let mut rng = Rng::from_seed(9);
    let egg = make_egg(&p, &d, &father, &mother, &mut rng).unwrap();
    assert_eq!(egg.creature.species, id("kit"));
    assert_eq!(egg.creature.level, 1);
    assert_eq!(egg.steps_left, 10 * 255);
    assert_eq!(egg.creature.friendship, HATCH_FRIENDSHIP);
    // With the universal partner, a father passes his species on.
    let blob = make(&p, &d, "blob", Gender::Genderless, 3);
    let egg = make_egg(&p, &d, &blob, &father, &mut rng).unwrap();
    assert_eq!(egg.creature.species, id("pup"));
    // Generation 3 hatches at level 5, generation 5 uses 257 steps.
    let em = profile(Edition::Emerald);
    let egg = make_egg(&em, &d, &mother, &father, &mut rng).unwrap();
    assert_eq!(egg.creature.level, 5);
    assert_eq!(egg.steps_left, 10 * 256);
    let bw = profile(Edition::BlackWhite);
    assert_eq!(
        make_egg(&bw, &d, &mother, &father, &mut rng)
            .unwrap()
            .steps_left,
        10 * 257
    );
}

#[test]
fn no_breeding_in_generation_one_or_for_incompatible_pairs() {
    let d = dex();
    let rb = profile(Edition::RedBlue);
    let a = make(&rb, &d, "cat", Gender::Female, 1);
    let b = make(&rb, &d, "cat", Gender::Male, 2);
    let mut rng = Rng::from_seed(1);
    assert_eq!(
        make_egg(&rb, &d, &a, &b, &mut rng),
        Err(BreedError::NotAvailable)
    );
    let mut care = Daycare::default();
    assert_eq!(
        deposit(&rb, &mut care, a.clone()),
        Err(BreedError::NotAvailable)
    );
    let xy = profile(Edition::XY);
    assert_eq!(
        make_egg(&xy, &d, &a, &a.clone(), &mut rng),
        Err(BreedError::Incompatible)
    );
}

#[test]
fn generation_two_passes_defense_and_special_dvs() {
    let p = profile(Edition::Crystal);
    let d = dex();
    let mut mother = make(&p, &d, "cat", Gender::Female, 1);
    let mut father = make(&p, &d, "cat", Gender::Male, 2);
    mother.ivs.defense = 13;
    mother.ivs.sp_attack = 5;
    father.ivs.defense = 2;
    father.ivs.sp_attack = 2;
    let mut same_special = 0;
    for seed in 0..200 {
        let egg = make_egg(&p, &d, &mother, &father, &mut Rng::from_seed(seed)).unwrap();
        let c = &egg.creature;
        let parent = if c.identity.gender == Gender::Female {
            &father
        } else {
            &mother
        };
        assert_eq!(c.ivs.defense, parent.ivs.defense);
        assert!(
            c.ivs.sp_attack == parent.ivs.sp_attack || c.ivs.sp_attack == parent.ivs.sp_attack ^ 8
        );
        same_special += u32::from(c.ivs.sp_attack == parent.ivs.sp_attack);
        assert_eq!(c.identity.shiny, gen2_shiny_dvs(&c.ivs));
        assert_eq!(c.level, 5);
    }
    assert!((60..140).contains(&same_special), "{same_special}");
}

fn inherited(c: &Creature, a: &Creature, b: &Creature) -> usize {
    Stat::ALL
        .iter()
        .filter(|s| c.ivs.get(**s) == a.ivs.get(**s) || c.ivs.get(**s) == b.ivs.get(**s))
        .count()
}

#[test]
fn three_ivs_are_inherited_five_with_the_knot_in_generation_six() {
    let d = dex();
    for (edition, knot, minimum) in [
        // Gen 3 can inherit fewer (see the index quirk test).
        (Edition::DiamondPearl, false, 3),
        (Edition::XY, false, 3),
        (Edition::XY, true, 5),
        // The knot has no breeding effect before generation 6.
        (Edition::BlackWhite, true, 3),
    ] {
        let p = profile(edition);
        let mut a = make(&p, &d, "cat", Gender::Female, 1);
        let mut b = make(&p, &d, "cat", Gender::Male, 2);
        a.ivs = StatBlock::uniform(31);
        b.ivs = StatBlock::uniform(30);
        if knot {
            a.held_item = Some(id("knot"));
        }
        let mut exactly = 0;
        for seed in 0..100 {
            let egg = make_egg(&p, &d, &a, &b, &mut Rng::from_seed(seed)).unwrap();
            let n = inherited(&egg.creature, &a, &b);
            assert!(n >= minimum, "{edition:?}: {n}");
            exactly += usize::from(n == minimum);
        }
        assert!(exactly > 50, "{edition:?}: mostly exactly {minimum}");
    }
}

#[test]
fn power_items_fix_one_stat_from_generation_four() {
    let d = dex();
    for (edition, applies) in [
        (Edition::Emerald, false),
        (Edition::HeartGoldSoulSilver, true),
    ] {
        let p = profile(edition);
        let mut a = make(&p, &d, "cat", Gender::Female, 1);
        let mut b = make(&p, &d, "cat", Gender::Male, 2);
        a.ivs = StatBlock::uniform(1);
        b.ivs = StatBlock::uniform(2);
        b.ivs.speed = 29;
        b.held_item = Some(id("power_speed"));
        let hits = (0..100)
            .filter(|seed| {
                let egg = make_egg(&p, &d, &a, &b, &mut Rng::from_seed(*seed)).unwrap();
                egg.creature.ivs.speed == 29
            })
            .count();
        if applies {
            assert_eq!(hits, 100);
        } else {
            assert!(hits < 100, "{hits}");
        }
    }
}

#[test]
fn nature_items_follow_the_edition() {
    let d = dex();
    let rate = |edition: Edition, holder_is_mother: bool| {
        let p = profile(edition);
        let mut mother = make(&p, &d, "cat", Gender::Female, 1);
        let mut father = make(&p, &d, "cat", Gender::Male, 2);
        let holder = if holder_is_mother {
            &mut mother
        } else {
            &mut father
        };
        holder.held_item = Some(id("everstone"));
        holder.identity.nature = Nature::Adamant;
        (0..200)
            .filter(|seed| {
                let egg = make_egg(&p, &d, &mother, &father, &mut Rng::from_seed(*seed)).unwrap();
                let c = egg.creature;
                assert_eq!(
                    Nature::from_index((c.identity.personality % 25) as u8),
                    c.identity.nature
                );
                c.identity.nature == Nature::Adamant
            })
            .count()
    };
    assert!(rate(Edition::RubySapphire, true) < 30);
    let emerald = rate(Edition::Emerald, true);
    assert!((70..140).contains(&emerald), "{emerald}");
    assert!(
        rate(Edition::Emerald, false) < 30,
        "only the mother passes it in Emerald"
    );
    let bw = rate(Edition::BlackWhite, false);
    assert!((70..140).contains(&bw), "{bw}");
    assert_eq!(rate(Edition::Black2White2, false), 200);
    assert_eq!(rate(Edition::XY, true), 200);
}

#[test]
fn abilities_pass_from_generation_five() {
    let d = dex();
    let share = |edition: Edition| {
        let p = profile(edition);
        let mut mother = make(&p, &d, "cat", Gender::Female, 1);
        mother.ability = Some(id("warm"));
        let father = make(&p, &d, "cat", Gender::Male, 2);
        (0..200)
            .filter(|seed| {
                let egg = make_egg(&p, &d, &mother, &father, &mut Rng::from_seed(*seed)).unwrap();
                egg.creature.ability == Some(id("warm"))
            })
            .count()
    };
    // Random slot: about half; generation 5+: 80 % + 10 %.
    let old = share(Edition::Platinum);
    assert!((70..130).contains(&old), "{old}");
    let new = share(Edition::BlackWhite);
    assert!(new > 160, "{new}");
}

#[test]
fn egg_moves_come_from_the_father_or_both_parents() {
    let d = dex();
    let teach = |c: &mut Creature, mv: &str| {
        c.moves.push(MoveSlot {
            id: id(mv),
            pp: 10,
            max_pp: 10,
        })
    };
    for (edition, from_mother) in [(Edition::BlackWhite, false), (Edition::XY, true)] {
        let p = profile(edition);
        let mut mother = make(&p, &d, "cat", Gender::Female, 1);
        let mut father = make(&p, &d, "pup", Gender::Male, 2);
        teach(&mut mother, "trick");
        let egg = make_egg(&p, &d, &mother, &father, &mut Rng::from_seed(1)).unwrap();
        let knows = |c: &Creature, mv: &str| c.moves.iter().any(|m| m.id == id(mv));
        assert_eq!(knows(&egg.creature, "trick"), from_mother, "{edition:?}");
        teach(&mut father, "trick");
        let egg = make_egg(&p, &d, &mother, &father, &mut Rng::from_seed(1)).unwrap();
        assert!(knows(&egg.creature, "trick"));
        // A level-up move both parents know is inherited.
        assert!(knows(&mother, "nudge") && knows(&father, "nudge"));
        assert!(knows(&egg.creature, "nudge"));
        assert!(egg.creature.moves.len() <= 4);
    }
}

#[test]
fn fathers_pass_on_machine_moves_until_gen_five() {
    let d = dex();
    for (edition, inherited) in [
        (Edition::GoldSilver, true),
        (Edition::Emerald, true),
        (Edition::Black2White2, true),
        (Edition::XY, false),
    ] {
        let p = profile(edition);
        let mut mother = make(&p, &d, "cat", Gender::Female, 1);
        let mut father = make(&p, &d, "pup", Gender::Male, 2);
        let beam = MoveSlot {
            id: id("beam"),
            pp: 15,
            max_pp: 15,
        };
        mother.moves.push(beam.clone());
        let knows = |c: &Creature| c.moves.iter().any(|m| m.id == id("beam"));
        // From the mother alone: never.
        let egg = make_egg(&p, &d, &mother, &father, &mut Rng::from_seed(1)).unwrap();
        assert!(!knows(&egg.creature), "{edition:?}");
        mother.moves.pop();
        father.moves.push(beam);
        let egg = make_egg(&p, &d, &mother, &father, &mut Rng::from_seed(1)).unwrap();
        assert_eq!(knows(&egg.creature), inherited, "{edition:?}");
        assert!(egg.creature.moves.len() <= 4);
    }
}

#[test]
fn gen_three_rarely_passes_on_hp_because_of_the_index_quirk() {
    let d = dex();
    let hp_share = |edition| {
        let p = profile(edition);
        let mut mother = make(&p, &d, "cat", Gender::Female, 1);
        let mut father = make(&p, &d, "pup", Gender::Male, 2);
        for stat in Stat::ALL {
            mother.ivs.set(stat, 31);
            father.ivs.set(stat, 30);
        }
        let mut inherited = 0;
        let mut short = 0;
        for seed in 0..600 {
            let egg = make_egg(&p, &d, &mother, &father, &mut Rng::from_seed(seed)).unwrap();
            let from_parent = |s: Stat| egg.creature.ivs.get(s) >= 30;
            if from_parent(Stat::Hp) {
                inherited += 1;
            }
            if Stat::ALL.iter().filter(|s| from_parent(**s)).count() < 3 {
                short += 1;
            }
        }
        (inherited, short)
    };
    // Gen 3: HP only from the first draw (1 in 6), and repeated draws
    // leave some eggs with fewer than three inherited IVs.
    let (hp3, short3) = hp_share(Edition::Emerald);
    assert!(hp3 < 180, "{hp3}");
    assert!(short3 > 60, "{short3}");
    // Gen 4: three distinct stats, HP in half of the eggs.
    let (hp4, short4) = hp_share(Edition::DiamondPearl);
    assert!(hp4 > 240, "{hp4}");
    assert_eq!(short4, 0);
}

#[test]
fn the_daycare_raises_boarders_finds_eggs_and_charges() {
    let p = profile(Edition::HeartGoldSoulSilver);
    let d = dex();
    let mut care = Daycare::default();
    let mut f = make(&p, &d, "cat", Gender::Female, 1);
    f.level = 10;
    f.experience = exp_for_level(GrowthRate::MediumFast, 10);
    deposit(&p, &mut care, f).unwrap();
    deposit(&p, &mut care, make(&p, &d, "cat", Gender::Male, 2)).unwrap();
    assert_eq!(
        deposit(&p, &mut care, make(&p, &d, "pup", Gender::Male, 3)),
        Err(BreedError::DaycareFull)
    );
    let mut rng = Rng::from_seed(4);
    let mut found = false;
    let mut levels = 0;
    for _ in 0..(256 * 10) {
        for e in step(&p, &d, &mut care, &[], &mut rng) {
            match e {
                DaycareEvent::EggFound => found = true,
                DaycareEvent::LevelUp { boarder: 0, .. } => levels += 1,
                DaycareEvent::LevelUp { .. } => {}
            }
        }
    }
    assert!(found, "50 % per check, ten checks");
    assert!(care.egg.is_some());
    assert!(levels > 0);
    assert_eq!(care.boarders[0].creature.level, 10 + levels);
    assert_eq!(fee(&care.boarders[0]), 100 + 100 * u32::from(levels));
    let back = withdraw(&mut care, 0).unwrap();
    assert_eq!(back.species, id("cat"));
    assert_eq!(withdraw(&mut care, 5), Err(BreedError::NoSuchSlot(5)));
}

#[test]
fn eggs_hatch_after_their_steps_faster_with_the_ability() {
    let p = profile(Edition::XY);
    let d = dex();
    let a = make(&p, &d, "cat", Gender::Female, 1);
    let b = make(&p, &d, "cat", Gender::Male, 2);
    let egg = make_egg(&p, &d, &a, &b, &mut Rng::from_seed(1)).unwrap();
    let total = egg.steps_left;
    let mut eggs = vec![egg.clone(), egg];
    eggs[1].steps_left = 5;
    let mut warm = make(&p, &d, "cat", Gender::Male, 3);
    warm.ability = Some(id("warm"));
    assert!(faster_hatching(&p, &d, std::slice::from_ref(&warm)));
    assert!(!faster_hatching(&profile(Edition::Crystal), &d, &[warm]));
    let mut ready = Vec::new();
    for _ in 0..total.div_ceil(2) {
        ready.extend(step_eggs(&mut eggs, true));
    }
    assert_eq!(ready, vec![1, 0]);
    let c = hatch(eggs.remove(0), "Ada", 77);
    assert_eq!(c.origin.trainer_id, 77);
    assert_eq!(c.species, id("kit"));
}

#[test]
fn daycare_state_roundtrips_through_serde() {
    let p = profile(Edition::XY);
    let d = dex();
    let mut care = Daycare::default();
    deposit(&p, &mut care, make(&p, &d, "cat", Gender::Female, 1)).unwrap();
    care.counter = 99;
    let json = serde_json::to_string(&care).unwrap();
    assert_eq!(serde_json::from_str::<Daycare>(&json).unwrap(), care);
}

#[test]
fn the_egg_charm_raises_the_chance_from_black2_white2() {
    let b2 = profile(Edition::Black2White2);
    let bw = profile(Edition::BlackWhite);
    let xy = profile(Edition::XY);
    for (base, boosted) in [(0, 0), (20, 40), (50, 80), (70, 88)] {
        assert_eq!(egg_chance(&b2, base, true), boosted);
        assert_eq!(egg_chance(&xy, base, true), boosted);
        assert_eq!(egg_chance(&bw, base, true), base, "no charm before B2W2");
        assert_eq!(egg_chance(&xy, base, false), base);
    }
    let mut d = dex();
    d.items.insert(
        id("charm"),
        ItemDef {
            id: id("charm"),
            name: "charm".into(),
            category: ItemCategory::Key,
            price: 0,
            usable_in_battle: false,
            use_effect: None,
            held: vec![],
            friendship: 0,
            charms: vec![monforge_domain::Charm::Eggs],
        },
    );
    assert_eq!(
        bag_charms(&d, [&id("charm"), &id("charm"), &id("knot")]),
        vec![monforge_domain::Charm::Eggs]
    );
    assert!(bag_charms(&d, [&id("knot")]).is_empty());
}

#[test]
fn the_mother_passes_her_ball_from_generation_six() {
    let d = dex();
    for (edition, inherited) in [(Edition::XY, true), (Edition::Black2White2, false)] {
        let p = profile(edition);
        let mut f = make(&p, &d, "cat", Gender::Female, 1);
        f.origin.ball = Some(id("lure"));
        let mut m = make(&p, &d, "cat", Gender::Male, 2);
        m.origin.ball = Some(id("other"));
        let egg = make_egg(&p, &d, &f, &m, &mut Rng::from_seed(5)).unwrap();
        let expected = inherited.then(|| id("lure"));
        assert_eq!(egg.creature.origin.ball, expected, "{edition:?}");
    }
}

#[test]
fn parents_from_other_languages_and_the_shiny_charm_add_shiny_rolls() {
    use monforge_rules::factory::extra_shiny_rolls;
    let rolls = |e, masuda, charm| extra_shiny_rolls(&profile(e), masuda, charm);
    assert_eq!(rolls(Edition::Emerald, true, true), 0);
    assert_eq!(rolls(Edition::Platinum, true, false), 4);
    assert_eq!(rolls(Edition::BlackWhite, true, true), 5);
    assert_eq!(rolls(Edition::Black2White2, true, true), 7);
    assert_eq!(rolls(Edition::XY, false, true), 2);

    // Over 3000 eggs (1/4096 per roll) the five extra rolls show up; without
    // extra rolls the eggs stay as they were.
    let p = profile(Edition::XY);
    let d = dex();
    let f = make(&p, &d, "cat", Gender::Female, 1);
    let mut m = make(&p, &d, "cat", Gender::Male, 2);
    let plain = |f: &Creature, m: &Creature, seed| {
        make_egg(&p, &d, f, m, &mut Rng::from_seed(seed))
            .unwrap()
            .creature
            .identity
            .shiny
    };
    let shiny_eggs = |f: &Creature, m: &Creature| (0..3000).filter(|s| plain(f, m, *s)).count();
    let base = shiny_eggs(&f, &m);
    let mut f2 = f.clone();
    f2.origin.language = Some("de".into());
    m.origin.language = Some("en".into());
    let masuda = shiny_eggs(&f2, &m);
    assert!(masuda > base, "{masuda} <= {base}");
    // Same language: no bonus, same eggs as without languages.
    let mut m_de = m.clone();
    m_de.origin.language = Some("de".into());
    assert_eq!(shiny_eggs(&f2, &m_de), base);
}

#[test]
fn shiny_rerolls_follow_the_chance_and_skip_generation_two() {
    use monforge_rules::factory::reroll_shiny;
    let p = profile(Edition::XY);
    let d = dex();
    let base = make(&p, &d, "cat", Gender::Female, 1);
    let mut plain = base.clone();
    plain.identity.shiny = false;
    let hits = |extra| {
        (0..20_000u64)
            .filter(|s| {
                let mut c = plain.clone();
                reroll_shiny(&p, &mut c, extra, &mut Rng::from_seed(*s));
                c.identity.shiny
            })
            .count()
    };
    assert_eq!(hits(0), 0);
    let six = hits(6);
    // Expected 20000 × 6 / 4096 ≈ 29.
    assert!((10..80).contains(&six), "{six}");
    let gs = profile(Edition::GoldSilver);
    let mut c = plain.clone();
    let mut rng = Rng::from_seed(1);
    let before = rng.clone();
    reroll_shiny(&gs, &mut c, 6, &mut rng);
    assert_eq!(rng, before, "generation 2 does not reroll");
}

#[test]
fn incense_babies_need_a_parent_holding_the_item_from_generation_three() {
    let mut d = dex();
    d.species.get_mut(&id("kit")).unwrap().breed_item = Some(id("knot"));
    let em = profile(Edition::Emerald);
    let mother = make(&em, &d, "cat", Gender::Female, 1);
    let father = make(&em, &d, "pup", Gender::Male, 2);
    let mut rng = Rng::from_seed(9);
    // Without the item the egg skips the baby and hatches as the next stage.
    let egg = make_egg(&em, &d, &mother, &father, &mut rng).unwrap();
    assert_eq!(egg.creature.species, id("cat"));
    // Either parent may hold it.
    let mut holding = father.clone();
    holding.held_item = Some(id("knot"));
    let egg = make_egg(&em, &d, &mother, &holding, &mut rng).unwrap();
    assert_eq!(egg.creature.species, id("kit"));
    assert_eq!(
        offspring_species(&em, &d, &id("kit"), &mother, &father),
        id("kit"),
        "a baby parent has no next stage to fall back to"
    );
    // Generation 2 ignores the requirement.
    let gs = profile(Edition::GoldSilver);
    assert_eq!(
        offspring_species(&gs, &d, &id("cat"), &mother, &father),
        id("kit")
    );
}
