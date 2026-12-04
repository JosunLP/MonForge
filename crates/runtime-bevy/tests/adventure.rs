//! Plays the vertical slice of the example project headless: home, town,
//! lab, starter, route with a trainer, quest item, return and reward,
//! then save and continue in a fresh process.

use bevy::prelude::*;
use monforge_domain::{BattleSetting, ContentId};
use monforge_runtime::session::{Command, Entry, Screen, Session};
use monforge_runtime::{LogicPlugin, RuntimeConfig};
use monforge_world::{Direction, Direction::*, Point};
use std::path::{Path, PathBuf};

fn save_file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("monforge-adv-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("slot1.sav")
}

fn app(save: &Path, load: bool) -> App {
    let config = RuntimeConfig {
        save_path: Some(save.to_path_buf()),
        playback_ms: 0,
        seed: 77,
        load_save: load,
        ..RuntimeConfig::default()
    };
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, LogicPlugin::new(&config)));
    app.update();
    app
}

fn session(app: &App) -> &Session {
    app.world().resource::<Session>()
}

fn send(app: &mut App, cmd: Command) {
    app.world_mut().write_message(cmd);
    app.update();
}

fn choose(app: &mut App, entry: impl Fn(&Entry) -> bool) {
    let i = session(app)
        .menu
        .iter()
        .position(|e| e.enabled && entry(&e.entry))
        .unwrap_or_else(|| panic!("menu entry missing: {:?}", session(app).menu));
    send(app, Command::Choose(i));
}

/// Plays through dialogs, battles and result screens until the player
/// can walk again. Returns every dialog line shown.
fn settle(app: &mut App) -> Vec<String> {
    let mut lines = Vec::new();
    for _ in 0..2000 {
        let s = session(app);
        match s.screen {
            Screen::Battle => choose(app, |e| {
                matches!(e, Entry::Move(_) | Entry::Target(_) | Entry::Replace(_))
            }),
            Screen::Result => choose(app, |e| *e == Entry::Continue),
            Screen::Overworld if s.dialog.is_some() => {
                lines.push(s.dialog.clone().unwrap());
                send(app, Command::Interact);
            }
            Screen::Overworld if s.can_walk() => return lines,
            other => panic!("stuck on {other:?}: {:?}", s.menu),
        }
    }
    panic!("did not settle");
}

fn walk(app: &mut App, dir: Direction, n: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for _ in 0..n {
        send(app, Command::Step(dir));
        lines.extend(settle(app));
    }
    lines
}

fn at(app: &App) -> (String, Point) {
    let w = session(app).world.as_ref().unwrap();
    (w.map.to_string(), w.pos)
}

#[test]
fn vertical_slice_quest_can_be_completed_and_resumed() {
    let save = save_file("quest");
    let mut app = app(&save, false);
    choose(&mut app, |e| *e == Entry::NewAdventure);
    assert_eq!(session(&app).screen, Screen::Overworld);
    assert_eq!(at(&app), ("demo:home".into(), Point::new(3, 3)));

    // Without a starter the warden blocks the way north.
    walk(&mut app, Down, 2);
    assert_eq!(at(&app), ("demo:hearthvale".into(), Point::new(4, 5)));
    walk(&mut app, Right, 5);
    walk(&mut app, Up, 3);
    assert_eq!(at(&app).1, Point::new(9, 2));
    send(&mut app, Command::Interact);
    let lines = settle(&mut app);
    assert!(lines[0].contains("zu gefährlich"), "{lines:?}");
    walk(&mut app, Up, 1);
    assert_eq!(at(&app).1, Point::new(9, 2), "warden must block");

    // Lab: the professor hands out the starter across the counter.
    walk(&mut app, Down, 3);
    walk(&mut app, Right, 5);
    walk(&mut app, Up, 1);
    assert_eq!(at(&app), ("demo:lab".into(), Point::new(4, 6)));
    walk(&mut app, Up, 3);
    send(&mut app, Command::Interact);
    let lines = settle(&mut app);
    assert!(lines.iter().any(|l| l.contains("Glutkitz")), "{lines:?}");
    assert!(session(&app).flag("got_starter"));
    assert_eq!(session(&app).party.len(), 1);

    // Make the starter strong enough that the test never blacks out.
    {
        let world = app.world_mut();
        let mut s = world.resource_mut::<Session>();
        let c = &mut s.party[0];
        c.level = 40;
        c.current_hp = 999;
    }

    // Route 1: the hiker spots the player on the path.
    walk(&mut app, Down, 4);
    assert_eq!(at(&app), ("demo:hearthvale".into(), Point::new(14, 5)));
    walk(&mut app, Left, 5);
    walk(&mut app, Up, 5);
    assert_eq!(at(&app), ("demo:route1".into(), Point::new(6, 15)));
    let lines = walk(&mut app, Up, 3);
    assert!(lines.iter().any(|l| l.contains("Halt!")), "{lines:?}");
    assert!(session(&app).flag("trainer:demo:hiker_ilse"));
    // The hiker walked up to the player before the battle.
    let w = session(&app).world.clone().unwrap();
    let (hiker, _) = w.moved.values().next().copied().expect("the hiker moved");
    assert_eq!((hiker.x - w.pos.x).abs() + (hiker.y - w.pos.y).abs(), 1);
    assert!(session(&app).money > 3000);

    // North end: the quest item.
    walk(&mut app, Up, 3);
    walk(&mut app, Left, 1);
    walk(&mut app, Up, 5);
    walk(&mut app, Left, 3);
    walk(&mut app, Up, 3); // the last step is blocked by the item
    assert_eq!(at(&app).1, Point::new(2, 2));
    send(&mut app, Command::Interact);
    let lines = settle(&mut app);
    assert!(lines.iter().any(|l| l.contains("Mondmoos")), "{lines:?}");
    assert!(session(&app).flag("got_moss"));

    // Back to the professor.
    walk(&mut app, Down, 2);
    walk(&mut app, Right, 3);
    walk(&mut app, Down, 5);
    walk(&mut app, Right, 1);
    walk(&mut app, Down, 7);
    assert_eq!(at(&app), ("demo:hearthvale".into(), Point::new(9, 1)));
    walk(&mut app, Down, 4);
    walk(&mut app, Right, 5);
    walk(&mut app, Up, 4);
    assert_eq!(at(&app), ("demo:lab".into(), Point::new(4, 3)));
    let money = session(&app).money;
    send(&mut app, Command::Interact);
    settle(&mut app);
    let s = session(&app);
    assert!(s.flag("quest_done"));
    assert_eq!(s.money, money + 500);
    let rekindle = s.bag.iter().find(|(id, _)| id.name() == "rekindle");
    assert_eq!(rekindle.map(|(_, n)| *n), Some(2));
    assert!(!s.bag.keys().any(|id| id.name() == "moon_moss"));

    // Save, then continue in a new process at the same spot.
    choose(&mut app, |e| *e == Entry::ToTitle);
    let mut resumed = self::app(&save, true);
    choose(&mut resumed, |e| *e == Entry::ContinueAdventure);
    assert_eq!(at(&resumed), ("demo:lab".into(), Point::new(4, 3)));
    let s = session(&resumed);
    assert!(s.flag("quest_done"));
    assert_eq!(s.party.len(), 1);
    send(&mut resumed, Command::Interact);
    let lines = settle(&mut resumed);
    assert!(lines[0].contains("Danke nochmal"), "{lines:?}");
}

#[test]
fn losing_a_battle_sends_the_player_home() {
    let save = save_file("blackout");
    let mut app = app(&save, false);
    choose(&mut app, |e| *e == Entry::NewAdventure);
    walk(&mut app, Down, 2);
    walk(&mut app, Right, 10);
    walk(&mut app, Up, 4);
    send(&mut app, Command::Interact);
    settle(&mut app);
    // A starter with 1 HP and no PP left except struggle-free moves.
    {
        let world = app.world_mut();
        let mut s = world.resource_mut::<Session>();
        s.party[0].current_hp = 1;
    }
    walk(&mut app, Down, 4);
    walk(&mut app, Left, 5);
    walk(&mut app, Up, 5);
    // Walk into the hiker's sight; the battle is lost.
    let lines = walk(&mut app, Up, 3);
    assert!(
        lines.iter().any(|l| l.contains("letzten Rastplatz")),
        "{lines:?}"
    );
    assert_eq!(at(&app).0, "demo:home");
    let s = session(&app);
    assert!(!s.flag("trainer:demo:hiker_ilse"));
    assert!(s.party.iter().all(|c| !c.is_fainted()));
}

