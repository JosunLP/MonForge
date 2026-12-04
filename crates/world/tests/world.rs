use monforge_domain::ContentId;
use monforge_rules::Rng;
use monforge_world::*;
use std::collections::{BTreeSet, HashMap};

fn id(s: &str) -> ContentId {
    ContentId::new(format!("t:{s}")).unwrap()
}

struct Maps(HashMap<ContentId, MapDef>);

impl MapSource for Maps {
    fn map(&self, id: &ContentId) -> Option<&MapDef> {
        self.0.get(id)
    }
}

fn maps() -> Maps {
    let town: MapDef = serde_json::from_value(serde_json::json!({
        "id": "t:town", "name": "Town", "outdoor": true,
        "tiles": [
            "#########",
            "#...D...#",
            "#.......#",
            "#.\"\"\"...#",
            "#.\"\"\"...#",
            "#.......#",
            "#########"
        ],
        "warps": [{ "at": { "x": 4, "y": 1 }, "map": "t:house", "to": { "x": 2, "y": 2 }, "facing": "up" }],
        "npcs": [
            { "id": "guard", "at": { "x": 7, "y": 5 }, "hidden_if": "pass",
              "script": [{ "op": "say", "text": "Halt!" }] },
            { "id": "kid", "at": { "x": 7, "y": 1 }, "facing": "down", "sight": 3,
              "trainer": "t:kid" }
        ],
        "encounters": { "rate": 100, "slots": [
            { "species": "t:mouse", "min_level": 2, "max_level": 4, "weight": 3 },
            { "species": "t:bird", "min_level": 3, "max_level": 3, "weight": 1 }
        ]}
    }))
    .unwrap();
    let house: MapDef = serde_json::from_value(serde_json::json!({
        "id": "t:house", "name": "House",
        "tiles": [
            "#####",
            "#.=.#",
            "#...#",
            "##D##"
        ],
        "warps": [{ "at": { "x": 2, "y": 3 }, "map": "t:town", "to": { "x": 4, "y": 2 } }],
        "npcs": [{ "id": "clerk", "at": { "x": 2, "y": 0 }, "script": [{ "op": "heal" }] }]
    }))
    .unwrap();
    Maps([(town.id.clone(), town), (house.id.clone(), house)].into())
}

fn no_flags(_: &str) -> bool {
    false
}

#[test]
fn walls_and_npcs_block_movement() {
    let maps = maps();
    let mut rng = Rng::from_seed(1);
    let mut w = WorldState::new(id("town"), Point::new(1, 1));
    assert_eq!(
        w.step(&maps, Direction::Up, &no_flags, &mut rng),
        StepOutcome::Blocked
    );
    assert_eq!(w.facing, Direction::Up);
    assert_eq!(w.pos, Point::new(1, 1));
    // The guard stands on (7, 5).
    let mut w = WorldState::new(id("town"), Point::new(6, 5));
    assert_eq!(
        w.step(&maps, Direction::Right, &no_flags, &mut rng),
        StepOutcome::Blocked
    );
    // Once the flag is set the guard is gone.
    let pass = |f: &str| f == "pass";
    assert_eq!(
        w.step(&maps, Direction::Right, &pass, &mut rng),
        StepOutcome::Moved
    );
}

#[test]
fn warps_move_between_maps_and_back() {
    let maps = maps();
    let mut rng = Rng::from_seed(1);
    let mut w = WorldState::new(id("town"), Point::new(4, 2));
    assert_eq!(
        w.step(&maps, Direction::Up, &no_flags, &mut rng),
        StepOutcome::Warped { map: id("house") }
    );
    assert_eq!((w.map.clone(), w.pos), (id("house"), Point::new(2, 2)));
    assert_eq!(w.facing, Direction::Up);
    assert_eq!(
        w.step(&maps, Direction::Down, &no_flags, &mut rng),
        StepOutcome::Warped { map: id("town") }
    );
    assert_eq!(w.pos, Point::new(4, 2));
}

#[test]
fn npcs_can_be_talked_to_across_counters() {
    let maps = maps();
    let mut w = WorldState::new(id("house"), Point::new(2, 2));
    w.facing = Direction::Up;
    assert_eq!(
        w.facing_npc(&maps, &no_flags).map(|n| n.id.as_str()),
        Some("clerk")
    );
    w.facing = Direction::Left;
    assert!(w.facing_npc(&maps, &no_flags).is_none());
}

