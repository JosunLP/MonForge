use monforge_domain::Type;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Main-series generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Generation {
    Gen1 = 1,
    Gen2 = 2,
    Gen3 = 3,
    Gen4 = 4,
    Gen5 = 5,
    Gen6 = 6,
}

impl Generation {
    pub const fn number(self) -> u8 {
        self as u8
    }
}

/// Reference editions (concept §3.1). Rule profiles are edition based, not
/// only generation based (concept §7.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Edition {
    RedBlue,
    Yellow,
    GoldSilver,
    Crystal,
    RubySapphire,
    Emerald,
    FireRedLeafGreen,
    DiamondPearl,
    Platinum,
    HeartGoldSoulSilver,
    BlackWhite,
    Black2White2,
    XY,
    OmegaRubyAlphaSapphire,
}

impl Edition {
    pub const ALL: [Edition; 14] = [
        Edition::RedBlue,
        Edition::Yellow,
        Edition::GoldSilver,
        Edition::Crystal,
        Edition::RubySapphire,
        Edition::Emerald,
        Edition::FireRedLeafGreen,
        Edition::DiamondPearl,
        Edition::Platinum,
        Edition::HeartGoldSoulSilver,
        Edition::BlackWhite,
        Edition::Black2White2,
        Edition::XY,
        Edition::OmegaRubyAlphaSapphire,
    ];

    pub const fn generation(self) -> Generation {
        use Edition::*;
        match self {
            RedBlue | Yellow => Generation::Gen1,
            GoldSilver | Crystal => Generation::Gen2,
            RubySapphire | Emerald | FireRedLeafGreen => Generation::Gen3,
            DiamondPearl | Platinum | HeartGoldSoulSilver => Generation::Gen4,
            BlackWhite | Black2White2 => Generation::Gen5,
            XY | OmegaRubyAlphaSapphire => Generation::Gen6,
        }
    }

    /// Profile identifier used in `monforge.toml`, e.g. `gen6-oras`.
    pub const fn profile_id(self) -> &'static str {
        use Edition::*;
        match self {
            RedBlue => "gen1-rb",
            Yellow => "gen1-y",
            GoldSilver => "gen2-gs",
            Crystal => "gen2-c",
            RubySapphire => "gen3-rs",
            Emerald => "gen3-e",
            FireRedLeafGreen => "gen3-frlg",
            DiamondPearl => "gen4-dp",
            Platinum => "gen4-pt",
            HeartGoldSoulSilver => "gen4-hgss",
            BlackWhite => "gen5-bw",
            Black2White2 => "gen5-b2w2",
            XY => "gen6-xy",
            OmegaRubyAlphaSapphire => "gen6-oras",
        }
    }
}

impl fmt::Display for Edition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.profile_id())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown rule profile `{0}`")]
pub struct UnknownProfile(pub String);

impl FromStr for Edition {
    type Err = UnknownProfile;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Edition::ALL
            .into_iter()
            .find(|e| e.profile_id() == s)
            .ok_or_else(|| UnknownProfile(s.to_owned()))
    }
}

/// Stat stages a critical hit ignores, per generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CritStages {
    /// Gen 1: every stage, screens and the burn penalty are ignored.
    All,
    /// Gen 2: stages and screens are ignored only when the attacker's
    /// stage is not higher than the defender's.
    AllUnlessAttackerAhead,
    /// Gen 3+: lowered attack, raised defense and screens are ignored.
    Unfavourable,
}

/// Compatibility modes (concept §7.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Compatibility {
    /// Documented rules of the reference edition.
    #[default]
    EditionAccurate,
    /// Additionally enables selected, explicitly tested quirks.
    HistoricExtended,
    /// Deliberate fixes and comfort features.
    Modernized,
    /// Individually assembled rules.
    Custom,
}

/// How stats are computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StatSystem {
    /// DVs (0–15) and stat experience (gen 1–2).
    DvStatExp,
    /// IVs (0–31), EVs (0–252) and natures (gen 3+).
    IvEvNature,
}