#[test]
fn wild_encounters_happen_in_tall_grass() {
    let save = save_file("grass");
    let mut app = app(&save, false);
    choose(&mut app, |e| *e == Entry::NewAdventure);
    walk(&mut app, Down, 2);
    walk(&mut app, Right, 10);
    walk(&mut app, Up, 4);
    send(&mut app, Command::Interact);
    settle(&mut app);
    {
        let world = app.world_mut();
        let mut s = world.resource_mut::<Session>();
        s.party[0].level = 40;
        s.party[0].current_hp = 999;
    }
    walk(&mut app, Down, 4);
    walk(&mut app, Left, 5);
    walk(&mut app, Up, 5);
    let before = session(&app).wins + session(&app).captures;
    // Pace back and forth between (8, 15) and the grass at (8, 14).
    walk(&mut app, Right, 2);
    assert_eq!(at(&app).1, Point::new(8, 15));
    for _ in 0..60 {
        walk(&mut app, Up, 1);
        walk(&mut app, Down, 1);
        if session(&app).wins + session(&app).captures > before {
            break;
        }
    }
    let s = session(&app);
    assert!(
        s.wins + s.captures > before,
        "no wild encounter in 120 grass steps"
    );
    assert_eq!(s.screen, Screen::Overworld);
}

/// New adventure up to the starter, standing in front of the professor.
fn with_starter(name: &str) -> App {
    let save = save_file(name);
    let mut app = app(&save, false);
    choose(&mut app, |e| *e == Entry::NewAdventure);
    walk(&mut app, Down, 2);
    walk(&mut app, Right, 10);
    walk(&mut app, Up, 4);
    send(&mut app, Command::Interact);
    settle(&mut app);
    assert_eq!(session(&app).party.len(), 1);
    app
}

#[test]
fn title_screen_does_not_bypass_the_adventure() {
    let mut app = with_starter("titlerest");
    choose(&mut app, |e| *e == Entry::ToTitle);
    let menu = &session(&app).menu;
    let rest = menu.iter().find(|e| e.entry == Entry::Rest).unwrap();
    assert!(
        !rest.enabled,
        "resting would heal the adventure team for free"
    );
    let money = session(&app).money;
    choose(&mut app, |e| *e == Entry::StartWild);
    settle_battle(&mut app);
    assert_eq!(session(&app).money, money, "practice battles pay nothing");
}

fn settle_battle(app: &mut App) {
    for _ in 0..500 {
        match session(app).screen {
            Screen::Battle => choose(app, |e| {
                matches!(e, Entry::Move(_) | Entry::Target(_) | Entry::Replace(_))
            }),
            Screen::Result => choose(app, |e| *e == Entry::Continue),
            _ => return,
        }
    }
}

#[test]
fn bag_items_can_be_used_on_the_team_outside_battle() {
    let mut app = with_starter("fieldbag");
    let max = session(&app).party[0].current_hp;
    app.world_mut().resource_mut::<Session>().party[0].current_hp = 3;

    choose(&mut app, |e| *e == Entry::Bag);
    // Capture devices are listed but cannot be used on the team.
    let orb = session(&app)
        .menu
        .iter()
        .find(|e| matches!(&e.entry, Entry::Item(id) if id.name() == "snare_orb"))
        .cloned()
        .unwrap();
    assert!(!orb.enabled);
    choose(
        &mut app,
        |e| matches!(e, Entry::Item(id) if id.name() == "tonic"),
    );
    // While a menu is open the player cannot walk.
    let pos = session(&app).world.as_ref().unwrap().pos;
    send(&mut app, Command::Step(Down));
    assert_eq!(session(&app).world.as_ref().unwrap().pos, pos);

    choose(&mut app, |e| *e == Entry::UseOn(0));
    let s = session(&app);
    assert_eq!(s.party[0].current_hp, (3 + 20).min(max));
    let tonics = s.bag.iter().find(|(id, _)| id.name() == "tonic").unwrap().1;
    assert_eq!(*tonics, 2);
    assert!(s.log.last().unwrap().contains("erholt sich"));

    // Back twice returns to walking.
    send(&mut app, Command::Back);
    send(&mut app, Command::Back);
    assert!(session(&app).can_walk());
}

#[test]
fn team_order_and_box_can_be_managed() {
    let mut app = with_starter("fieldteam");
    {
        let world = app.world_mut();
        let mut s = world.resource_mut::<Session>();
        let mut second = s.party[0].clone();
        second.nickname = Some("Zweiter".into());
        s.party.push(second);
    }
    choose(&mut app, |e| *e == Entry::Team);
    choose(&mut app, |e| *e == Entry::Member(1));
    choose(&mut app, |e| *e == Entry::Lead);
    assert_eq!(session(&app).party[0].nickname.as_deref(), Some("Zweiter"));
    choose(&mut app, |e| *e == Entry::Deposit);
    let s = session(&app);
    assert_eq!((s.party.len(), s.storage.len()), (1, 1));
    assert_eq!(
        s.storage.current_box()[0].nickname.as_deref(),
        Some("Zweiter")
    );
    // The last member cannot be boxed.
    choose(&mut app, |e| *e == Entry::Member(0));
    assert!(
        !session(&app)
            .menu
            .iter()
            .any(|e| e.entry == Entry::Deposit && e.enabled)
    );
    send(&mut app, Command::Back);
    choose(&mut app, |e| *e == Entry::Storage);
    // Switching boxes wraps around and shows the other box's (empty) content.
    choose(&mut app, |e| *e == Entry::SwitchBox(true));
    assert_eq!(session(&app).storage.current, 1);
    assert!(
        !session(&app)
            .menu
            .iter()
            .any(|e| matches!(e.entry, Entry::Withdraw(_)))
    );
    choose(&mut app, |e| *e == Entry::SwitchBox(false));
    assert_eq!(session(&app).storage.current, 0);
    choose(&mut app, |e| *e == Entry::Withdraw(0));
    let s = session(&app);
    assert_eq!((s.party.len(), s.storage.len()), (2, 0));

    // Releasing asks first; backing out keeps the creature.
    send(&mut app, Command::Back);
    choose(&mut app, |e| *e == Entry::Member(1));
    choose(&mut app, |e| *e == Entry::Deposit);
    choose(&mut app, |e| *e == Entry::Storage);
    choose(&mut app, |e| *e == Entry::ReleasePick);
    choose(&mut app, |e| *e == Entry::Release(0));
    send(&mut app, Command::Back);
    send(&mut app, Command::Back);
    assert_eq!(session(&app).storage.len(), 1);
    choose(&mut app, |e| *e == Entry::ReleasePick);
    choose(&mut app, |e| *e == Entry::Release(0));
    choose(&mut app, |e| *e == Entry::ReleaseYes);
    let s = session(&app);
    assert_eq!((s.party.len(), s.storage.len()), (1, 0));
    assert!(
        !s.menu
            .iter()
            .any(|e| e.entry == Entry::ReleasePick && e.enabled)
    );
}

#[test]
fn party_members_can_hold_items() {
    let mut app = with_starter("helditem");
    let item = session(&app)
        .bag
        .keys()
        .next()
        .cloned()
        .expect("starter bag");
    let before = session(&app).bag[&item];
    choose(&mut app, |e| *e == Entry::Team);
    choose(&mut app, |e| *e == Entry::Member(0));
    choose(&mut app, |e| *e == Entry::GiveMenu);
    let wanted = item.clone();
    choose(&mut app, move |e| *e == Entry::Give(wanted.clone()));
    let s = session(&app);
    assert_eq!(s.party[0].held_item.as_ref(), Some(&item));
    assert_eq!(s.bag.get(&item).copied().unwrap_or(0), before - 1);
    choose(&mut app, |e| *e == Entry::TakeHeld);
    let s = session(&app);
    assert_eq!(s.party[0].held_item, None);
    assert_eq!(s.bag[&item], before);
}

