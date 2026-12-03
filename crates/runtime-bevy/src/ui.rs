//! Battle and menu presentation built with `bevy_ui` (concept §12).
//!
//! The UI is a pure view of [`Session`]: it never mutates game state and
//! only emits [`Command`]s. Creature graphics are placeholder shapes in
//! the colour of their first type; real sprites arrive with the asset
//! pipeline.

use crate::audio::{PlaySfx, Sfx};
use crate::content::GameData;
use crate::input::{MENU_COLUMNS, MenuCursor};
use crate::platform::PlatformKind;
use crate::session::{Command, Presented, Screen, Session};
use crate::text;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::{Activate, Button, observe};
use monforge_battle::{BattleEvent, Position};
use monforge_domain::{Dex, Type};

const BG: Color = Color::srgb(0.07, 0.08, 0.11);
const PANEL: Color = Color::srgb(0.13, 0.15, 0.20);
const BUTTON: Color = Color::srgb(0.20, 0.23, 0.31);
const BUTTON_HOVER: Color = Color::srgb(0.27, 0.31, 0.42);
const BUTTON_PRESSED: Color = Color::srgb(0.35, 0.55, 0.40);
const BUTTON_DISABLED: Color = Color::srgb(0.14, 0.15, 0.18);
const TEXT: Color = Color::srgb(0.93, 0.94, 0.96);
const MUTED: Color = Color::srgb(0.60, 0.63, 0.70);

#[derive(Component)]
struct SlotCard(Position);
#[derive(Component)]
struct SlotSprite(Position);
#[derive(Component)]
struct SlotLabel(Position);
#[derive(Component)]
struct SlotHpFill(Position);
#[derive(Component)]
struct SlotHpText(Position);
#[derive(Component)]
struct LogText;
#[derive(Component)]
struct PromptText;
#[derive(Component)]
struct MenuRoot;
#[derive(Component)]
struct MenuButton(usize);
#[derive(Component)]
struct Field;
#[derive(Component)]
struct TitleBanner;
#[derive(Component)]
struct HeaderText;
#[derive(Component)]
struct Subtitle;

/// Smoothly animated HP per position and hit flashes.
#[derive(Resource, Default)]
struct Animations {
    shown_hp: std::collections::HashMap<Position, f32>,
    flash: std::collections::HashMap<Position, f32>,
}

fn type_color(t: Type) -> Color {
    match t {
        Type::Normal => Color::srgb(0.66, 0.65, 0.48),
        Type::Fire => Color::srgb(0.93, 0.51, 0.19),
        Type::Water => Color::srgb(0.39, 0.56, 0.94),
        Type::Electric => Color::srgb(0.97, 0.82, 0.17),
        Type::Grass => Color::srgb(0.48, 0.78, 0.30),
        Type::Ice => Color::srgb(0.59, 0.85, 0.84),
        Type::Fighting => Color::srgb(0.76, 0.18, 0.16),
        Type::Poison => Color::srgb(0.64, 0.24, 0.63),
        Type::Ground => Color::srgb(0.89, 0.75, 0.40),
        Type::Flying => Color::srgb(0.66, 0.56, 0.95),
        Type::Psychic => Color::srgb(0.98, 0.33, 0.53),
        Type::Bug => Color::srgb(0.65, 0.73, 0.10),
        Type::Rock => Color::srgb(0.71, 0.63, 0.21),
        Type::Ghost => Color::srgb(0.45, 0.34, 0.59),
        Type::Dragon => Color::srgb(0.44, 0.21, 0.99),
        Type::Dark => Color::srgb(0.44, 0.34, 0.27),
        Type::Steel => Color::srgb(0.72, 0.72, 0.81),
        Type::Fairy => Color::srgb(0.84, 0.52, 0.68),
    }
}

fn font(size: f32) -> TextFont {
    TextFont {
        font_size: FontSize::Px(size),
        ..default()
    }
}

