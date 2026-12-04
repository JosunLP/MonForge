use monforge_battle::{
    Action, ActionError, Battle, BattleEvent, BattleKind, Outcome, Position,
    ai::{AiPolicy, auto_replace, choose_action},
};
use monforge_domain::*;
use monforge_rules::{Compatibility, Edition, Rng, RuleProfile, factory::generate};
use std::collections::HashMap;

struct TestDex {
    species: HashMap<ContentId, SpeciesDef>,
    moves: HashMap<ContentId, MoveDef>,
}

impl Dex for TestDex {
    fn species(&self, id: &ContentId) -> Option<&SpeciesDef> {
        self.species.get(id)
    }
    fn move_def(&self, id: &ContentId) -> Option<&MoveDef> {
        self.moves.get(id)
    }
}

#[allow(non_snake_case)]
fn P(side: u8) -> Position {
    Position::new(side, 0)
}

fn id(s: &str) -> ContentId {
    ContentId::new(s).unwrap()
}

fn mv(
    name: &str,
    ty: Type,
    cat: MoveCategory,
    power: u16,
    priority: i8,
    effects: Vec<MoveEffect>,
) -> MoveDef {
    MoveDef {
        id: id(&format!("t:{name}")),
        name: name.into(),
        ty,
        category: cat,
        power,
        accuracy: Some(100),
        pp: 20,
        priority,
        target: if cat == MoveCategory::Status
            && effects.iter().any(|e| matches!(e, MoveEffect::Heal { .. }))
        {
            MoveTarget::User
        } else {
            MoveTarget::Opponent
        },
        makes_contact: false,
        sound: false,
        effects,
        field: None,
    }
}

fn dex() -> TestDex {
    let moves = vec![
        mv(
            "tackle",
            Type::Normal,
            MoveCategory::Physical,
            40,
            0,
            vec![],
        ),
        mv("ember", Type::Fire, MoveCategory::Special, 40, 0, vec![]),
        mv("bubble", Type::Water, MoveCategory::Special, 40, 0, vec![]),
        mv("quick", Type::Normal, MoveCategory::Physical, 40, 1, vec![]),
        mv("spook", Type::Ghost, MoveCategory::Special, 40, 0, vec![]),
        mv(
            "jolt",
            Type::Electric,
            MoveCategory::Status,
            0,
            0,
            vec![MoveEffect::Status(StatusChance {
                status: NonVolatileStatus::Paralysis,
                chance: 100,
            })],
        ),
        mv(
            "growl",
            Type::Normal,
            MoveCategory::Status,
            0,
            0,
            vec![MoveEffect::StatChange(StatChange {
                stat: BattleStat::Attack,
                stages: -1,
                to_user: false,
                chance: 100,
            })],
        ),
    ];
    let sp = |name: &str, types: Vec<Type>, base: u16, learn: &[&str], evo: Option<(u8, &str)>| {
        SpeciesDef {
            id: id(&format!("t:{name}")),
            name: name.into(),
            types,
            base_stats: StatBlock::uniform(base),
            growth_rate: GrowthRate::MediumFast,
            base_exp: 64,
            catch_rate: 45,
            female_eighths: Some(4),
            learnset: learn.iter().map(|m| (1, id(&format!("t:{m}")))).collect(),
            abilities: Vec::new(),
            evolves_at_level: evo.map(|(l, s)| (l, id(&format!("t:{s}")))),
            evolutions: Vec::new(),
            egg_groups: Vec::new(),
            egg_cycles: 20,
            egg_moves: Vec::new(),
            breed_item: None,
            machine_moves: Vec::new(),
            tutor_moves: Vec::new(),
        }
    };
    let species = vec![
        sp(
            "fox",
            vec![Type::Fire],
            60,
            &["ember", "tackle", "growl"],
            Some((16, "bigfox")),
        ),
        sp("bigfox", vec![Type::Fire], 80, &["ember", "tackle"], None),
        sp("fish", vec![Type::Water], 60, &["bubble", "tackle"], None),
        sp(
            "rat",
            vec![Type::Normal],
            50,
            &["tackle", "quick", "jolt"],
            None,
        ),
        sp("ghost", vec![Type::Ghost], 50, &["spook"], None),
    ];
    TestDex {
        species: species.into_iter().map(|s| (s.id.clone(), s)).collect(),
        moves: moves.into_iter().map(|m| (m.id.clone(), m)).collect(),
    }
}

fn profile() -> RuleProfile {
    RuleProfile::new(Edition::XY, Compatibility::EditionAccurate)
}

fn make(dex: &TestDex, species: &str, level: u8, seed: u64) -> Creature {
    generate(
        &profile(),
        dex,
        &id(&format!("t:{species}")),
        level,
        &mut Rng::from_seed(seed),
    )
    .unwrap()
}