#[test]
fn the_market_stall_buys_and_sells() {
    let mut app = with_starter("shop");
    // Out of the lab, one step down, facing the merchant.
    walk(&mut app, Down, 5);
    assert_eq!(at(&app), ("demo:hearthvale".into(), Point::new(14, 6)));
    send(&mut app, Command::Interact);
    assert!(
        session(&app)
            .dialog
            .as_deref()
            .unwrap()
            .contains("Marktstand")
    );
    send(&mut app, Command::Interact);
    assert!(matches!(
        session(&app).field_menu,
        monforge_runtime::session::FieldMenu::Shop(_)
    ));
    let money = session(&app).money;
    let tonics = |app: &App| {
        session(app)
            .bag
            .iter()
            .find(|(id, _)| id.name() == "tonic")
            .map_or(0, |(_, n)| *n)
    };
    let before = tonics(&app);
    let buy = |app: &mut App, n: u16| {
        choose(app, |e| matches!(e, Entry::Buy(id) if id.name() == "tonic"));
        choose(app, |e| *e == Entry::Amount(n));
    };
    buy(&mut app, 1);
    assert_eq!(tonics(&app), before + 1);
    assert_eq!(session(&app).money, money - 300);
    buy(&mut app, 5);
    assert_eq!(tonics(&app), before + 6);
    assert_eq!(session(&app).money, money - 1800);
    // The largest offered amount is what the money allows.
    choose(
        &mut app,
        |e| matches!(e, Entry::Buy(id) if id.name() == "tonic"),
    );
    let most = (money - 1800) / 300;
    assert!(
        session(&app)
            .menu
            .iter()
            .any(|e| e.entry == Entry::Amount(most as u16)),
        "{:?}",
        session(&app).menu
    );
    send(&mut app, Command::Back);
    choose(&mut app, |e| *e == Entry::SellMenu);
    // The quest's key item would not be offered; tonics sell for half.
    choose(
        &mut app,
        |e| matches!(e, Entry::Sell(id) if id.name() == "tonic"),
    );
    choose(&mut app, |e| *e == Entry::Amount(5));
    assert_eq!(session(&app).money, money - 1800 + 750);
    choose(
        &mut app,
        |e| matches!(e, Entry::Sell(id) if id.name() == "tonic"),
    );
    choose(&mut app, |e| *e == Entry::Amount(1));
    assert_eq!(session(&app).money, money - 1800 + 900);
    assert_eq!(tonics(&app), before);
    // Leaving the shop continues the merchant's script.
    send(&mut app, Command::Back);
    send(&mut app, Command::Back);
    assert_eq!(session(&app).dialog.as_deref(), Some("Komm bald wieder!"));
    send(&mut app, Command::Interact);
    assert!(session(&app).can_walk());
}

#[test]
fn language_can_be_switched_on_the_title_screen() {
    let save = save_file("language");
    let mut app = app(&save, false);
    let entry = session(&app)
        .menu
        .iter()
        .find(|e| e.entry == Entry::Language)
        .cloned()
        .expect("language entry");
    assert!(entry.label.ends_with("Deutsch"), "{}", entry.label);
    choose(&mut app, |e| *e == Entry::Language);
    let entry = session(&app)
        .menu
        .iter()
        .find(|e| e.entry == Entry::Language)
        .cloned()
        .unwrap();
    assert!(entry.label.ends_with("English"), "{}", entry.label);

    choose(&mut app, |e| *e == Entry::NewAdventure);
    walk(&mut app, Down, 2);
    walk(&mut app, Right, 5);
    walk(&mut app, Up, 3);
    send(&mut app, Command::Interact);
    let lines = settle(&mut app);
    assert!(lines[0].contains("too dangerous"), "{lines:?}");
    walk(&mut app, Down, 3);
    walk(&mut app, Right, 5);
    walk(&mut app, Up, 4);
    send(&mut app, Command::Interact);
    let lines = settle(&mut app);
    assert!(lines.iter().any(|l| l.contains("Emberkit")), "{lines:?}");
    assert!(
        lines.iter().any(|l| l.contains("joined your team")),
        "{lines:?}"
    );
    assert_eq!(session(&app).map_name(app.world().resource()), "Lab");
    // The runtime's own menus follow the language as well.
    let labels: Vec<String> = session(&app).menu.iter().map(|e| e.label.clone()).collect();
    assert!(labels.contains(&"Talk / Examine".to_string()), "{labels:?}");
    assert!(
        session(&app).prompt.contains("Coins"),
        "{}",
        session(&app).prompt
    );

    // The choice is saved: a fresh start loads the save in English.
    // (Entering the lab already autosaved.)
    let app2 = self::app(&save, true);
    let entry = session(&app2)
        .menu
        .iter()
        .find(|e| e.entry == Entry::Language)
        .cloned()
        .unwrap();
    assert!(entry.label.ends_with("English"), "{}", entry.label);
}

#[test]
fn autostart_begins_a_new_adventure_only_without_a_save() {
    let path = save_file("autostart");
    let config = |load| RuntimeConfig {
        save_path: Some(path.clone()),
        playback_ms: 0,
        seed: 5,
        load_save: load,
        autostart: true,
        ..RuntimeConfig::default()
    };
    let mut first = App::new();
    first.add_plugins((MinimalPlugins, LogicPlugin::new(&config(true))));
    first.update();
    assert_eq!(session(&first).screen, Screen::Overworld);
    assert_eq!(at(&first).0, "demo:home");
    walk(&mut first, Down, 1);
    send(&mut first, Command::Save);
    let moved = at(&first);

    // A second start resumes the save instead of starting over.
    let mut second = App::new();
    second.add_plugins((MinimalPlugins, LogicPlugin::new(&config(true))));
    second.update();
    assert_eq!(at(&second), moved);
}

#[test]
fn evolution_items_work_from_the_bag_and_the_clock_is_saved() {
    use monforge_runtime::content::GameData;
    let mut app = with_starter("evolve");
    {
        let world = app.world_mut();
        let data = world.resource::<GameData>().clone();
        let sprout = monforge_domain::ContentId::new("demo:sproutle").unwrap();
        let shard = monforge_domain::ContentId::new("demo:sun_shard").unwrap();
        let c = monforge_rules::factory::generate(
            &data.profile,
            &data.pack,
            &sprout,
            8,
            &mut monforge_rules::Rng::from_seed(1),
        )
        .unwrap();
        let mut s = world.resource_mut::<Session>();
        s.party.push(c);
        s.bag.insert(shard, 1);
    }
    choose(&mut app, |e| *e == Entry::Bag);
    choose(
        &mut app,
        |e| matches!(e, Entry::Item(id) if id.name() == "sun_shard"),
    );
    // No effect on the starter: the item stays.
    choose(&mut app, |e| *e == Entry::UseOn(0));
    assert!(session(&app).bag.keys().any(|id| id.name() == "sun_shard"));
    choose(&mut app, |e| *e == Entry::UseOn(1));
    let s = session(&app);
    assert_eq!(s.party[1].species.name(), "bloomguard");
    assert!(!s.bag.keys().any(|id| id.name() == "sun_shard"));
    assert!(
        s.log.last().unwrap().contains("Blütenwacht"),
        "{:?}",
        s.log.last()
    );

    // The clock starts at the project's start hour and survives a save.
    app.world_mut().resource_mut::<Session>().clock = monforge_world::GameClock::at_hour(21);
    send(&mut app, Command::Back);
    send(&mut app, Command::Back);
    send(&mut app, Command::Save);
    let resumed = self::app(&save_path_of(&app), true);
    assert_eq!(session(&resumed).clock.hour(), 21);
}

fn save_path_of(app: &App) -> PathBuf {
    app.world()
        .resource::<monforge_runtime::session::SavePath>()
        .0
        .clone()
}

#[test]
fn the_daycare_produces_an_egg_that_hatches() {
    use monforge_runtime::content::GameData;
    let mut app = with_starter("daycare");
    {
        let world = app.world_mut();
        let data = world.resource::<GameData>().clone();
        let kit = monforge_domain::ContentId::new("demo:emberkit").unwrap();
        let mut pair = Vec::new();
        for (seed, gender) in [
            (1, monforge_domain::Gender::Female),
            (2, monforge_domain::Gender::Male),
        ] {
            let mut c = monforge_rules::factory::generate(
                &data.profile,
                &data.pack,
                &kit,
                10,
                &mut monforge_rules::Rng::from_seed(seed),
            )
            .unwrap();
            c.identity.gender = gender;
            pair.push(c);
        }
        let mut s = world.resource_mut::<Session>();
        s.party.extend(pair);
        let w = s.world.as_mut().unwrap();
        w.map = monforge_domain::ContentId::new("demo:hearthvale").unwrap();
        w.pos = Point::new(6, 11);
        w.facing = Up;
    }
    let talk = |app: &mut App| {
        send(app, Command::Interact);
        send(app, Command::Interact);
    };
    talk(&mut app);
    for _ in 0..2 {
        choose(&mut app, |e| *e == Entry::DaycareLeaveMenu);
        choose(&mut app, |e| *e == Entry::DaycareLeave(1));
    }
    assert_eq!(session(&app).daycare.boarders.len(), 2);
    assert_eq!(session(&app).party.len(), 1);
    // Leaving the daycare finishes the keeper's script.
    send(&mut app, Command::Back);
    settle(&mut app);
    assert!(session(&app).can_walk());

    let mut steps = 0;
    while session(&app).daycare.egg.is_none() {
        walk(&mut app, Right, 1);
        walk(&mut app, Left, 1);
        steps += 2;
        assert!(steps < 256 * 40, "no egg after {steps} steps");
    }
    app.world_mut()
        .resource_mut::<Session>()
        .world
        .as_mut()
        .unwrap()
        .facing = Up;
    talk(&mut app);
    choose(&mut app, |e| *e == Entry::DaycareEgg);
    assert_eq!(session(&app).eggs.len(), 1);
    // Taking a boarder back costs the fee.
    let money = session(&app).money;
    choose(&mut app, |e| *e == Entry::DaycareTake(0));
    assert!(session(&app).money < money);
    assert_eq!(session(&app).party.len(), 2);
    send(&mut app, Command::Back);
    settle(&mut app);

    // The starter's ability halves the steps.
    let left = session(&app).eggs[0].steps_left;
    let mut walked = 0;
    while !session(&app).eggs.is_empty() {
        walk(&mut app, Right, 1);
        walk(&mut app, Left, 1);
        walked += 2;
        assert!(walked <= left, "faster hatching: {walked} of {left}");
    }
    let s = session(&app);
    assert_eq!(s.party.len(), 3);
    assert_eq!(s.party[2].species.name(), "emberkit");
    assert_eq!(s.party[2].level, 1);
    assert!(
        s.log.iter().any(|l| l.contains("geschlüpft")),
        "{:?}",
        s.log
    );
}

