//! Content embedded into the binary.
//!
//! Mobile packages have no project directory next to the executable, so
//! the prototype embeds the example project. Desktop builds can load a
//! project directory instead (see [`crate::RuntimeConfig::project_dir`]).

use bevy::prelude::*;
use monforge_content::{ContentPack, ProjectConfig, WorldSection};
use monforge_rules::RuleProfile;
use std::path::Path;

const MANIFEST: &str = include_str!("../../../examples/starter-adventure/monforge.toml");
const MOVES: &str = include_str!("../../../examples/starter-adventure/content/moves.json");
const ABILITIES: &str = include_str!("../../../examples/starter-adventure/content/abilities.json");
const ITEMS: &str = include_str!("../../../examples/starter-adventure/content/items.json");
const SPECIES: &str = include_str!("../../../examples/starter-adventure/content/species.json");
const TRAINERS: &str = include_str!("../../../examples/starter-adventure/content/trainers.json");
const MAPS: &str = include_str!("../../../examples/starter-adventure/content/maps.json");
const ALIASES: &str = include_str!("../../../examples/starter-adventure/content/aliases.json");
const STRINGS_DE: &str =
    include_str!("../../../examples/starter-adventure/content/strings.de.json");
const STRINGS_EN: &str =
    include_str!("../../../examples/starter-adventure/content/strings.en.json");

/// Loaded project content and the active rule profile.
#[derive(Resource, Clone)]
pub struct GameData {
    pub title: String,
    pub content_version: String,
    pub profile: RuleProfile,
    pub pack: ContentPack,
    /// Overworld start, if the project has a world.
    pub start: Option<WorldSection>,
    /// Languages offered by the project (empty: not localised).
    pub languages: Vec<String>,
    /// Keyboard bindings from `[input.keys]` (concept §12.3).
    pub keys: crate::input::KeyBindings,
}

impl GameData {
    /// The active content language.
    pub fn language(&self) -> Option<&str> {
        self.pack.language.as_deref()
    }

    /// Switches to the next language of the project.
    pub fn next_language(&mut self) {
        if self.languages.is_empty() {
            return;
        }
        let i = self
            .language()
            .and_then(|l| self.languages.iter().position(|x| x == l))
            .map_or(0, |i| (i + 1) % self.languages.len());
        let next = self.languages[i].clone();
        self.pack.set_language(&next);
    }

    /// The example project compiled into the binary.
    pub fn embedded() -> Result<Self, String> {
        let cfg = ProjectConfig::parse(MANIFEST).map_err(|e| e.to_string())?;
        let pack = ContentPack::from_documents(&[
            ("moves.json", MOVES),
            ("abilities.json", ABILITIES),
            ("items.json", ITEMS),
            ("species.json", SPECIES),
            ("trainers.json", TRAINERS),
            ("maps.json", MAPS),
            ("aliases.json", ALIASES),
            ("strings.de.json", STRINGS_DE),
            ("strings.en.json", STRINGS_EN),
        ])
        .map_err(|e| e.to_string())?;
        Self::from_parts(&cfg, pack)
    }

    /// Loads a project directory (desktop development builds).
    pub fn load(dir: &Path) -> Result<Self, String> {
        let cfg = ProjectConfig::load(&dir.join("monforge.toml")).map_err(|e| e.to_string())?;
        let pack = ContentPack::load_dir(&dir.join(&cfg.content.dir)).map_err(|e| e.to_string())?;
        Self::from_parts(&cfg, pack)
    }

    fn from_parts(cfg: &ProjectConfig, mut pack: ContentPack) -> Result<Self, String> {
        let problems = cfg.validate();
        if !problems.is_empty() {
            return Err(format!("invalid project configuration: {problems:?}"));
        }
        let profile = cfg.rule_profile().ok_or("unknown rule profile")?;
        let diagnostics = pack.validate(&profile);
        let mut diagnostics = diagnostics;
        if let Some(world) = &cfg.world {
            diagnostics.extend(pack.validate_start(world));
        }
        if let Some(l10n) = &cfg.localization {
            diagnostics.extend(pack.validate_strings(&l10n.languages));
            pack.set_language(&l10n.default);
        } else {
            // Not localised: content keys fall back to readable names, the
            // runtime UI uses German.
            pack.set_language("de");
        }
        crate::i18n::install(&mut pack);
        if !diagnostics.is_empty() {
            return Err(format!(
                "content has {} problem(s), first: {}",
                diagnostics.len(),
                diagnostics[0]
            ));
        }
        Ok(Self {
            title: cfg.game.title.clone(),
            content_version: env!("CARGO_PKG_VERSION").to_string(),
            profile,
            pack,
            start: cfg.world.clone(),
            languages: cfg
                .localization
                .as_ref()
                .map(|l| l.languages.clone())
                .unwrap_or_default(),
            keys: crate::input::KeyBindings::from_config(&cfg.input.keys),
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn embedded_content_is_valid() {
        let data = super::GameData::embedded().unwrap();
        assert!(data.pack.species.len() >= 8);
        assert!(!data.pack.items.is_empty());
    }
}
