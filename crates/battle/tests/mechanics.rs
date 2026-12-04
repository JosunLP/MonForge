//! Doubles, abilities, held/bag items and weather.

use monforge_battle::{
    Action, ActionError, Battle, BattleError, BattleEvent, BattleFormat, BattleKind, MoveBlock,
    Outcome, Position,
    ai::{AiPolicy, auto_replace, choose_actions},
};
use monforge_domain::*;
use monforge_rules::{Compatibility, Edition, Rng, RuleProfile, factory::generate};
use std::collections::HashMap;

#[derive(Default)]
struct TestDex {
    species: HashMap<ContentId, SpeciesDef>,
    moves: HashMap<ContentId, MoveDef>,
    abilities: HashMap<ContentId, AbilityDef>,
    items: HashMap<ContentId, ItemDef>,
}

impl Dex for TestDex {
    fn species(&self, id: &ContentId) -> Option<&SpeciesDef> {
        self.species.get(id)
    }
    fn move_def(&self, id: &ContentId) -> Option<&MoveDef> {
        self.moves.get(id)
    }
    fn ability(&self, id: &ContentId) -> Option<&AbilityDef> {
        self.abilities.get(id)
    }
    fn item(&self, id: &ContentId) -> Option<&ItemDef> {
        self.items.get(id)
    }
}

fn id(s: &str) -> ContentId {
    ContentId::new(format!("t:{s}")).unwrap()
}

const fn p(side: u8, slot: u8) -> Position {
    Position::new(side, slot)
}

fn mv(name: &str, ty: Type, cat: MoveCategory, power: u16, target: MoveTarget) -> MoveDef {
    MoveDef {
        id: id(name),
        name: name.into(),
        ty,
        category: cat,
        power,
        accuracy: None,
        pp: 30,
        priority: 0,
        target,
        makes_contact: false,
        sound: false,
        effects: Vec::new(),
        field: None,
    }
}

fn dex() -> TestDex {
    use MoveCategory::*;
    use MoveTarget::*;
    let mut d = TestDex::default();
    let moves = vec![
        MoveDef {
            makes_contact: true,
            ..mv("tackle", Type::Normal, Physical, 40, Opponent)
        },
        mv("quake", Type::Ground, Physical, 100, AllOthers),
        mv("surf", Type::Water, Special, 90, AllOpponents),
        mv("spark", Type::Electric, Special, 60, Opponent),
        mv("ember", Type::Fire, Special, 40, Opponent),
        mv("bubble", Type::Water, Special, 40, Opponent),
        MoveDef {
            effects: vec![MoveEffect::SetWeather {
                weather: Weather::Rain,
            }],
            ..mv("raindance", Type::Water, Status, 0, Field)
        },
        MoveDef {
            effects: vec![MoveEffect::SetWeather {
                weather: Weather::Sandstorm,
            }],
            ..mv("sandstorm", Type::Rock, Status, 0, Field)
        },
        MoveDef {
            effects: vec![MoveEffect::Status(StatusChance {
                status: NonVolatileStatus::Poison,
                chance: 100,
            })],
            ..mv("poisongas", Type::Poison, Status, 0, Opponent)
        },
        mv("smash", Type::Fighting, Physical, 250, Opponent),
        MoveDef {
            effects: vec![MoveEffect::Confuse { chance: 100 }],
            ..mv("confuseray", Type::Ghost, Status, 0, Opponent)
        },
        MoveDef {
            accuracy: Some(100),
            ..mv("strike", Type::Normal, Physical, 1, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::Flinch { chance: 100 }],
            accuracy: Some(100),
            ..mv("jab", Type::Normal, Physical, 1, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::Attract],
            ..mv("charm", Type::Normal, Status, 0, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::SetScreen {
                screen: Screen::Reflect,
            }],
            ..mv("wallup", Type::Psychic, Status, 0, User)
        },
        MoveDef {
            effects: vec![MoveEffect::SetScreen {
                screen: Screen::Mist,
            }],
            ..mv("veil", Type::Ice, Status, 0, User)
        },
        MoveDef {
            effects: vec![MoveEffect::SetScreen {
                screen: Screen::Tailwind,
            }],
            ..mv("breeze", Type::Flying, Status, 0, User)
        },
        MoveDef {
            effects: vec![MoveEffect::StatChange(StatChange {
                stat: BattleStat::Attack,
                stages: -1,
                to_user: false,
                chance: 100,
            })],
            ..mv("growl", Type::Normal, Status, 0, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::SetHazard {
                hazard: Hazard::Spikes,
            }],
            ..mv("spikes", Type::Ground, Status, 0, Field)
        },
        MoveDef {
            accuracy: Some(70),
            effects: vec![
                MoveEffect::WeatherAccuracy {
                    weather: Weather::Rain,
                    accuracy: None,
                },
                MoveEffect::WeatherAccuracy {
                    weather: Weather::Sun,
                    accuracy: Some(50),
                },
            ],
            ..mv("thunder", Type::Electric, Special, 110, Opponent)
        },
        MoveDef {
            accuracy: Some(100),
            effects: vec![MoveEffect::WeatherPower {
                weather: Weather::Rain,
                percent: 50,
            }],
            ..mv("solar", Type::Grass, Special, 120, Opponent)
        },
        MoveDef {
            accuracy: Some(100),
            effects: vec![MoveEffect::WeatherBall],
            ..mv("wball", Type::Normal, Special, 50, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::WeatherHeal],
            ..mv("moonlight", Type::Normal, Status, 0, User)
        },
        MoveDef {
            effects: vec![MoveEffect::LeechSeed],
            ..mv("seed", Type::Grass, Status, 0, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::Disable],
            ..mv("disable", Type::Normal, Status, 0, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::Taunt],
            ..mv("taunt", Type::Dark, Status, 0, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::Torment],
            ..mv("torment", Type::Dark, Status, 0, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::BlockEscape],
            ..mv("glare", Type::Normal, Status, 0, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::Imprison],
            ..mv("imprison", Type::Psychic, Status, 0, User)
        },
        MoveDef {
            effects: vec![MoveEffect::Curse],
            ..mv("curse", Type::Ghost, Status, 0, User)
        },
        MoveDef {
            effects: vec![MoveEffect::Trap],
            accuracy: Some(100),
            ..mv("wrap", Type::Normal, Physical, 15, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::ForceSwitch],
            priority: -6,
            ..mv("roar", Type::Normal, Status, 0, Opponent)
        },
        MoveDef {
            sound: true,
            ..mv("hum", Type::Normal, Special, 60, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::Pivot],
            makes_contact: true,
            ..mv("zip", Type::Bug, Physical, 30, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::Root],
            ..mv("root", Type::Grass, Status, 0, User)
        },
        MoveDef {
            effects: vec![MoveEffect::HighCrit],
            ..mv("slash", Type::Normal, Physical, 70, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::StatChange(StatChange {
                stat: BattleStat::Attack,
                stages: 2,
                to_user: true,
                chance: 100,
            })],
            ..mv("sharpen", Type::Normal, Status, 0, User)
        },
        MoveDef {
            effects: vec![MoveEffect::SuppressAbility],
            ..mv("gastro", Type::Poison, Status, 0, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::SwapAbilities],
            ..mv("skillswap", Type::Psychic, Status, 0, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::SetAbility {
                ability: id("levitate"),
            }],
            ..mv("worry", Type::Grass, Status, 0, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::KnockOff],
            ..mv("knockoff", Type::Dark, Physical, 60, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::StealItem],
            ..mv("thief", Type::Dark, Physical, 40, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::SwapItems],
            ..mv("trick", Type::Psychic, Status, 0, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::SetHazard {
                hazard: Hazard::StealthRock,
            }],
            ..mv("shards", Type::Rock, Status, 0, Field)
        },
        MoveDef {
            effects: vec![MoveEffect::SetHazard {
                hazard: Hazard::ToxicSpikes,
            }],
            ..mv("thorns", Type::Poison, Status, 0, Field)
        },
        MoveDef {
            effects: vec![
                MoveEffect::StatChange(StatChange {
                    stat: BattleStat::Evasion,
                    stages: -1,
                    to_user: false,
                    chance: 100,
                }),
                MoveEffect::ClearField,
            ],
            ..mv("fog", Type::Flying, Status, 0, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::Charge {
                skip_in: Some(Weather::Sun),
                vanish: None,
            }],
            accuracy: Some(100),
            ..mv("beam", Type::Grass, Special, 120, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::Charge {
                skip_in: None,
                vanish: Some(Vanish::Air),
            }],
            accuracy: Some(100),
            makes_contact: true,
            ..mv("soar", Type::Flying, Physical, 90, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::HitsVanished {
                vanish: Vanish::Air,
                double: true,
            }],
            accuracy: Some(100),
            ..mv("gust", Type::Flying, Special, 40, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::FocusEnergy],
            ..mv("pump", Type::Normal, Status, 0, User)
        },
        MoveDef {
            effects: vec![MoveEffect::Pursuit],
            makes_contact: true,
            ..mv("chase", Type::Normal, Physical, 40, Opponent)
        },
        MoveDef {
            effects: vec![MoveEffect::ClearHazards],
            makes_contact: true,
            ..mv("spin", Type::Normal, Physical, 20, Opponent)
        },
    ];
    for m in moves {
        d.moves.insert(m.id.clone(), m);
    }
    let abilities = vec![
        (
            "raindish",
            vec![AbilityEffect::WeatherHeal {
                weather: Weather::Rain,
                denominator: 16,
            }],
        ),
        (
            "icebody",
            vec![AbilityEffect::WeatherHeal {
                weather: Weather::Hail,
                denominator: 16,
            }],
        ),
        ("holdfast", vec![AbilityEffect::HoldFast]),
        (
            "clearhide",
            vec![AbilityEffect::KeepStats { stats: vec![] }],
        ),
        (
            "keenclaw",
            vec![AbilityEffect::KeepStats {
                stats: vec![BattleStat::Attack],
            }],
        ),
        (
            "intimidate",
            vec![AbilityEffect::EntryStatChange {
                stat: BattleStat::Attack,
                stages: -1,
            }],
        ),
        (
            "voltabsorb",
            vec![AbilityEffect::TypeImmunity {
                ty: Type::Electric,
                heal_denominator: Some(4),
            }],
        ),
        (
            "levitate",
            vec![AbilityEffect::TypeImmunity {
                ty: Type::Ground,
                heal_denominator: None,
            }],
        ),
        ("sturdy", vec![AbilityEffect::Sturdy]),
        (
            "drizzle",
            vec![AbilityEffect::EntryWeather {
                weather: Weather::Rain,
            }],
        ),
        (
            "static",
            vec![AbilityEffect::ContactStatus {
                status: NonVolatileStatus::Paralysis,
                chance: 100,
            }],
        ),
        (
            "immunity",
            vec![AbilityEffect::StatusImmunity {
                status: NonVolatileStatus::Poison,
            }],
        ),
        ("fleet", vec![AbilityEffect::Escape]),
        ("anchor", vec![AbilityEffect::Anchored]),
        ("bedrock", vec![AbilityEffect::CritImmunity]),
        ("muffled", vec![AbilityEffect::SoundImmunity]),
        (
            "snare",
            vec![AbilityEffect::TrapOpponents {
                only_types: vec![],
                except_types: vec![Type::Water],
            }],
        ),
        (
            "steady",
            [
                Volatile::Confusion,
                Volatile::Attraction,
                Volatile::Flinch,
                Volatile::Taunt,
            ]
            .into_iter()
            .map(|volatile| AbilityEffect::VolatileImmunity { volatile })
            .collect(),
        ),
    ];
    for (name, effects) in abilities {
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
    let item = |name: &str, category, use_effect: Option<UseEffect>, held| ItemDef {
        id: id(name),
        name: name.into(),
        category,
        price: 100,
        usable_in_battle: use_effect.is_some(),
        use_effect,
        held,
        friendship: 0,
        charms: vec![],
    };
    let items = vec![
        item(
            "drops",
            ItemCategory::Battle,
            Some(UseEffect::Focus),
            vec![],
        ),
        item(
            "antiburn",
            ItemCategory::Medicine,
            Some(UseEffect::CureStatus {
                status: Some(NonVolatileStatus::Burn),
            }),
            vec![],
        ),
        item(
            "fullcure",
            ItemCategory::Medicine,
            Some(UseEffect::CureStatus { status: None }),
            vec![],
        ),
        item(
            "potion",
            ItemCategory::Medicine,
            Some(UseEffect::HealHp { amount: Some(20) }),
            vec![],
        ),
        item(
            "revive",
            ItemCategory::Medicine,
            Some(UseEffect::Revive { denominator: 2 }),
            vec![],
        ),
        item(
            "ball",
            ItemCategory::Ball,
            Some(UseEffect::Ball {
                modifier: Some(4096),
                bonus: vec![],
                after_catch: vec![],
            }),
            vec![],
        ),
        item(
            "duskball",
            ItemCategory::Ball,
            Some(UseEffect::Ball {
                modifier: Some(4096),
                bonus: vec![BallBonus::Setting {
                    settings: vec![BattleSetting::Night, BattleSetting::Cave],
                    modifier: 14336,
                }],
                after_catch: vec![],
            }),
            vec![],
        ),
        item(
            "repeatball",
            ItemCategory::Ball,
            Some(UseEffect::Ball {
                modifier: Some(4096),
                bonus: vec![BallBonus::Caught { modifier: 12288 }],
                after_catch: vec![],
            }),
            vec![],
        ),
        item(
            "quickball",
            ItemCategory::Ball,
            Some(UseEffect::Ball {
                modifier: Some(4096),
                bonus: vec![BallBonus::FirstTurn { modifier: 20480 }],
                after_catch: vec![],
            }),
            vec![],
        ),
        item(
            "netball",
            ItemCategory::Ball,
            Some(UseEffect::Ball {
                modifier: Some(4096),
                bonus: vec![BallBonus::TargetType {
                    types: vec![Type::Water],
                    modifier: 12288,
                }],
                after_catch: vec![],
            }),
            vec![],
        ),
        item(
            "timerball",
            ItemCategory::Ball,
            Some(UseEffect::Ball {
                modifier: Some(4096),
                bonus: vec![BallBonus::Turns {
                    per_turn: 4096,
                    max: 16384,
                }],
                after_catch: vec![],
            }),
            vec![],
        ),
        item(
            "nestball",
            ItemCategory::Ball,
            Some(UseEffect::Ball {
                modifier: Some(4096),
                bonus: vec![BallBonus::LowLevel {
                    level: 41,
                    per_level: 410,
                }],
                after_catch: vec![],
            }),
            vec![],
        ),
        item(
            "careball",
            ItemCategory::Ball,
            Some(UseEffect::Ball {
                modifier: None,
                bonus: vec![],
                after_catch: vec![CatchEffect::Heal, CatchEffect::Friendship { value: 200 }],
            }),
            vec![],
        ),
        item(
            "masterball",
            ItemCategory::Ball,
            Some(UseEffect::Ball {
                modifier: None,
                bonus: vec![],
                after_catch: vec![],
            }),
            vec![],
        ),
        item(
            "shell",
            ItemCategory::Held,
            None,
            vec![HeldEffect::FreeSwitch],
        ),
        item(
            "smokeball",
            ItemCategory::Held,
            None,
            vec![HeldEffect::Escape],
        ),
        item(
            "leftovers",
            ItemCategory::Held,
            None,
            vec![HeldEffect::Leftovers { denominator: 16 }],
        ),
        item(
            "band",
            ItemCategory::Held,
            None,
            vec![HeldEffect::Choice {
                stat: BattleStat::Attack,
            }],
        ),
        item(
            "sash",
            ItemCategory::Held,
            None,
            vec![HeldEffect::FocusSash],
        ),
        item(
            "berry",
            ItemCategory::Berry,
            None,
            vec![HeldEffect::PinchHeal {
                amount: None,
                denominator: Some(4),
            }],
        ),
        item(
            "pecha",
            ItemCategory::Berry,
            None,
            vec![HeldEffect::StatusBerry {
                status: Some(NonVolatileStatus::Poison),
            }],
        ),
    ];
    for i in items {
        d.items.insert(i.id.clone(), i);
    }
    let sp = |name: &str, types: Vec<Type>, base: u16, moves: &[&str], ability: &str| SpeciesDef {
        id: id(name),
        name: name.into(),
        types,
        base_stats: StatBlock::uniform(base),
        growth_rate: GrowthRate::MediumFast,
        base_exp: 100,
        catch_rate: 255,
        female_eighths: Some(4),
        learnset: moves.iter().map(|m| (1, id(m))).collect(),
        abilities: if ability.is_empty() {
            vec![]
        } else {
            vec![id(ability)]
        },
        evolves_at_level: None,
        evolutions: Vec::new(),
        egg_groups: Vec::new(),
        egg_cycles: 20,
        egg_moves: Vec::new(),
        breed_item: None,
        machine_moves: Vec::new(),
        tutor_moves: Vec::new(),
    };
    let species = vec![
        sp("mole", vec![Type::Ground], 80, &["quake", "tackle"], ""),
        sp(
            "seal",
            vec![Type::Water],
            80,
            &["surf", "bubble", "raindance"],
            "drizzle",
        ),
        sp(
            "bolt",
            vec![Type::Electric],
            70,
            &["spark", "tackle"],
            "static",
        ),
        sp("eel", vec![Type::Water], 70, &["bubble"], "voltabsorb"),
        sp("bat", vec![Type::Flying], 70, &["tackle"], "levitate"),
        sp("dog", vec![Type::Normal], 70, &["tackle"], "intimidate"),
        sp(
            "rock",
            vec![Type::Rock],
            40,
            &["tackle", "sandstorm"],
            "sturdy",
        ),
        sp("brute", vec![Type::Fighting], 120, &["smash", "tackle"], ""),
        sp(
            "toad",
            vec![Type::Normal],
            70,
            &["poisongas", "tackle"],
            "immunity",
        ),
        sp(
            "pup",
            vec![Type::Normal],
            60,
            &["tackle", "ember", "poisongas"],
            "",
        ),
        sp(
            "jester",
            vec![Type::Normal],
            70,
            &["confuseray", "tackle", "charm"],
            "",
        ),
        sp("sprinter", vec![Type::Normal], 100, &["strike"], ""),
        sp(
            "heckler",
            vec![Type::Normal],
            70,
            &["confuseray", "charm", "jab", "taunt"],
            "",
        ),
        sp("trapper", vec![Type::Normal], 70, &["tackle"], "snare"),
        sp("watcher", vec![Type::Normal], 70, &["glare", "tackle"], ""),
        sp("runner", vec![Type::Normal], 70, &["tackle"], "fleet"),
        sp("limpet", vec![Type::Water], 30, &["tackle"], "anchor"),
        sp("hummer", vec![Type::Normal], 60, &["hum", "tackle"], ""),
        sp("earmuff", vec![Type::Normal], 30, &["tackle"], "muffled"),
        sp("sprout", vec![Type::Grass], 30, &["root", "tackle"], ""),
        sp("darter", vec![Type::Bug], 120, &["zip", "tackle"], ""),
        sp(
            "stoic",
            vec![Type::Normal],
            70,
            &["tackle", "wallup"],
            "steady",
        ),
        sp("howler", vec![Type::Normal], 90, &["roar", "tackle"], ""),
        sp(
            "sky",
            vec![Type::Normal],
            90,
            &["thunder", "solar", "wball", "moonlight"],
            "",
        ),
        sp(
            "vine",
            vec![Type::Grass],
            90,
            &["seed", "wrap", "strike"],
            "",
        ),
        sp(
            "jinx",
            vec![Type::Ghost],
            60,
            &["disable", "taunt", "torment", "curse"],
            "",
        ),
        sp("brick", vec![Type::Normal], 60, &["curse", "tackle"], ""),
        sp(
            "sealer",
            vec![Type::Psychic],
            80,
            &["imprison", "tackle"],
            "",
        ),
        sp(
            "duelist",
            vec![Type::Normal],
            100,
            &["sharpen", "slash", "strike"],
            "",
        ),
        sp(
            "mime",
            vec![Type::Normal],
            80,
            &["gastro", "skillswap", "worry", "spark"],
            "static",
        ),
        sp(
            "rogue",
            vec![Type::Normal],
            60,
            &["knockoff", "thief", "trick", "tackle"],
            "",
        ),
        sp(
            "builder",
            vec![Type::Normal],
            200,
            &["wallup", "spikes", "shards", "tackle"],
            "",
        ),
        sp("wall", vec![Type::Normal], 250, &["strike"], ""),
        sp(
            "thorner",
            vec![Type::Normal],
            200,
            &["thorns", "tackle"],
            "",
        ),
        sp("slug", vec![Type::Poison], 60, &["tackle"], ""),
        sp(
            "plated",
            vec![Type::Normal],
            60,
            &["growl", "tackle"],
            "clearhide",
        ),
        sp(
            "clawed",
            vec![Type::Normal],
            60,
            &["growl", "tackle"],
            "keenclaw",
        ),
        sp("clinger", vec![Type::Normal], 250, &["strike"], "holdfast"),
        sp("basker", vec![Type::Normal], 80, &["tackle"], "raindish"),
        sp("frosty", vec![Type::Normal], 80, &["tackle"], "icebody"),
        sp("charger", vec![Type::Grass], 80, &["beam", "tackle"], ""),
        sp("flyer", vec![Type::Normal], 150, &["soar", "tackle"], ""),
        sp("gusty", vec![Type::Normal], 50, &["tackle", "gust"], ""),
        sp("pumper", vec![Type::Normal], 100, &["strike", "pump"], ""),
        sp("chaser", vec![Type::Normal], 40, &["chase"], ""),
        sp("spinner", vec![Type::Normal], 60, &["spin"], ""),
        sp("fogger", vec![Type::Normal], 60, &["fog", "spikes"], ""),
        sp(
            "misty",
            vec![Type::Ice],
            90,
            &["veil", "breeze", "tackle"],
            "",
        ),
        sp("growler", vec![Type::Normal], 60, &["growl", "tackle"], ""),
        sp("monolith", vec![Type::Rock], 80, &["tackle"], "bedrock"),
        sp(
            "kite",
            vec![Type::Grass, Type::Flying],
            120,
            &["root", "tackle"],
            "",
        ),
        sp(
            "floater",
            vec![Type::Grass],
            120,
            &["root", "tackle"],
            "levitate",
        ),
    ];
    for s in species {
        d.species.insert(s.id.clone(), s);
    }
    d
}

fn xy() -> RuleProfile {
    RuleProfile::new(Edition::XY, Compatibility::EditionAccurate)
}

fn make(dex: &TestDex, species: &str, level: u8, seed: u64) -> Creature {
    generate(&xy(), dex, &id(species), level, &mut Rng::from_seed(seed)).unwrap()
}

fn holding(mut c: Creature, item: &str) -> Creature {
    c.held_item = Some(id(item));
    c
}

fn trainer(
    dex: &TestDex,
    format: BattleFormat,
    a: Vec<Creature>,
    b: Vec<Creature>,
    seed: u64,
) -> (Battle, Vec<BattleEvent>) {
    Battle::with_format(
        xy(),
        dex,
        BattleKind::Trainer,
        format,
        [("A".into(), a), ("B".into(), b)],
        seed,
    )
    .unwrap()
}

// ---------------------------------------------------------------------
// Double battles
// ---------------------------------------------------------------------

#[test]
fn doubles_put_two_creatures_per_side_on_the_field() {
    let d = dex();
    let (battle, log) = trainer(
        &d,
        BattleFormat::Double,
        vec![
            make(&d, "pup", 20, 1),
            make(&d, "mole", 20, 2),
            make(&d, "pup", 20, 3),
        ],
        vec![make(&d, "pup", 20, 4), make(&d, "pup", 20, 5)],
        1,
    );
    assert_eq!(battle.live_positions().len(), 4);
    let switched = log
        .iter()
        .filter(|e| matches!(e, BattleEvent::SwitchedIn { .. }))
        .count();
    assert_eq!(switched, 4);
    assert_eq!(battle.side(0).reserves(), vec![2]);
}

#[test]
fn doubles_require_an_action_for_every_live_position() {
    let d = dex();
    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Double,
        vec![make(&d, "pup", 20, 1), make(&d, "pup", 20, 2)],
        vec![make(&d, "pup", 20, 4), make(&d, "pup", 20, 5)],
        1,
    );
    let partial = vec![
        (p(0, 0), Action::mv(0)),
        (p(1, 0), Action::mv(0)),
        (p(1, 1), Action::mv(0)),
    ];
    assert_eq!(
        battle.play_turn_with(&d, partial),
        Err(ActionError::MissingAction(p(0, 1)))
    );
    // The singles shortcut is rejected as well.
    assert!(
        battle
            .play_turn(&d, [Action::mv(0), Action::mv(0)])
            .is_err()
    );
}