#[test]
fn script_choices_and_variables_are_remembered() {
    let mut app = with_starter("choice");
    {
        let mut s = app.world_mut().resource_mut::<Session>();
        let w = s.world.as_mut().unwrap();
        w.map = monforge_domain::ContentId::new("demo:hearthvale").unwrap();
        w.pos = Point::new(12, 10);
        w.facing = Right;
    }
    let berries = |app: &App| {
        session(app)
            .bag
            .iter()
            .find(|(id, _)| id.name() == "pith_berry")
            .map_or(0, |(_, n)| *n)
    };
    // Talks until the question, answers, and finishes the conversation.
    let ask = |app: &mut App, answer: u8| -> Vec<String> {
        send(app, Command::Interact);
        let mut lines = Vec::new();
        while session(app).dialog.is_some() {
            lines.push(session(app).dialog.clone().unwrap());
            send(app, Command::Interact);
        }
        assert!(
            session(app).prompt.contains("Markbeeren"),
            "{}",
            session(app).prompt
        );
        // The question cannot be skipped.
        send(app, Command::Back);
        assert!(!session(app).can_walk());
        choose(app, |e| *e == Entry::Answer(answer));
        lines.extend(settle(app));
        lines
    };
    let before = berries(&app);
    let lines = ask(&mut app, 1);
    assert!(lines.iter().any(|l| l.contains("gieße")), "{lines:?}");
    assert_eq!(berries(&app), before);
    for n in 1..=3 {
        ask(&mut app, 0);
        assert_eq!(berries(&app), before + n);
    }
    let lines = ask(&mut app, 0);
    assert!(
        lines.iter().any(|l| l.contains("leer geerntet")),
        "{lines:?}"
    );
    assert_eq!(session(&app).vars["gardener_berries"], 3);

    // The gardener walked a step and back and faces the player again.
    let w = session(&app).world.clone().unwrap();
    let data = app
        .world()
        .resource::<monforge_runtime::content::GameData>()
        .clone();
    let map = data.pack.maps.get(&w.map).unwrap();
    let gardener = map.npc("gardener").unwrap();
    assert_eq!(w.npc_place(gardener), (Point::new(13, 10), Left));

    // Variables survive a save.
    send(&mut app, Command::Save);
    let resumed = self::app(&save_path_of(&app), true);
    assert_eq!(session(&resumed).vars["gardener_berries"], 3);
}

#[test]
fn repels_surfing_and_fishing_work_in_the_field() {
    use monforge_domain::{ContentId, MoveSlot};
    let id = |s: &str| ContentId::new(s).unwrap();
    let mut app = with_starter("surf");
    {
        let world = app.world_mut();
        let mut s = world.resource_mut::<Session>();
        // Next to the route's pond, facing the water.
        let w = s.world.as_mut().unwrap();
        w.enter(id("demo:route1"), Point::new(4, 10));
        w.facing = Left;
        s.bag.insert(id("demo:repel"), 1);
        s.bag.insert(id("demo:old_rod"), 1);
        s.party[0].moves.push(MoveSlot {
            id: id("demo:splash_jet"),
            pp: 25,
            max_pp: 25,
        });
    }
    // Repel from the bag needs no target and counts down per step.
    choose(&mut app, |e| *e == Entry::Bag);
    choose(&mut app, |e| {
        *e == Entry::Item(ContentId::new("demo:repel").unwrap())
    });
    assert_eq!(session(&app).repel_steps, 100);
    assert!(!session(&app).bag.contains_key(&id("demo:repel")));

    // Talking to the water with a surfer starts surfing.
    send(&mut app, Command::Interact);
    let s = session(&app);
    let w = s.world.as_ref().unwrap();
    assert!(w.surfing);
    assert_eq!(w.pos, Point::new(3, 10));
    // The repel (lead level 5) still lets level 5-6 surfers through, so
    // raise the lead's level to keep the walk free of encounters.
    app.world_mut().resource_mut::<Session>().party[0].level = 50;
    walk(&mut app, Left, 1);
    let s = session(&app);
    assert_eq!(s.repel_steps, 99);
    assert_eq!(s.world.as_ref().unwrap().pos, Point::new(2, 10));
    // Back on land surfing ends.
    walk(&mut app, Right, 2);
    let w = session(&app).world.clone().unwrap();
    assert_eq!((w.pos, w.surfing), (Point::new(4, 10), false));

    // Fishing either hooks a creature or nothing bites; rods stay.
    app.world_mut()
        .resource_mut::<Session>()
        .world
        .as_mut()
        .unwrap()
        .facing = Left;
    choose(&mut app, |e| *e == Entry::Bag);
    choose(&mut app, |e| {
        *e == Entry::Item(ContentId::new("demo:old_rod").unwrap())
    });
    let s = session(&app);
    assert!(
        s.bag.contains_key(&id("demo:old_rod")),
        "rods are not used up"
    );
    let last = s.log.last().cloned().unwrap_or_default();
    assert!(
        s.screen == Screen::Battle || last.contains("beißt"),
        "{last}"
    );
    // A hooked creature is fought on the water (ball bonuses).
    if let Some(b) = &s.battle {
        assert!(
            b.settings.contains(&BattleSetting::Water),
            "{:?}",
            b.settings
        );
    }
}

#[test]
fn field_moves_cut_trees_push_boulders_and_bikes_ride() {
    use monforge_domain::{ContentId, MoveSlot};
    use monforge_world::Tile;
    let id = |s: &str| ContentId::new(s).unwrap();
    let mut app = with_starter("fieldmoves");
    {
        let world = app.world_mut();
        let mut s = world.resource_mut::<Session>();
        let w = s.world.as_mut().unwrap();
        w.enter(id("demo:route1"), Point::new(9, 1));
        w.facing = Right;
        s.bag.insert(id("demo:bike"), 1);
        s.party[0].level = 50;
        for m in ["demo:leaf_flick", "demo:pebble_volley"] {
            s.party[0].moves.push(MoveSlot {
                id: id(m),
                pp: 10,
                max_pp: 10,
            });
        }
    }
    let tile = |app: &App, x: i32| {
        let data = app
            .world()
            .resource::<monforge_runtime::content::GameData>();
        let w = session(app).world.as_ref().unwrap();
        let map = monforge_world::MapSource::map(&data.pack, &w.map).unwrap();
        w.tile(map, Point::new(x, 1))
    };
    // Without strength the boulder does not move.
    walk(&mut app, Right, 1);
    assert_eq!(tile(&app, 10), Tile::Boulder);
    // A project may require a flag (badge) for strength.
    app.world_mut()
        .resource_mut::<monforge_runtime::content::GameData>()
        .start
        .as_mut()
        .unwrap()
        .field_flags
        .insert(monforge_domain::FieldMove::Strength, "badge.rock".into());
    send(&mut app, Command::Interact);
    assert!(!session(&app).world.as_ref().unwrap().strength);
    assert!(
        session(&app)
            .log
            .last()
            .is_some_and(|l| l.contains("Erlaubnis")),
        "{:?}",
        session(&app).log
    );
    app.world_mut()
        .resource_mut::<Session>()
        .flags
        .insert("badge.rock".into());
    send(&mut app, Command::Interact);
    assert!(session(&app).world.as_ref().unwrap().strength);
    walk(&mut app, Right, 1);
    assert_eq!(
        (tile(&app, 10), tile(&app, 11)),
        (Tile::Floor, Tile::Boulder)
    );
    // The small tree behind it stops the boulder until it is cut.
    walk(&mut app, Right, 1);
    walk(&mut app, Right, 1);
    assert_eq!(tile(&app, 11), Tile::Boulder);
    assert_eq!(tile(&app, 12), Tile::Cuttable);

    // The bike is used from the bag outdoors.
    choose(&mut app, |e| *e == Entry::Bag);
    choose(&mut app, |e| {
        *e == Entry::Item(ContentId::new("demo:bike").unwrap())
    });
    assert!(session(&app).world.as_ref().unwrap().cycling);
}

