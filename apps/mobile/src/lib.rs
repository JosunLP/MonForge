//! Android and iOS entry point.
//!
//! * Android: built as `cdylib` (`libmonforge_mobile.so`) and loaded by a
//!   `NativeActivity`; see `apps/mobile/README.md`.
//! * iOS: built as `staticlib` and linked into the Xcode project, which
//!   calls the exported `main_rs` function.

use bevy::prelude::*;
use monforge_runtime::{RuntimeConfig, build_app};

/// Shared entry point. `#[bevy_main]` generates `android_main` on Android.
#[bevy_main]
pub fn main() {
    let config = RuntimeConfig {
        // Set by the simulator/emulator smoke tests.
        autostart: std::env::var_os("MONFORGE_AUTOSTART").is_some(),
        ..RuntimeConfig::default()
    };
    build_app(&config).run();
}

/// Called from the iOS application delegate.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn main_rs() {
    main();
}
