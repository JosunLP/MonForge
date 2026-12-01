//! Platform integration: storage locations and platform classes
//! (concept §7.4, §15).

use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformKind {
    Windows,
    MacOs,
    Linux,
    Android,
    Ios,
    Other,
}

impl PlatformKind {
    pub const fn current() -> Self {
        if cfg!(target_os = "android") {
            Self::Android
        } else if cfg!(target_os = "ios") {
            Self::Ios
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "linux") {
            Self::Linux
        } else {
            Self::Other
        }
    }

    /// Touch is the primary input; menus get larger hit targets.
    pub const fn touch_first(self) -> bool {
        matches!(self, Self::Android | Self::Ios)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::MacOs => "macOS",
            Self::Linux => "Linux",
            Self::Android => "Android",
            Self::Ios => "iOS",
            Self::Other => "Unbekannt",
        }
    }
}

/// The per-user directory for save data of a game.
pub fn data_dir(game_id: &str) -> PathBuf {
    platform_dir().map_or_else(|| PathBuf::from("saves"), |d| d.join(game_id))
}

#[cfg(target_os = "android")]
fn platform_dir() -> Option<PathBuf> {
    bevy::android::ANDROID_APP
        .get()
        .and_then(|app| app.internal_data_path())
}

#[cfg(target_os = "ios")]
fn platform_dir() -> Option<PathBuf> {
    // The app sandbox; Application Support is backed up and not user visible.
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library").join("Application Support"))
}

#[cfg(target_os = "windows")]
fn platform_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("MonForge"))
}

#[cfg(target_os = "macos")]
fn platform_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| {
        PathBuf::from(h)
            .join("Library")
            .join("Application Support")
            .join("MonForge")
    })
}

#[cfg(not(any(
    target_os = "android",
    target_os = "ios",
    target_os = "windows",
    target_os = "macos"
)))]
fn platform_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .map(|d| d.join("monforge"))
}