#[test]
fn grass_encounters_are_weighted_and_deterministic() {
    let maps = maps();
    let run = |seed| {
        let mut rng = Rng::from_seed(seed);
        let mut counts: HashMap<ContentId, u32> = HashMap::new();
        for _ in 0..400 {
            let mut w = WorldState::new(id("town"), Point::new(2, 3));
            match w.step(&maps, Direction::Down, &no_flags, &mut rng) {
                StepOutcome::WildEncounter { species, level } => {
                    assert!((2..=4).contains(&level));
                    *counts.entry(species).or_default() += 1;
                }
                other => panic!("rate 100 must always encounter, got {other:?}"),
            }
        }
        counts
    };
    let a = run(9);
    assert_eq!(a, run(9));
    let mice = a[&id("mouse")];
    let birds = a[&id("bird")];
    assert_eq!(mice + birds, 400);
    // Weights 3:1.
    assert!((250..=350).contains(&mice), "{mice}");
    // Floor tiles never trigger encounters.
    let mut rng = Rng::from_seed(1);
    let mut w = WorldState::new(id("town"), Point::new(6, 2));
    assert_eq!(
        w.step(&maps, Direction::Down, &no_flags, &mut rng),
        StepOutcome::Moved
    );
}

#[test]
fn trainers_spot_the_player_until_defeated() {
    let maps = maps();
    let mut rng = Rng::from_seed(1);
    // The kid at (7, 1) looks down three tiles: (7,2), (7,3), (7,4).
    let mut w = WorldState::new(id("town"), Point::new(6, 3));
    assert_eq!(
        w.step(&maps, Direction::Right, &no_flags, &mut rng),
        StepOutcome::Spotted {
            npc: "kid".into(),
            trainer: id("kid")
        }
    );
    // The kid walks up to the player at (7, 3) and the player faces it.
    let kid = maps.map(&id("town")).unwrap().npc("kid").unwrap();
    assert_eq!(w.npc_place(kid), (Point::new(7, 2), Direction::Down));
    assert_eq!(w.facing, Direction::Up);
    assert_eq!(
        w.facing_npc(&maps, &no_flags).map(|n| n.id.as_str()),
        Some("kid")
    );
    let defeated: BTreeSet<String> = [TrainerDef::defeat_flag(&id("kid"))].into();
    let flags = |f: &str| defeated.contains(f);
    let mut w = WorldState::new(id("town"), Point::new(6, 3));
    assert_eq!(
        w.step(&maps, Direction::Right, &flags, &mut rng),
        StepOutcome::Moved
    );
}

struct Ctx(BTreeSet<String>);

impl ScriptContext for Ctx {
    fn flag(&self, flag: &str) -> bool {
        self.0.contains(flag)
    }
    fn has_item(&self, item: &ContentId) -> bool {
        item.name() == "parcel"
    }
}

#[test]
fn scripts_branch_on_flags_at_the_time_they_are_reached() {
    let steps: Vec<Step> = serde_json::from_value(serde_json::json!([
        { "op": "if_flag", "flag": "met",
          "then": [{ "op": "say", "text": "Again?" }],
          "else": [
            { "op": "say", "text": "Hello!" },
            { "op": "set_flag", "flag": "met" },
            { "op": "if_flag", "flag": "met", "then": [{ "op": "give_item", "item": "t:tonic", "count": 2 }] }
          ]},
        { "op": "if_item", "item": "t:parcel", "then": [{ "op": "take_item", "item": "t:parcel" }] },
        { "op": "battle", "trainer": "t:kid" },
        { "op": "say", "text": "Done." }
    ]))
    .unwrap();
    let mut ctx = Ctx(BTreeSet::new());
    let mut runner = ScriptRunner::new(None, steps.clone());
    let mut ops = Vec::new();
    while let Some(op) = runner.next(&ctx) {
        if let Op::SetFlag(f) = &op {
            ctx.0.insert(f.clone());
        }
        ops.push(op);
    }
    assert_eq!(
        ops,
        vec![
            Op::Say("Hello!".into()),
            Op::SetFlag("met".into()),
            Op::GiveItem(id("tonic"), 2),
            Op::TakeItem(id("parcel"), 1),
            Op::Battle(id("kid")),
            Op::Say("Done.".into()),
        ]
    );
    // Second conversation takes the other branch.
    let mut runner = ScriptRunner::new(None, steps);
    assert_eq!(runner.next(&ctx), Some(Op::Say("Again?".into())));

    // A runner saved mid-script resumes at the same instruction.
    let json = serde_json::to_string(&runner).unwrap();
    let mut back: ScriptRunner = serde_json::from_str(&json).unwrap();
    assert_eq!(back.next(&ctx), runner.next(&ctx));
    back.abort();
    assert!(back.is_finished());
}

#[test]
fn tiles_outside_the_map_are_walls() {
    let maps = maps();
    let m = maps.map(&id("town")).unwrap();
    assert_eq!(m.tile(Point::new(-1, 0)), Tile::Wall);
    assert_eq!(m.tile(Point::new(100, 1)), Tile::Wall);
    assert_eq!((m.width(), m.height()), (9, 7));
}

struct Vars(std::collections::BTreeMap<String, i64>);

impl ScriptContext for Vars {
    fn flag(&self, _: &str) -> bool {
        false
    }
    fn has_item(&self, _: &ContentId) -> bool {
        false
    }
    fn var(&self, name: &str) -> i64 {
        self.0.get(name).copied().unwrap_or(0)
    }
}

struct At(GameClock);