#[test]
fn party_members_can_be_nicknamed_and_walking_saves_checkpoints() {
    let mut app = with_starter("nickname");
    choose(&mut app, |e| *e == Entry::Team);
    choose(&mut app, |e| *e == Entry::Member(0));
    choose(&mut app, |e| *e == Entry::Rename);
    for (group, letter) in [(1, 'K'), (5, 'i'), (6, 'r'), (4, 'a')] {
        choose(&mut app, move |e| *e == Entry::LetterGroup(group));
        choose(&mut app, move |e| *e == Entry::Letter(letter));
    }
    choose(&mut app, |e| *e == Entry::Erase);
    assert!(
        session(&app).prompt.contains("Kir_"),
        "{}",
        session(&app).prompt
    );
    choose(&mut app, |e| *e == Entry::LetterGroup(4));
    choose(&mut app, |e| *e == Entry::Letter('a'));
    choose(&mut app, |e| *e == Entry::NameDone);
    assert_eq!(session(&app).party[0].nickname.as_deref(), Some("Kira"));
    // Gen 6 allows twelve characters; the entry starts with the old name.
    choose(&mut app, |e| *e == Entry::Rename);
    assert!(session(&app).prompt.contains("Kira_"));
    for _ in 0..4 {
        choose(&mut app, |e| *e == Entry::Erase);
    }
    for _ in 0..12 {
        choose(&mut app, |e| *e == Entry::LetterGroup(0));
        choose(&mut app, |e| *e == Entry::Letter('A'));
    }
    assert!(
        session(&app)
            .menu
            .iter()
            .all(|e| !matches!(e.entry, Entry::LetterGroup(_)) || !e.enabled)
    );
    choose(&mut app, |e| *e == Entry::NameDone);
    assert_eq!(
        session(&app).party[0].nickname.as_deref().map(str::len),
        Some(12)
    );
    // An empty name restores the species name.
    choose(&mut app, |e| *e == Entry::Rename);
    for _ in 0..12 {
        choose(&mut app, |e| *e == Entry::Erase);
    }
    choose(&mut app, |e| *e == Entry::NameDone);
    assert_eq!(session(&app).party[0].nickname, None);
    send(&mut app, Command::Back);
    send(&mut app, Command::Back);
    send(&mut app, Command::Back);
    assert!(session(&app).can_walk());

    // Walking saves a checkpoint every 64 steps.
    assert!(session(&app).steps_since_save < 64);
    for _ in 0..40 {
        walk(&mut app, Down, 1);
        walk(&mut app, Up, 1);
    }
    assert!(
        session(&app).steps_since_save < 64,
        "{}",
        session(&app).steps_since_save
    );
}

#[test]
fn old_saves_are_rewritten_with_content_aliases() {
    use monforge_domain::ContentId;
    let mut app = with_starter("aliases");
    send(&mut app, Command::Save);
    let path = save_path_of(&app);
    let tonic = ContentId::new("demo:tonic").unwrap();
    let before = session(&app).bag.get(&tonic).copied().unwrap_or(0);
    // A save from an older content version still uses the old ID.
    let mut save = monforge_persistence::load(&path).unwrap();
    save.inventory
        .insert(ContentId::new("demo:potion").unwrap(), 2);
    monforge_persistence::write(&path, &save).unwrap();
    let resumed = self::app(&path, true);
    let bag = &session(&resumed).bag;
    assert_eq!(bag.get(&tonic).copied(), Some(before + 2));
    assert!(!bag.contains_key(&ContentId::new("demo:potion").unwrap()));
}

#[test]
fn save_slots_keep_separate_adventures() {
    let mut app = with_starter("slots");
    let base = save_path_of(&app);
    send(&mut app, Command::Save);
    choose(&mut app, |e| *e == Entry::ToTitle);
    choose(&mut app, |e| *e == Entry::Slots);
    let labels: Vec<String> = session(&app).menu.iter().map(|e| e.label.clone()).collect();
    assert!(labels[0].starts_with("> "), "{labels:?}");
    assert!(labels[1].len() < labels[0].len(), "empty slot: {labels:?}");

    // An empty slot starts without a team; a new adventure is saved there.
    choose(&mut app, |e| *e == Entry::Slot(2));
    assert_eq!(session(&app).slot, 2);
    assert!(session(&app).party.is_empty() && session(&app).world.is_none());
    choose(&mut app, |e| *e == Entry::NewAdventure);
    send(&mut app, Command::Save);
    let second = monforge_persistence::slot_path(&base, 2);
    assert!(
        monforge_persistence::peek(&second)
            .unwrap()
            .party
            .is_empty()
    );
    assert_eq!(
        monforge_persistence::peek(&base).unwrap().party.len(),
        1,
        "slot 1 keeps its team"
    );

    // Switching back restores slot 1, which a restart then continues.
    choose(&mut app, |e| *e == Entry::ToTitle);
    choose(&mut app, |e| *e == Entry::Slots);
    choose(&mut app, |e| *e == Entry::Slot(1));
    assert_eq!(session(&app).party.len(), 1);
    drop(app);
    let resumed = self::app(&base, true);
    assert_eq!(session(&resumed).slot, 1);
    assert_eq!(session(&resumed).party.len(), 1);
}

#[test]
fn scripts_can_wait_and_draw_random_numbers() {
    let mut app = with_starter("fortune");
    {
        let mut s = app.world_mut().resource_mut::<Session>();
        let w = s.world.as_mut().unwrap();
        w.map = monforge_domain::ContentId::new("demo:hearthvale").unwrap();
        w.pos = Point::new(15, 12);
        w.facing = Right;
    }
    send(&mut app, Command::Interact);
    let mut lines = Vec::new();
    for _ in 0..10 {
        // Headless playback ends the wait in the next update.
        if let Some(line) = session(&app).dialog.clone() {
            lines.push(line);
            send(&mut app, Command::Interact);
        } else {
            app.update();
        }
        if session(&app).script.is_none() && session(&app).dialog.is_none() {
            break;
        }
    }
    let fortune = session(&app).vars["fortune"];
    assert!((1..=3).contains(&fortune), "{fortune}");
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(session(&app).can_walk());
}

#[test]
fn a_groomer_raises_the_leads_friendship_once() {
    let mut app = with_starter("groomer");
    let before = session(&app).party[0].friendship;
    let talk = |app: &mut App| {
        {
            let mut s = app.world_mut().resource_mut::<Session>();
            let w = s.world.as_mut().unwrap();
            w.map = monforge_domain::ContentId::new("demo:hearthvale").unwrap();
            w.pos = Point::new(16, 9);
            w.facing = Right;
        }
        send(app, Command::Interact);
        settle(app);
    };
    talk(&mut app);
    assert_eq!(session(&app).party[0].friendship, before + 3);
    talk(&mut app);
    assert_eq!(session(&app).party[0].friendship, before + 3);
}

#[test]
fn a_new_adventure_starts_with_a_clean_slate() {
    let id = |s: &str| ContentId::new(s).unwrap();
    let mut app = with_starter("clean_slate");
    {
        let mut s = app.world_mut().resource_mut::<Session>();
        s.bag_order = vec![id("demo:tonic")];
        s.friendship_steps = 99;
        s.repel_steps = 50;
    }
    assert!(session(&app).register.caught_count() > 0);
    choose(&mut app, |e| *e == Entry::ToTitle);
    choose(&mut app, |e| *e == Entry::NewAdventure);
    let s = session(&app);
    assert!(s.party.is_empty());
    assert_eq!(s.register.caught_count(), 0);
    assert!(s.bag_order.is_empty());
    assert_eq!((s.friendship_steps, s.repel_steps), (0, 0));
}