#[test]
fn spread_move_hits_ally_and_both_opponents_with_reduced_damage() {
    let d = dex();
    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Double,
        vec![make(&d, "mole", 50, 1), make(&d, "pup", 50, 2)],
        vec![make(&d, "pup", 50, 3), make(&d, "bat", 50, 4)],
        7,
    );
    let tackle = |t| Action::Move {
        slot: 1,
        target: Some(t),
        switch_to: None,
    };
    let log = battle
        .play_turn_with(
            &d,
            vec![
                (p(0, 0), Action::mv(0)), // quake: all others
                (p(0, 1), tackle(p(1, 0))),
                (p(1, 0), Action::mv(0)),
                (p(1, 1), Action::mv(0)),
            ],
        )
        .unwrap();
    let quake_targets: Vec<Position> = log
        .iter()
        .skip_while(|e| !matches!(e, BattleEvent::MoveUsed { pos, .. } if *pos == p(0, 0)))
        .skip(1)
        .take_while(|e| !matches!(e, BattleEvent::MoveUsed { .. }))
        .filter_map(|e| match e {
            BattleEvent::Damaged { target, .. } => Some(*target),
            _ => None,
        })
        .collect();
    // The ally and the normal-type opponent are hit; levitate negates it.
    assert!(quake_targets.contains(&p(0, 1)));
    assert!(quake_targets.contains(&p(1, 0)));
    assert!(!quake_targets.contains(&p(1, 1)));
    assert!(log.contains(&BattleEvent::AbilityActivated {
        pos: p(1, 1),
        ability: id("levitate")
    }));
}

#[test]
fn single_target_moves_retarget_when_the_target_fainted() {
    let d = dex();
    let weak = {
        let mut c = make(&d, "pup", 5, 3);
        c.current_hp = 1;
        c
    };
    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Double,
        vec![make(&d, "brute", 60, 1), make(&d, "brute", 60, 2)],
        vec![weak, make(&d, "pup", 60, 4)],
        3,
    );
    let at = |t| Action::Move {
        slot: 1,
        target: Some(t),
        switch_to: None,
    };
    let log = battle
        .play_turn_with(
            &d,
            vec![
                (p(0, 0), at(p(1, 0))),
                (p(0, 1), at(p(1, 0))),
                (p(1, 0), Action::mv(1)),
                (p(1, 1), Action::mv(1)),
            ],
        )
        .unwrap();
    assert!(log.contains(&BattleEvent::Fainted {
        pos: p(1, 0),
        party: 0
    }));
    // The second attacker hits the remaining opponent instead.
    assert!(
        log.iter()
            .any(|e| matches!(e, BattleEvent::Damaged { target, .. } if *target == p(1, 1)))
    );
}

#[test]
fn double_battle_requires_supporting_profile() {
    let d = dex();
    let rb = RuleProfile::new(Edition::RedBlue, Compatibility::EditionAccurate);
    let err = Battle::with_format(
        rb,
        &d,
        BattleKind::Trainer,
        BattleFormat::Double,
        [
            ("A".into(), vec![make(&d, "pup", 5, 1)]),
            ("B".into(), vec![make(&d, "pup", 5, 2)]),
        ],
        1,
    )
    .unwrap_err();
    assert_eq!(err, BattleError::UnsupportedFormat);
}

fn run_double_ai(seed: u64) -> (Battle, Vec<BattleEvent>) {
    let d = dex();
    let team = |s: u64| {
        vec![
            make(&d, "mole", 30, s),
            make(&d, "seal", 30, s + 1),
            make(&d, "bolt", 30, s + 2),
            holding(make(&d, "dog", 30, s + 3), "leftovers"),
        ]
    };
    let (mut battle, mut log) =
        trainer(&d, BattleFormat::Double, team(seed), team(seed + 10), seed);
    let mut ai = Rng::from_seed(seed ^ 0x5eed);
    for _ in 0..400 {
        if battle.is_over() {
            break;
        }
        for side in [0, 1] {
            log.extend(auto_replace(&mut battle, side));
        }
        let mut choices = choose_actions(&battle, &d, 0, AiPolicy::Greedy, &mut ai);
        choices.extend(choose_actions(&battle, &d, 1, AiPolicy::Random, &mut ai));
        log.extend(battle.play_turn_with(&d, choices).unwrap());
    }
    (battle, log)
}

#[test]
fn double_ai_battles_terminate_and_are_deterministic() {
    for seed in 0..25 {
        let (battle, log) = run_double_ai(seed);
        assert!(
            matches!(battle.outcome, Some(Outcome::Won { .. })),
            "seed {seed}"
        );
        let (battle2, log2) = run_double_ai(seed);
        assert_eq!(log, log2);
        assert_eq!(battle, battle2);
        for side in &battle.sides {
            for c in &side.party {
                assert!(c.hp() <= c.max_hp());
            }
        }
    }
}

#[test]
fn double_battle_round_trips_through_serde() {
    let (battle, _) = run_double_ai(3);
    let json = serde_json::to_string(&battle).unwrap();
    let back: Battle = serde_json::from_str(&json).unwrap();
    assert_eq!(battle, back);
}

// ---------------------------------------------------------------------
// Abilities
// ---------------------------------------------------------------------

#[test]
fn intimidate_lowers_attack_of_all_opponents_on_entry() {
    let d = dex();
    let (battle, log) = trainer(
        &d,
        BattleFormat::Double,
        vec![make(&d, "dog", 20, 1), make(&d, "pup", 20, 2)],
        vec![make(&d, "pup", 20, 3), make(&d, "pup", 20, 4)],
        1,
    );
    assert_eq!(battle.combatant(p(1, 0)).stage(BattleStat::Attack), -1);
    assert_eq!(battle.combatant(p(1, 1)).stage(BattleStat::Attack), -1);
    assert_eq!(battle.combatant(p(0, 1)).stage(BattleStat::Attack), 0);
    assert!(log.contains(&BattleEvent::AbilityActivated {
        pos: p(0, 0),
        ability: id("intimidate")
    }));
}

#[test]
fn abilities_are_ignored_before_generation_3() {
    let d = dex();
    let gs = RuleProfile::new(Edition::GoldSilver, Compatibility::EditionAccurate);
    let mut dog = make(&d, "dog", 20, 1);
    dog.ability = Some(id("intimidate"));
    let (battle, _) = Battle::new(
        gs,
        &d,
        BattleKind::Trainer,
        [
            ("A".into(), vec![dog]),
            ("B".into(), vec![make(&d, "pup", 20, 2)]),
        ],
        1,
    )
    .unwrap();
    assert_eq!(battle.active(1).stage(BattleStat::Attack), 0);
}

#[test]
fn absorb_ability_heals_instead_of_taking_damage() {
    let d = dex();
    let mut eel = make(&d, "eel", 30, 2);
    eel.current_hp /= 2;
    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Single,
        vec![make(&d, "bolt", 30, 1)],
        vec![eel],
        4,
    );
    let before = battle.active(1).hp();
    let log = battle
        .play_turn(&d, [Action::mv(0), Action::mv(0)])
        .unwrap();
    assert!(log.contains(&BattleEvent::AbilityActivated {
        pos: p(1, 0),
        ability: id("voltabsorb")
    }));
    assert!(
        !log.iter()
            .any(|e| matches!(e, BattleEvent::Damaged { target, .. } if *target == p(1, 0)))
    );
    assert!(battle.active(1).hp() > before);
}

#[test]
fn sturdy_survives_a_one_hit_knockout_from_full_hp() {
    let d = dex();
    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Single,
        vec![make(&d, "brute", 100, 1)],
        vec![make(&d, "rock", 5, 2)],
        4,
    );
    let log = battle
        .play_turn(&d, [Action::mv(0), Action::mv(0)])
        .unwrap();
    assert!(log.contains(&BattleEvent::Endured { pos: p(1, 0) }));
    assert_eq!(battle.active(1).hp(), 1);
}

#[test]
fn contact_ability_paralyses_the_attacker() {
    let d = dex();
    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Single,
        vec![make(&d, "pup", 30, 1)],
        vec![make(&d, "bolt", 30, 2)],
        4,
    );
    let log = battle
        .play_turn(&d, [Action::mv(0), Action::mv(0)])
        .unwrap();
    assert!(log.contains(&BattleEvent::StatusApplied {
        pos: p(0, 0),
        status: NonVolatileStatus::Paralysis
    }));
}

