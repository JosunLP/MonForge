//! Overworld presentation: tile map, NPCs and player as placeholder
//! sprites, smooth grid movement, a following camera and an on-screen
//! direction pad for touch devices (concept §8.10, §12.1).

use crate::content::GameData;
use crate::session::{Command, Screen, Session};
use bevy::picking::events::PointerPress;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::{Button, observe};
use monforge_domain::ContentId;
use monforge_world::{Direction, MapSource, Point, Tile};

/// Size of one tile in world units.
pub const TILE: f32 = 48.0;
/// Seconds per step.
const STEP_TIME: f32 = 0.16;

/// Buffered walking input from keyboard, gamepad and the touch pad.
///
/// A short press queues exactly one step, even if it arrives while the
/// previous step is still animating; holding a direction walks on after
/// a short delay.
#[derive(Resource, Debug, Default)]
pub struct StepInput {
    /// One step requested by a press.
    pub queued: Option<Direction>,
    /// Direction currently held down (refreshed every frame).
    pub held: Option<Direction>,
    held_for: f32,
}

/// Holding longer than this walks continuously.
const REPEAT_DELAY: f32 = 0.2;

/// Visual movement of the player between two tiles.
#[derive(Resource, Debug, Default)]
pub struct PlayerMotion {
    from: Vec2,
    to: Vec2,
    progress: f32,
    /// Map and tile the animation is heading to.
    target: Option<(ContentId, Point)>,
}

impl PlayerMotion {
    /// The walk animation is still running.
    pub fn moving(&self) -> bool {
        self.progress < 1.0
    }

    fn position(&self) -> Vec2 {
        self.from.lerp(self.to, self.progress.clamp(0.0, 1.0))
    }
}

#[derive(Component)]
struct OverworldEntity;
#[derive(Component)]
struct MapTile;
#[derive(Component)]
struct NpcSprite;
#[derive(Component)]
struct PlayerSprite;
#[derive(Component)]
struct DirectionPad;
#[derive(Component)]
struct PadButton(Direction);

/// What is currently built in the scene.
#[derive(Resource, Default)]
struct Built {
    map: Option<ContentId>,
    version: u64,
}

fn world_pos(p: Point) -> Vec2 {
    Vec2::new(p.x as f32 * TILE, -(p.y as f32) * TILE)
}

fn tile_colors(tile: Tile, outdoor: bool) -> (Color, Option<Color>) {
    match tile {
        Tile::Floor if outdoor => (Color::srgb(0.47, 0.70, 0.40), None),
        Tile::Floor => (Color::srgb(0.80, 0.72, 0.58), None),
        Tile::Path => (Color::srgb(0.84, 0.76, 0.54), None),
        Tile::Grass => (
            Color::srgb(0.30, 0.58, 0.30),
            Some(Color::srgb(0.20, 0.44, 0.22)),
        ),
        Tile::Wall if outdoor => (
            Color::srgb(0.62, 0.36, 0.30),
            Some(Color::srgb(0.75, 0.48, 0.38)),
        ),
        Tile::Wall => (Color::srgb(0.33, 0.30, 0.38), None),
        Tile::Tree => (
            Color::srgb(0.38, 0.62, 0.34),
            Some(Color::srgb(0.12, 0.36, 0.18)),
        ),
        Tile::Water => (
            Color::srgb(0.27, 0.48, 0.86),
            Some(Color::srgb(0.38, 0.60, 0.92)),
        ),
        Tile::Door => (
            Color::srgb(0.43, 0.27, 0.15),
            Some(Color::srgb(0.30, 0.18, 0.10)),
        ),
        Tile::Counter => (Color::srgb(0.58, 0.44, 0.30), None),
        Tile::Cuttable => (
            Color::srgb(0.47, 0.70, 0.40),
            Some(Color::srgb(0.18, 0.46, 0.20)),
        ),
        Tile::Boulder => (
            Color::srgb(0.47, 0.70, 0.40),
            Some(Color::srgb(0.52, 0.50, 0.48)),
        ),
        Tile::Waterfall => (
            Color::srgb(0.55, 0.72, 0.95),
            Some(Color::srgb(0.90, 0.95, 1.00)),
        ),
        Tile::Smashable => (
            Color::srgb(0.47, 0.70, 0.40),
            Some(Color::srgb(0.62, 0.55, 0.45)),
        ),
    }
}

