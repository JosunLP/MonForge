use crate::Diagnostic;
use monforge_domain::{
    AbilityDef, AbilityEffect, BallBonus, CatchEffect, ContentId, Dex, EggGroup, HeldEffect,
    ItemDef, MoveCategory, MoveDef, MoveEffect, MoveTarget, SpeciesDef, UseEffect, Vanish, Weather,
};
use monforge_rules::RuleProfile;
use monforge_world::{MapDef, MapSource, TrainerDef};
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Upper bound for a single content file (concept §17.2).
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum PackError {
    #[error("cannot read `{path}`: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("`{path}` exceeds the maximum content file size")]
    TooLarge { path: PathBuf },
    #[error("invalid JSON in `{path}`: {source}")]
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("duplicate content id `{0}`")]
    Duplicate(ContentId),
    #[error("unknown content document `{0}`")]
    UnknownDocument(String),
}

/// Species, move, ability and item definitions of a project.
#[derive(Debug, Clone, Default)]
pub struct ContentPack {
    pub species: BTreeMap<ContentId, SpeciesDef>,
    pub moves: BTreeMap<ContentId, MoveDef>,
    pub abilities: BTreeMap<ContentId, AbilityDef>,
    pub items: BTreeMap<ContentId, ItemDef>,
    pub trainers: BTreeMap<ContentId, TrainerDef>,
    /// Replacement rules for renamed or removed IDs (`aliases.json`).
    pub aliases: BTreeMap<ContentId, ContentId>,
    pub maps: BTreeMap<ContentId, MapDef>,
    /// Localised strings per language: `strings.<lang>.json`.
    pub strings: BTreeMap<String, BTreeMap<String, String>>,
    /// Language used by [`Dex::text`].
    pub language: Option<String>,
}

impl MapSource for ContentPack {
    fn map(&self, id: &ContentId) -> Option<&MapDef> {
        self.maps.get(id)
    }
}

impl Dex for ContentPack {
    fn species(&self, id: &ContentId) -> Option<&SpeciesDef> {
        self.species.get(id)
    }
    fn move_def(&self, id: &ContentId) -> Option<&MoveDef> {
        self.moves.get(id)
    }
    fn ability(&self, id: &ContentId) -> Option<&AbilityDef> {
        self.abilities.get(id)
    }
    fn item(&self, id: &ContentId) -> Option<&ItemDef> {
        self.items.get(id)
    }
    fn pre_evolution(&self, id: &ContentId) -> Option<ContentId> {
        self.species
            .values()
            .find(|s| s.evolution_methods().iter().any(|m| &m.into == id))
            .map(|s| s.id.clone())
    }
    fn text(&self, key: &str) -> Option<&str> {
        let lang = self.language.as_ref()?;
        self.strings.get(lang)?.get(key).map(String::as_str)
    }
}

/// The language of a `strings.<lang>.json` document name, e.g. `de` or
/// `pt-BR`.
pub fn strings_language(name: &str) -> Option<&str> {
    let lang = name.strip_prefix("strings.")?.strip_suffix(".json")?;
    let valid = match lang.split_once('-') {
        None => lang.len() == 2 && lang.bytes().all(|b| b.is_ascii_lowercase()),
        Some((l, r)) => {
            l.len() == 2
                && l.bytes().all(|b| b.is_ascii_lowercase())
                && r.len() == 2
                && r.bytes().all(|b| b.is_ascii_uppercase())
        }
    };
    valid.then_some(lang)
}

/// Dialog texts starting with this prefix are localisation keys; other
/// texts are shown as written.
pub const TEXT_KEY_PREFIX: &str = "text.";

/// File names of a content directory, in load order.
pub const CONTENT_FILES: [&str; 7] = [
    "moves.json",
    "abilities.json",
    "items.json",
    "species.json",
    "trainers.json",
    "maps.json",
    "aliases.json",
];

/// A renamed or removed content ID and its replacement (concept §14.3).
/// Old save games are rewritten with these rules when they are loaded.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alias {
    pub from: ContentId,
    pub to: ContentId,
}

fn read_text(path: &Path) -> Result<String, PackError> {
    if !path.exists() {
        return Ok(String::new());
    }
    let meta = std::fs::metadata(path).map_err(|source| PackError::Io {
        path: path.into(),
        source,
    })?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(PackError::TooLarge { path: path.into() });
    }
    std::fs::read_to_string(path).map_err(|source| PackError::Io {
        path: path.into(),
        source,
    })
}