/// The fully resolved rule set used by the simulation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleProfile {
    pub edition: Edition,
    pub compatibility: Compatibility,
    /// Version of the rule implementation, stored in saves (concept §13.1).
    pub rules_version: u32,
}

/// Current version of the rule implementation.
pub const RULES_VERSION: u32 = 2;

impl RuleProfile {
    pub fn new(edition: Edition, compatibility: Compatibility) -> Self {
        Self {
            edition,
            compatibility,
            rules_version: RULES_VERSION,
        }
    }

    pub fn generation(&self) -> Generation {
        self.edition.generation()
    }

    pub fn gen_no(&self) -> u8 {
        self.generation().number()
    }

    pub fn stat_system(&self) -> StatSystem {
        if self.gen_no() <= 2 {
            StatSystem::DvStatExp
        } else {
            StatSystem::IvEvNature
        }
    }

    /// Whether a type exists in this profile.
    pub fn has_type(&self, ty: Type) -> bool {
        match ty {
            Type::Dark | Type::Steel => self.gen_no() >= 2,
            Type::Fairy => self.gen_no() >= 6,
            _ => true,
        }
    }

    /// Physical/special split per move from gen 4; per type before.
    pub fn split_by_move(&self) -> bool {
        self.gen_no() >= 4
    }

    pub fn has_abilities(&self) -> bool {
        self.gen_no() >= 3
    }

    /// Gen 1 quirk (historic-extended only): moves with 100 % accuracy
    /// miss 1 in 256 times because the hit check compares against 255.
    pub fn gen1_miss_quirk(&self) -> bool {
        self.gen_no() == 1 && self.compatibility == Compatibility::HistoricExtended
    }

    /// Turns a side field lasts, counting the turn it was set; `None`
    /// (Gen 1) means until the creature that set it leaves the field.
    /// Tailwind lasts 3 turns in Gen 4 and 4 from Gen 5.
    pub fn screen_turns(&self, screen: monforge_domain::Screen) -> Option<u8> {
        use monforge_domain::Screen;
        match screen {
            Screen::Tailwind if self.gen_no() == 4 => Some(3),
            Screen::Tailwind => Some(4),
            _ => (self.gen_no() >= 2).then_some(5),
        }
    }

    /// Whether the side field exists in this profile (tailwind: Gen 4+).
    pub fn has_screen(&self, screen: monforge_domain::Screen) -> bool {
        screen != monforge_domain::Screen::Tailwind || self.gen_no() >= 4
    }

    /// Screens double the defending stat (Gen 1–2) instead of reducing
    /// the final damage (Gen 3+).
    pub fn screens_double_defense(&self) -> bool {
        self.gen_no() <= 2
    }

    /// Maximum layers of an entry hazard; 0 if it does not exist.
    pub fn hazard_layers(&self, hazard: monforge_domain::Hazard) -> u8 {
        use monforge_domain::Hazard;
        match hazard {
            Hazard::Spikes if self.gen_no() >= 3 => 3,
            Hazard::Spikes if self.gen_no() == 2 => 1,
            Hazard::StealthRock if self.gen_no() >= 4 => 1,
            Hazard::ToxicSpikes if self.gen_no() >= 4 => 2,
            _ => 0,
        }
    }

    /// Range of turns a confusion lasts (counted when the creature tries to
    /// act). Gen 1–6: 1–4.
    pub fn confusion_turns(&self) -> (u32, u32) {
        (1, 4)
    }

    /// Chance in percent that a confused creature hits itself (Gen 1–6:
    /// 50 %).
    pub fn confusion_self_hit_percent(&self) -> u32 {
        50
    }

    /// Whether the infatuation condition exists (Gen 2+).
    pub fn has_attraction(&self) -> bool {
        self.gen_no() >= 2
    }

    /// Maximum nickname length in characters (concept §8.12): ten up to
    /// Gen 5, twelve from Gen 6.
    pub fn nickname_max_len(&self) -> usize {
        if self.gen_no() >= 6 { 12 } else { 10 }
    }

    /// Trees can be shaken for wild creatures (headbutt-like) only in the
    /// Johto editions.
    pub fn has_headbutt_trees(&self) -> bool {
        matches!(
            self.edition,
            Edition::GoldSilver | Edition::Crystal | Edition::HeartGoldSoulSilver
        )
    }