#[test]
fn status_immunity_ability_blocks_poison() {
    let d = dex();
    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Single,
        vec![make(&d, "pup", 30, 1)],
        vec![make(&d, "toad", 30, 2)],
        4,
    );
    // pup slot 2 = poisongas
    let log = battle
        .play_turn(&d, [Action::mv(2), Action::mv(1)])
        .unwrap();
    assert!(log.contains(&BattleEvent::StatusFailed { pos: p(1, 0) }));
    assert_eq!(battle.active(1).creature.status, None);
}

// ---------------------------------------------------------------------
// Weather
// ---------------------------------------------------------------------

#[test]
fn weather_healing_abilities_restore_hp_and_ignore_their_weather() {
    let d = dex();
    for (name, weather) in [("basker", Weather::Rain), ("frosty", Weather::Hail)] {
        let mut b = battle_in(
            xy(),
            &d,
            vec![make(&d, name, 50, 1)],
            vec![make(&d, "pup", 50, 2)],
            3,
        );
        b.weather = Some((weather, Some(5)));
        let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
        let max = b.active(0).max_hp();
        assert!(log.contains(&BattleEvent::AbilityActivated {
            pos: p(0, 0),
            ability: id(if weather == Weather::Rain {
                "raindish"
            } else {
                "icebody"
            }),
        }));
        assert!(
            log.iter().any(|e| matches!(
                e,
                BattleEvent::Healed { pos, amount, .. } if *pos == p(0, 0) && *amount == max / 16
            )),
            "{name}: {log:?}"
        );
        assert!(!log.iter().any(|e| matches!(
            e,
            BattleEvent::WeatherDamage { pos, .. } if *pos == p(0, 0)
        )));
        // Without the weather nothing happens.
        let mut b = battle_in(
            xy(),
            &d,
            vec![make(&d, name, 50, 1)],
            vec![make(&d, "pup", 50, 2)],
            3,
        );
        let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
        assert!(!log.iter().any(|e| matches!(e, BattleEvent::Healed { .. })));
    }
}

#[test]
fn drizzle_sets_rain_and_rain_boosts_water_moves() {
    let d = dex();
    let (battle, log) = trainer(
        &d,
        BattleFormat::Single,
        vec![make(&d, "seal", 30, 1)],
        vec![make(&d, "pup", 30, 2)],
        4,
    );
    assert!(log.contains(&BattleEvent::WeatherStarted {
        weather: Weather::Rain
    }));
    // Gen 6: ability weather lasts five turns.
    assert_eq!(battle.weather, Some((Weather::Rain, Some(5))));

    // Compare damage of the same water move with and without rain.
    let dmg = |weather| {
        let mut seal = make(&d, "seal", 30, 1);
        seal.ability = None;
        let (mut b, _) = trainer(
            &d,
            BattleFormat::Single,
            vec![seal],
            vec![make(&d, "pup", 30, 2)],
            9,
        );
        b.weather = weather;
        let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
        log.iter()
            .find_map(|e| match e {
                BattleEvent::Damaged { target, amount, .. } if *target == p(1, 0) => Some(*amount),
                _ => None,
            })
            .unwrap()
    };
    assert!(dmg(Some((Weather::Rain, Some(5)))) > dmg(None));
}

#[test]
fn sandstorm_damages_non_rock_types_and_expires() {
    let d = dex();
    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Single,
        vec![make(&d, "rock", 50, 1)],
        vec![holding(make(&d, "pup", 50, 2), "leftovers")],
        4,
    );
    let mut log = battle
        .play_turn(&d, [Action::mv(1), Action::mv(0)])
        .unwrap();
    assert!(log.contains(&BattleEvent::WeatherStarted {
        weather: Weather::Sandstorm
    }));
    assert!(log.iter().any(|e| matches!(
        e,
        BattleEvent::WeatherDamage { pos, .. } if *pos == p(1, 0)
    )));
    assert!(!log.iter().any(|e| matches!(
        e,
        BattleEvent::WeatherDamage { pos, .. } if *pos == p(0, 0)
    )));
    for _ in 0..4 {
        if battle.is_over() {
            break;
        }
        log.extend(
            battle
                .play_turn(&d, [Action::mv(1), Action::mv(0)])
                .unwrap_or_default(),
        );
    }
    assert!(
        log.iter()
            .any(|e| matches!(e, BattleEvent::WeatherEnded { .. }))
            || battle.is_over()
    );
}

#[test]
fn weather_moves_fail_in_generation_1() {
    let d = dex();
    let rb = RuleProfile::new(Edition::RedBlue, Compatibility::EditionAccurate);
    let (mut battle, _) = Battle::new(
        rb,
        &d,
        BattleKind::Trainer,
        [
            ("A".into(), vec![make(&d, "rock", 50, 1)]),
            ("B".into(), vec![make(&d, "pup", 50, 2)]),
        ],
        1,
    )
    .unwrap();
    let log = battle
        .play_turn(&d, [Action::mv(1), Action::mv(0)])
        .unwrap();
    assert!(log.contains(&BattleEvent::NoTarget { pos: p(0, 0) }));
    assert_eq!(battle.weather, None);
}

// ---------------------------------------------------------------------
// Held items
// ---------------------------------------------------------------------

#[test]
fn leftovers_heal_at_end_of_turn() {
    let d = dex();
    let mut pup = holding(make(&d, "pup", 40, 2), "leftovers");
    pup.current_hp /= 2;
    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Single,
        vec![make(&d, "toad", 40, 1)],
        vec![pup],
        4,
    );
    // toad: poisongas (fails on nothing relevant) — use slot 0 on pup.
    let log = battle
        .play_turn(&d, [Action::mv(0), Action::mv(0)])
        .unwrap();
    assert!(log.contains(&BattleEvent::HeldItemActivated {
        pos: p(1, 0),
        item: id("leftovers")
    }));
}

#[test]
fn choice_item_locks_the_first_move() {
    let d = dex();
    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Single,
        vec![holding(make(&d, "brute", 50, 1), "band")],
        vec![make(&d, "rock", 80, 2)],
        4,
    );
    battle
        .play_turn(&d, [Action::mv(1), Action::mv(0)])
        .unwrap();
    assert_eq!(battle.active(0).choice_lock, Some(1));
    assert_eq!(
        battle.validate(&d, p(0, 0), &Action::mv(0)),
        Err(ActionError::ChoiceLocked(1))
    );
    assert_eq!(battle.legal_actions(p(0, 0)), vec![Action::mv(1)]);
}

#[test]
fn focus_sash_is_consumed_when_it_saves_the_holder() {
    let d = dex();
    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Single,
        vec![make(&d, "brute", 100, 1)],
        vec![holding(make(&d, "pup", 5, 2), "sash")],
        4,
    );
    let log = battle
        .play_turn(&d, [Action::mv(0), Action::mv(0)])
        .unwrap();
    assert!(log.contains(&BattleEvent::Endured { pos: p(1, 0) }));
    assert_eq!(battle.active(1).creature.held_item, None);
}

#[test]
fn pinch_berry_heals_once_below_half() {
    let d = dex();
    let mut pup = holding(make(&d, "pup", 40, 2), "berry");
    pup.current_hp = pup.current_hp / 2 + 2;
    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Single,
        vec![make(&d, "pup", 40, 1)],
        vec![pup],
        4,
    );
    let log = battle
        .play_turn(&d, [Action::mv(0), Action::mv(0)])
        .unwrap();
    assert!(log.contains(&BattleEvent::HeldItemActivated {
        pos: p(1, 0),
        item: id("berry")
    }));
    assert_eq!(battle.active(1).creature.held_item, None);
}

#[test]
fn status_berry_cures_immediately() {
    let d = dex();
    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Single,
        vec![make(&d, "pup", 40, 1)],
        vec![holding(make(&d, "pup", 40, 2), "pecha")],
        4,
    );
    let log = battle
        .play_turn(&d, [Action::mv(2), Action::mv(0)])
        .unwrap();
    assert!(log.contains(&BattleEvent::StatusCured {
        pos: p(1, 0),
        status: NonVolatileStatus::Poison
    }));
    assert_eq!(battle.active(1).creature.status, None);
}

// ---------------------------------------------------------------------
// Bag items
// ---------------------------------------------------------------------

#[test]
fn charging_moves_strike_on_the_next_turn_or_at_once_in_their_weather() {
    let d = dex();
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "charger", 50, 1), make(&d, "pup", 50, 3)],
        vec![make(&d, "wall", 50, 2)],
        1,
    );
    let pp = b.active(0).creature.moves[0].pp;
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::Charging {
        pos: p(0, 0),
        move_id: id("beam")
    }));
    assert_eq!(damage_to(&log, p(1, 0)), 0);
    assert_eq!(b.active(0).creature.moves[0].pp, pp - 1);
    // Bound to the strike: only that action is legal, any other choice
    // (even a switch) is replaced.
    assert_eq!(b.legal_actions(p(0, 0)), vec![Action::mv(0)]);
    let log = b
        .play_turn(&d, [Action::Switch { party: 1 }, Action::mv(0)])
        .unwrap();
    assert!(damage_to(&log, p(1, 0)) > 0);
    assert!(
        !log.iter()
            .any(|e| matches!(e, BattleEvent::SwitchedIn { .. }))
    );
    assert_eq!(b.active(0).creature.moves[0].pp, pp - 1);
    assert!(b.forced_action(p(0, 0)).is_none());

    // In sun it strikes at once.
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "charger", 50, 1)],
        vec![make(&d, "wall", 50, 2)],
        1,
    );
    b.weather = Some((Weather::Sun, Some(5)));
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    assert!(
        !log.iter()
            .any(|e| matches!(e, BattleEvent::Charging { .. }))
    );
    assert!(damage_to(&log, p(1, 0)) > 0);
}

#[test]
fn vanished_creatures_are_only_reached_by_matching_moves() {
    let d = dex();
    let first_turn = |profile: RuleProfile, foe_move: u8| {
        let mut b = battle_in(
            profile,
            &d,
            vec![make(&d, "flyer", 50, 1)],
            vec![make(&d, "gusty", 50, 2)],
            1,
        );
        b.play_turn(&d, [Action::mv(0), Action::mv(foe_move)])
            .unwrap()
    };
    // Tackle misses the creature up in the air.
    let log = first_turn(xy(), 0);
    assert!(log.contains(&BattleEvent::Missed {
        pos: p(1, 0),
        target: p(0, 0)
    }));
    // Gust reaches it with doubled power.
    let log = first_turn(xy(), 1);
    let vanished = damage_to(&log, p(0, 0));
    assert!(vanished > 0);
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "flyer", 50, 1)],
        vec![make(&d, "gusty", 50, 2)],
        1,
    );
    let log = b.play_turn(&d, [Action::mv(1), Action::mv(1)]).unwrap();
    let normal = damage_to(&log, p(0, 0));
    assert!(vanished * 10 >= normal * 17, "{vanished} vs {normal}");
    // Gen 1: nothing reaches it.
    let log = first_turn(edition(Edition::RedBlue), 1);
    assert!(log.contains(&BattleEvent::Missed {
        pos: p(1, 0),
        target: p(0, 0)
    }));
}

#[test]
fn focus_items_work_like_focus_energy() {
    let d = dex();
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "pumper", 50, 1)],
        vec![make(&d, "wall", 50, 2)],
        1,
    );
    b.set_bag(0, vec![(id("drops"), 2)]);
    let drops = Action::UseItem {
        item: id("drops"),
        party: None,
    };
    let log = b.play_turn(&d, [drops.clone(), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::Focused { pos: p(0, 0) }));
    let log = b.play_turn(&d, [drops, Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::StatusFailed { pos: p(0, 0) }));
    // Pump move after the item fails as well.
    let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::StatusFailed { pos: p(0, 0) }));
}

#[test]
fn potion_heals_and_is_removed_from_the_bag() {
    let d = dex();
    let mut pup = make(&d, "pup", 40, 1);
    pup.current_hp = 10;
    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Single,
        vec![pup],
        vec![make(&d, "rock", 5, 2)],
        4,
    );
    battle.set_bag(0, vec![(id("potion"), 1)]);
    let use_potion = Action::UseItem {
        item: id("potion"),
        party: Some(0),
    };
    let log = battle
        .play_turn(&d, [use_potion.clone(), Action::mv(1)])
        .unwrap();
    assert!(log.contains(&BattleEvent::Healed {
        pos: p(0, 0),
        amount: 20,
        hp: 30
    }));
    assert!(battle.side(0).bag.is_empty());
    assert_eq!(
        battle.validate(&d, p(0, 0), &use_potion),
        Err(ActionError::NoSuchItem(id("potion")))
    );
}

#[test]
fn revive_only_targets_fainted_reserves() {
    let d = dex();
    let mut fainted = make(&d, "pup", 40, 3);
    fainted.current_hp = 0;
    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Single,
        vec![make(&d, "pup", 40, 1), fainted],
        vec![make(&d, "rock", 5, 2)],
        4,
    );
    battle.set_bag(0, vec![(id("revive"), 2)]);
    let on = |party| Action::UseItem {
        item: id("revive"),
        party: Some(party),
    };
    assert_eq!(
        battle.validate(&d, p(0, 0), &on(0)),
        Err(ActionError::InvalidItemTarget(id("revive")))
    );
    let log = battle.play_turn(&d, [on(1), Action::mv(1)]).unwrap();
    assert!(
        log.iter()
            .any(|e| matches!(e, BattleEvent::Revived { party: 1, .. }))
    );
    assert!(battle.side(0).has_reserves());
}

#[test]
fn master_ball_catches_wild_creature() {
    let d = dex();
    let (mut battle, _) = Battle::new(
        xy(),
        &d,
        BattleKind::Wild,
        [
            ("A".into(), vec![make(&d, "pup", 40, 1)]),
            ("wild".into(), vec![make(&d, "rock", 5, 2)]),
        ],
        4,
    )
    .unwrap();
    battle.set_bag(0, vec![(id("masterball"), 1)]);
    let log = battle
        .play_turn(
            &d,
            [
                Action::UseItem {
                    item: id("masterball"),
                    party: None,
                },
                Action::mv(0),
            ],
        )
        .unwrap();
    assert_eq!(battle.outcome, Some(Outcome::Caught { side: 0, party: 0 }));
    assert!(log.contains(&BattleEvent::CaptureAttempt {
        target: p(1, 0),
        shakes: 3,
        caught: true,
        critical: false
    }));
}

#[test]
fn regular_balls_eventually_catch_and_are_rejected_in_trainer_battles() {
    let d = dex();
    let mut caught = 0;
    for seed in 0..20 {
        let (mut battle, _) = Battle::new(
            xy(),
            &d,
            BattleKind::Wild,
            [
                ("A".into(), vec![make(&d, "pup", 40, 1)]),
                ("wild".into(), vec![make(&d, "rock", 5, seed)]),
            ],
            seed,
        )
        .unwrap();
        battle.set_bag(0, vec![(id("ball"), 1)]);
        let ball = Action::UseItem {
            item: id("ball"),
            party: None,
        };
        battle.play_turn(&d, [ball, Action::mv(0)]).unwrap();
        if matches!(battle.outcome, Some(Outcome::Caught { .. })) {
            caught += 1;
        }
    }
    // Catch rate 255 at full HP: a ≈ 85, roughly a 50% chance.
    assert!((3..=17).contains(&caught), "caught {caught}/20");

    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Single,
        vec![make(&d, "pup", 40, 1)],
        vec![make(&d, "rock", 5, 2)],
        4,
    );
    battle.set_bag(0, vec![(id("ball"), 1)]);
    assert_eq!(
        battle.validate(
            &d,
            p(0, 0),
            &Action::UseItem {
                item: id("ball"),
                party: None
            }
        ),
        Err(ActionError::CannotCapture)
    );
}

/// Throws `ball` at a wild `species` after `warmup` turns of a status
/// move (no damage) and counts the catches over 20 seeds.
fn catches(ball: &str, species: &str, level: u8, warmup: u32) -> u32 {
    catches_in(ball, species, level, warmup, &[], &[])
}

fn catches_in(
    ball: &str,
    species: &str,
    level: u8,
    warmup: u32,
    settings: &[BattleSetting],
    caught_before: &[&str],
) -> u32 {
    let d = dex();
    let mut caught = 0;
    for seed in 0..20 {
        let (mut battle, _) = Battle::new(
            xy(),
            &d,
            BattleKind::Wild,
            [
                ("A".into(), vec![make(&d, "pup", 50, 1)]),
                ("wild".into(), vec![make(&d, species, level, seed)]),
            ],
            seed,
        )
        .unwrap();
        for _ in 0..warmup {
            battle
                .play_turn(&d, [Action::mv(2), Action::mv(0)])
                .unwrap();
            assert!(battle.outcome.is_none(), "warm-up ended the battle");
        }
        battle.settings = settings.to_vec();
        battle.caught_before = caught_before.iter().map(|s| id(s)).collect();
        battle.set_bag(0, vec![(id(ball), 1)]);
        let throw = Action::UseItem {
            item: id(ball),
            party: None,
        };
        battle.play_turn(&d, [throw, Action::mv(0)]).unwrap();
        if matches!(battle.outcome, Some(Outcome::Caught { .. })) {
            caught += 1;
        }
    }
    caught
}