fn parse<T: DeserializeOwned>(name: &str, text: &str) -> Result<Vec<T>, PackError> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(text).map_err(|source| PackError::Json {
        path: name.into(),
        source,
    })
}

impl ContentPack {
    /// Loads the [`CONTENT_FILES`] of a content directory. Missing files
    /// are treated as empty.
    pub fn load_dir(dir: &Path) -> Result<Self, PackError> {
        let mut docs: Vec<(String, String)> = Vec::new();
        for name in CONTENT_FILES {
            docs.push((name.to_string(), read_text(&dir.join(name))?));
        }
        if let Ok(entries) = std::fs::read_dir(dir) {
            let mut names: Vec<String> = entries
                .filter_map(|e| e.ok()?.file_name().into_string().ok())
                .filter(|n| strings_language(n).is_some())
                .collect();
            names.sort();
            for name in names {
                let text = read_text(&dir.join(&name))?;
                docs.push((name, text));
            }
        }
        let refs: Vec<(&str, &str)> = docs.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
        Self::from_documents(&refs)
    }

    /// Builds a pack from in-memory JSON documents named like the
    /// [`CONTENT_FILES`], e.g. content embedded into a mobile build.
    /// Missing documents are treated as empty; unknown names are an error.
    pub fn from_documents(docs: &[(&str, &str)]) -> Result<Self, PackError> {
        let doc = |name: &str| {
            docs.iter()
                .find(|(n, _)| *n == name)
                .map_or("", |(_, t)| *t)
        };
        if let Some((unknown, _)) = docs
            .iter()
            .find(|(n, _)| !CONTENT_FILES.contains(n) && strings_language(n).is_none())
        {
            return Err(PackError::UnknownDocument((*unknown).to_string()));
        }
        let mut pack = ContentPack::default();
        for m in parse::<MoveDef>("moves.json", doc("moves.json"))? {
            pack.add_move(m)?;
        }
        for a in parse::<AbilityDef>("abilities.json", doc("abilities.json"))? {
            pack.add_ability(a)?;
        }
        for i in parse::<ItemDef>("items.json", doc("items.json"))? {
            pack.add_item(i)?;
        }
        for s in parse::<SpeciesDef>("species.json", doc("species.json"))? {
            pack.add_species(s)?;
        }
        for t in parse::<TrainerDef>("trainers.json", doc("trainers.json"))? {
            if pack.trainers.contains_key(&t.id) {
                return Err(PackError::Duplicate(t.id));
            }
            pack.trainers.insert(t.id.clone(), t);
        }
        for m in parse::<MapDef>("maps.json", doc("maps.json"))? {
            if pack.maps.contains_key(&m.id) {
                return Err(PackError::Duplicate(m.id));
            }
            pack.maps.insert(m.id.clone(), m);
        }
        for a in parse::<Alias>("aliases.json", doc("aliases.json"))? {
            if pack.aliases.contains_key(&a.from) {
                return Err(PackError::Duplicate(a.from));
            }
            pack.aliases.insert(a.from, a.to);
        }
        for (name, text) in docs {
            let Some(lang) = strings_language(name) else {
                continue;
            };
            let table: BTreeMap<String, String> = if text.trim().is_empty() {
                BTreeMap::new()
            } else {
                serde_json::from_str(text).map_err(|source| PackError::Json {
                    path: (*name).into(),
                    source,
                })?
            };
            pack.strings.insert(lang.to_string(), table);
        }
        Ok(pack)
    }

    /// Selects the language for [`Dex::text`].
    pub fn set_language(&mut self, language: &str) {
        self.language = Some(language.to_string());
    }

