use crate::script::Step;
use monforge_domain::{ContentId, Rod, TimeOfDay};
use monforge_rules::Rng;
use serde::{Deserialize, Serialize};

/// Grid direction; `Down` is towards larger `y`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Up,
    #[default]
    Down,
    Left,
    Right,
}

impl Direction {
    pub const ALL: [Direction; 4] = [
        Direction::Up,
        Direction::Down,
        Direction::Left,
        Direction::Right,
    ];

    pub const fn delta(self) -> (i32, i32) {
        match self {
            Direction::Up => (0, -1),
            Direction::Down => (0, 1),
            Direction::Left => (-1, 0),
            Direction::Right => (1, 0),
        }
    }

    pub const fn opposite(self) -> Self {
        match self {
            Direction::Up => Direction::Down,
            Direction::Down => Direction::Up,
            Direction::Left => Direction::Right,
            Direction::Right => Direction::Left,
        }
    }
}

/// Tile kinds of the map legend.
///
/// | Char | Tile |
/// |---|---|
/// | `.` | floor / ground |
/// | `,` | path (floor, drawn differently) |
/// | `"` | tall grass (walkable, wild encounters) |
/// | `#` | wall |
/// | `T` | tree |
/// | `~` | water |
/// | `D` | door (walkable, usually a warp) |
/// | `=` | counter (blocks, NPCs behind it can be talked to) |
/// | `c` | small tree (blocks, can be cut down with a cut field move) |
/// | `O` | boulder (blocks, can be pushed with a strength field move) |
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tile {
    Floor,
    Path,
    Grass,
    Wall,
    Tree,
    Water,
    Door,
    Counter,
    Cuttable,
    Boulder,
    /// A cracked rock, broken by rock smash.
    Smashable,
    /// A waterfall: only crossed with the waterfall field move while
    /// surfing (Gen 2+).
    Waterfall,
}

impl Tile {
    pub const fn from_char(c: char) -> Option<Tile> {
        Some(match c {
            '.' => Tile::Floor,
            ',' => Tile::Path,
            '"' => Tile::Grass,
            '#' => Tile::Wall,
            'T' => Tile::Tree,
            '~' => Tile::Water,
            'D' => Tile::Door,
            '=' => Tile::Counter,
            'c' => Tile::Cuttable,
            'O' => Tile::Boulder,
            'r' => Tile::Smashable,
            'W' => Tile::Waterfall,
            _ => return None,
        })
    }

    /// Water can be crossed while surfing.
    pub const fn surfable(self) -> bool {
        matches!(self, Tile::Water)
    }

    pub const fn walkable(self) -> bool {
        matches!(self, Tile::Floor | Tile::Path | Tile::Grass | Tile::Door)
    }
}

/// A point on a map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub const fn step(self, dir: Direction) -> Self {
        let (dx, dy) = dir.delta();
        Self::new(self.x + dx, self.y + dy)
    }
}

/// Entering `at` moves the player to `to` on map `map`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Warp {
    pub at: Point,
    pub map: ContentId,
    pub to: Point,
    /// Facing after the warp; keeps the walking direction when omitted.
    #[serde(default)]
    pub facing: Option<Direction>,
}

/// Walking off the map edge on `side` continues on `map` without a warp
/// (concept §8.10). `offset` shifts the neighbour along the shared edge:
/// a tile at `x` (top/bottom) or `y` (left/right) continues at
/// `x - offset` / `y - offset` on the neighbour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Connection {
    pub side: Direction,
    pub map: ContentId,
    #[serde(default)]
    pub offset: i32,
}

impl Connection {
    /// Where a player leaving `from` across this edge arrives on `target`.
    pub fn arrival(&self, from: Point, target: &MapDef) -> Point {
        match self.side {
            Direction::Up => Point::new(from.x - self.offset, target.height() - 1),
            Direction::Down => Point::new(from.x - self.offset, 0),
            Direction::Left => Point::new(target.width() - 1, from.y - self.offset),
            Direction::Right => Point::new(0, from.y - self.offset),
        }
    }
}

