//! Headless runtime tests: the full session logic (menus, battles,
//! autosave, suspend/resume) runs without window, GPU or audio device.

use bevy::prelude::*;
use bevy::window::AppLifecycle;
use monforge_runtime::session::{Command, Entry, Screen, Session};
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

/// Picks the first usable move until the battle is over.
fn fight(app: &mut App, max_turns: usize) {
    for _ in 0..max_turns {
        if session(app).screen != Screen::Battle {
            return;
        }
        choose(app, |e| matches!(e, Entry::Move(_)));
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
    fight(&mut app, 200);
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
    choose(&mut app, |e| matches!(e, Entry::Move(_)));
    // The first choice is stored; the second creature is asked next.
    let s = session(&app);
    assert_eq!(s.battle.as_ref().unwrap().turn, 0);
    assert_ne!(s.acting_position(), Some(first));
    choose(&mut app, |e| matches!(e, Entry::Move(_)));
    assert_eq!(session(&app).battle.as_ref().unwrap().turn, 1);
    fight(&mut app, 400);
    assert_eq!(session(&app).screen, Screen::Result);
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
    fight(&mut app, 200);
    assert_eq!(session(&app).screen, Screen::Result);
    let orbs_after = session(&app)
        .bag
        .iter()
        .find(|(id, _)| id.name() == "snare_orb")
        .map_or(0, |(_, n)| *n);
    assert_eq!(orbs_after, orbs_before - 1);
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
    choose(&mut app, |e| matches!(e, Entry::Move(_)));
    choose(&mut app, |e| matches!(e, Entry::Move(_)));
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
    fight(&mut resumed, 400);
    assert_eq!(session(&resumed).screen, Screen::Result);
}

#[test]
fn rest_heals_the_team() {
    let save = save_file("rest");
    let mut app = app(&save, false, 5);
    choose(&mut app, |e| *e == Entry::StartWild);
    fight(&mut app, 200);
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