#[test]
fn ball_bonuses_depend_on_turn_type_and_level() {
    // Catch rate 255 at full HP: 1× catches about half the time, ≥ 3× always.
    assert_eq!(catches("quickball", "seal", 10, 0), 20, "first turn 5×");
    assert!(catches("quickball", "seal", 10, 1) < 20, "second turn 1×");
    assert_eq!(catches("netball", "seal", 10, 0), 20, "water target 3×");
    assert!(catches("netball", "dog", 10, 0) < 20, "normal target 1×");
    assert!(catches("timerball", "dog", 10, 0) < 20, "turn 1: 1×");
    assert_eq!(catches("timerball", "dog", 10, 2), 20, "turn 3: 3×");
    // (41 − 10) × 410 ≈ 3.1×; at level 40 only 1× remains.
    assert_eq!(catches("nestball", "dog", 10, 0), 20, "low level");
    assert!(catches("nestball", "dog", 40, 0) < 20, "high level");
}

#[test]
fn generation_one_and_two_wild_creatures_can_be_caught() {
    let d = dex();
    for edition in [Edition::RedBlue, Edition::GoldSilver] {
        let profile = RuleProfile::new(edition, Compatibility::EditionAccurate);
        let mut caught = 0;
        for seed in 0..20 {
            let mk = |sp: &str, lvl, s| {
                generate(&profile, &d, &id(sp), lvl, &mut Rng::from_seed(s)).unwrap()
            };
            let sides = [
                ("A".into(), vec![mk("pup", 40, 1)]),
                ("wild".into(), vec![mk("rock", 5, seed)]),
            ];
            let (mut battle, _) =
                Battle::new(profile.clone(), &d, BattleKind::Wild, sides, seed).unwrap();
            battle.set_bag(0, vec![(id("ball"), 1)]);
            let ball = Action::UseItem {
                item: id("ball"),
                party: None,
            };
            let log = battle.play_turn(&d, [ball, Action::mv(0)]).unwrap();
            assert!(
                log.iter()
                    .any(|e| matches!(e, BattleEvent::CaptureAttempt { .. })),
                "{edition:?}"
            );
            if matches!(battle.outcome, Some(Outcome::Caught { .. })) {
                caught += 1;
            }
        }
        // Catch rate 255 at full HP catches often in both algorithms.
        assert!(caught >= 5, "{edition:?}: caught {caught}/20");
    }
}

/// Plays `turns` turns of "strike" against a sturdy wall in Gen 1 and
/// counts (misses, critical hits) of side 0.
fn gen1_strikes(compat: Compatibility, turns: u32) -> (u32, u32) {
    let d = dex();
    let profile = RuleProfile::new(Edition::RedBlue, compat);
    let mk = |sp: &str, s| generate(&profile, &d, &id(sp), 50, &mut Rng::from_seed(s)).unwrap();
    let (mut misses, mut crits) = (0, 0);
    let mut seed = 0;
    let mut played = 0;
    while played < turns {
        let sides = [
            ("A".into(), vec![mk("sprinter", 1)]),
            ("B".into(), vec![mk("wall", 2)]),
        ];
        let (mut battle, _) =
            Battle::new(profile.clone(), &d, BattleKind::Trainer, sides, seed).unwrap();
        seed += 1;
        for _ in 0..20 {
            if battle.is_over() || played >= turns {
                break;
            }
            let log = battle
                .play_turn(&d, [Action::mv(0), Action::mv(0)])
                .unwrap();
            played += 1;
            for e in &log {
                match e {
                    BattleEvent::Missed { pos, .. } if pos.side == 0 => misses += 1,
                    BattleEvent::Damaged {
                        target, critical, ..
                    } if target.side == 1 && *critical => crits += 1,
                    _ => {}
                }
            }
        }
    }
    (misses, crits)
}

/// Critical hits of a base-speed-100 striker over `turns` hits, with or
/// without focus energy used first.
fn focused_crits(profile: RuleProfile, focus: bool, turns: u32) -> u32 {
    let d = dex();
    let mut crits = 0;
    let mut played = 0;
    let mut seed = 0;
    while played < turns {
        let mut b = battle_in(
            profile.clone(),
            &d,
            vec![make(&d, "pumper", 50, 1)],
            vec![make(&d, "wall", 50, 2)],
            seed,
        );
        seed += 1;
        if focus {
            let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
            assert!(log.contains(&BattleEvent::Focused { pos: p(0, 0) }));
            // A second use fails.
            let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
            assert!(log.contains(&BattleEvent::StatusFailed { pos: p(0, 0) }));
        }
        for _ in 0..20 {
            if b.is_over() || played >= turns {
                break;
            }
            let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
            played += 1;
            crits += log
                .iter()
                .filter(|e| {
                    matches!(e, BattleEvent::Damaged { target, critical: true, .. } if target.side == 1)
                })
                .count() as u32;
        }
    }
    crits
}

#[test]
fn focus_energy_raises_critical_hits_per_generation() {
    let n = 1000;
    // Gen 6: +2 stages → 1/2 instead of 1/16.
    let (on, off) = (focused_crits(xy(), true, n), focused_crits(xy(), false, n));
    assert!((420..=580).contains(&on), "{on}");
    assert!(off < 100, "{off}");
    // Gen 2: +1 stage → 1/8.
    let gs = edition(Edition::GoldSilver);
    let on = focused_crits(gs, true, n);
    assert!((85..=170).contains(&on), "{on}");
    // Gen 1: T = 50 → 200/256 intended, 12/256 with the bug.
    let rb = RuleProfile::new(Edition::RedBlue, Compatibility::EditionAccurate);
    let on = focused_crits(rb, true, n);
    assert!((720..=840).contains(&on), "{on}");
    let bug = RuleProfile::new(Edition::RedBlue, Compatibility::HistoricExtended);
    let on = focused_crits(bug, true, n);
    assert!(on < 90, "{on}");
}

#[test]
fn gen1_critical_hits_follow_the_base_speed() {
    // Base speed 100: T = 50 → 50/256 ≈ 19.5 % critical hits.
    let (misses, crits) = gen1_strikes(Compatibility::EditionAccurate, 2000);
    assert_eq!(misses, 0, "edition-accurate rules have no 1/256 miss");
    assert!((330..460).contains(&crits), "{crits}");
}

#[test]
fn historic_extended_enables_the_gen1_one_in_256_miss() {
    let (misses, _) = gen1_strikes(Compatibility::HistoricExtended, 5120);
    // Expected 20.
    assert!((7..40).contains(&misses), "{misses}");
}

// ---------------------------------------------------------------------
// Temporary conditions
// ---------------------------------------------------------------------

#[test]
fn confusion_lasts_one_to_four_attempts_and_can_hurt_the_user() {
    let d = dex();
    let mut hurt = 0;
    for seed in 0..30 {
        let (mut battle, _) = trainer(
            &d,
            BattleFormat::Single,
            vec![make(&d, "jester", 50, 1)],
            vec![make(&d, "pup", 50, 2)],
            seed,
        );
        let mut log = battle
            .play_turn(&d, [Action::mv(0), Action::mv(0)])
            .unwrap();
        assert!(log.contains(&BattleEvent::Confused { pos: p(1, 0) }));
        // A second confusion fails while the first lasts.
        let again = battle
            .play_turn(&d, [Action::mv(0), Action::mv(0)])
            .unwrap();
        assert!(again.contains(&BattleEvent::StatusFailed { pos: p(1, 0) }));
        log.extend(again);
        for _ in 0..4 {
            if battle.is_over() {
                break;
            }
            log.extend(
                battle
                    .play_turn(&d, [Action::mv(1), Action::mv(0)])
                    .unwrap(),
            );
        }
        let foe = p(1, 0);
        let attempts = log
            .iter()
            .filter(|e| **e == BattleEvent::IsConfused { pos: foe })
            .count();
        assert!((1..=4).contains(&attempts), "seed {seed}: {attempts}");
        if !battle.is_over() {
            assert!(log.contains(&BattleEvent::ConfusionEnded { pos: foe }));
            assert_eq!(battle.active(1).confusion_turns, 0);
        }
        hurt += log
            .iter()
            .filter(|e| matches!(e, BattleEvent::HurtItself { pos, .. } if *pos == foe))
            .count();
    }
    assert!(hurt > 0, "a confused creature sometimes hurts itself");
}

#[test]
fn attraction_needs_opposite_genders_and_ends_when_the_other_leaves() {
    let d = dex();
    let with = |mut c: Creature, g: Gender| {
        c.identity.gender = g;
        c
    };
    // Same gender: fails.
    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Single,
        vec![with(make(&d, "jester", 50, 1), Gender::Male)],
        vec![with(make(&d, "pup", 50, 2), Gender::Male)],
        3,
    );
    let log = battle
        .play_turn(&d, [Action::mv(2), Action::mv(0)])
        .unwrap();
    assert!(log.contains(&BattleEvent::StatusFailed { pos: p(1, 0) }));
    assert_eq!(battle.active(1).attracted_to, None);

    // Opposite genders: the foe falls in love and sometimes cannot attack.
    let mut stopped = 0;
    for seed in 0..20 {
        let (mut battle, _) = trainer(
            &d,
            BattleFormat::Single,
            vec![
                with(make(&d, "jester", 50, 1), Gender::Male),
                make(&d, "dog", 50, 4),
            ],
            vec![with(make(&d, "pup", 50, 2), Gender::Female)],
            seed,
        );
        let log = battle
            .play_turn(&d, [Action::mv(2), Action::mv(0)])
            .unwrap();
        assert!(log.contains(&BattleEvent::Attracted {
            pos: p(1, 0),
            by: p(0, 0)
        }));
        stopped += log
            .iter()
            .filter(|e| matches!(e, BattleEvent::ImmobilizedByLove { .. }))
            .count();
        // The attraction survives a save round trip ...
        let json = serde_json::to_string(&battle).unwrap();
        let restored: Battle = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.active(1).attracted_to, Some(p(0, 0)));
        // ... and ends when the other creature is switched out.
        let log = battle
            .play_turn(&d, [Action::Switch { party: 1 }, Action::mv(0)])
            .unwrap();
        assert!(log.contains(&BattleEvent::AttractionEnded { pos: p(1, 0) }));
        assert_eq!(battle.active(1).attracted_to, None);
    }
    assert!(stopped > 0);
}

#[test]
fn attraction_does_not_exist_in_generation_one() {
    let profile = RuleProfile::new(Edition::RedBlue, Compatibility::EditionAccurate);
    assert!(!profile.has_attraction());
    assert_eq!(profile.confusion_turns(), (1, 4));
}

// ---------------------------------------------------------------------
// Screens and entry hazards (BTL-EFFECT)
// ---------------------------------------------------------------------

fn edition(e: Edition) -> RuleProfile {
    RuleProfile::new(e, Compatibility::EditionAccurate)
}

fn battle_in(
    profile: RuleProfile,
    d: &TestDex,
    a: Vec<Creature>,
    b: Vec<Creature>,
    seed: u64,
) -> Battle {
    Battle::with_format(
        profile,
        d,
        BattleKind::Trainer,
        BattleFormat::Single,
        [("A".into(), a), ("B".into(), b)],
        seed,
    )
    .unwrap()
    .0
}

fn damage_to(log: &[BattleEvent], target: Position) -> u32 {
    log.iter()
        .map(|e| match e {
            BattleEvent::Damaged {
                target: t,
                amount,
                critical: false,
                ..
            } if *t == target => u32::from(*amount),
            _ => 0,
        })
        .sum()
}

#[test]
fn reflect_halves_physical_damage_and_wears_off_after_five_turns() {
    let d = dex();
    let (mut with, mut without) = (0, 0);
    for seed in 0..20 {
        for screen in [true, false] {
            let mut b = battle_in(
                xy(),
                &d,
                vec![make(&d, "builder", 50, 1)],
                vec![make(&d, "pup", 50, 2)],
                seed,
            );
            let first = if screen { 0 } else { 1 };
            let log = b.play_turn(&d, [Action::mv(first), Action::mv(0)]).unwrap();
            assert_eq!(
                log.contains(&BattleEvent::ScreenUp {
                    side: 0,
                    screen: Screen::Reflect
                }),
                screen
            );
            let log = b.play_turn(&d, [Action::mv(2), Action::mv(0)]).unwrap();
            let dealt = damage_to(&log, p(0, 0));
            if screen {
                with += dealt;
            } else {
                without += dealt;
            }
        }
    }
    // Final modifier 2048/4096: about half (rounding and random rolls aside).
    assert!(with * 10 < without * 6, "{with} vs {without}");
    assert!(with * 10 > without * 4, "{with} vs {without}");

    // A second reflect fails; the screen ends after five turns.
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "builder", 50, 1)],
        vec![make(&d, "pup", 50, 2)],
        7,
    );
    let mut log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    let again = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    assert!(again.contains(&BattleEvent::NoTarget { pos: p(0, 0) }));
    log.extend(again);
    for _ in 0..3 {
        log.extend(b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap());
    }
    assert!(log.contains(&BattleEvent::ScreenDown {
        side: 0,
        screen: Screen::Reflect
    }));
    assert!(b.side(0).screens.is_empty());
}

#[test]
fn generation_one_reflect_lasts_until_the_user_leaves() {
    let d = dex();
    let rb = edition(Edition::RedBlue);
    let mut b = battle_in(
        rb,
        &d,
        vec![make(&d, "builder", 50, 1), make(&d, "builder", 50, 3)],
        vec![make(&d, "pup", 50, 2)],
        3,
    );
    b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    for _ in 0..6 {
        let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
        assert!(
            !log.iter()
                .any(|e| matches!(e, BattleEvent::ScreenDown { .. }))
        );
    }
    assert!(b.side(0).has_screen(Screen::Reflect));
    let log = b
        .play_turn(&d, [Action::Switch { party: 1 }, Action::mv(0)])
        .unwrap();
    assert!(log.contains(&BattleEvent::ScreenDown {
        side: 0,
        screen: Screen::Reflect
    }));
}

#[test]
fn toxic_spikes_poison_on_entry_and_poison_types_absorb_them() {
    let d = dex();
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "thorner", 50, 1)],
        vec![
            make(&d, "pup", 50, 2),
            make(&d, "pup", 50, 3),
            make(&d, "bat", 50, 4),
            make(&d, "slug", 50, 5),
        ],
        1,
    );
    for layers in 1..=2 {
        let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
        assert!(log.contains(&BattleEvent::HazardSet {
            side: 1,
            hazard: Hazard::ToxicSpikes,
            layers
        }));
    }
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::NoTarget { pos: p(0, 0) }));
    // Two layers: badly poisoned.
    b.play_turn(&d, [Action::mv(1), Action::Switch { party: 1 }])
        .unwrap();
    assert_eq!(
        b.active(1).creature.status,
        Some(NonVolatileStatus::BadPoison)
    );
    // Flying creatures float over them.
    b.play_turn(&d, [Action::mv(1), Action::Switch { party: 2 }])
        .unwrap();
    assert_eq!(b.active(1).creature.status, None);
    // A poison type absorbs them.
    let log = b
        .play_turn(&d, [Action::mv(1), Action::Switch { party: 3 }])
        .unwrap();
    assert!(log.contains(&BattleEvent::HazardCleared {
        side: 1,
        hazard: Hazard::ToxicSpikes
    }));
    assert_eq!(b.side(1).hazard(Hazard::ToxicSpikes), 0);
    assert_eq!(b.active(1).creature.status, None);
}

#[test]
fn mist_blocks_stat_drops_from_opponents() {
    let d = dex();
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "misty", 50, 1)],
        vec![make(&d, "growler", 50, 2)],
        1,
    );
    // The faster misty sets the veil; the growl fails.
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::ScreenUp {
        side: 0,
        screen: Screen::Mist
    }));
    assert!(log.contains(&BattleEvent::MistProtected { pos: p(0, 0) }));
    assert_eq!(b.active(0).stage(BattleStat::Attack), 0);
    // Five turns in total, counting the one it was set.
    let mut down = None;
    for turn in 2..=5 {
        let log = b.play_turn(&d, [Action::mv(1), Action::mv(1)]).unwrap();
        if log.iter().any(|e| {
            *e == BattleEvent::ScreenDown {
                side: 0,
                screen: Screen::Mist,
            }
        }) {
            down = Some(turn);
            break;
        }
    }
    assert_eq!(down, Some(5));
    let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
    assert!(!log.contains(&BattleEvent::MistProtected { pos: p(0, 0) }));
    assert_eq!(b.active(0).stage(BattleStat::Attack), -1);
}