/// A non-player character or object on a map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NpcDef {
    /// Unique within the map.
    pub id: String,
    pub at: Point,
    #[serde(default)]
    pub facing: Direction,
    /// Appearance key for the presentation layer.
    #[serde(default)]
    pub look: String,
    /// Script run when the player talks to the NPC.
    #[serde(default)]
    pub script: Vec<Step>,
    /// Makes the NPC a trainer who challenges the player on sight.
    #[serde(default)]
    pub trainer: Option<ContentId>,
    /// Tiles a trainer can see in its facing direction.
    #[serde(default = "default_sight")]
    pub sight: u8,
    /// Script after the trainer was defeated (replaces `script`).
    #[serde(default)]
    pub after_defeat: Vec<Step>,
    /// Only present while this flag is set.
    #[serde(default)]
    pub visible_if: Option<String>,
    /// Hidden once this flag is set.
    #[serde(default)]
    pub hidden_if: Option<String>,
}

const fn default_sight() -> u8 {
    4
}

impl NpcDef {
    /// Whether the NPC is present for the given flags.
    pub fn visible(&self, flags: &dyn Fn(&str) -> bool) -> bool {
        self.visible_if.as_deref().is_none_or(flags)
            && !self.hidden_if.as_deref().is_some_and(flags)
    }
}

/// One weighted entry of an encounter table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EncounterSlot {
    pub species: ContentId,
    pub min_level: u8,
    pub max_level: u8,
    pub weight: u16,
    /// Times of day the slot is active (Gen 2+); empty means always.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub time: Vec<TimeOfDay>,
    /// Seasons the slot is active in (Black/White, Black 2/White 2); empty
    /// means always.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seasons: Vec<crate::Season>,
    /// Only active while the map has a swarm (Gen 2+, concept §8.7).
    #[serde(default, skip_serializing_if = "is_false")]
    pub swarm: bool,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(b: &bool) -> bool {
    !*b
}

impl EncounterSlot {
    pub fn active_at(&self, time: TimeOfDay) -> bool {
        self.time.is_empty() || self.time.contains(&time)
    }

    /// Active under these rules: time of day and swarm.
    pub fn active(&self, rules: &EncounterRules) -> bool {
        self.active_at(rules.time)
            && (!self.swarm || rules.swarm)
            && (self.seasons.is_empty() || self.seasons.contains(&rules.season))
    }
}

/// The map with today's swarm: one of the maps with swarm slots, chosen
/// deterministically from the game day (concept §8.7). Maps are taken in
/// the given order (content id order).
pub fn swarm_map<'a>(
    maps: impl IntoIterator<Item = &'a MapDef>,
    day: u64,
) -> Option<&'a ContentId> {
    let candidates: Vec<&ContentId> = maps
        .into_iter()
        .filter(|m| m.tables().any(|t| t.slots.iter().any(|s| s.swarm)))
        .map(|m| &m.id)
        .collect();
    if candidates.is_empty() {
        return None;
    }
    let pick = Rng::new(day, 0x5_7a_12).below(candidates.len() as u32);
    candidates.get(pick as usize).copied()
}

/// How a wild encounter is started (concept §8.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EncounterMethod {
    /// Every step in tall grass.
    #[default]
    Grass,
    /// Every step on floor or path tiles (caves, dungeons).
    Cave,
    /// Every step on water while surfing.
    Surf,
    OldRod,
    GoodRod,
    SuperRod,
    /// Behind a smashed rock (Gen 2+); the rate is the chance per rock.
    RockSmash,
    /// Shaken out of a tree (Johto editions); the rate is the chance per
    /// try.
    Headbutt,
}

impl EncounterMethod {
    pub const fn for_rod(rod: Rod) -> Self {
        match rod {
            Rod::Old => Self::OldRod,
            Rod::Good => Self::GoodRod,
            Rod::Super => Self::SuperRod,
        }
    }

