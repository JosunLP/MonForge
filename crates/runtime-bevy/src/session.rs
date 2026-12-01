//! Game session logic: menus, battles, progression and saving.
//!
//! Everything here runs without a window, renderer or audio device, so
//! the same code is exercised by headless tests and by every platform
//! build. The presentation layer only reads [`Session`] and writes
//! [`Command`]s.

use crate::content::GameData;
use crate::text;
use bevy::prelude::*;
use bevy::window::AppLifecycle;
use monforge_battle::{
    Action, Battle, BattleEvent, BattleFormat, BattleKind, Outcome, Position,
    ai::{AiPolicy, auto_replace, choose_actions},
};
use monforge_domain::{ContentId, Creature, Dex, NonVolatileStatus, UseEffect};
use monforge_persistence::{PlayerState, SaveGame};
use monforge_rules::{Rng, evolution, factory::generate};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::PathBuf;

/// Player input, independent of the device it came from.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Activates menu entry `n` of the current menu.
    Choose(usize),
    /// Returns to the previous menu where possible.
    Back,
    /// Skips the remaining event playback delay.
    Skip,
    /// Writes the save file now.
    Save,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Title,
    Battle,
    Result,
}

/// What a menu entry does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    StartWild,
    StartDouble,
    Resume,
    Rest,
    Move(u8),
    /// Opens the bag sub-menu.
    Bag,
    Item(ContentId),
    /// Leaves a sub-menu.
    Back,
    Run,
    Continue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuEntry {
    pub label: String,
    pub entry: Entry,
    pub enabled: bool,
}

/// What the presentation shows for a field position. Updated while the
/// event stream is played back, so it lags behind the simulation exactly
/// as long as the animations take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotView {
    pub species: ContentId,
    pub name: String,
    pub level: u8,
    pub hp: u16,
    pub max_hp: u16,
    pub status: Option<NonVolatileStatus>,
    pub fainted: bool,
}

/// Where saves are written.
#[derive(Resource, Debug, Clone)]
pub struct SavePath(pub PathBuf);

/// Event playback pacing. `interval_ms == 0` presents everything at once
/// (headless runs and tests).
#[derive(Resource, Debug, Clone)]
pub struct Playback {
    pub interval_ms: u32,
    elapsed_ms: u32,
}

impl Playback {
    pub fn new(interval_ms: u32) -> Self {
        Self {
            interval_ms,
            elapsed_ms: 0,
        }
    }
}

/// An event that has just been presented, for audio and effects.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct Presented(pub BattleEvent);

#[derive(Resource)]
pub struct Session {
    pub screen: Screen,
    pub party: Vec<Creature>,
    pub boxed: Vec<Creature>,
    pub bag: BTreeMap<ContentId, u16>,
    pub money: u32,
    pub flags: BTreeSet<String>,
    pub battle: Option<Battle>,
    /// Events not yet presented.
    pub queue: VecDeque<BattleEvent>,
    /// Text log of presented events (most recent last).
    pub log: Vec<String>,
    pub field: HashMap<Position, SlotView>,
    /// Player choices collected for the current turn (double battles).
    pub pending: Vec<(Position, Action)>,
    pub menu: Vec<MenuEntry>,
    pub prompt: String,
    /// Increases whenever the menu changes, so the UI can rebuild it.
    pub menu_version: u64,
    pub wins: u32,
    pub captures: u32,
    /// The bag sub-menu is open.
    pub bag_open: bool,
    rng: Rng,
    save_on_idle: bool,
}

impl Session {
    pub fn new(seed: u64) -> Self {
        let mut s = Self {
            screen: Screen::Title,
            party: Vec::new(),
            boxed: Vec::new(),
            bag: BTreeMap::new(),
            money: 3000,
            flags: BTreeSet::new(),
            battle: None,
            queue: VecDeque::new(),
            log: Vec::new(),
            field: HashMap::new(),
            pending: Vec::new(),
            menu: Vec::new(),
            prompt: String::new(),
            menu_version: 0,
            wins: 0,
            captures: 0,
            bag_open: false,
            rng: Rng::from_seed(seed),
            save_on_idle: false,
        };
        s.title_menu(false);
        s
    }

