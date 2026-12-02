//! Device-independent input (concept §12.3).
//!
//! Keyboard, gamepad, mouse and touch all end up as [`Command`]s. Menu
//! buttons react to pointer and touch input through `bevy_ui_widgets`;
//! keyboard and gamepad move a [`MenuCursor`] across the same buttons.

use crate::audio::{PlaySfx, Sfx};
use crate::overworld::StepInput;
use crate::session::{Command, Screen, Session};
use bevy::input::touch::Touches;
use bevy::prelude::*;
use monforge_world::Direction;

/// Number of menu columns; up/down move by this many entries.
pub const MENU_COLUMNS: usize = 2;

/// Keyboard/gamepad selection in the current menu.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct MenuCursor(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Nav {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
}

fn keyboard(keys: &ButtonInput<KeyCode>, out: &mut Vec<Nav>) {
    let map = [
        (KeyCode::ArrowUp, Nav::Up),
        (KeyCode::KeyW, Nav::Up),
        (KeyCode::ArrowDown, Nav::Down),
        (KeyCode::KeyS, Nav::Down),
        (KeyCode::ArrowLeft, Nav::Left),
        (KeyCode::KeyA, Nav::Left),
        (KeyCode::ArrowRight, Nav::Right),
        (KeyCode::KeyD, Nav::Right),
        (KeyCode::Enter, Nav::Confirm),
        (KeyCode::Space, Nav::Confirm),
        (KeyCode::KeyZ, Nav::Confirm),
        (KeyCode::Escape, Nav::Back),
        (KeyCode::Backspace, Nav::Back),
        (KeyCode::KeyX, Nav::Back),
    ];
    for (key, nav) in map {
        if keys.just_pressed(key) {
            out.push(nav);
        }
    }
}

fn gamepads(pads: &Query<&Gamepad>, stick_held: &mut bool, out: &mut Vec<Nav>) {
    for pad in pads {
        let map = [
            (GamepadButton::DPadUp, Nav::Up),
            (GamepadButton::DPadDown, Nav::Down),
            (GamepadButton::DPadLeft, Nav::Left),
            (GamepadButton::DPadRight, Nav::Right),
            (GamepadButton::South, Nav::Confirm),
            (GamepadButton::Start, Nav::Confirm),
            (GamepadButton::East, Nav::Back),
        ];
        for (button, nav) in map {
            if pad.just_pressed(button) {
                out.push(nav);
            }
        }
        // Left stick with edge detection and a dead zone.
        let x = pad.get(GamepadAxis::LeftStickX).unwrap_or(0.0);
        let y = pad.get(GamepadAxis::LeftStickY).unwrap_or(0.0);
        let dir = if y > 0.6 {
            Some(Nav::Up)
        } else if y < -0.6 {
            Some(Nav::Down)
        } else if x < -0.6 {
            Some(Nav::Left)
        } else if x > 0.6 {
            Some(Nav::Right)
        } else {
            None
        };
        match dir {
            Some(d) if !*stick_held => {
                *stick_held = true;
                out.push(d);
            }
            None => *stick_held = false,
            _ => {}
        }
    }
}