    pub const fn is_fishing(self) -> bool {
        matches!(self, Self::OldRod | Self::GoodRod | Self::SuperRod)
    }

    /// The method that applies to a step onto `tile`.
    pub const fn for_step(tile: Tile, surfing: bool) -> Option<Self> {
        match tile {
            Tile::Grass => Some(Self::Grass),
            Tile::Water if surfing => Some(Self::Surf),
            Tile::Floor | Tile::Path => Some(Self::Cave),
            _ => None,
        }
    }
}

/// Wild encounters of one method (concept §8.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EncounterTable {
    #[serde(default)]
    pub method: EncounterMethod,
    /// Chance per step in percent; for fishing the chance of a bite.
    pub rate: u8,
    pub slots: Vec<EncounterSlot>,
}

/// How the lead creature's ability shapes wild encounters (concept §8.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LeadEncounter {
    #[default]
    None,
    /// Half of the encounters are at the slot's highest level.
    HighLevel,
    /// Encounters at least five levels below the lead (`lead_level`) are
    /// avoided half of the time.
    AvoidWeak,
}

/// Inputs to an encounter check besides the map (concept §8.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncounterRules {
    pub time: TimeOfDay,
    /// Active repel: wild creatures below this level do not appear.
    pub repel_level: Option<u8>,
    /// Step encounter rate in percent of the table's rate (100 = as is),
    /// e.g. from the lead creature's ability. Not used for fishing.
    pub rate_percent: u16,
    /// The map has a swarm: swarm slots are active.
    pub swarm: bool,
    /// The current season (only seasonal slots care).
    pub season: crate::Season,
    /// The lead's ability effect on levels and weak encounters.
    pub lead: LeadEncounter,
    /// The lead's level (for [`LeadEncounter::AvoidWeak`]).
    pub lead_level: u8,
    /// Species the lead's ability attracts (static-/magnet-pull-like: all
    /// species of one type). When the table has active slots of them, half
    /// of the encounters are picked among those slots only.
    pub favored: Vec<ContentId>,
    /// Fishing bite chance in percent of the table's rate (100 = as is),
    /// e.g. from the lead creature's ability; capped at 100 %.
    pub bite_percent: u16,
}

impl Default for EncounterRules {
    fn default() -> Self {
        Self {
            time: TimeOfDay::Day,
            repel_level: None,
            rate_percent: 100,
            swarm: false,
            season: crate::Season::Spring,
            lead: LeadEncounter::None,
            lead_level: 0,
            favored: Vec::new(),
            bite_percent: 100,
        }
    }
}

impl EncounterRules {
    /// Chance per step in percent for a table rate, scaled by
    /// `rate_percent` (integer, capped at 100).
    pub fn step_chance(&self, rate: u8) -> u32 {
        (u32::from(rate) * u32::from(self.rate_percent) / 100).min(100)
    }

    /// Chance in percent that something bites for a fishing table rate,
    /// scaled by `bite_percent` (integer, capped at 100).
    pub fn bite_chance(&self, rate: u8) -> u32 {
        (u32::from(rate) * u32::from(self.bite_percent) / 100).min(100)
    }
}

