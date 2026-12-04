//! Validation of maps, trainers and event scripts.

use crate::{ContentPack, Diagnostic};
use monforge_domain::{ContentId, ItemCategory, UseEffect};
use monforge_rules::{Generation, RuleProfile};
use monforge_world::{EncounterMethod, MapDef, Point, Step, Tile, script::walk};
use std::collections::BTreeSet;

pub(crate) fn validate(pack: &ContentPack, profile: &RuleProfile, out: &mut Vec<Diagnostic>) {
    for t in pack.trainers.values() {
        let mut err = |msg: String| {
            out.push(Diagnostic {
                location: t.id.to_string(),
                message: msg,
            })
        };
        if t.party.is_empty() || t.party.len() > 6 {
            err("a trainer needs one to six party members".into());
        }
        if t.double && t.party.len() < 2 {
            err("a double battle needs at least two party members".into());
        }
        if t.double && !profile.has_double_battles() {
            err(format!("profile {} has no double battles", profile.edition));
        }
        if t.triple && t.double {
            err("a trainer fights either a double or a triple battle".into());
        }
        if t.triple && t.party.len() < 3 {
            err("a triple battle needs at least three party members".into());
        }
        if t.triple && !profile.has_triple_battles() {
            err(format!("profile {} has no triple battles", profile.edition));
        }
        for m in &t.party {
            if !pack.species.contains_key(&m.species) {
                err(format!("party references unknown species `{}`", m.species));
            }
            if !(1..=100).contains(&m.level) {
                err(format!("level {} must be within 1..=100", m.level));
            }
            if m.moves.len() > 4 {
                err("a party member knows at most four moves".into());
            }
            for mv in &m.moves {
                if !pack.moves.contains_key(mv) {
                    err(format!("party references unknown move `{mv}`"));
                }
            }
            if let Some(i) = &m.held_item
                && !pack.items.contains_key(i)
            {
                err(format!("party references unknown item `{i}`"));
            }
        }
        for i in &t.items {
            match pack.items.get(i) {
                None => err(format!("trainer bag references unknown item `{i}`")),
                Some(d)
                    if !d.usable_in_battle
                        || d.use_effect.is_none()
                        || matches!(d.use_effect, Some(UseEffect::Ball { .. })) =>
                {
                    err(format!("trainer bag item `{i}` cannot be used in battle"))
                }
                Some(_) => {}
            }
        }
    }

    for map in pack.maps.values() {
        check_map(pack, profile, map, out);
    }
}