fn slot_card(pos: Position) -> impl Bundle {
    let sprite = (
        SlotSprite(pos),
        Node {
            width: px(84),
            height: px(84),
            border_radius: BorderRadius::all(px(42)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(MUTED),
        children![(Text::new(""), font(30.0), TextColor(Color::BLACK))],
    );
    let info = (
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            width: px(220),
            ..default()
        },
        children![
            (SlotLabel(pos), Text::new(""), font(18.0), TextColor(TEXT)),
            (
                Node {
                    width: percent(100),
                    height: px(10),
                    border_radius: BorderRadius::all(px(5)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.05, 0.05, 0.07)),
                children![(
                    SlotHpFill(pos),
                    Node {
                        width: percent(100),
                        height: percent(100),
                        border_radius: BorderRadius::all(px(5)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.30, 0.85, 0.45)),
                )],
            ),
            (SlotHpText(pos), Text::new(""), font(14.0), TextColor(MUTED)),
        ],
    );
    (
        SlotCard(pos),
        Node {
            display: Display::None,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(14),
            padding: UiRect::all(px(10)),
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        BackgroundColor(PANEL),
        children![sprite, info],
    )
}

fn setup(mut commands: Commands, data: Res<GameData>) {
    commands.spawn(Camera2d);
    let row = |side: u8, justify| {
        (
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Row,
                justify_content: justify,
                column_gap: px(16),
                flex_wrap: FlexWrap::Wrap,
                row_gap: px(8),
                ..default()
            },
            children![
                slot_card(Position::new(side, 0)),
                slot_card(Position::new(side, 1)),
                slot_card(Position::new(side, 2))
            ],
        )
    };
    commands.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(px(16)),
            row_gap: px(10),
            ..default()
        },
        // Transparent so the overworld scene shows through; panels have
        // their own backgrounds.
        children![
            (
                HeaderText,
                Text::new(data.title.clone()),
                font(16.0),
                TextColor(MUTED),
            ),
            (
                Field,
                Node {
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                },
                children![
                    row(1, JustifyContent::FlexEnd),
                    (
                        TitleBanner,
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: px(8),
                            ..default()
                        },
                        children![
                            (Text::new("MonForge"), font(64.0), TextColor(TEXT)),
                            (Subtitle, Text::new(""), font(18.0), TextColor(MUTED),),
                        ],
                    ),
                    row(0, JustifyContent::FlexStart),
                ],
            ),
            (
                Node {
                    min_height: px(78),
                    padding: UiRect::all(px(10)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(PANEL),
                children![(LogText, Text::new(""), font(17.0), TextColor(TEXT))],
            ),
            (PromptText, Text::new(""), font(17.0), TextColor(MUTED)),
            (
                MenuRoot,
                Node {
                    display: Display::Grid,
                    grid_template_columns: RepeatedGridTrack::flex(MENU_COLUMNS as u16, 1.0),
                    column_gap: px(10),
                    row_gap: px(10),
                    ..default()
                },
            ),
        ],
    ));
}