impl ScriptContext for At {
    fn flag(&self, _: &str) -> bool {
        false
    }
    fn has_item(&self, _: &ContentId) -> bool {
        false
    }
    fn clock(&self) -> GameClock {
        self.0
    }
}

#[test]
fn scripts_branch_on_time_of_day_and_weekday() {
    let steps: Vec<Step> = serde_json::from_value(serde_json::json!([
        { "op": "if_time", "times": ["night"], "weekdays": ["friday", "saturday"],
          "then": [{ "op": "say", "text": "Weekend night market!" }],
          "else": [{ "op": "say", "text": "Closed." }] }
    ]))
    .unwrap();
    let say = |clock: GameClock| {
        let mut runner = ScriptRunner::new(None, steps.clone());
        runner.next(&At(clock))
    };
    let mut clock = GameClock::at_hour(20);
    // Day 0 is a Monday.
    assert_eq!(say(clock), Some(Op::Say("Closed.".into())));
    clock.advance(4 * 24 * 3_600_000, 1);
    assert_eq!(clock.weekday(), Weekday::Friday);
    assert_eq!(say(clock), Some(Op::Say("Weekend night market!".into())));
    clock.advance(16 * 3_600_000, 1);
    assert_eq!(clock.weekday(), Weekday::Saturday);
    assert_eq!(say(clock), Some(Op::Say("Closed.".into())), "noon");
}

#[test]
fn variables_and_choices_drive_scripts() {
    let steps: Vec<Step> = serde_json::from_value(serde_json::json!([
        { "op": "add_var", "var": "visits", "amount": 1 },
        { "op": "if_var", "var": "visits", "cmp": "ge", "value": 2,
          "then": [{ "op": "say", "text": "Back again!" }] },
        { "op": "choice", "text": "Tea?", "options": [
            { "label": "Yes", "steps": [{ "op": "set_var", "var": "tea", "value": 1 }] },
            { "label": "No" }
        ]},
        { "op": "say", "text": "Bye." }
    ]))
    .unwrap();
    let run = |vars: &mut Vars, answer: usize| {
        let mut runner = ScriptRunner::new(None, steps.clone());
        let mut ops = Vec::new();
        while let Some(op) = runner.next(vars) {
            match &op {
                Op::AddVar(v, n) => *vars.0.entry(v.clone()).or_default() += n,
                Op::SetVar(v, n) => {
                    vars.0.insert(v.clone(), *n);
                }
                Op::Choice { labels, .. } => {
                    assert_eq!(labels, &["Yes", "No"]);
                    // Unanswered, the runner keeps asking, also after a save.
                    let json = serde_json::to_string(&runner).unwrap();
                    let mut back: ScriptRunner = serde_json::from_str(&json).unwrap();
                    assert_eq!(back.next(vars), Some(op.clone()));
                    assert!(!runner.choose(7));
                    assert!(runner.choose(answer));
                }
                _ => {}
            }
            ops.push(op);
        }
        ops
    };
    let mut vars = Vars(Default::default());
    let first = run(&mut vars, 1);
    assert!(!first.contains(&Op::Say("Back again!".into())));
    assert_eq!(vars.var("tea"), 0);
    let second = run(&mut vars, 0);
    assert!(second.contains(&Op::Say("Back again!".into())));
    assert_eq!(second.last(), Some(&Op::Say("Bye.".into())));
    assert_eq!(vars.var("tea"), 1);
    assert_eq!(vars.var("visits"), 2);
    assert!(Compare::Lt.holds(1, 2) && !Compare::Ne.holds(3, 3));
}

#[test]
fn scripts_move_npcs_around_obstacles_until_the_map_changes() {
    let maps = maps();
    let mut w = WorldState::new(id("town"), Point::new(1, 5));
    // The guard walks left until the player blocks it.
    assert!(w.move_npc(&maps, &no_flags, "guard", &[Direction::Left; 6]));
    let guard = maps.0[&id("town")].npc("guard").unwrap();
    assert_eq!(w.npc_place(guard), (Point::new(2, 5), Direction::Left));
    // Its new tile blocks the player, its old tile is free.
    let mut rng = Rng::from_seed(1);
    assert_eq!(
        w.step(&maps, Direction::Right, &no_flags, &mut rng),
        StepOutcome::Blocked
    );
    assert!(w.is_free(&maps, &no_flags, Point::new(7, 5)));
    w.face_npc(&maps, &no_flags, "guard", Direction::Up);
    assert_eq!(w.npc_place(guard).1, Direction::Up);
    assert!(!w.move_npc(&maps, &no_flags, "nobody", &[Direction::Up]));
    w.enter(id("house"), Point::new(2, 2));
    assert!(w.moved.is_empty());
}