    /// Move tutors exist in Crystal and from Emerald/FireRed/LeafGreen on
    /// (Ruby/Sapphire have none).
    pub fn has_move_tutors(&self) -> bool {
        self.edition == Edition::Crystal
            || (self.gen_no() >= 3 && self.edition != Edition::RubySapphire)
    }

    /// The move reminder (relearning level-up moves) exists from Gen 3.
    pub fn has_move_reminder(&self) -> bool {
        self.gen_no() >= 3
    }

    /// The lead's ability influences wild levels outside battle (Emerald
    /// and Gen 4+).
    pub fn has_lead_encounter_abilities(&self) -> bool {
        self.edition == Edition::Emerald || self.gen_no() >= 4
    }

    /// Changing the storage box saves the game in Gen 1–2.
    pub fn box_change_saves(&self) -> bool {
        self.gen_no() <= 2
    }

    /// Move-teaching items are not used up from Gen 5.
    pub fn machines_reusable(&self) -> bool {
        self.gen_no() >= 5
    }

    /// Seasons exist in the generation 5 editions.
    pub fn has_seasons(&self) -> bool {
        self.gen_no() == 5
    }

    /// Boxes can be renamed from Gen 2, with up to 8 characters.
    pub fn box_name_max_len(&self) -> Option<usize> {
        (self.gen_no() >= 2).then_some(8)
    }

    pub fn has_held_items(&self) -> bool {
        self.gen_no() >= 2
    }

    /// Moves that knock off or swap held items exist (Gen 3+); stealing
    /// needs only held items (Gen 2+).
    pub fn has_item_removal(&self) -> bool {
        self.gen_no() >= 3
    }

    /// Abilities can be suppressed or overwritten by moves (Gen 4+);
    /// swapping exists since Gen 3 ([`Self::has_abilities`]).
    pub fn has_ability_overwrite(&self) -> bool {
        self.gen_no() >= 4
    }

    /// Knock Off deals 1.5× damage when the target holds an item (Gen 6).
    pub fn knock_off_boost(&self) -> bool {
        self.gen_no() >= 6
    }

    pub fn has_breeding(&self) -> bool {
        self.gen_no() >= 2
    }

    /// Passive bag charms (egg and shiny charm) exist from Black 2/White 2.
    pub fn has_charms(&self) -> bool {
        self.edition == Edition::Black2White2 || self.gen_no() >= 6
    }

    pub fn has_contests(&self) -> bool {
        use Edition::*;
        matches!(
            self.edition,
            RubySapphire | Emerald | DiamondPearl | Platinum | OmegaRubyAlphaSapphire
        )
    }

    pub fn has_secret_bases(&self) -> bool {
        use Edition::*;
        matches!(
            self.edition,
            RubySapphire | Emerald | OmegaRubyAlphaSapphire
        )
    }

    pub fn has_mega_evolution(&self) -> bool {
        self.gen_no() >= 6
    }

    pub fn has_primal_reversion(&self) -> bool {
        self.edition == Edition::OmegaRubyAlphaSapphire
    }

    pub fn has_double_battles(&self) -> bool {
        self.gen_no() >= 3
    }

    /// Turns a partial trap lasts (`min`, `max`), `None` in Gen 1 whose
    /// trapping moves work differently (not supported).
    pub fn trap_turns(&self) -> Option<(u32, u32)> {
        match self.gen_no() {
            1 => None,
            2..=4 => Some((2, 5)),
            _ => Some((4, 5)),
        }
    }

    /// Turns a disabled move stays blocked (`min`, `max`). Assumption:
    /// Gen 1 1–8, Gen 2 1–7, Gen 3 2–5, Gen 4 4–7, Gen 5+ 4.
    pub fn disable_turns(&self) -> (u32, u32) {
        match self.gen_no() {
            1 => (1, 8),
            2 => (1, 7),
            3 => (2, 5),
            4 => (4, 7),
            _ => (4, 4),
        }
    }

    /// Gen 1 disables a random move instead of the last one used.
    pub fn disable_random_move(&self) -> bool {
        self.gen_no() == 1
    }