/// The direction currently held on keyboard or gamepad.
fn held_direction(
    keys: Option<&ButtonInput<KeyCode>>,
    pads: &Query<&Gamepad>,
) -> Option<Direction> {
    let key_map = [
        (KeyCode::ArrowUp, Direction::Up),
        (KeyCode::KeyW, Direction::Up),
        (KeyCode::ArrowDown, Direction::Down),
        (KeyCode::KeyS, Direction::Down),
        (KeyCode::ArrowLeft, Direction::Left),
        (KeyCode::KeyA, Direction::Left),
        (KeyCode::ArrowRight, Direction::Right),
        (KeyCode::KeyD, Direction::Right),
    ];
    if let Some(keys) = keys
        && let Some((_, d)) = key_map.iter().find(|(k, _)| keys.pressed(*k))
    {
        return Some(*d);
    }
    for pad in pads {
        let buttons = [
            (GamepadButton::DPadUp, Direction::Up),
            (GamepadButton::DPadDown, Direction::Down),
            (GamepadButton::DPadLeft, Direction::Left),
            (GamepadButton::DPadRight, Direction::Right),
        ];
        if let Some((_, d)) = buttons.iter().find(|(b, _)| pad.pressed(*b)) {
            return Some(*d);
        }
        let x = pad.get(GamepadAxis::LeftStickX).unwrap_or(0.0);
        let y = pad.get(GamepadAxis::LeftStickY).unwrap_or(0.0);
        if x.abs() > 0.5 || y.abs() > 0.5 {
            return Some(if y.abs() >= x.abs() {
                if y > 0.0 {
                    Direction::Up
                } else {
                    Direction::Down
                }
            } else if x > 0.0 {
                Direction::Right
            } else {
                Direction::Left
            });
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn navigate(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    touches: Option<Res<Touches>>,
    pads: Query<&Gamepad>,
    mut stick_held: Local<bool>,
    mut cursor: ResMut<MenuCursor>,
    session: Res<Session>,
    mut commands: MessageWriter<Command>,
    mut sfx: MessageWriter<PlaySfx>,
    step_input: Option<ResMut<StepInput>>,
) {
    let mut navs = Vec::new();
    if let Some(keys) = &keys {
        keyboard(keys, &mut navs);
    }
    gamepads(&pads, &mut stick_held, &mut navs);

    // Overworld: directions walk, confirm talks or advances the dialog.
    // Menu buttons (save, title) stay usable with pointer and touch.
    if session.screen == Screen::Overworld && session.is_idle() {
        if session.can_walk() {
            if let Some(mut input) = step_input {
                let pressed = navs.iter().find_map(|n| match n {
                    Nav::Up => Some(Direction::Up),
                    Nav::Down => Some(Direction::Down),
                    Nav::Left => Some(Direction::Left),
                    Nav::Right => Some(Direction::Right),
                    _ => None,
                });
                if let Some(d) = pressed {
                    input.queued = Some(d);
                }
                input.held = held_direction(keys.as_deref(), &pads);
            }
            if navs.contains(&Nav::Confirm) {
                commands.write(Command::Interact);
            }
            return;
        }
        if session.dialog.is_some() {
            if navs.contains(&Nav::Confirm) {
                commands.write(Command::Interact);
                sfx.write(PlaySfx(Sfx::Select));
            }
            return;
        }
    }

    // While events are playing, any confirm/tap fast-forwards.
    let tapped = mouse.is_some_and(|m| m.just_pressed(MouseButton::Left))
        || touches.is_some_and(|t| t.any_just_pressed());
    if !session.is_idle() {
        if tapped || navs.contains(&Nav::Confirm) {
            commands.write(Command::Skip);
        }
        return;
    }
    let len = session.menu.len();
    if len == 0 {
        return;
    }
    for nav in navs {
        let c = cursor.0.min(len - 1);
        cursor.0 = match nav {
            Nav::Up => c.saturating_sub(MENU_COLUMNS),
            Nav::Down => (c + MENU_COLUMNS).min(len - 1),
            Nav::Left => c.saturating_sub(1),
            Nav::Right => (c + 1).min(len - 1),
            Nav::Confirm => {
                commands.write(Command::Choose(c));
                sfx.write(PlaySfx(Sfx::Select));
                c
            }
            Nav::Back => {
                commands.write(Command::Back);
                c
            }
        };
        if matches!(nav, Nav::Up | Nav::Down | Nav::Left | Nav::Right) && cursor.0 != c {
            sfx.write(PlaySfx(Sfx::Select));
        }
    }
}

/// Resets the cursor whenever a new menu is shown.
fn reset_cursor(session: Res<Session>, mut seen: Local<u64>, mut cursor: ResMut<MenuCursor>) {
    if session.menu_version != *seen {
        *seen = session.menu_version;
        cursor.0 = session.menu.iter().position(|e| e.enabled).unwrap_or(0);
    }
}

/// The system set that reads devices; overworld input runs after it.
pub fn navigate_system() -> impl SystemSet {
    InputSystems
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
struct InputSystems;

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MenuCursor>().add_systems(
            Update,
            (reset_cursor, navigate).chain().in_set(InputSystems),
        );
    }
}