#[test]
fn tailwind_doubles_speed_for_a_few_turns() {
    let d = dex();
    // Gen 5+: four turns; the slower side moves first while it blows.
    for (ed, turns) in [(Edition::BlackWhite, 4), (Edition::DiamondPearl, 3)] {
        let mut b = battle_in(
            edition(ed),
            &d,
            vec![make(&d, "misty", 50, 1)],
            vec![make(&d, "darter", 50, 2)],
            1,
        );
        let log = b.play_turn(&d, [Action::mv(1), Action::mv(1)]).unwrap();
        assert!(log.contains(&BattleEvent::ScreenUp {
            side: 0,
            screen: Screen::Tailwind
        }));
        let first_mover = |log: &[BattleEvent]| {
            log.iter().find_map(|e| match e {
                BattleEvent::MoveUsed { pos, .. } => Some(*pos),
                _ => None,
            })
        };
        let mut blowing = 1;
        loop {
            let log = b.play_turn(&d, [Action::mv(2), Action::mv(1)]).unwrap();
            if first_mover(&log) != Some(p(0, 0)) {
                break;
            }
            blowing += 1;
            assert!(blowing <= turns, "{ed:?}");
        }
        assert_eq!(blowing, turns, "{ed:?}");
    }
}

#[test]
fn clearing_moves_remove_hazards_on_the_users_side() {
    let d = dex();
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "builder", 50, 1)],
        vec![make(&d, "spinner", 50, 2)],
        1,
    );
    // The faster builder lays spikes, then the spin clears them.
    let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
    let set = log
        .iter()
        .position(|e| matches!(e, BattleEvent::HazardSet { side: 1, .. }))
        .unwrap();
    let cleared = log
        .iter()
        .position(|e| {
            *e == BattleEvent::HazardCleared {
                side: 1,
                hazard: Hazard::Spikes,
            }
        })
        .unwrap();
    assert!(set < cleared);
    assert!(b.side(1).hazards.is_empty());
}

#[test]
fn fleeing_comes_before_switching_and_switching_before_moves() {
    let d = dex();
    // The slower side switches before the faster side attacks.
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "spinner", 50, 1), make(&d, "pup", 50, 2)],
        vec![make(&d, "builder", 50, 3)],
        1,
    );
    let log = b
        .play_turn(&d, [Action::Switch { party: 1 }, Action::mv(3)])
        .unwrap();
    let switched = log
        .iter()
        .position(|e| matches!(e, BattleEvent::SwitchedIn { pos, .. } if *pos == p(0, 0)))
        .unwrap();
    let hit = log
        .iter()
        .position(|e| matches!(e, BattleEvent::Damaged { target, .. } if *target == p(0, 0)))
        .unwrap();
    assert!(switched < hit);

    // A slow runner escapes before the faster wild creature attacks.
    let (mut b, _) = Battle::with_format(
        xy(),
        &d,
        BattleKind::Wild,
        BattleFormat::Single,
        [
            ("A".into(), vec![make(&d, "runner", 5, 1)]),
            ("B".into(), vec![make(&d, "builder", 50, 2)]),
        ],
        3,
    )
    .unwrap();
    let log = b.play_turn(&d, [Action::Run, Action::mv(3)]).unwrap();
    assert!(b.is_over());
    assert!(!log.iter().any(|e| matches!(e, BattleEvent::Damaged { .. })));
}

#[test]
fn pursuit_strikes_a_switching_target_first_with_double_power() {
    let d = dex();
    let run = |profile: RuleProfile, foe: Action| {
        let mut b = battle_in(
            profile,
            &d,
            vec![make(&d, "chaser", 50, 1)],
            vec![make(&d, "wall", 50, 3), make(&d, "wall", 50, 4)],
            7,
        );
        b.play_turn(&d, [Action::mv(0), foe]).unwrap()
    };
    let log = run(xy(), Action::Switch { party: 1 });
    let hit = log
        .iter()
        .position(|e| matches!(e, BattleEvent::Damaged { target, .. } if *target == p(1, 0)))
        .unwrap();
    let switched = log
        .iter()
        .position(|e| matches!(e, BattleEvent::SwitchedIn { pos, party: 1, .. } if *pos == p(1, 0)))
        .unwrap();
    assert!(hit < switched);
    let doubled = damage_to(&log, p(1, 0));
    let normal = damage_to(&run(xy(), Action::mv(0)), p(1, 0));
    assert!(doubled * 10 >= normal * 17, "{doubled} vs {normal}");
    // Gen 1 knows no pursuit: the switch comes first and the new
    // creature takes a normal hit.
    let log = run(edition(Edition::RedBlue), Action::Switch { party: 1 });
    let hit = log
        .iter()
        .position(|e| matches!(e, BattleEvent::Damaged { target, .. } if *target == p(1, 0)));
    let switched = log
        .iter()
        .position(|e| matches!(e, BattleEvent::SwitchedIn { pos, .. } if *pos == p(1, 0)))
        .unwrap();
    assert!(hit.is_none_or(|h| h > switched));
}

#[test]
fn field_clearing_removes_the_targets_screens_and_hazards() {
    let d = dex();
    for (e, reaches_user) in [(Edition::BlackWhite, false), (Edition::XY, true)] {
        let mut b = battle_in(
            edition(e),
            &d,
            vec![make(&d, "builder", 50, 1)],
            vec![make(&d, "fogger", 50, 2)],
            1,
        );
        // Reflect on side 0, spikes on side 0 from the fogger.
        b.play_turn(&d, [Action::mv(0), Action::mv(1)]).unwrap();
        // Spikes on side 1, then the fogger clears.
        let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
        assert!(log.contains(&BattleEvent::ScreenDown {
            side: 0,
            screen: Screen::Reflect
        }));
        assert!(log.contains(&BattleEvent::HazardCleared {
            side: 0,
            hazard: Hazard::Spikes
        }));
        assert!(!b.side(0).has_screen(Screen::Reflect));
        assert!(b.side(0).hazards.is_empty());
        assert_eq!(b.side(1).hazards.is_empty(), reaches_user, "{e:?}");
        assert_eq!(b.active(0).stage(BattleStat::Evasion), -1);
    }
}

#[test]
fn spikes_stack_per_generation_and_spare_flying_creatures() {
    let d = dex();
    // Gen 6: three layers, the fourth fails; the switch-in takes 1/4.
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "builder", 50, 1)],
        vec![
            make(&d, "pup", 50, 2),
            make(&d, "pup", 50, 4),
            make(&d, "bat", 50, 5),
        ],
        1,
    );
    for layers in 1..=3 {
        let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
        assert!(log.contains(&BattleEvent::HazardSet {
            side: 1,
            hazard: Hazard::Spikes,
            layers
        }));
    }
    let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::NoTarget { pos: p(0, 0) }));
    let log = b
        .play_turn(&d, [Action::mv(3), Action::Switch { party: 1 }])
        .unwrap();
    let max = b.active(1).max_hp();
    assert!(log.iter().any(|e| matches!(
        e,
        BattleEvent::HazardDamage { pos, hazard: Hazard::Spikes, amount, .. }
            if *pos == p(1, 0) && *amount == max / 4
    )));
    // Flying (and levitating) creatures are not hurt.
    let log = b
        .play_turn(&d, [Action::mv(3), Action::Switch { party: 2 }])
        .unwrap();
    assert!(
        !log.iter()
            .any(|e| matches!(e, BattleEvent::HazardDamage { .. }))
    );

    // Gen 2: one layer (1/8); Gen 1: no spikes at all.
    let mut b = battle_in(
        edition(Edition::GoldSilver),
        &d,
        vec![make(&d, "builder", 50, 1)],
        vec![make(&d, "pup", 50, 2), make(&d, "pup", 50, 4)],
        1,
    );
    b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
    let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::NoTarget { pos: p(0, 0) }));
    let log = b
        .play_turn(&d, [Action::mv(3), Action::Switch { party: 1 }])
        .unwrap();
    let max = b.active(1).max_hp();
    assert!(log.iter().any(|e| matches!(
        e,
        BattleEvent::HazardDamage { amount, .. } if *amount == max / 8
    )));
    let mut b = battle_in(
        edition(Edition::RedBlue),
        &d,
        vec![make(&d, "builder", 50, 1)],
        vec![make(&d, "pup", 50, 2)],
        1,
    );
    let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::NoTarget { pos: p(0, 0) }));
}

#[test]
fn stealth_rock_scales_with_rock_effectiveness_and_hits_replacements() {
    let d = dex();
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "builder", 50, 1)],
        vec![make(&d, "pup", 5, 2), make(&d, "bat", 50, 5)],
        1,
    );
    let log = b.play_turn(&d, [Action::mv(2), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::HazardSet {
        side: 1,
        hazard: Hazard::StealthRock,
        layers: 1
    }));
    // Knock out the weak pup; the flying replacement takes 2× (1/4).
    let mut fainted = false;
    for _ in 0..5 {
        b.play_turn(&d, [Action::mv(3), Action::mv(0)]).unwrap();
        if b.needs_replacement(1) {
            fainted = true;
            break;
        }
    }
    assert!(fainted);
    let log = b.replace(p(1, 0), 1).unwrap();
    let max = b.active(1).max_hp();
    assert!(log.iter().any(|e| matches!(
        e,
        BattleEvent::HazardDamage { hazard: Hazard::StealthRock, amount, .. }
            if *amount == max / 4
    )));
    // Gen 3 has no stealth rock.
    let mut b = battle_in(
        edition(Edition::Emerald),
        &d,
        vec![make(&d, "builder", 50, 1)],
        vec![make(&d, "pup", 50, 2)],
        1,
    );
    let log = b.play_turn(&d, [Action::mv(2), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::NoTarget { pos: p(0, 0) }));
}

// ---------------------------------------------------------------------
// Smart trainer AI (AI-BASIC)
// ---------------------------------------------------------------------

#[test]
fn smart_ai_switches_to_a_reserve_that_hits_much_harder() {
    let d = dex();
    let (battle, _) = trainer(
        &d,
        BattleFormat::Single,
        vec![make(&d, "bat", 30, 1)],
        vec![make(&d, "mole", 30, 2), make(&d, "seal", 30, 3)],
        1,
    );
    let mut rng = Rng::from_seed(5);
    let smart = choose_actions(&battle, &d, 1, AiPolicy::Smart, &mut rng);
    assert_eq!(smart, vec![(p(1, 0), Action::Switch { party: 1 })]);
    let greedy = choose_actions(&battle, &d, 1, AiPolicy::Greedy, &mut rng);
    assert!(matches!(greedy[0].1, Action::Move { .. }));

    // Once the better creature is in, it stays.
    let (battle, _) = trainer(
        &d,
        BattleFormat::Single,
        vec![make(&d, "bat", 30, 1)],
        vec![make(&d, "seal", 30, 3), make(&d, "mole", 30, 2)],
        1,
    );
    let smart = choose_actions(&battle, &d, 1, AiPolicy::Smart, &mut rng);
    assert!(matches!(smart[0].1, Action::Move { .. }));
}

#[test]
fn smart_ai_heals_at_low_hp_with_its_bag() {
    let d = dex();
    let mut hurt = make(&d, "pup", 40, 2);
    hurt.current_hp = 5;
    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Single,
        vec![make(&d, "rock", 5, 1)],
        vec![hurt],
        1,
    );
    let mut rng = Rng::from_seed(5);
    // Without items it attacks.
    let a = choose_actions(&battle, &d, 1, AiPolicy::Smart, &mut rng);
    assert!(matches!(a[0].1, Action::Move { .. }));
    battle.set_bag(1, vec![(id("potion"), 1)]);
    let a = choose_actions(&battle, &d, 1, AiPolicy::Smart, &mut rng);
    let heal = Action::UseItem {
        item: id("potion"),
        party: Some(0),
    };
    assert_eq!(a, vec![(p(1, 0), heal.clone())]);
    let log = battle.play_turn(&d, [Action::mv(0), heal]).unwrap();
    assert!(
        log.iter()
            .any(|e| matches!(e, BattleEvent::Healed { pos, .. } if *pos == p(1, 0)))
    );
    // The bag is empty now: back to attacking.
    let a = choose_actions(&battle, &d, 1, AiPolicy::Smart, &mut rng);
    assert!(!matches!(a[0].1, Action::UseItem { .. }));
}

#[test]
fn smart_ai_cures_its_status_with_the_most_specific_item() {
    let d = dex();
    let mut burned = make(&d, "pup", 40, 2);
    burned.status = Some(NonVolatileStatus::Burn);
    let (mut battle, _) = trainer(
        &d,
        BattleFormat::Single,
        vec![make(&d, "rock", 5, 1)],
        vec![burned],
        1,
    );
    let mut rng = Rng::from_seed(5);
    battle.set_bag(1, vec![(id("fullcure"), 1), (id("antiburn"), 1)]);
    let a = choose_actions(&battle, &d, 1, AiPolicy::Smart, &mut rng);
    let cure = Action::UseItem {
        item: id("antiburn"),
        party: Some(0),
    };
    assert_eq!(a, vec![(p(1, 0), cure.clone())]);
    battle.play_turn(&d, [Action::mv(0), cure]).unwrap();
    assert_eq!(battle.active(1).creature.status, None);
    // Healthy again: it attacks.
    let a = choose_actions(&battle, &d, 1, AiPolicy::Smart, &mut rng);
    assert!(matches!(a[0].1, Action::Move { .. }));
    // Greedy trainers do not use items.
    let i = battle.sides[1].active[0];
    battle.sides[1].party[i].creature.status = Some(NonVolatileStatus::Paralysis);
    let a = choose_actions(&battle, &d, 1, AiPolicy::Greedy, &mut rng);
    assert!(matches!(a[0].1, Action::Move { .. }));
    // Only the full cure helps against paralysis.
    let a = choose_actions(&battle, &d, 1, AiPolicy::Smart, &mut rng);
    assert_eq!(
        a[0].1,
        Action::UseItem {
            item: id("fullcure"),
            party: Some(0)
        }
    );
}

#[test]
fn smart_ai_partners_spread_their_attacks_in_doubles() {
    let d = dex();
    let (battle, _) = trainer(
        &d,
        BattleFormat::Double,
        vec![make(&d, "pup", 30, 1), make(&d, "pup", 30, 2)],
        vec![make(&d, "pup", 30, 3), make(&d, "pup", 30, 4)],
        1,
    );
    let target = |a: &Action| match a {
        Action::Move { target, .. } => *target,
        _ => None,
    };
    let mut rng = Rng::from_seed(9);
    let smart = choose_actions(&battle, &d, 1, AiPolicy::Smart, &mut rng);
    assert_eq!(smart.len(), 2);
    assert_ne!(target(&smart[0].1), target(&smart[1].1), "{smart:?}");
    let greedy = choose_actions(&battle, &d, 1, AiPolicy::Greedy, &mut rng);
    assert_eq!(target(&greedy[0].1), target(&greedy[1].1), "{greedy:?}");
}

#[test]
fn smart_ai_battles_are_deterministic_and_terminate() {
    let d = dex();
    let run = |seed: u64| {
        let (mut battle, mut log) = trainer(
            &d,
            BattleFormat::Double,
            vec![
                make(&d, "mole", 30, 1),
                make(&d, "seal", 30, 2),
                make(&d, "bat", 30, 3),
            ],
            vec![
                make(&d, "bolt", 30, 4),
                make(&d, "pup", 30, 5),
                make(&d, "eel", 30, 6),
            ],
            seed,
        );
        battle.set_bag(1, vec![(id("potion"), 2)]);
        let mut ai = Rng::from_seed(seed);
        for _ in 0..200 {
            if battle.is_over() {
                break;
            }
            let mut choices = choose_actions(&battle, &d, 0, AiPolicy::Smart, &mut ai);
            choices.extend(choose_actions(&battle, &d, 1, AiPolicy::Smart, &mut ai));
            log.extend(battle.play_turn_with(&d, choices).unwrap());
            log.extend(auto_replace(&mut battle, 0));
            log.extend(auto_replace(&mut battle, 1));
        }
        assert!(battle.is_over());
        log
    };
    for seed in 0..5 {
        assert_eq!(run(seed), run(seed));
    }
}

// ---------------------------------------------------------------------
// Item removal, theft and swap (BTL-HELD)
// ---------------------------------------------------------------------

