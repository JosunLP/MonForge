use super::*;
use monforge_domain::{
    GrowthRate, ItemDef, MoveCategory, MoveDef, MoveTarget, SpeciesDef, StatBlock, Type,
};
use monforge_rules::{Compatibility, Edition, Rng, factory::generate};
use std::collections::HashMap;

#[derive(Default)]
struct TestDex {
    species: HashMap<ContentId, SpeciesDef>,
    moves: HashMap<ContentId, MoveDef>,
    items: HashMap<ContentId, ItemDef>,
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

fn dex() -> TestDex {
    let mut d = TestDex::default();
    d.moves.insert(
        id("tackle"),
        MoveDef {
            id: id("tackle"),
            name: "tackle".into(),
            ty: Type::Normal,
            category: MoveCategory::Physical,
            power: 40,
            accuracy: Some(100),
            pp: 10,
            priority: 0,
            target: MoveTarget::Opponent,
            makes_contact: true,
            sound: false,
            effects: vec![],
            field: None,
        },
    );
    d.species.insert(
        id("pup"),
        SpeciesDef {
            id: id("pup"),
            name: "pup".into(),
            types: vec![Type::Normal],
            base_stats: StatBlock::uniform(60),
            growth_rate: GrowthRate::Fast,
            base_exp: 50,
            catch_rate: 200,
            female_eighths: Some(4),
            learnset: vec![(1, id("tackle"))],
            abilities: vec![],
            evolves_at_level: None,
            evolutions: Vec::new(),
            egg_groups: Vec::new(),
            egg_cycles: 20,
            egg_moves: Vec::new(),
            breed_item: None,
            machine_moves: Vec::new(),
            tutor_moves: Vec::new(),
        },
    );
    let item = |name: &str, category, use_effect| ItemDef {
        id: id(name),
        name: name.into(),
        category,
        price: 100,
        usable_in_battle: true,
        use_effect,
        held: vec![],
        friendship: 0,
        charms: vec![],
    };
    for i in [
        item(
            "potion",
            ItemCategory::Medicine,
            Some(UseEffect::HealHp { amount: Some(20) }),
        ),
        item(
            "antidote",
            ItemCategory::Medicine,
            Some(UseEffect::CureStatus {
                status: Some(NonVolatileStatus::Poison),
            }),
        ),
        item(
            "revive",
            ItemCategory::Medicine,
            Some(UseEffect::Revive { denominator: 2 }),
        ),
        item(
            "ether",
            ItemCategory::Medicine,
            Some(UseEffect::RestorePp { amount: 5 }),
        ),
        item("key", ItemCategory::Key, None),
        item(
            "ball",
            ItemCategory::Ball,
            Some(UseEffect::Ball {
                modifier: Some(4096),
                bonus: vec![],
                after_catch: vec![],
            }),
        ),
        ItemDef {
            friendship: 10,
            charms: vec![],
            ..item("treat", ItemCategory::Other, Some(UseEffect::Treat))
        },
        ItemDef {
            friendship: -5,
            charms: vec![],
            ..item(
                "bitter",
                ItemCategory::Medicine,
                Some(UseEffect::HealHp { amount: None }),
            )
        },
    ] {
        d.items.insert(i.id.clone(), i);
    }
    d
}

fn profile() -> RuleProfile {
    RuleProfile::new(Edition::XY, Compatibility::EditionAccurate)
}

fn pup(seed: u64) -> Creature {
    generate(
        &profile(),
        &dex(),
        &id("pup"),
        20,
        &mut Rng::from_seed(seed),
    )
    .unwrap()
}

#[test]
fn stacks_are_capped_and_empty_entries_removed() {
    let mut bag = Bag::new();
    assert_eq!(add(&mut bag, &id("potion"), 990), 990);
    assert_eq!(add(&mut bag, &id("potion"), 20), 9);
    assert_eq!(bag[&id("potion")], MAX_STACK);
    assert!(!remove(&mut bag, &id("potion"), 1000));
    assert!(remove(&mut bag, &id("potion"), MAX_STACK));
    assert!(bag.is_empty());
    assert_eq!(add(&mut bag, &id("ball"), 0), 0);
    assert!(bag.is_empty());
}

#[test]
fn pockets_group_by_category() {
    let d = dex();
    let mut bag = Bag::new();
    add(&mut bag, &id("potion"), 2);
    add(&mut bag, &id("ball"), 5);
    add(&mut bag, &id("mystery"), 1);
    assert_eq!(pocket(&bag, &d, ItemCategory::Ball), vec![(id("ball"), 5)]);
    assert_eq!(
        pocket(&bag, &d, ItemCategory::Medicine),
        vec![(id("potion"), 2)]
    );
    assert_eq!(
        pocket(&bag, &d, ItemCategory::Other),
        vec![(id("mystery"), 1)]
    );
}

#[test]
fn healing_is_capped_and_only_consumes_when_useful() {
    let d = dex();
    let mut bag = Bag::from([(id("potion"), 2)]);
    let mut c = pup(1);
    let max = c.current_hp;
    assert_eq!(
        use_on(&profile(), &d, &mut bag, &id("potion"), &mut c),
        Err(UseError::NoEffect)
    );
    assert_eq!(bag[&id("potion")], 2);
    c.current_hp = max - 5;
    assert_eq!(
        use_on(&profile(), &d, &mut bag, &id("potion"), &mut c),
        Ok(UseOutcome::Healed { amount: 5 })
    );
    assert_eq!(c.current_hp, max);
    assert_eq!(bag[&id("potion")], 1);
    c.current_hp = 0;
    assert_eq!(
        use_on(&profile(), &d, &mut bag, &id("potion"), &mut c),
        Err(UseError::NoEffect)
    );
}

#[test]
fn revive_cure_and_pp() {
    let d = dex();
    let mut bag = Bag::from([(id("revive"), 1), (id("antidote"), 1), (id("ether"), 1)]);
    let mut c = pup(2);
    let max = c.current_hp;
    c.current_hp = 0;
    c.status = Some(NonVolatileStatus::Poison);
    assert_eq!(
        use_on(&profile(), &d, &mut bag, &id("antidote"), &mut c),
        Err(UseError::NoEffect),
        "fainted creatures cannot be cured"
    );
    assert_eq!(
        use_on(&profile(), &d, &mut bag, &id("revive"), &mut c),
        Ok(UseOutcome::Revived { hp: max / 2 })
    );
    assert_eq!(c.status, None);
    c.status = Some(NonVolatileStatus::Burn);
    assert_eq!(
        use_on(&profile(), &d, &mut bag, &id("antidote"), &mut c),
        Err(UseError::NoEffect),
        "an antidote does not cure burns"
    );
    c.status = Some(NonVolatileStatus::Poison);
    assert_eq!(
        use_on(&profile(), &d, &mut bag, &id("antidote"), &mut c),
        Ok(UseOutcome::Cured {
            status: NonVolatileStatus::Poison
        })
    );
    c.moves[0].pp = 1;
    assert_eq!(
        use_on(&profile(), &d, &mut bag, &id("ether"), &mut c),
        Ok(UseOutcome::PpRestored)
    );
    assert_eq!(c.moves[0].pp, 6);
    assert!(bag.is_empty());
}

#[test]
fn balls_and_missing_items_are_rejected() {
    let d = dex();
    let mut bag = Bag::from([(id("ball"), 1)]);
    let mut c = pup(3);
    assert_eq!(
        use_on(&profile(), &d, &mut bag, &id("ball"), &mut c),
        Err(UseError::NotUsable(id("ball")))
    );
    assert_eq!(
        use_on(&profile(), &d, &mut bag, &id("potion"), &mut c),
        Err(UseError::NotInBag(id("potion")))
    );
    assert_eq!(
        use_on(&profile(), &d, &mut bag, &id("nothing"), &mut c),
        Err(UseError::UnknownItem(id("nothing")))
    );
}

#[test]
fn party_and_box_management_keeps_a_healthy_member() {
    let mut party = vec![pup(1), pup(2)];
    let mut storage = Storage::new(&profile());
    let first = party[0].clone();
    swap(&mut party, 0, 1).unwrap();
    assert_eq!(party[1], first);
    assert_eq!(swap(&mut party, 0, 5), Err(PartyError::NoSuchMember(5)));

    party[0].current_hp = 0;
    assert_eq!(
        deposit(&mut party, &mut storage, 1),
        Err(PartyError::LastHealthy)
    );
    deposit(&mut party, &mut storage, 0).unwrap();
    assert_eq!((party.len(), storage.len()), (1, 1));
    withdraw(&mut party, &mut storage, 0).unwrap();
    assert_eq!(party.len(), 2);
    assert_eq!(
        withdraw(&mut party, &mut storage, 0),
        Err(PartyError::NoSuchBoxed(0))
    );
    while party.len() < MAX_PARTY {
        party.push(pup(9));
    }
    storage.boxes[0].push(pup(10));
    assert_eq!(
        withdraw(&mut party, &mut storage, 0),
        Err(PartyError::PartyFull)
    );
}

#[test]
fn released_creatures_leave_and_return_their_item() {
    let mut storage = Storage::new(&profile());
    let mut bag = Bag::new();
    let mut holder = pup(1);
    holder.held_item = Some(id("berry"));
    storage.boxes[0].push(pup(2));
    storage.boxes[0].push(holder.clone());
    // The bag cannot take the item: nothing happens.
    bag.insert(id("berry"), MAX_STACK);
    assert_eq!(release(&mut bag, &mut storage, 1), Err(PartyError::BagFull));
    assert_eq!(storage.len(), 2);
    bag.insert(id("berry"), 3);
    let gone = release(&mut bag, &mut storage, 1).unwrap();
    assert_eq!(gone.held_item, None);
    assert_eq!(bag[&id("berry")], 4);
    assert_eq!(storage.len(), 1);
    assert_eq!(
        release(&mut bag, &mut storage, 5),
        Err(PartyError::NoSuchBoxed(5))
    );
}

#[test]
fn boxes_follow_the_edition_and_fill_up_in_order() {
    let ed = |e| RuleProfile::new(e, Compatibility::EditionAccurate);
    assert_eq!(box_layout(&ed(Edition::RedBlue)), (12, 20));
    assert_eq!(box_layout(&ed(Edition::Crystal)), (14, 20));
    assert_eq!(box_layout(&ed(Edition::Emerald)), (14, 30));
    assert_eq!(box_layout(&ed(Edition::Platinum)), (18, 30));
    assert_eq!(box_layout(&ed(Edition::Black2White2)), (24, 30));
    assert_eq!(box_layout(&ed(Edition::XY)), (31, 30));

    let mut s = Storage::new(&ed(Edition::RedBlue));
    s.cycle(-1);
    assert_eq!(s.current, 11);
    for i in 0..20 {
        assert_eq!(s.store(pup(i)), Ok(11));
    }
    // The current box is full: catches go on to the next box with room.
    assert_eq!(s.store(pup(99)), Ok(0));
    let mut party = vec![pup(1), pup(2)];
    assert_eq!(deposit(&mut party, &mut s, 0), Err(PartyError::BoxFull));
    s.cycle(1);
    assert_eq!(s.current, 0);
    deposit(&mut party, &mut s, 0).unwrap();
    assert_eq!(s.current_box().len(), 2);

    // Saved boxes are padded to the layout and keep their contents.
    let restored = Storage::from_saved(&ed(Edition::XY), s.boxes.clone(), 11);
    assert_eq!(
        (restored.boxes.len(), restored.current, restored.len()),
        (31, 11, 22)
    );
}

#[test]
fn held_items_can_be_given_and_taken() {
    let d = dex();
    let mut bag = Bag::new();
    add(&mut bag, &id("potion"), 1);
    add(&mut bag, &id("ether"), 1);
    add(&mut bag, &id("key"), 1);
    let mut c = pup(1);
    let gen1 = RuleProfile::new(Edition::Yellow, Compatibility::EditionAccurate);
    assert_eq!(
        give_item(&gen1, &d, &mut bag, &mut c, &id("potion")),
        Err(HoldError::NotAvailable)
    );
    assert_eq!(
        give_item(&profile(), &d, &mut bag, &mut c, &id("key")),
        Err(HoldError::CannotHold(id("key")))
    );
    assert_eq!(
        give_item(&profile(), &d, &mut bag, &mut c, &id("potion")),
        Ok(None)
    );
    assert_eq!(c.held_item, Some(id("potion")));
    assert!(!bag.contains_key(&id("potion")));
    // Swapping returns the old item to the bag.
    assert_eq!(
        give_item(&profile(), &d, &mut bag, &mut c, &id("ether")),
        Ok(Some(id("potion")))
    );
    assert_eq!(bag.get(&id("potion")), Some(&1));
    assert_eq!(take_item(&mut bag, &mut c), Ok(id("ether")));
    assert_eq!(take_item(&mut bag, &mut c), Err(HoldError::NothingHeld));
    assert_eq!(
        give_item(&profile(), &d, &mut bag, &mut c, &id("revive")),
        Err(HoldError::NotInBag(id("revive")))
    );
}

#[test]
fn buying_and_selling() {
    let d = dex();
    let mut bag = Bag::new();
    let mut money = 350;
    assert_eq!(buy(&mut bag, &mut money, &d, &id("potion"), 3), Ok(300));
    assert_eq!((money, bag[&id("potion")]), (50, 3));
    assert_eq!(
        buy(&mut bag, &mut money, &d, &id("potion"), 1),
        Err(ShopError::NotEnoughMoney)
    );
    assert_eq!(
        buy(&mut bag, &mut money, &d, &id("potion"), 0),
        Err(ShopError::ZeroAmount)
    );
    assert_eq!(
        buy(&mut bag, &mut money, &d, &id("key"), 1),
        Err(ShopError::NotTradable(id("key")))
    );
    assert_eq!(sell(&mut bag, &mut money, &d, &id("potion"), 2), Ok(100));
    assert_eq!((money, bag[&id("potion")]), (150, 1));
    assert_eq!(
        sell(&mut bag, &mut money, &d, &id("potion"), 2),
        Err(ShopError::NotInBag)
    );
    add(&mut bag, &id("key"), 1);
    assert_eq!(
        sell(&mut bag, &mut money, &d, &id("key"), 1),
        Err(ShopError::NotTradable(id("key")))
    );
    let mut rich = u32::MAX;
    add(&mut bag, &id("potion"), MAX_STACK - 1);
    assert_eq!(
        buy(&mut bag, &mut rich, &d, &id("potion"), 1),
        Err(ShopError::BagFull)
    );
}

#[test]
fn items_can_be_thrown_away_except_key_items() {
    let d = dex();
    let mut bag = Bag::new();
    add(&mut bag, &id("potion"), 3);
    add(&mut bag, &id("key"), 1);
    assert!(tossable(&d, &id("potion")));
    assert!(!tossable(&d, &id("key")));
    assert_eq!(toss(&mut bag, &d, &id("potion"), 2), Ok(()));
    assert_eq!(bag[&id("potion")], 1);
    assert_eq!(
        toss(&mut bag, &d, &id("potion"), 2),
        Err(TossError::NotInBag)
    );
    assert_eq!(
        toss(&mut bag, &d, &id("potion"), 0),
        Err(TossError::ZeroAmount)
    );
    assert_eq!(
        toss(&mut bag, &d, &id("key"), 1),
        Err(TossError::KeyItem(id("key")))
    );
    assert_eq!(
        toss(&mut bag, &d, &id("nothing"), 1),
        Err(TossError::UnknownItem(id("nothing")))
    );
    assert_eq!(toss(&mut bag, &d, &id("potion"), 1), Ok(()));
    assert!(!bag.contains_key(&id("potion")), "empty stacks disappear");
}

#[test]
fn treats_and_medicine_change_friendship() {
    let d = dex();
    let mut bag = Bag::new();
    add(&mut bag, &id("treat"), 2);
    add(&mut bag, &id("bitter"), 2);
    let mut c = pup(1);
    c.friendship = 250;
    assert_eq!(
        use_on(&profile(), &d, &mut bag, &id("treat"), &mut c),
        Ok(UseOutcome::Friendship {
            before: 250,
            after: 255
        })
    );
    assert_eq!(c.friendship, 255);
    // At the maximum a treat has no effect and is kept.
    assert_eq!(
        use_on(&profile(), &d, &mut bag, &id("treat"), &mut c),
        Err(UseError::NoEffect)
    );
    assert_eq!(bag[&id("treat")], 1);
    // Bitter medicine heals and costs friendship; without an effect it
    // costs nothing.
    assert_eq!(
        use_on(&profile(), &d, &mut bag, &id("bitter"), &mut c),
        Err(UseError::NoEffect)
    );
    assert_eq!(c.friendship, 255);
    c.current_hp = 1;
    assert!(matches!(
        use_on(&profile(), &d, &mut bag, &id("bitter"), &mut c),
        Ok(UseOutcome::Healed { .. })
    ));
    assert_eq!(c.friendship, 250);
}

#[test]
fn pockets_follow_the_players_order() {
    let mut d = dex();
    d.items.get_mut(&id("ether")).unwrap().name = "zest".into();
    let mut bag = Bag::new();
    for i in ["potion", "antidote", "revive", "ether", "ball"] {
        add(&mut bag, &id(i), 1);
    }
    let names = |bag: &Bag, order: &[ContentId]| -> Vec<String> {
        pocket_in_order(bag, &d, ItemCategory::Medicine, order)
            .into_iter()
            .map(|(i, _)| i.name().to_string())
            .collect()
    };
    let mut order = Vec::new();
    // Without an order: id order.
    assert_eq!(
        names(&bag, &order),
        ["antidote", "ether", "potion", "revive"]
    );
    // Moving up swaps with the item above; the first wraps to the end.
    assert!(move_up(&bag, &d, &mut order, &id("potion")));
    assert_eq!(
        names(&bag, &order),
        ["antidote", "potion", "ether", "revive"]
    );
    assert!(move_up(&bag, &d, &mut order, &id("antidote")));
    assert_eq!(
        names(&bag, &order),
        ["potion", "ether", "revive", "antidote"]
    );
    assert!(!move_up(&bag, &d, &mut order, &id("key")));
    // Other pockets are unaffected.
    assert_eq!(
        pocket_in_order(&bag, &d, ItemCategory::Ball, &order),
        vec![(id("ball"), 1)]
    );
    // Sorting by name ("zest" goes last) and forgetting used-up items.
    remove(&mut bag, &id("revive"), 1);
    sort_by_name(&bag, &d, &mut order);
    assert_eq!(names(&bag, &order), ["antidote", "potion", "ether"]);
    assert!(!order.contains(&id("revive")));
}

#[test]
fn boxes_keep_trimmed_names_and_saved_names_are_padded() {
    let p = RuleProfile::new(Edition::XY, monforge_rules::Compatibility::EditionAccurate);
    let mut s = Storage::new(&p);
    assert_eq!(s.name(0), None);
    assert!(s.rename(0, "  Wasserwelt  ", 8));
    assert_eq!(s.name(0), Some("Wasserwe"));
    assert!(s.rename(0, "", 8));
    assert_eq!(s.name(0), None);
    assert!(!s.rename(99, "x", 8));
    let restored = Storage::from_saved(&p, Vec::new(), 0).with_names(vec!["A".into()]);
    assert_eq!(restored.names.len(), restored.boxes.len());
    assert_eq!(restored.name(0), Some("A"));
    assert_eq!(restored.name(1), None);
    let gen1 = RuleProfile::new(
        Edition::RedBlue,
        monforge_rules::Compatibility::EditionAccurate,
    );
    assert_eq!(gen1.box_name_max_len(), None);
    assert_eq!(p.box_name_max_len(), Some(8));
}

#[test]
fn machines_teach_compatible_moves_and_are_used_up_before_gen_five() {
    use monforge_domain::{ItemDef, UseEffect};
    let mut d = dex();
    let mut beam = d.moves[&id("tackle")].clone();
    beam.id = id("beam");
    d.moves.insert(id("beam"), beam);
    let mv = id("beam");
    let target_species = id("pup");
    let mut rock = d.species[&target_species].clone();
    rock.id = id("rock");
    d.species.insert(id("rock"), rock);
    d.species.get_mut(&target_species).unwrap().machine_moves = vec![mv.clone()];
    d.items.insert(
        id("disc"),
        ItemDef {
            id: id("disc"),
            name: "disc".into(),
            category: ItemCategory::Other,
            price: 0,
            usable_in_battle: false,
            use_effect: Some(UseEffect::TeachMove {
                r#move: mv.clone(),
                reusable: false,
            }),
            held: vec![],
            friendship: 0,
            charms: vec![],
        },
    );
    for (edition, used_up) in [(Edition::DiamondPearl, true), (Edition::BlackWhite, false)] {
        let p = RuleProfile::new(edition, monforge_rules::Compatibility::EditionAccurate);
        let c = generate(&p, &d, &target_species, 20, &mut Rng::from_seed(1)).unwrap();
        let mut bag = Bag::new();
        bag.insert(id("disc"), 1);
        // Fill up to four moves with copies of another slot.
        let filler = c.moves.first().cloned();
        let mut full = c.clone();
        while full.moves.len() < 4 {
            full.moves.push(filler.clone().unwrap());
        }
        assert_eq!(
            teach_move(&p, &d, &mut bag, &id("disc"), &mut full, None),
            Err(UseError::MovesFull)
        );
        let out = teach_move(&p, &d, &mut bag, &id("disc"), &mut full, Some(2)).unwrap();
        assert!(matches!(
            out,
            UseOutcome::Learned {
                forgot: Some(_),
                ..
            }
        ));
        assert_eq!(full.moves[2].id, mv);
        assert_eq!(bag.contains_key(&id("disc")), !used_up, "{edition:?}");
    }
    // Species without the move cannot learn it.
    let p = RuleProfile::new(Edition::XY, monforge_rules::Compatibility::EditionAccurate);
    let mut c = generate(&p, &d, &id("rock"), 20, &mut Rng::from_seed(1)).unwrap();
    let mut bag = Bag::new();
    bag.insert(id("disc"), 1);
    assert_eq!(
        teach_move(&p, &d, &mut bag, &id("disc"), &mut c, None),
        Err(UseError::CannotLearn)
    );
}

#[test]
fn tutors_offer_listed_moves_and_the_reminder_offers_forgotten_ones() {
    let mut d = dex();
    for name in ["beam", "gust", "late"] {
        let mut m = d.moves[&id("tackle")].clone();
        m.id = id(name);
        d.moves.insert(id(name), m);
    }
    {
        let pup = d.species.get_mut(&id("pup")).unwrap();
        pup.tutor_moves = vec![id("beam"), id("tackle")];
        pup.learnset = vec![
            (1, id("tackle")),
            (5, id("gust")),
            (5, id("gust")),
            (30, id("late")),
        ];
    }
    let p = RuleProfile::new(Edition::XY, Compatibility::EditionAccurate);
    let mut c = generate(&p, &d, &id("pup"), 20, &mut Rng::from_seed(3)).unwrap();
    c.moves.retain(|m| m.id == id("tackle"));
    // Only listed moves the creature does not know yet; offer order kept.
    let offered = [id("gust"), id("tackle"), id("beam")];
    assert_eq!(tutor_moves(&d, &c, &offered), vec![id("beam")]);
    // Level-up moves up to the current level, once each, minus known ones.
    assert_eq!(remindable_moves(&d, &c), vec![id("gust")]);
    assert_eq!(learn_move(&d, &mut c, &id("gust"), None), Ok(None));
    assert_eq!(
        learn_move(&d, &mut c, &id("gust"), None),
        Err(UseError::NoEffect)
    );
    assert!(remindable_moves(&d, &c).is_empty());
    c.level = 30;
    assert_eq!(remindable_moves(&d, &c), vec![id("late")]);
    while c.moves.len() < 4 {
        let filler = c.moves[0].clone();
        c.moves.push(filler);
    }
    assert_eq!(
        learn_move(&d, &mut c, &id("late"), None),
        Err(UseError::MovesFull)
    );
    assert_eq!(
        learn_move(&d, &mut c, &id("late"), Some(3)),
        Ok(Some(id("tackle")))
    );
    assert_eq!(c.moves[3].pp, c.moves[3].max_pp);
}

#[test]
fn move_tutors_and_the_reminder_follow_the_editions() {
    let tutors = |e| RuleProfile::new(e, Compatibility::EditionAccurate).has_move_tutors();
    let reminder = |e| RuleProfile::new(e, Compatibility::EditionAccurate).has_move_reminder();
    assert!(!tutors(Edition::GoldSilver));
    assert!(tutors(Edition::Crystal));
    assert!(!tutors(Edition::RubySapphire));
    assert!(tutors(Edition::Emerald));
    assert!(tutors(Edition::XY));
    assert!(!reminder(Edition::Crystal));
    assert!(reminder(Edition::RubySapphire));
}