#[test]
fn the_register_records_seen_and_caught_species() {
    let mut app = with_starter("register");
    let starter = session(&app).party[0].species.clone();
    assert!(session(&app).register.has_caught(&starter));
    {
        let world = app.world_mut();
        let mut s = world.resource_mut::<Session>();
        s.party[0].level = 40;
        s.party[0].current_hp = 999;
    }
    // A wild encounter in the grass south of the lab.
    walk(&mut app, Down, 4);
    walk(&mut app, Left, 5);
    walk(&mut app, Up, 5);
    walk(&mut app, Right, 2);
    for _ in 0..60 {
        send(&mut app, Command::Step(Up));
        if let Some(b) = &session(&app).battle {
            // The battle knows the caught count (critical captures).
            assert_eq!(
                usize::from(b.caught_species),
                session(&app).register.caught_count()
            );
            // Grass encounter: no cave or water bonus applies.
            assert!(!b.settings.contains(&BattleSetting::Water));
            assert!(!b.settings.contains(&BattleSetting::Cave));
        }
        settle(&mut app);
        walk(&mut app, Down, 1);
        if session(&app).register.seen_count() > 1 {
            break;
        }
    }
    let seen = session(&app).register.seen_count();
    assert!(seen > 1, "no wild creature seen");

    // The register menu lists every species and shows the counts.
    choose(&mut app, |e| *e == Entry::Register);
    let s = session(&app);
    assert!(
        s.prompt.contains(&format!("gesehen: {seen}")),
        "{}",
        s.prompt
    );
    let total = s.menu.len() - 1;
    assert!(total >= seen);
    let shown = s.menu.iter().filter(|e| e.enabled).count() - 1;
    assert_eq!(shown, seen, "seen species can be opened");
    assert!(s.menu.iter().any(|e| e.label.contains("???")));
    choose(&mut app, |e| matches!(e, Entry::RegisterSpecies(_)));
    assert!(
        session(&app).prompt.contains("Typ"),
        "{}",
        session(&app).prompt
    );
    send(&mut app, Command::Back);
    assert!(session(&app).prompt.contains("Kreaturenregister"));
    send(&mut app, Command::Back);
    assert!(session(&app).can_walk());

    // The register is saved; an older save without it is filled from
    // the creatures the player owns.
    let save = save_path_of(&app);
    send(&mut app, Command::Save);
    let again = app_with(&save);
    assert_eq!(session(&again).register, session(&app).register);
    {
        let world = app.world_mut();
        let mut s = world.resource_mut::<Session>();
        s.register = Default::default();
    }
    send(&mut app, Command::Save);
    let again = app_with(&save);
    assert!(session(&again).register.has_caught(&starter));
    assert_eq!(session(&again).register.seen_count(), 1);
}

fn app_with(save: &Path) -> App {
    let mut app = app(save, true);
    choose(&mut app, |e| *e == Entry::ContinueAdventure);
    app
}

#[test]
fn items_can_be_thrown_away_but_key_items_stay() {
    let id = |s: &str| ContentId::new(s).unwrap();
    let mut app = with_starter("toss");
    {
        let world = app.world_mut();
        let mut s = world.resource_mut::<Session>();
        s.bag.clear();
        s.bag.insert(id("demo:tonic"), 7);
        s.bag.insert(id("demo:moon_moss"), 1);
    }
    choose(&mut app, |e| *e == Entry::Bag);
    choose(&mut app, |e| *e == Entry::TossMenu);
    let picks: Vec<Entry> = session(&app)
        .menu
        .iter()
        .map(|e| e.entry.clone())
        .filter(|e| matches!(e, Entry::TossPick(_)))
        .collect();
    assert_eq!(
        picks,
        vec![Entry::TossPick(id("demo:tonic"))],
        "key items stay"
    );
    choose(&mut app, |e| *e == Entry::TossPick(id("demo:tonic")));
    choose(&mut app, |e| *e == Entry::Toss(5));
    assert_eq!(session(&app).bag[&id("demo:tonic")], 2);
    assert!(session(&app).log.last().unwrap().contains("weggeworfen"));
    // The rest at once; the item list returns.
    choose(&mut app, |e| *e == Entry::Toss(2));
    assert!(!session(&app).bag.contains_key(&id("demo:tonic")));
    assert!(
        !session(&app)
            .menu
            .iter()
            .any(|e| matches!(e.entry, Entry::TossPick(_)))
    );
    send(&mut app, Command::Back);
    send(&mut app, Command::Back);
    send(&mut app, Command::Back);
    assert!(session(&app).can_walk());
}

#[test]
fn bag_items_can_be_rearranged_and_the_order_is_saved() {
    let id = |s: &str| ContentId::new(s).unwrap();
    let mut app = with_starter("arrange");
    {
        let world = app.world_mut();
        let mut s = world.resource_mut::<Session>();
        s.bag.clear();
        s.bag.insert(id("demo:tonic"), 2);
        s.bag.insert(id("demo:cure_all"), 1);
    }
    let items = |app: &App| -> Vec<ContentId> {
        session(app)
            .menu
            .iter()
            .filter_map(|e| match &e.entry {
                Entry::Item(i) | Entry::ArrangeUp(i) => Some(i.clone()),
                _ => None,
            })
            .collect()
    };
    choose(&mut app, |e| *e == Entry::Bag);
    assert_eq!(items(&app), [id("demo:cure_all"), id("demo:tonic")]);
    choose(&mut app, |e| *e == Entry::ArrangeMenu);
    choose(&mut app, |e| *e == Entry::ArrangeUp(id("demo:tonic")));
    assert_eq!(items(&app), [id("demo:tonic"), id("demo:cure_all")]);
    send(&mut app, Command::Back);
    assert_eq!(items(&app), [id("demo:tonic"), id("demo:cure_all")]);
    send(&mut app, Command::Back);
    let save = save_path_of(&app);
    send(&mut app, Command::Save);
    let again = app_with(&save);
    assert_eq!(
        session(&again).bag_order,
        [id("demo:tonic"), id("demo:cure_all")]
    );
    // Sorting by name follows the shown (localised) labels.
    choose(&mut app, |e| *e == Entry::Bag);
    choose(&mut app, |e| *e == Entry::ArrangeMenu);
    choose(&mut app, |e| *e == Entry::SortByName);
    let sorted = items(&app);
    let mut by_name = sorted.clone();
    by_name.sort_by_key(|i| {
        let d = session(&app)
            .menu
            .iter()
            .find(|e| e.entry == Entry::ArrangeUp(i.clone()));
        d.unwrap().label.to_lowercase()
    });
    assert_eq!(sorted, by_name);
}

#[test]
fn walking_builds_friendship_and_the_step_count_is_saved() {
    let mut app = with_starter("friendship");
    let before = session(&app).party[0].friendship;
    app.world_mut().resource_mut::<Session>().friendship_steps = 126;
    walk(&mut app, Down, 1);
    assert_eq!(session(&app).friendship_steps, 127);
    let save = save_path_of(&app);
    send(&mut app, Command::Save);
    let mut again = app_with(&save);
    assert_eq!(session(&again).friendship_steps, 127);
    // Every 128 steps (Gen 3+) the party gains a point.
    walk(&mut again, Up, 1);
    assert_eq!(session(&again).friendship_steps, 0);
    assert_eq!(session(&again).party[0].friendship, before + 1);
}

#[test]
fn a_worn_off_repel_offers_another_from_generation_five() {
    let id = |s: &str| ContentId::new(s).unwrap();
    let mut app = with_starter("repel_again");
    {
        let world = app.world_mut();
        let mut s = world.resource_mut::<Session>();
        s.bag.insert(id("demo:repel"), 2);
        s.repel_steps = 1;
    }
    send(&mut app, Command::Step(Down));
    let s = session(&app);
    assert_eq!(s.repel_steps, 0);
    assert!(!s.can_walk(), "the question blocks walking");
    assert!(s.prompt.contains("Noch einmal"), "{}", s.prompt);
    choose(&mut app, |e| *e == Entry::Item(id("demo:repel")));
    let s = session(&app);
    assert_eq!(s.repel_steps, 100);
    assert_eq!(s.bag[&id("demo:repel")], 1);
    assert!(s.can_walk());

    // Declining leaves the repel unused.
    app.world_mut().resource_mut::<Session>().repel_steps = 1;
    send(&mut app, Command::Step(Up));
    send(&mut app, Command::Back);
    let s = session(&app);
    assert!(s.can_walk());
    assert_eq!((s.repel_steps, s.bag[&id("demo:repel")]), (0, 1));
}