impl EncounterTable {
    /// Picks a slot active at `rules.time` and a level. Does not roll the
    /// rate. A repelled result is `None` (the roll still happens, so the
    /// random stream does not depend on the repel).
    pub fn roll(&self, rules: EncounterRules, rng: &mut Rng) -> Option<(ContentId, u8)> {
        let favored = |s: &&EncounterSlot| rules.favored.contains(&s.species);
        // The lead's attraction rolls only when it can matter.
        let only_favored = self
            .slots
            .iter()
            .filter(|s| s.active(&rules))
            .any(|s| favored(&s))
            && rng.below(2) == 0;
        let active = || {
            self.slots
                .iter()
                .filter(|s| s.active(&rules))
                .filter(move |s| !only_favored || favored(s))
        };
        let total: u32 = active().map(|s| u32::from(s.weight)).sum();
        if total == 0 {
            return None;
        }
        let mut roll = rng.below(total);
        for slot in active() {
            let w = u32::from(slot.weight);
            if roll < w {
                let (lo, hi) = (slot.min_level, slot.max_level.max(slot.min_level));
                let mut level = rng.range_inclusive(u32::from(lo), u32::from(hi)) as u8;
                // The lead's ability rolls only when it can matter, so the
                // random stream without such a lead stays unchanged.
                match rules.lead {
                    LeadEncounter::HighLevel if lo < hi && rng.below(2) == 0 => level = hi,
                    LeadEncounter::AvoidWeak
                        if u16::from(level) + 5 <= u16::from(rules.lead_level)
                            && rng.below(2) == 0 =>
                    {
                        return None;
                    }
                    _ => {}
                }
                if rules.repel_level.is_some_and(|min| level < min) {
                    return None;
                }
                return Some((slot.species.clone(), level));
            }
            roll -= w;
        }
        None
    }
}

/// A map definition (content).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapDef {
    pub id: ContentId,
    pub name: String,
    /// Rows of legend characters; all rows have the same length.
    pub tiles: Vec<String>,
    #[serde(default)]
    pub warps: Vec<Warp>,
    #[serde(default)]
    pub npcs: Vec<NpcDef>,
    /// Grass table (or any method via `method`).
    #[serde(default)]
    pub encounters: Option<EncounterTable>,
    /// Further tables: cave, surf and fishing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub encounter_tables: Vec<EncounterTable>,
    /// Outdoor maps use daylight colours and allow escaping items and
    /// cycling.
    #[serde(default)]
    pub outdoor: bool,
    /// Neighbouring maps reached by walking off an edge.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub connections: Vec<Connection>,
    /// Landing point for flying (concept §8.10): the map becomes a fly
    /// destination once visited.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fly_point: Option<Point>,
    /// A dark cave: only the player's surroundings are visible until a
    /// flash field move lights it (Gen 1–4).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dark: bool,
    /// Overworld weather: battles here start in it (Gen 3+), and rain
    /// enables rain evolutions (concept §8.10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather: Option<monforge_domain::Weather>,
}

impl MapDef {
    pub fn width(&self) -> i32 {
        self.tiles.first().map_or(0, |r| r.chars().count() as i32)
    }

    pub fn height(&self) -> i32 {
        self.tiles.len() as i32
    }

    /// The tile at a point; outside the map counts as wall.
    pub fn tile(&self, p: Point) -> Tile {
        if p.x < 0 || p.y < 0 {
            return Tile::Wall;
        }
        self.tiles
            .get(p.y as usize)
            .and_then(|row| row.chars().nth(p.x as usize))
            .and_then(Tile::from_char)
            .unwrap_or(Tile::Wall)
    }

    pub fn connection(&self, side: Direction) -> Option<&Connection> {
        self.connections.iter().find(|c| c.side == side)
    }

    pub fn inside(&self, p: Point) -> bool {
        p.x >= 0 && p.y >= 0 && p.x < self.width() && p.y < self.height()
    }

    pub fn warp_at(&self, p: Point) -> Option<&Warp> {
        self.warps.iter().find(|w| w.at == p)
    }

    /// All encounter tables of the map.
    pub fn tables(&self) -> impl Iterator<Item = &EncounterTable> {
        self.encounters.iter().chain(&self.encounter_tables)
    }

    /// The first table for a method.
    pub fn table(&self, method: EncounterMethod) -> Option<&EncounterTable> {
        self.tables().find(|t| t.method == method)
    }

    pub fn npc(&self, id: &str) -> Option<&NpcDef> {
        self.npcs.iter().find(|n| n.id == id)
    }
}
