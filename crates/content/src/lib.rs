//! # MonForge Content
//!
//! Loading and validation of authoring content (JSON) and project
//! configuration (`monforge.toml`) — concept §6.3, §7.4, §14.
//!
//! Editor, CLI and runtime use the same validators (concept §14.2).

mod pack;
mod project;
mod world_check;

pub use pack::{Alias, CONTENT_FILES, ContentPack, PackError, TEXT_KEY_PREFIX, strings_language};
pub use project::{
    CONTENT_SCHEMA_VERSION, Feature, INPUT_ACTIONS, InputSection, KEY_NAMES, LocalizationSection,
    Platform, ProjectConfig, ProjectError, WorldSection,
};

/// A single validation finding with a human-readable location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub location: String,
    pub message: String,
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.location, self.message)
    }
}