    /// No events are waiting to be presented.
    pub fn is_idle(&self) -> bool {
        self.queue.is_empty()
    }

    fn set_menu(&mut self, prompt: impl Into<String>, menu: Vec<MenuEntry>) {
        self.prompt = prompt.into();
        self.menu = menu;
        self.menu_version += 1;
    }

    fn title_menu(&mut self, can_resume: bool) {
        let entry = |label: &str, entry, enabled| MenuEntry {
            label: label.into(),
            entry,
            enabled,
        };
        let mut menu = Vec::new();
        if can_resume {
            menu.push(entry("Kampf fortsetzen", Entry::Resume, true));
        }
        menu.push(entry("Wildes Gras", Entry::StartWild, true));
        menu.push(entry("Trainer (Doppelkampf)", Entry::StartDouble, true));
        menu.push(entry("Rasten (Team heilen)", Entry::Rest, true));
        let prompt = format!(
            "Siege: {}   Gefangen: {}   Team: {}",
            self.wins,
            self.captures,
            self.party.len()
        );
        self.set_menu(prompt, menu);
    }

    // ----------------------------------------------------------------
    // Starting battles
    // ----------------------------------------------------------------

    fn ensure_team(&mut self, data: &GameData) {
        if !self.party.is_empty() {
            return;
        }
        let mut make = |species: &str, level: u8, item: Option<&str>| {
            let id = ContentId::new(species).expect("valid id");
            let mut c = generate(&data.profile, &data.pack, &id, level, &mut self.rng)
                .expect("starter content exists");
            c.origin.original_trainer = "Spieler".into();
            c.held_item = item.and_then(|i| ContentId::new(i).ok());
            c
        };
        self.party = vec![
            make("demo:emberkit", 9, Some("demo:pith_berry")),
            make("demo:sparkwing", 8, None),
            make("demo:pebblin", 8, Some("demo:moss_wrap")),
        ];
        for (item, n) in [
            ("demo:tonic", 5),
            ("demo:cure_all", 2),
            ("demo:rekindle", 1),
            ("demo:snare_orb", 10),
            ("demo:focus_draught", 2),
        ] {
            self.bag.insert(ContentId::new(item).expect("valid id"), n);
        }
    }

    fn start_battle(&mut self, data: &GameData, double: bool) {
        self.ensure_team(data);
        if self.party.iter().all(Creature::is_fainted) {
            self.rest(data);
        }
        let pool = [
            "demo:dustmite",
            "demo:sproutle",
            "demo:rippleon",
            "demo:lumoth",
            "demo:sparkwing",
            "demo:pebblin",
        ];
        let avg = (self.party.iter().map(|c| u32::from(c.level)).sum::<u32>()
            / self.party.len().max(1) as u32) as u8;
        let foe = |rng: &mut Rng, bonus: u8| {
            let species = pool[rng.below(pool.len() as u32) as usize];
            let id = ContentId::new(species).expect("valid id");
            let level = (avg.saturating_sub(2) + rng.below(3) as u8 + bonus).clamp(2, 100);
            generate(&data.profile, &data.pack, &id, level, rng).expect("pool content exists")
        };
        let (kind, format, name, foes) = if double {
            let foes = (0..3).map(|_| foe(&mut self.rng, 1)).collect();
            (
                BattleKind::Trainer,
                BattleFormat::Double,
                "Trainerin Mara",
                foes,
            )
        } else {
            (
                BattleKind::Wild,
                BattleFormat::Single,
                "Wild",
                vec![foe(&mut self.rng, 0)],
            )
        };
        let seed = u64::from(self.rng.next_u32()) << 32 | u64::from(self.rng.next_u32());
        let created = Battle::with_format(
            data.profile.clone(),
            &data.pack,
            kind,
            format,
            [("Spieler".into(), self.party.clone()), (name.into(), foes)],
            seed,
        );
        let (mut battle, events) = match created {
            Ok(ok) => ok,
            Err(e) => {
                self.log.push(format!("Kampf konnte nicht starten: {e}"));
                return;
            }
        };
        let bag = self
            .bag
            .iter()
            .filter(|(id, _)| {
                data.pack
                    .item(id)
                    .is_some_and(|d| d.usable_in_battle && d.use_effect.is_some())
            })
            .map(|(id, n)| (id.clone(), *n))
            .collect();
        battle.set_bag(0, bag);
        self.log.clear();
        self.field.clear();
        self.log.push(if double {
            format!("{name} fordert dich heraus!")
        } else {
            "Ein wildes Wesen erscheint!".into()
        });
        self.battle = Some(battle);
        self.queue.extend(events);
        self.pending.clear();
        self.screen = Screen::Battle;
        self.save_on_idle = true;
        self.battle_menu(data);
    }

