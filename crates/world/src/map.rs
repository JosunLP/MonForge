use crate::script::Step;
use monforge_domain::ContentId;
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
            _ => return None,
        })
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
}

/// Wild encounters in tall grass (concept §8.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EncounterTable {
    /// Chance per step on a grass tile, in percent.
    pub rate: u8,
    pub slots: Vec<EncounterSlot>,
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
    #[serde(default)]
    pub encounters: Option<EncounterTable>,
    /// Outdoor maps use daylight colours and allow escaping items.
    #[serde(default)]
    pub outdoor: bool,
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

    pub fn warp_at(&self, p: Point) -> Option<&Warp> {
        self.warps.iter().find(|w| w.at == p)
    }

    pub fn npc(&self, id: &str) -> Option<&NpcDef> {
        self.npcs.iter().find(|n| n.id == id)
    }
}