fn lake() -> Maps {
    let slot = |species: &str, time: &[&str]| serde_json::json!({ "species": species, "min_level": 5, "max_level": 5, "weight": 1, "time": time });
    let lake: MapDef = serde_json::from_value(serde_json::json!({
        "id": "t:lake", "name": "Lake",
        "tiles": [
            "#######",
            "#..~~~#",
            "#..~~~#",
            "#######"
        ],
        "encounter_tables": [
            { "method": "cave", "rate": 100,
              "slots": [slot("t:mole", &["morning", "day"]), slot("t:bat", &["night"])] },
            { "method": "surf", "rate": 100, "slots": [slot("t:duck", &[])] },
            { "method": "old_rod", "rate": 100, "slots": [slot("t:carp", &[])] }
        ]
    }))
    .unwrap();
    Maps([(lake.id.clone(), lake)].into())
}

#[test]
fn the_encounter_rate_can_be_scaled() {
    let maps = lake();
    let walk = |percent: u16| {
        let mut rng = Rng::new(9, 1);
        let rules = EncounterRules {
            rate_percent: percent,
            ..EncounterRules::default()
        };
        let mut w = WorldState::new(id("lake"), Point::new(1, 1));
        let mut found = 0;
        for _ in 0..400 {
            let dir = if w.pos.y == 1 {
                Direction::Down
            } else {
                Direction::Up
            };
            if matches!(
                w.step_with(&maps, dir, &no_flags, &mut rng, rules.clone()),
                StepOutcome::WildEncounter { .. }
            ) {
                found += 1;
            }
        }
        found
    };
    assert_eq!(walk(100), 400);
    assert_eq!(walk(200), 400);
    let half = walk(50);
    assert!((150..=250).contains(&half), "{half}");
    assert_eq!(EncounterRules::default().step_chance(10), 10);
    let scaled = |percent| EncounterRules {
        rate_percent: percent,
        ..EncounterRules::default()
    };
    assert_eq!(scaled(50).step_chance(15), 7);
    assert_eq!(scaled(200).step_chance(60), 100);
}

#[test]
fn caves_and_time_of_day_pick_the_matching_slots() {
    let maps = lake();
    let mut rng = Rng::new(3, 1);
    let day = EncounterRules::default();
    let night = EncounterRules {
        time: monforge_domain::TimeOfDay::Night,
        ..EncounterRules::default()
    };
    let wild = |species: &str| StepOutcome::WildEncounter {
        species: id(species),
        level: 5,
    };
    let mut w = WorldState::new(id("lake"), Point::new(1, 1));
    assert_eq!(
        w.step_with(&maps, Direction::Down, &no_flags, &mut rng, day.clone()),
        wild("mole")
    );
    assert_eq!(
        w.step_with(&maps, Direction::Up, &no_flags, &mut rng, night),
        wild("bat")
    );
    // A repel above the wild level keeps every slot away.
    let repel = EncounterRules {
        repel_level: Some(6),
        ..day.clone()
    };
    for _ in 0..10 {
        let dir = if w.pos.y == 1 {
            Direction::Down
        } else {
            Direction::Up
        };
        assert_eq!(
            w.step_with(&maps, dir, &no_flags, &mut rng, repel.clone()),
            StepOutcome::Moved
        );
    }
    // Same level as the repel still appears.
    let weak = EncounterRules {
        repel_level: Some(5),
        ..day
    };
    let dir = if w.pos.y == 1 {
        Direction::Down
    } else {
        Direction::Up
    };
    assert_eq!(
        w.step_with(&maps, dir, &no_flags, &mut rng, weak),
        wild("mole")
    );
}

#[test]
fn surfing_and_fishing_use_their_own_tables() {
    let maps = lake();
    let mut rng = Rng::new(9, 1);
    let rules = EncounterRules::default();
    let mut w = WorldState::new(id("lake"), Point::new(2, 1));
    w.facing = Direction::Right;
    assert!(w.faces_water(&maps));
    assert_eq!(
        w.fish(&maps, EncounterMethod::OldRod, rules.clone(), &mut rng),
        Some((id("carp"), 5))
    );
    // No table for this rod: nothing bites.
    assert_eq!(
        w.fish(&maps, EncounterMethod::SuperRod, rules.clone(), &mut rng),
        None
    );
    // Water blocks walking until the player surfs.
    assert_eq!(
        w.step(&maps, Direction::Right, &no_flags, &mut rng),
        StepOutcome::Blocked
    );
    assert!(w.start_surf(&maps, &no_flags));
    assert_eq!((w.pos, w.surfing), (Point::new(3, 1), true));
    assert_eq!(
        w.step_with(&maps, Direction::Right, &no_flags, &mut rng, rules.clone()),
        StepOutcome::WildEncounter {
            species: id("duck"),
            level: 5
        }
    );
    // Walls still block while surfing; landing ends surfing.
    w.pos = Point::new(3, 1);
    assert_eq!(
        w.step(&maps, Direction::Up, &no_flags, &mut rng),
        StepOutcome::Blocked
    );
    let landed = w.step(&maps, Direction::Left, &no_flags, &mut rng);
    assert!(matches!(
        landed,
        StepOutcome::Moved | StepOutcome::WildEncounter { .. }
    ));
    assert_eq!((w.pos, w.surfing), (Point::new(2, 1), false));
    // Surfing state survives a save round trip.
    w.surfing = true;
    let json = serde_json::to_string(&w).unwrap();
    assert_eq!(serde_json::from_str::<WorldState>(&json).unwrap(), w);
}