fn tough(d: &TestDex, item: Option<&str>) -> Creature {
    let mut c = make(d, "wall", 50, 2);
    c.held_item = item.map(id);
    c
}

#[test]
fn knock_off_disables_the_item_and_gets_stronger_in_generation_six() {
    let d = dex();
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "rogue", 20, 1)],
        vec![tough(&d, Some("leftovers"))],
        3,
    );
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::ItemKnockedOff {
        pos: p(1, 0),
        item: id("leftovers")
    }));
    assert!(
        !log.iter()
            .any(|e| matches!(e, BattleEvent::HeldItemActivated { .. }))
    );
    assert!(b.active(1).active_item().is_none());
    // A second knock off finds nothing.
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    assert!(
        !log.iter()
            .any(|e| matches!(e, BattleEvent::ItemKnockedOff { .. }))
    );
    // The item comes back after the battle.
    let [_, foes] = b.into_parties();
    assert_eq!(foes[0].held_item, Some(id("leftovers")));

    // Gen 6: 1.5× against a holder; Gen 5: same damage.
    let first_hit = |profile: RuleProfile, item: Option<&str>| {
        let mut b = battle_in(
            profile,
            &d,
            vec![make(&d, "rogue", 20, 1)],
            vec![tough(&d, item)],
            3,
        );
        let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
        damage_to(&log, p(1, 0))
    };
    let (with, without) = (first_hit(xy(), Some("leftovers")), first_hit(xy(), None));
    assert!(with * 10 >= without * 13, "{with} vs {without}");
    let bw = edition(Edition::BlackWhite);
    assert_eq!(
        first_hit(bw.clone(), Some("leftovers")),
        first_hit(bw, None)
    );
}

#[test]
fn thief_takes_the_item_which_returns_after_trainer_battles_only() {
    let d = dex();
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "rogue", 20, 1)],
        vec![tough(&d, Some("leftovers"))],
        3,
    );
    let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::ItemStolen {
        pos: p(0, 0),
        from: p(1, 0),
        item: id("leftovers")
    }));
    assert_eq!(b.active(0).creature.held_item, Some(id("leftovers")));
    // The thief now benefits from it.
    assert!(!b.active(0).held_effects.is_empty());
    let [mine, foes] = b.into_parties();
    assert_eq!(mine[0].held_item, None);
    assert_eq!(foes[0].held_item, Some(id("leftovers")));

    // Wild battle: the thief keeps it.
    let (mut b, _) = Battle::with_format(
        xy(),
        &d,
        BattleKind::Wild,
        BattleFormat::Single,
        [
            ("A".into(), vec![make(&d, "rogue", 20, 1)]),
            ("B".into(), vec![tough(&d, Some("leftovers"))]),
        ],
        3,
    )
    .unwrap();
    b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
    let [mine, foes] = b.into_parties();
    assert_eq!(mine[0].held_item, Some(id("leftovers")));
    assert_eq!(foes[0].held_item, None);
}

#[test]
fn trick_swaps_items_and_fails_without_any() {
    let d = dex();
    let mut b = battle_in(
        xy(),
        &d,
        vec![holding(make(&d, "rogue", 20, 1), "band")],
        vec![tough(&d, Some("leftovers"))],
        3,
    );
    let log = b.play_turn(&d, [Action::mv(2), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::ItemsSwapped {
        pos: p(0, 0),
        with: p(1, 0)
    }));
    assert_eq!(b.active(0).creature.held_item, Some(id("leftovers")));
    assert_eq!(b.active(1).creature.held_item, Some(id("band")));

    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "rogue", 20, 1)],
        vec![tough(&d, None)],
        3,
    );
    let log = b.play_turn(&d, [Action::mv(2), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::StatusFailed { pos: p(1, 0) }));
}

#[test]
fn keep_stats_abilities_block_drops_from_opponents() {
    let d = dex();
    for name in ["plated", "clawed"] {
        // Growl from the opponent fails against both.
        let mut b = battle_in(
            xy(),
            &d,
            vec![make(&d, "growler", 50, 1)],
            vec![make(&d, name, 50, 2)],
            1,
        );
        let log = b.play_turn(&d, [Action::mv(0), Action::mv(1)]).unwrap();
        assert!(
            log.contains(&BattleEvent::StatDropPrevented { pos: p(1, 0) }),
            "{name}: {log:?}"
        );
        assert_eq!(b.active(1).stage(BattleStat::Attack), 0);
        // Intimidate as well.
        let (b, log) = trainer(
            &d,
            BattleFormat::Single,
            vec![make(&d, "dog", 50, 1)],
            vec![make(&d, name, 50, 2)],
            1,
        );
        assert!(log.contains(&BattleEvent::StatDropPrevented { pos: p(1, 0) }));
        assert_eq!(b.active(1).stage(BattleStat::Attack), 0);
    }
}

#[test]
fn hold_fast_keeps_the_item_against_knock_off_theft_and_trick() {
    let d = dex();
    for mv_slot in [0, 1, 2] {
        let mut clinger = make(&d, "clinger", 50, 2);
        clinger.held_item = Some(id("leftovers"));
        let mut b = battle_in(
            xy(),
            &d,
            vec![holding(make(&d, "rogue", 20, 1), "band")],
            vec![clinger],
            3,
        );
        let log = b
            .play_turn(&d, [Action::mv(mv_slot), Action::mv(0)])
            .unwrap();
        assert!(
            log.contains(&BattleEvent::ItemHeldFast { pos: p(1, 0) }),
            "{mv_slot}"
        );
        assert_eq!(b.active(1).active_item(), Some(&id("leftovers")));
        assert_eq!(b.active(0).creature.held_item, Some(id("band")));
    }
}

// ---------------------------------------------------------------------
// Ability suppression, swap and overwrite (BTL-ABILITY)
// ---------------------------------------------------------------------

#[test]
fn suppressed_abilities_stop_working_until_the_creature_leaves() {
    let d = dex();
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "mime", 40, 1)],
        vec![make(&d, "eel", 40, 2), make(&d, "pup", 40, 3)],
        3,
    );
    let foe = p(1, 0);
    let log = b.play_turn(&d, [Action::mv(3), Action::mv(0)]).unwrap();
    assert_eq!(damage_to(&log, foe), 0, "volt absorb");
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::AbilitySuppressed { pos: foe }));
    assert_eq!(b.active(1).current_ability(), None);
    let log = b.play_turn(&d, [Action::mv(3), Action::mv(0)]).unwrap();
    assert!(damage_to(&log, foe) > 0);
    // Leaving the field restores the ability.
    b.play_turn(&d, [Action::mv(3), Action::Switch { party: 1 }])
        .unwrap();
    b.play_turn(&d, [Action::mv(3), Action::Switch { party: 0 }])
        .unwrap();
    assert_eq!(b.active(1).current_ability(), Some(&id("voltabsorb")));
    let log = b.play_turn(&d, [Action::mv(3), Action::mv(0)]).unwrap();
    assert_eq!(damage_to(&log, foe), 0);
}

#[test]
fn skill_swap_and_overwrite_change_abilities_for_the_battle() {
    let d = dex();
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "mime", 40, 1)],
        vec![make(&d, "dog", 40, 2)],
        3,
    );
    let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::AbilitiesSwapped {
        pos: p(0, 0),
        with: p(1, 0)
    }));
    assert_eq!(b.active(0).current_ability(), Some(&id("intimidate")));
    assert_eq!(b.active(1).current_ability(), Some(&id("static")));
    let log = b.play_turn(&d, [Action::mv(2), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::AbilityChanged {
        pos: p(1, 0),
        ability: id("levitate")
    }));
    // Already levitating: fails.
    let log = b.play_turn(&d, [Action::mv(2), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::StatusFailed { pos: p(1, 0) }));
    // The stored creatures keep their own abilities.
    let [mine, foes] = b.into_parties();
    assert_eq!(mine[0].ability, Some(id("static")));
    assert_eq!(foes[0].ability, Some(id("intimidate")));
}

#[test]
fn fixed_abilities_resist_ability_moves() {
    let d = dex();
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "mime", 40, 1)],
        vec![make(&d, "monolith", 40, 2)],
        3,
    );
    for slot in 0..3 {
        let log = b.play_turn(&d, [Action::mv(slot), Action::mv(0)]).unwrap();
        assert!(
            log.contains(&BattleEvent::StatusFailed { pos: p(1, 0) }),
            "slot {slot}: {log:?}"
        );
        assert_eq!(b.active(1).current_ability(), Some(&id("bedrock")));
        assert_eq!(b.active(0).current_ability(), Some(&id("static")));
    }
}

// ---------------------------------------------------------------------
// Critical hits and stat stages per generation (RULE-DMG)
// ---------------------------------------------------------------------

/// Average critical damage of a slash after the attacker raised its
/// attack (`boosted`) or not, over many seeds.
fn crit_average(profile: &RuleProfile, boosted: bool) -> (u32, u32) {
    let d = dex();
    let (mut sum, mut n) = (0, 0);
    for seed in 0..120 {
        let mut b = battle_in(
            profile.clone(),
            &d,
            vec![make(&d, "duelist", 50, 1)],
            vec![make(&d, "wall", 50, 2)],
            seed,
        );
        let first = if boosted { 0 } else { 2 };
        b.play_turn(&d, [Action::mv(first), Action::mv(0)]).unwrap();
        let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
        for e in &log {
            if let BattleEvent::Damaged {
                target,
                amount,
                critical: true,
                ..
            } = e
                && *target == p(1, 0)
            {
                sum += u32::from(*amount);
                n += 1;
            }
        }
    }
    assert!(n > 5, "too few critical hits ({n})");
    (sum / n, n)
}

#[test]
fn critical_hits_treat_stat_stages_per_generation() {
    // Gen 1 ignores the raised attack; Gen 2 keeps it because the
    // attacker is ahead; Gen 3+ keeps favourable stages.
    for (ed, ignored) in [
        (Edition::RedBlue, true),
        (Edition::GoldSilver, false),
        (Edition::Emerald, false),
        (Edition::XY, false),
    ] {
        let profile = edition(ed);
        let (plain, _) = crit_average(&profile, false);
        let (boosted, _) = crit_average(&profile, true);
        if ignored {
            assert!(
                boosted * 10 <= plain * 12 && boosted * 10 >= plain * 8,
                "{ed:?}: {boosted} vs {plain}"
            );
        } else {
            assert!(boosted * 10 >= plain * 15, "{ed:?}: {boosted} vs {plain}");
        }
    }
}

// ---------------------------------------------------------------------
// Triple battles (BTL-DOUBLE)
// ---------------------------------------------------------------------

fn triple(profile: RuleProfile, d: &TestDex, seed: u64) -> Result<Battle, BattleError> {
    let team = |s: u64| {
        vec![
            make(d, "pup", 30, s),
            make(d, "seal", 30, s + 1),
            make(d, "dog", 30, s + 2),
        ]
    };
    Battle::with_format(
        profile,
        d,
        BattleKind::Trainer,
        BattleFormat::Triple,
        [("A".into(), team(1)), ("B".into(), team(10))],
        seed,
    )
    .map(|(b, _)| b)
}

#[test]
fn triple_battles_exist_from_generation_five() {
    let d = dex();
    assert!(matches!(
        triple(edition(Edition::Platinum), &d, 1),
        Err(BattleError::UnsupportedFormat)
    ));
    let b = triple(edition(Edition::BlackWhite), &d, 1).unwrap();
    assert_eq!(b.live_slots(0).len(), 3);
    assert_eq!(b.live_slots(1).len(), 3);
}

#[test]
fn the_last_two_creatures_in_triples_move_to_the_center() {
    let d = dex();
    let mut b = triple(xy(), &d, 1).unwrap();
    for (side, slots) in [(0usize, [1usize, 2]), (1, [0, 1])] {
        for slot in slots {
            let i = b.sides[side].active[slot];
            b.sides[side].party[i].creature.current_hp = 0;
        }
    }
    let left = b.sides[0].active[0];
    let right = b.sides[1].active[2];
    assert!(!b.adjacent(p(0, 0), p(1, 2)));
    let log = b
        .play_turn_with(&d, vec![(p(0, 0), Action::mv(0)), (p(1, 2), Action::mv(0))])
        .unwrap();
    assert!(log.contains(&BattleEvent::ShiftedToCenter {
        from: p(0, 0),
        to: p(0, 1)
    }));
    assert!(log.contains(&BattleEvent::ShiftedToCenter {
        from: p(1, 2),
        to: p(1, 1)
    }));
    assert_eq!(b.live_slots(0), vec![p(0, 1)]);
    assert_eq!(b.live_slots(1), vec![p(1, 1)]);
    assert_eq!(b.sides[0].active[1], left);
    assert_eq!(b.sides[1].active[1], right);
    // Now they reach each other.
    let log = b
        .play_turn_with(&d, vec![(p(0, 1), Action::mv(0)), (p(1, 1), Action::mv(0))])
        .unwrap();
    assert!(damage_to(&log, p(1, 1)) > 0 || damage_to(&log, p(0, 1)) > 0);
}

#[test]
fn outer_creatures_in_triples_only_reach_adjacent_ones() {
    let d = dex();
    let mut b = triple(xy(), &d, 1).unwrap();
    // The left creature reaches the opposing left and centre, not the right.
    assert_eq!(b.adjacent_opponents(p(0, 0)), vec![p(1, 0), p(1, 1)]);
    assert_eq!(b.adjacent_opponents(p(0, 1)).len(), 3);
    let far = Action::Move {
        slot: 0,
        target: Some(p(1, 2)),
        switch_to: None,
    };
    assert_eq!(
        b.validate(&d, p(0, 0), &far),
        Err(ActionError::InvalidTarget(p(1, 2)))
    );
    // Surf (all opponents) from the seal in the centre reaches all foes.
    let surf = Action::Move {
        slot: 0,
        target: None,
        switch_to: None,
    };
    let mut choices = vec![(p(0, 1), surf)];
    for pos in [p(0, 0), p(0, 2), p(1, 0), p(1, 1), p(1, 2)] {
        choices.push((pos, Action::mv(0)));
    }
    let log = b.play_turn_with(&d, choices).unwrap();
    let seal_hits = log
        .iter()
        .skip_while(|e| !matches!(e, BattleEvent::MoveUsed { pos, .. } if *pos == p(0, 1)))
        .skip(1)
        .take_while(|e| !matches!(e, BattleEvent::MoveUsed { .. }))
        .filter(|e| matches!(e, BattleEvent::Damaged { target, .. } if target.side == 1))
        .count();
    assert_eq!(seal_hits, 3, "the centre reaches all three");
}

#[test]
fn triple_ai_battles_terminate_and_are_deterministic() {
    let d = dex();
    let run = |seed: u64| {
        let mut b = triple(xy(), &d, seed).unwrap();
        let mut log = Vec::new();
        let mut ai = Rng::from_seed(seed);
        for _ in 0..300 {
            if b.is_over() {
                break;
            }
            let mut choices = choose_actions(&b, &d, 0, AiPolicy::Smart, &mut ai);
            choices.extend(choose_actions(&b, &d, 1, AiPolicy::Greedy, &mut ai));
            log.extend(b.play_turn_with(&d, choices).unwrap());
            log.extend(auto_replace(&mut b, 0));
            log.extend(auto_replace(&mut b, 1));
        }
        assert!(b.is_over());
        log
    };
    for seed in 0..4 {
        assert_eq!(run(seed), run(seed));
    }
}

// ---------------------------------------------------------------------
// Forced switch (BTL-SWITCH)
// ---------------------------------------------------------------------

#[test]
fn roar_switches_in_a_reserve_in_trainer_battles_from_generation_two() {
    let d = dex();
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "howler", 40, 1)],
        vec![make(&d, "pup", 40, 2), make(&d, "seal", 40, 3)],
        1,
    );
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::ForcedOut { pos: p(1, 0) }));
    assert_eq!(b.side(1).active, vec![1]);
    // Only one creature left that is not on the field: roar fails.
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "howler", 40, 1)],
        vec![make(&d, "pup", 40, 2)],
        1,
    );
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::StatusFailed { pos: p(1, 0) }));

    // Gen 1: no forced switches in trainer battles.
    let mut b = battle_in(
        edition(Edition::RedBlue),
        &d,
        vec![make(&d, "howler", 40, 1)],
        vec![make(&d, "pup", 40, 2), make(&d, "seal", 40, 3)],
        1,
    );
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::StatusFailed { pos: p(1, 0) }));
    assert_eq!(b.side(1).active, vec![0]);
}