fn check_map(pack: &ContentPack, profile: &RuleProfile, map: &MapDef, out: &mut Vec<Diagnostic>) {
    let mut err = |msg: String| {
        out.push(Diagnostic {
            location: map.id.to_string(),
            message: msg,
        })
    };
    let width = map.width();
    if map.tiles.is_empty() || width == 0 {
        err("a map needs at least one row of tiles".into());
        return;
    }
    for (y, row) in map.tiles.iter().enumerate() {
        if row.chars().count() as i32 != width {
            err(format!("row {y} has a different length than row 0"));
        }
        for (x, c) in row.chars().enumerate() {
            if Tile::from_char(c).is_none() {
                err(format!("unknown tile `{c}` at ({x}, {y})"));
            }
        }
    }
    let inside = |p: Point| p.x >= 0 && p.y >= 0 && p.x < width && p.y < map.height();
    if map.weather.is_some() && profile.gen_no() < 3 {
        err(format!(
            "profile {} has no overworld weather (Gen 3+)",
            profile.edition
        ));
    }
    if map.dark && profile.gen_no() > 4 {
        err(format!(
            "profile {} has no dark maps (Gen 1–4)",
            profile.edition
        ));
    }
    if profile.gen_no() < 2 && map.tiles.iter().any(|r| r.contains('W')) {
        err(format!(
            "profile {} has no waterfalls (Gen 2+)",
            profile.edition
        ));
    }

    for w in &map.warps {
        if !inside(w.at) {
            err(format!(
                "warp at ({}, {}) lies outside the map",
                w.at.x, w.at.y
            ));
        } else if !map.tile(w.at).walkable() {
            err(format!("warp at ({}, {}) is not walkable", w.at.x, w.at.y));
        }
        match pack.maps.get(&w.map) {
            None => err(format!("warp leads to unknown map `{}`", w.map)),
            Some(target) => {
                if !target.tile(w.to).walkable() {
                    err(format!(
                        "warp target ({}, {}) on `{}` is not walkable",
                        w.to.x, w.to.y, w.map
                    ));
                }
                if target.warp_at(w.to).is_some() {
                    err(format!(
                        "warp target ({}, {}) on `{}` is itself a warp",
                        w.to.x, w.to.y, w.map
                    ));
                }
            }
        }
    }

    if let Some(p) = map.fly_point {
        if !map.tile(p).walkable() {
            err(format!("fly point ({}, {}) is not walkable", p.x, p.y));
        }
        if !map.outdoor {
            err("a fly point needs an outdoor map".into());
        }
    }

    let mut sides = BTreeSet::new();
    for c in &map.connections {
        if !sides.insert(c.side) {
            err(format!("more than one connection to the {:?} side", c.side));
        }
        if !pack.maps.contains_key(&c.map) {
            err(format!("connection leads to unknown map `{}`", c.map));
        } else if c.map == map.id {
            err("a map cannot connect to itself".into());
        }
    }

    let mut ids = BTreeSet::new();
    for npc in &map.npcs {
        if !ids.insert(npc.id.as_str()) {
            err(format!("duplicate npc id `{}`", npc.id));
        }
        if !inside(npc.at) {
            err(format!("npc `{}` stands outside the map", npc.id));
        }
        if let Some(t) = &npc.trainer
            && !pack.trainers.contains_key(t)
        {
            err(format!("npc `{}` references unknown trainer `{t}`", npc.id));
        }
        for script in [&npc.script, &npc.after_defeat] {
            walk(script, &mut |step| {
                if let Some(msg) = check_step(pack, profile, step) {
                    err(format!("npc `{}`: {msg}", npc.id));
                }
                let moved = match step {
                    Step::MoveNpc { npc, .. } => Some(npc),
                    Step::Face { npc, .. } => npc.as_ref(),
                    _ => None,
                };
                if let Some(other) = moved
                    && map.npc(other).is_none()
                {
                    err(format!(
                        "npc `{}`: unknown npc `{other}` on this map",
                        npc.id
                    ));
                }
            });
        }
    }

    let mut methods = BTreeSet::new();
    for table in map.tables() {
        let method = table.method;
        if !methods.insert(format!("{method:?}")) {
            err(format!("more than one {method:?} encounter table"));
        }
        if table.rate == 0 || table.rate > 100 {
            err(format!(
                "encounter rate {} must be within 1..=100",
                table.rate
            ));
        }
        if table.slots.is_empty() {
            err("encounter table needs at least one slot".into());
        }
        for s in &table.slots {
            if !pack.species.contains_key(&s.species) {
                err(format!(
                    "encounter references unknown species `{}`",
                    s.species
                ));
            }
            if s.min_level == 0 || s.min_level > s.max_level || s.max_level > 100 {
                err(format!(
                    "invalid encounter levels {}..={}",
                    s.min_level, s.max_level
                ));
            }
            if s.weight == 0 {
                err("encounter weight must be above 0".into());
            }
            if !s.seasons.is_empty() && !profile.has_seasons() {
                err(format!(
                    "profile {} has no seasons (Black/White, Black 2/White 2)",
                    profile.edition
                ));
            }
            if s.swarm && profile.generation() < Generation::Gen2 {
                err(format!(
                    "profile {} has no swarms (Gen 2+)",
                    profile.edition
                ));
            }
            if !s.time.is_empty() && profile.generation() < Generation::Gen2 {
                err(format!(
                    "profile {} has no time of day for encounter slots",
                    profile.edition
                ));
            }
        }
        let has = |c: char| map.tiles.iter().any(|r| r.contains(c));
        if method == EncounterMethod::RockSmash && profile.generation() < Generation::Gen2 {
            err(format!(
                "profile {} has no rock smash encounters (Gen 2+)",
                profile.edition
            ));
        }
        if method == EncounterMethod::Headbutt && !profile.has_headbutt_trees() {
            err(format!(
                "profile {} has no headbutt trees (Gold/Silver, Crystal, HeartGold/SoulSilver)",
                profile.edition
            ));
        }
        let (needed, tile) = match method {
            EncounterMethod::Grass => (has('"'), "tall grass"),
            EncounterMethod::Headbutt => (has('T'), "tree"),
            EncounterMethod::RockSmash => (has('r'), "cracked rock"),
            EncounterMethod::Cave => (has('.') || has(','), "floor or path"),
            _ => (has('~'), "water"),
        };
        if !needed {
            err(format!("map has {method:?} encounters but no {tile}"));
        }
    }
}

