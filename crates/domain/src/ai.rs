use serde::{Deserialize, Serialize};

/// How a battle AI chooses its actions (concept §8.5). Trainers pick one
/// in their content definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiPolicy {
    /// Uniformly random legal move (wild creatures).
    Random,
    /// Picks the move with the highest expected damage.
    #[default]
    Greedy,
    /// Greedy, but also switches to a better-suited reserve, heals with
    /// items from its bag at low HP and spreads attacks with its partner
    /// in double battles.
    Smart,
}
