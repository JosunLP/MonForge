use crate::Diagnostic;
use monforge_domain::{ContentId, Dex, MoveCategory, MoveDef, MoveEffect, MoveTarget, SpeciesDef};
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

/// Species and move definitions of a project.
#[derive(Debug, Clone, Default)]
pub struct ContentPack {
    pub species: BTreeMap<ContentId, SpeciesDef>,
    pub moves: BTreeMap<ContentId, MoveDef>,
}

impl Dex for ContentPack {
    fn species(&self, id: &ContentId) -> Option<&SpeciesDef> {
        self.species.get(id)
    }
    fn move_def(&self, id: &ContentId) -> Option<&MoveDef> {
        self.moves.get(id)
    }
}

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
    /// Loads `species.json` and `moves.json` from a content directory.
    pub fn load_dir(dir: &Path) -> Result<Self, PackError> {
        let mut pack = ContentPack::default();
        for m in read_json::<MoveDef>(&dir.join("moves.json"))?.unwrap_or_default() {
            pack.add_move(m)?;
        }
        for s in read_json::<SpeciesDef>(&dir.join("species.json"))?.unwrap_or_default() {
            pack.add_species(s)?;
        }
        Ok(pack)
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

        for s in self.species.values() {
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