#[test]
fn roar_ends_wild_battles_in_every_generation() {
    let d = dex();
    for ed in [Edition::RedBlue, Edition::XY] {
        let (mut b, _) = Battle::with_format(
            edition(ed),
            &d,
            BattleKind::Wild,
            BattleFormat::Single,
            [
                ("A".into(), vec![make(&d, "howler", 40, 1)]),
                ("B".into(), vec![make(&d, "pup", 40, 2)]),
            ],
            1,
        )
        .unwrap();
        let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
        assert!(log.contains(&BattleEvent::ForcedOut { pos: p(1, 0) }));
        assert_eq!(b.outcome, Some(Outcome::Fled { side: 1 }), "{ed:?}");
    }
}

#[test]
fn anchored_creatures_cannot_be_forced_out() {
    let d = dex();
    // Trainer battle: roar fails although a reserve is ready.
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "howler", 40, 1)],
        vec![make(&d, "limpet", 40, 2), make(&d, "seal", 40, 3)],
        1,
    );
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::Anchored { pos: p(1, 0) }));
    assert!(!log.contains(&BattleEvent::ForcedOut { pos: p(1, 0) }));
    assert_eq!(b.side(1).active, vec![0]);
    // Wild battle: the battle goes on.
    let (mut b, _) = Battle::with_format(
        xy(),
        &d,
        BattleKind::Wild,
        BattleFormat::Single,
        [
            ("A".into(), vec![make(&d, "howler", 40, 1)]),
            ("B".into(), vec![make(&d, "limpet", 40, 2)]),
        ],
        1,
    )
    .unwrap();
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::Anchored { pos: p(1, 0) }));
    assert_eq!(b.outcome, None);
}

#[test]
fn sound_immunity_blocks_only_sound_moves() {
    let d = dex();
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "hummer", 40, 1)],
        vec![make(&d, "earmuff", 40, 2)],
        1,
    );
    let hp = b.combatant(p(1, 0)).hp();
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::NoEffect { target: p(1, 0) }));
    assert_eq!(b.combatant(p(1, 0)).hp(), hp);
    // Other moves still hit.
    let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
    assert!(!log.contains(&BattleEvent::NoEffect { target: p(1, 0) }));
    assert!(b.combatant(p(1, 0)).hp() < hp);
}

#[test]
fn pivot_moves_switch_the_user_out_after_hitting() {
    let d = dex();
    let zip = |switch_to| Action::Move {
        slot: 0,
        target: None,
        switch_to,
    };
    let team = || {
        vec![
            make(&d, "darter", 40, 1),
            make(&d, "pup", 40, 2),
            make(&d, "seal", 40, 3),
        ]
    };
    // The chosen reserve comes in and takes the slower foe's hit.
    let mut b = battle_in(xy(), &d, team(), vec![make(&d, "pup", 40, 4)], 1);
    let foe_hp = b.combatant(p(1, 0)).hp();
    let log = b.play_turn(&d, [zip(Some(2)), Action::mv(0)]).unwrap();
    let pivot = log
        .iter()
        .position(|e| *e == BattleEvent::Pivoted { pos: p(0, 0) })
        .expect("pivoted");
    let foe_move = log
        .iter()
        .position(|e| matches!(e, BattleEvent::MoveUsed { pos, .. } if *pos == p(1, 0)))
        .expect("foe moved");
    assert!(pivot < foe_move);
    assert!(b.combatant(p(1, 0)).hp() < foe_hp);
    assert_eq!(b.side(0).active, vec![2]);
    // Without a choice, the first reserve comes in.
    let mut b = battle_in(xy(), &d, team(), vec![make(&d, "pup", 40, 4)], 1);
    b.play_turn(&d, [zip(None), Action::mv(0)]).unwrap();
    assert_eq!(b.side(0).active, vec![1]);
    // An invalid choice is rejected.
    assert_eq!(
        b.validate(&d, p(0, 0), &zip(Some(1))),
        Err(ActionError::InvalidSwitch(1))
    );
    // No reserves: the user stays.
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "darter", 40, 1)],
        vec![make(&d, "pup", 40, 4)],
        1,
    );
    let log = b.play_turn(&d, [zip(None), Action::mv(0)]).unwrap();
    assert!(!log.contains(&BattleEvent::Pivoted { pos: p(0, 0) }));
    // Before Gen 4 the move only hits.
    let mut b = battle_in(
        edition(Edition::Emerald),
        &d,
        team(),
        vec![make(&d, "pup", 40, 4)],
        1,
    );
    let log = b.play_turn(&d, [zip(None), Action::mv(0)]).unwrap();
    assert!(!log.contains(&BattleEvent::Pivoted { pos: p(0, 0) }));
    assert_eq!(b.side(0).active, vec![0]);
}

#[test]
fn roots_ground_flying_and_levitating_creatures_from_generation_four() {
    let d = dex();
    for species in ["kite", "floater"] {
        for (ed, grounded) in [(Edition::XY, true), (Edition::Emerald, false)] {
            let mut b = battle_in(
                edition(ed),
                &d,
                vec![make(&d, species, 50, 1)],
                vec![make(&d, "mole", 50, 2)],
                1,
            );
            // Before rooting, the quake has no effect.
            let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
            assert_eq!(damage_to(&log, p(0, 0)), 0, "{species} {ed:?}");
            // The faster creature roots first, then the quake comes.
            let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
            assert!(log.contains(&BattleEvent::Rooted { pos: p(0, 0) }));
            assert_eq!(
                damage_to(&log, p(0, 0)) > 0,
                grounded,
                "{species} {ed:?}: {log:?}"
            );
        }
    }
}

#[test]
fn the_smart_ai_picks_who_comes_in_after_a_pivot_move() {
    let d = dex();
    let b = battle_in(
        xy(),
        &d,
        vec![
            make(&d, "darter", 40, 1),
            make(&d, "seal", 40, 2),
            make(&d, "pup", 40, 3),
        ],
        vec![make(&d, "sprout", 40, 4)],
        1,
    );
    let mut rng = Rng::from_seed(1);
    let smart = choose_actions(&b, &d, 0, AiPolicy::Smart, &mut rng);
    // The pup's ember beats the seal's water moves against the grass foe.
    assert_eq!(
        smart[0].1,
        Action::Move {
            slot: 0,
            target: Some(p(1, 0)),
            switch_to: Some(2),
        }
    );
    let greedy = choose_actions(&b, &d, 0, AiPolicy::Greedy, &mut rng);
    assert!(matches!(
        greedy[0].1,
        Action::Move {
            slot: 0,
            switch_to: None,
            ..
        }
    ));
}

#[test]
fn rooted_creatures_heal_and_stay_on_the_field() {
    let d = dex();
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "howler", 15, 1)],
        vec![make(&d, "sprout", 60, 2), make(&d, "seal", 40, 3)],
        1,
    );
    // The howler hits first (tackle), then the sprout roots and heals.
    let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::Rooted { pos: p(1, 0) }));
    let c = b.combatant(p(1, 0));
    let heal = (c.max_hp() / 16).max(1);
    let healed = log.iter().find_map(|e| match e {
        BattleEvent::RootHeal { pos, amount, .. } if *pos == p(1, 0) => Some(*amount),
        _ => None,
    });
    assert_eq!(healed, Some(heal));
    // Rooting twice fails; the rooted creature cannot switch out.
    let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::StatusFailed { pos: p(1, 0) }));
    assert!(b.is_trapped(p(1, 0)));
    // Roar fails against rooted creatures.
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(1)]).unwrap();
    assert!(log.contains(&BattleEvent::Anchored { pos: p(1, 0) }));
    assert_eq!(b.side(1).active, vec![0]);
}

// ---------------------------------------------------------------------
// Leech seed and partial trapping (BTL-STATUS)
// ---------------------------------------------------------------------

#[test]
fn leech_seed_drains_per_generation_and_spares_grass_types() {
    let d = dex();
    for (ed, den) in [(Edition::RedBlue, 16), (Edition::XY, 8)] {
        let mut b = battle_in(
            edition(ed),
            &d,
            vec![make(&d, "vine", 40, 1)],
            vec![make(&d, "wall", 40, 2), make(&d, "pup", 40, 3)],
            1,
        );
        let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
        assert!(log.contains(&BattleEvent::Seeded { pos: p(1, 0) }));
        let max = b.active(1).max_hp();
        assert!(log.iter().any(|e| matches!(
            e,
            BattleEvent::SeedDrain { pos, amount, .. } if *pos == p(1, 0) && *amount == max / den
        )), "{ed:?}: {log:?}");
        // Seeding again fails; leaving the field removes the seed.
        let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
        assert!(log.contains(&BattleEvent::StatusFailed { pos: p(1, 0) }));
        b.play_turn(&d, [Action::mv(2), Action::Switch { party: 1 }])
            .unwrap();
        assert_eq!(b.active(1).seeded_by, None);
    }
    // Grass types are immune.
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "vine", 40, 1)],
        vec![make(&d, "vine", 40, 2)],
        1,
    );
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(2)]).unwrap();
    assert!(log.contains(&BattleEvent::StatusFailed { pos: p(1, 0) }));
}

#[test]
fn trapped_creatures_cannot_leave_until_the_trap_ends() {
    let d = dex();
    for (ed, (min, max), den) in [
        (Edition::GoldSilver, (2, 5), 16),
        (Edition::BlackWhite, (4, 5), 16),
        (Edition::XY, (4, 5), 8),
    ] {
        for seed in 0..6 {
            let mut b = battle_in(
                edition(ed),
                &d,
                vec![make(&d, "vine", 50, 1)],
                vec![make(&d, "wall", 50, 2), make(&d, "pup", 50, 3)],
                seed,
            );
            let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
            assert!(log.contains(&BattleEvent::Trapped {
                pos: p(1, 0),
                by: p(0, 0)
            }));
            assert_eq!(
                b.validate(&d, p(1, 0), &Action::Switch { party: 1 }),
                Err(ActionError::Trapped(p(1, 0)))
            );
            assert!(
                !b.legal_actions(p(1, 0))
                    .iter()
                    .any(|a| matches!(a, Action::Switch { .. }))
            );
            let hp_max = b.active(1).max_hp();
            let mut all = log;
            for _ in 0..6 {
                if b.active(1).trapped.is_none() {
                    break;
                }
                all.extend(b.play_turn(&d, [Action::mv(2), Action::mv(0)]).unwrap());
            }
            let hits: Vec<u16> = all
                .iter()
                .filter_map(|e| match e {
                    BattleEvent::TrapDamage { amount, .. } => Some(*amount),
                    _ => None,
                })
                .collect();
            assert!(
                (min..=max).contains(&(hits.len() as u32)),
                "{ed:?}: {hits:?}"
            );
            assert!(hits.iter().all(|h| *h == hp_max / den));
            assert!(all.contains(&BattleEvent::TrapEnded { pos: p(1, 0) }));
            assert!(
                b.validate(&d, p(1, 0), &Action::Switch { party: 1 })
                    .is_ok()
            );
        }
    }
}

// ---------------------------------------------------------------------
// Weather-dependent moves (BTL-WEATHER)
// ---------------------------------------------------------------------

/// A battle of `sky` against a sturdy foe with the given weather set by
/// the foe's rain move first (seal knows raindance as its third move).
fn sky_battle(seed: u64, rain: bool) -> (TestDex, Battle) {
    let d = dex();
    let mut foe = make(&d, "seal", 50, 2);
    // Without drizzle: the weather only comes from the rain move.
    foe.ability = None;
    let mut b = battle_in(xy(), &d, vec![make(&d, "sky", 50, 1)], vec![foe], seed);
    if rain {
        b.play_turn(&d, [Action::mv(3), Action::mv(2)]).unwrap();
        assert!(b.weather.is_some());
    }
    (d, b)
}

#[test]
fn thunder_never_misses_in_rain() {
    let mut misses = 0;
    for seed in 0..40 {
        let (d, mut b) = sky_battle(seed, true);
        let log = b.play_turn(&d, [Action::mv(0), Action::mv(1)]).unwrap();
        misses += log
            .iter()
            .filter(|e| matches!(e, BattleEvent::Missed { pos, .. } if *pos == p(0, 0)))
            .count();
    }
    assert_eq!(misses, 0);
    let mut misses = 0;
    for seed in 0..40 {
        let (d, mut b) = sky_battle(seed, false);
        let log = b.play_turn(&d, [Action::mv(0), Action::mv(1)]).unwrap();
        misses += log
            .iter()
            .filter(|e| matches!(e, BattleEvent::Missed { pos, .. } if *pos == p(0, 0)))
            .count();
    }
    assert!(misses > 0, "70 % accuracy misses sometimes without rain");
}

#[test]
fn weather_ball_changes_type_and_solar_power_drops_in_rain() {
    // Weather ball turns into water in rain: not very effective on the
    // water-type seal.
    let (d, mut b) = sky_battle(1, true);
    let log = b.play_turn(&d, [Action::mv(2), Action::mv(1)]).unwrap();
    assert!(log.iter().any(|e| matches!(
        e,
        BattleEvent::Damaged { target, effectiveness, .. }
            if *target == p(1, 0) && effectiveness.is_not_very_effective()
    )));
    // Solar move: half power in rain.
    let total = |rain: bool| -> u32 {
        (0..20)
            .map(|seed| {
                let (d, mut b) = sky_battle(seed, rain);
                let log = b.play_turn(&d, [Action::mv(1), Action::mv(1)]).unwrap();
                damage_to(&log, p(1, 0))
            })
            .sum()
    };
    let (rain, dry) = (total(true), total(false));
    assert!(
        rain * 10 < dry * 6 && rain * 10 > dry * 4,
        "{rain} vs {dry}"
    );
}

#[test]
fn weather_healing_depends_on_weather_and_generation() {
    use monforge_domain::Weather::*;
    let xy = xy();
    assert_eq!(xy.weather_heal(None), (1, 2));
    assert_eq!(xy.weather_heal(Some(Sun)), (2, 3));
    assert_eq!(xy.weather_heal(Some(Rain)), (1, 4));
    assert_eq!(edition(Edition::GoldSilver).weather_heal(Some(Sun)), (1, 1));
    let (d, mut b) = sky_battle(1, true);
    let max = b.active(0).max_hp();
    b.play_turn(&d, [Action::mv(1), Action::mv(1)]).unwrap();
    let before = b.active(0).hp();
    let log = b.play_turn(&d, [Action::mv(3), Action::mv(1)]).unwrap();
    let healed: u16 = log
        .iter()
        .filter_map(|e| match e {
            BattleEvent::Healed { pos, amount, .. } if *pos == p(0, 0) => Some(*amount),
            _ => None,
        })
        .sum();
    assert!(healed <= max / 4 && (healed == max / 4 || before + healed == max));
}

/// Jinx (slow ghost) against a duelist (sharpen, slash, strike).
fn jinx_vs_duelist(profile: RuleProfile, jinx_level: u8, seed: u64) -> Battle {
    let d = dex();
    battle_in(
        profile,
        &d,
        vec![make(&d, "jinx", jinx_level, 1)],
        vec![make(&d, "duelist", 30, 2)],
        seed,
    )
}

#[test]
fn disable_blocks_the_last_move_until_it_wears_off() {
    let d = dex();
    let mut b = jinx_vs_duelist(xy(), 30, 1);
    // The faster duelist slashes, then its slash is disabled.
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(1)]).unwrap();
    assert!(log.contains(&BattleEvent::Disabled {
        pos: p(1, 0),
        move_id: id("slash")
    }));
    assert!(!b.legal_actions(p(1, 0)).contains(&Action::mv(1)));
    assert_eq!(
        b.validate(&d, p(1, 0), &Action::mv(1)),
        Err(ActionError::MoveBlocked(1, MoveBlock::Disabled))
    );
    // Gen 6: four turns including the current one.
    let mut ended = None;
    for turn in 2..=4 {
        let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
        if log.contains(&BattleEvent::DisableEnded { pos: p(1, 0) }) {
            ended = Some(turn);
        }
    }
    assert_eq!(ended, Some(4));
    assert!(b.legal_actions(p(1, 0)).contains(&Action::mv(1)));

    // Gen 2+: fails without a last move (the jinx is faster here).
    let mut b = jinx_vs_duelist(xy(), 100, 1);
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(1)]).unwrap();
    assert!(log.contains(&BattleEvent::StatusFailed { pos: p(1, 0) }));

    // Gen 1 disables a random move even before the target has moved.
    let mut b = jinx_vs_duelist(edition(Edition::RedBlue), 100, 1);
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(1)]).unwrap();
    assert!(
        log.iter()
            .any(|e| matches!(e, BattleEvent::Disabled { pos, .. } if *pos == p(1, 0))),
        "{log:?}"
    );
}

