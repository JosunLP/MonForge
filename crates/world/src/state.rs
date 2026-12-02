use crate::map::{Direction, EncounterMethod, EncounterRules, MapDef, NpcDef, Point, Tile};
use crate::trainer::TrainerDef;
use monforge_domain::ContentId;
use monforge_rules::Rng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Read access to map definitions.
pub trait MapSource {
    fn map(&self, id: &ContentId) -> Option<&MapDef>;
}

/// Result of a step attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepOutcome {
    /// Something is in the way; only the facing changed.
    Blocked,
    Moved,
    /// The player stepped on a warp and is now on another map.
    Warped {
        map: ContentId,
    },
    /// A wild creature appears.
    WildEncounter {
        species: ContentId,
        level: u8,
    },
    /// An undefeated trainer saw the player.
    Spotted {
        npc: String,
        trainer: ContentId,
    },
}

/// The player's place in the world (save data).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldState {
    pub map: ContentId,
    pub pos: Point,
    #[serde(default)]
    pub facing: Direction,
    /// NPCs moved by scripts on the current map: id → (tile, facing).
    /// Cleared when the map changes.
    #[serde(default)]
    pub moved: BTreeMap<String, (Point, Direction)>,
    /// The player travels on water (concept §8.10).
    #[serde(default)]
    pub surfing: bool,
}

impl WorldState {
    pub fn new(map: ContentId, pos: Point) -> Self {
        Self {
            map,
            pos,
            facing: Direction::Down,
            moved: BTreeMap::new(),
            surfing: false,
        }
    }

    /// Where an NPC currently stands and looks.
    pub fn npc_place(&self, npc: &NpcDef) -> (Point, Direction) {
        self.moved
            .get(&npc.id)
            .copied()
            .unwrap_or((npc.at, npc.facing))
    }

    /// Moves to another map; script-moved NPCs return to their places.
    pub fn enter(&mut self, map: ContentId, pos: Point) {
        self.map = map;
        self.pos = pos;
        self.moved.clear();
        self.surfing = false;
    }

    /// The water tile the player faces, if surfing could start there.
    pub fn surf_target(&self, maps: &dyn MapSource, flags: &dyn Fn(&str) -> bool) -> Option<Point> {
        let map = maps.map(&self.map)?;
        let p = self.pos.step(self.facing);
        (!self.surfing && map.tile(p).surfable() && !self.occupied(maps, flags, p)).then_some(p)
    }

    /// Moves onto the faced water and starts surfing.
    pub fn start_surf(&mut self, maps: &dyn MapSource, flags: &dyn Fn(&str) -> bool) -> bool {
        match self.surf_target(maps, flags) {
            Some(p) => {
                self.pos = p;
                self.surfing = true;
                true
            }
            None => false,
        }
    }

    /// Whether the player faces water (fishing).
    pub fn faces_water(&self, maps: &dyn MapSource) -> bool {
        maps.map(&self.map)
            .is_some_and(|m| m.tile(self.pos.step(self.facing)).surfable())
    }

    /// Casts a rod into the faced water: rolls the bite chance and the
    /// table of the method. `None` means nothing bites.
    pub fn fish(
        &self,
        maps: &dyn MapSource,
        method: EncounterMethod,
        rules: EncounterRules,
        rng: &mut Rng,
    ) -> Option<(ContentId, u8)> {
        let table = maps.map(&self.map)?.table(method)?;
        if !self.faces_water(maps) || !rng.percent(u32::from(table.rate)) {
            return None;
        }
        // Repels do not keep hooked creatures away.
        table.roll(
            EncounterRules {
                repel_level: None,
                ..rules
            },
            rng,
        )
    }

    /// Whether `p` is free to stand on (walkable, no NPC, not the player).
    pub fn is_free(&self, maps: &dyn MapSource, flags: &dyn Fn(&str) -> bool, p: Point) -> bool {
        maps.map(&self.map).is_some_and(|m| m.tile(p).walkable())
            && !self.occupied(maps, flags, p)
            && p != self.pos
    }

    /// Walks an NPC along `path`, one tile per direction; blocked steps
    /// only turn it. Returns whether the NPC exists.
    pub fn move_npc(
        &mut self,
        maps: &dyn MapSource,
        flags: &dyn Fn(&str) -> bool,
        id: &str,
        path: &[Direction],
    ) -> bool {
        let Some(npc) = self.npcs(maps, flags).find(|n| n.id == id) else {
            return false;
        };
        let (mut at, _) = self.npc_place(npc);
        for dir in path {
            let next = at.step(*dir);
            // The NPC's own tile does not block it.
            self.moved
                .insert(id.to_string(), (Point::new(i32::MIN, i32::MIN), *dir));
            if self.is_free(maps, flags, next) {
                at = next;
            }
            self.moved.insert(id.to_string(), (at, *dir));
        }
        true
    }