    fn rest(&mut self, data: &GameData) {
        for c in &mut self.party {
            if let Some(stats) = evolution::creature_stats(&data.profile, &data.pack, c) {
                c.current_hp = stats.hp;
            }
            c.status = None;
            for m in &mut c.moves {
                m.pp = m.max_pp;
            }
        }
        self.log
            .push("Dein Team hat sich vollständig erholt.".into());
    }

    // ----------------------------------------------------------------
    // Battle menus
    // ----------------------------------------------------------------

    /// The player position that needs a choice next.
    pub fn acting_position(&self) -> Option<Position> {
        let battle = self.battle.as_ref()?;
        battle
            .live_slots(0)
            .into_iter()
            .find(|p| !self.pending.iter().any(|(q, _)| q == p))
    }

    fn battle_menu(&mut self, data: &GameData) {
        let Some(battle) = &self.battle else { return };
        let Some(pos) = self.acting_position() else {
            return;
        };
        let c = battle.combatant(pos);
        let legal = battle.legal_actions(pos);
        let party_index = battle.side(0).active[usize::from(pos.slot)];
        let mut menu = Vec::new();
        if self.bag_open {
            for (id, n) in &battle.side(0).bag {
                let Some(def) = data.pack.item(id) else {
                    continue;
                };
                let action = item_action(battle, def.use_effect.as_ref(), id, party_index);
                let Some(action) = action else { continue };
                menu.push(MenuEntry {
                    label: format!("{} x{n}", text::display_name(&def.name)),
                    entry: Entry::Item(id.clone()),
                    enabled: battle.validate(&data.pack, pos, &action).is_ok(),
                });
            }
            menu.push(MenuEntry {
                label: "Zurück".into(),
                entry: Entry::Back,
                enabled: true,
            });
            let prompt = format!("Tasche - für {}", self.name_at(data, pos));
            self.set_menu(prompt, menu);
            return;
        }
        menu.extend(c.creature.moves.iter().enumerate().map(|(i, m)| {
            let name = data
                .pack
                .move_def(&m.id)
                .map_or_else(|| m.id.to_string(), |d| text::display_name(&d.name));
            MenuEntry {
                label: format!("{name}  {}/{}", m.pp, m.max_pp),
                entry: Entry::Move(i as u8),
                enabled: legal.contains(&Action::mv(i as u8)),
            }
        }));
        menu.push(MenuEntry {
            label: "Tasche".into(),
            entry: Entry::Bag,
            enabled: !battle.side(0).bag.is_empty(),
        });
        if legal.contains(&Action::Run) {
            menu.push(MenuEntry {
                label: "Flucht".into(),
                entry: Entry::Run,
                enabled: true,
            });
        }
        let prompt = format!("Was soll {} tun?", self.name_at(data, pos));
        self.set_menu(prompt, menu);
    }

    fn name_at(&self, data: &GameData, pos: Position) -> String {
        self.battle.as_ref().map_or_else(String::new, |b| {
            text::creature_name(&data.pack, &b.combatant(pos).creature)
        })
    }