fn field() -> Maps {
    let west: MapDef = serde_json::from_value(serde_json::json!({
        "id": "t:west", "name": "West", "outdoor": true,
        "tiles": [
            "#####",
            "#.c..",
            "#.O..",
            "#....",
            "#####"
        ],
        "connections": [{ "side": "right", "map": "t:east", "offset": -1 }]
    }))
    .unwrap();
    let east: MapDef = serde_json::from_value(serde_json::json!({
        "id": "t:east", "name": "East", "outdoor": true,
        "tiles": [
            "####",
            "####",
            "...#",
            "...#",
            "...#",
            "####"
        ],
        "connections": [{ "side": "left", "map": "t:west", "offset": 1 }]
    }))
    .unwrap();
    let hut: MapDef = serde_json::from_value(serde_json::json!({
        "id": "t:hut", "name": "Hut", "tiles": ["...", "..."]
    }))
    .unwrap();
    Maps(
        [
            (west.id.clone(), west),
            (east.id.clone(), east),
            (hut.id.clone(), hut),
        ]
        .into(),
    )
}

#[test]
fn map_connections_continue_on_the_neighbour() {
    let maps = field();
    let mut rng = Rng::new(1, 1);
    let mut w = WorldState::new(id("west"), Point::new(4, 1));
    // Row 1 continues on row 2 of the east map.
    assert_eq!(
        w.step(&maps, Direction::Right, &no_flags, &mut rng),
        StepOutcome::Warped { map: id("east") }
    );
    assert_eq!(w.pos, Point::new(0, 2));
    assert_eq!(
        w.step(&maps, Direction::Left, &no_flags, &mut rng),
        StepOutcome::Warped { map: id("west") }
    );
    assert_eq!((w.map.clone(), w.pos), (id("west"), Point::new(4, 1)));
    // Arriving on a wall of the neighbour is blocked.
    w.pos = Point::new(4, 3);
    let mut blocked = maps.0.get(&id("east")).unwrap().clone();
    blocked.tiles[4] = "####".into();
    let maps2 = Maps(
        [
            (id("west"), maps.0.get(&id("west")).unwrap().clone()),
            (id("east"), blocked),
        ]
        .into(),
    );
    assert_eq!(
        w.step(&maps2, Direction::Right, &no_flags, &mut rng),
        StepOutcome::Blocked
    );
}

#[test]
fn trees_can_be_cut_and_boulders_pushed_until_the_map_changes() {
    let maps = field();
    let mut rng = Rng::new(1, 1);
    let mut w = WorldState::new(id("west"), Point::new(1, 1));
    w.facing = Direction::Right;
    assert_eq!(w.faced_obstacle(&maps), Some(Tile::Cuttable));
    assert_eq!(
        w.step(&maps, Direction::Right, &no_flags, &mut rng),
        StepOutcome::Blocked
    );
    assert!(w.cut(&maps));
    assert_eq!(
        w.step(&maps, Direction::Right, &no_flags, &mut rng),
        StepOutcome::Moved
    );
    // Boulders block without strength and move with it.
    w.pos = Point::new(1, 2);
    assert_eq!(
        w.step(&maps, Direction::Right, &no_flags, &mut rng),
        StepOutcome::Blocked
    );
    w.strength = true;
    assert_eq!(
        w.step(&maps, Direction::Right, &no_flags, &mut rng),
        StepOutcome::Pushed
    );
    assert_eq!(w.pos, Point::new(1, 2));
    let west = maps.0.get(&id("west")).unwrap();
    assert_eq!(w.tile(west, Point::new(3, 2)), Tile::Boulder);
    assert_eq!(w.tile(west, Point::new(2, 2)), Tile::Floor);
    // The changes survive a save round trip ...
    let json = serde_json::to_string(&w).unwrap();
    assert_eq!(serde_json::from_str::<WorldState>(&json).unwrap(), w);
    // ... but leaving the map restores it.
    w.enter(id("east"), Point::new(0, 2));
    w.enter(id("west"), Point::new(1, 1));
    assert!(!w.strength);
    assert_eq!(w.tile(west, Point::new(2, 1)), Tile::Cuttable);
    assert_eq!(w.tile(west, Point::new(2, 2)), Tile::Boulder);
}

#[test]
fn bikes_only_work_outdoors_and_not_while_surfing() {
    let maps = field();
    let mut w = WorldState::new(id("west"), Point::new(1, 3));
    assert_eq!(w.toggle_bike(&maps), Some(true));
    assert_eq!(w.toggle_bike(&maps), Some(false));
    w.surfing = true;
    assert_eq!(w.toggle_bike(&maps), None);
    let mut inside = WorldState::new(id("hut"), Point::new(0, 0));
    assert_eq!(inside.toggle_bike(&maps), None);
}

