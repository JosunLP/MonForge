use crate::Diagnostic;
use monforge_domain::{
    AbilityDef, AbilityEffect, ContentId, Dex, HeldEffect, ItemDef, MoveCategory, MoveDef,
    MoveEffect, MoveTarget, SpeciesDef, UseEffect, Weather,
};
use monforge_rules::RuleProfile;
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
}

/// Species, move, ability and item definitions of a project.
#[derive(Debug, Clone, Default)]
pub struct ContentPack {
    pub species: BTreeMap<ContentId, SpeciesDef>,
    pub moves: BTreeMap<ContentId, MoveDef>,
    pub abilities: BTreeMap<ContentId, AbilityDef>,
    pub items: BTreeMap<ContentId, ItemDef>,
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
}

/// File names of a content directory.
pub const CONTENT_FILES: [&str; 4] = ["moves.json", "abilities.json", "items.json", "species.json"];

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<Vec<T>>, PackError> {
    if !path.exists() {
        return Ok(None);
    }
    let meta = std::fs::metadata(path).map_err(|source| PackError::Io {
        path: path.into(),
        source,
    })?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(PackError::TooLarge { path: path.into() });
    }
    let text = std::fs::read_to_string(path).map_err(|source| PackError::Io {
        path: path.into(),
        source,
    })?;
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|source| PackError::Json {
            path: path.into(),
            source,
        })
}

impl ContentPack {
    /// Loads the [`CONTENT_FILES`] of a content directory. Missing files
    /// are treated as empty.
    pub fn load_dir(dir: &Path) -> Result<Self, PackError> {
        let mut pack = ContentPack::default();
        for m in read_json::<MoveDef>(&dir.join("moves.json"))?.unwrap_or_default() {
            pack.add_move(m)?;
        }
        for a in read_json::<AbilityDef>(&dir.join("abilities.json"))?.unwrap_or_default() {
            pack.add_ability(a)?;
        }
        for i in read_json::<ItemDef>(&dir.join("items.json"))?.unwrap_or_default() {
            pack.add_item(i)?;
        }
        for s in read_json::<SpeciesDef>(&dir.join("species.json"))?.unwrap_or_default() {
            pack.add_species(s)?;
        }
        Ok(pack)
    }

    /// Builds a pack from in-memory JSON documents, e.g. content embedded
    /// into a mobile build. Each argument may be empty.
    pub fn from_json(
        moves: &str,
        abilities: &str,
        items: &str,
        species: &str,
    ) -> Result<Self, PackError> {
        fn parse<T: DeserializeOwned>(name: &str, text: &str) -> Result<Vec<T>, PackError> {
            if text.trim().is_empty() {
                return Ok(Vec::new());
            }
            serde_json::from_str(text).map_err(|source| PackError::Json {
                path: name.into(),
                source,
            })
        }
        let mut pack = ContentPack::default();
        for m in parse::<MoveDef>("moves.json", moves)? {
            pack.add_move(m)?;
        }
        for a in parse::<AbilityDef>("abilities.json", abilities)? {
            pack.add_ability(a)?;
        }
        for i in parse::<ItemDef>("items.json", items)? {
            pack.add_item(i)?;
        }
        for s in parse::<SpeciesDef>("species.json", species)? {
            pack.add_species(s)?;
        }
        Ok(pack)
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

    /// Validates references and value ranges against a rule profile.
    pub fn validate(&self, profile: &RuleProfile) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        let mut err = |loc: &ContentId, msg: String| {
            out.push(Diagnostic {
                location: loc.to_string(),
                message: msg,
            })
        };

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
                    MoveEffect::Flinch { chance } if *chance > 100 => {
                        err(&m.id, "chance must be ≤ 100".into())
                    }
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
                if let MoveEffect::SetWeather { weather } = e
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
                    AbilityEffect::EntryWeather { weather }
                    | AbilityEffect::WeatherSpeed { weather }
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
            match &i.use_effect {
                Some(UseEffect::Revive { denominator: 0 }) => {
                    err(&i.id, "revive denominator must not be 0".into())
                }
                Some(UseEffect::HealHp { amount: Some(0) }) => {
                    err(&i.id, "heal amount must be above 0".into())
                }
                Some(UseEffect::Ball { modifier: Some(0) }) => {
                    err(&i.id, "ball modifier must be above 0".into())
                }
                _ => {}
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
        }
        out
    }
}
