//! Overworld part of the session: movement, conversations, event scripts
//! and battles started from the world (vertical slice, concept §19).

use crate::content::GameData;
use crate::session::{Entry, MenuEntry, SavePath, Screen, Session, Submenu};
use crate::text;
use monforge_battle::{BattleFormat, BattleKind};
use monforge_domain::{ContentId, Creature, Dex, MoveSlot};
use monforge_rules::factory::generate;
use monforge_world::{
    BattleOrigin, Direction, MapSource, Op, Point, ScriptContext, ScriptRunner, StepOutcome,
    TrainerDef, WorldState,
};
use std::collections::{BTreeMap, BTreeSet};

/// Read-only view for evaluating script branches.
struct Ctx<'a> {
    flags: &'a BTreeSet<String>,
    bag: &'a BTreeMap<ContentId, u16>,
}

impl ScriptContext for Ctx<'_> {
    fn flag(&self, flag: &str) -> bool {
        self.flags.contains(flag)
    }
    fn has_item(&self, item: &ContentId) -> bool {
        self.bag.get(item).is_some_and(|n| *n > 0)
    }
}

impl Session {
    /// Whether a flag is set (for map/NPC visibility).
    pub fn flag(&self, flag: &str) -> bool {
        self.flags.contains(flag)
    }

    /// Starts a new game at the project's world start.
    pub(crate) fn new_adventure(&mut self, data: &GameData) {
        let Some(start) = &data.start else { return };
        self.world = Some(WorldState::new(
            start.start_map.clone(),
            Point::new(start.start[0], start.start[1]),
        ));
        self.party.clear();
        self.boxed.clear();
        self.bag.clear();
        self.flags.clear();
        self.money = start.money;
        self.wins = 0;
        self.captures = 0;
        self.script = None;
        self.dialog = None;
        self.battle = None;
        self.origin = None;
        self.log.clear();
        self.log.push("Ein neues Abenteuer beginnt.".into());
        self.save_on_idle = true;
        self.enter_overworld(data);
    }

    /// Shows the overworld and continues a paused script, if any.
    pub(crate) fn enter_overworld(&mut self, data: &GameData) {
        if self.world.is_none() {
            return;
        }
        self.screen = Screen::Overworld;
        self.submenu = Submenu::Main;
        self.world_version += 1;
        if self.script.is_some() && self.dialog.is_none() {
            self.run_script(data);
        } else {
            self.overworld_menu(data);
        }
    }

    pub fn map_name(&self, data: &GameData) -> String {
        self.world
            .as_ref()
            .and_then(|w| data.pack.map(&w.map))
            .map_or_else(String::new, |m| text::display_name(&m.name))
    }

    fn overworld_menu(&mut self, data: &GameData) {
        let entry = |label: &str, entry| MenuEntry {
            label: label.into(),
            entry,
            enabled: true,
        };
        if let Some(text) = self.dialog.clone() {
            self.set_menu(text, vec![entry("Weiter", Entry::Next)]);
            return;
        }
        let prompt = format!(
            "{}   Team: {}   Münzen: {}",
            self.map_name(data),
            self.party.len(),
            self.money
        );
        self.set_menu(
            prompt,
            vec![
                entry("Sprechen / Untersuchen", Entry::Talk),
                entry("Speichern", Entry::SaveNow),
                entry("Zum Titel", Entry::ToTitle),
            ],
        );
    }

    /// The player may walk: no dialog, script or battle is active.
    pub fn can_walk(&self) -> bool {
        self.screen == Screen::Overworld
            && self.dialog.is_none()
            && self.script.is_none()
            && self.is_idle()
    }