#[test]
fn random_and_wait_steps_become_operations() {
    let steps: Vec<Step> = serde_json::from_value(serde_json::json!([
        { "op": "wait", "millis": 250 },
        { "op": "random_var", "var": "roll", "min": -2, "max": 2 },
        { "op": "friendship", "amount": -5 }
    ]))
    .unwrap();
    let mut runner = ScriptRunner::new(None, steps);
    let vars = Vars(Default::default());
    assert_eq!(runner.next(&vars), Some(Op::Wait(250)));
    assert_eq!(
        runner.next(&vars),
        Some(Op::RandomVar("roll".into(), -2, 2))
    );
    assert_eq!(runner.next(&vars), Some(Op::Friendship(-5)));
    assert_eq!(runner.next(&vars), None);
}

#[test]
fn resetting_a_trainer_clears_its_defeat_flag() {
    let steps: Vec<Step> = serde_json::from_value(serde_json::json!([
        { "op": "reset_trainer", "trainer": "t:kid" }
    ]))
    .unwrap();
    let mut runner = ScriptRunner::new(None, steps);
    let vars = Vars(Default::default());
    assert_eq!(
        runner.next(&vars),
        Some(Op::ClearFlag(TrainerDef::defeat_flag(&id("kid"))))
    );
    assert_eq!(runner.next(&vars), None);
}

#[test]
fn smashed_rocks_open_the_way_and_may_hide_a_creature() {
    let quarry: MapDef = serde_json::from_value(serde_json::json!({
        "id": "t:quarry", "name": "Quarry",
        "tiles": ["#####", "#.rr#", "#####"],
        "encounter_tables": [
            { "method": "rock_smash", "rate": 50,
              "slots": [{ "species": "t:mole", "min_level": 7, "max_level": 7, "weight": 1 }] }
        ]
    }))
    .unwrap();
    let maps = Maps([(quarry.id.clone(), quarry)].into());
    let mut found = 0;
    let mut nothing = 0;
    for seed in 0..40 {
        let mut rng = Rng::new(seed, 1);
        let mut w = WorldState::new(id("quarry"), Point::new(1, 1));
        w.facing = Direction::Right;
        assert_eq!(w.faced_obstacle(&maps), Some(Tile::Smashable));
        assert_eq!(
            w.step(&maps, Direction::Right, &no_flags, &mut rng),
            StepOutcome::Blocked
        );
        let rules = EncounterRules {
            repel_level: Some(99),
            ..EncounterRules::default()
        };
        match w.smash(&maps, rules, &mut rng) {
            Some(Some((species, level))) => {
                assert_eq!((species, level), (id("mole"), 7), "repels do not apply");
                found += 1;
            }
            Some(None) => nothing += 1,
            None => panic!("a rock was faced"),
        }
        assert_eq!(
            w.step(&maps, Direction::Right, &no_flags, &mut rng),
            StepOutcome::Moved
        );
    }
    assert!(found > 0 && nothing > 0, "{found} / {nothing}");
    // Nothing to smash on open floor.
    let mut w = WorldState::new(id("quarry"), Point::new(1, 1));
    w.facing = Direction::Left;
    assert_eq!(
        w.smash(&maps, EncounterRules::default(), &mut Rng::new(1, 1)),
        None
    );
}

#[test]
fn trees_with_a_headbutt_table_can_be_shaken() {
    let grove: MapDef = serde_json::from_value(serde_json::json!({
        "id": "t:grove", "name": "Grove",
        "tiles": ["TTTT", "T..T", "TTTT"],
        "encounter_tables": [
            { "method": "headbutt", "rate": 50,
              "slots": [{ "species": "t:bat", "min_level": 4, "max_level": 4, "weight": 1 }] }
        ]
    }))
    .unwrap();
    let plain: MapDef = serde_json::from_value(serde_json::json!({
        "id": "t:plain", "name": "Plain", "tiles": ["TTTT", "T..T", "TTTT"]
    }))
    .unwrap();
    let maps = Maps([(grove.id.clone(), grove), (plain.id.clone(), plain)].into());
    let mut w = WorldState::new(id("grove"), Point::new(1, 1));
    w.facing = Direction::Up;
    assert!(w.faces_headbutt_tree(&maps));
    w.facing = Direction::Right;
    assert!(!w.faces_headbutt_tree(&maps), "floor, not a tree");
    w.facing = Direction::Up;
    let results: Vec<_> = (0..30)
        .map(|s| w.headbutt(&maps, EncounterRules::default(), &mut Rng::new(s, 1)))
        .collect();
    assert!(results.contains(&Some(Some((id("bat"), 4)))));
    assert!(results.contains(&Some(None)));
    // The tree stays.
    assert!(w.faces_headbutt_tree(&maps));
    // Without a table, trees are plain walls.
    let still = WorldState::new(id("plain"), Point::new(1, 1));
    assert_eq!(
        still.headbutt(&maps, EncounterRules::default(), &mut Rng::new(1, 1)),
        None
    );
}