fn npc_color(look: &str) -> Color {
    match look {
        "professor" => Color::srgb(0.95, 0.95, 0.92),
        "guard" => Color::srgb(0.25, 0.35, 0.75),
        "parent" => Color::srgb(0.85, 0.45, 0.65),
        "assistant" => Color::srgb(0.40, 0.75, 0.80),
        "hiker" => Color::srgb(0.55, 0.40, 0.20),
        "twins" => Color::srgb(0.90, 0.75, 0.25),
        "item" => Color::srgb(0.90, 0.20, 0.25),
        "merchant" => Color::srgb(0.30, 0.70, 0.45),
        "elder" => Color::srgb(0.72, 0.62, 0.50),
        _ => Color::srgb(0.65, 0.55, 0.75),
    }
}

/// A body with a small marker showing the facing direction.
fn character(commands: &mut Commands, at: Vec2, color: Color, facing: Direction, z: f32) -> Entity {
    let (dx, dy) = facing.delta();
    let marker = Vec2::new(dx as f32, -(dy as f32)) * TILE * 0.22;
    commands
        .spawn((
            OverworldEntity,
            Sprite::from_color(color, Vec2::splat(TILE * 0.72)),
            Transform::from_translation(at.extend(z)),
            children![(
                Sprite::from_color(Color::srgb(0.08, 0.08, 0.10), Vec2::splat(TILE * 0.18)),
                Transform::from_translation(marker.extend(0.1)),
            )],
        ))
        .id()
}

#[allow(clippy::too_many_arguments)]
fn sync_scene(
    mut commands: Commands,
    session: Res<Session>,
    data: Res<GameData>,
    mut built: ResMut<Built>,
    mut motion: ResMut<PlayerMotion>,
    tiles: Query<Entity, With<MapTile>>,
    npcs: Query<Entity, With<NpcSprite>>,
    player: Query<Entity, With<PlayerSprite>>,
) {
    let Some(world) = &session.world else {
        return;
    };
    if built.version == session.world_version && built.map.as_ref() == Some(&world.map) {
        return;
    }
    let Some(map) = data.pack.map(&world.map) else {
        return;
    };
    if built.map.as_ref() != Some(&world.map) {
        for e in &tiles {
            commands.entity(e).despawn();
        }
        for y in 0..map.height() {
            for x in 0..map.width() {
                let p = Point::new(x, y);
                let (base, detail) = tile_colors(world.tile(map, p), map.outdoor);
                let mut tile = commands.spawn((
                    OverworldEntity,
                    MapTile,
                    Sprite::from_color(base, Vec2::splat(TILE)),
                    Transform::from_translation(world_pos(p).extend(0.0)),
                ));
                if let Some(d) = detail {
                    tile.with_child((
                        Sprite::from_color(d, Vec2::splat(TILE * 0.55)),
                        Transform::from_xyz(0.0, 0.0, 0.05),
                    ));
                }
            }
        }
        // Arriving on a new map: no walk animation.
        let at = world_pos(world.pos);
        *motion = PlayerMotion {
            from: at,
            to: at,
            progress: 1.0,
            target: Some((world.map.clone(), world.pos)),
        };
    }
    for e in npcs.iter().chain(player.iter()) {
        commands.entity(e).despawn();
    }
    for npc in &map.npcs {
        if !npc.visible(&|f| session.flag(f)) {
            continue;
        }
        let (at, facing) = world.npc_place(npc);
        let e = character(
            &mut commands,
            world_pos(at),
            npc_color(&npc.look),
            facing,
            1.0,
        );
        commands.entity(e).insert(NpcSprite);
    }
    let e = character(
        &mut commands,
        motion.position(),
        Color::srgb(0.88, 0.22, 0.22),
        world.facing,
        2.0,
    );
    commands.entity(e).insert(PlayerSprite);
    if world.in_darkness(&data.pack) {
        // Dark map: black panels around a 3×3 window that follows the player.
        let far = TILE * 200.0;
        let window = TILE * 1.5;
        for (x, y, w, h) in [
            (0.0, window + far / 2.0, far, far),
            (0.0, -window - far / 2.0, far, far),
            (window + far / 2.0, 0.0, far, window * 2.0),
            (-window - far / 2.0, 0.0, far, window * 2.0),
        ] {
            commands.entity(e).with_child((
                Sprite::from_color(Color::BLACK, Vec2::new(w, h)),
                Transform::from_xyz(x, y, 5.0),
            ));
        }
    }
    built.map = Some(world.map.clone());
    built.version = session.world_version;
}