    /// Turns an NPC.
    pub fn face_npc(
        &mut self,
        maps: &dyn MapSource,
        flags: &dyn Fn(&str) -> bool,
        id: &str,
        dir: Direction,
    ) {
        if let Some(npc) = self.npcs(maps, flags).find(|n| n.id == id) {
            let (at, _) = self.npc_place(npc);
            self.moved.insert(id.to_string(), (at, dir));
        }
    }

    /// Visible NPCs of the current map.
    pub fn npcs<'a>(
        &self,
        maps: &'a dyn MapSource,
        flags: &'a dyn Fn(&str) -> bool,
    ) -> impl Iterator<Item = &'a NpcDef> + 'a {
        maps.map(&self.map)
            .into_iter()
            .flat_map(|m| m.npcs.iter())
            .filter(move |n| n.visible(flags))
    }

    fn occupied(&self, maps: &dyn MapSource, flags: &dyn Fn(&str) -> bool, p: Point) -> bool {
        self.npcs(maps, flags).any(|n| self.npc_place(n).0 == p)
    }

    /// Tries to walk one tile with default encounter rules (daytime, no
    /// repel).
    pub fn step(
        &mut self,
        maps: &dyn MapSource,
        dir: Direction,
        flags: &dyn Fn(&str) -> bool,
        rng: &mut Rng,
    ) -> StepOutcome {
        self.step_with(maps, dir, flags, rng, EncounterRules::default())
    }

    /// Tries to walk one tile. Encounter and trainer checks use `rng`, so
    /// the same inputs always give the same outcome. While surfing only
    /// water can be entered, and leaving the water onto land ends surfing.
    pub fn step_with(
        &mut self,
        maps: &dyn MapSource,
        dir: Direction,
        flags: &dyn Fn(&str) -> bool,
        rng: &mut Rng,
        rules: EncounterRules,
    ) -> StepOutcome {
        self.facing = dir;
        let Some(map) = maps.map(&self.map) else {
            return StepOutcome::Blocked;
        };
        let target = self.pos.step(dir);
        let tile = map.tile(target);
        let passable = tile.walkable() || (self.surfing && tile.surfable());
        if !passable || self.occupied(maps, flags, target) {
            return StepOutcome::Blocked;
        }
        self.pos = target;
        if self.surfing && !tile.surfable() {
            self.surfing = false;
        }
        if let Some(w) = map.warp_at(target) {
            self.enter(w.map.clone(), w.to);
            if let Some(f) = w.facing {
                self.facing = f;
            }
            return StepOutcome::Warped { map: w.map.clone() };
        }
        if let Some((npc, trainer)) = self.spotted_by(maps, flags) {
            return StepOutcome::Spotted { npc, trainer };
        }
        if let Some(method) = EncounterMethod::for_step(tile, self.surfing)
            && let Some(table) = map.table(method)
            && rng.percent(u32::from(table.rate))
            && let Some((species, level)) = table.roll(rules, rng)
        {
            return StepOutcome::WildEncounter { species, level };
        }
        StepOutcome::Moved
    }

    /// The first undefeated trainer whose line of sight reaches the
    /// player.
    pub fn spotted_by(
        &self,
        maps: &dyn MapSource,
        flags: &dyn Fn(&str) -> bool,
    ) -> Option<(String, ContentId)> {
        let map = maps.map(&self.map)?;
        for npc in self.npcs(maps, flags) {
            let Some(trainer) = &npc.trainer else {
                continue;
            };
            if flags(&TrainerDef::defeat_flag(trainer)) {
                continue;
            }
            let (mut p, facing) = self.npc_place(npc);
            for _ in 0..npc.sight {
                p = p.step(facing);
                if p == self.pos {
                    return Some((npc.id.clone(), trainer.clone()));
                }
                if !map.tile(p).walkable() || self.occupied(maps, flags, p) {
                    break;
                }
            }
        }
        None
    }

    /// The NPC the player is facing, also across a counter.
    pub fn facing_npc<'a>(
        &self,
        maps: &'a dyn MapSource,
        flags: &'a dyn Fn(&str) -> bool,
    ) -> Option<&'a NpcDef> {
        let map = maps.map(&self.map)?;
        let mut p = self.pos.step(self.facing);
        if map.tile(p) == Tile::Counter {
            p = p.step(self.facing);
        }
        self.npcs(maps, flags).find(|n| self.npc_place(n).0 == p)
    }
}