#[test]
fn swarm_slots_appear_only_on_the_swarming_map() {
    let map = |name: &str, swarm: bool| -> MapDef {
        serde_json::from_value(serde_json::json!({
            "id": format!("t:{name}"), "name": name, "tiles": ["\"\""],
            "encounters": { "rate": 100, "slots": [
                { "species": "t:mole", "min_level": 3, "max_level": 3, "weight": 1 },
                { "species": "t:bat", "min_level": 3, "max_level": 3, "weight": 1000, "swarm": swarm }
            ] }
        }))
        .unwrap()
    };
    let a = map("a", true);
    let b = map("b", true);
    let calm = map("calm", false);
    let table = a.table(EncounterMethod::Grass).unwrap();
    let roll = |swarm, seed| {
        let rules = EncounterRules {
            swarm,
            ..EncounterRules::default()
        };
        table.roll(rules, &mut Rng::new(seed, 1)).unwrap().0
    };
    assert!((0..20).all(|s| roll(false, s) == id("mole")));
    assert!((0..20).filter(|s| roll(true, *s) == id("bat")).count() > 15);

    // One of the swarm maps per day, stable for the day, varying over days.
    let maps = [&a, &b, &calm];
    let picks: BTreeSet<_> = (0..30)
        .map(|day| swarm_map(maps.iter().copied(), day).unwrap().clone())
        .collect();
    assert_eq!(picks, [id("a"), id("b")].into_iter().collect());
    assert_eq!(
        swarm_map(maps.iter().copied(), 4),
        swarm_map(maps.iter().copied(), 4)
    );
    assert_eq!(swarm_map([&calm], 4), None);
}

#[test]
fn scripts_and_encounter_slots_follow_the_season() {
    let steps: Vec<Step> = serde_json::from_value(serde_json::json!([
        { "op": "if_time", "seasons": ["winter"],
          "then": [{ "op": "say", "text": "Snow!" }],
          "else": [{ "op": "say", "text": "No snow." }] }
    ]))
    .unwrap();
    let say = |day: u64| {
        let mut clock = GameClock::at_hour(12);
        clock.advance(day * 24 * 3_600_000, 1);
        ScriptRunner::new(None, steps.clone()).next(&At(clock))
    };
    assert_eq!(say(0), Some(Op::Say("No snow.".into())));
    assert_eq!(say(95), Some(Op::Say("Snow!".into())));

    let field: MapDef = serde_json::from_value(serde_json::json!({
        "id": "t:field", "name": "Field", "tiles": ["\"\""],
        "encounters": { "rate": 100, "slots": [
            { "species": "t:mole", "min_level": 3, "max_level": 3, "weight": 1, "seasons": ["spring", "summer"] },
            { "species": "t:bat", "min_level": 3, "max_level": 3, "weight": 1, "seasons": ["winter"] }
        ] }
    }))
    .unwrap();
    let table = field.table(EncounterMethod::Grass).unwrap();
    let roll = |season| {
        table.roll(
            EncounterRules {
                season,
                ..EncounterRules::default()
            },
            &mut Rng::new(3, 1),
        )
    };
    assert_eq!(roll(Season::Summer), Some((id("mole"), 3)));
    assert_eq!(roll(Season::Winter), Some((id("bat"), 3)));
    assert_eq!(roll(Season::Autumn), None);
}

#[test]
fn the_leads_ability_raises_levels_or_avoids_weak_creatures() {
    let map: MapDef = serde_json::from_value(serde_json::json!({
        "id": "t:lead", "name": "lead", "tiles": ["\"\""],
        "encounters": { "rate": 100, "slots": [
            { "species": "t:mole", "min_level": 2, "max_level": 10, "weight": 1 }
        ] }
    }))
    .unwrap();
    let table = map.table(EncounterMethod::Grass).unwrap();
    let rolls = |lead, lead_level| {
        let rules = EncounterRules {
            lead,
            lead_level,
            ..EncounterRules::default()
        };
        (0..400)
            .map(|seed| {
                table
                    .roll(rules.clone(), &mut Rng::new(seed, 1))
                    .map(|r| r.1)
            })
            .collect::<Vec<_>>()
    };
    let top = |r: &[Option<u8>]| r.iter().filter(|l| **l == Some(10)).count();
    let plain = rolls(LeadEncounter::None, 50);
    assert!(plain.iter().all(Option::is_some));
    // 1 in 9 at the top level without, about 5 in 9 with a hustle-like lead.
    assert!(top(&plain) < 80, "{}", top(&plain));
    let high = rolls(LeadEncounter::HighLevel, 50);
    assert!((180..270).contains(&top(&high)), "{}", top(&high));
    // An intimidate-like lead at level 15 avoids levels 2..=10 half the time.
    let avoided = |r: &[Option<u8>]| r.iter().filter(|l| l.is_none()).count();
    let weak = rolls(LeadEncounter::AvoidWeak, 15);
    assert!((150..250).contains(&avoided(&weak)), "{}", avoided(&weak));
    // At level 10 only levels up to 5 can be avoided.
    let close = rolls(LeadEncounter::AvoidWeak, 10);
    assert!(avoided(&close) > 0 && avoided(&close) < avoided(&weak));
    // Without a lead effect the random stream is unchanged: same results
    // as a lead whose effect never applies.
    assert_eq!(rolls(LeadEncounter::AvoidWeak, 0), plain);
}

