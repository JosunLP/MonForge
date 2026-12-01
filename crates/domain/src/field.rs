use serde::{Deserialize, Serialize};

/// Field-wide weather (generation 2+).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weather {
    Rain,
    Sun,
    Sandstorm,
    /// Available from generation 3.
    Hail,
}
