//! Headless runtime tests: the full session logic (menus, battles,
//! autosave, suspend/resume) runs without window, GPU or audio device.

use bevy::prelude::*;
use bevy::window::AppLifecycle;
use monforge_battle::Position;
use monforge_runtime::session::{Command, Entry, Screen, Session, Submenu};
use monforge_runtime::{LogicPlugin, RuntimeConfig};
use std::path::{Path, PathBuf};

fn save_file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("monforge-runtime-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("slot1.sav")
}

fn app(save: &Path, load: bool, seed: u64) -> App {
    let config = RuntimeConfig {
        save_path: Some(save.to_path_buf()),
        playback_ms: 0,
        seed,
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

fn choose(app: &mut App, entry: impl Fn(&Entry) -> bool) {
    let i = session(app)
        .menu
        .iter()
        .position(|e| e.enabled && entry(&e.entry))
        .unwrap_or_else(|| panic!("menu entry missing: {:?}", session(app).menu));
    app.world_mut().write_message(Command::Choose(i));
    app.update();
}

/// Makes one battle choice: a move (and its target if asked), or a
/// replacement after a faint.
fn act(app: &mut App) {
    choose(app, |e| {
        matches!(
            e,
            Entry::Move(_) | Entry::Target(_) | Entry::Replace(_) | Entry::Struggle
        )
    });
}

/// Acts until the battle is over.
fn fight(app: &mut App, max_steps: usize) {
    for _ in 0..max_steps {
        if session(app).screen != Screen::Battle {
            return;
        }
        act(app);
    }
}

/// Chooses a move for the acting creature, picking a target if asked.
fn attack(app: &mut App) {
    choose(app, |e| matches!(e, Entry::Move(_)));
    if session(app).submenu == Submenu::Target(0)
        || matches!(session(app).submenu, Submenu::Target(_))
    {
        choose(app, |e| matches!(e, Entry::Target(_)));
    }
    if matches!(session(app).submenu, Submenu::Pivot(..)) {
        choose(app, |e| matches!(e, Entry::PivotTo(_)));
    }
}

#[test]
fn wild_battle_runs_to_completion_and_autosaves() {
    let save = save_file("wild");
    let mut app = app(&save, false, 1);
    assert_eq!(session(&app).screen, Screen::Title);
    choose(&mut app, |e| *e == Entry::StartWild);
    assert_eq!(session(&app).screen, Screen::Battle);
    assert!(!session(&app).field.is_empty());
    fight(&mut app, 400);
    assert_eq!(session(&app).screen, Screen::Result);
    assert!(save.exists(), "autosave missing");
    choose(&mut app, |e| *e == Entry::Continue);
    assert_eq!(session(&app).screen, Screen::Title);

    let loaded = monforge_persistence::load(&save).unwrap();
    assert_eq!(loaded.party.len(), session(&app).party.len());
    assert!(loaded.active_battle.is_none());
}

#[test]
fn double_battle_uses_two_player_choices_per_turn() {
    let save = save_file("double");
    let mut app = app(&save, false, 7);
    choose(&mut app, |e| *e == Entry::StartDouble);
    let s = session(&app);
    let battle = s.battle.as_ref().unwrap();
    assert_eq!(battle.live_slots(0).len(), 2);
    let first = s.acting_position().unwrap();
    // A single-target move asks for one of the two opponents or the ally.
    choose(&mut app, |e| *e == Entry::Move(0));
    assert_eq!(session(&app).submenu, Submenu::Target(0));
    let targets: Vec<Position> = session(&app)
        .menu
        .iter()
        .filter_map(|e| match e.entry {
            Entry::Target(t) => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(
        targets,
        vec![
            Position::new(1, 0),
            Position::new(1, 1),
            Position::new(0, 1)
        ]
    );
    choose(&mut app, |e| *e == Entry::Target(Position::new(1, 1)));
    // The first choice is stored; the second creature is asked next.
    let s = session(&app);
    assert_eq!(s.battle.as_ref().unwrap().turn, 0);
    assert_ne!(s.acting_position(), Some(first));
    assert_eq!(
        s.pending[0].1,
        monforge_battle::Action::Move {
            slot: 0,
            target: Some(Position::new(1, 1)),
            switch_to: None,
        }
    );
    attack(&mut app);
    assert_eq!(session(&app).battle.as_ref().unwrap().turn, 1);
    fight(&mut app, 800);
    assert_eq!(session(&app).screen, Screen::Result);
}

#[test]
fn triple_battle_offers_only_reachable_targets_and_three_choices() {
    use monforge_battle::{Action, Battle, BattleFormat, BattleKind};
    let save = save_file("triple");
    let mut app = app(&save, false, 11);
    choose(&mut app, |e| *e == Entry::StartDouble);
    let data = app.world().resource::<monforge_runtime::GameData>().clone();
    {
        let world = app.world_mut();
        let mut session = world.resource_mut::<Session>();
        let b = session.battle.as_ref().unwrap();
        let three = |side: usize| {
            let mut v: Vec<_> = b.sides[side]
                .party
                .iter()
                .map(|c| c.creature.clone())
                .collect();
            while v.len() < 3 {
                v.push(v[0].clone());
            }
            v
        };
        let (mine, foes) = (three(0), three(1));
        let (triple, _) = Battle::with_format(
            data.profile.clone(),
            &data.pack,
            BattleKind::Trainer,
            BattleFormat::Triple,
            [("A".into(), mine), ("B".into(), foes)],
            11,
        )
        .unwrap();
        session.battle = Some(triple);
        session.pending.clear();
    }
    let s = session(&app);
    let b = s.battle.as_ref().unwrap();
    assert_eq!(b.live_slots(0).len(), 3);
    let first = s.acting_position().unwrap();
    // The engine's reachable targets for an edge slot: two opponents and
    // the neighbouring ally, never the far opponent.
    let expected: Vec<Position> = [0u8, 1]
        .into_iter()
        .flat_map(|side| (0u8..3).map(move |slot| Position::new(side, slot)))
        .filter(|t| {
            *t != first
                && b.validate(
                    &data.pack,
                    first,
                    &Action::Move {
                        slot: 0,
                        target: Some(*t),
                        switch_to: None,
                    },
                )
                .is_ok()
        })
        .collect();
    assert_eq!(expected.len(), 3, "{expected:?}");
    choose(&mut app, |e| *e == Entry::Move(0));
    let mut offered: Vec<Position> = session(&app)
        .menu
        .iter()
        .filter_map(|e| match e.entry {
            Entry::Target(t) => Some(t),
            _ => None,
        })
        .collect();
    offered.sort_by_key(|p| (p.side, p.slot));
    assert_eq!(offered, expected);
    choose(&mut app, |e| matches!(e, Entry::Target(_)));
    attack(&mut app);
    assert_eq!(session(&app).battle.as_ref().unwrap().turn, 0);
    attack(&mut app);
    assert_eq!(session(&app).battle.as_ref().unwrap().turn, 1);
    fight(&mut app, 1500);
    let s = session(&app);
    assert_eq!(
        s.screen,
        Screen::Result,
        "turn {:?}, menu {:?}, log {:?}",
        s.battle.as_ref().map(|b| b.turn),
        s.menu,
        &s.log[s.log.len().saturating_sub(12)..]
    );
}

#[test]
fn bag_items_are_spent_and_persisted() {
    let save = save_file("items");
    let mut app = app(&save, false, 3);
    choose(&mut app, |e| *e == Entry::StartWild);
    let orbs_before = session(&app)
        .bag
        .iter()
        .find(|(id, _)| id.name() == "snare_orb")
        .map(|(_, n)| *n)
        .unwrap();
    choose(&mut app, |e| *e == Entry::Bag);
    choose(
        &mut app,
        |e| matches!(e, Entry::Item(id) if id.name() == "snare_orb"),
    );
    fight(&mut app, 400);
    assert_eq!(session(&app).screen, Screen::Result);
    let orbs_after = session(&app)
        .bag
        .iter()
        .find(|(id, _)| id.name() == "snare_orb")
        .map_or(0, |(_, n)| *n);
    assert_eq!(orbs_after, orbs_before - 1);
    // A caught creature remembers the ball it was caught with.
    let s = session(&app);
    if s.captures > 0 {
        let caught = s
            .party
            .iter()
            .chain(s.storage.boxes.iter().flatten())
            .find(|c| c.origin.ball.is_some())
            .expect("the caught creature");
        assert_eq!(caught.origin.ball.as_ref().unwrap().name(), "snare_orb");
    }
    let loaded = monforge_persistence::load(&save).unwrap();
    assert_eq!(
        loaded
            .inventory
            .iter()
            .find(|(id, _)| id.name() == "snare_orb")
            .map_or(0, |(_, n)| *n),
        orbs_after
    );
}

#[test]
fn suspend_saves_running_battle_and_resume_continues_it() {
    let save = save_file("suspend");
    let mut app = app(&save, false, 11);
    choose(&mut app, |e| *e == Entry::StartDouble);
    attack(&mut app);
    attack(&mut app);
    let battle = session(&app).battle.clone().unwrap();
    assert!(!battle.is_over());

    // The OS sends the app to the background.
    app.world_mut().write_message(AppLifecycle::WillSuspend);
    app.update();
    let saved = monforge_persistence::load(&save).unwrap();
    assert_eq!(saved.active_battle.as_ref(), Some(&battle));

    // A fresh process (e.g. after the OS killed the app) resumes exactly.
    let mut resumed = self::app(&save, true, 999);
    assert_eq!(
        session(&resumed).menu.first().map(|e| e.entry.clone()),
        Some(Entry::Resume)
    );
    choose(&mut resumed, |e| *e == Entry::Resume);
    let s = session(&resumed);
    assert_eq!(s.screen, Screen::Battle);
    assert_eq!(s.battle.as_ref(), Some(&battle));
    assert_eq!(s.field.len(), battle.positions().len());
    fight(&mut resumed, 800);
    assert_eq!(session(&resumed).screen, Screen::Result);
}

#[test]
fn player_switches_and_chooses_replacements() {
    let save = save_file("switch");
    let mut app = app(&save, false, 21);
    choose(&mut app, |e| *e == Entry::StartWild);
    let active = session(&app).battle.as_ref().unwrap().side(0).active[0];
    choose(&mut app, |e| *e == Entry::Team);
    assert_eq!(session(&app).submenu, Submenu::Team);
    // Back returns to the main menu without using the turn.
    app.world_mut().write_message(Command::Back);
    app.update();
    assert_eq!(session(&app).submenu, Submenu::Main);
    choose(&mut app, |e| *e == Entry::Team);
    choose(&mut app, |e| matches!(e, Entry::Switch(_)));
    let battle = session(&app).battle.as_ref().unwrap();
    assert_eq!(battle.turn, 1);
    assert_ne!(battle.side(0).active[0], active);

    // Leave the active creature at 1 HP until it faints; the player
    // must then pick the replacement.
    let mut replaced = false;
    for _ in 0..100 {
        if session(&app).screen != Screen::Battle {
            break;
        }
        if session(&app).submenu == Submenu::Replace {
            let s = session(&app);
            let b = s.battle.as_ref().unwrap();
            assert!(b.needs_replacement(0));
            let options: Vec<_> = s.menu.iter().map(|e| e.entry.clone()).collect();
            let expected: Vec<_> = b
                .side(0)
                .reserves()
                .into_iter()
                .map(|i| Entry::Replace(i as u8))
                .collect();
            assert_eq!(options, expected);
            let Entry::Replace(pick) = options.last().cloned().unwrap() else {
                unreachable!()
            };
            choose(&mut app, |e| *e == Entry::Replace(pick));
            let b = session(&app).battle.as_ref().unwrap();
            assert!(!b.needs_replacement(0));
            assert_eq!(b.side(0).active[0], usize::from(pick));
            replaced = true;
            break;
        }
        {
            let world = app.world_mut();
            let mut session = world.resource_mut::<Session>();
            let b = session.battle.as_mut().unwrap();
            let i = b.sides[0].active[0];
            b.sides[0].party[i].creature.current_hp = 1;
            // Keep the wild creature at full HP so it cannot lose first.
            let foe = &mut b.sides[1].party[0];
            foe.creature.current_hp = foe.max_hp();
        }
        act(&mut app);
    }
    assert!(
        replaced,
        "no replacement was requested: {:?} {:?}",
        session(&app).screen,
        session(&app).log
    );
}

#[test]
fn pivot_moves_ask_who_comes_in() {
    let save = save_file("pivot");
    let mut app = app(&save, false, 5);
    choose(&mut app, |e| *e == Entry::StartWild);
    {
        let world = app.world_mut();
        let mut session = world.resource_mut::<Session>();
        let b = session.battle.as_mut().unwrap();
        let i = b.sides[0].active[0];
        let m = &mut b.sides[0].party[i].creature.moves[0];
        m.id = monforge_domain::ContentId::new("demo:flit_back").unwrap();
        m.pp = 20;
        m.max_pp = 20;
        // The wild creature survives the hit, so the battle goes on.
        let foe = &mut b.sides[1].party[0];
        foe.creature.current_hp = foe.max_hp();
    }
    let reserves = session(&app).battle.as_ref().unwrap().side(0).reserves();
    assert!(reserves.len() > 1, "{reserves:?}");
    choose(&mut app, |e| *e == Entry::Move(0));
    assert_eq!(session(&app).submenu, Submenu::Pivot(0, None));
    let options: Vec<_> = session(&app).menu.iter().map(|e| e.entry.clone()).collect();
    let mut expected: Vec<_> = reserves.iter().map(|&i| Entry::PivotTo(i as u8)).collect();
    expected.push(Entry::Back);
    assert_eq!(options, expected);
    let pick = *reserves.last().unwrap() as u8;
    choose(&mut app, |e| *e == Entry::PivotTo(pick));
    let b = session(&app).battle.as_ref().unwrap();
    assert_eq!(b.turn, 1);
    assert_eq!(
        b.side(0).active[0],
        usize::from(pick),
        "{:?}",
        session(&app).log
    );
}

#[test]
fn charged_moves_strike_on_the_next_turn_without_a_menu() {
    let save = save_file("charge");
    let mut app = app(&save, false, 5);
    choose(&mut app, |e| *e == Entry::StartWild);
    {
        let world = app.world_mut();
        let mut session = world.resource_mut::<Session>();
        let b = session.battle.as_mut().unwrap();
        let i = b.sides[0].active[0];
        let m = &mut b.sides[0].party[i].creature.moves[0];
        m.id = monforge_domain::ContentId::new("demo:sun_lance").unwrap();
        m.pp = 10;
        m.max_pp = 10;
        b.weather = None;
        let foe = &mut b.sides[1].party[0];
        foe.creature.current_hp = foe.max_hp();
    }
    choose(&mut app, |e| *e == Entry::Move(0));
    // The charge turn and the strike both played from one choice.
    let s = session(&app);
    let b = s.battle.as_ref();
    let turn = b.map_or(2, |b| b.turn);
    assert!(turn >= 2, "{:?}", s.log);
    assert!(
        s.log
            .iter()
            .any(|l| l.contains("Sonnenlanze") || l.contains("Sun Lance")),
        "{:?}",
        s.log
    );
    if let Some(b) = b {
        assert_eq!(b.side(0).party[b.side(0).active[0]].creature.moves[0].pp, 9);
    }
}

#[test]
fn a_creature_without_pp_can_struggle() {
    let save = save_file("struggle");
    let mut app = app(&save, false, 5);
    choose(&mut app, |e| *e == Entry::StartWild);
    {
        let world = app.world_mut();
        let mut session = world.resource_mut::<Session>();
        let b = session.battle.as_mut().unwrap();
        let i = b.sides[0].active[0];
        for m in &mut b.sides[0].party[i].creature.moves {
            m.pp = 0;
        }
        let foe = &mut b.sides[1].party[0];
        foe.creature.current_hp = foe.max_hp();
    }
    // Rebuild the menu for the changed creature.
    choose(&mut app, |e| matches!(e, Entry::Bag | Entry::Team));
    app.world_mut().write_message(Command::Back);
    app.update();
    let menu = &session(&app).menu;
    assert!(
        menu.iter()
            .all(|e| !matches!(e.entry, Entry::Move(_)) || !e.enabled)
    );
    choose(&mut app, |e| *e == Entry::Struggle);
    let s = session(&app);
    assert!(s.battle.as_ref().is_none_or(|b| b.turn == 1), "{:?}", s.log);
}

#[test]
fn rest_heals_the_team() {
    let save = save_file("rest");
    let mut app = app(&save, false, 5);
    choose(&mut app, |e| *e == Entry::StartWild);
    fight(&mut app, 400);
    choose(&mut app, |e| *e == Entry::Continue);
    choose(&mut app, |e| *e == Entry::Rest);
    let data = app.world().resource::<monforge_runtime::GameData>().clone();
    for c in &session(&app).party {
        let stats =
            monforge_rules::evolution::creature_stats(&data.profile, &data.pack, c).unwrap();
        assert_eq!(c.current_hp, stats.hp);
        assert!(c.moves.iter().all(|m| m.pp == m.max_pp));
    }
}

#[test]
fn a_fifth_move_asks_which_one_to_forget() {
    let save = save_file("forget");
    let mut app = app(&save, false, 1);
    choose(&mut app, |e| *e == Entry::StartWild);
    fight(&mut app, 400);
    assert_eq!(session(&app).screen, Screen::Result);
    // The same move pending twice for a member with four moves.
    let new_move = monforge_domain::ContentId::new("demo:sun_lance").unwrap();
    {
        let mut s = app.world_mut().resource_mut::<Session>();
        let c = &mut s.party[0];
        while c.moves.len() < 4 {
            let mut extra = c.moves[0].clone();
            extra.id = monforge_domain::ContentId::new(
                [
                    "demo:bump",
                    "demo:quick_dash",
                    "demo:glare_down",
                    "demo:bristle",
                ][c.moves.len()],
            )
            .unwrap();
            c.moves.push(extra);
        }
        s.pending_moves = vec![(0, new_move.clone()), (0, new_move.clone())];
    }
    choose(&mut app, |e| *e == Entry::Continue);
    let s = session(&app);
    assert_eq!(s.screen, Screen::Result);
    assert!(s.prompt.contains("Sonnenlanze"), "{}", s.prompt);
    assert_eq!(s.menu.len(), 5, "four moves and 'don't learn'");
    choose(&mut app, |e| *e == Entry::Forget(1));
    let s = session(&app);
    assert_eq!(s.party[0].moves[1].id, new_move);
    assert!(
        s.log.last().unwrap().contains("Sonnenlanze"),
        "{:?}",
        s.log.last()
    );
    // The second entry is dropped: the move is known now.
    assert_eq!(s.screen, Screen::Title);
    assert!(s.pending_moves.is_empty());
}

#[test]
fn a_new_move_can_be_skipped() {
    let save = save_file("skipmove");
    let mut app = app(&save, false, 2);
    choose(&mut app, |e| *e == Entry::StartWild);
    fight(&mut app, 400);
    let new_move = monforge_domain::ContentId::new("demo:sun_lance").unwrap();
    {
        let mut s = app.world_mut().resource_mut::<Session>();
        let c = &mut s.party[0];
        while c.moves.len() < 4 {
            let extra = c.moves[0].clone();
            c.moves.push(extra);
        }
        s.pending_moves = vec![(0, new_move.clone())];
    }
    let before = session(&app).party[0].moves.clone();
    choose(&mut app, |e| *e == Entry::Continue);
    choose(&mut app, |e| *e == Entry::KeepMoves);
    let s = session(&app);
    assert_eq!(s.party[0].moves, before);
    assert!(
        s.log.last().unwrap().contains("nicht gelernt"),
        "{:?}",
        s.log.last()
    );
    assert_eq!(s.screen, Screen::Title);
}