#[test]
fn the_leads_ability_attracts_creatures_of_its_type() {
    let map: MapDef = serde_json::from_value(serde_json::json!({
        "id": "t:spark", "name": "spark", "tiles": ["\"\""],
        "encounters": { "rate": 100, "slots": [
            { "species": "t:mole", "min_level": 3, "max_level": 3, "weight": 9 },
            { "species": "t:volt", "min_level": 3, "max_level": 3, "weight": 1 }
        ] }
    }))
    .unwrap();
    let table = map.table(EncounterMethod::Grass).unwrap();
    let volts = |favored: Vec<ContentId>| {
        (0..400)
            .filter(|seed| {
                let rules = EncounterRules {
                    favored: favored.clone(),
                    ..EncounterRules::default()
                };
                table.roll(rules, &mut Rng::new(*seed, 1)).unwrap().0 == id("volt")
            })
            .count()
    };
    // 1 in 10 without; about 1/2 + 1/20 with the attraction.
    assert!(volts(Vec::new()) < 70, "{}", volts(Vec::new()));
    let with = volts(vec![id("volt"), id("absent")]);
    assert!((180..270).contains(&with), "{with}");
    // Favored species absent from the table: no extra roll, same results.
    assert_eq!(volts(vec![id("absent")]), volts(Vec::new()));
}

#[test]
fn the_leads_ability_scales_the_fishing_bite_chance() {
    let rules = |bite_percent| EncounterRules {
        bite_percent,
        ..EncounterRules::default()
    };
    assert_eq!(rules(100).bite_chance(25), 25);
    assert_eq!(rules(200).bite_chance(25), 50);
    assert_eq!(rules(1000).bite_chance(25), 100);
    // The step encounter rate is not affected.
    assert_eq!(rules(200).step_chance(25), 25);
    let maps = lake();
    let mut w = WorldState::new(id("lake"), Point::new(2, 1));
    w.facing = Direction::Right;
    let mut rng = Rng::new(9, 1);
    assert_eq!(
        w.fish(&maps, EncounterMethod::OldRod, rules(0), &mut rng),
        None
    );
    assert!(
        w.fish(&maps, EncounterMethod::OldRod, rules(100), &mut rng)
            .is_some()
    );
}

#[test]
fn waterfalls_are_crossed_only_with_the_field_move() {
    let falls: MapDef = serde_json::from_value(serde_json::json!({
        "id": "t:falls", "name": "Falls", "outdoor": true,
        "tiles": [
            "#~#",
            "#W#",
            "#W#",
            "#~#",
            "#.#",
            "#W#"
        ]
    }))
    .unwrap();
    let maps = Maps([(falls.id.clone(), falls)].into());
    let no_flags = |_: &str| false;
    let mut rng = Rng::new(1, 1);
    let mut w = WorldState::new(id("falls"), Point::new(1, 4));
    w.facing = Direction::Up;
    // Surfing onto the pool, the waterfall blocks normal movement.
    assert!(w.start_surf(&maps, &no_flags));
    assert_eq!(w.pos, Point::new(1, 3));
    assert_eq!(
        w.step_with(
            &maps,
            Direction::Up,
            &no_flags,
            &mut rng,
            EncounterRules::default()
        ),
        StepOutcome::Blocked
    );
    assert!(w.faces_waterfall(&maps));
    assert!(w.cross_waterfall(&maps, &no_flags));
    assert_eq!(w.pos, Point::new(1, 0));
    assert!(w.surfing);
    // And back down.
    w.facing = Direction::Down;
    assert!(w.cross_waterfall(&maps, &no_flags));
    assert_eq!(w.pos, Point::new(1, 3));
    // Not without surfing; a waterfall without water behind is a dead end.
    let mut walker = WorldState::new(id("falls"), Point::new(1, 4));
    walker.facing = Direction::Down;
    assert!(!walker.faces_waterfall(&maps));
    walker.surfing = true;
    assert!(!walker.cross_waterfall(&maps, &no_flags));
    assert_eq!(walker.pos, Point::new(1, 4));
}

#[test]
fn dark_maps_stay_dark_until_lit_and_relight_on_return() {
    let mut town = maps();
    let id_town = id("town");
    town.0.get_mut(&id_town).unwrap().dark = true;
    let mut w = WorldState::new(id_town.clone(), Point::new(1, 2));
    assert!(w.in_darkness(&town));
    w.lit = true;
    assert!(!w.in_darkness(&town));
    // Leaving and coming back: dark again.
    w.enter(id_town, Point::new(1, 2));
    assert!(w.in_darkness(&town));
    // Maps without the flag are never dark.
    let lake = lake();
    assert!(!WorldState::new(id("lake"), Point::new(1, 1)).in_darkness(&lake));
}