#[test]
fn an_evolution_can_add_an_extra_creature_for_a_ball() {
    use monforge_runtime::content::GameData;
    let mut app = with_starter("evolve-spawn");
    let id = |s: &str| monforge_domain::ContentId::new(s).unwrap();
    {
        let world = app.world_mut();
        let mut data = world.resource_mut::<GameData>();
        let sprout = data.pack.species.get_mut(&id("demo:sproutle")).unwrap();
        sprout.evolutions[0].spawn = Some(monforge_domain::EvolutionSpawn {
            species: id("demo:pebblin"),
            consumes_item: Some(id("demo:snare_orb")),
        });
        let data = data.clone();
        let c = monforge_rules::factory::generate(
            &data.profile,
            &data.pack,
            &id("demo:sproutle"),
            8,
            &mut monforge_rules::Rng::from_seed(1),
        )
        .unwrap();
        let mut s = world.resource_mut::<Session>();
        s.party.push(c);
        s.bag.insert(id("demo:sun_shard"), 2);
        s.bag.insert(id("demo:snare_orb"), 1);
    }
    choose(&mut app, |e| *e == Entry::Bag);
    choose(
        &mut app,
        |e| matches!(e, Entry::Item(id) if id.name() == "sun_shard"),
    );
    choose(&mut app, |e| *e == Entry::UseOn(1));
    let s = session(&app);
    assert_eq!(s.party.len(), 3);
    assert_eq!(s.party[1].species.name(), "bloomguard");
    let extra = &s.party[2];
    assert_eq!(extra.species.name(), "pebblin");
    assert_eq!(extra.level, 8);
    assert_eq!(extra.ivs, s.party[1].ivs);
    assert_eq!(extra.origin.ball, Some(id("demo:snare_orb")));
    assert_eq!(s.bag.get(&id("demo:snare_orb")).copied().unwrap_or(0), 0);
    assert!(s.log.last().unwrap().contains("Team"), "{:?}", s.log.last());
}

#[test]
fn volume_settings_step_on_the_title_and_are_saved() {
    let save = save_file("volume");
    let mut app = app(&save, false);
    let label = |app: &App, kind: Entry| {
        session(app)
            .menu
            .iter()
            .find(|e| e.entry == kind)
            .map(|e| e.label.clone())
            .expect("volume entry")
    };
    assert_eq!(label(&app, Entry::MusicVolume), "Musik: 100 %");
    choose(&mut app, |e| *e == Entry::MusicVolume);
    choose(&mut app, |e| *e == Entry::MusicVolume);
    choose(&mut app, |e| *e == Entry::EffectsVolume);
    assert_eq!(label(&app, Entry::MusicVolume), "Musik: 50 %");
    assert_eq!(label(&app, Entry::EffectsVolume), "Effekte: 75 %");
    let s = session(&app);
    assert_eq!(
        s.menu_focus.map(|i| s.menu[i].entry.clone()),
        Some(Entry::EffectsVolume),
        "the cursor stays on the volume entry"
    );
    // Settings are stored with progress.
    choose(&mut app, |e| *e == Entry::NewAdventure);
    send(&mut app, Command::Save);
    let resumed = self::app(&save, true);
    let s = session(&resumed);
    assert_eq!(s.settings.music_volume, 50);
    assert_eq!(s.settings.effects_volume, 75);
}

#[test]
fn boxes_can_be_renamed_and_keep_their_names() {
    let mut app = with_starter("boxname");
    choose(&mut app, |e| *e == Entry::Team);
    choose(&mut app, |e| *e == Entry::Storage);
    assert!(
        session(&app).prompt.starts_with("Box 1 "),
        "{}",
        session(&app).prompt
    );
    choose(&mut app, |e| *e == Entry::RenameBox);
    for letter in ['B', 'E', 'R', 'G'] {
        // Letter groups: "ABCDEFG", "HIJKLMN", "OPQRSTU", …
        let group = ["ABCDEFG", "HIJKLMN", "OPQRSTU"]
            .iter()
            .position(|g| g.contains(letter))
            .unwrap() as u8;
        choose(&mut app, |e| *e == Entry::LetterGroup(group));
        choose(&mut app, |e| *e == Entry::Letter(letter));
    }
    choose(&mut app, |e| *e == Entry::NameDone);
    let s = session(&app);
    assert_eq!(s.storage.name(0), Some("BERG"));
    assert!(s.prompt.starts_with("BERG "), "{}", s.prompt);
    assert_eq!(s.field_menu, monforge_runtime::session::FieldMenu::Storage);
    send(&mut app, Command::Save);
    let resumed = self::app(&save_path_of(&app), true);
    assert_eq!(session(&resumed).storage.name(0), Some("BERG"));
    assert_eq!(session(&resumed).storage.name(1), None);
}

#[test]
fn move_discs_ask_which_move_to_forget_when_full() {
    let mut app = with_starter("disc");
    let id = |s: &str| ContentId::new(s).unwrap();
    {
        let world = app.world_mut();
        let mut s = world.resource_mut::<Session>();
        let starter = &mut s.party[0];
        starter.species = id("demo:emberkit");
        starter.moves.retain(|m| m.id != id("demo:tremor"));
        let filler = starter.moves[0].clone();
        while starter.moves.len() < 4 {
            starter.moves.push(filler.clone());
        }
        s.bag.insert(id("demo:tremor_disc"), 1);
    }
    choose(&mut app, |e| *e == Entry::Bag);
    choose(
        &mut app,
        |e| matches!(e, Entry::Item(id) if id.name() == "tremor_disc"),
    );
    choose(&mut app, |e| *e == Entry::UseOn(0));
    // Four moves known: the menu asks which one to replace.
    assert!(
        session(&app)
            .menu
            .iter()
            .any(|e| e.entry == Entry::Forget(3))
    );
    choose(&mut app, |e| *e == Entry::Forget(1));
    let s = session(&app);
    assert_eq!(s.party[0].moves[1].id, id("demo:tremor"));
    // Gen 6 profile: discs are not used up.
    assert_eq!(s.bag.get(&id("demo:tremor_disc")).copied(), Some(1));
    assert!(
        s.log.last().unwrap().contains("Erdbeben gelernt"),
        "{:?}",
        s.log.last()
    );
}

