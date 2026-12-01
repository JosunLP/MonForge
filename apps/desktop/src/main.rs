//! `monforge-play` – desktop launcher for Windows, macOS and Linux.
//!
//! ```text
//! monforge-play [PROJECT_DIR] [--save FILE] [--fresh] [--fast]
//! ```
//!
//! Without a project directory the embedded example project is used.

use monforge_runtime::{RuntimeConfig, run};
use std::path::PathBuf;

fn main() {
    let mut config = RuntimeConfig::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--save" => config.save_path = args.next().map(PathBuf::from),
            "--fresh" => config.load_save = false,
            "--fast" => config.playback_ms = 150,
            "-h" | "--help" => {
                println!("usage: monforge-play [PROJECT_DIR] [--save FILE] [--fresh] [--fast]");
                return;
            }
            dir => config.project_dir = Some(PathBuf::from(dir)),
        }
    }
    run(&config);
}