fn check_step(pack: &ContentPack, profile: &RuleProfile, step: &Step) -> Option<String> {
    let item = |i: &ContentId| (!pack.items.contains_key(i)).then(|| format!("unknown item `{i}`"));
    match step {
        Step::GiveItem { item: i, count } | Step::TakeItem { item: i, count } => {
            item(i).or_else(|| (*count == 0).then(|| "item count must be above 0".into()))
        }
        Step::IfItem { item: i, .. } => item(i),
        Step::GiveCreature { species, level } => {
            if !pack.species.contains_key(species) {
                Some(format!("unknown species `{species}`"))
            } else if !(1..=100).contains(level) {
                Some(format!("level {level} must be within 1..=100"))
            } else {
                None
            }
        }
        Step::Battle { trainer } | Step::ResetTrainer { trainer } => {
            (!pack.trainers.contains_key(trainer)).then(|| format!("unknown trainer `{trainer}`"))
        }
        Step::Warp { map, to } => match pack.maps.get(map) {
            None => Some(format!("unknown map `{map}`")),
            Some(m) if !m.tile(*to).walkable() => {
                Some(format!("warp target ({}, {}) is not walkable", to.x, to.y))
            }
            _ => None,
        },
        Step::Friendship { .. } if profile.gen_no() < 2 => Some(format!(
            "profile {} has no friendship (Gen 2+)",
            profile.edition
        )),
        Step::Friendship { amount: 0 } => Some("a friendship change must not be 0".into()),
        Step::Daycare if !profile.has_breeding() => Some(format!(
            "profile {} has no breeding (daycare)",
            profile.edition
        )),
        Step::MoveTutor { .. } if !profile.has_move_tutors() => {
            Some(format!("profile {} has no move tutors", profile.edition))
        }
        Step::MoveTutor { moves, .. } => {
            if moves.is_empty() {
                return Some("a move tutor needs at least one move".into());
            }
            moves
                .iter()
                .find(|m| !pack.moves.contains_key(*m))
                .map(|m| format!("unknown move `{m}`"))
        }
        Step::MoveReminder { .. } if !profile.has_move_reminder() => Some(format!(
            "profile {} has no move reminder (Gen 3+)",
            profile.edition
        )),
        Step::MoveReminder { cost: Some(i) } if !pack.items.contains_key(i) => {
            Some(format!("unknown item `{i}`"))
        }
        Step::Shop { items } => {
            if items.is_empty() {
                return Some("a shop needs at least one item".into());
            }
            items.iter().find_map(|i| match pack.items.get(i) {
                None => Some(format!("unknown item `{i}`")),
                Some(d) if d.price == 0 || d.category == ItemCategory::Key => {
                    Some(format!("item `{i}` cannot be sold in a shop"))
                }
                Some(_) => None,
            })
        }
        Step::SetFlag { flag } | Step::ClearFlag { flag } | Step::IfFlag { flag, .. }
            if flag.trim().is_empty() =>
        {
            Some("flag names must not be empty".into())
        }
        Step::SetVar { var, .. }
        | Step::AddVar { var, .. }
        | Step::IfVar { var, .. }
        | Step::RandomVar { var, .. }
            if var.trim().is_empty() =>
        {
            Some("variable names must not be empty".into())
        }
        Step::Choice { options, .. } if options.is_empty() || options.len() > 6 => {
            Some("a choice needs one to six options".into())
        }
        Step::RandomVar { min, max, .. } if min > max => {
            Some(format!("random_var needs min ≤ max (got {min} > {max})"))
        }
        Step::IfTime { .. } if profile.generation() < Generation::Gen2 => Some(format!(
            "profile {} has no game clock (Gen 2+)",
            profile.edition
        )),
        Step::IfTime { seasons, .. } if !seasons.is_empty() && !profile.has_seasons() => {
            Some(format!(
                "profile {} has no seasons (Black/White, Black 2/White 2)",
                profile.edition
            ))
        }
        Step::IfTime {
            times,
            weekdays,
            seasons,
            ..
        } if times.is_empty() && weekdays.is_empty() && seasons.is_empty() => {
            Some("if_time needs times, weekdays or seasons".into())
        }
        Step::Wait { millis } if *millis == 0 || *millis > 60_000 => {
            Some("wait needs 1 to 60000 milliseconds".into())
        }
        Step::MoveNpc { path, .. } | Step::MovePlayer { path } if path.is_empty() => {
            Some("a movement needs at least one direction".into())
        }
        _ => None,
    }
}