#[test]
fn the_mentor_teaches_tutor_moves_for_money_and_reminds_for_a_berry() {
    let id = |s: &str| ContentId::new(s).unwrap();
    let mut app = with_starter("mentor");
    {
        let mut s = app.world_mut().resource_mut::<Session>();
        let starter = &mut s.party[0];
        starter.species = id("demo:emberkit");
        starter.level = 10;
        let filler = starter.moves[0].clone();
        starter.moves = vec![filler.clone(); 4];
        s.money = 1500;
        let w = s.world.as_mut().unwrap();
        w.map = id("demo:hearthvale");
        w.pos = Point::new(3, 12);
        w.facing = Left;
    }
    let talk = |app: &mut App, answer: u8| {
        send(app, Command::Interact);
        while session(app).dialog.is_some() {
            send(app, Command::Interact);
        }
        choose(app, |e| *e == Entry::Answer(answer));
    };
    talk(&mut app, 0);
    choose(&mut app, |e| *e == Entry::TutorMember(0));
    choose(&mut app, |e| *e == Entry::TutorMove(id("demo:cheer")));
    // Four moves known: pick the one to forget; paying happens afterwards.
    assert_eq!(session(&app).money, 1500);
    choose(&mut app, |e| *e == Entry::Forget(2));
    let s = session(&app);
    assert_eq!(s.party[0].moves[2].id, id("demo:cheer"));
    assert_eq!(s.money, 500);
    // Nothing left to teach, and no money for more anyway.
    assert!(
        !s.menu
            .iter()
            .any(|e| matches!(e.entry, Entry::TutorMove(_)))
    );
    send(&mut app, Command::Back);
    send(&mut app, Command::Back);
    settle(&mut app);
    assert!(session(&app).can_walk());

    // The reminder offers forgotten level-up moves for one berry each.
    {
        let mut s = app.world_mut().resource_mut::<Session>();
        let cheer = s.party[0].moves[2].clone();
        s.party[0].moves = vec![cheer];
        s.bag.insert(id("demo:pith_berry"), 1);
    }
    talk(&mut app, 1);
    choose(&mut app, |e| *e == Entry::TutorMember(0));
    let offered: Vec<String> = session(&app)
        .menu
        .iter()
        .filter_map(|e| match &e.entry {
            Entry::TutorMove(m) => Some(m.name().to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(
        offered,
        ["bump", "glare_down", "cinder_snap", "quick_dash"],
        "level 10 emberkit"
    );
    choose(&mut app, |e| *e == Entry::TutorMove(id("demo:cinder_snap")));
    let s = session(&app);
    assert_eq!(s.party[0].moves.len(), 2);
    assert_eq!(s.party[0].moves[1].id, id("demo:cinder_snap"));
    assert!(!s.bag.contains_key(&id("demo:pith_berry")));
    // Without another berry the remaining moves cannot be chosen.
    assert!(
        s.menu
            .iter()
            .filter(|e| matches!(e.entry, Entry::TutorMove(_)))
            .all(|e| !e.enabled)
    );
}

#[test]
fn changing_the_box_saves_the_game_in_early_editions() {
    use monforge_runtime::content::GameData;
    let mut app = with_starter("boxsave");
    let file = save_path_of(&app);
    for (edition, saves) in [
        (monforge_rules::Edition::XY, false),
        (monforge_rules::Edition::GoldSilver, true),
    ] {
        let _ = std::fs::remove_file(&file);
        app.world_mut().resource_mut::<GameData>().profile = monforge_rules::RuleProfile::new(
            edition,
            monforge_rules::Compatibility::EditionAccurate,
        );
        choose(&mut app, |e| *e == Entry::Team);
        choose(&mut app, |e| *e == Entry::Storage);
        choose(&mut app, |e| *e == Entry::SwitchBox(true));
        assert_eq!(file.exists(), saves, "{edition:?}");
        send(&mut app, Command::Back);
        send(&mut app, Command::Back);
    }
}

#[test]
fn save_slots_can_be_copied_and_deleted() {
    let mut app = with_starter("slotcopy");
    let base = save_path_of(&app);
    let second = monforge_persistence::slot_path(&base, 2);
    let _ = monforge_persistence::delete(&second);
    choose(&mut app, |e| *e == Entry::ToTitle);
    choose(&mut app, |e| *e == Entry::Slots);
    // Nothing to delete yet: only the active slot is used.
    assert!(
        !session(&app)
            .menu
            .iter()
            .any(|e| e.entry == Entry::SlotDeleteMenu && e.enabled)
    );
    choose(&mut app, |e| *e == Entry::SlotCopyMenu);
    // The active slot is not a target.
    assert!(
        !session(&app)
            .menu
            .iter()
            .any(|e| e.entry == Entry::SlotCopy(1))
    );
    choose(&mut app, |e| *e == Entry::SlotCopy(2));
    assert_eq!(monforge_persistence::peek(&second).unwrap().party.len(), 1);
    // Copying over a used slot asks first; "no" keeps it.
    choose(&mut app, |e| *e == Entry::SlotCopyMenu);
    choose(&mut app, |e| *e == Entry::SlotCopy(2));
    assert!(
        session(&app)
            .menu
            .iter()
            .any(|e| e.entry == Entry::SlotCopyYes(2))
    );
    choose(&mut app, |e| *e == Entry::Slots);
    // Deleting asks for confirmation, then removes the slot.
    choose(&mut app, |e| *e == Entry::SlotDeleteMenu);
    assert!(
        !session(&app)
            .menu
            .iter()
            .any(|e| e.entry == Entry::SlotDelete(3) && e.enabled)
    );
    choose(&mut app, |e| *e == Entry::SlotDelete(2));
    choose(&mut app, |e| *e == Entry::SlotDeleteYes(2));
    assert!(!second.exists());
    assert!(base.exists(), "the active slot stays");
    assert_eq!(session(&app).party.len(), 1);
}

#[test]
fn flying_returns_to_visited_places_and_they_are_saved() {
    let id = |s: &str| ContentId::new(s).unwrap();
    let mut app = with_starter("fly");
    let place = |app: &mut App, map: &str, at: Point| {
        let mut s = app.world_mut().resource_mut::<Session>();
        let w = s.world.as_mut().unwrap();
        w.map = id(map);
        w.pos = at;
    };
    // No fly move yet: the entry stays disabled.
    let fly_enabled = |app: &App| {
        session(app)
            .menu
            .iter()
            .any(|e| e.entry == Entry::FlyMenu && e.enabled)
    };
    place(&mut app, "demo:hearthvale", Point::new(8, 6));
    walk(&mut app, Up, 1);
    assert!(session(&app).visited.contains(&id("demo:hearthvale")));
    place(&mut app, "demo:route1", Point::new(12, 14));
    walk(&mut app, Down, 1);
    assert!(!fly_enabled(&app));
    {
        let mut s = app.world_mut().resource_mut::<Session>();
        let filler = s.party[0].moves[0].clone();
        s.party[0].moves[0] = monforge_domain::MoveSlot {
            id: id("demo:gale_glide"),
            ..filler
        };
    }
    // Reopening the menu refreshes it.
    choose(&mut app, |e| *e == Entry::Team);
    send(&mut app, Command::Back);
    assert!(fly_enabled(&app), "{:?}", session(&app).menu);
    choose(&mut app, |e| *e == Entry::FlyMenu);
    // The current map is listed but cannot be chosen.
    assert!(
        session(&app)
            .menu
            .iter()
            .any(|e| e.entry == Entry::FlyTo(id("demo:route1")) && !e.enabled)
    );
    choose(&mut app, |e| *e == Entry::FlyTo(id("demo:hearthvale")));
    assert_eq!(at(&app), ("demo:hearthvale".to_string(), Point::new(8, 5)));
    assert!(session(&app).can_walk());

    // Destinations survive a save and reload.
    send(&mut app, Command::Save);
    let save = save_path_of(&app);
    drop(app);
    let resumed = self::app(&save, true);
    assert_eq!(session(&resumed).visited.len(), 2);
}

#[test]
fn healing_sets_the_return_point_for_teleport_and_black_outs() {
    let id = |s: &str| ContentId::new(s).unwrap();
    let mut app = with_starter("teleport");
    let place = |app: &mut App, map: &str, at: Point, facing: Direction| {
        let mut s = app.world_mut().resource_mut::<Session>();
        let w = s.world.as_mut().unwrap();
        w.map = id(map);
        w.pos = at;
        w.facing = facing;
    };
    // Mother heals the team at home: that becomes the return point.
    place(&mut app, "demo:home", Point::new(5, 3), Up);
    send(&mut app, Command::Interact);
    settle(&mut app);
    assert_eq!(
        session(&app).respawn,
        Some((id("demo:home"), Point::new(5, 3)))
    );
    place(&mut app, "demo:route1", Point::new(12, 15), Down);
    choose(&mut app, |e| *e == Entry::Team);
    send(&mut app, Command::Back);
    let teleport = |app: &App| {
        session(app)
            .menu
            .iter()
            .any(|e| e.entry == Entry::Teleport && e.enabled)
    };
    assert!(!teleport(&app), "no teleport move yet");
    {
        let mut s = app.world_mut().resource_mut::<Session>();
        let slot = s.party[0].moves[0].clone();
        s.party[0].moves[0] = monforge_domain::MoveSlot {
            id: id("demo:flit_back"),
            ..slot
        };
    }
    choose(&mut app, |e| *e == Entry::Team);
    send(&mut app, Command::Back);
    choose(&mut app, |e| *e == Entry::Teleport);
    assert_eq!(at(&app), ("demo:home".to_string(), Point::new(5, 3)));
    // Indoors it cannot be used.
    assert!(!teleport(&app));
    // The return point is saved.
    send(&mut app, Command::Save);
    let save = save_path_of(&app);
    drop(app);
    let resumed = self::app(&save, true);
    assert_eq!(
        session(&resumed).respawn,
        Some((id("demo:home"), Point::new(5, 3)))
    );
}

#[test]
fn flash_lights_a_dark_map() {
    use monforge_runtime::content::GameData;
    let id = |s: &str| ContentId::new(s).unwrap();
    let mut app = with_starter("flash");
    {
        let world = app.world_mut();
        let mut data = world.resource_mut::<GameData>();
        data.profile = monforge_rules::RuleProfile::new(
            monforge_rules::Edition::Platinum,
            monforge_rules::Compatibility::EditionAccurate,
        );
        data.pack.maps.get_mut(&id("demo:lab")).unwrap().dark = true;
        data.pack.moves.get_mut(&id("demo:bump")).unwrap().field =
            Some(monforge_domain::FieldMove::Flash);
    }
    let flash = |app: &App| {
        session(app)
            .menu
            .iter()
            .any(|e| e.entry == Entry::Flash && e.enabled)
    };
    {
        let mut s = app.world_mut().resource_mut::<Session>();
        s.party[0].moves.retain(|m| m.id != id("demo:bump"));
    }
    choose(&mut app, |e| *e == Entry::Team);
    send(&mut app, Command::Back);
    assert_eq!(at(&app).0, "demo:lab");
    assert!(!flash(&app), "nobody knows flash");
    {
        let mut s = app.world_mut().resource_mut::<Session>();
        let slot = s.party[0].moves[0].clone();
        s.party[0].moves[0] = monforge_domain::MoveSlot {
            id: id("demo:bump"),
            ..slot
        };
    }
    choose(&mut app, |e| *e == Entry::Team);
    send(&mut app, Command::Back);
    choose(&mut app, |e| *e == Entry::Flash);
    let s = session(&app);
    assert!(s.world.as_ref().unwrap().lit);
    assert!(!flash(&app), "already lit");
}
