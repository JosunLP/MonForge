//! Display texts for the prototype UI (German).
//!
//! Content stores localisation keys such as `species.emberkit`; until the
//! localisation system exists the key is turned into a readable name.

use crate::session::SlotView;
use monforge_battle::{BattleEvent, Outcome, Position};
use monforge_domain::{
    BattleStat, ContentId, Creature, Dex, ItemCategory, NonVolatileStatus, Weather,
};
use monforge_inventory::{PartyError, ShopError, UseError, UseOutcome};
use std::collections::HashMap;

/// `move.flame_lash` → `Flame Lash`.
pub fn display_name(key: &str) -> String {
    let raw = key.rsplit('.').next().unwrap_or(key);
    raw.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Localised text for a key, or a readable fallback derived from it.
pub fn tr(dex: &dyn Dex, key: &str) -> String {
    dex.text(key)
        .map_or_else(|| display_name(key), str::to_string)
}

/// A dialog line: localisation keys (`text.…`) are translated, plain
/// texts are shown as written.
pub fn dialog(dex: &dyn Dex, line: &str) -> String {
    if line.starts_with(monforge_content::TEXT_KEY_PREFIX) {
        dex.text(line).unwrap_or(line).to_string()
    } else {
        line.to_string()
    }
}

/// Display name of a language code.
pub fn language_name(code: &str) -> &str {
    match code {
        "de" => "Deutsch",
        "en" => "English",
        "fr" => "Français",
        "es" => "Español",
        "it" => "Italiano",
        other => other,
    }
}

pub fn species_name(dex: &dyn Dex, id: &ContentId) -> String {
    dex.species(id)
        .map_or_else(|| id.name().to_string(), |s| tr(dex, &s.name))
}

pub fn creature_name(dex: &dyn Dex, c: &Creature) -> String {
    c.nickname
        .clone()
        .unwrap_or_else(|| species_name(dex, &c.species))
}

fn stat_name(stat: BattleStat) -> &'static str {
    match stat {
        BattleStat::Attack => "Angriff",
        BattleStat::Defense => "Verteidigung",
        BattleStat::SpAttack => "Spezial-Angriff",
        BattleStat::SpDefense => "Spezial-Verteidigung",
        BattleStat::Speed => "Initiative",
        BattleStat::Accuracy => "Genauigkeit",
        BattleStat::Evasion => "Ausweichen",
    }
}

pub fn status_name(status: NonVolatileStatus) -> &'static str {
    match status {
        NonVolatileStatus::Burn => "VER",
        NonVolatileStatus::Freeze => "GEF",
        NonVolatileStatus::Paralysis => "PAR",
        NonVolatileStatus::Poison => "GIF",
        NonVolatileStatus::BadPoison => "GIF+",
        NonVolatileStatus::Sleep => "SLF",
    }
}

fn weather_name(w: Weather) -> &'static str {
    match w {
        Weather::Rain => "Regen",
        Weather::Sun => "Sonne",
        Weather::Sandstorm => "Sandsturm",
        Weather::Hail => "Hagel",
    }
}

pub fn pocket_name(category: ItemCategory) -> &'static str {
    match category {
        ItemCategory::Medicine => "Medizin",
        ItemCategory::Ball => "Bälle",
        ItemCategory::Battle => "Kampf",
        ItemCategory::Held => "Tragen",
        ItemCategory::Berry => "Beeren",
        ItemCategory::Key => "Basis",
        ItemCategory::Other => "Sonstiges",
    }
}

pub fn use_outcome(name: &str, outcome: UseOutcome) -> String {
    match outcome {
        UseOutcome::Healed { amount } => format!("{name} erholt sich um {amount} KP."),
        UseOutcome::Cured { status } => {
            format!("{name} ist nicht mehr {}.", status_name(status))
        }
        UseOutcome::Revived { hp } => format!("{name} ist wieder kampfbereit ({hp} KP)."),
        UseOutcome::PpRestored => format!("Die AP von {name} wurden aufgefüllt."),
    }
}