    fn choose_in_battle(&mut self, data: &GameData, entry: Entry) {
        let Some(pos) = self.acting_position() else {
            return;
        };
        let Some(battle) = &self.battle else { return };
        let party_index = battle.side(0).active[usize::from(pos.slot)];
        let action = match entry {
            Entry::Bag | Entry::Back => {
                self.bag_open = entry == Entry::Bag;
                self.battle_menu(data);
                return;
            }
            Entry::Move(slot) => Action::mv(slot),
            Entry::Run => Action::Run,
            Entry::Item(id) => {
                let def = data.pack.item(&id);
                match item_action(
                    battle,
                    def.and_then(|d| d.use_effect.as_ref()),
                    &id,
                    party_index,
                ) {
                    Some(a) => a,
                    None => return,
                }
            }
            _ => return,
        };
        if battle.validate(&data.pack, pos, &action).is_err() {
            return;
        }
        // Struggle replaces an empty move list.
        let action = if matches!(action, Action::Move { .. })
            && battle.legal_actions(pos) == vec![Action::Struggle]
        {
            Action::Struggle
        } else {
            action
        };
        self.pending.push((pos, action));
        self.bag_open = false;
        if self.acting_position().is_some() {
            self.battle_menu(data);
            return;
        }
        self.resolve_turn(data);
    }

    fn resolve_turn(&mut self, data: &GameData) {
        let Some(mut battle) = self.battle.take() else {
            return;
        };
        let mut choices = std::mem::take(&mut self.pending);
        choices.extend(choose_actions(
            &battle,
            &data.pack,
            1,
            if battle.kind == BattleKind::Wild {
                AiPolicy::Random
            } else {
                AiPolicy::Greedy
            },
            &mut self.rng,
        ));
        match battle.play_turn_with(&data.pack, choices) {
            Ok(events) => self.queue.extend(events),
            Err(e) => self.log.push(format!("Ungültige Aktion: {e}")),
        }
        if !battle.is_over() {
            // Replacements: the AI picks for both sides in this prototype.
            for side in [1, 0] {
                self.queue.extend(auto_replace(&mut battle, side));
            }
        }
        self.battle = Some(battle);
        self.save_on_idle = true;
        self.menu.clear();
        self.menu_version += 1;
    }

    /// Called once all events of a turn are presented.
    fn after_playback(&mut self, data: &GameData) {
        let Some(battle) = &self.battle else { return };
        if !battle.is_over() {
            self.battle_menu(data);
            return;
        }
        let battle = self.battle.take().expect("checked above");
        self.bag = synced_bag(data, &self.bag, &battle);
        let outcome = battle.outcome;
        let [mut party, foes] = battle.into_parties();
        let msg = match outcome {
            Some(Outcome::Won { winner: 0 }) => {
                self.wins += 1;
                self.money += 200;
                "Gewonnen! +200 Münzen".to_string()
            }
            Some(Outcome::Caught { party: p, .. }) => {
                self.captures += 1;
                let mut caught = foes[usize::from(p)].clone();
                caught.origin.original_trainer = "Spieler".into();
                caught.origin.ball = Some(ContentId::new("demo:snare_orb").expect("valid id"));
                let name = text::creature_name(&data.pack, &caught);
                if party.len() < 6 {
                    party.push(caught);
                    format!("{name} wurde ins Team aufgenommen.")
                } else {
                    self.boxed.push(caught);
                    format!("{name} wurde in die Box geschickt.")
                }
            }
            Some(Outcome::Fled { .. }) => "Du bist entkommen.".to_string(),
            _ => {
                for c in &mut party {
                    c.status = None;
                }
                "Dein Team wurde besiegt...".to_string()
            }
        };
        self.party = party;
        // Level-based evolutions after the battle.
        for c in &mut self.party {
            if let Some(target) = evolution::pending_level_evolution(&data.pack, c) {
                let before = text::creature_name(&data.pack, c);
                if evolution::evolve(&data.profile, &data.pack, c, &target) {
                    self.log.push(format!(
                        "{before} hat sich zu {} entwickelt!",
                        text::creature_name(&data.pack, c)
                    ));
                }
            }
        }
        self.log.push(msg.clone());
        self.screen = Screen::Result;
        self.save_on_idle = true;
        self.set_menu(
            msg,
            vec![MenuEntry {
                label: "Weiter".into(),
                entry: Entry::Continue,
                enabled: true,
            }],
        );
    }

