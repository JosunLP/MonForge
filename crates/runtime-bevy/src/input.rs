//! Device-independent input (concept §12.3).
//!
//! Keyboard, gamepad, mouse and touch all end up as [`Command`]s. Menu
//! buttons react to pointer and touch input through `bevy_ui_widgets`;
//! keyboard and gamepad move a [`MenuCursor`] across the same buttons.

use crate::audio::{PlaySfx, Sfx};
use crate::content::GameData;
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

impl Nav {
    fn from_action(action: &str) -> Option<Self> {
        Some(match action {
            "up" => Self::Up,
            "down" => Self::Down,
            "left" => Self::Left,
            "right" => Self::Right,
            "confirm" => Self::Confirm,
            "back" => Self::Back,
            _ => return None,
        })
    }

    fn direction(self) -> Option<Direction> {
        match self {
            Self::Up => Some(Direction::Up),
            Self::Down => Some(Direction::Down),
            Self::Left => Some(Direction::Left),
            Self::Right => Some(Direction::Right),
            _ => None,
        }
    }
}

/// Maps a key name from `[input.keys]` to a key code.
pub fn key_code(name: &str) -> Option<KeyCode> {
    use KeyCode::*;
    const LETTERS: [KeyCode; 26] = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO,
        KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    ];
    const DIGITS: [KeyCode; 10] = [
        Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    ];
    const NUMPAD: [KeyCode; 10] = [
        Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9,
    ];
    let indexed = |prefix: &str, table: &[KeyCode]| {
        let rest = name.strip_prefix(prefix)?;
        let mut chars = rest.chars();
        let c = chars.next()?;
        if chars.next().is_some() {
            return None;
        }
        let i = if prefix == "Key" {
            (c as usize).checked_sub('A' as usize)?
        } else {
            c.to_digit(10)? as usize
        };
        table.get(i).copied()
    };
    Some(match name {
        "ArrowUp" => ArrowUp,
        "ArrowDown" => ArrowDown,
        "ArrowLeft" => ArrowLeft,
        "ArrowRight" => ArrowRight,
        "Enter" => Enter,
        "Space" => Space,
        "Escape" => Escape,
        "Backspace" => Backspace,
        "Tab" => Tab,
        "ShiftLeft" => ShiftLeft,
        "ShiftRight" => ShiftRight,
        "ControlLeft" => ControlLeft,
        "ControlRight" => ControlRight,
        "AltLeft" => AltLeft,
        "AltRight" => AltRight,
        "NumpadEnter" => NumpadEnter,
        _ => {
            return indexed("Key", &LETTERS)
                .or_else(|| indexed("Digit", &DIGITS))
                .or_else(|| indexed("Numpad", &NUMPAD));
        }
    })
}

/// Keyboard bindings (concept §12.3): defaults, replaced per action by the
/// project's `[input.keys]`. A key bound explicitly leaves the defaults of
/// other actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyBindings {
    map: Vec<(KeyCode, Nav)>,
}

impl Default for KeyBindings {
    fn default() -> Self {
        Self {
            map: vec![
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
            ],
        }
    }
}

impl KeyBindings {
    /// Builds bindings from `[input.keys]`; unknown actions and keys are
    /// skipped (content validation reports them).
    pub fn from_config(keys: &std::collections::BTreeMap<String, Vec<String>>) -> Self {
        let mut custom: Vec<(KeyCode, Nav)> = Vec::new();
        let mut replaced: Vec<Nav> = Vec::new();
        for (action, names) in keys {
            let Some(nav) = Nav::from_action(action) else {
                continue;
            };
            replaced.push(nav);
            custom.extend(names.iter().filter_map(|n| key_code(n)).map(|k| (k, nav)));
        }
        let mut map: Vec<(KeyCode, Nav)> = Self::default()
            .map
            .into_iter()
            .filter(|(k, nav)| !replaced.contains(nav) && !custom.iter().any(|(c, _)| c == k))
            .collect();
        map.extend(custom);
        Self { map }
    }

    /// The keys bound to an action name (for tests and help texts).
    pub fn keys(&self, action: &str) -> Vec<KeyCode> {
        let nav = Nav::from_action(action);
        self.map
            .iter()
            .filter(|(_, n)| Some(*n) == nav)
            .map(|(k, _)| *k)
            .collect()
    }
}

fn keyboard(keys: &ButtonInput<KeyCode>, bindings: &KeyBindings, out: &mut Vec<Nav>) {
    for (key, nav) in &bindings.map {
        if keys.just_pressed(*key) && !out.contains(nav) {
            out.push(*nav);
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
    bindings: &KeyBindings,
    pads: &Query<&Gamepad>,
) -> Option<Direction> {
    if let Some(keys) = keys
        && let Some(d) = bindings
            .map
            .iter()
            .filter(|(k, _)| keys.pressed(*k))
            .find_map(|(_, nav)| nav.direction())
    {
        return Some(d);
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
    data: Option<Res<GameData>>,
) {
    let fallback = KeyBindings::default();
    let bindings = data.as_ref().map_or(&fallback, |d| &d.keys);
    let mut navs = Vec::new();
    if let Some(keys) = &keys {
        keyboard(keys, bindings, &mut navs);
    }
    gamepads(&pads, &mut stick_held, &mut navs);

    // Overworld: directions walk, confirm talks or advances the dialog.
    // Menu buttons (save, title) stay usable with pointer and touch.
    if session.screen == Screen::Overworld && session.is_idle() {
        if session.can_walk() {
            if let Some(mut input) = step_input {
                let pressed = navs.iter().find_map(|n| n.direction());
                if let Some(d) = pressed {
                    input.queued = Some(d);
                }
                input.held = held_direction(keys.as_deref(), bindings, &pads);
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
        cursor.0 = session
            .menu_focus
            .or_else(|| session.menu.iter().position(|e| e.enabled))
            .unwrap_or(0);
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn every_documented_key_name_maps_to_a_key() {
        for name in monforge_content::KEY_NAMES {
            assert!(key_code(name).is_some(), "{name}");
        }
        assert_eq!(key_code("KeyQ"), Some(KeyCode::KeyQ));
        assert_eq!(key_code("Digit7"), Some(KeyCode::Digit7));
        assert_eq!(key_code("Numpad2"), Some(KeyCode::Numpad2));
        assert_eq!(key_code("KeyAA"), None);
        assert_eq!(key_code("Pause"), None);
    }

    #[test]
    fn configured_keys_replace_an_action_and_leave_other_defaults() {
        let mut keys = BTreeMap::new();
        keys.insert("confirm".to_string(), vec!["KeyK".to_string()]);
        keys.insert("back".to_string(), vec!["KeyW".to_string()]);
        let b = KeyBindings::from_config(&keys);
        assert_eq!(b.keys("confirm"), vec![KeyCode::KeyK]);
        assert_eq!(b.keys("back"), vec![KeyCode::KeyW]);
        // KeyW now means back, so up keeps only the arrow.
        assert_eq!(b.keys("up"), vec![KeyCode::ArrowUp]);
        assert_eq!(b.keys("down"), KeyBindings::default().keys("down"));
        assert_eq!(
            KeyBindings::from_config(&BTreeMap::new()),
            KeyBindings::default()
        );
    }
}