pub fn use_error(e: &UseError) -> String {
    match e {
        UseError::NoEffect => "Das hätte keine Wirkung.".into(),
        UseError::NotUsable(_) => "Das kann hier nicht benutzt werden.".into(),
        UseError::NotInBag(_) | UseError::UnknownItem(_) => "Dieses Item fehlt.".into(),
    }
}

pub fn shop_error(e: &ShopError) -> String {
    match e {
        ShopError::NotEnoughMoney => "Dafür reichen deine Münzen nicht.".into(),
        ShopError::BagFull => "Davon kannst du nicht mehr tragen.".into(),
        ShopError::NotTradable(_) => "Das kann nicht gehandelt werden.".into(),
        ShopError::NotInBag | ShopError::UnknownItem(_) | ShopError::ZeroAmount => {
            "Ungültige Auswahl.".into()
        }
    }
}

pub fn party_error(e: &PartyError) -> String {
    match e {
        PartyError::PartyFull => "Das Team ist voll (max. 6).".into(),
        PartyError::BoxFull => "Die Box ist voll.".into(),
        PartyError::LastHealthy => "Mindestens ein kampffähiges Wesen muss im Team bleiben.".into(),
        PartyError::NoSuchMember(_) | PartyError::NoSuchBoxed(_) => "Ungültige Auswahl.".into(),
    }
}

