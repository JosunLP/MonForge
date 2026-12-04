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
    /// The player pushed a boulder one tile and stays in place.
    Pushed,
    /// The player stepped on a warp or across a map connection and is now
    /// on another map.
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
    /// The player rides a bike (outdoor maps only).
    #[serde(default)]
    pub cycling: bool,
    /// Boulders can be pushed (strength) until the map changes.
    #[serde(default)]
    pub strength: bool,
    /// Tiles changed on the current map (cut trees, pushed boulders).
    /// Cleared when the map changes, like reloading the map.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<(Point, Tile)>,
    /// A dark map was lit by flash; cleared when the map changes.
    #[serde(default)]
    pub lit: bool,
}

impl WorldState {
    pub fn new(map: ContentId, pos: Point) -> Self {
        Self {
            map,
            pos,
            facing: Direction::Down,
            moved: BTreeMap::new(),
            surfing: false,
            cycling: false,
            strength: false,
            changed: Vec::new(),
            lit: false,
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
        self.strength = false;
        self.changed.clear();
        self.lit = false;
    }

    /// The current map is dark and not lit: only the tiles next to the
    /// player are visible (concept §8.10).
    pub fn in_darkness(&self, maps: &dyn MapSource) -> bool {
        !self.lit && maps.map(&self.map).is_some_and(|m| m.dark)
    }

    /// The tile at `p` on the current map, including changes.
    pub fn tile(&self, map: &MapDef, p: Point) -> Tile {
        self.changed
            .iter()
            .rev()
            .find(|(at, _)| *at == p)
            .map_or_else(|| map.tile(p), |(_, t)| *t)
    }

    fn set_tile(&mut self, p: Point, tile: Tile) {
        self.changed.retain(|(at, _)| *at != p);
        self.changed.push((p, tile));
    }

    /// The faced tile, if it is one a field move works on.
    pub fn faced_obstacle(&self, maps: &dyn MapSource) -> Option<Tile> {
        let map = maps.map(&self.map)?;
        let t = self.tile(map, self.pos.step(self.facing));
        matches!(t, Tile::Cuttable | Tile::Boulder | Tile::Smashable).then_some(t)
    }

    /// Cuts down the faced small tree. Returns whether there was one.
    pub fn cut(&mut self, maps: &dyn MapSource) -> bool {
        if self.faced_obstacle(maps) != Some(Tile::Cuttable) {
            return false;
        }
        self.set_tile(self.pos.step(self.facing), Tile::Floor);
        true
    }

    /// Smashes the faced cracked rock and rolls the map's rock smash table
    /// (the table rate is the chance per rock; repels do not apply). `None`
    /// when no rock is faced, `Some(None)` when nothing hid behind it.
    pub fn smash(
        &mut self,
        maps: &dyn MapSource,
        rules: EncounterRules,
        rng: &mut Rng,
    ) -> Option<Option<(ContentId, u8)>> {
        if self.faced_obstacle(maps) != Some(Tile::Smashable) {
            return None;
        }
        self.set_tile(self.pos.step(self.facing), Tile::Floor);
        let Some(table) = maps
            .map(&self.map)
            .and_then(|m| m.table(EncounterMethod::RockSmash))
        else {
            return Some(None);
        };
        if !rng.percent(u32::from(table.rate)) {
            return Some(None);
        }
        Some(table.roll(
            EncounterRules {
                repel_level: None,
                ..rules
            },
            rng,
        ))
    }

    /// Whether the player surfs towards a waterfall.
    pub fn faces_waterfall(&self, maps: &dyn MapSource) -> bool {
        self.surfing
            && maps
                .map(&self.map)
                .is_some_and(|m| self.tile(m, self.pos.step(self.facing)) == Tile::Waterfall)
    }

    /// Crosses the faced waterfall while surfing: moves over all waterfall
    /// tiles in the facing direction onto the water behind them (concept
    /// §8.10). Returns whether the player moved; a waterfall without free
    /// water behind it cannot be crossed.
    pub fn cross_waterfall(&mut self, maps: &dyn MapSource, flags: &dyn Fn(&str) -> bool) -> bool {
        if !self.faces_waterfall(maps) {
            return false;
        }
        let Some(map) = maps.map(&self.map) else {
            return false;
        };
        let mut p = self.pos.step(self.facing);
        while map.inside(p) && self.tile(map, p) == Tile::Waterfall {
            p = p.step(self.facing);
        }
        if !map.inside(p) || !self.tile(map, p).surfable() || self.occupied(maps, flags, p) {
            return false;
        }
        self.pos = p;
        true
    }

    /// Whether the player faces a tree on a map with headbutt encounters.
    pub fn faces_headbutt_tree(&self, maps: &dyn MapSource) -> bool {
        maps.map(&self.map).is_some_and(|m| {
            m.table(EncounterMethod::Headbutt).is_some()
                && self.tile(m, self.pos.step(self.facing)) == Tile::Tree
        })
    }

    /// Shakes the faced tree and rolls the map's headbutt table (rate =
    /// chance per try; repels do not apply). `None` when no such tree is
    /// faced, `Some(None)` when nothing fell out.
    pub fn headbutt(
        &self,
        maps: &dyn MapSource,
        rules: EncounterRules,
        rng: &mut Rng,
    ) -> Option<Option<(ContentId, u8)>> {
        if !self.faces_headbutt_tree(maps) {
            return None;
        }
        let table = maps.map(&self.map)?.table(EncounterMethod::Headbutt)?;
        if !rng.percent(u32::from(table.rate)) {
            return Some(None);
        }
        Some(table.roll(
            EncounterRules {
                repel_level: None,
                ..rules
            },
            rng,
        ))
    }

    /// Gets on or off the bike. Only possible on outdoor maps and not
    /// while surfing. Returns the new state, or `None` when not allowed.
    pub fn toggle_bike(&mut self, maps: &dyn MapSource) -> Option<bool> {
        let outdoor = maps.map(&self.map)?.outdoor;
        if self.surfing || (!self.cycling && !outdoor) {
            return None;
        }
        self.cycling = !self.cycling;
        Some(self.cycling)
    }

    /// The water tile the player faces, if surfing could start there.
    pub fn surf_target(&self, maps: &dyn MapSource, flags: &dyn Fn(&str) -> bool) -> Option<Point> {
        let map = maps.map(&self.map)?;
        let p = self.pos.step(self.facing);
        (!self.surfing && self.tile(map, p).surfable() && !self.occupied(maps, flags, p))
            .then_some(p)
    }

    /// Moves onto the faced water and starts surfing.
    pub fn start_surf(&mut self, maps: &dyn MapSource, flags: &dyn Fn(&str) -> bool) -> bool {
        match self.surf_target(maps, flags) {
            Some(p) => {
                self.pos = p;
                self.surfing = true;
                self.cycling = false;
                true
            }
            None => false,
        }
    }

    /// Whether the player faces water (fishing).
    pub fn faces_water(&self, maps: &dyn MapSource) -> bool {
        maps.map(&self.map)
            .is_some_and(|m| self.tile(m, self.pos.step(self.facing)).surfable())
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
        if !self.faces_water(maps) || !rng.percent(rules.bite_chance(table.rate)) {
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
        maps.map(&self.map)
            .is_some_and(|m| self.tile(m, p).walkable())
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
        if !map.inside(target)
            && let Some(c) = map.connection(dir)
            && let Some(next) = maps.map(&c.map)
        {
            let arrival = c.arrival(self.pos, next);
            let tile = next.tile(arrival);
            let ok = tile.walkable() || (self.surfing && tile.surfable());
            if !ok || !next.inside(arrival) {
                return StepOutcome::Blocked;
            }
            let (surfing, cycling) = (self.surfing, self.cycling && next.outdoor);
            self.enter(c.map.clone(), arrival);
            self.surfing = surfing;
            self.cycling = cycling;
            return StepOutcome::Warped { map: c.map.clone() };
        }
        let tile = self.tile(map, target);
        if tile == Tile::Boulder && self.strength && !self.occupied(maps, flags, target) {
            let beyond = target.step(dir);
            if self.tile(map, beyond).walkable()
                && map.warp_at(beyond).is_none()
                && !self.occupied(maps, flags, beyond)
            {
                self.set_tile(target, Tile::Floor);
                self.set_tile(beyond, Tile::Boulder);
                return StepOutcome::Pushed;
            }
            return StepOutcome::Blocked;
        }
        let passable = tile.walkable() || (self.surfing && tile.surfable());
        if !passable || self.occupied(maps, flags, target) {
            return StepOutcome::Blocked;
        }
        self.pos = target;
        if self.surfing && !tile.surfable() {
            self.surfing = false;
        }
        if let Some(w) = map.warp_at(target) {
            let outdoor = maps.map(&w.map).is_some_and(|m| m.outdoor);
            let cycling = self.cycling && outdoor;
            self.enter(w.map.clone(), w.to);
            self.cycling = cycling;
            if let Some(f) = w.facing {
                self.facing = f;
            }
            return StepOutcome::Warped { map: w.map.clone() };
        }
        if let Some((npc, trainer)) = self.spotted_by(maps, flags) {
            self.approach(maps, &npc);
            return StepOutcome::Spotted { npc, trainer };
        }
        if let Some(method) = EncounterMethod::for_step(tile, self.surfing)
            && let Some(table) = map.table(method)
            && rng.percent(rules.step_chance(table.rate))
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
                if !self.tile(map, p).walkable() || self.occupied(maps, flags, p) {
                    break;
                }
            }
        }
        None
    }

    /// A trainer that spotted the player walks up next to them and the
    /// player turns towards it (concept §10).
    fn approach(&mut self, maps: &dyn MapSource, id: &str) {
        let Some(npc) = maps.map(&self.map).and_then(|m| m.npc(id)) else {
            return;
        };
        let (mut p, facing) = self.npc_place(npc);
        while p.step(facing) != self.pos {
            p = p.step(facing);
        }
        self.moved.insert(npc.id.clone(), (p, facing));
        self.facing = facing.opposite();
    }

    /// The NPC the player is facing, also across a counter.
    pub fn facing_npc<'a>(
        &self,
        maps: &'a dyn MapSource,
        flags: &'a dyn Fn(&str) -> bool,
    ) -> Option<&'a NpcDef> {
        let map = maps.map(&self.map)?;
        let mut p = self.pos.step(self.facing);
        if self.tile(map, p) == Tile::Counter {
            p = p.step(self.facing);
        }
        self.npcs(maps, flags).find(|n| self.npc_place(n).0 == p)
    }
}
