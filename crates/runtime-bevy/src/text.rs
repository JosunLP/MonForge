//! Display texts. Every visible string goes through the content's
//! localisation (`Dex::text`); the runtime's own UI texts are installed
//! as `ui.*` keys by [`crate::i18n`].

use crate::session::SlotView;
use monforge_battle::{BattleEvent, MoveBlock, Outcome, Position};
use monforge_domain::{
    BattleStat, ContentId, Creature, Dex, Hazard, ItemCategory, NonVolatileStatus, Screen, Type,
    Weather,
};
use monforge_inventory::{HoldError, PartyError, ShopError, UseError, UseOutcome};
use std::collections::HashMap;

/// `move.flame_lash` → `Flame Lash` (fallback for untranslated keys).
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

/// Localised text for a content key, or a readable fallback derived from it.
pub fn tr(dex: &dyn Dex, key: &str) -> String {
    dex.text(key)
        .map_or_else(|| display_name(key), str::to_string)
}

/// A UI text (`ui.*`); the key itself if it is missing.
pub fn t(dex: &dyn Dex, key: &str) -> String {
    dex.text(key).unwrap_or(key).to_string()
}

/// A UI text with `{name}` placeholders filled in.
pub fn tf(dex: &dyn Dex, key: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut s = t(dex, key);
    for (name, value) in args {
        s = s.replace(&format!("{{{name}}}"), &value.to_string());
    }
    s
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

/// Localised name of a type (`ui.type.<type>`).
pub fn type_name(dex: &dyn Dex, ty: Type) -> String {
    let key = serde_json::to_value(ty)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default();
    t(dex, &format!("ui.type.{key}"))
}

pub fn creature_name(dex: &dyn Dex, c: &Creature) -> String {
    c.nickname
        .clone()
        .unwrap_or_else(|| species_name(dex, &c.species))
}

/// "Name Lv5  20/20 KP [PAR]" for menus.
pub fn member_line(
    dex: &dyn Dex,
    name: &str,
    level: u8,
    hp: u16,
    max: u16,
    status: Option<NonVolatileStatus>,
) -> String {
    let status = status
        .map(|s| format!(" [{}]", status_name(dex, s)))
        .unwrap_or_default();
    format!(
        "{name} {}  {}{status}",
        tf(dex, "ui.level", &[("level", &level)]),
        tf(dex, "ui.hp", &[("hp", &hp), ("max", &max)])
    )
}

pub fn item_name(dex: &dyn Dex, id: &ContentId) -> String {
    dex.item(id)
        .map_or_else(|| id.name().to_string(), |d| tr(dex, &d.name))
}

pub fn move_name(dex: &dyn Dex, id: &ContentId) -> String {
    dex.move_def(id)
        .map_or_else(|| id.name().to_string(), |m| tr(dex, &m.name))
}

fn stat_name(dex: &dyn Dex, stat: BattleStat) -> String {
    t(
        dex,
        match stat {
            BattleStat::Attack => "ui.stat.attack",
            BattleStat::Defense => "ui.stat.defense",
            BattleStat::SpAttack => "ui.stat.sp_attack",
            BattleStat::SpDefense => "ui.stat.sp_defense",
            BattleStat::Speed => "ui.stat.speed",
            BattleStat::Accuracy => "ui.stat.accuracy",
            BattleStat::Evasion => "ui.stat.evasion",
        },
    )
}

pub fn status_name(dex: &dyn Dex, status: NonVolatileStatus) -> String {
    t(
        dex,
        match status {
            NonVolatileStatus::Burn => "ui.status.burn",
            NonVolatileStatus::Freeze => "ui.status.freeze",
            NonVolatileStatus::Paralysis => "ui.status.paralysis",
            NonVolatileStatus::Poison => "ui.status.poison",
            NonVolatileStatus::BadPoison => "ui.status.bad_poison",
            NonVolatileStatus::Sleep => "ui.status.sleep",
        },
    )
}

fn weather_name(dex: &dyn Dex, w: Weather) -> String {
    t(
        dex,
        match w {
            Weather::Rain => "ui.weather.rain",
            Weather::Sun => "ui.weather.sun",
            Weather::Sandstorm => "ui.weather.sandstorm",
            Weather::Hail => "ui.weather.hail",
        },
    )
}

fn ability_name(dex: &dyn Dex, ability: &ContentId) -> String {
    dex.ability(ability)
        .map_or_else(|| ability.name().to_string(), |a| tr(dex, &a.name))
}

fn screen_name(dex: &dyn Dex, s: Screen) -> String {
    t(
        dex,
        match s {
            Screen::Reflect => "ui.screen.reflect",
            Screen::LightScreen => "ui.screen.light_screen",
            Screen::Mist => "ui.screen.mist",
            Screen::Tailwind => "ui.screen.tailwind",
        },
    )
}

fn hazard_name(dex: &dyn Dex, h: Hazard) -> String {
    t(
        dex,
        match h {
            Hazard::Spikes => "ui.hazard.spikes",
            Hazard::StealthRock => "ui.hazard.stealth_rock",
            Hazard::ToxicSpikes => "ui.hazard.toxic_spikes",
        },
    )
}

fn side_name(dex: &dyn Dex, side: u8) -> String {
    t(
        dex,
        if side == 0 {
            "ui.side.own"
        } else {
            "ui.side.foe"
        },
    )
}

pub fn pocket_name(dex: &dyn Dex, category: ItemCategory) -> String {
    t(
        dex,
        match category {
            ItemCategory::Medicine => "ui.pocket.medicine",
            ItemCategory::Ball => "ui.pocket.ball",
            ItemCategory::Battle => "ui.pocket.battle",
            ItemCategory::Held => "ui.pocket.held",
            ItemCategory::Berry => "ui.pocket.berry",
            ItemCategory::Key => "ui.pocket.key",
            ItemCategory::Other => "ui.pocket.other",
        },
    )
}

pub fn use_outcome(dex: &dyn Dex, name: &str, outcome: UseOutcome) -> String {
    match outcome {
        UseOutcome::Healed { amount } => tf(
            dex,
            "ui.use.healed",
            &[("name", &name), ("amount", &amount)],
        ),
        UseOutcome::Cured { status } => tf(
            dex,
            "ui.use.cured",
            &[("name", &name), ("status", &status_name(dex, status))],
        ),
        UseOutcome::Revived { hp } => tf(dex, "ui.use.revived", &[("name", &name), ("hp", &hp)]),
        UseOutcome::PpRestored => tf(dex, "ui.use.pp", &[("name", &name)]),
        UseOutcome::Evolved { into, .. } => tf(
            dex,
            "ui.result.evolved",
            &[("before", &name), ("after", &species_name(dex, &into))],
        ),
        UseOutcome::Learned {
            r#move,
            forgot: None,
        } => tf(
            dex,
            "ui.use.learned",
            &[("name", &name), ("move", &move_name(dex, &r#move))],
        ),
        UseOutcome::Learned {
            r#move,
            forgot: Some(old),
        } => tf(
            dex,
            "ui.learn.replaced",
            &[
                ("name", &name),
                ("old", &move_name(dex, &old)),
                ("move", &move_name(dex, &r#move)),
            ],
        ),
        UseOutcome::Friendship { before, after } => tf(
            dex,
            if after > before {
                "ui.use.friendlier"
            } else {
                "ui.use.less_friendly"
            },
            &[("name", &name)],
        ),
    }
}

pub fn use_error(dex: &dyn Dex, e: &UseError) -> String {
    t(
        dex,
        match e {
            UseError::NoEffect => "ui.use.no_effect",
            UseError::CannotLearn => "ui.use.cannot_learn",
            UseError::MovesFull => "ui.use.moves_full",
            UseError::NotUsable(_) => "ui.use.not_usable",
            UseError::NotInBag(_) | UseError::UnknownItem(_) => "ui.use.missing",
        },
    )
}

pub fn hold_error(dex: &dyn Dex, e: &HoldError) -> String {
    t(
        dex,
        match e {
            HoldError::NotAvailable | HoldError::CannotHold(_) => "ui.hold.cannot",
            HoldError::NotInBag(_) => "ui.use.missing",
            HoldError::NothingHeld => "ui.hold.nothing",
            HoldError::BagFull => "ui.shop.bag_full",
        },
    )
}

pub fn shop_error(dex: &dyn Dex, e: &ShopError) -> String {
    t(
        dex,
        match e {
            ShopError::NotEnoughMoney => "ui.shop.no_money",
            ShopError::BagFull => "ui.shop.bag_full",
            ShopError::NotTradable(_) => "ui.shop.not_tradable",
            ShopError::NotInBag | ShopError::UnknownItem(_) | ShopError::ZeroAmount => {
                "ui.invalid_choice"
            }
        },
    )
}

pub fn party_error(dex: &dyn Dex, e: &PartyError) -> String {
    t(
        dex,
        match e {
            PartyError::PartyFull => "ui.party.full",
            PartyError::BoxFull => "ui.party.box_full",
            PartyError::LastHealthy => "ui.party.last_healthy",
            PartyError::BagFull => "ui.party.bag_full",
            PartyError::NoSuchMember(_) | PartyError::NoSuchBoxed(_) => "ui.invalid_choice",
        },
    )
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
            tf(dex, "ui.battle.foe", &[("name", &name)])
        }
    };
    let w = |key: &str, p: &Position| tf(dex, key, &[("who", &who(p))]);
    Some(match e {
        BattleEvent::TurnStarted { .. }
        | BattleEvent::HitCount { .. }
        | BattleEvent::ExperienceGained { .. }
        | BattleEvent::MoveNotLearned { .. } => return None,
        BattleEvent::SwitchedIn { pos, .. } => w("ui.ev.switched_in", pos),
        BattleEvent::MoveUsed { pos, move_id } => tf(
            dex,
            "ui.ev.move_used",
            &[("who", &who(pos)), ("move", &move_name(dex, move_id))],
        ),
        BattleEvent::Struggled { pos } => w("ui.ev.struggled", pos),
        BattleEvent::NoTarget { .. } => t(dex, "ui.ev.failed"),
        BattleEvent::Missed { pos, .. } => w("ui.ev.missed", pos),
        BattleEvent::NoEffect { target } => w("ui.ev.no_effect", target),
        BattleEvent::AbilityActivated { pos, ability } => {
            let name = ability_name(dex, ability);
            tf(
                dex,
                "ui.ev.ability",
                &[("who", &who(pos)), ("ability", &name)],
            )
        }
        BattleEvent::HeldItemActivated { pos, item } => tf(
            dex,
            "ui.ev.held_item",
            &[("who", &who(pos)), ("item", &item_name(dex, item))],
        ),
        BattleEvent::Damaged {
            target,
            critical,
            effectiveness,
            ..
        } => {
            let mut notes = Vec::new();
            if *critical {
                notes.push(t(dex, "ui.ev.critical"));
            }
            if effectiveness.is_super_effective() {
                notes.push(t(dex, "ui.ev.super_effective"));
            } else if effectiveness.is_not_very_effective() {
                notes.push(t(dex, "ui.ev.not_very_effective"));
            }
            if notes.is_empty() {
                return None;
            }
            tf(
                dex,
                "ui.ev.damage_note",
                &[("who", &who(target)), ("notes", &notes.join(" "))],
            )
        }
        BattleEvent::Endured { pos } => w("ui.ev.endured", pos),
        BattleEvent::Healed { pos, amount, .. } => tf(
            dex,
            "ui.ev.healed",
            &[("who", &who(pos)), ("amount", amount)],
        ),
        BattleEvent::Recoil { pos, .. } => w("ui.ev.recoil", pos),
        BattleEvent::StatusApplied { pos, status } => tf(
            dex,
            "ui.ev.status",
            &[("who", &who(pos)), ("status", &status_name(dex, *status))],
        ),
        BattleEvent::StatusCured { pos, .. } => w("ui.ev.cured", pos),
        BattleEvent::StatusFailed { pos } => w("ui.ev.status_failed", pos),
        BattleEvent::StageChanged {
            pos, stat, delta, ..
        } => tf(
            dex,
            if *delta > 0 {
                "ui.ev.stat_up"
            } else {
                "ui.ev.stat_down"
            },
            &[("who", &who(pos)), ("stat", &stat_name(dex, *stat))],
        ),
        BattleEvent::StageUnchanged { pos, stat } => tf(
            dex,
            "ui.ev.stat_limit",
            &[("who", &who(pos)), ("stat", &stat_name(dex, *stat))],
        ),
        BattleEvent::FastAsleep { pos } => w("ui.ev.asleep", pos),
        BattleEvent::WokeUp { pos } => w("ui.ev.woke", pos),
        BattleEvent::FrozenSolid { pos } => w("ui.ev.frozen", pos),
        BattleEvent::Thawed { pos } => w("ui.ev.thawed", pos),
        BattleEvent::FullyParalyzed { pos } => w("ui.ev.paralyzed", pos),
        BattleEvent::Flinched { pos } => w("ui.ev.flinched", pos),
        BattleEvent::Confused { pos } => w("ui.ev.confused", pos),
        BattleEvent::IsConfused { pos } => w("ui.ev.is_confused", pos),
        BattleEvent::ConfusionEnded { pos } => w("ui.ev.confusion_end", pos),
        BattleEvent::HurtItself { pos, .. } => w("ui.ev.hurt_itself", pos),
        BattleEvent::Attracted { pos, by } => tf(
            dex,
            "ui.ev.attracted",
            &[("who", &who(pos)), ("other", &who(by))],
        ),
        BattleEvent::ImmobilizedByLove { pos, by } => tf(
            dex,
            "ui.ev.in_love",
            &[("who", &who(pos)), ("other", &who(by))],
        ),
        BattleEvent::AttractionEnded { pos } => w("ui.ev.love_end", pos),
        BattleEvent::Seeded { pos } => w("ui.ev.seeded", pos),
        BattleEvent::SeedDrain { pos, .. } => w("ui.ev.seed_drain", pos),
        BattleEvent::Trapped { pos, by } => tf(
            dex,
            "ui.ev.trapped",
            &[("who", &who(pos)), ("other", &who(by))],
        ),
        BattleEvent::TrapDamage { pos, .. } => w("ui.ev.trap_damage", pos),
        BattleEvent::TrapEnded { pos } => w("ui.ev.trap_end", pos),
        BattleEvent::ForcedOut { pos } => w("ui.ev.forced_out", pos),
        BattleEvent::Anchored { pos } => w("ui.ev.anchored", pos),
        BattleEvent::ItemHeldFast { pos } => w("ui.ev.item_held_fast", pos),
        BattleEvent::StatDropPrevented { pos } => w("ui.ev.stat_drop_prevented", pos),
        BattleEvent::Disabled { pos, move_id } => tf(
            dex,
            "ui.ev.disabled",
            &[("who", &who(pos)), ("move", &move_name(dex, move_id))],
        ),
        BattleEvent::DisableEnded { pos } => w("ui.ev.disable_end", pos),
        BattleEvent::Taunted { pos } => w("ui.ev.taunted", pos),
        BattleEvent::TauntEnded { pos } => w("ui.ev.taunt_end", pos),
        BattleEvent::Tormented { pos } => w("ui.ev.tormented", pos),
        BattleEvent::Imprisoned { pos } => w("ui.ev.imprisoned", pos),
        BattleEvent::Rooted { pos } => w("ui.ev.rooted", pos),
        BattleEvent::Focused { pos } => w("ui.ev.focused", pos),
        BattleEvent::ShiftedToCenter { to, .. } => w("ui.ev.shifted_to_center", to),
        BattleEvent::Charging { pos, move_id } => tf(
            dex,
            "ui.ev.charging",
            &[("who", &who(pos)), ("move", &move_name(dex, move_id))],
        ),
        BattleEvent::Pivoted { pos } => w("ui.ev.pivoted", pos),
        BattleEvent::RootHeal { pos, .. } => w("ui.ev.root_heal", pos),
        BattleEvent::EscapeBlocked { pos, .. } => w("ui.ev.escape_blocked", pos),
        BattleEvent::MoveBlocked {
            pos,
            move_id,
            reason,
        } => tf(
            dex,
            match reason {
                MoveBlock::Disabled => "ui.ev.blocked_disabled",
                MoveBlock::Taunted => "ui.ev.blocked_taunted",
                MoveBlock::Tormented => "ui.ev.blocked_tormented",
                MoveBlock::Imprisoned => "ui.ev.blocked_imprisoned",
            },
            &[("who", &who(pos)), ("move", &move_name(dex, move_id))],
        ),
        BattleEvent::CurseLaid { pos, target, .. } => tf(
            dex,
            "ui.ev.cursed",
            &[("who", &who(pos)), ("other", &who(target))],
        ),
        BattleEvent::CurseDamage { pos, .. } => w("ui.ev.curse_damage", pos),
        BattleEvent::AbilitySuppressed { pos } => w("ui.ev.ability_suppressed", pos),
        BattleEvent::AbilitiesSwapped { pos, with } => tf(
            dex,
            "ui.ev.abilities_swapped",
            &[("who", &who(pos)), ("other", &who(with))],
        ),
        BattleEvent::AbilityChanged { pos, ability } => tf(
            dex,
            "ui.ev.ability_changed",
            &[("who", &who(pos)), ("ability", &ability_name(dex, ability))],
        ),
        BattleEvent::ItemKnockedOff { pos, item } => tf(
            dex,
            "ui.ev.knocked_off",
            &[("who", &who(pos)), ("item", &item_name(dex, item))],
        ),
        BattleEvent::ItemStolen { pos, from, item } => tf(
            dex,
            "ui.ev.stole_item",
            &[
                ("who", &who(pos)),
                ("other", &who(from)),
                ("item", &item_name(dex, item)),
            ],
        ),
        BattleEvent::ItemsSwapped { pos, with } => tf(
            dex,
            "ui.ev.swapped_items",
            &[("who", &who(pos)), ("other", &who(with))],
        ),
        BattleEvent::ScreenUp { side, screen } => tf(
            dex,
            "ui.ev.screen_up",
            &[
                ("screen", &screen_name(dex, *screen)),
                ("side", &side_name(dex, *side)),
            ],
        ),
        BattleEvent::ScreenDown { side, screen } => tf(
            dex,
            "ui.ev.screen_down",
            &[
                ("screen", &screen_name(dex, *screen)),
                ("side", &side_name(dex, *side)),
            ],
        ),
        BattleEvent::HazardSet { side, hazard, .. } => tf(
            dex,
            "ui.ev.hazard_set",
            &[
                ("hazard", &hazard_name(dex, *hazard)),
                ("side", &side_name(dex, *side)),
            ],
        ),
        BattleEvent::HazardCleared { side, hazard } => tf(
            dex,
            "ui.ev.hazard_cleared",
            &[
                ("hazard", &hazard_name(dex, *hazard)),
                ("side", &side_name(dex, *side)),
            ],
        ),
        BattleEvent::SeedCleared { pos } => w("ui.ev.seed_cleared", pos),
        BattleEvent::MistProtected { pos } => w("ui.ev.mist_protected", pos),
        BattleEvent::HazardDamage { pos, hazard, .. } => tf(
            dex,
            "ui.ev.hazard_damage",
            &[("who", &who(pos)), ("hazard", &hazard_name(dex, *hazard))],
        ),
        BattleEvent::ResidualDamage { pos, status, .. } => tf(
            dex,
            "ui.ev.residual",
            &[("who", &who(pos)), ("status", &status_name(dex, *status))],
        ),
        BattleEvent::WeatherStarted { weather } => tf(
            dex,
            "ui.ev.weather_start",
            &[("weather", &weather_name(dex, *weather))],
        ),
        BattleEvent::WeatherEnded { weather } => tf(
            dex,
            "ui.ev.weather_end",
            &[("weather", &weather_name(dex, *weather))],
        ),
        BattleEvent::WeatherDamage { pos, weather, .. } => tf(
            dex,
            "ui.ev.weather_damage",
            &[
                ("who", &who(pos)),
                ("weather", &weather_name(dex, *weather)),
            ],
        ),
        BattleEvent::ItemUsed { item, .. } => {
            tf(dex, "ui.ev.item_used", &[("item", &item_name(dex, item))])
        }
        BattleEvent::PpRestored { .. } => t(dex, "ui.ev.pp_restored"),
        BattleEvent::Revived { .. } => t(dex, "ui.ev.revived"),
        BattleEvent::CaptureAttempt {
            caught,
            shakes,
            critical,
            ..
        } => {
            let line = if *caught {
                t(dex, "ui.ev.caught")
            } else {
                tf(dex, "ui.ev.broke_free", &[("shakes", shakes)])
            };
            if *critical {
                format!("{} {line}", t(dex, "ui.ev.critical_capture"))
            } else {
                line
            }
        }
        BattleEvent::Fainted { pos, .. } => w("ui.ev.fainted", pos),
        BattleEvent::LevelUp { level, .. } => tf(dex, "ui.ev.level_up", &[("level", level)]),
        BattleEvent::MoveLearned { move_id, .. } => tf(
            dex,
            "ui.ev.move_learned",
            &[("move", &move_name(dex, move_id))],
        ),
        BattleEvent::FleeFailed { .. } => t(dex, "ui.ev.flee_failed"),
        BattleEvent::BattleEnded { outcome } => t(
            dex,
            match outcome {
                Outcome::Won { winner: 0 } => "ui.ev.end_won",
                Outcome::Won { .. } => "ui.ev.end_lost",
                Outcome::Fled { side: 0 } => "ui.ev.end_fled",
                Outcome::Fled { .. } => "ui.ev.end_foe_fled",
                Outcome::Caught { .. } => "ui.ev.end_caught",
            },
        ),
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