fn rebuild_menu(
    mut commands: Commands,
    session: Res<Session>,
    root: Single<Entity, With<MenuRoot>>,
    mut seen: Local<Option<u64>>,
) {
    if *seen == Some(session.menu_version) {
        return;
    }
    *seen = Some(session.menu_version);
    let root = *root;
    commands.entity(root).despawn_related::<Children>();
    let height = if PlatformKind::current().touch_first() {
        64
    } else {
        48
    };
    for (i, entry) in session.menu.iter().enumerate() {
        let enabled = entry.enabled;
        commands.spawn((
            ChildOf(root),
            MenuButton(i),
            Button,
            Hovered::default(),
            Node {
                height: px(height),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BorderColor::all(Color::NONE),
            BackgroundColor(if enabled { BUTTON } else { BUTTON_DISABLED }),
            observe(
                move |_: On<Activate>,
                      mut out: MessageWriter<Command>,
                      mut sfx: MessageWriter<PlaySfx>| {
                    if enabled {
                        out.write(Command::Choose(i));
                        sfx.write(PlaySfx(Sfx::Select));
                    }
                },
            ),
            children![(
                Text::new(entry.label.clone()),
                font(18.0),
                TextColor(if enabled { TEXT } else { MUTED }),
            )],
        ));
    }
}

fn style_buttons(
    session: Res<Session>,
    cursor: Res<MenuCursor>,
    mut buttons: Query<(
        &MenuButton,
        &Hovered,
        Has<Pressed>,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    let idle = session.is_idle();
    for (b, hovered, pressed, mut bg, mut border) in &mut buttons {
        let enabled = idle && session.menu.get(b.0).is_some_and(|e| e.enabled);
        *bg = BackgroundColor(match (enabled, pressed, hovered.get()) {
            (false, _, _) => BUTTON_DISABLED,
            (true, true, _) => BUTTON_PRESSED,
            (true, false, true) => BUTTON_HOVER,
            _ => BUTTON,
        });
        border.set_all(if enabled && cursor.0 == b.0 {
            TEXT
        } else {
            Color::NONE
        });
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_field(
    time: Res<Time>,
    session: Res<Session>,
    data: Res<GameData>,
    mut anim: ResMut<Animations>,
    mut presented: MessageReader<Presented>,
    mut cards: Query<(&SlotCard, &mut Node), Without<SlotHpFill>>,
    mut sprites: Query<(&SlotSprite, &mut BackgroundColor, &Children), Without<SlotHpFill>>,
    mut labels: Query<(&SlotLabel, &mut Text), Without<SlotHpText>>,
    mut hp_texts: Query<(&SlotHpText, &mut Text), Without<SlotLabel>>,
    mut fills: Query<(&SlotHpFill, &mut Node, &mut BackgroundColor), Without<SlotCard>>,
    mut sprite_letters: Query<&mut Text, (Without<SlotLabel>, Without<SlotHpText>)>,
) {
    for Presented(e) in presented.read() {
        if let BattleEvent::Damaged { target, .. } = e {
            anim.flash.insert(*target, 0.35);
        }
    }
    let dt = time.delta_secs();
    let in_battle = matches!(session.screen, Screen::Battle | Screen::Result);
    for (card, mut node) in &mut cards {
        let show = in_battle && session.field.contains_key(&card.0);
        node.display = if show { Display::Flex } else { Display::None };
    }
    for (sprite, mut bg, children) in &mut sprites {
        let Some(view) = session.field.get(&sprite.0) else {
            continue;
        };
        let ty = data
            .pack
            .species(&view.species)
            .and_then(|s| s.types.first().copied())
            .unwrap_or(Type::Normal);
        let flash = anim.flash.get(&sprite.0).copied().unwrap_or(0.0);
        let base = type_color(ty);
        let color = if view.fainted {
            base.with_alpha(0.25)
        } else if flash > 0.0 && (flash * 20.0) as i32 % 2 == 0 {
            Color::WHITE
        } else {
            base
        };
        *bg = BackgroundColor(color);
        if let Some(&child) = children.first()
            && let Ok(mut letter) = sprite_letters.get_mut(child)
        {
            **letter = view.name.chars().next().unwrap_or('?').to_string();
        }
    }
    for v in anim.flash.values_mut() {
        *v = (*v - dt).max(0.0);
    }
    for (label, mut t) in &mut labels {
        if let Some(view) = session.field.get(&label.0) {
            let status = view
                .status
                .map(|s| format!("  [{}]", text::status_name(&data.pack, s)))
                .unwrap_or_default();
            let level = text::tf(&data.pack, "ui.level", &[("level", &view.level)]);
            **t = format!("{}  {level}{status}", view.name);
        }
    }
    for (fill, mut node, mut bg) in &mut fills {
        let Some(view) = session.field.get(&fill.0) else {
            continue;
        };
        let target = f32::from(view.hp);
        let shown = anim.shown_hp.entry(fill.0).or_insert(target);
        // Drain at a fixed rate so damage is readable.
        let speed = (f32::from(view.max_hp) * 1.5).max(20.0) * dt;
        if (*shown - target).abs() <= speed {
            *shown = target;
        } else if *shown > target {
            *shown -= speed;
        } else {
            *shown += speed;
        }
        let frac = (*shown / f32::from(view.max_hp.max(1))).clamp(0.0, 1.0);
        node.width = percent(frac * 100.0);
        *bg = BackgroundColor(if frac > 0.5 {
            Color::srgb(0.30, 0.85, 0.45)
        } else if frac > 0.2 {
            Color::srgb(0.95, 0.78, 0.25)
        } else {
            Color::srgb(0.92, 0.30, 0.28)
        });
    }
    for (t, mut text) in &mut hp_texts {
        if let Some(view) = session.field.get(&t.0) {
            let shown = anim
                .shown_hp
                .get(&t.0)
                .map_or(view.hp, |v| v.round() as u16);
            **text = text::tf(
                &data.pack,
                "ui.hp",
                &[("hp", &shown), ("max", &view.max_hp)],
            );
        }
    }
    if session.screen == Screen::Title {
        anim.shown_hp.clear();
    }
}

fn update_title(
    session: Res<Session>,
    data: Res<GameData>,
    mut banner: Single<&mut Node, With<TitleBanner>>,
    mut header: Single<&mut Text, (With<HeaderText>, Without<Subtitle>)>,
    mut subtitle: Single<&mut Text, (With<Subtitle>, Without<HeaderText>)>,
) {
    let show = session.screen == Screen::Title;
    let display = if show { Display::Flex } else { Display::None };
    if banner.display != display {
        banner.display = display;
    }
    let text = if session.screen == Screen::Overworld {
        session.map_name(&data)
    } else {
        text::tf(
            &data.pack,
            "ui.title.header",
            &[
                ("title", &data.title),
                ("platform", &PlatformKind::current().name()),
            ],
        )
    };
    let sub = text::t(&data.pack, "ui.title.subtitle");
    if subtitle.0 != sub {
        subtitle.0 = sub;
    }
    if header.0 != text {
        header.0 = text;
    }
}

fn update_texts(
    session: Res<Session>,
    data: Res<GameData>,
    mut log: Single<&mut Text, With<LogText>>,
    mut prompt: Single<&mut Text, (With<PromptText>, Without<LogText>)>,
) {
    let lines: Vec<&str> = session
        .log
        .iter()
        .rev()
        .take(3)
        .map(String::as_str)
        .collect();
    let mut joined = lines.into_iter().rev().collect::<Vec<_>>().join("\n");
    // Dialogs are shown in the text box; the prompt line stays empty.
    let dialog = session.screen == Screen::Overworld && session.dialog.is_some();
    if dialog {
        joined = session.dialog.clone().unwrap_or_default();
    }
    if log.0 != joined {
        log.0 = joined;
    }
    let p = if dialog {
        String::new()
    } else if session.is_idle() {
        session.prompt.clone()
    } else {
        text::t(&data.pack, "ui.busy")
    };
    if prompt.0 != p {
        prompt.0 = p;
    }
}

/// Scales the UI with the window so phones and 4K monitors stay usable.
fn scale_ui(windows: Query<&Window>, mut scale: ResMut<UiScale>) {
    let Some(w) = windows.iter().next() else {
        return;
    };
    let by_height = w.height() / 640.0;
    let by_width = w.width() / 1000.0;
    let s = by_height.min(by_width).clamp(0.6, 2.5);
    if (scale.0 - s).abs() > 0.01 {
        scale.0 = s;
    }
}

pub struct UiPlugin;

/// Replaces Bevy's default font (a subset without umlauts) with an
/// embedded full font, so every text without an explicit font uses it.
fn install_default_font(app: &mut App) {
    const FONT: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
    let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
    if let Err(e) = fonts.insert(AssetId::default(), Font::from_bytes(FONT.to_vec())) {
        warn!("cannot install the default font: {e:?}");
    }
}

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        install_default_font(app);
        app.init_resource::<Animations>()
            .insert_resource(ClearColor(BG))
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (
                    rebuild_menu,
                    style_buttons,
                    update_field,
                    update_title,
                    update_texts,
                    scale_ui,
                ),
            );
    }
}