fn run_ai_battle(seed: u64) -> (Battle, Vec<BattleEvent>) {
    let dex = dex();
    let a = vec![make(&dex, "fox", 12, seed), make(&dex, "rat", 10, seed + 1)];
    let b = vec![
        make(&dex, "fish", 12, seed + 2),
        make(&dex, "rat", 11, seed + 3),
    ];
    let (mut battle, mut log) = Battle::new(
        profile(),
        &dex,
        BattleKind::Trainer,
        [("A".into(), a), ("B".into(), b)],
        seed,
    )
    .unwrap();
    let mut ai_rng = Rng::from_seed(seed ^ 0xabcdef);
    for _ in 0..500 {
        if battle.is_over() {
            break;
        }
        for side in [0, 1] {
            log.extend(auto_replace(&mut battle, side));
        }
        let actions = [0, 1]
            .map(|s| choose_action(&battle, &dex, P(s), AiPolicy::Greedy, &mut ai_rng).unwrap());
        log.extend(battle.play_turn(&dex, actions).unwrap());
    }
    (battle, log)
}

#[test]
fn ai_battle_terminates_with_a_winner() {
    for seed in 0..50 {
        let (battle, log) = run_ai_battle(seed);
        assert!(
            matches!(battle.outcome, Some(Outcome::Won { .. })),
            "seed {seed}"
        );
        assert!(matches!(log.last(), Some(BattleEvent::BattleEnded { .. })));
    }
}

#[test]
fn battles_are_deterministic() {
    let (b1, l1) = run_ai_battle(1234);
    let (b2, l2) = run_ai_battle(1234);
    assert_eq!(l1, l2);
    assert_eq!(b1, b2);
}

#[test]
fn serialised_battle_resumes_identically() {
    let dex = dex();
    let a = vec![make(&dex, "fox", 20, 1)];
    let b = vec![make(&dex, "fish", 20, 2)];
    let (mut battle, _) = Battle::new(
        profile(),
        &dex,
        BattleKind::Trainer,
        [("A".into(), a), ("B".into(), b)],
        5,
    )
    .unwrap();
    battle
        .play_turn(&dex, [Action::mv(0), Action::mv(0)])
        .unwrap();
    let json = serde_json::to_string(&battle).unwrap();
    let mut restored: Battle = serde_json::from_str(&json).unwrap();
    let turn = [Action::mv(1), Action::mv(1)];
    assert_eq!(
        battle.play_turn(&dex, turn.clone()).unwrap(),
        restored.play_turn(&dex, turn).unwrap()
    );
    assert_eq!(battle, restored);
}

#[test]
fn priority_moves_go_first() {
    let dex = dex();
    for seed in 0..20 {
        let fast_fox = make(&dex, "fox", 50, seed);
        let rat = make(&dex, "rat", 5, seed);
        let (mut battle, _) = Battle::new(
            profile(),
            &dex,
            BattleKind::Trainer,
            [("A".into(), vec![fast_fox]), ("B".into(), vec![rat])],
            seed,
        )
        .unwrap();
        // rat slot 1 = quick (priority +1)
        let log = battle
            .play_turn(&dex, [Action::mv(1), Action::mv(1)])
            .unwrap();
        let first = log.iter().find_map(|e| match e {
            BattleEvent::MoveUsed { pos, .. } => Some(pos.side),
            _ => None,
        });
        assert_eq!(first, Some(1));
    }
}

#[test]
fn type_immunity_reported() {
    let dex = dex();
    let rat = make(&dex, "rat", 10, 1);
    let ghost = make(&dex, "ghost", 10, 2);
    let (mut battle, _) = Battle::new(
        profile(),
        &dex,
        BattleKind::Trainer,
        [("A".into(), vec![rat]), ("B".into(), vec![ghost])],
        1,
    )
    .unwrap();
    let log = battle
        .play_turn(&dex, [Action::mv(0), Action::mv(0)])
        .unwrap();
    assert!(log.contains(&BattleEvent::NoEffect { target: P(1) }));
    assert!(log.contains(&BattleEvent::NoEffect { target: P(0) }));
}

#[test]
fn stat_drop_and_paralysis() {
    let dex = dex();
    let fox = make(&dex, "fox", 10, 1);
    let rat = make(&dex, "rat", 10, 2);
    let (mut battle, _) = Battle::new(
        profile(),
        &dex,
        BattleKind::Trainer,
        [("A".into(), vec![fox]), ("B".into(), vec![rat])],
        3,
    )
    .unwrap();
    // fox: ember, tackle, growl → slot 2 = growl ; rat slot 2 = jolt
    let log = battle
        .play_turn(&dex, [Action::mv(2), Action::mv(2)])
        .unwrap();
    assert!(log.iter().any(|e| matches!(
        e,
        BattleEvent::StageChanged {
            pos: Position { side: 1, slot: 0 },
            stat: BattleStat::Attack,
            stage: -1,
            ..
        }
    )));
    assert!(log.contains(&BattleEvent::StatusApplied {
        pos: P(0),
        status: NonVolatileStatus::Paralysis
    }));
    assert_eq!(
        battle.active(0).creature.status,
        Some(NonVolatileStatus::Paralysis)
    );
}