    pub(crate) fn step(&mut self, data: &GameData, dir: Direction) {
        if !self.can_walk() {
            return;
        }
        let Some(mut world) = self.world.take() else {
            return;
        };
        let flags = self.flags.clone();
        let check = |f: &str| flags.contains(f);
        let outcome = world.step(&data.pack, dir, &check, &mut self.rng);
        self.world = Some(world);
        self.world_version += 1;
        match outcome {
            StepOutcome::Blocked | StepOutcome::Moved => {}
            StepOutcome::Warped { .. } => {
                self.save_on_idle = true;
                self.overworld_menu(data);
            }
            StepOutcome::WildEncounter { species, level } => {
                if !self.party.iter().any(|c| !c.is_fainted()) {
                    return;
                }
                match generate(&data.profile, &data.pack, &species, level, &mut self.rng) {
                    Ok(wild) => {
                        let intro = format!(
                            "Ein wildes {} (Lv{level}) erscheint!",
                            text::species_name(&data.pack, &species)
                        );
                        self.begin_battle(
                            data,
                            BattleKind::Wild,
                            BattleFormat::Single,
                            "Wild",
                            vec![wild],
                            BattleOrigin::Wild,
                            intro,
                        );
                    }
                    Err(e) => self.log.push(format!("Begegnung fehlgeschlagen: {e}")),
                }
            }
            StepOutcome::Spotted { npc, .. } => self.start_npc_script(data, &npc),
        }
    }

    pub(crate) fn interact(&mut self, data: &GameData) {
        if self.screen != Screen::Overworld || !self.is_idle() {
            return;
        }
        if self.dialog.take().is_some() {
            self.run_script(data);
            return;
        }
        if self.script.is_some() {
            return;
        }
        let flags = self.flags.clone();
        let check = |f: &str| flags.contains(f);
        let npc = self
            .world
            .as_ref()
            .and_then(|w| w.facing_npc(&data.pack, &check))
            .map(|n| n.id.clone());
        if let Some(npc) = npc {
            self.start_npc_script(data, &npc);
        }
    }

    fn start_npc_script(&mut self, data: &GameData, npc_id: &str) {
        let Some(world) = &self.world else { return };
        let Some(npc) = data.pack.map(&world.map).and_then(|m| m.npc(npc_id)) else {
            return;
        };
        let defeated = npc
            .trainer
            .as_ref()
            .is_some_and(|t| self.flags.contains(&TrainerDef::defeat_flag(t)));
        let steps = if defeated {
            npc.after_defeat.clone()
        } else {
            npc.script.clone()
        };
        if steps.is_empty() {
            return;
        }
        self.script = Some(ScriptRunner::new(
            Some((world.map.clone(), npc.id.clone())),
            steps,
        ));
        self.run_script(data);
    }

    /// Runs the current script until it needs the player (dialog,
    /// battle) or ends.
    pub(crate) fn run_script(&mut self, data: &GameData) {
        while let Some(mut runner) = self.script.take() {
            let op = runner.next(&Ctx {
                flags: &self.flags,
                bag: &self.bag,
            });
            let Some(op) = op else {
                // Finished: flags may have changed what is on the map.
                self.world_version += 1;
                self.save_on_idle = true;
                break;
            };
            self.script = Some(runner);
            match op {
                Op::Say(text) => {
                    self.dialog = Some(text);
                    break;
                }
                Op::GiveItem(item, n) => {
                    *self.bag.entry(item.clone()).or_default() += n;
                    let name = item_name(data, &item);
                    self.dialog = Some(if n > 1 {
                        format!("Du erhältst {n}x {name}.")
                    } else {
                        format!("Du erhältst {name}.")
                    });
                    break;
                }
                Op::TakeItem(item, n) => {
                    if let Some(c) = self.bag.get_mut(&item) {
                        *c = c.saturating_sub(n);
                    }
                    self.bag.retain(|_, c| *c > 0);
                }
                Op::GiveCreature(species, level) => {
                    match generate(&data.profile, &data.pack, &species, level, &mut self.rng) {
                        Ok(mut c) => {
                            c.origin.original_trainer = "Spieler".into();
                            let name = text::creature_name(&data.pack, &c);
                            let text = if self.party.len() < 6 {
                                self.party.push(c);
                                format!("{name} schließt sich deinem Team an!")
                            } else {
                                self.boxed.push(c);
                                format!("{name} wurde in die Box geschickt.")
                            };
                            self.dialog = Some(text);
                            break;
                        }
                        Err(e) => self.log.push(format!("Skriptfehler: {e}")),
                    }
                }
                Op::GiveMoney(amount) => {
                    self.money += amount;
                    self.dialog = Some(format!("Du erhältst {amount} Münzen."));
                    break;
                }
                Op::SetFlag(f) => {
                    self.flags.insert(f);
                }
                Op::ClearFlag(f) => {
                    self.flags.remove(&f);
                }
                Op::Heal => self.rest(data),
                Op::Warp(map, to) => {
                    if let Some(w) = &mut self.world {
                        w.map = map;
                        w.pos = to;
                    }
                    self.world_version += 1;
                }
                Op::Battle(trainer) => {
                    if self.start_trainer_battle(data, &trainer) {
                        return;
                    }
                    if let Some(r) = &mut self.script {
                        r.abort();
                    }
                    self.script = None;
                    self.dialog = Some("Du hast kein kampffähiges Wesen dabei.".into());
                    break;
                }
            }
        }
        self.overworld_menu(data);
    }

