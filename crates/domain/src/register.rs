//! The creature register: which species the player has seen and caught
//! (concept §8.6, §8.12).

use crate::ContentId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Species the player has seen and caught. Caught species always count as
/// seen. Stored in save data; sorted sets keep the order stable.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatureRegister {
    #[serde(default)]
    pub seen: BTreeSet<ContentId>,
    #[serde(default)]
    pub caught: BTreeSet<ContentId>,
}

impl CreatureRegister {
    /// Records a sighting. Returns `true` if the species is new.
    pub fn see(&mut self, species: &ContentId) -> bool {
        if self.seen.contains(species) {
            return false;
        }
        self.seen.insert(species.clone())
    }

    /// Records a species as caught (and seen). Returns `true` if it was
    /// not caught before.
    pub fn catch(&mut self, species: &ContentId) -> bool {
        self.see(species);
        if self.caught.contains(species) {
            return false;
        }
        self.caught.insert(species.clone())
    }

    /// Number of species seen (caught ones included).
    pub fn seen_count(&self) -> usize {
        self.seen.len()
    }

    /// Number of species caught.
    pub fn caught_count(&self) -> usize {
        self.caught.len()
    }

    pub fn has_seen(&self, species: &ContentId) -> bool {
        self.seen.contains(species)
    }

    pub fn has_caught(&self, species: &ContentId) -> bool {
        self.caught.contains(species)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caught_species_count_as_seen() {
        let a: ContentId = ContentId::try_from("demo:a".to_string()).unwrap();
        let b: ContentId = ContentId::try_from("demo:b".to_string()).unwrap();
        let mut r = CreatureRegister::default();
        assert!(r.see(&a));
        assert!(!r.see(&a));
        assert!(r.catch(&b));
        assert!(!r.catch(&b));
        assert!(r.catch(&a));
        assert_eq!((r.seen_count(), r.caught_count()), (2, 2));
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<CreatureRegister>(&json).unwrap(), r);
        assert_eq!(
            serde_json::from_str::<CreatureRegister>("{}").unwrap(),
            CreatureRegister::default()
        );
    }
}