/// A log line for an event, or `None` for events that are only shown
/// through HP bars and effects.
pub fn describe(
    e: &BattleEvent,
    field: &HashMap<Position, SlotView>,
    dex: &dyn Dex,
) -> Option<String> {
    let who = |p: &Position| {
        let name = field.get(p).map_or("?", |v| v.name.as_str()).to_string();
        if p.side == 0 {
            name
        } else {
            format!("Gegn. {name}")
        }
    };
    let item = |id: &ContentId| {
        dex.item(id)
            .map_or_else(|| id.name().to_string(), |d| tr(dex, &d.name))
    };
    Some(match e {
        BattleEvent::TurnStarted { .. }
        | BattleEvent::HitCount { .. }
        | BattleEvent::ExperienceGained { .. } => return None,
        BattleEvent::SwitchedIn { pos, .. } => format!("{} erscheint!", who(pos)),
        BattleEvent::MoveUsed { pos, move_id } => {
            let mv = dex
                .move_def(move_id)
                .map_or_else(|| move_id.name().to_string(), |m| tr(dex, &m.name));
            format!("{} setzt {mv} ein!", who(pos))
        }
        BattleEvent::Struggled { pos } => format!("{} wehrt sich verzweifelt!", who(pos)),
        BattleEvent::NoTarget { .. } => "Es schlägt fehl!".into(),
        BattleEvent::Missed { pos, .. } => format!("{} verfehlt das Ziel.", who(pos)),
        BattleEvent::NoEffect { target } => format!("Keine Wirkung auf {}...", who(target)),
        BattleEvent::AbilityActivated { pos, ability } => {
            let name = dex
                .ability(ability)
                .map_or_else(|| ability.name().to_string(), |a| tr(dex, &a.name));
            format!("[{name} von {}]", who(pos))
        }
        BattleEvent::HeldItemActivated { pos, item: i } => {
            format!("{} nutzt {}.", who(pos), item(i))
        }
        BattleEvent::Damaged {
            target,
            critical,
            effectiveness,
            ..
        } => {
            let mut parts = Vec::new();
            if *critical {
                parts.push("Volltreffer!");
            }
            if effectiveness.is_super_effective() {
                parts.push("Sehr effektiv!");
            } else if effectiveness.is_not_very_effective() {
                parts.push("Nicht sehr effektiv...");
            }
            if parts.is_empty() {
                return None;
            }
            format!("{} - {}", who(target), parts.join(" "))
        }
        BattleEvent::Endured { pos } => format!("{} hält durch!", who(pos)),
        BattleEvent::Healed { pos, amount, .. } => {
            format!("{} erholt sich (+{amount} KP).", who(pos))
        }
        BattleEvent::Recoil { pos, .. } => format!("{} erleidet Rückstoß.", who(pos)),
        BattleEvent::StatusApplied { pos, status } => {
            format!("{} ist jetzt {}.", who(pos), status_name(*status))
        }
        BattleEvent::StatusCured { pos, .. } => format!("{} ist wieder fit.", who(pos)),
        BattleEvent::StatusFailed { pos } => format!("Bei {} wirkt das nicht.", who(pos)),
        BattleEvent::StageChanged {
            pos, stat, delta, ..
        } => {
            let dir = if *delta > 0 { "steigt" } else { "sinkt" };
            format!("{}: {} {dir}.", who(pos), stat_name(*stat))
        }
        BattleEvent::StageUnchanged { pos, stat } => {
            format!(
                "{}: {} verändert sich nicht weiter.",
                who(pos),
                stat_name(*stat)
            )
        }
        BattleEvent::FastAsleep { pos } => format!("{} schläft.", who(pos)),
        BattleEvent::WokeUp { pos } => format!("{} wacht auf!", who(pos)),
        BattleEvent::FrozenSolid { pos } => format!("{} ist eingefroren.", who(pos)),
        BattleEvent::Thawed { pos } => format!("{} ist aufgetaut.", who(pos)),
        BattleEvent::FullyParalyzed { pos } => format!("{} ist paralysiert!", who(pos)),
        BattleEvent::Flinched { pos } => format!("{} schreckt zurück.", who(pos)),
        BattleEvent::ResidualDamage { pos, status, .. } => {
            format!("{} leidet unter {}.", who(pos), status_name(*status))
        }
        BattleEvent::WeatherStarted { weather } => format!("{} setzt ein.", weather_name(*weather)),
        BattleEvent::WeatherEnded { weather } => format!("{} lässt nach.", weather_name(*weather)),
        BattleEvent::WeatherDamage { pos, weather, .. } => {
            format!(
                "{} wird vom {} getroffen.",
                who(pos),
                weather_name(*weather)
            )
        }
        BattleEvent::ItemUsed { item: i, .. } => format!("Du setzt {} ein.", item(i)),
        BattleEvent::PpRestored { .. } => "AP wurden aufgefüllt.".into(),
        BattleEvent::Revived { .. } => "Ein Teammitglied ist wieder kampfbereit!".into(),
        BattleEvent::CaptureAttempt { caught, shakes, .. } => {
            if *caught {
                "Gefangen!".into()
            } else {
                format!("{}x gewackelt... und befreit!", shakes)
            }
        }
        BattleEvent::Fainted { pos, .. } => format!("{} ist kampfunfähig!", who(pos)),
        BattleEvent::LevelUp { level, .. } => format!("Level {level} erreicht!"),
        BattleEvent::MoveLearned { move_id, .. } => {
            let mv = dex
                .move_def(move_id)
                .map_or_else(|| move_id.name().to_string(), |m| tr(dex, &m.name));
            format!("{mv} erlernt!")
        }
        BattleEvent::MoveNotLearned { .. } => return None,
        BattleEvent::FleeFailed { .. } => "Flucht misslungen!".into(),
        BattleEvent::BattleEnded { outcome } => match outcome {
            Outcome::Won { winner: 0 } => "Du hast gewonnen!".into(),
            Outcome::Won { .. } => "Du hast verloren...".into(),
            Outcome::Fled { .. } => "Erfolgreich geflohen.".into(),
            Outcome::Caught { .. } => "Das Wesen wurde gefangen.".into(),
        },
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn display_names() {
        assert_eq!(super::display_name("move.flame_lash"), "Flame Lash");
        assert_eq!(super::display_name("species.emberkit"), "Emberkit");
        assert_eq!(super::display_name("plain"), "Plain");
    }
}
