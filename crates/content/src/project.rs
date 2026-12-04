use crate::Diagnostic;
use monforge_rules::{Compatibility, Edition, RuleProfile};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("cannot read project file: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid monforge.toml: {0}")]
    Toml(#[from] toml::de::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Windows,
    Macos,
    Linux,
    Android,
    Ios,
}

/// Optional modules that can be toggled per project (concept §5.4, §9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    Breeding,
    HeldItems,
    Abilities,
    DoubleBattles,
    TripleBattles,
    RotationBattles,
    HordeEncounters,
    SkyBattles,
    InverseBattles,
    MegaEvolution,
    PrimalReversion,
    Contests,
    SecretBases,
    Underground,
    OnlineTrade,
    OnlineBattles,
}

impl Feature {
    /// Whether the feature exists in the given profile.
    ///
    /// In `modernized` and `custom` compatibility, editions may enable
    /// features of the same or earlier generations (e.g. contests in XY),
    /// but never mechanics that require a later generation.
    pub fn supported_by(self, p: &RuleProfile) -> bool {
        let lenient = matches!(
            p.compatibility,
            Compatibility::Modernized | Compatibility::Custom
        );
        let g = p.gen_no();
        use Feature::*;
        match self {
            Breeding => p.has_breeding(),
            HeldItems => p.has_held_items(),
            Abilities => p.has_abilities(),
            DoubleBattles => p.has_double_battles(),
            TripleBattles | RotationBattles => p.has_triple_and_rotation_battles(),
            HordeEncounters => p.has_horde_encounters(),
            SkyBattles | InverseBattles => p.has_sky_and_inverse_battles() || (lenient && g >= 6),
            MegaEvolution => p.has_mega_evolution(),
            PrimalReversion => p.has_primal_reversion() || (lenient && g >= 6),
            Contests => p.has_contests() || (lenient && g >= 3),
            SecretBases => p.has_secret_bases() || (lenient && g >= 3),
            Underground => {
                matches!(p.edition, Edition::DiamondPearl | Edition::Platinum)
                    || (lenient && g >= 4)
            }
            OnlineTrade | OnlineBattles => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameSection {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RulesSection {
    pub profile: String,
    #[serde(default)]
    pub compatibility: Compatibility,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresentationSection {
    pub profile: String,
    pub logical_resolution: [u32; 2],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlatformsSection {
    pub enabled: Vec<Platform>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    Landscape,
    Portrait,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MobileSection {
    pub orientation: Orientation,
    #[serde(default = "yes")]
    pub touch_controls: bool,
}

const fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContentSection {
    /// Content directory relative to the project root.
    #[serde(default = "default_content_dir")]
    pub dir: String,
    /// Content schema version the project was written for (concept §14).
    /// Projects without it are treated as version 1.
    #[serde(default = "default_schema")]
    pub schema: u32,
}

/// Newest content schema this SDK understands. Raise it together with a
/// documented migration whenever the JSON format changes incompatibly.
pub const CONTENT_SCHEMA_VERSION: u32 = 1;

const fn default_schema() -> u32 {
    1
}

fn default_content_dir() -> String {
    "content".into()
}

impl Default for ContentSection {
    fn default() -> Self {
        Self {
            dir: default_content_dir(),
            schema: default_schema(),
        }
    }
}

/// Where a new game starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldSection {
    pub start_map: monforge_domain::ContentId,
    /// Start tile `[x, y]`.
    pub start: [i32; 2],
    /// Starting money.
    #[serde(default)]
    pub money: u32,
    /// Hour of day at the start of a new game.
    #[serde(default = "default_start_hour")]
    pub start_hour: u8,
    /// Weekday of a new game (Gen 2+ clocks; default Monday).
    #[serde(default = "default_start_weekday")]
    pub start_weekday: monforge_world::Weekday,
    /// Game seconds per real second (1 = real time, 60 = a day in 24
    /// minutes).
    #[serde(default = "default_clock_rate")]
    pub clock_rate: u32,
    /// Autosave after this many steps (0 = only on events, concept §13).
    #[serde(default = "default_checkpoint_steps")]
    pub checkpoint_steps: u32,
    /// Flags (e.g. badges) the player needs to use a field move outside
    /// battle, e.g. `surf = "badge.tide"` (concept §8.10).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub field_flags: BTreeMap<monforge_domain::FieldMove, String>,
}

fn default_checkpoint_steps() -> u32 {
    64
}

fn default_start_weekday() -> monforge_world::Weekday {
    monforge_world::Weekday::Monday
}

fn default_start_hour() -> u8 {
    10
}

fn default_clock_rate() -> u32 {
    60
}

/// Languages of a project (concept §12.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalizationSection {
    /// Language used when the player has not chosen one.
    pub default: String,
    pub languages: Vec<String>,
}

/// Actions a key can be bound to (concept §12.3).
pub const INPUT_ACTIONS: [&str; 6] = ["up", "down", "left", "right", "confirm", "back"];

/// Key names accepted in `[input.keys]` (physical key codes).
pub const KEY_NAMES: [&str; 62] = [
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "Enter",
    "Space",
    "Escape",
    "Backspace",
    "Tab",
    "ShiftLeft",
    "ShiftRight",
    "ControlLeft",
    "ControlRight",
    "AltLeft",
    "AltRight",
    "NumpadEnter",
    "Numpad0",
    "Numpad1",
    "Numpad2",
    "Numpad3",
    "Numpad4",
    "Numpad5",
    "Numpad6",
    "Numpad7",
    "Numpad8",
    "Numpad9",
    "KeyA",
    "KeyB",
    "KeyC",
    "KeyD",
    "KeyE",
    "KeyF",
    "KeyG",
    "KeyH",
    "KeyI",
    "KeyJ",
    "KeyK",
    "KeyL",
    "KeyM",
    "KeyN",
    "KeyO",
    "KeyP",
    "KeyQ",
    "KeyR",
    "KeyS",
    "KeyT",
    "KeyU",
    "KeyV",
    "KeyW",
    "KeyX",
    "KeyY",
    "KeyZ",
    "Digit0",
    "Digit1",
    "Digit2",
    "Digit3",
    "Digit4",
    "Digit5",
    "Digit6",
    "Digit7",
    "Digit8",
    "Digit9",
];

/// Keyboard bindings: `[input.keys]` maps an action to key names; actions
/// left out keep the default keys (concept §12.3).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputSection {
    #[serde(default)]
    pub keys: BTreeMap<String, Vec<String>>,
}

/// `monforge.toml` (concept §7.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectConfig {
    pub game: GameSection,
    pub rules: RulesSection,
    pub presentation: PresentationSection,
    pub platforms: PlatformsSection,
    #[serde(default)]
    pub features: BTreeMap<String, bool>,
    #[serde(default)]
    pub mobile: Option<MobileSection>,
    #[serde(default)]
    pub content: ContentSection,
    /// Overworld start; projects without one only offer battles.
    #[serde(default)]
    pub world: Option<WorldSection>,
    #[serde(default)]
    pub localization: Option<LocalizationSection>,
    #[serde(default)]
    pub input: InputSection,
}

/// Known presentation profiles (concept §7.3).
pub const PRESENTATION_PROFILES: [&str; 6] = [
    "classic-mono",
    "classic-color",
    "advanced-pixel",
    "hybrid",
    "animated-pixel",
    "stylized-3d",
];

impl ProjectConfig {
    pub fn load(path: &Path) -> Result<Self, ProjectError> {
        let text = std::fs::read_to_string(path)?;
        Ok(Self::parse(&text)?)
    }

    pub fn parse(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }

    /// Resolves the rule profile, if the profile id is valid.
    pub fn rule_profile(&self) -> Option<RuleProfile> {
        let edition: Edition = self.rules.profile.parse().ok()?;
        Some(RuleProfile::new(edition, self.rules.compatibility))
    }

    pub fn enabled_features(&self) -> Vec<Feature> {
        self.features
            .iter()
            .filter(|(_, on)| **on)
            .filter_map(|(k, _)| toml::Value::String(k.clone()).try_into::<Feature>().ok())
            .collect()
    }

    /// Detects invalid combinations before a build (concept §7.4).
    pub fn validate(&self) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        let mut err = |loc: &str, msg: String| {
            out.push(Diagnostic {
                location: format!("monforge.toml [{loc}]"),
                message: msg,
            })
        };

        if self.content.schema == 0 || self.content.schema > CONTENT_SCHEMA_VERSION {
            err(
                "content",
                format!(
                    "content schema {} is not supported (this SDK reads 1..={CONTENT_SCHEMA_VERSION})",
                    self.content.schema
                ),
            );
        }

        let mut bound: BTreeMap<&str, &str> = BTreeMap::new();
        for (action, keys) in &self.input.keys {
            if !INPUT_ACTIONS.contains(&action.as_str()) {
                err(
                    "input.keys",
                    format!(
                        "unknown action `{action}` (known: {})",
                        INPUT_ACTIONS.join(", ")
                    ),
                );
            }
            if keys.is_empty() {
                err(
                    "input.keys",
                    format!("action `{action}` needs at least one key"),
                );
            }
            for key in keys {
                if !KEY_NAMES.contains(&key.as_str()) {
                    err("input.keys", format!("unknown key `{key}` for `{action}`"));
                } else if let Some(other) = bound.insert(key, action) {
                    err(
                        "input.keys",
                        format!("key `{key}` is bound to both `{other}` and `{action}`"),
                    );
                }
            }
        }

        if let Some(l) = &self.localization {
            if l.languages.is_empty() {
                err("localization", "at least one language is required".into());
            }
            if !l.languages.contains(&l.default) {
                err(
                    "localization",
                    format!("default language `{}` is not in `languages`", l.default),
                );
            }
            for lang in &l.languages {
                if crate::strings_language(&format!("strings.{lang}.json")).is_none() {
                    err(
                        "localization",
                        format!("`{lang}` is not a language code like `de` or `pt-BR`"),
                    );
                }
            }
        }

        if let Some(w) = &self.world {
            if w.start_hour > 23 {
                err(
                    "world",
                    format!("start_hour {} must be within 0..=23", w.start_hour),
                );
            }
            if w.clock_rate == 0 || w.clock_rate > 3600 {
                err(
                    "world",
                    format!("clock_rate {} must be within 1..=3600", w.clock_rate),
                );
            }
            for (field, flag) in &w.field_flags {
                if flag.trim().is_empty() {
                    err(
                        "world",
                        format!("the flag for field move {field:?} is empty"),
                    );
                }
            }
        }

        let id_ok =
            self.game.id.split('.').count() >= 2
                && self.game.id.split('.').all(|p| {
                    !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                });
        if !id_ok {
            err(
                "game",
                format!("id `{}` must be a reverse-domain identifier", self.game.id),
            );
        }
        if self.game.title.trim().is_empty() {
            err("game", "title must not be empty".into());
        }

        let profile = self.rule_profile();
        if profile.is_none() {
            let known: Vec<_> = Edition::ALL.iter().map(|e| e.profile_id()).collect();
            err(
                "rules",
                format!(
                    "unknown profile `{}`; known: {}",
                    self.rules.profile,
                    known.join(", ")
                ),
            );
        }

        if !PRESENTATION_PROFILES.contains(&self.presentation.profile.as_str()) {
            err(
                "presentation",
                format!(
                    "unknown presentation profile `{}`",
                    self.presentation.profile
                ),
            );
        }
        let [w, h] = self.presentation.logical_resolution;
        if w == 0 || h == 0 || w > 7680 || h > 4320 {
            err(
                "presentation",
                format!("logical resolution {w}x{h} is out of range"),
            );
        }

        if self.platforms.enabled.is_empty() {
            err("platforms", "at least one platform must be enabled".into());
        }
        let mobile = self
            .platforms
            .enabled
            .iter()
            .any(|p| matches!(p, Platform::Android | Platform::Ios));
        if mobile && self.mobile.is_none() {
            err(
                "mobile",
                "a [mobile] section is required when android or ios is enabled".into(),
            );
        }

        for (name, on) in &self.features {
            let Ok(feature) = toml::Value::String(name.clone()).try_into::<Feature>() else {
                err("features", format!("unknown feature `{name}`"));
                continue;
            };
            if let (true, Some(p)) = (*on, &profile)
                && !feature.supported_by(p)
            {
                err(
                    "features",
                    format!(
                        "feature `{name}` is not available in profile `{}` with compatibility {:?}",
                        self.rules.profile, self.rules.compatibility
                    ),
                );
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = r#"
[game]
id = "org.example.creaturequest"
title = "Creature Quest"

[rules]
profile = "gen6-oras"
compatibility = "modernized"

[presentation]
profile = "advanced-pixel"
logical_resolution = [384, 216]

[platforms]
enabled = ["windows", "macos", "linux", "android", "ios"]

[features]
breeding = true
contests = true
secret_bases = true
online_trade = true

[mobile]
orientation = "landscape"
touch_controls = true
"#;

    #[test]
    fn concept_example_is_valid() {
        let cfg = ProjectConfig::parse(EXAMPLE).unwrap();
        assert_eq!(cfg.validate(), vec![]);
        assert_eq!(cfg.enabled_features().len(), 4);
    }

    #[test]
    fn invalid_combinations_are_reported() {
        let text = EXAMPLE
            .replace("gen6-oras", "gen1-rb")
            .replace("compatibility = \"modernized\"", "")
            .replace(
                "online_trade = true",
                "online_trade = true\nmega_evolution = true\nwarp_drive = true",
            );
        let cfg = ProjectConfig::parse(&text).unwrap();
        let msgs: Vec<_> = cfg.validate().into_iter().map(|d| d.message).collect();
        assert!(msgs.iter().any(|m| m.contains("`breeding`")));
        assert!(msgs.iter().any(|m| m.contains("`contests`")));
        assert!(msgs.iter().any(|m| m.contains("`mega_evolution`")));
        assert!(
            msgs.iter()
                .any(|m| m.contains("unknown feature `warp_drive`"))
        );
    }

    #[test]
    fn field_moves_can_require_flags() {
        let text = format!(
            "{EXAMPLE}\n[world]\nstart_map = \"x:a\"\nstart = [0, 0]\nstart_weekday = \"friday\"\n\
             [world.field_flags]\nsurf = \"badge.tide\"\ncut = \" \"\n"
        );
        let cfg = ProjectConfig::parse(&text).unwrap();
        let w = cfg.world.as_ref().unwrap();
        assert_eq!(w.start_weekday, monforge_world::Weekday::Friday);
        assert_eq!(
            w.field_flags.get(&monforge_domain::FieldMove::Surf),
            Some(&"badge.tide".to_string())
        );
        let msgs: Vec<_> = cfg.validate().into_iter().map(|d| d.message).collect();
        assert_eq!(
            msgs,
            vec!["the flag for field move Cut is empty".to_string()]
        );
    }

    #[test]
    fn content_schema_versions_are_checked() {
        let cfg = ProjectConfig::parse(EXAMPLE).unwrap();
        assert_eq!(cfg.content.schema, 1);
        for bad in [0, CONTENT_SCHEMA_VERSION + 1] {
            let text = format!("{EXAMPLE}\n[content]\nschema = {bad}\n");
            let cfg = ProjectConfig::parse(&text).unwrap();
            assert!(
                cfg.validate()
                    .iter()
                    .any(|d| d.message.contains("content schema")),
                "{bad}"
            );
        }
    }

    #[test]
    fn mobile_section_required() {
        let text = EXAMPLE.split("[mobile]").next().unwrap();
        let cfg = ProjectConfig::parse(text).unwrap();
        assert!(
            cfg.validate()
                .iter()
                .any(|d| d.message.contains("[mobile]"))
        );
    }

    #[test]
    fn unknown_keys_are_rejected() {
        let text = EXAMPLE.replace("[game]", "[game]\ncolour = \"red\"");
        assert!(ProjectConfig::parse(&text).is_err());
    }
}