    fn start_trainer_battle(&mut self, data: &GameData, id: &ContentId) -> bool {
        let Some(def) = data.pack.trainers.get(id) else {
            return false;
        };
        if !self.party.iter().any(|c| !c.is_fainted()) {
            return false;
        }
        let mut foes = Vec::new();
        for m in &def.party {
            let Ok(mut c) = generate(
                &data.profile,
                &data.pack,
                &m.species,
                m.level,
                &mut self.rng,
            ) else {
                return false;
            };
            c.origin.original_trainer = def.name.clone();
            c.held_item = m.held_item.clone();
            if !m.moves.is_empty() {
                c.moves = m
                    .moves
                    .iter()
                    .filter_map(|mv| {
                        data.pack.move_def(mv).map(|d| MoveSlot {
                            id: mv.clone(),
                            pp: d.pp,
                            max_pp: d.pp,
                        })
                    })
                    .collect();
            }
            foes.push(c);
        }
        let format = if def.double {
            BattleFormat::Double
        } else {
            BattleFormat::Single
        };
        self.begin_battle(
            data,
            BattleKind::Trainer,
            format,
            &def.name,
            foes,
            BattleOrigin::Trainer {
                trainer: id.clone(),
            },
            format!("{} fordert dich heraus!", def.name),
        );
        true
    }

    /// "Weiter" on the result screen.
    pub(crate) fn after_result(&mut self, data: &GameData) {
        let origin = self.origin.take();
        if matches!(origin, None | Some(BattleOrigin::Practice)) || self.world.is_none() {
            self.lost = false;
            self.screen = Screen::Title;
            self.title_menu(false);
            return;
        }
        if std::mem::take(&mut self.lost) {
            self.black_out(data);
            return;
        }
        self.enter_overworld(data);
    }

    /// After a lost battle the player wakes up at home, healed.
    fn black_out(&mut self, data: &GameData) {
        self.script = None;
        self.rest(data);
        if let (Some(start), Some(w)) = (&data.start, &mut self.world) {
            w.map = start.start_map.clone();
            w.pos = Point::new(start.start[0], start.start[1]);
            w.facing = Direction::Down;
        }
        self.money /= 2;
        self.dialog = Some("Du eilst nach Hause. Dein Team erholt sich.".into());
        self.save_on_idle = true;
        self.screen = Screen::Overworld;
        self.world_version += 1;
        self.overworld_menu(data);
    }

    pub(crate) fn choose_in_overworld(&mut self, data: &GameData, entry: Entry, save: &SavePath) {
        match entry {
            Entry::Next | Entry::Talk => self.interact(data),
            Entry::SaveNow => {
                self.write_save(data, save);
                self.log.push("Spielstand gespeichert.".into());
            }
            Entry::ToTitle if self.dialog.is_none() && self.script.is_none() => {
                self.write_save(data, save);
                self.screen = Screen::Title;
                self.title_menu(false);
            }
            _ => {}
        }
    }

    /// Living party members (for the HUD).
    pub fn healthy_party(&self) -> impl Iterator<Item = &Creature> {
        self.party.iter().filter(|c| !c.is_fainted())
    }
}

fn item_name(data: &GameData, id: &ContentId) -> String {
    data.pack
        .item(id)
        .map_or_else(|| id.to_string(), |d| text::display_name(&d.name))
}