    /// Turns a taunt lasts (`min`, `max`); `None` before Gen 3.
    /// Gen 3: 2, Gen 4: 3–5, Gen 5+: 3 (counting the current turn).
    pub fn taunt_turns(&self) -> Option<(u32, u32)> {
        match self.gen_no() {
            1 | 2 => None,
            3 => Some((2, 2)),
            4 => Some((3, 5)),
            _ => Some((3, 3)),
        }
    }

    /// Torment exists from Gen 3.
    pub fn has_torment(&self) -> bool {
        self.gen_no() >= 3
    }

    /// From Gen 4, escape items and abilities also work while trapped.
    pub fn escape_ignores_traps(&self) -> bool {
        self.gen_no() >= 4
    }

    /// From Gen 6, ghost types cannot be trapped.
    pub fn ghosts_escape_traps(&self) -> bool {
        self.gen_no() >= 6
    }

    /// From Gen 5, the game offers another repel when one wears off.
    pub fn repel_prompt(&self) -> bool {
        self.gen_no() >= 5
    }

    /// Moves that reach vanished creatures exist from Gen 2.
    pub fn has_vanish_hits(&self) -> bool {
        self.gen_no() >= 2
    }

    /// Hazard-clearing attacks (rapid-spin-like) exist from Gen 2.
    pub fn has_hazard_clearing(&self) -> bool {
        self.gen_no() >= 2
    }

    /// Critical-hit stages added by focus energy (Gen 2: 1, Gen 3+: 2;
    /// Gen 1 scales the threshold instead, see `roll_crit` in battle).
    pub fn focus_energy_stages(&self) -> u8 {
        match self.gen_no() {
            1 => 0,
            2 => 1,
            _ => 2,
        }
    }

    /// Gen 1 quirk (historic-extended only): focus energy quarters the
    /// critical-hit threshold instead of quadrupling it.
    pub fn gen1_focus_energy_bug(&self) -> bool {
        self.gen_no() == 1 && self.compatibility == Compatibility::HistoricExtended
    }

    /// Moves that strike switching targets first (pursuit-like) exist
    /// from Gen 2.
    pub fn has_pursuit(&self) -> bool {
        self.gen_no() >= 2
    }

    /// Moves that clear the target's side of the field (defog-like)
    /// exist from Gen 4.
    pub fn has_field_clearing(&self) -> bool {
        self.gen_no() >= 4
    }

    /// From Gen 6, field clearing also removes the entry hazards on the
    /// user's own side.
    pub fn field_clearing_reaches_user(&self) -> bool {
        self.gen_no() >= 6
    }

    /// Switch-out attacks (u-turn-like) exist from Gen 4.
    pub fn has_pivot_moves(&self) -> bool {
        self.gen_no() >= 4
    }

    /// Rooting moves exist from Gen 3.
    pub fn has_rooting(&self) -> bool {
        self.gen_no() >= 3
    }

    /// Imprison exists from Gen 3.
    pub fn has_imprison(&self) -> bool {
        self.gen_no() >= 3
    }

    /// Imprison fails in Gen 3–4 when no opponent knows one of the user's
    /// moves; from Gen 5 it always succeeds.
    pub fn imprison_needs_shared_move(&self) -> bool {
        self.gen_no() <= 4
    }

    /// Curse exists from Gen 2.
    pub fn has_curse(&self) -> bool {
        self.gen_no() >= 2
    }

    /// Denominator of the trap damage per turn (1/16, Gen 6: 1/8).
    pub fn trap_denominator(&self) -> u32 {
        if self.gen_no() >= 6 { 8 } else { 16 }
    }

    /// Healing fraction `(num, den)` of weather-dependent healing moves.
    /// Gen 2: full in sun; Gen 3+: 2/3 in sun; 1/2 without and 1/4 in
    /// other weather.
    pub fn weather_heal(&self, weather: Option<monforge_domain::Weather>) -> (u32, u32) {
        use monforge_domain::Weather;
        match weather {
            None => (1, 2),
            Some(Weather::Sun) if self.gen_no() == 2 => (1, 1),
            Some(Weather::Sun) => (2, 3),
            Some(_) => (1, 4),
        }
    }

