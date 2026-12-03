//! # MonForge Runtime (Bevy)
//!
//! Phase-1 platform prototype (concept §6.2, §19): one code base for
//! Windows, macOS, Linux, Android and iOS that proves graphics, audio,
//! input, saving and the app lifecycle on top of the deterministic core.
//!
//! The runtime is split in two plugins:
//!
//! * [`LogicPlugin`] – session, battles, saving and lifecycle handling.
//!   It needs no window, renderer or audio device and is tested headless.
//! * [`PresentationPlugin`] – UI, audio and device input. It only reads
//!   the session and sends [`session::Command`]s.
//!
//! The presentation layer may use floating point (animation, layout);
//! nothing it computes feeds back into the simulation.
#![allow(clippy::float_arithmetic)]

pub mod adventure;
pub mod audio;
pub mod content;
pub mod i18n;
pub mod input;
pub mod overworld;
pub mod platform;
pub mod session;
pub mod text;
pub mod ui;

use bevy::prelude::*;
use bevy::window::{AppLifecycle, WindowResolution};
pub use content::GameData;
use session::{Command, Playback, Presented, SavePath, Session};
use std::path::PathBuf;

/// Runtime start parameters.
#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    /// Project directory to load instead of the embedded example.
    pub project_dir: Option<PathBuf>,
    /// Save file location; defaults to the platform data directory.
    pub save_path: Option<PathBuf>,
    /// Delay between presented battle events in milliseconds.
    pub playback_ms: u32,
    /// Seed for new sessions.
    pub seed: u64,
    /// Load an existing save at startup.
    pub load_save: bool,
    /// Skip the title screen: continue the saved adventure or start a new
    /// one (automated smoke tests on devices without scripted touch input).
    pub autostart: bool,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            project_dir: None,
            save_path: None,
            playback_ms: 650,
            seed: 0x6d6f_6e66_6f72_6765,
            load_save: true,
            autostart: false,
        }
    }
}

impl RuntimeConfig {
    fn game_data(&self) -> GameData {
        let loaded = match &self.project_dir {
            Some(dir) => GameData::load(dir),
            None => GameData::embedded(),
        };
        loaded.unwrap_or_else(|e| panic!("cannot load game content: {e}"))
    }
}

/// Session, battle, saving and lifecycle logic.
pub struct LogicPlugin {
    pub data: GameData,
    pub save_path: PathBuf,
    pub playback_ms: u32,
    pub seed: u64,
    pub load_save: bool,
    pub autostart: bool,
}

impl LogicPlugin {
    pub fn new(config: &RuntimeConfig) -> Self {
        let data = config.game_data();
        let save_path = config.save_path.clone().unwrap_or_else(|| {
            platform::data_dir(&data.title.to_lowercase().replace(' ', "-")).join("slot1.sav")
        });
        Self {
            data,
            save_path,
            playback_ms: config.playback_ms,
            seed: config.seed,
            load_save: config.load_save,
            autostart: config.autostart,
        }
    }
}

impl Plugin for LogicPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.data.clone())
            .insert_resource(Session::new(&self.data, self.seed))
            .insert_resource(SavePath(self.save_path.clone()))
            .insert_resource(Playback::new(self.playback_ms))
            .add_message::<Command>()
            .add_message::<Presented>()
            .add_message::<AppLifecycle>()
            .add_systems(
                Update,
                (
                    session::handle_commands,
                    session::play_events,
                    session::autosave,
                    session::lifecycle,
                )
                    .chain(),
            )
            .add_systems(Update, session::tick_clock.before(session::handle_commands))
            .add_systems(
                Update,
                session::tick_script_wait.before(session::handle_commands),
            );
        if self.load_save {
            app.add_systems(Startup, session::load_save);
        }
        if self.autostart {
            app.add_systems(Startup, session::autostart.after(session::load_save));
        }
    }
}

/// UI, audio and input.
pub struct PresentationPlugin;

impl Plugin for PresentationPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            audio::AudioPlugin,
            input::InputPlugin,
            ui::UiPlugin,
            overworld::OverworldPlugin,
        ));
    }
}

/// Builds the full application for the current platform.
pub fn build_app(config: &RuntimeConfig) -> App {
    let logic = LogicPlugin::new(config);
    let mut window = Window {
        title: format!("{} - MonForge", logic.data.title),
        ..default()
    };
    if !platform::PlatformKind::current().touch_first() {
        window.resolution = WindowResolution::new(1280, 720);
    }
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(window),
        ..default()
    }))
    .add_plugins((logic, PresentationPlugin));
    app
}

/// Builds and runs the application.
pub fn run(config: &RuntimeConfig) -> AppExit {
    build_app(config).run()
}
