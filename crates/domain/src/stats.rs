use serde::{Deserialize, Serialize};

/// Permanent stats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stat {
    Hp,
    Attack,
    Defense,
    SpAttack,
    SpDefense,
    Speed,
}

impl Stat {
    pub const ALL: [Stat; 6] = [
        Stat::Hp,
        Stat::Attack,
        Stat::Defense,
        Stat::SpAttack,
        Stat::SpDefense,
        Stat::Speed,
    ];
}

/// Stats that can be modified by in-battle stages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BattleStat {
    Attack,
    Defense,
    SpAttack,
    SpDefense,
    Speed,
    Accuracy,
    Evasion,
}

impl BattleStat {
    pub const ALL: [BattleStat; 7] = [
        BattleStat::Attack,
        BattleStat::Defense,
        BattleStat::SpAttack,
        BattleStat::SpDefense,
        BattleStat::Speed,
        BattleStat::Accuracy,
        BattleStat::Evasion,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }
}

/// Six values, one per [`Stat`]. Used for base stats, IVs/DVs, EVs/stat
/// experience and computed stats alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct StatBlock {
    pub hp: u16,
    pub attack: u16,
    pub defense: u16,
    pub sp_attack: u16,
    pub sp_defense: u16,
    pub speed: u16,
}

impl StatBlock {
    pub const fn uniform(v: u16) -> Self {
        Self {
            hp: v,
            attack: v,
            defense: v,
            sp_attack: v,
            sp_defense: v,
            speed: v,
        }
    }

    pub const fn get(&self, stat: Stat) -> u16 {
        match stat {
            Stat::Hp => self.hp,
            Stat::Attack => self.attack,
            Stat::Defense => self.defense,
            Stat::SpAttack => self.sp_attack,
            Stat::SpDefense => self.sp_defense,
            Stat::Speed => self.speed,
        }
    }

    pub fn set(&mut self, stat: Stat, value: u16) {
        match stat {
            Stat::Hp => self.hp = value,
            Stat::Attack => self.attack = value,
            Stat::Defense => self.defense = value,
            Stat::SpAttack => self.sp_attack = value,
            Stat::SpDefense => self.sp_defense = value,
            Stat::Speed => self.speed = value,
        }
    }

    pub fn total(&self) -> u32 {
        Stat::ALL.iter().map(|s| u32::from(self.get(*s))).sum()
    }
}

/// The 25 natures (generation 3+). Each raises one stat by 10 % and lowers
/// another by 10 %; five are neutral.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Nature {
    Hardy,
    Lonely,
    Brave,
    Adamant,
    Naughty,
    Bold,
    Docile,
    Relaxed,
    Impish,
    Lax,
    Timid,
    Hasty,
    Serious,
    Jolly,
    Naive,
    Modest,
    Mild,
    Quiet,
    Bashful,
    Rash,
    Calm,
    Gentle,
    Sassy,
    Careful,
    Quirky,
}

impl Nature {
    pub const ALL: [Nature; 25] = [
        Nature::Hardy,
        Nature::Lonely,
        Nature::Brave,
        Nature::Adamant,
        Nature::Naughty,
        Nature::Bold,
        Nature::Docile,
        Nature::Relaxed,
        Nature::Impish,
        Nature::Lax,
        Nature::Timid,
        Nature::Hasty,
        Nature::Serious,
        Nature::Jolly,
        Nature::Naive,
        Nature::Modest,
        Nature::Mild,
        Nature::Quiet,
        Nature::Bashful,
        Nature::Rash,
        Nature::Calm,
        Nature::Gentle,
        Nature::Sassy,
        Nature::Careful,
        Nature::Quirky,
    ];

    /// Natures are laid out as a 5×5 grid of (raised, lowered) over
    /// Attack, Defense, Speed, SpAttack, SpDefense.
    const GRID: [Stat; 5] = [
        Stat::Attack,
        Stat::Defense,
        Stat::Speed,
        Stat::SpAttack,
        Stat::SpDefense,
    ];

    pub fn from_index(index: u8) -> Nature {
        Self::ALL[usize::from(index) % 25]
    }

    /// `(raised, lowered)`, or `None` for neutral natures.
    pub fn modifiers(self) -> Option<(Stat, Stat)> {
        let i = self as usize;
        let (up, down) = (i / 5, i % 5);
        (up != down).then(|| (Self::GRID[up], Self::GRID[down]))
    }

    /// Multiplier in percent (90, 100 or 110) for `stat`.
    pub fn percent(self, stat: Stat) -> u32 {
        match self.modifiers() {
            Some((up, _)) if up == stat => 110,
            Some((_, down)) if down == stat => 90,
            _ => 100,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nature_grid() {
        assert_eq!(Nature::Hardy.modifiers(), None);
        assert_eq!(
            Nature::Adamant.modifiers(),
            Some((Stat::Attack, Stat::SpAttack))
        );
        assert_eq!(Nature::Timid.modifiers(), Some((Stat::Speed, Stat::Attack)));
        assert_eq!(
            Nature::Modest.modifiers(),
            Some((Stat::SpAttack, Stat::Attack))
        );
        assert_eq!(
            Nature::Calm.modifiers(),
            Some((Stat::SpDefense, Stat::Attack))
        );
        assert_eq!(
            Nature::Jolly.modifiers(),
            Some((Stat::Speed, Stat::SpAttack))
        );
        let neutral = Nature::ALL
            .iter()
            .filter(|n| n.modifiers().is_none())
            .count();
        assert_eq!(neutral, 5);
    }
}