    // ----------------------------------------------------------------
    // Commands and playback
    // ----------------------------------------------------------------

    pub fn handle(&mut self, data: &GameData, cmd: &Command, save: &SavePath) {
        match cmd {
            Command::Save => self.write_save(data, save),
            Command::Skip => {}
            Command::Back => {
                if self.screen == Screen::Battle && self.bag_open && self.is_idle() {
                    self.bag_open = false;
                    self.battle_menu(data);
                }
            }
            Command::Choose(i) => {
                if !self.is_idle() {
                    return;
                }
                let Some(entry) = self.menu.get(*i).filter(|e| e.enabled).cloned() else {
                    return;
                };
                match (self.screen, entry.entry) {
                    (Screen::Title, Entry::StartWild) => self.start_battle(data, false),
                    (Screen::Title, Entry::StartDouble) => self.start_battle(data, true),
                    (Screen::Title, Entry::Rest) => {
                        self.ensure_team(data);
                        self.rest(data);
                        self.title_menu(false);
                        self.write_save(data, save);
                    }
                    (Screen::Title, Entry::Resume) => self.resume(data, save),
                    (Screen::Battle, e) => self.choose_in_battle(data, e),
                    (Screen::Result, Entry::Continue) => {
                        self.screen = Screen::Title;
                        self.title_menu(false);
                    }
                    _ => {}
                }
            }
        }
    }

    /// Presents the next queued event. Returns it for audio/effects.
    pub fn present_next(&mut self, data: &GameData) -> Option<BattleEvent> {
        let event = self.queue.pop_front()?;
        self.apply_view(data, &event);
        if let Some(line) = text::describe(&event, &self.field, &data.pack) {
            self.log.push(line);
            let excess = self.log.len().saturating_sub(64);
            self.log.drain(..excess);
        }
        if self.queue.is_empty() {
            self.after_playback(data);
        }
        Some(event)
    }

    fn apply_view(&mut self, data: &GameData, event: &BattleEvent) {
        let set_hp = |field: &mut HashMap<Position, SlotView>, pos: &Position, hp: u16| {
            if let Some(v) = field.get_mut(pos) {
                v.hp = hp;
            }
        };
        match event {
            BattleEvent::SwitchedIn {
                pos,
                party,
                species,
                hp,
                max_hp,
            } => {
                let creature = self
                    .battle
                    .as_ref()
                    .and_then(|b| b.side(pos.side).party.get(usize::from(*party)))
                    .map(|c| c.creature.clone());
                let (name, level, status) = creature.map_or_else(
                    || (species.to_string(), 1, None),
                    |c| (text::creature_name(&data.pack, &c), c.level, c.status),
                );
                self.field.insert(
                    *pos,
                    SlotView {
                        species: species.clone(),
                        name,
                        level,
                        hp: *hp,
                        max_hp: *max_hp,
                        status,
                        fainted: *hp == 0,
                    },
                );
            }
            BattleEvent::Damaged { target, hp, .. } => set_hp(&mut self.field, target, *hp),
            BattleEvent::Healed { pos, hp, .. }
            | BattleEvent::Recoil { pos, hp, .. }
            | BattleEvent::ResidualDamage { pos, hp, .. }
            | BattleEvent::WeatherDamage { pos, hp, .. } => set_hp(&mut self.field, pos, *hp),
            BattleEvent::StatusApplied { pos, status } => {
                if let Some(v) = self.field.get_mut(pos) {
                    v.status = Some(*status);
                }
            }
            BattleEvent::StatusCured { pos, .. }
            | BattleEvent::WokeUp { pos }
            | BattleEvent::Thawed { pos } => {
                if let Some(v) = self.field.get_mut(pos) {
                    v.status = None;
                }
            }
            BattleEvent::Fainted { pos, .. } => {
                if let Some(v) = self.field.get_mut(pos) {
                    v.hp = 0;
                    v.fainted = true;
                }
            }
            BattleEvent::LevelUp { side, party, level } => {
                let on_field = self.battle.as_ref().and_then(|b| {
                    b.side(*side)
                        .active
                        .iter()
                        .position(|a| *a == usize::from(*party))
                });
                if let Some(slot) = on_field
                    && let Some(v) = self.field.get_mut(&Position::new(*side, slot as u8))
                {
                    v.level = *level;
                }
            }
            _ => {}
        }
    }