    /// Every localisation key the content refers to: names, and dialog
    /// texts that are keys (they start with [`TEXT_KEY_PREFIX`]).
    pub fn text_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = Vec::new();
        keys.extend(self.species.values().map(|s| s.name.clone()));
        keys.extend(self.moves.values().map(|m| m.name.clone()));
        keys.extend(self.abilities.values().map(|a| a.name.clone()));
        keys.extend(self.items.values().map(|i| i.name.clone()));
        for map in self.maps.values() {
            keys.push(map.name.clone());
            for npc in &map.npcs {
                for script in [&npc.script, &npc.after_defeat] {
                    monforge_world::script::walk(script, &mut |step| {
                        let texts: Vec<&String> = match step {
                            monforge_world::Step::Say { text } => vec![text],
                            monforge_world::Step::Choice { text, options } => std::iter::once(text)
                                .chain(options.iter().map(|o| &o.label))
                                .collect(),
                            _ => vec![],
                        };
                        keys.extend(
                            texts
                                .into_iter()
                                .filter(|t| t.starts_with(TEXT_KEY_PREFIX))
                                .cloned(),
                        );
                    });
                }
            }
        }
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// Reports keys without a translation in one of `languages`, and
    /// languages without a strings file.
    pub fn validate_strings(&self, languages: &[String]) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        for lang in languages {
            let file = format!("strings.{lang}.json");
            let Some(table) = self.strings.get(lang) else {
                out.push(Diagnostic {
                    location: file,
                    message: format!("no strings file for language `{lang}`"),
                });
                continue;
            };
            for key in self.text_keys() {
                if !table.contains_key(&key) {
                    out.push(Diagnostic {
                        location: file.clone(),
                        message: format!("missing translation for `{key}`"),
                    });
                }
            }
        }
        out
    }

    pub fn add_ability(&mut self, a: AbilityDef) -> Result<(), PackError> {
        if self.abilities.contains_key(&a.id) {
            return Err(PackError::Duplicate(a.id));
        }
        self.abilities.insert(a.id.clone(), a);
        Ok(())
    }

    pub fn add_item(&mut self, i: ItemDef) -> Result<(), PackError> {
        if self.items.contains_key(&i.id) {
            return Err(PackError::Duplicate(i.id));
        }
        self.items.insert(i.id.clone(), i);
        Ok(())
    }

    pub fn add_move(&mut self, m: MoveDef) -> Result<(), PackError> {
        if self.moves.contains_key(&m.id) {
            return Err(PackError::Duplicate(m.id));
        }
        self.moves.insert(m.id.clone(), m);
        Ok(())
    }

    pub fn add_species(&mut self, s: SpeciesDef) -> Result<(), PackError> {
        if self.species.contains_key(&s.id) {
            return Err(PackError::Duplicate(s.id));
        }
        self.species.insert(s.id.clone(), s);
        Ok(())
    }

    /// Checks that a project's world start points at a walkable tile.
    pub fn validate_start(&self, world: &crate::WorldSection) -> Vec<Diagnostic> {
        let at = monforge_world::Point::new(world.start[0], world.start[1]);
        let message = match self.maps.get(&world.start_map) {
            None => format!("start map `{}` does not exist", world.start_map),
            Some(m) if !m.tile(at).walkable() => {
                format!("start tile ({}, {}) is not walkable", at.x, at.y)
            }
            Some(m) if m.npcs.iter().any(|n| n.at == at) => {
                format!("an npc stands on the start tile ({}, {})", at.x, at.y)
            }
            Some(_) => return Vec::new(),
        };
        vec![Diagnostic {
            location: "monforge.toml [world]".into(),
            message,
        }]
    }

    /// Checks one evolution method of species `s`.
    fn check_evolution(
        &self,
        profile: &RuleProfile,
        s: &monforge_domain::SpeciesDef,
        m: &monforge_domain::EvolutionMethod,
        err: &mut impl FnMut(&ContentId, String),
    ) {
        use monforge_domain::{EvolutionCondition as C, EvolutionTrigger as T};
        if !self.species.contains_key(&m.into) {
            err(&s.id, format!("evolves into unknown species `{}`", m.into));
        }
        if m.into == s.id {
            err(&s.id, "a species cannot evolve into itself".into());
        }
        let needed = monforge_rules::evolution::method_generation(m);
        if needed > profile.gen_no() {
            err(
                &s.id,
                format!(
                    "evolution into `{}` needs generation {needed}, profile {} is generation {}",
                    m.into,
                    profile.edition,
                    profile.gen_no()
                ),
            );
        }
        let item = |i: &ContentId, err: &mut dyn FnMut(&ContentId, String)| {
            if !self.items.contains_key(i) {
                err(&s.id, format!("evolution references unknown item `{i}`"));
            }
        };
        if let T::UseItem { item: i } = &m.trigger {
            item(i, err);
        }
        if let Some(spawn) = &m.spawn {
            if !self.species.contains_key(&spawn.species) {
                err(
                    &s.id,
                    format!("evolution spawns unknown species `{}`", spawn.species),
                );
            }
            if let Some(i) = &spawn.consumes_item {
                item(i, err);
            }
        }
        for c in &m.conditions {
            match c {
                C::MinLevel { level } if !(2..=100).contains(level) => err(
                    &s.id,
                    format!("evolution level {level} must be within 2..=100"),
                ),
                C::HoldsItem { item: i } => item(i, err),
                C::KnowsMove { r#move } if !self.moves.contains_key(r#move) => {
                    err(&s.id, format!("evolution references unknown move `{move}`"))
                }
                C::PartyHas { species } | C::TradedFor { species }
                    if !self.species.contains_key(species) =>
                {
                    err(
                        &s.id,
                        format!("evolution references unknown species `{species}`"),
                    )
                }
                C::KnowsMoveOfType { r#type } | C::PartyHasType { r#type }
                    if !profile.has_type(*r#type) =>
                {
                    err(
                        &s.id,
                        format!(
                            "type {type:?} does not exist in profile {}",
                            profile.edition
                        ),
                    )
                }
                _ => {}
            }
        }
    }

    /// Validates references and value ranges against a rule profile.
    /// Whether any kind of content uses this ID.
    pub fn contains_id(&self, id: &ContentId) -> bool {
        self.species.contains_key(id)
            || self.moves.contains_key(id)
            || self.abilities.contains_key(id)
            || self.items.contains_key(id)
            || self.trainers.contains_key(id)
            || self.maps.contains_key(id)
    }

    pub fn validate(&self, profile: &RuleProfile) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        let mut err = |loc: &ContentId, msg: String| {
            out.push(Diagnostic {
                location: loc.to_string(),
                message: msg,
            })
        };

        for (from, to) in &self.aliases {
            if self.contains_id(from) {
                err(from, "an alias source must not be existing content".into());
            }
            if self.aliases.contains_key(to) {
                err(from, format!("alias target `{to}` is itself an alias"));
            } else if !self.contains_id(to) {
                err(from, format!("alias target `{to}` does not exist"));
            }
        }

        for m in self.moves.values() {
            if !profile.has_type(m.ty) {
                err(
                    &m.id,
                    format!(
                        "type {:?} does not exist in profile {}",
                        m.ty, profile.edition
                    ),
                );
            }
            if m.pp == 0 {
                err(&m.id, "pp must be at least 1".into());
            }
            if let Some(acc) = m.accuracy
                && !(1..=100).contains(&acc)
            {
                err(&m.id, format!("accuracy {acc} must be within 1..=100"));
            }
            match m.category {
                MoveCategory::Status if m.power != 0 => {
                    err(&m.id, "status moves must have power 0".into())
                }
                MoveCategory::Physical | MoveCategory::Special if m.power == 0 => {
                    err(&m.id, "damaging moves need a power above 0".into())
                }
                _ => {}
            }
            if m.target == MoveTarget::User && m.category != MoveCategory::Status {
                err(&m.id, "damaging moves cannot target the user".into());
            }
            for e in &m.effects {
                match e {
                    MoveEffect::MultiHit { min, max } if min == &0 || min > max => {
                        err(&m.id, format!("invalid multi-hit range {min}..={max}"))
                    }
                    MoveEffect::Drain { denominator: 0, .. }
                    | MoveEffect::Recoil { denominator: 0, .. }
                    | MoveEffect::Heal { denominator: 0, .. } => {
                        err(&m.id, "fraction denominator must not be 0".into())
                    }
                    MoveEffect::StatChange(sc) if sc.stages == 0 || sc.stages.abs() > 6 => err(
                        &m.id,
                        format!("stat change of {} stages is invalid", sc.stages),
                    ),
                    MoveEffect::StatChange(sc) if sc.chance > 100 => {
                        err(&m.id, "chance must be ≤ 100".into())
                    }
                    MoveEffect::Status(sc) if sc.chance > 100 => {
                        err(&m.id, "chance must be ≤ 100".into())
                    }
                    MoveEffect::Flinch { chance } | MoveEffect::Confuse { chance }
                        if *chance > 100 =>
                    {
                        err(&m.id, "chance must be ≤ 100".into())
                    }
                    MoveEffect::Attract if !profile.has_attraction() => err(
                        &m.id,
                        format!("profile {} has no attraction", profile.edition),
                    ),
                    MoveEffect::KnockOff | MoveEffect::SwapItems if !profile.has_item_removal() => {
                        err(
                            &m.id,
                            format!("profile {} cannot remove or swap items", profile.edition),
                        )
                    }
                    MoveEffect::WeatherBall if profile.gen_no() < 3 => err(
                        &m.id,
                        format!("profile {} has no weather ball", profile.edition),
                    ),
                    MoveEffect::WeatherHeal if profile.gen_no() < 2 => {
                        err(&m.id, format!("profile {} has no weather", profile.edition))
                    }
                    MoveEffect::Taunt if profile.taunt_turns().is_none() => err(
                        &m.id,
                        format!("profile {} has no taunt (Gen 3+)", profile.edition),
                    ),
                    MoveEffect::Torment if !profile.has_torment() => err(
                        &m.id,
                        format!("profile {} has no torment (Gen 3+)", profile.edition),
                    ),
                    MoveEffect::BlockEscape if profile.gen_no() < 2 => err(
                        &m.id,
                        format!(
                            "profile {} has no escape blocking (Gen 2+)",
                            profile.edition
                        ),
                    ),
                    MoveEffect::Pivot if !profile.has_pivot_moves() => err(
                        &m.id,
                        format!("profile {} has no pivot moves (Gen 4+)", profile.edition),
                    ),
                    MoveEffect::Pivot if m.category == MoveCategory::Status => {
                        err(&m.id, "a pivot move must deal damage".into())
                    }
                    MoveEffect::Root if !profile.has_rooting() => err(
                        &m.id,
                        format!("profile {} has no rooting (Gen 3+)", profile.edition),
                    ),
                    MoveEffect::Imprison if !profile.has_imprison() => err(
                        &m.id,
                        format!("profile {} has no imprison (Gen 3+)", profile.edition),
                    ),
                    MoveEffect::Curse if !profile.has_curse() => err(
                        &m.id,
                        format!("profile {} has no curse (Gen 2+)", profile.edition),
                    ),
                    MoveEffect::Trap if profile.trap_turns().is_none() => err(
                        &m.id,
                        format!(
                            "profile {}: partial trapping of Gen 1 is not supported",
                            profile.edition
                        ),
                    ),
                    MoveEffect::SwapAbilities if !profile.has_abilities() => err(
                        &m.id,
                        format!("profile {} has no abilities", profile.edition),
                    ),
                    MoveEffect::SuppressAbility | MoveEffect::SetAbility { .. }
                        if !profile.has_ability_overwrite() =>
                    {
                        err(
                            &m.id,
                            format!("profile {} cannot overwrite abilities", profile.edition),
                        )
                    }
                    MoveEffect::SetAbility { ability } if !self.abilities.contains_key(ability) => {
                        err(&m.id, format!("unknown ability `{ability}`"))
                    }
                    MoveEffect::SetAbility { ability }
                        if self.abilities.get(ability).is_some_and(|a| a.fixed) =>
                    {
                        err(
                            &m.id,
                            format!("fixed ability `{ability}` cannot be handed out"),
                        )
                    }
                    MoveEffect::StealItem if !profile.has_held_items() => err(
                        &m.id,
                        format!("profile {} has no held items", profile.edition),
                    ),
                    MoveEffect::ClearHazards if !profile.has_hazard_clearing() => err(
                        &m.id,
                        format!(
                            "profile {} has no hazard clearing (Gen 2+)",
                            profile.edition
                        ),
                    ),
                    MoveEffect::Charge { .. } if m.category == MoveCategory::Status => {
                        err(&m.id, "a charging move must deal damage".into())
                    }
                    MoveEffect::HitsVanished { .. } if !profile.has_vanish_hits() => err(
                        &m.id,
                        format!(
                            "profile {} has no moves that reach vanished creatures (Gen 2+)",
                            profile.edition
                        ),
                    ),
                    MoveEffect::Charge {
                        vanish: Some(Vanish::Underwater),
                        ..
                    }
                    | MoveEffect::HitsVanished {
                        vanish: Vanish::Underwater,
                        ..
                    } if profile.gen_no() < 3 => err(
                        &m.id,
                        format!("profile {} has no diving (Gen 3+)", profile.edition),
                    ),
                    MoveEffect::Pursuit if !profile.has_pursuit() => err(
                        &m.id,
                        format!("profile {} has no pursuit moves (Gen 2+)", profile.edition),
                    ),
                    MoveEffect::ClearField if !profile.has_field_clearing() => err(
                        &m.id,
                        format!("profile {} has no field clearing (Gen 4+)", profile.edition),
                    ),
                    MoveEffect::SetScreen { screen } if !profile.has_screen(*screen) => err(
                        &m.id,
                        format!("profile {} has no side field {screen:?}", profile.edition),
                    ),
                    MoveEffect::SetHazard { hazard } if profile.hazard_layers(*hazard) == 0 => err(
                        &m.id,
                        format!("profile {} has no hazard {hazard:?}", profile.edition),
                    ),
                    _ => {}
                }
            }
        }

        let weather_ok = |w: Weather| match w {
            Weather::Hail => profile.gen_no() >= 3,
            _ => profile.gen_no() >= 2,
        };
        for m in self.moves.values() {
            for e in &m.effects {
                let weather = match e {
                    MoveEffect::SetWeather { weather }
                    | MoveEffect::WeatherAccuracy { weather, .. }
                    | MoveEffect::WeatherPower { weather, .. }
                    | MoveEffect::Charge {
                        skip_in: Some(weather),
                        ..
                    } => Some(weather),
                    _ => None,
                };
                if let Some(weather) = weather
                    && !weather_ok(*weather)
                {
                    err(
                        &m.id,
                        format!(
                            "weather {weather:?} does not exist in profile {}",
                            profile.edition
                        ),
                    );
                }
            }
        }

        if !self.abilities.is_empty() && !profile.has_abilities() {
            out.push(Diagnostic {
                location: "abilities.json".into(),
                message: format!(
                    "profile {} has no abilities; they will be ignored in battle",
                    profile.edition
                ),
            });
        }
        let mut err = |loc: &ContentId, msg: String| {
            out.push(Diagnostic {
                location: loc.to_string(),
                message: msg,
            })
        };
        for a in self.abilities.values() {
            if a.effects.is_empty() {
                err(&a.id, "an ability needs at least one effect".into());
            }
            for e in &a.effects {
                match e {
                    AbilityEffect::TypeImmunity {
                        heal_denominator: Some(0),
                        ..
                    } => err(&a.id, "heal_denominator must not be 0".into()),
                    AbilityEffect::ContactStatus { chance, .. }
                        if *chance == 0 || *chance > 100 =>
                    {
                        err(&a.id, format!("chance {chance} must be within 1..=100"))
                    }
                    AbilityEffect::EntryStatChange { stages, .. }
                        if *stages == 0 || stages.abs() > 6 =>
                    {
                        err(&a.id, format!("stat change of {stages} stages is invalid"))
                    }
                    AbilityEffect::FishingBite { percent: 0 } => {
                        err(&a.id, "a fishing bite change must not be 0 %".into())
                    }
                    AbilityEffect::EncounterRate { percent: 0 } => {
                        err(&a.id, "encounter rate percent must be > 0".into())
                    }
                    AbilityEffect::WeatherHeal { denominator: 0, .. } => {
                        err(&a.id, "weather heal denominator must not be 0".into())
                    }
                    AbilityEffect::EntryWeather { weather }
                    | AbilityEffect::WeatherSpeed { weather }
                    | AbilityEffect::WeatherHeal { weather, .. }
                        if !weather_ok(*weather) =>
                    {
                        err(
                            &a.id,
                            format!(
                                "weather {weather:?} does not exist in profile {}",
                                profile.edition
                            ),
                        )
                    }
                    AbilityEffect::TypeImmunity { ty, .. } | AbilityEffect::PinchBoost { ty }
                        if !profile.has_type(*ty) =>
                    {
                        err(
                            &a.id,
                            format!("type {ty:?} does not exist in profile {}", profile.edition),
                        )
                    }
                    _ => {}
                }
            }
        }

        for i in self.items.values() {
            if i.usable_in_battle && i.use_effect.is_none() {
                err(&i.id, "usable_in_battle requires a use_effect".into());
            }
            if !i.charms.is_empty() && !profile.has_charms() {
                err(
                    &i.id,
                    format!(
                        "charms are not supported by profile {} (Black 2/White 2+)",
                        profile.edition
                    ),
                );
            }
            match &i.use_effect {
                Some(UseEffect::Revive { denominator: 0 }) => {
                    err(&i.id, "revive denominator must not be 0".into())
                }
                Some(UseEffect::HealHp { amount: Some(0) }) => {
                    err(&i.id, "heal amount must be above 0".into())
                }
                Some(UseEffect::Ball {
                    modifier,
                    bonus,
                    after_catch,
                }) => {
                    if !after_catch.is_empty() && profile.gen_no() < 2 {
                        err(
                            &i.id,
                            format!(
                                "catch effects are not supported by profile {} (Gen 2+)",
                                profile.edition
                            ),
                        );
                    }
                    if *modifier == Some(0) {
                        err(&i.id, "ball modifier must be above 0".into());
                    }
                    for effect in after_catch {
                        match effect {
                            CatchEffect::FriendshipBonus { .. } if profile.gen_no() < 3 => err(
                                &i.id,
                                format!(
                                    "profile {} has no friendship bonus balls (Gen 3+)",
                                    profile.edition
                                ),
                            ),
                            CatchEffect::FriendshipBonus { amount: 0 } => {
                                err(&i.id, "friendship bonus must be above 0".into())
                            }
                            _ => {}
                        }
                    }
                    if !bonus.is_empty() && profile.gen_no() < 2 {
                        err(
                            &i.id,
                            format!(
                                "ball bonuses are not supported by profile {} (Gen 2+)",
                                profile.edition
                            ),
                        );
                    }
                    if !bonus.is_empty() && modifier.is_none() {
                        err(
                            &i.id,
                            "a ball that always catches cannot have bonuses".into(),
                        );
                    }
                    for b in bonus {
                        let problem = match b {
                            BallBonus::TargetType { types, modifier } => {
                                if types.is_empty() {
                                    Some("type bonus needs at least one type")
                                } else if *modifier == 0 {
                                    Some("bonus modifier must be above 0")
                                } else {
                                    None
                                }
                            }
                            BallBonus::FirstTurn { modifier: 0 } => {
                                Some("bonus modifier must be above 0")
                            }
                            BallBonus::Turns { per_turn, max } => {
                                if *per_turn == 0 || *max < 4096 {
                                    Some("turn bonus needs per_turn > 0 and max ≥ 4096")
                                } else {
                                    None
                                }
                            }
                            BallBonus::LowLevel { level, per_level } => {
                                if *level < 2 || *per_level == 0 {
                                    Some("level bonus needs level ≥ 2 and per_level > 0")
                                } else {
                                    None
                                }
                            }
                            BallBonus::Setting { settings, modifier } => {
                                if settings.is_empty() {
                                    Some("setting bonus needs at least one setting")
                                } else if *modifier == 0 {
                                    Some("bonus modifier must be above 0")
                                } else {
                                    None
                                }
                            }
                            BallBonus::Caught { modifier: 0 } => {
                                Some("bonus modifier must be above 0")
                            }
                            BallBonus::Caught { .. } if profile.gen_no() < 3 => {
                                Some("caught-species bonus needs Gen 3+")
                            }
                            BallBonus::FirstTurn { .. } | BallBonus::Caught { .. } => None,
                        };
                        if let Some(p) = problem {
                            err(&i.id, p.into());
                        }
                    }
                }
                Some(UseEffect::Repel { steps: 0 }) => {
                    err(&i.id, "repel steps must be above 0".into())
                }
                Some(UseEffect::Treat) if i.friendship == 0 => {
                    err(&i.id, "a treat needs a friendship change".into())
                }
                Some(UseEffect::TeachMove { r#move, .. }) if !self.moves.contains_key(r#move) => {
                    err(
                        &i.id,
                        format!("teach_move references unknown move `{move}`"),
                    )
                }
                _ => {}
            }
            if i.friendship != 0 && profile.gen_no() < 2 {
                err(
                    &i.id,
                    format!("profile {} has no friendship (Gen 2+)", profile.edition),
                );
            }
            if i.friendship != 0 && i.use_effect.is_none() {
                err(
                    &i.id,
                    "a friendship change needs a use effect (e.g. `treat`)".into(),
                );
            }
            if !i.held.is_empty() && !profile.has_held_items() {
                err(
                    &i.id,
                    format!("profile {} has no held items", profile.edition),
                );
            }
            for h in &i.held {
                match h {
                    HeldEffect::Leftovers { denominator: 0 }
                    | HeldEffect::PinchHeal {
                        denominator: Some(0),
                        ..
                    } => err(&i.id, "denominator must not be 0".into()),
                    HeldEffect::PinchHeal {
                        amount: None,
                        denominator: None,
                    } => err(&i.id, "pinch_heal needs an amount or a denominator".into()),
                    HeldEffect::BreedIvCount { count } if !(1..=6).contains(count) => err(
                        &i.id,
                        format!("breed_iv_count {count} must be within 1..=6"),
                    ),
                    HeldEffect::FriendshipBoost { .. } if profile.gen_no() < 3 => err(
                        &i.id,
                        format!(
                            "profile {} has no friendship boost items (Gen 3+)",
                            profile.edition
                        ),
                    ),
                    HeldEffect::ExpBoost { percent } if *percent == 0 => {
                        err(&i.id, "exp boost percent must be above 0".into())
                    }
                    HeldEffect::FriendshipBoost { percent } if *percent == 0 => {
                        err(&i.id, "friendship boost percent must be above 0".into())
                    }
                    HeldEffect::FreeSwitch if profile.gen_no() < 4 => err(
                        &i.id,
                        format!(
                            "profile {} has no free_switch items (Gen 4+)",
                            profile.edition
                        ),
                    ),
                    HeldEffect::TypeBoost { ty, .. } if !profile.has_type(*ty) => err(
                        &i.id,
                        format!("type {ty:?} does not exist in profile {}", profile.edition),
                    ),
                    _ => {}
                }
            }
        }

        for s in self.species.values() {
            for a in &s.abilities {
                if !self.abilities.contains_key(a) {
                    err(&s.id, format!("references unknown ability `{a}`"));
                }
            }
            if s.abilities.len() > 2 {
                err(&s.id, "a species has at most two regular abilities".into());
            }
            if s.types.is_empty() || s.types.len() > 2 {
                err(&s.id, "a species needs one or two types".into());
            }
            for t in &s.types {
                if !profile.has_type(*t) {
                    err(
                        &s.id,
                        format!("type {t:?} does not exist in profile {}", profile.edition),
                    );
                }
            }
            for stat in monforge_domain::Stat::ALL {
                let v = s.base_stats.get(stat);
                if v == 0 || v > 255 {
                    err(
                        &s.id,
                        format!("base stat {stat:?} = {v} must be within 1..=255"),
                    );
                }
            }
            if let Some(f) = s.female_eighths
                && f > 8
            {
                err(&s.id, format!("female_eighths {f} must be within 0..=8"));
            }
            for mv in &s.tutor_moves {
                if !self.moves.contains_key(mv) {
                    err(&s.id, format!("tutor move references unknown move `{mv}`"));
                }
            }
            for mv in &s.machine_moves {
                if !self.moves.contains_key(mv) {
                    err(
                        &s.id,
                        format!("machine move references unknown move `{mv}`"),
                    );
                }
            }
            if let Some(item) = &s.breed_item {
                if profile.gen_no() < 3 {
                    err(
                        &s.id,
                        format!(
                            "breed_item is not supported by profile {} (Gen 3+)",
                            profile.edition
                        ),
                    );
                }
                if !self.items.contains_key(item) {
                    err(
                        &s.id,
                        format!("breed_item references unknown item `{item}`"),
                    );
                }
                if s.evolution_methods().is_empty() {
                    err(&s.id, "breed_item needs a species that evolves".into());
                }
            }
            for (lv, mv) in &s.learnset {
                if !(1..=100).contains(lv) {
                    err(&s.id, format!("learnset level {lv} must be within 1..=100"));
                }
                if !self.moves.contains_key(mv) {
                    err(&s.id, format!("learnset references unknown move `{mv}`"));
                }
            }
            if !s.learnset.iter().any(|(lv, _)| *lv == 1) {
                err(&s.id, "learnset needs at least one level-1 move".into());
            }
            if let Some((lv, target)) = &s.evolves_at_level {
                if !self.species.contains_key(target) {
                    err(&s.id, format!("evolves into unknown species `{target}`"));
                }
                if target == &s.id {
                    err(&s.id, "a species cannot evolve into itself".into());
                }
                if !(2..=100).contains(lv) {
                    err(
                        &s.id,
                        format!("evolution level {lv} must be within 2..=100"),
                    );
                }
            }
            for m in &s.evolutions {
                self.check_evolution(profile, s, m, &mut err);
            }
            for mv in &s.egg_moves {
                if !self.moves.contains_key(mv) {
                    err(&s.id, format!("egg move references unknown move `{mv}`"));
                }
            }
            let exclusive = [EggGroup::Ditto, EggGroup::Undiscovered];
            if s.egg_groups.len() > 2
                || (s.egg_groups.len() > 1 && s.egg_groups.iter().any(|g| exclusive.contains(g)))
            {
                err(
                    &s.id,
                    "a species has one or two egg groups; ditto and undiscovered stand alone"
                        .into(),
                );
            }
            if s.egg_cycles == 0 {
                err(&s.id, "egg_cycles must be at least 1".into());
            }
        }
        crate::world_check::validate(self, profile, &mut out);
        out
    }
}