fn animate_player(
    time: Res<Time>,
    session: Res<Session>,
    mut motion: ResMut<PlayerMotion>,
    mut player: Query<&mut Transform, With<PlayerSprite>>,
    mut camera: Query<&mut Transform, (With<Camera2d>, Without<PlayerSprite>)>,
    windows: Query<&Window>,
    scale: Res<UiScale>,
) {
    let Some(world) = &session.world else {
        return;
    };
    let target = (world.map.clone(), world.pos);
    if motion.target.as_ref() != Some(&target) {
        let to = world_pos(world.pos);
        let from = motion.position();
        let same_map = motion.target.as_ref().is_some_and(|(m, _)| *m == world.map);
        *motion = PlayerMotion {
            from: if same_map && from.distance(to) <= TILE * 1.01 {
                from
            } else {
                to
            },
            to,
            progress: 0.0,
            target: Some(target),
        };
    }
    if motion.moving() {
        // Riding a bike walks at double speed.
        let step = if world.cycling {
            STEP_TIME / 2.0
        } else {
            STEP_TIME
        };
        motion.progress = (motion.progress + time.delta_secs() / step).min(1.0);
    }
    let pos = motion.position();
    for mut t in &mut player {
        t.translation.x = pos.x;
        t.translation.y = pos.y;
    }
    // Keep the player in the upper part of the screen, above the menu.
    let offset = windows
        .iter()
        .next()
        .map_or(0.0, |w| w.height() * 0.18 / scale.0.max(0.1));
    for mut c in &mut camera {
        c.translation.x = pos.x;
        c.translation.y = pos.y - offset;
    }
}

fn visibility(
    session: Res<Session>,
    mut entities: Query<&mut Visibility, With<OverworldEntity>>,
    mut pad: Query<&mut Node, With<DirectionPad>>,
) {
    let show = session.screen == Screen::Overworld;
    let v = if show {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut vis in &mut entities {
        if *vis != v {
            *vis = v;
        }
    }
    for mut node in &mut pad {
        let d = if show { Display::Grid } else { Display::None };
        if node.display != d {
            node.display = d;
        }
    }
}

fn spawn_pad(mut commands: Commands) {
    let button = |dir: Direction, label: &str, column: i16, row: i16| {
        (
            PadButton(dir),
            observe(move |_: On<PointerPress>, mut input: ResMut<StepInput>| {
                input.queued = Some(dir);
            }),
            Button,
            Hovered::default(),
            Node {
                width: px(64),
                height: px(64),
                grid_column: GridPlacement::start(column),
                grid_row: GridPlacement::start(row),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.1, 0.1, 0.14, 0.65)),
            children![(
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(26.0),
                    ..default()
                },
                TextColor(Color::WHITE),
            )],
        )
    };
    commands.spawn((
        DirectionPad,
        // Above the full-screen UI root, which would otherwise take the
        // pointer events.
        GlobalZIndex(10),
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            right: px(24),
            top: px(64),
            grid_template_columns: RepeatedGridTrack::px(3, 64.0),
            grid_template_rows: RepeatedGridTrack::px(3, 64.0),
            column_gap: px(4),
            row_gap: px(4),
            ..default()
        },
        children![
            button(Direction::Up, "^", 2, 1),
            button(Direction::Left, "<", 1, 2),
            button(Direction::Right, ">", 3, 2),
            button(Direction::Down, "v", 2, 3),
        ],
    ));
}

/// Held pad buttons count as a held direction.
fn pad_held(buttons: Query<&PadButton, With<Pressed>>, mut input: ResMut<StepInput>) {
    if input.held.is_none() {
        input.held = buttons.iter().next().map(|b| b.0);
    }
}

/// Turns buffered input into steps once the previous step finished.
fn drive_steps(
    time: Res<Time>,
    session: Res<Session>,
    motion: Res<PlayerMotion>,
    mut input: ResMut<StepInput>,
    mut out: MessageWriter<Command>,
) {
    if input.held.is_some() {
        input.held_for += time.delta_secs();
    } else {
        input.held_for = 0.0;
    }
    if !session.can_walk() {
        input.queued = None;
    } else if !motion.moving() {
        let repeat = input.held.filter(|_| input.held_for >= REPEAT_DELAY);
        if let Some(dir) = input.queued.take().or(repeat) {
            out.write(Command::Step(dir));
        }
    }
    // `held` is re-sampled by the input systems every frame.
    input.held = None;
}

pub struct OverworldPlugin;

impl Plugin for OverworldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayerMotion>()
            .init_resource::<StepInput>()
            .init_resource::<Built>()
            .add_systems(Startup, spawn_pad)
            .add_systems(
                Update,
                (
                    sync_scene,
                    animate_player,
                    visibility,
                    pad_held.after(crate::input::navigate_system()),
                    drive_steps.after(pad_held),
                )
                    .chain(),
            );
    }
}