    // ----------------------------------------------------------------
    // Saving
    // ----------------------------------------------------------------

    pub fn to_save(&self, data: &GameData) -> SaveGame {
        let mut variables = BTreeMap::new();
        variables.insert("wins".into(), i64::from(self.wins));
        variables.insert("captures".into(), i64::from(self.captures));
        let bag = match &self.battle {
            Some(b) => synced_bag(data, &self.bag, b),
            None => self.bag.clone(),
        };
        SaveGame {
            rules: data.profile.clone(),
            content_version: data.content_version.clone(),
            player: PlayerState {
                name: "Spieler".into(),
                trainer_id: 4242,
                money: self.money,
                map: None,
                position: (0, 0),
            },
            party: self.party.clone(),
            boxes: vec![self.boxed.clone()],
            inventory: bag,
            flags: self.flags.clone(),
            variables,
            rng: self.rng.clone(),
            active_battle: self.battle.clone(),
            pending_transactions: Vec::new(),
        }
    }

    pub fn write_save(&mut self, data: &GameData, path: &SavePath) {
        if self.party.is_empty() {
            return;
        }
        if let Some(dir) = path.0.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match monforge_persistence::write(&path.0, &self.to_save(data)) {
            Ok(()) => info!("saved to {}", path.0.display()),
            Err(e) => {
                warn!("saving failed: {e}");
                self.log.push(format!("Speichern fehlgeschlagen: {e}"));
            }
        }
    }

    /// Restores progress from a save file. Returns whether a battle was
    /// running when it was written.
    pub fn restore(&mut self, save: SaveGame) -> bool {
        self.party = save.party;
        self.boxed = save.boxes.into_iter().flatten().collect();
        self.bag = save.inventory;
        self.money = save.player.money;
        self.flags = save.flags;
        self.wins = save.variables.get("wins").copied().unwrap_or(0) as u32;
        self.captures = save.variables.get("captures").copied().unwrap_or(0) as u32;
        self.rng = save.rng;
        self.battle = save.active_battle;
        let running = self.battle.is_some();
        self.title_menu(running);
        running
    }

    fn resume(&mut self, data: &GameData, path: &SavePath) {
        let Some(battle) = &self.battle else {
            if let Ok(save) = monforge_persistence::load(&path.0) {
                self.restore(save);
            }
            return;
        };
        // Rebuild the field view from the restored battle state.
        self.field.clear();
        for pos in battle.positions() {
            let c = battle.combatant(pos);
            self.field.insert(
                pos,
                SlotView {
                    species: c.creature.species.clone(),
                    name: text::creature_name(&data.pack, &c.creature),
                    level: c.creature.level,
                    hp: c.hp(),
                    max_hp: c.max_hp(),
                    status: c.creature.status,
                    fainted: c.is_fainted(),
                },
            );
        }
        self.log.clear();
        self.log
            .push(format!("Kampf in Runde {} fortgesetzt.", battle.turn));
        self.pending.clear();
        self.screen = Screen::Battle;
        self.after_playback(data);
    }
}

