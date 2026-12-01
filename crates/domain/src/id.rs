use serde::{Deserialize, Serialize};
use std::fmt;

/// A stable, namespaced content identifier such as `demo:emberkit`.
///
/// IDs are independent of file names and ordering (concept §14.3), so content
/// files can be renamed or reordered without breaking save games.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ContentId(String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ContentIdError {
    #[error("content id `{0}` must have the form `namespace:name`")]
    MissingNamespace(String),
    #[error("content id `{0}` may only contain a-z, 0-9, `_`, `-`, `.` and `/`")]
    InvalidCharacter(String),
}

impl ContentId {
    pub fn new(raw: impl Into<String>) -> Result<Self, ContentIdError> {
        let raw = raw.into();
        let Some((ns, name)) = raw.split_once(':') else {
            return Err(ContentIdError::MissingNamespace(raw));
        };
        if ns.is_empty() || name.is_empty() {
            return Err(ContentIdError::MissingNamespace(raw));
        }
        let ok = |s: &str| {
            s.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-./".contains(c))
        };
        if !ok(ns) || !ok(name) {
            return Err(ContentIdError::InvalidCharacter(raw));
        }
        Ok(Self(raw))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn namespace(&self) -> &str {
        self.0.split_once(':').map(|(ns, _)| ns).unwrap_or_default()
    }

    pub fn name(&self) -> &str {
        self.0.split_once(':').map(|(_, n)| n).unwrap_or_default()
    }
}

impl TryFrom<String> for ContentId {
    type Error = ContentIdError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<ContentId> for String {
    fn from(value: ContentId) -> Self {
        value.0
    }
}

impl fmt::Display for ContentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for ContentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ContentId({})", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_ids() {
        let id = ContentId::new("demo:emberkit").unwrap();
        assert_eq!(id.namespace(), "demo");
        assert_eq!(id.name(), "emberkit");
    }

    #[test]
    fn rejects_invalid_ids() {
        assert!(ContentId::new("emberkit").is_err());
        assert!(ContentId::new(":x").is_err());
        assert!(ContentId::new("Demo:x").is_err());
        assert!(ContentId::new("demo:x y").is_err());
    }

    #[test]
    fn serde_roundtrip_validates() {
        let id: ContentId = serde_json::from_str("\"demo:a\"").unwrap();
        assert_eq!(serde_json::to_string(&id).unwrap(), "\"demo:a\"");
        assert!(serde_json::from_str::<ContentId>("\"nope\"").is_err());
    }
}