#[test]
fn invalid_actions_are_rejected() {
    let dex = dex();
    let (mut battle, _) = Battle::new(
        profile(),
        &dex,
        BattleKind::Trainer,
        [
            ("A".into(), vec![make(&dex, "fox", 10, 1)]),
            ("B".into(), vec![make(&dex, "rat", 10, 2)]),
        ],
        3,
    )
    .unwrap();
    assert_eq!(
        battle.play_turn(&dex, [Action::mv(9), Action::mv(0)]),
        Err(ActionError::NoSuchMove(9))
    );
    assert_eq!(
        battle.play_turn(&dex, [Action::Run, Action::mv(0)]),
        Err(ActionError::CannotRun)
    );
    assert_eq!(
        battle.play_turn(&dex, [Action::Switch { party: 0 }, Action::mv(0)]),
        Err(ActionError::InvalidSwitch(0))
    );
    assert_eq!(
        battle.play_turn(&dex, [Action::Struggle, Action::mv(0)]),
        Err(ActionError::StruggleNotAllowed)
    );
    assert_eq!(battle.turn, 0);
}

#[test]
fn experience_and_level_up_in_wild_battle() {
    let dex = dex();
    let fox = make(&dex, "fox", 15, 1);
    let start_exp = fox.experience;
    let wild = make(&dex, "fish", 2, 2);
    let (mut battle, _) = Battle::new(
        profile(),
        &dex,
        BattleKind::Wild,
        [("A".into(), vec![fox]), ("wild".into(), vec![wild])],
        9,
    )
    .unwrap();
    let mut log = Vec::new();
    while !battle.is_over() {
        log.extend(
            battle
                .play_turn(&dex, [Action::mv(1), Action::mv(0)])
                .unwrap(),
        );
    }
    assert_eq!(battle.outcome, Some(Outcome::Won { winner: 0 }));
    let [party, _] = battle.into_parties();
    assert!(party[0].experience > start_exp);
    assert!(
        log.iter()
            .any(|e| matches!(e, BattleEvent::ExperienceGained { side: 0, .. }))
    );
}

#[test]
fn hp_invariants_hold_across_many_battles() {
    for seed in 100..160 {
        let (battle, log) = run_ai_battle(seed);
        for side in &battle.sides {
            for c in &side.party {
                assert!(c.hp() <= c.max_hp());
            }
        }
        let ends = log
            .iter()
            .filter(|e| matches!(e, BattleEvent::BattleEnded { .. }))
            .count();
        assert_eq!(ends, 1);
    }
}

/// Golden replay: the event log for a fixed seed must be bit-identical on
/// every platform and architecture (concept §16.2). If a deliberate rule
/// change alters it, bump `RULES_VERSION` and update the hash.
#[test]
fn golden_replay_is_stable_across_platforms() {
    let (_, log) = run_ai_battle(42);
    let json = serde_json::to_vec(&log).unwrap();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in &json {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    assert_eq!(
        format!("{h:016x}"),
        GOLDEN,
        "event log changed ({} events)",
        log.len()
    );
}

const GOLDEN: &str = "86e0b4e6aa18cfaa";

#[test]
fn traded_creatures_gain_more_experience() {
    let dex = dex();
    let gained = |trainer_id: Option<u32>| {
        let fox = make(&dex, "fox", 15, 1);
        let wild = make(&dex, "fish", 2, 2);
        let (mut battle, _) = Battle::new(
            profile(),
            &dex,
            BattleKind::Wild,
            [("A".into(), vec![fox]), ("wild".into(), vec![wild])],
            9,
        )
        .unwrap();
        if let Some(id) = trainer_id {
            battle.set_trainer_id(0, id);
        }
        let mut amount = 0;
        while !battle.is_over() {
            for e in battle
                .play_turn(&dex, [Action::mv(1), Action::mv(0)])
                .unwrap()
            {
                if let BattleEvent::ExperienceGained { amount: a, .. } = e {
                    amount += a;
                }
            }
        }
        amount
    };
    let own = gained(None);
    assert!(own > 0);
    // The fox has trainer id 0 in its origin: same id, no bonus.
    assert_eq!(gained(Some(0)), own);
    assert_eq!(gained(Some(7)), own * 3 / 2);
}