#[test]
fn taunt_blocks_status_moves_and_a_chosen_move_fails() {
    let d = dex();
    // The faster jinx taunts first: the chosen sharpen is blocked.
    let mut b = jinx_vs_duelist(xy(), 100, 1);
    let log = b.play_turn(&d, [Action::mv(1), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::Taunted { pos: p(1, 0) }));
    assert!(log.contains(&BattleEvent::MoveBlocked {
        pos: p(1, 0),
        move_id: id("sharpen"),
        reason: MoveBlock::Taunted
    }));
    assert_eq!(b.legal_actions(p(1, 0)), vec![Action::mv(1), Action::mv(2)]);
    // Gen 5+: three turns including the current one.
    let mut ended = None;
    for turn in 2..=3 {
        let log = b.play_turn(&d, [Action::mv(1), Action::mv(1)]).unwrap();
        if log.contains(&BattleEvent::TauntEnded { pos: p(1, 0) }) {
            ended = Some(turn);
        }
    }
    assert_eq!(ended, Some(3));
    assert!(b.legal_actions(p(1, 0)).contains(&Action::mv(0)));
}

#[test]
fn torment_forbids_the_same_move_twice_in_a_row() {
    let d = dex();
    let mut b = jinx_vs_duelist(xy(), 100, 1);
    let log = b.play_turn(&d, [Action::mv(2), Action::mv(1)]).unwrap();
    assert!(log.contains(&BattleEvent::Tormented { pos: p(1, 0) }));
    assert_eq!(
        b.validate(&d, p(1, 0), &Action::mv(1)),
        Err(ActionError::MoveBlocked(1, MoveBlock::Tormented))
    );
    b.play_turn(&d, [Action::mv(2), Action::mv(2)]).unwrap();
    assert!(b.legal_actions(p(1, 0)).contains(&Action::mv(1)));
    assert!(!b.legal_actions(p(1, 0)).contains(&Action::mv(2)));
}

#[test]
fn curse_depends_on_the_users_type() {
    let d = dex();
    let mut b = jinx_vs_duelist(xy(), 100, 1);
    let max = b.active(0).max_hp();
    let foe_max = b.active(1).max_hp();
    let log = b.play_turn(&d, [Action::mv(3), Action::mv(0)]).unwrap();
    assert!(
        log.iter().any(|e| matches!(
            e,
            BattleEvent::CurseLaid { pos, target, amount, .. }
                if *pos == p(0, 0) && *target == p(1, 0) && *amount == max / 2
        )),
        "{log:?}"
    );
    assert!(log.iter().any(|e| matches!(
        e,
        BattleEvent::CurseDamage { pos, amount, .. } if *pos == p(1, 0) && *amount == foe_max / 4
    )));
    // A second curse on the same target fails.
    let log = b.play_turn(&d, [Action::mv(3), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::StatusFailed { pos: p(0, 0) }));

    // Other types trade Speed for Attack and Defense.
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "brick", 30, 1)],
        vec![make(&d, "duelist", 30, 2)],
        1,
    );
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    for (stat, delta) in [
        (BattleStat::Attack, 1),
        (BattleStat::Defense, 1),
        (BattleStat::Speed, -1),
    ] {
        assert!(log.contains(&BattleEvent::StageChanged {
            pos: p(0, 0),
            stat,
            delta,
            stage: delta
        }));
    }
}

#[test]
fn critical_captures_follow_the_caught_species() {
    let d = dex();
    let attempts = |caught_species: u16| -> Vec<(u8, bool, bool)> {
        (0..80)
            .filter_map(|seed| {
                let (mut battle, _) = Battle::new(
                    xy(),
                    &d,
                    BattleKind::Wild,
                    [
                        ("A".into(), vec![make(&d, "pup", 50, 1)]),
                        ("wild".into(), vec![make(&d, "dog", 10, seed)]),
                    ],
                    seed,
                )
                .unwrap();
                battle.caught_species = caught_species;
                battle.set_bag(0, vec![(id("ball"), 1)]);
                let throw = Action::UseItem {
                    item: id("ball"),
                    party: None,
                };
                let log = battle.play_turn(&d, [throw, Action::mv(0)]).unwrap();
                log.iter().find_map(|e| match e {
                    BattleEvent::CaptureAttempt {
                        shakes,
                        caught,
                        critical,
                        ..
                    } => Some((*shakes, *caught, *critical)),
                    _ => None,
                })
            })
            .collect()
    };
    let none = attempts(0);
    assert_eq!(none.len(), 80);
    assert!(
        none.iter().all(|a| !a.2),
        "no critical captures without species"
    );
    let many = attempts(700);
    let critical: Vec<_> = many.iter().filter(|a| a.2).collect();
    assert!(!critical.is_empty(), "700 species allow critical captures");
    assert!(
        critical
            .iter()
            .all(|(shakes, caught, _)| *shakes == u8::from(*caught))
    );
    // Gen 4 has no critical captures.
    let (mut battle, _) = Battle::new(
        RuleProfile::new(Edition::Platinum, Compatibility::EditionAccurate),
        &d,
        BattleKind::Wild,
        [
            ("A".into(), vec![make(&d, "pup", 50, 1)]),
            ("wild".into(), vec![make(&d, "dog", 10, 3)]),
        ],
        3,
    )
    .unwrap();
    battle.caught_species = 700;
    for _ in 0..20 {
        if battle.outcome.is_some() {
            break;
        }
        battle.set_bag(0, vec![(id("ball"), 1)]);
        let throw = Action::UseItem {
            item: id("ball"),
            party: None,
        };
        let log = battle.play_turn(&d, [throw, Action::mv(0)]).unwrap();
        assert!(
            !log.iter()
                .any(|e| matches!(e, BattleEvent::CaptureAttempt { critical: true, .. }))
        );
    }
}

#[test]
fn imprison_seals_shared_moves_while_the_user_stays() {
    let d = dex();
    let mut b = battle_in(
        xy(),
        &d,
        vec![make(&d, "sealer", 40, 1), make(&d, "brick", 40, 3)],
        vec![make(&d, "brick", 40, 2)],
        1,
    );
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    assert!(
        log.contains(&BattleEvent::Imprisoned { pos: p(0, 0) }),
        "{log:?}"
    );
    // Tackle is shared and sealed; curse is not.
    assert_eq!(
        b.validate(&d, p(1, 0), &Action::mv(1)),
        Err(ActionError::MoveBlocked(1, MoveBlock::Imprisoned))
    );
    assert!(b.legal_actions(p(1, 0)).contains(&Action::mv(0)));
    assert!(!b.legal_actions(p(1, 0)).contains(&Action::mv(1)));
    // The user is not affected by its own seal; imprisoning twice fails.
    assert!(b.legal_actions(p(0, 0)).contains(&Action::mv(1)));
    let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
    assert!(log.contains(&BattleEvent::StatusFailed { pos: p(0, 0) }));
    // Switching the user out lifts the seal.
    b.play_turn(&d, [Action::Switch { party: 1 }, Action::mv(0)])
        .unwrap();
    assert!(b.legal_actions(p(1, 0)).contains(&Action::mv(1)));

    // Gen 4 needs a shared move, Gen 5+ does not.
    let gen4 = RuleProfile::new(Edition::Platinum, Compatibility::EditionAccurate);
    let gen5 = RuleProfile::new(Edition::BlackWhite, Compatibility::EditionAccurate);
    for (profile, works) in [(gen4, false), (gen5, true)] {
        let mut b = battle_in(
            profile,
            &d,
            vec![make(&d, "sealer", 40, 1)],
            vec![make(&d, "duelist", 40, 2)],
            1,
        );
        let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
        assert_eq!(
            log.contains(&BattleEvent::Imprisoned { pos: p(0, 0) }),
            works,
            "{log:?}"
        );
    }
}

#[test]
fn abilities_can_prevent_temporary_conditions() {
    let d = dex();
    let with = |mut c: Creature, g: Gender| {
        c.identity.gender = g;
        c
    };
    for (foe, protected) in [("stoic", true), ("dog", false)] {
        let (mut battle, _) = trainer(
            &d,
            BattleFormat::Single,
            vec![with(make(&d, "heckler", 60, 1), Gender::Male)],
            vec![with(make(&d, foe, 5, 2), Gender::Female)],
            4,
        );
        let mut log = Vec::new();
        for slot in [0, 1, 2, 3] {
            log.extend(
                battle
                    .play_turn(&d, [Action::mv(slot), Action::mv(0)])
                    .unwrap(),
            );
        }
        let foe = p(1, 0);
        let got = [
            log.contains(&BattleEvent::Confused { pos: foe }),
            log.iter()
                .any(|e| matches!(e, BattleEvent::Attracted { pos, .. } if *pos == foe)),
            log.contains(&BattleEvent::Flinched { pos: foe }),
            log.contains(&BattleEvent::Taunted { pos: foe }),
        ];
        assert_eq!(got, [!protected; 4], "{foe:?} {protected}: {log:?}");
    }
}

#[test]
fn ball_bonuses_depend_on_setting_and_caught_species() {
    use BattleSetting::*;
    // Catch rate 255 at full HP: 1× catches about half the time, 3× always.
    assert_eq!(catches_in("duskball", "dog", 10, 0, &[Night], &[]), 20);
    assert_eq!(
        catches_in("duskball", "dog", 10, 0, &[Cave, Water], &[]),
        20
    );
    assert!(catches_in("duskball", "dog", 10, 0, &[Water], &[]) < 20);
    assert!(catches_in("duskball", "dog", 10, 0, &[], &[]) < 20);
    assert_eq!(catches_in("repeatball", "dog", 10, 0, &[], &["dog"]), 20);
    assert!(catches_in("repeatball", "dog", 10, 0, &[], &["seal"]) < 20);
}

#[test]
fn trapping_abilities_and_escape_effects() {
    let d = dex();
    let wild = |profile: RuleProfile, player: Creature, foe: &str| {
        Battle::new(
            profile,
            &d,
            BattleKind::Wild,
            [
                ("A".into(), vec![player, make(&d, "dog", 20, 9)]),
                ("wild".into(), vec![make(&d, foe, 90, 2)]),
            ],
            3,
        )
        .unwrap()
        .0
    };
    let gen3 = RuleProfile::new(Edition::Emerald, Compatibility::EditionAccurate);
    let leaves = |b: &Battle| {
        let legal = b.legal_actions(p(0, 0));
        (
            legal.contains(&Action::Run),
            legal.contains(&Action::Switch { party: 1 }),
        )
    };

    // A trapping ability holds the player's creature in place.
    let b = wild(xy(), make(&d, "pup", 20, 1), "trapper");
    assert_eq!(leaves(&b), (false, false));
    assert_eq!(
        b.validate(&d, p(0, 0), &Action::Run),
        Err(ActionError::Trapped(p(0, 0)))
    );
    // Excluded types and (Gen 6) ghosts are free.
    assert_eq!(
        leaves(&wild(xy(), make(&d, "seal", 20, 1), "trapper")),
        (true, true)
    );
    assert_eq!(
        leaves(&wild(xy(), make(&d, "jinx", 20, 1), "trapper")),
        (true, true)
    );
    assert_eq!(
        leaves(&wild(gen3.clone(), make(&d, "jinx", 20, 1), "trapper")),
        (false, false)
    );

    // Escape effects flee for sure; from Gen 4 also while trapped, but
    // switching stays blocked.
    let smoke = || holding(make(&d, "pup", 5, 1), "smokeball");
    let mut b = wild(xy(), smoke(), "trapper");
    assert_eq!(leaves(&b), (true, false));
    b.play_turn(&d, [Action::Run, Action::mv(0)]).unwrap();
    assert_eq!(b.outcome, Some(Outcome::Fled { side: 0 }));
    assert_eq!(
        leaves(&wild(gen3.clone(), smoke(), "trapper")),
        (false, false)
    );
    for (player, profile) in [(smoke(), gen3), (make(&d, "runner", 5, 1), xy())] {
        let mut b = wild(profile, player, "dog");
        b.play_turn(&d, [Action::Run, Action::mv(0)]).unwrap();
        assert_eq!(b.outcome, Some(Outcome::Fled { side: 0 }));
    }
}

#[test]
fn fainting_costs_the_player_friendship_from_generation_two() {
    let d = dex();
    let rb = RuleProfile::new(Edition::RedBlue, Compatibility::EditionAccurate);
    for (profile, expected) in [(xy(), 69), (rb, 70)] {
        let mut b = battle_in(
            profile,
            &d,
            vec![make(&d, "pup", 1, 1), make(&d, "pup", 50, 3)],
            vec![make(&d, "dog", 100, 2)],
            1,
        );
        assert_eq!(b.side(0).party[0].creature.friendship, 70);
        b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
        let fallen = &b.side(0).party[0];
        assert!(fallen.is_fainted());
        assert_eq!(fallen.creature.friendship, expected);
        // The opponent's creatures keep theirs.
        assert_eq!(b.side(1).party[0].creature.friendship, 70);
    }
}

#[test]
fn caught_creatures_remember_their_ball_and_receive_its_care() {
    let d = dex();
    for (ball, healed) in [("careball", true), ("masterball", false)] {
        let (mut battle, _) = Battle::new(
            xy(),
            &d,
            BattleKind::Wild,
            [
                ("A".into(), vec![make(&d, "pup", 50, 1)]),
                ("wild".into(), vec![make(&d, "dog", 30, 2)]),
            ],
            2,
        )
        .unwrap();
        {
            let foe = &mut battle.sides[1].party[0];
            foe.creature.current_hp = 1;
            foe.creature.status = Some(NonVolatileStatus::Poison);
            foe.creature.moves[0].pp = 0;
        }
        battle.set_bag(0, vec![(id(ball), 1)]);
        let throw = Action::UseItem {
            item: id(ball),
            party: None,
        };
        battle.play_turn(&d, [throw, Action::Struggle]).unwrap();
        assert!(matches!(battle.outcome, Some(Outcome::Caught { .. })));
        let max = battle.active(1).max_hp();
        let [_, foes] = battle.into_parties();
        let c = &foes[0];
        assert_eq!(c.origin.ball, Some(id(ball)));
        if healed {
            assert_eq!((c.current_hp, c.status), (max, None));
            assert_eq!(c.moves[0].pp, c.moves[0].max_pp);
            assert_eq!(c.friendship, 200);
        } else {
            assert_eq!((c.current_hp, c.friendship), (1, 70));
            assert_eq!(c.status, Some(NonVolatileStatus::Poison));
        }
    }
}

#[test]
fn blocked_escape_lasts_while_the_blocker_stays() {
    let d = dex();
    let can = |b: &Battle| {
        let legal = b.legal_actions(p(0, 0));
        legal.contains(&Action::Switch { party: 1 })
    };
    for (player, free) in [
        (make(&d, "pup", 40, 1), false),
        (holding(make(&d, "pup", 40, 1), "shell"), true),
    ] {
        let mut b = battle_in(
            xy(),
            &d,
            vec![player, make(&d, "dog", 40, 3)],
            vec![make(&d, "watcher", 40, 2), make(&d, "dog", 40, 4)],
            1,
        );
        let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
        assert!(log.contains(&BattleEvent::EscapeBlocked {
            pos: p(0, 0),
            by: p(1, 0)
        }));
        assert!(b.is_trapped(p(0, 0)));
        assert_eq!(can(&b), free, "a free-switch item still allows switching");
        // A second block fails; switching the blocker out frees the target.
        let log = b.play_turn(&d, [Action::mv(0), Action::mv(0)]).unwrap();
        assert!(log.contains(&BattleEvent::StatusFailed { pos: p(0, 0) }));
        b.play_turn(&d, [Action::mv(0), Action::Switch { party: 1 }])
            .unwrap();
        assert!(!b.is_trapped(p(0, 0)));
        assert!(can(&b));
    }
}

#[test]
fn battles_start_in_the_overworld_weather_from_gen_three() {
    let d = dex();
    for (edition, expected) in [
        (Edition::Crystal, None),
        (Edition::Emerald, Some((Weather::Rain, None))),
        (Edition::XY, Some((Weather::Rain, None))),
    ] {
        let p = RuleProfile::new(edition, Compatibility::EditionAccurate);
        let mk = |seed| generate(&p, &d, &id("pup"), 20, &mut Rng::from_seed(seed)).unwrap();
        let (battle, log) = Battle::with_field_weather(
            p.clone(),
            &d,
            BattleKind::Trainer,
            BattleFormat::Single,
            [("A".into(), vec![mk(1)]), ("B".into(), vec![mk(2)])],
            7,
            Some(Weather::Rain),
        )
        .unwrap();
        assert_eq!(battle.weather, expected, "{edition:?}");
        assert_eq!(
            matches!(log.first(), Some(BattleEvent::WeatherStarted { .. })),
            expected.is_some(),
            "{edition:?}: {log:?}"
        );
    }
}