/// The battle action for using a bag item from the given creature's slot.
fn item_action(
    battle: &Battle,
    effect: Option<&UseEffect>,
    id: &ContentId,
    party_index: usize,
) -> Option<Action> {
    let party = match effect? {
        UseEffect::Ball { .. } | UseEffect::StatBoost { .. } => None,
        UseEffect::Revive { .. } => battle
            .side(0)
            .party
            .iter()
            .position(|c| c.is_fainted())
            .map(|i| i as u8),
        _ => Some(party_index as u8),
    };
    if matches!(effect?, UseEffect::Revive { .. }) && party.is_none() {
        return None;
    }
    Some(Action::UseItem {
        item: id.clone(),
        party,
    })
}

/// The bag after a battle: items handed to the battle are replaced by
/// what is left of them.
fn synced_bag(
    data: &GameData,
    bag: &BTreeMap<ContentId, u16>,
    battle: &Battle,
) -> BTreeMap<ContentId, u16> {
    let mut out = bag.clone();
    for (id, n) in out.iter_mut() {
        if data
            .pack
            .item(id)
            .is_some_and(|d| d.usable_in_battle && d.use_effect.is_some())
        {
            *n = battle
                .side(0)
                .bag
                .iter()
                .find(|(i, _)| i == id)
                .map_or(0, |(_, c)| *c);
        }
    }
    out.retain(|_, n| *n > 0);
    out
}

// --------------------------------------------------------------------
// Systems
// --------------------------------------------------------------------

pub(crate) fn handle_commands(
    mut commands: MessageReader<Command>,
    mut session: ResMut<Session>,
    data: Res<GameData>,
    path: Res<SavePath>,
    mut playback: ResMut<Playback>,
) {
    for cmd in commands.read() {
        if *cmd == Command::Skip {
            playback.elapsed_ms = playback.interval_ms;
        }
        session.handle(&data, cmd, &path);
    }
}

pub(crate) fn play_events(
    time: Res<Time>,
    mut playback: ResMut<Playback>,
    mut session: ResMut<Session>,
    data: Res<GameData>,
    mut presented: MessageWriter<Presented>,
) {
    if session.queue.is_empty() {
        return;
    }
    if playback.interval_ms == 0 {
        while let Some(e) = session.present_next(&data) {
            presented.write(Presented(e));
        }
        return;
    }
    playback.elapsed_ms = playback
        .elapsed_ms
        .saturating_add(time.delta().as_millis() as u32);
    if playback.elapsed_ms >= playback.interval_ms {
        playback.elapsed_ms = 0;
        // Events without text are presented immediately with the next one.
        while let Some(e) = session.present_next(&data) {
            let visible = text::describe(&e, &session.field, &data.pack).is_some();
            presented.write(Presented(e));
            if visible {
                break;
            }
        }
    }
}

/// Autosaves once a turn has been fully presented.
pub(crate) fn autosave(mut session: ResMut<Session>, data: Res<GameData>, path: Res<SavePath>) {
    if session.save_on_idle && session.is_idle() {
        session.save_on_idle = false;
        session.write_save(&data, &path);
    }
}

/// Saves when the OS is about to suspend the app (mobile background,
/// concept §7.4) and on exit.
pub(crate) fn lifecycle(
    mut lifecycle: MessageReader<AppLifecycle>,
    mut exit: MessageReader<AppExit>,
    mut session: ResMut<Session>,
    data: Res<GameData>,
    path: Res<SavePath>,
) {
    let suspend = lifecycle
        .read()
        .any(|e| matches!(e, AppLifecycle::WillSuspend | AppLifecycle::Suspended));
    if suspend || exit.read().next().is_some() {
        // Present everything that is queued so the saved state is final.
        while session.present_next(&data).is_some() {}
        session.write_save(&data, &path);
    }
}

/// Loads an existing save at startup.
pub(crate) fn load_save(mut session: ResMut<Session>, path: Res<SavePath>) {
    match monforge_persistence::load(&path.0) {
        Ok(save) => {
            let running = session.restore(save);
            info!("save loaded (battle running: {running})");
        }
        Err(e) => info!("no save loaded: {e}"),
    }
}