    /// Forcing a switch works in trainer battles (Gen 2+); in Gen 1 it
    /// only ends wild battles.
    pub fn force_switch_in_trainer_battles(&self) -> bool {
        self.gen_no() >= 2
    }

    /// Triple battles exist from Gen 5 (concept §8.2).
    pub fn has_triple_battles(&self) -> bool {
        self.gen_no() >= 5
    }

    pub fn has_triple_and_rotation_battles(&self) -> bool {
        self.gen_no() >= 5
    }

    pub fn has_horde_encounters(&self) -> bool {
        self.gen_no() >= 6
    }

    pub fn has_sky_and_inverse_battles(&self) -> bool {
        self.edition == Edition::XY
    }

    /// Critical-hit damage multiplier as `(num, den)`.
    pub fn crit_multiplier(&self) -> (u32, u32) {
        if self.gen_no() >= 6 { (3, 2) } else { (2, 1) }
    }

    /// Which stat stages a critical hit ignores (concept §8.3).
    pub fn crit_stages(&self) -> CritStages {
        match self.gen_no() {
            1 => CritStages::All,
            2 => CritStages::AllUnlessAttackerAhead,
            _ => CritStages::Unfavourable,
        }
    }

    /// Critical-hit chance for a crit stage (gen 2+) as `(num, den)`.
    pub fn crit_chance(&self, stage: u8) -> (u32, u32) {
        let table: &[(u32, u32)] = if self.gen_no() >= 6 {
            &[(1, 16), (1, 8), (1, 2), (1, 1)]
        } else {
            &[(1, 16), (1, 8), (1, 4), (1, 3), (1, 2)]
        };
        table[usize::from(stage).min(table.len() - 1)]
    }

    /// Fraction of max HP lost to burn and regular poison per turn.
    pub fn residual_denominator(&self) -> u32 {
        if self.gen_no() == 1 { 16 } else { 8 }
    }

    /// Percent chance per turn to thaw out.
    pub fn thaw_percent(&self) -> u32 {
        match self.gen_no() {
            1 => 0,
            2 => 10,
            _ => 20,
        }
    }

    /// Range of sleep turns (inclusive).
    pub fn sleep_turns(&self) -> (u32, u32) {
        match self.gen_no() {
            1 => (1, 7),
            2 => (1, 6),
            3 | 4 => (2, 5),
            _ => (1, 3),
        }
    }

    /// Electric types are immune to paralysis from gen 6.
    pub fn electric_paralysis_immunity(&self) -> bool {
        self.gen_no() >= 6
    }

    /// Damage random roll range (inclusive) and its divisor.
    pub fn damage_roll(&self) -> (u32, u32, u32) {
        if self.gen_no() <= 2 {
            (217, 255, 255)
        } else {
            (85, 100, 100)
        }
    }

    /// Shiny chance as `(num, den)` for random generation (gen 3+).
    pub fn shiny_chance(&self) -> (u32, u32) {
        if self.gen_no() >= 6 {
            (1, 4096)
        } else {
            (1, 8192)
        }
    }

    pub fn max_iv(&self) -> u16 {
        if self.gen_no() <= 2 { 15 } else { 31 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_ids_roundtrip() {
        for e in Edition::ALL {
            assert_eq!(e.profile_id().parse::<Edition>().unwrap(), e);
        }
        assert!("gen7-sm".parse::<Edition>().is_err());
    }

    #[test]
    fn feature_availability() {
        let rb = RuleProfile::new(Edition::RedBlue, Compatibility::EditionAccurate);
        let oras = RuleProfile::new(Edition::OmegaRubyAlphaSapphire, Compatibility::Modernized);
        assert!(!rb.has_type(Type::Dark));
        assert!(!rb.has_breeding());
        assert!(oras.has_type(Type::Fairy));
        assert!(oras.has_primal_reversion());
        assert!(oras.has_contests());
        assert!(!RuleProfile::new(Edition::XY, Compatibility::EditionAccurate).has_contests());
    }
}
