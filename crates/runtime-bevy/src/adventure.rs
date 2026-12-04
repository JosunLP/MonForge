//! Overworld part of the session: movement, conversations, event scripts
//! and battles started from the world (vertical slice, concept §19).

use crate::content::GameData;
use crate::session::{
    Entry, FieldMenu, MenuEntry, NameTarget, SavePath, Screen, Session, Submenu, Tutor,
};
use crate::text;
use monforge_battle::{BattleFormat, BattleKind};
use monforge_domain::{AbilityEffect, ContentId, Creature, Dex, FieldMove, MoveSlot, UseEffect};
use monforge_rules::factory::generate;
use monforge_world::{
    BattleOrigin, Direction, EncounterMethod, EncounterRules, GameClock, MapSource, Op, Point,
    ScriptContext, ScriptRunner, StepOutcome, Tile, TrainerDef, WorldState,
};
use std::collections::{BTreeMap, BTreeSet};

/// Read-only view for evaluating script branches.
struct Ctx<'a> {
    flags: &'a BTreeSet<String>,
    bag: &'a BTreeMap<ContentId, u16>,
    vars: &'a BTreeMap<String, i64>,
    clock: GameClock,
}

impl ScriptContext for Ctx<'_> {
    fn flag(&self, flag: &str) -> bool {
        self.flags.contains(flag)
    }
    fn has_item(&self, item: &ContentId) -> bool {
        self.bag.get(item).is_some_and(|n| *n > 0)
    }
    fn var(&self, name: &str) -> i64 {
        self.vars.get(name).copied().unwrap_or(0)
    }
    fn clock(&self) -> GameClock {
        self.clock
    }
}

impl Session {
    /// Whether a flag is set (for map/NPC visibility).
    pub fn flag(&self, flag: &str) -> bool {
        self.flags.contains(flag)
    }

    /// Starts a new game at the project's world start.
    pub(crate) fn new_adventure(&mut self, data: &GameData) {
        let Some(start) = &data.start else { return };
        self.world = Some(WorldState::new(
            start.start_map.clone(),
            Point::new(start.start[0], start.start[1]),
        ));
        self.party.clear();
        self.storage = monforge_inventory::Storage::new(&data.profile);
        self.bag.clear();
        self.flags.clear();
        self.vars.clear();
        self.money = start.money;
        self.clock = GameClock::starting(start.start_weekday, start.start_hour);
        self.daycare = monforge_breeding::Daycare::default();
        self.eggs.clear();
        self.register = Default::default();
        self.bag_order.clear();
        self.friendship_steps = 0;
        self.repel_steps = 0;
        self.last_repel = None;
        self.encounter = None;
        self.wins = 0;
        self.captures = 0;
        self.script = None;
        self.dialog = None;
        self.battle = None;
        self.origin = None;
        self.log.clear();
        self.log.push(text::t(&data.pack, "ui.world.new"));
        self.save_on_idle = true;
        self.enter_overworld(data);
    }

    /// Shows the overworld and continues a paused script, if any.
    pub(crate) fn enter_overworld(&mut self, data: &GameData) {
        if self.world.is_none() {
            return;
        }
        self.screen = Screen::Overworld;
        self.submenu = Submenu::Main;
        self.field_menu = FieldMenu::Main;
        self.world_version += 1;
        self.note_visit(data);
        if self.script.is_some() && self.dialog.is_none() {
            self.run_script(data);
        } else {
            self.overworld_menu(data);
        }
    }

    pub fn map_name(&self, data: &GameData) -> String {
        self.world
            .as_ref()
            .and_then(|w| data.pack.map(&w.map))
            .map_or_else(String::new, |m| text::tr(&data.pack, &m.name))
    }

    pub(crate) fn overworld_menu(&mut self, data: &GameData) {
        let entry = |label: String, entry, enabled| MenuEntry {
            label,
            entry,
            enabled,
        };
        let back = || entry(text::t(&data.pack, "ui.back"), Entry::Back, true);
        if let Some(text) = self.dialog.clone() {
            self.set_menu(
                text,
                vec![entry(text::t(&data.pack, "ui.next"), Entry::Next, true)],
            );
            return;
        }
        let member = |c: &Creature| {
            let max = monforge_rules::evolution::creature_stats(&data.profile, &data.pack, c)
                .map_or(c.current_hp, |s| s.hp);
            text::member_line(
                &data.pack,
                &text::creature_name(&data.pack, c),
                c.level,
                c.current_hp,
                max,
                c.status,
            )
        };
        match self.field_menu.clone() {
            FieldMenu::Main => {}
            FieldMenu::Register(shown) => {
                let species: Vec<&ContentId> = data.pack.species.keys().collect();
                let mut menu: Vec<MenuEntry> = species
                    .iter()
                    .enumerate()
                    .map(|(i, id)| {
                        let number = i + 1;
                        let (key, name) = if self.register.has_caught(id) {
                            (
                                "ui.register.caught_line",
                                text::species_name(&data.pack, id),
                            )
                        } else if self.register.has_seen(id) {
                            ("ui.register.seen_line", text::species_name(&data.pack, id))
                        } else {
                            ("ui.register.unknown_line", String::new())
                        };
                        entry(
                            text::tf(&data.pack, key, &[("number", &number), ("name", &name)]),
                            Entry::RegisterSpecies(i as u16),
                            self.register.has_seen(id),
                        )
                    })
                    .collect();
                menu.push(back());
                let prompt = match shown.and_then(|i| species.get(usize::from(i))) {
                    Some(id) => {
                        let def = data.pack.species(id);
                        let types: Vec<String> = def
                            .map(|d| {
                                d.types
                                    .iter()
                                    .map(|t| text::type_name(&data.pack, *t))
                                    .collect()
                            })
                            .unwrap_or_default();
                        let key = if self.register.has_caught(id) {
                            "ui.register.detail_caught"
                        } else {
                            "ui.register.detail_seen"
                        };
                        text::tf(
                            &data.pack,
                            key,
                            &[
                                ("name", &text::species_name(&data.pack, id)),
                                ("types", &types.join("/")),
                            ],
                        )
                    }
                    None => text::tf(
                        &data.pack,
                        "ui.register.title",
                        &[
                            ("seen", &self.register.seen_count()),
                            ("caught", &self.register.caught_count()),
                            ("total", &species.len()),
                        ],
                    ),
                };
                self.set_menu(prompt, menu);
                return;
            }
            FieldMenu::Team => {
                let mut menu: Vec<MenuEntry> = self
                    .party
                    .iter()
                    .enumerate()
                    .map(|(i, c)| entry(member(c), Entry::Member(i as u8), true))
                    .collect();
                for egg in &self.eggs {
                    menu.push(entry(
                        text::tf(
                            &data.pack,
                            "ui.daycare.egg_line",
                            &[("steps", &egg.steps_left)],
                        ),
                        Entry::Back,
                        false,
                    ));
                }
                menu.push(entry(
                    text::tf(
                        &data.pack,
                        "ui.world.box",
                        &[("count", &self.storage.len())],
                    ),
                    Entry::Storage,
                    true,
                ));
                menu.push(back());
                self.set_menu(text::t(&data.pack, "ui.world.team"), menu);
                return;
            }
            FieldMenu::Member(i) => {
                let Some(c) = self.party.get(i) else {
                    self.field_menu = FieldMenu::Team;
                    return self.overworld_menu(data);
                };
                let moves: Vec<String> = c
                    .moves
                    .iter()
                    .map(|m| {
                        let name = data
                            .pack
                            .move_def(&m.id)
                            .map_or_else(|| m.id.to_string(), |d| text::tr(&data.pack, &d.name));
                        format!("{name} {}/{}", m.pp, m.max_pp)
                    })
                    .collect();
                let held = c.held_item.as_ref().map_or_else(
                    || text::t(&data.pack, "ui.hold.nothing"),
                    |h| item_name(data, h),
                );
                let prompt = format!(
                    "{} - {}  ({})",
                    member(c),
                    moves.join(", "),
                    text::tf(&data.pack, "ui.hold.holds", &[("item", &held)])
                );
                let can_hold = data.profile.has_held_items();
                let menu = vec![
                    entry(text::t(&data.pack, "ui.world.lead"), Entry::Lead, i > 0),
                    entry(
                        text::t(&data.pack, "ui.world.deposit"),
                        Entry::Deposit,
                        self.party.len() > 1,
                    ),
                    entry(
                        text::t(&data.pack, "ui.hold.give"),
                        Entry::GiveMenu,
                        can_hold,
                    ),
                    entry(
                        text::t(&data.pack, "ui.hold.take"),
                        Entry::TakeHeld,
                        c.held_item.is_some(),
                    ),
                    entry(text::t(&data.pack, "ui.name.rename"), Entry::Rename, true),
                    back(),
                ];
                self.set_menu(prompt, menu);
                return;
            }
            FieldMenu::Storage => {
                let full = self.party_full();
                let mut menu: Vec<MenuEntry> = self
                    .storage
                    .current_box()
                    .iter()
                    .enumerate()
                    .map(|(i, c)| entry(member(c), Entry::Withdraw(i as u16), !full))
                    .collect();
                let many = self.storage.boxes.len() > 1;
                if data.profile.box_name_max_len().is_some() {
                    menu.push(entry(
                        text::t(&data.pack, "ui.box.rename"),
                        Entry::RenameBox,
                        true,
                    ));
                }
                menu.push(entry(
                    text::t(&data.pack, "ui.box.release"),
                    Entry::ReleasePick,
                    !self.storage.current_box().is_empty(),
                ));
                menu.push(entry(
                    text::t(&data.pack, "ui.box.next"),
                    Entry::SwitchBox(true),
                    many,
                ));
                menu.push(entry(
                    text::t(&data.pack, "ui.box.prev"),
                    Entry::SwitchBox(false),
                    many,
                ));
                menu.push(back());
                let title = text::tf(
                    &data.pack,
                    "ui.box.title",
                    &[
                        ("number", &self.box_label(data, self.storage.current)),
                        ("count", &self.storage.current_box().len()),
                        ("size", &self.storage.box_size),
                    ],
                );
                let hint = if self.storage.current_box().is_empty() {
                    text::t(&data.pack, "ui.world.box_empty")
                } else {
                    text::t(&data.pack, "ui.world.withdraw_who")
                };
                self.set_menu(format!("{title}  {hint}"), menu);
                return;
            }
            FieldMenu::ReleasePick => {
                let mut menu: Vec<MenuEntry> = self
                    .storage
                    .current_box()
                    .iter()
                    .enumerate()
                    .map(|(i, c)| entry(member(c), Entry::Release(i as u16), true))
                    .collect();
                menu.push(back());
                self.set_menu(text::t(&data.pack, "ui.box.release_who"), menu);
                return;
            }
            FieldMenu::ReleaseConfirm(i) => {
                let Some(c) = self.storage.current_box().get(i) else {
                    self.field_menu = FieldMenu::Storage;
                    self.overworld_menu(data);
                    return;
                };
                let prompt = text::tf(&data.pack, "ui.box.release_confirm", &[("who", &member(c))]);
                let menu = vec![
                    entry(
                        text::t(&data.pack, "ui.box.release_yes"),
                        Entry::ReleaseYes,
                        true,
                    ),
                    back(),
                ];
                self.set_menu(prompt, menu);
                return;
            }
            FieldMenu::Nickname(target, ref name, group) => {
                let max = self.name_max_len(data, target);
                let len = name.chars().count();
                let mut menu: Vec<MenuEntry> = match group {
                    None => {
                        let mut m: Vec<MenuEntry> = NAME_GROUPS
                            .iter()
                            .enumerate()
                            .map(|(g, letters)| {
                                entry(letters.to_string(), Entry::LetterGroup(g as u8), len < max)
                            })
                            .collect();
                        m.push(entry(
                            text::t(&data.pack, "ui.name.erase"),
                            Entry::Erase,
                            len > 0,
                        ));
                        m.push(entry(
                            text::t(&data.pack, "ui.name.done"),
                            Entry::NameDone,
                            true,
                        ));
                        m
                    }
                    Some(g) => NAME_GROUPS
                        .get(usize::from(g))
                        .map(|letters| {
                            letters
                                .chars()
                                .map(|c| {
                                    let label = if c == ' ' {
                                        text::t(&data.pack, "ui.name.space")
                                    } else {
                                        c.to_string()
                                    };
                                    entry(label, Entry::Letter(c), len < max)
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                };
                menu.push(back());
                let prompt = text::tf(
                    &data.pack,
                    "ui.name.prompt",
                    &[("name", &format!("{name}_")), ("len", &len), ("max", &max)],
                );
                self.set_menu(prompt, menu);
                return;
            }
            FieldMenu::GiveItem(i) => {
                let mut menu: Vec<MenuEntry> = self
                    .bag
                    .iter()
                    .filter(|(id, _)| {
                        data.pack
                            .item(id)
                            .is_some_and(|d| d.category != monforge_domain::ItemCategory::Key)
                    })
                    .map(|(id, n)| {
                        entry(
                            format!("{} x{n}", item_name(data, id)),
                            Entry::Give(id.clone()),
                            true,
                        )
                    })
                    .collect();
                menu.push(back());
                let name = self
                    .party
                    .get(i)
                    .map(|c| text::creature_name(&data.pack, c))
                    .unwrap_or_default();
                self.set_menu(
                    text::tf(&data.pack, "ui.hold.give_what", &[("name", &name)]),
                    menu,
                );
                return;
            }
            FieldMenu::Bag => {
                let mut menu = Vec::new();
                for category in monforge_inventory::POCKETS {
                    for (id, n) in monforge_inventory::pocket_in_order(
                        &self.bag,
                        &data.pack,
                        category,
                        &self.bag_order,
                    ) {
                        let usable = data.pack.item(&id).is_some_and(|d| {
                            matches!(
                                d.use_effect,
                                Some(
                                    UseEffect::HealHp { .. }
                                        | UseEffect::CureStatus { .. }
                                        | UseEffect::Revive { .. }
                                        | UseEffect::RestorePp { .. }
                                        | UseEffect::Evolve
                                        | UseEffect::Fish { .. }
                                        | UseEffect::Repel { .. }
                                        | UseEffect::Bike
                                        | UseEffect::Treat
                                        | UseEffect::TeachMove { .. }
                                )
                            )
                        });
                        menu.push(entry(
                            format!(
                                "{} x{n}  ({})",
                                item_name(data, &id),
                                text::pocket_name(&data.pack, category)
                            ),
                            Entry::Item(id),
                            usable,
                        ));
                    }
                }
                menu.push(entry(
                    text::t(&data.pack, "ui.bag.arrange"),
                    Entry::ArrangeMenu,
                    self.bag.len() > 1,
                ));
                menu.push(entry(
                    text::t(&data.pack, "ui.toss.menu"),
                    Entry::TossMenu,
                    self.bag
                        .keys()
                        .any(|i| monforge_inventory::tossable(&data.pack, i)),
                ));
                menu.push(back());
                let prompt = if self.bag.is_empty() {
                    text::t(&data.pack, "ui.world.bag_empty")
                } else {
                    text::tf(&data.pack, "ui.world.bag", &[("money", &self.money)])
                };
                self.set_menu(prompt, menu);
                return;
            }
            FieldMenu::RepelAgain(item) => {
                let count = self.bag.get(&item).copied().unwrap_or(0);
                self.set_menu(
                    text::tf(
                        &data.pack,
                        "ui.field.repel_again",
                        &[("item", &item_name(data, &item)), ("count", &count)],
                    ),
                    vec![
                        entry(text::t(&data.pack, "ui.yes"), Entry::Item(item), true),
                        entry(text::t(&data.pack, "ui.no"), Entry::Back, true),
                    ],
                );
                return;
            }
            FieldMenu::Arrange => {
                let mut menu = Vec::new();
                for category in monforge_inventory::POCKETS {
                    for (id, n) in monforge_inventory::pocket_in_order(
                        &self.bag,
                        &data.pack,
                        category,
                        &self.bag_order,
                    ) {
                        menu.push(entry(
                            format!(
                                "{} x{n}  ({})",
                                item_name(data, &id),
                                text::pocket_name(&data.pack, category)
                            ),
                            Entry::ArrangeUp(id),
                            true,
                        ));
                    }
                }
                menu.push(entry(
                    text::t(&data.pack, "ui.bag.sort_name"),
                    Entry::SortByName,
                    true,
                ));
                menu.push(back());
                self.set_menu(text::t(&data.pack, "ui.bag.arrange_prompt"), menu);
                return;
            }
            FieldMenu::TossPick => {
                let mut menu: Vec<MenuEntry> = self
                    .bag
                    .iter()
                    .filter(|(i, _)| monforge_inventory::tossable(&data.pack, i))
                    .map(|(i, n)| {
                        entry(
                            format!("{} x{n}", item_name(data, i)),
                            Entry::TossPick(i.clone()),
                            true,
                        )
                    })
                    .collect();
                menu.push(back());
                self.set_menu(text::t(&data.pack, "ui.toss.prompt"), menu);
                return;
            }
            FieldMenu::Toss(item) => {
                let max = self.bag.get(&item).copied().unwrap_or(0);
                let mut amounts: Vec<u16> = [1, 5, 10].into_iter().filter(|n| *n <= max).collect();
                if max > 1 && !amounts.contains(&max) {
                    amounts.push(max);
                }
                let mut menu: Vec<MenuEntry> = amounts
                    .into_iter()
                    .map(|n| {
                        entry(
                            text::tf(&data.pack, "ui.toss.amount", &[("count", &n)]),
                            Entry::Toss(n),
                            true,
                        )
                    })
                    .collect();
                menu.push(back());
                self.set_menu(
                    text::tf(
                        &data.pack,
                        "ui.toss.how_many",
                        &[("item", &item_name(data, &item)), ("count", &max)],
                    ),
                    menu,
                );
                return;
            }
            FieldMenu::Shop(items) => {
                let mut menu: Vec<MenuEntry> = items
                    .iter()
                    .map(|id| {
                        let price = data.pack.item(id).map_or(0, |d| d.price);
                        let owned = self.bag.get(id).copied().unwrap_or(0);
                        entry(
                            text::tf(
                                &data.pack,
                                "ui.shop.buy_line",
                                &[
                                    ("item", &item_name(data, id)),
                                    ("price", &price),
                                    ("owned", &owned),
                                ],
                            ),
                            Entry::Buy(id.clone()),
                            price <= self.money,
                        )
                    })
                    .collect();
                menu.push(entry(
                    text::t(&data.pack, "ui.shop.sell"),
                    Entry::SellMenu,
                    true,
                ));
                menu.push(entry(
                    text::t(&data.pack, "ui.shop.done"),
                    Entry::Back,
                    true,
                ));
                self.set_menu(
                    text::tf(&data.pack, "ui.shop.prompt", &[("money", &self.money)]),
                    menu,
                );
                return;
            }
            FieldMenu::Amount { item, sell, .. } => {
                let max = self.shop_max(data, &item, sell);
                let unit = if sell {
                    monforge_inventory::sell_price(&data.pack, &item)
                } else {
                    data.pack.item(&item).map_or(0, |d| d.price)
                };
                let mut amounts: Vec<u16> = [1, 5, 10].into_iter().filter(|n| *n <= max).collect();
                if max > 1 && !amounts.contains(&max) {
                    amounts.push(max);
                }
                let mut menu: Vec<MenuEntry> = amounts
                    .into_iter()
                    .map(|n| {
                        let key = if n == max && n > 1 {
                            "ui.shop.amount_max"
                        } else {
                            "ui.shop.amount_line"
                        };
                        entry(
                            text::tf(
                                &data.pack,
                                key,
                                &[("count", &n), ("total", &(unit * u32::from(n)))],
                            ),
                            Entry::Amount(n),
                            true,
                        )
                    })
                    .collect();
                menu.push(back());
                self.set_menu(
                    text::tf(
                        &data.pack,
                        "ui.shop.amount_prompt",
                        &[("item", &item_name(data, &item)), ("money", &self.money)],
                    ),
                    menu,
                );
                return;
            }
            FieldMenu::Sell(_) => {
                let mut menu: Vec<MenuEntry> = self
                    .bag
                    .iter()
                    .filter(|(id, _)| monforge_inventory::tradable(&data.pack, id))
                    .map(|(id, n)| {
                        let price = monforge_inventory::sell_price(&data.pack, id);
                        entry(
                            text::tf(
                                &data.pack,
                                "ui.shop.sell_line",
                                &[
                                    ("item", &item_name(data, id)),
                                    ("count", n),
                                    ("price", &price),
                                ],
                            ),
                            Entry::Sell(id.clone()),
                            true,
                        )
                    })
                    .collect();
                menu.push(back());
                let prompt = if menu.len() == 1 {
                    text::t(&data.pack, "ui.shop.nothing_to_sell")
                } else {
                    text::tf(&data.pack, "ui.shop.sell_prompt", &[("money", &self.money)])
                };
                self.set_menu(prompt, menu);
                return;
            }
            FieldMenu::Choice(prompt, labels) => {
                let menu = labels
                    .iter()
                    .enumerate()
                    .map(|(i, l)| entry(text::dialog(&data.pack, l), Entry::Answer(i as u8), true))
                    .collect();
                self.set_menu(text::dialog(&data.pack, &prompt), menu);
                return;
            }
            FieldMenu::Daycare => {
                let mut menu: Vec<MenuEntry> = self
                    .daycare
                    .boarders
                    .iter()
                    .enumerate()
                    .map(|(i, b)| {
                        let fee = monforge_breeding::fee(b);
                        entry(
                            text::tf(
                                &data.pack,
                                "ui.daycare.take_line",
                                &[("member", &member(&b.creature)), ("fee", &fee)],
                            ),
                            Entry::DaycareTake(i as u8),
                            fee <= self.money && !self.party_full(),
                        )
                    })
                    .collect();
                if self.daycare.egg.is_some() {
                    menu.push(entry(
                        text::t(&data.pack, "ui.daycare.egg"),
                        Entry::DaycareEgg,
                        !self.party_full(),
                    ));
                }
                menu.push(entry(
                    text::t(&data.pack, "ui.daycare.leave"),
                    Entry::DaycareLeaveMenu,
                    self.daycare.boarders.len() < monforge_breeding::DAYCARE_SLOTS
                        && self.party.len() > 1,
                ));
                menu.push(entry(
                    text::t(&data.pack, "ui.shop.done"),
                    Entry::Back,
                    true,
                ));
                let prompt = match self.daycare.boarders.as_slice() {
                    [a, b] => {
                        let key = match monforge_breeding::compatibility(
                            &data.pack,
                            &a.creature,
                            &b.creature,
                        ) {
                            0 => "ui.daycare.compat_none",
                            1..=20 => "ui.daycare.compat_low",
                            21..=50 => "ui.daycare.compat_mid",
                            _ => "ui.daycare.compat_high",
                        };
                        text::t(&data.pack, key)
                    }
                    _ => text::tf(
                        &data.pack,
                        "ui.daycare.prompt",
                        &[("count", &self.daycare.boarders.len())],
                    ),
                };
                self.set_menu(prompt, menu);
                return;
            }
            FieldMenu::DaycareLeave => {
                let mut menu: Vec<MenuEntry> = self
                    .party
                    .iter()
                    .enumerate()
                    .map(|(i, c)| entry(member(c), Entry::DaycareLeave(i as u8), true))
                    .collect();
                menu.push(back());
                self.set_menu(text::t(&data.pack, "ui.daycare.leave_who"), menu);
                return;
            }
            FieldMenu::TeachForget(ref item, i) => {
                let Some(c) = self.party.get(i) else {
                    self.field_menu = FieldMenu::Bag;
                    return self.overworld_menu(data);
                };
                let new = data
                    .pack
                    .item(item)
                    .and_then(|d| match &d.use_effect {
                        Some(UseEffect::TeachMove { r#move, .. }) => {
                            Some(text::move_name(&data.pack, r#move))
                        }
                        _ => None,
                    })
                    .unwrap_or_default();
                let prompt = text::tf(
                    &data.pack,
                    "ui.learn.forget_which",
                    &[("name", &member(c)), ("move", &new)],
                );
                let mut menu: Vec<MenuEntry> = c
                    .moves
                    .iter()
                    .enumerate()
                    .map(|(s, m)| {
                        entry(
                            text::move_name(&data.pack, &m.id),
                            Entry::Forget(s as u8),
                            true,
                        )
                    })
                    .collect();
                menu.push(back());
                self.set_menu(prompt, menu);
                return;
            }
            FieldMenu::Fly => {
                let here = self.world.as_ref().map(|w| w.map.clone());
                let mut menu: Vec<MenuEntry> = self
                    .fly_destinations(data)
                    .into_iter()
                    .map(|m| {
                        let name = data
                            .pack
                            .map(&m)
                            .map_or_else(|| m.to_string(), |d| text::tr(&data.pack, &d.name));
                        let enabled = Some(&m) != here.as_ref();
                        entry(name, Entry::FlyTo(m), enabled)
                    })
                    .collect();
                menu.push(back());
                self.set_menu(text::t(&data.pack, "ui.field.fly_where"), menu);
                return;
            }
            FieldMenu::Tutor(ref tutor) => {
                let mut menu: Vec<MenuEntry> = self
                    .party
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        let open = !tutor_options(data, tutor, c).is_empty();
                        entry(member(c), Entry::TutorMember(i as u8), open)
                    })
                    .collect();
                menu.push(entry(
                    text::t(&data.pack, "ui.shop.done"),
                    Entry::Back,
                    true,
                ));
                let prompt = match tutor {
                    Tutor::Moves { .. } => text::t(&data.pack, "ui.tutor.who"),
                    Tutor::Reminder { .. } => text::t(&data.pack, "ui.tutor.remind_who"),
                };
                self.set_menu(prompt, menu);
                return;
            }
            FieldMenu::TutorMoves(ref tutor, i) => {
                let Some(c) = self.party.get(i) else {
                    self.field_menu = FieldMenu::Tutor(tutor.clone());
                    return self.overworld_menu(data);
                };
                let affordable = self.can_pay_tutor(tutor);
                let mut menu: Vec<MenuEntry> = tutor_options(data, tutor, c)
                    .into_iter()
                    .map(|m| {
                        let name = text::move_name(&data.pack, &m);
                        let label = match tutor {
                            Tutor::Moves { price, .. } if *price > 0 => text::tf(
                                &data.pack,
                                "ui.tutor.move_line",
                                &[("move", &name), ("price", price)],
                            ),
                            Tutor::Reminder { cost: Some(item) } => text::tf(
                                &data.pack,
                                "ui.tutor.cost_line",
                                &[("move", &name), ("item", &item_name(data, item))],
                            ),
                            _ => name,
                        };
                        entry(label, Entry::TutorMove(m), affordable)
                    })
                    .collect();
                menu.push(back());
                let prompt = text::tf(
                    &data.pack,
                    "ui.tutor.which",
                    &[("name", &member(c)), ("money", &self.money)],
                );
                self.set_menu(prompt, menu);
                return;
            }
            FieldMenu::TutorForget(_, i, ref new) => {
                let Some(c) = self.party.get(i) else {
                    self.field_menu = FieldMenu::Main;
                    return self.overworld_menu(data);
                };
                let prompt = text::tf(
                    &data.pack,
                    "ui.learn.forget_which",
                    &[
                        ("name", &member(c)),
                        ("move", &text::move_name(&data.pack, new)),
                    ],
                );
                let mut menu: Vec<MenuEntry> = c
                    .moves
                    .iter()
                    .enumerate()
                    .map(|(s, m)| {
                        entry(
                            text::move_name(&data.pack, &m.id),
                            Entry::Forget(s as u8),
                            true,
                        )
                    })
                    .collect();
                menu.push(back());
                self.set_menu(prompt, menu);
                return;
            }
            FieldMenu::ItemTarget(item) => {
                let mut menu: Vec<MenuEntry> = self
                    .party
                    .iter()
                    .enumerate()
                    .map(|(i, c)| entry(member(c), Entry::UseOn(i as u8), true))
                    .collect();
                menu.push(back());
                let n = self.bag.get(&item).copied().unwrap_or(0);
                self.set_menu(
                    text::tf(
                        &data.pack,
                        "ui.world.item_for",
                        &[("item", &item_name(data, &item)), ("count", &n)],
                    ),
                    menu,
                );
                return;
            }
        }
        let prompt = text::tf(
            &data.pack,
            "ui.world.status",
            &[
                ("map", &self.map_name(data)),
                ("team", &self.party.len()),
                ("money", &self.money),
            ],
        );
        self.set_menu(
            prompt,
            vec![
                entry(text::t(&data.pack, "ui.world.talk"), Entry::Talk, true),
                entry(
                    text::t(&data.pack, "ui.menu.team"),
                    Entry::Team,
                    !self.party.is_empty(),
                ),
                entry(text::t(&data.pack, "ui.menu.bag"), Entry::Bag, true),
                entry(
                    text::t(&data.pack, "ui.field.fly_menu"),
                    Entry::FlyMenu,
                    self.can_fly(data),
                ),
                entry(
                    text::t(&data.pack, "ui.field.teleport_menu"),
                    Entry::Teleport,
                    self.can_teleport(data),
                ),
                entry(
                    text::t(&data.pack, "ui.field.flash_menu"),
                    Entry::Flash,
                    self.can_flash(data),
                ),
                entry(
                    text::t(&data.pack, "ui.menu.register"),
                    Entry::Register,
                    true,
                ),
                entry(text::t(&data.pack, "ui.world.save"), Entry::SaveNow, true),
                entry(
                    text::t(&data.pack, "ui.world.to_title"),
                    Entry::ToTitle,
                    true,
                ),
            ],
        );
    }

    /// Goes up one overworld menu level.
    pub(crate) fn field_back(&mut self, data: &GameData) {
        self.field_menu = match std::mem::take(&mut self.field_menu) {
            FieldMenu::Member(_) | FieldMenu::Storage => FieldMenu::Team,
            FieldMenu::ReleasePick => FieldMenu::Storage,
            FieldMenu::ReleaseConfirm(_) => FieldMenu::ReleasePick,
            FieldMenu::GiveItem(i) => FieldMenu::Member(i),
            FieldMenu::Nickname(i, name, Some(_)) => FieldMenu::Nickname(i, name, None),
            FieldMenu::Nickname(NameTarget::Member(i), _, None) => FieldMenu::Member(i),
            FieldMenu::Nickname(NameTarget::Box(_), _, None) => FieldMenu::Storage,
            FieldMenu::ItemTarget(_) => FieldMenu::Bag,
            FieldMenu::TeachForget(item, _) => FieldMenu::ItemTarget(item),
            FieldMenu::Sell(items) => FieldMenu::Shop(items),
            FieldMenu::Amount {
                shop, sell: false, ..
            } => FieldMenu::Shop(shop),
            FieldMenu::Amount {
                shop, sell: true, ..
            } => FieldMenu::Sell(shop),
            FieldMenu::DaycareLeave => FieldMenu::Daycare,
            FieldMenu::TutorForget(t, i, _) => FieldMenu::TutorMoves(t, i),
            FieldMenu::TutorMoves(t, _) => FieldMenu::Tutor(t),
            FieldMenu::Register(Some(_)) => FieldMenu::Register(None),
            FieldMenu::TossPick | FieldMenu::Arrange => FieldMenu::Bag,
            FieldMenu::Toss(_) => FieldMenu::TossPick,
            // A choice must be answered.
            m @ FieldMenu::Choice(..) => m,
            FieldMenu::Shop(_) | FieldMenu::Daycare | FieldMenu::Tutor(_) => {
                // Leaving the shop or daycare resumes the script that
                // opened it.
                self.run_script(data);
                return;
            }
            _ => FieldMenu::Main,
        };
        self.overworld_menu(data);
    }

    /// The player can pay a tutor for one move.
    fn can_pay_tutor(&self, tutor: &Tutor) -> bool {
        match tutor {
            Tutor::Moves { price, .. } => *price <= self.money,
            Tutor::Reminder { cost: None } => true,
            Tutor::Reminder { cost: Some(item) } => self.bag.get(item).copied().unwrap_or(0) > 0,
        }
    }

    /// Teaches party member `i` move `m` at a tutor and pays for it; with
    /// four known moves and no `forget` slot it asks which move to forget.
    fn tutor_learn(
        &mut self,
        data: &GameData,
        tutor: Tutor,
        i: usize,
        m: ContentId,
        forget: Option<usize>,
    ) {
        let offered = self
            .party
            .get(i)
            .is_some_and(|c| tutor_options(data, &tutor, c).contains(&m));
        if !offered || !self.can_pay_tutor(&tutor) {
            self.field_menu = FieldMenu::Tutor(tutor);
            return self.overworld_menu(data);
        }
        let c = &mut self.party[i];
        let name = text::creature_name(&data.pack, c);
        match monforge_inventory::learn_move(&data.pack, c, &m, forget) {
            Ok(forgot) => {
                match &tutor {
                    Tutor::Moves { price, .. } => self.money -= price,
                    Tutor::Reminder { cost: Some(item) } => {
                        monforge_inventory::remove(&mut self.bag, item, 1);
                    }
                    Tutor::Reminder { cost: None } => {}
                }
                self.log.push(text::use_outcome(
                    &data.pack,
                    &name,
                    monforge_inventory::UseOutcome::Learned { r#move: m, forgot },
                ));
                self.save_on_idle = true;
                self.field_menu = FieldMenu::TutorMoves(tutor, i);
            }
            Err(monforge_inventory::UseError::MovesFull) => {
                self.field_menu = FieldMenu::TutorForget(tutor, i, m);
            }
            Err(e) => {
                self.log.push(text::use_error(&data.pack, &e));
                self.field_menu = FieldMenu::TutorMoves(tutor, i);
            }
        }
        self.overworld_menu(data);
    }

    /// The player may walk: no dialog, script or battle is active.
    pub fn can_walk(&self) -> bool {
        self.script_wait_ms == 0
            && self.screen == Screen::Overworld
            && self.field_menu == FieldMenu::Main
            && self.dialog.is_none()
            && self.script.is_none()
            && self.is_idle()
    }

    pub(crate) fn step(&mut self, data: &GameData, dir: Direction) {
        if !self.can_walk() {
            return;
        }
        let Some(mut world) = self.world.take() else {
            return;
        };
        let flags = self.flags.clone();
        let check = |f: &str| flags.contains(f);
        let rules = self.encounter_rules(data);
        let outcome = world.step_with(&data.pack, dir, &check, &mut self.rng, rules);
        self.world = Some(world);
        self.world_version += 1;
        self.note_visit(data);
        if !matches!(outcome, StepOutcome::Blocked) {
            self.breeding_step(data);
            self.friendship_step(data);
            self.steps_since_save += 1;
            let every = data.start.as_ref().map_or(0, |s| s.checkpoint_steps);
            if every > 0 && self.steps_since_save >= every {
                // Regular checkpoint (concept §13).
                self.save_on_idle = true;
            }
        }
        let mut repel_ended = false;
        if !matches!(outcome, StepOutcome::Blocked) && self.repel_steps > 0 {
            self.repel_steps -= 1;
            if self.repel_steps == 0 {
                self.log.push(text::t(&data.pack, "ui.field.repel_end"));
                repel_ended = true;
            }
        }
        match outcome {
            StepOutcome::Blocked | StepOutcome::Moved | StepOutcome::Pushed => {}
            StepOutcome::Warped { .. } => {
                self.save_on_idle = true;
                self.overworld_menu(data);
            }
            StepOutcome::WildEncounter { species, level } => {
                let method = self.world.as_ref().and_then(|w| {
                    let map = data.pack.map(&w.map)?;
                    EncounterMethod::for_step(map.tile(w.pos), w.surfing)
                });
                self.start_wild(data, &species, level, method);
            }
            StepOutcome::Spotted { npc, .. } => self.start_npc_script(data, &npc),
        }
        if repel_ended && data.profile.repel_prompt() && self.can_walk() {
            self.offer_repel(data);
        }
    }

    /// Offers another repel of the kind used last (or any repel in the
    /// bag) when one wears off (Gen 5+).
    fn offer_repel(&mut self, data: &GameData) {
        let is_repel = |id: &ContentId| {
            data.pack
                .item(id)
                .is_some_and(|d| matches!(d.use_effect, Some(UseEffect::Repel { .. })))
        };
        let owned = |id: &ContentId| self.bag.get(id).copied().unwrap_or(0) > 0;
        let item = self
            .last_repel
            .clone()
            .filter(|i| owned(i) && is_repel(i))
            .or_else(|| self.bag.keys().find(|i| owned(i) && is_repel(i)).cloned());
        if let Some(item) = item {
            self.field_menu = FieldMenu::RepelAgain(item);
            self.overworld_menu(data);
        }
    }

    /// Every party member gains a friendship point after a number of
    /// steps (Gen 2+, concept §8.8).
    fn friendship_step(&mut self, data: &GameData) {
        let Some(every) = monforge_rules::evolution::friendship_step_interval(&data.profile) else {
            return;
        };
        self.friendship_steps += 1;
        if self.friendship_steps >= every {
            self.friendship_steps = 0;
            for c in &mut self.party {
                monforge_rules::evolution::gain_friendship(&data.profile, &data.pack, c, 1);
            }
        }
    }

    /// Time of day and repel for encounter checks (concept §8.7).
    fn encounter_rules(&self, data: &GameData) -> EncounterRules {
        EncounterRules {
            time: self.clock.time_of_day(),
            repel_level: (self.repel_steps > 0)
                .then(|| self.party.iter().find(|c| !c.is_fainted()).map(|c| c.level))
                .flatten(),
            rate_percent: self.lead_encounter_rate(data),
            lead: self.lead_encounter(data),
            lead_level: self.party.first().map_or(0, |c| c.level),
            favored: self.lead_favored_species(data),
            bite_percent: self.lead_bite_percent(data),
            season: self.clock.season(),
            swarm: data.profile.gen_no() >= 2
                && self.world.as_ref().is_some_and(|w| {
                    monforge_world::swarm_map(data.pack.maps.values(), self.clock.day())
                        == Some(&w.map)
                }),
        }
    }

    /// The first party member's ability scales the encounter rate
    /// (abilities exist from Gen 3).
    fn lead_encounter_rate(&self, data: &GameData) -> u16 {
        if !data.profile.has_abilities() {
            return 100;
        }
        self.party
            .first()
            .and_then(|c| c.ability.as_ref())
            .and_then(|a| data.pack.ability(a))
            .and_then(|def| {
                def.effects.iter().find_map(|e| match e {
                    AbilityEffect::EncounterRate { percent } => Some(*percent),
                    _ => None,
                })
            })
            .unwrap_or(100)
    }

    /// The first party member's ability effect on wild levels (Emerald
    /// and Gen 4+).
    fn lead_encounter(&self, data: &GameData) -> monforge_world::LeadEncounter {
        use monforge_world::LeadEncounter;
        if !data.profile.has_lead_encounter_abilities() {
            return LeadEncounter::None;
        }
        self.party
            .first()
            .and_then(|c| c.ability.as_ref())
            .and_then(|a| data.pack.ability(a))
            .and_then(|def| {
                def.effects.iter().find_map(|e| match e {
                    AbilityEffect::EncounterHighLevel => Some(LeadEncounter::HighLevel),
                    AbilityEffect::EncounterAvoidWeak => Some(LeadEncounter::AvoidWeak),
                    _ => None,
                })
            })
            .unwrap_or_default()
    }

    /// The first party member's ability scales the fishing bite chance
    /// (Emerald and Gen 4+).
    fn lead_bite_percent(&self, data: &GameData) -> u16 {
        if !data.profile.has_lead_encounter_abilities() {
            return 100;
        }
        self.party
            .first()
            .and_then(|c| c.ability.as_ref())
            .and_then(|a| data.pack.ability(a))
            .and_then(|def| {
                def.effects.iter().find_map(|e| match e {
                    AbilityEffect::FishingBite { percent } => Some(*percent),
                    _ => None,
                })
            })
            .unwrap_or(100)
    }

    /// Species of the type the first party member's ability attracts
    /// (Emerald and Gen 4+), in content order.
    fn lead_favored_species(&self, data: &GameData) -> Vec<ContentId> {
        if !data.profile.has_lead_encounter_abilities() {
            return Vec::new();
        }
        let ty = self
            .party
            .first()
            .and_then(|c| c.ability.as_ref())
            .and_then(|a| data.pack.ability(a))
            .and_then(|def| {
                def.effects.iter().find_map(|e| match e {
                    AbilityEffect::EncounterFavorType { ty } => Some(*ty),
                    _ => None,
                })
            });
        let Some(ty) = ty else {
            return Vec::new();
        };
        data.pack
            .species
            .values()
            .filter(|s| s.types.contains(&ty))
            .map(|s| s.id.clone())
            .collect()
    }

    /// Starts a battle against a wild creature.
    fn start_wild(
        &mut self,
        data: &GameData,
        species: &ContentId,
        level: u8,
        method: Option<EncounterMethod>,
    ) {
        if !self.party.iter().any(|c| !c.is_fainted()) {
            return;
        }
        self.encounter = method;
        match generate(&data.profile, &data.pack, species, level, &mut self.rng) {
            Ok(mut wild) => {
                let charms = monforge_breeding::bag_charms(&data.pack, self.bag.keys());
                let extra = monforge_rules::factory::extra_shiny_rolls(
                    &data.profile,
                    false,
                    charms.contains(&monforge_domain::Charm::Shiny),
                );
                monforge_rules::factory::reroll_shiny(
                    &data.profile,
                    &mut wild,
                    extra,
                    &mut self.rng,
                );
                let intro = text::tf(
                    &data.pack,
                    "ui.battle.wild_appears_named",
                    &[
                        ("name", &text::species_name(&data.pack, species)),
                        ("level", &level),
                    ],
                );
                self.begin_battle(
                    data,
                    BattleKind::Wild,
                    BattleFormat::Single,
                    "Wild",
                    vec![wild],
                    BattleOrigin::Wild,
                    intro,
                );
            }
            Err(e) => self.log.push(text::tf(
                &data.pack,
                "ui.world.encounter_failed",
                &[("error", &e)],
            )),
        }
    }

    /// Uses a field item that needs no target: rods and repels.
    fn use_field_item(&mut self, data: &GameData, item: &ContentId) {
        let effect = data.pack.item(item).and_then(|d| d.use_effect.clone());
        if self.bag.get(item).copied().unwrap_or(0) == 0 {
            return;
        }
        match effect {
            Some(UseEffect::Repel { steps }) => {
                monforge_inventory::remove(&mut self.bag, item, 1);
                self.repel_steps = steps;
                self.last_repel = Some(item.clone());
                self.log.push(text::tf(
                    &data.pack,
                    "ui.field.repel",
                    &[("item", &item_name(data, item)), ("steps", &steps)],
                ));
                self.save_on_idle = true;
                self.field_menu = FieldMenu::Main;
                self.overworld_menu(data);
            }
            Some(UseEffect::Bike) => {
                self.field_menu = FieldMenu::Main;
                let toggled = self.world.as_mut().and_then(|w| w.toggle_bike(&data.pack));
                let key = match toggled {
                    Some(true) => "ui.field.bike_on",
                    Some(false) => "ui.field.bike_off",
                    None => "ui.field.no_bike",
                };
                self.log.push(text::t(&data.pack, key));
                self.world_version += 1;
                self.overworld_menu(data);
            }
            Some(UseEffect::Fish { rod }) => {
                let Some(world) = self.world.clone() else {
                    return;
                };
                self.field_menu = FieldMenu::Main;
                if !world.faces_water(&data.pack) {
                    self.log.push(text::t(&data.pack, "ui.field.no_water"));
                    self.overworld_menu(data);
                    return;
                }
                let rules = self.encounter_rules(data);
                let method = EncounterMethod::for_rod(rod);
                match world.fish(&data.pack, method, rules, &mut self.rng) {
                    Some((species, level)) => {
                        self.log.push(text::t(&data.pack, "ui.field.bite"));
                        self.start_wild(data, &species, level, Some(method));
                    }
                    None => {
                        self.log.push(text::t(&data.pack, "ui.field.no_bite"));
                        self.overworld_menu(data);
                    }
                }
            }
            _ => {}
        }
    }

    /// Remembers the current map as a fly destination if it has a fly
    /// point (concept §8.10).
    fn note_visit(&mut self, data: &GameData) {
        if let Some(w) = &self.world
            && data.pack.map(&w.map).is_some_and(|m| m.fly_point.is_some())
            && !self.visited.contains(&w.map)
        {
            self.visited.insert(w.map.clone());
        }
    }

    /// Visited fly destinations in content order.
    fn fly_destinations(&self, data: &GameData) -> Vec<ContentId> {
        data.pack
            .maps
            .values()
            .filter(|m| m.fly_point.is_some() && self.visited.contains(&m.id))
            .map(|m| m.id.clone())
            .collect()
    }

    /// Flying is possible: outdoors, a healthy member knows a fly move,
    /// its flag (if any) is set and another destination was visited.
    fn can_fly(&self, data: &GameData) -> bool {
        let Some(w) = &self.world else {
            return false;
        };
        let outdoor = data.pack.map(&w.map).is_some_and(|m| m.outdoor);
        let allowed = data
            .start
            .as_ref()
            .and_then(|s| s.field_flags.get(&FieldMove::Fly))
            .is_none_or(|f| self.flags.contains(f));
        outdoor
            && allowed
            && self.field_user(data, FieldMove::Fly).is_some()
            && self.fly_destinations(data).iter().any(|m| m != &w.map)
    }

    /// Flash can light the current map: it is dark, a healthy member
    /// knows a flash move and its flag (if any) is set.
    fn can_flash(&self, data: &GameData) -> bool {
        let dark = self
            .world
            .as_ref()
            .is_some_and(|w| w.in_darkness(&data.pack));
        let allowed = data
            .start
            .as_ref()
            .and_then(|s| s.field_flags.get(&FieldMove::Flash))
            .is_none_or(|f| self.flags.contains(f));
        dark && allowed && self.field_user(data, FieldMove::Flash).is_some()
    }

    /// Teleporting is possible: outdoors, a healthy member knows a
    /// teleport move and its flag (if any) is set.
    fn can_teleport(&self, data: &GameData) -> bool {
        let outdoor = self
            .world
            .as_ref()
            .and_then(|w| data.pack.map(&w.map))
            .is_some_and(|m| m.outdoor);
        let allowed = data
            .start
            .as_ref()
            .and_then(|s| s.field_flags.get(&FieldMove::Teleport))
            .is_none_or(|f| self.flags.contains(f));
        outdoor
            && allowed
            && self.return_point(data).is_some()
            && self.field_user(data, FieldMove::Teleport).is_some()
    }

    /// The first healthy party member knowing a move with this field use.
    fn field_user(&self, data: &GameData, field: FieldMove) -> Option<String> {
        self.party
            .iter()
            .find(|c| {
                !c.is_fainted()
                    && c.moves
                        .iter()
                        .any(|m| data.pack.move_def(&m.id).and_then(|d| d.field) == Some(field))
            })
            .map(|c| text::creature_name(&data.pack, c))
    }

    /// Uses a field move on the faced water, small tree or boulder
    /// (concept §8.10). Returns whether something was faced.
    fn try_field_move(&mut self, data: &GameData) -> bool {
        let flags = self.flags.clone();
        let check = |f: &str| flags.contains(f);
        let Some(world) = self.world.as_ref() else {
            return false;
        };
        let (field, hint, done) = if world.surf_target(&data.pack, &check).is_some() {
            (FieldMove::Surf, "ui.field.water", "ui.field.surf")
        } else if world.faces_waterfall(&data.pack) {
            (
                FieldMove::Waterfall,
                "ui.field.waterfall_hint",
                "ui.field.waterfall",
            )
        } else {
            match world.faced_obstacle(&data.pack) {
                Some(Tile::Cuttable) => (FieldMove::Cut, "ui.field.tree", "ui.field.cut"),
                Some(Tile::Smashable) => (FieldMove::RockSmash, "ui.field.rock", "ui.field.smash"),
                Some(Tile::Boulder) if !world.strength => {
                    (FieldMove::Strength, "ui.field.boulder", "ui.field.strength")
                }
                _ if world.faces_headbutt_tree(&data.pack) => {
                    (FieldMove::Headbutt, "ui.field.shake", "ui.field.headbutt")
                }
                _ => return false,
            }
        };
        let Some(name) = self.field_user(data, field) else {
            self.log.push(text::t(&data.pack, hint));
            return true;
        };
        if let Some(flag) = data.start.as_ref().and_then(|w| w.field_flags.get(&field))
            && !self.flags.contains(flag)
        {
            self.log
                .push(text::tf(&data.pack, "ui.field.locked", &[("name", &name)]));
            return true;
        }
        let rules = self.encounter_rules(data);
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        let mut found = None;
        match field {
            FieldMove::Surf => {
                world.start_surf(&data.pack, &check);
            }
            FieldMove::Headbutt => {
                found = world.headbutt(&data.pack, rules, &mut self.rng).flatten();
            }
            FieldMove::RockSmash => {
                found = world.smash(&data.pack, rules, &mut self.rng).flatten();
            }
            FieldMove::Cut => {
                world.cut(&data.pack);
            }
            FieldMove::Strength => world.strength = true,
            FieldMove::Waterfall => {
                if !world.cross_waterfall(&data.pack, &check) {
                    self.log
                        .push(text::t(&data.pack, "ui.field.waterfall_blocked"));
                    return true;
                }
            }
            // Chosen from the menu, not used on a faced tile.
            FieldMove::Fly | FieldMove::Teleport | FieldMove::Flash => {}
        }
        self.world_version += 1;
        self.log
            .push(text::tf(&data.pack, done, &[("name", &name)]));
        match found {
            Some((species, level)) => {
                let method = if field == FieldMove::Headbutt {
                    EncounterMethod::Headbutt
                } else {
                    EncounterMethod::RockSmash
                };
                self.start_wild(data, &species, level, Some(method));
            }
            None if field == FieldMove::Headbutt => {
                self.log.push(text::t(&data.pack, "ui.field.nothing"));
            }
            None => {}
        }
        true
    }

    pub(crate) fn interact(&mut self, data: &GameData) {
        if self.screen != Screen::Overworld || !self.is_idle() || self.script_wait_ms > 0 {
            return;
        }
        if self.dialog.take().is_some() {
            self.run_script(data);
            return;
        }
        if self.script.is_some() {
            return;
        }
        let flags = self.flags.clone();
        let check = |f: &str| flags.contains(f);
        let npc = self
            .world
            .as_ref()
            .and_then(|w| w.facing_npc(&data.pack, &check))
            .map(|n| n.id.clone());
        if let Some(npc) = npc {
            self.start_npc_script(data, &npc);
        } else {
            self.try_field_move(data);
        }
    }

    fn start_npc_script(&mut self, data: &GameData, npc_id: &str) {
        let Some(world) = &self.world else { return };
        let Some(npc) = data.pack.map(&world.map).and_then(|m| m.npc(npc_id)) else {
            return;
        };
        let defeated = npc
            .trainer
            .as_ref()
            .is_some_and(|t| self.flags.contains(&TrainerDef::defeat_flag(t)));
        let steps = if defeated {
            npc.after_defeat.clone()
        } else {
            npc.script.clone()
        };
        if steps.is_empty() {
            return;
        }
        self.script = Some(ScriptRunner::new(
            Some((world.map.clone(), npc.id.clone())),
            steps,
        ));
        self.run_script(data);
    }

    /// Runs the current script until it needs the player (dialog,
    /// battle) or ends.
    pub(crate) fn run_script(&mut self, data: &GameData) {
        while let Some(mut runner) = self.script.take() {
            let op = runner.next(&Ctx {
                flags: &self.flags,
                bag: &self.bag,
                vars: &self.vars,
                clock: self.clock,
            });
            let Some(op) = op else {
                // Finished: flags may have changed what is on the map.
                self.world_version += 1;
                self.save_on_idle = true;
                break;
            };
            self.script = Some(runner);
            match op {
                Op::Say(line) => {
                    self.dialog = Some(text::dialog(&data.pack, &line));
                    break;
                }
                Op::GiveItem(item, n) => {
                    *self.bag.entry(item.clone()).or_default() += n;
                    let name = item_name(data, &item);
                    self.dialog = Some(if n > 1 {
                        text::tf(
                            &data.pack,
                            "ui.world.got_items",
                            &[("count", &n), ("item", &name)],
                        )
                    } else {
                        text::tf(&data.pack, "ui.world.got_item", &[("item", &name)])
                    });
                    break;
                }
                Op::TakeItem(item, n) => {
                    if let Some(c) = self.bag.get_mut(&item) {
                        *c = c.saturating_sub(n);
                    }
                    self.bag.retain(|_, c| *c > 0);
                }
                Op::GiveCreature(species, level) => {
                    match generate(&data.profile, &data.pack, &species, level, &mut self.rng) {
                        Ok(mut c) => {
                            c.origin.original_trainer = text::t(&data.pack, "ui.player");
                            let name = text::creature_name(&data.pack, &c);
                            let text = if !self.party_full() {
                                self.party.push(c);
                                text::tf(&data.pack, "ui.world.joined", &[("name", &name)])
                            } else {
                                self.store(data, c, &name)
                            };
                            self.dialog = Some(text);
                            break;
                        }
                        Err(e) => self.log.push(text::tf(
                            &data.pack,
                            "ui.world.script_error",
                            &[("error", &e)],
                        )),
                    }
                }
                Op::GiveMoney(amount) => {
                    self.money += amount;
                    self.dialog = Some(text::tf(
                        &data.pack,
                        "ui.world.got_money",
                        &[("amount", &amount)],
                    ));
                    break;
                }
                Op::SetFlag(f) => {
                    self.flags.insert(f);
                }
                Op::ClearFlag(f) => {
                    self.flags.remove(&f);
                }
                Op::Heal => {
                    self.rest(data);
                    if let Some(w) = &self.world {
                        self.respawn = Some((w.map.clone(), w.pos));
                    }
                }
                Op::Friendship(amount) => {
                    if let Some(lead) = self.party.first_mut() {
                        monforge_rules::evolution::gain_friendship(
                            &data.profile,
                            &data.pack,
                            lead,
                            amount,
                        );
                    }
                }
                Op::Warp(map, to) => {
                    if let Some(w) = &mut self.world {
                        w.enter(map, to);
                    }
                    self.world_version += 1;
                    self.note_visit(data);
                }
                Op::Shop(items) => {
                    self.field_menu = FieldMenu::Shop(items);
                    break;
                }
                Op::Daycare => {
                    self.field_menu = FieldMenu::Daycare;
                    break;
                }
                Op::MoveTutor(moves, price) => {
                    self.field_menu = FieldMenu::Tutor(Tutor::Moves { moves, price });
                    break;
                }
                Op::MoveReminder(cost) => {
                    self.field_menu = FieldMenu::Tutor(Tutor::Reminder { cost });
                    break;
                }
                Op::SetVar(var, value) => {
                    self.vars.insert(var, value);
                }
                Op::AddVar(var, amount) => {
                    let v = self.vars.entry(var).or_default();
                    *v = v.saturating_add(amount);
                }
                Op::Choice { text, labels } => {
                    self.field_menu = FieldMenu::Choice(text, labels);
                    break;
                }
                Op::MoveNpc(npc, path) => {
                    let flags = self.flags.clone();
                    let check = |f: &str| flags.contains(f);
                    if let Some(w) = &mut self.world {
                        w.move_npc(&data.pack, &check, &npc, &path);
                    }
                    self.world_version += 1;
                }
                Op::MovePlayer(path) => {
                    let flags = self.flags.clone();
                    let check = |f: &str| flags.contains(f);
                    if let Some(w) = &mut self.world {
                        for dir in path {
                            w.facing = dir;
                            let next = w.pos.step(dir);
                            if w.is_free(&data.pack, &check, next) {
                                w.pos = next;
                            }
                        }
                    }
                    self.world_version += 1;
                }
                Op::RandomVar(var, min, max) => {
                    let value = random_in(&mut self.rng, min, max);
                    self.vars.insert(var, value);
                }
                Op::Wait(ms) => {
                    self.script_wait_ms = ms;
                    break;
                }
                Op::Face(npc, dir) => {
                    let flags = self.flags.clone();
                    let check = |f: &str| flags.contains(f);
                    if let Some(w) = &mut self.world {
                        match npc {
                            Some(id) => w.face_npc(&data.pack, &check, &id, dir),
                            None => w.facing = dir,
                        }
                    }
                    self.world_version += 1;
                }
                Op::Battle(trainer) => {
                    if self.start_trainer_battle(data, &trainer) {
                        return;
                    }
                    if let Some(r) = &mut self.script {
                        r.abort();
                    }
                    self.script = None;
                    self.dialog = Some(text::t(&data.pack, "ui.world.no_fighter"));
                    break;
                }
            }
        }
        self.overworld_menu(data);
    }

    /// Most of `item` the player can buy (money, stack limit) or sell.
    fn shop_max(&self, data: &GameData, item: &ContentId, sell: bool) -> u16 {
        let owned = self.bag.get(item).copied().unwrap_or(0);
        if sell {
            return owned;
        }
        let room = monforge_inventory::MAX_STACK.saturating_sub(owned);
        match data.pack.item(item).map_or(0, |d| d.price) {
            0 => room,
            price => room.min(u16::try_from(self.money / price).unwrap_or(u16::MAX)),
        }
    }

    fn start_trainer_battle(&mut self, data: &GameData, id: &ContentId) -> bool {
        let Some(def) = data.pack.trainers.get(id) else {
            return false;
        };
        if !self.party.iter().any(|c| !c.is_fainted()) {
            return false;
        }
        let mut foes = Vec::new();
        for m in &def.party {
            let Ok(mut c) = generate(
                &data.profile,
                &data.pack,
                &m.species,
                m.level,
                &mut self.rng,
            ) else {
                return false;
            };
            c.origin.original_trainer = def.name.clone();
            c.held_item = m.held_item.clone();
            if !m.moves.is_empty() {
                c.moves = m
                    .moves
                    .iter()
                    .filter_map(|mv| {
                        data.pack.move_def(mv).map(|d| MoveSlot {
                            id: mv.clone(),
                            pp: d.pp,
                            max_pp: d.pp,
                        })
                    })
                    .collect();
            }
            foes.push(c);
        }
        let format = if def.triple {
            BattleFormat::Triple
        } else if def.double {
            BattleFormat::Double
        } else {
            BattleFormat::Single
        };
        self.begin_battle(
            data,
            BattleKind::Trainer,
            format,
            &def.name,
            foes,
            BattleOrigin::Trainer {
                trainer: id.clone(),
            },
            text::tf(&data.pack, "ui.battle.challenge", &[("name", &def.name)]),
        );
        // The trainer's own bag (concept §8.5).
        if let Some(b) = &mut self.battle {
            let mut bag: Vec<(ContentId, u16)> = Vec::new();
            for item in &def.items {
                match bag.iter_mut().find(|(i, _)| i == item) {
                    Some((_, n)) => *n += 1,
                    None => bag.push((item.clone(), 1)),
                }
            }
            b.set_bag(1, bag);
        }
        true
    }

    /// "Weiter" on the result screen.
    pub(crate) fn after_result(&mut self, data: &GameData) {
        if self.ask_new_move(data) {
            return;
        }
        let origin = self.origin.take();
        if matches!(origin, None | Some(BattleOrigin::Practice)) || self.world.is_none() {
            self.lost = false;
            self.screen = Screen::Title;
            self.title_menu(data, false);
            return;
        }
        if std::mem::take(&mut self.lost) {
            self.black_out(data);
            return;
        }
        self.enter_overworld(data);
    }

    /// Asks which move to forget for the first pending new move (concept
    /// §8.3). Returns whether a question is shown.
    fn ask_new_move(&mut self, data: &GameData) -> bool {
        // Members that left the party (or already know the move) are skipped.
        self.pending_moves.retain(|(i, mv)| {
            self.party
                .get(*i)
                .is_some_and(|c| c.moves.len() >= 4 && !c.moves.iter().any(|m| &m.id == mv))
        });
        let Some((i, mv)) = self.pending_moves.first().cloned() else {
            return false;
        };
        let c = &self.party[i];
        let prompt = text::tf(
            &data.pack,
            "ui.learn.forget_which",
            &[
                ("name", &text::creature_name(&data.pack, c)),
                ("move", &text::move_name(&data.pack, &mv)),
            ],
        );
        let mut menu: Vec<MenuEntry> = c
            .moves
            .iter()
            .enumerate()
            .map(|(slot, m)| MenuEntry {
                label: text::move_name(&data.pack, &m.id),
                entry: Entry::Forget(slot as u8),
                enabled: true,
            })
            .collect();
        menu.push(MenuEntry {
            label: text::tf(
                &data.pack,
                "ui.learn.skip",
                &[("move", &text::move_name(&data.pack, &mv))],
            ),
            entry: Entry::KeepMoves,
            enabled: true,
        });
        self.set_menu(prompt, menu);
        true
    }

    /// Answers the pending new move: forget `slot` for it, or skip it.
    pub(crate) fn resolve_new_move(&mut self, data: &GameData, slot: Option<usize>) {
        if self.pending_moves.is_empty() {
            return;
        }
        let (i, mv) = self.pending_moves.remove(0);
        let Some(c) = self.party.get_mut(i) else {
            return;
        };
        let name = text::creature_name(&data.pack, c);
        let new = text::move_name(&data.pack, &mv);
        match (slot, data.pack.move_def(&mv)) {
            (Some(s), Some(def)) if s < c.moves.len() => {
                let old = text::move_name(&data.pack, &c.moves[s].id);
                c.moves[s] = MoveSlot {
                    id: mv.clone(),
                    pp: def.pp,
                    max_pp: def.pp,
                };
                self.log.push(text::tf(
                    &data.pack,
                    "ui.learn.replaced",
                    &[("name", &name), ("old", &old), ("move", &new)],
                ));
            }
            _ => self.log.push(text::tf(
                &data.pack,
                "ui.learn.skipped",
                &[("name", &name), ("move", &new)],
            )),
        }
        self.save_on_idle = true;
    }

    /// The last healing place, or the start point.
    fn return_point(&self, data: &GameData) -> Option<(ContentId, Point)> {
        self.respawn.clone().or_else(|| {
            data.start
                .as_ref()
                .map(|s| (s.start_map.clone(), Point::new(s.start[0], s.start[1])))
        })
    }

    /// After a lost battle the player wakes up at the last healing place
    /// (or at home), healed.
    fn black_out(&mut self, data: &GameData) {
        self.script = None;
        self.rest(data);
        if let (Some((map, at)), Some(w)) = (self.return_point(data), &mut self.world) {
            w.enter(map, at);
            w.facing = Direction::Down;
        }
        self.money /= 2;
        self.dialog = Some(text::t(&data.pack, "ui.world.blackout"));
        self.save_on_idle = true;
        self.screen = Screen::Overworld;
        self.world_version += 1;
        self.overworld_menu(data);
    }

    pub(crate) fn choose_in_overworld(&mut self, data: &GameData, entry: Entry, save: &SavePath) {
        if self.script_wait_ms > 0 {
            return;
        }
        match entry {
            Entry::Next | Entry::Talk => self.interact(data),
            Entry::SaveNow => {
                self.write_save(data, save);
                self.log.push(text::t(&data.pack, "ui.saved"));
            }
            Entry::ToTitle if self.dialog.is_none() && self.script.is_none() => {
                self.write_save(data, save);
                self.screen = Screen::Title;
                self.title_menu(data, false);
            }
            Entry::Team => self.open(data, FieldMenu::Team),
            Entry::Bag => self.open(data, FieldMenu::Bag),
            Entry::Register => self.open(data, FieldMenu::Register(None)),
            Entry::ArrangeMenu => self.open(data, FieldMenu::Arrange),
            Entry::ArrangeUp(item) => {
                monforge_inventory::move_up(&self.bag, &data.pack, &mut self.bag_order, &item);
                self.open(data, FieldMenu::Arrange);
            }
            Entry::SortByName => {
                monforge_inventory::sort_by_name(&self.bag, &data.pack, &mut self.bag_order);
                self.open(data, FieldMenu::Arrange);
            }
            Entry::TossMenu => self.open(data, FieldMenu::TossPick),
            Entry::TossPick(item) => self.open(data, FieldMenu::Toss(item)),
            Entry::Toss(n) => {
                let FieldMenu::Toss(item) = self.field_menu.clone() else {
                    return;
                };
                match monforge_inventory::toss(&mut self.bag, &data.pack, &item, n) {
                    Ok(()) => {
                        self.log.push(text::tf(
                            &data.pack,
                            "ui.toss.done",
                            &[("count", &n), ("item", &item_name(data, &item))],
                        ));
                        self.save_on_idle = true;
                        let left = self.bag.contains_key(&item);
                        self.open(
                            data,
                            if left {
                                FieldMenu::Toss(item)
                            } else {
                                FieldMenu::TossPick
                            },
                        );
                    }
                    Err(e) => self.log.push(e.to_string()),
                }
            }
            Entry::RegisterSpecies(i) => self.open(data, FieldMenu::Register(Some(i))),
            Entry::Storage => self.open(data, FieldMenu::Storage),
            Entry::Member(i) => self.open(data, FieldMenu::Member(usize::from(i))),
            Entry::Back => self.field_back(data),
            Entry::Lead => {
                if let FieldMenu::Member(i) = self.field_menu
                    && monforge_inventory::swap(&mut self.party, 0, i).is_ok()
                {
                    self.log.push(text::t(&data.pack, "ui.world.order_changed"));
                    self.save_on_idle = true;
                    self.open(data, FieldMenu::Member(0));
                }
            }
            Entry::Deposit => {
                if let FieldMenu::Member(i) = self.field_menu {
                    match monforge_inventory::deposit(&mut self.party, &mut self.storage, i) {
                        Ok(()) => {
                            self.log.push(text::t(&data.pack, "ui.world.deposited"));
                            self.save_on_idle = true;
                            self.open(data, FieldMenu::Team);
                        }
                        Err(e) => self.log.push(text::party_error(&data.pack, &e)),
                    }
                }
            }
            Entry::ReleasePick => self.open(data, FieldMenu::ReleasePick),
            Entry::Release(i) => self.open(data, FieldMenu::ReleaseConfirm(usize::from(i))),
            Entry::ReleaseYes => {
                if let FieldMenu::ReleaseConfirm(i) = self.field_menu {
                    match monforge_inventory::release(&mut self.bag, &mut self.storage, i) {
                        Ok(c) => {
                            let name = text::creature_name(&data.pack, &c);
                            self.log.push(text::tf(
                                &data.pack,
                                "ui.box.released",
                                &[("who", &name)],
                            ));
                            self.save_on_idle = true;
                            self.open(data, FieldMenu::Storage);
                        }
                        Err(e) => self.log.push(text::party_error(&data.pack, &e)),
                    }
                }
            }
            Entry::Withdraw(i) => {
                match monforge_inventory::withdraw(
                    &mut self.party,
                    &mut self.storage,
                    usize::from(i),
                ) {
                    Ok(()) => {
                        self.log.push(text::t(&data.pack, "ui.world.withdrawn"));
                        self.save_on_idle = true;
                        self.open(data, FieldMenu::Storage);
                    }
                    Err(e) => self.log.push(text::party_error(&data.pack, &e)),
                }
            }
            Entry::Item(id) => {
                let targetless = data.pack.item(&id).is_some_and(|d| {
                    matches!(
                        d.use_effect,
                        Some(UseEffect::Fish { .. } | UseEffect::Repel { .. } | UseEffect::Bike)
                    )
                });
                if targetless {
                    self.use_field_item(data, &id);
                } else {
                    self.open(data, FieldMenu::ItemTarget(id));
                }
            }
            Entry::FlyMenu => {
                if self.can_fly(data) {
                    self.open(data, FieldMenu::Fly);
                }
            }
            Entry::FlyTo(map) => {
                let point = data.pack.map(&map).and_then(|m| m.fly_point);
                if let Some(point) = point
                    && self.can_fly(data)
                    && self.visited.contains(&map)
                    && let Some(name) = self.field_user(data, FieldMove::Fly)
                    && let Some(w) = self.world.as_mut()
                {
                    w.enter(map, point);
                    self.world_version += 1;
                    self.log
                        .push(text::tf(&data.pack, "ui.field.fly", &[("name", &name)]));
                    self.save_on_idle = true;
                    self.open(data, FieldMenu::Main);
                }
            }
            Entry::Flash => {
                if self.can_flash(data)
                    && let Some(name) = self.field_user(data, FieldMove::Flash)
                    && let Some(w) = self.world.as_mut()
                {
                    w.lit = true;
                    self.world_version += 1;
                    self.log
                        .push(text::tf(&data.pack, "ui.field.flash", &[("name", &name)]));
                    self.overworld_menu(data);
                }
            }
            Entry::Teleport => {
                if self.can_teleport(data)
                    && let Some(name) = self.field_user(data, FieldMove::Teleport)
                    && let Some((map, at)) = self.return_point(data)
                    && let Some(w) = self.world.as_mut()
                {
                    w.enter(map, at);
                    w.facing = Direction::Down;
                    self.world_version += 1;
                    self.log.push(text::tf(
                        &data.pack,
                        "ui.field.teleport",
                        &[("name", &name)],
                    ));
                    self.save_on_idle = true;
                    self.note_visit(data);
                    self.overworld_menu(data);
                }
            }
            Entry::TutorMember(i) => {
                if let FieldMenu::Tutor(t) = self.field_menu.clone() {
                    // `open` refuses while the tutor's script is paused.
                    self.field_menu = FieldMenu::TutorMoves(t, usize::from(i));
                    self.overworld_menu(data);
                }
            }
            Entry::TutorMove(m) => {
                if let FieldMenu::TutorMoves(t, i) = self.field_menu.clone() {
                    self.tutor_learn(data, t, i, m, None);
                }
            }
            Entry::Forget(slot) if matches!(self.field_menu, FieldMenu::TutorForget(..)) => {
                if let FieldMenu::TutorForget(t, i, m) = self.field_menu.clone() {
                    self.tutor_learn(data, t, i, m, Some(usize::from(slot)));
                }
            }
            Entry::Forget(slot) => {
                if let FieldMenu::TeachForget(item, i) = self.field_menu.clone()
                    && let Some(c) = self.party.get_mut(i)
                {
                    let name = text::creature_name(&data.pack, c);
                    match monforge_inventory::teach_move(
                        &data.profile,
                        &data.pack,
                        &mut self.bag,
                        &item,
                        c,
                        Some(usize::from(slot)),
                    ) {
                        Ok(outcome) => {
                            self.log.push(text::use_outcome(&data.pack, &name, outcome));
                            self.save_on_idle = true;
                        }
                        Err(e) => self.log.push(text::use_error(&data.pack, &e)),
                    }
                    let menu = if self.bag.contains_key(&item) {
                        FieldMenu::ItemTarget(item)
                    } else {
                        FieldMenu::Bag
                    };
                    self.open(data, menu);
                }
            }
            Entry::SwitchBox(next) => {
                self.storage.cycle(if next { 1 } else { -1 });
                if data.profile.box_change_saves() {
                    // Gen 1–2: changing the box writes the save.
                    self.write_save(data, save);
                    self.log.push(text::t(&data.pack, "ui.saved"));
                }
                self.overworld_menu(data);
            }
            Entry::GiveMenu => {
                if let FieldMenu::Member(i) = self.field_menu {
                    self.open(data, FieldMenu::GiveItem(i));
                }
            }
            Entry::Give(item) => {
                if let FieldMenu::GiveItem(i) = self.field_menu
                    && let Some(c) = self.party.get_mut(i)
                {
                    let name = text::creature_name(&data.pack, c);
                    match monforge_inventory::give_item(
                        &data.profile,
                        &data.pack,
                        &mut self.bag,
                        c,
                        &item,
                    ) {
                        Ok(_) => {
                            self.log.push(text::tf(
                                &data.pack,
                                "ui.hold.given",
                                &[("name", &name), ("item", &item_name(data, &item))],
                            ));
                            self.save_on_idle = true;
                        }
                        Err(e) => self.log.push(text::hold_error(&data.pack, &e)),
                    }
                    self.open(data, FieldMenu::Member(i));
                }
            }
            Entry::Rename => {
                if let FieldMenu::Member(i) = self.field_menu
                    && let Some(c) = self.party.get(i)
                {
                    let name = c.nickname.clone().unwrap_or_default();
                    self.open(data, FieldMenu::Nickname(NameTarget::Member(i), name, None));
                }
            }
            Entry::RenameBox => {
                if self.field_menu == FieldMenu::Storage {
                    let i = self.storage.current;
                    let name = self.storage.name(i).unwrap_or_default().to_string();
                    self.open(data, FieldMenu::Nickname(NameTarget::Box(i), name, None));
                }
            }
            Entry::LetterGroup(g) => {
                if let FieldMenu::Nickname(i, name, _) = self.field_menu.clone() {
                    self.open(data, FieldMenu::Nickname(i, name, Some(g)));
                }
            }
            Entry::Letter(c) => {
                if let FieldMenu::Nickname(i, mut name, _) = self.field_menu.clone() {
                    if name.chars().count() < self.name_max_len(data, i) {
                        name.push(c);
                    }
                    self.open(data, FieldMenu::Nickname(i, name, None));
                }
            }
            Entry::Erase => {
                if let FieldMenu::Nickname(i, mut name, group) = self.field_menu.clone() {
                    name.pop();
                    self.open(data, FieldMenu::Nickname(i, name, group));
                }
            }
            Entry::NameDone => {
                if let FieldMenu::Nickname(NameTarget::Box(b), name, _) = self.field_menu.clone() {
                    let max = self.name_max_len(data, NameTarget::Box(b));
                    self.storage.rename(b, &name, max);
                    let shown = self.box_label(data, b);
                    self.log
                        .push(text::tf(&data.pack, "ui.box.renamed", &[("name", &shown)]));
                    self.save_on_idle = true;
                    self.open(data, FieldMenu::Storage);
                } else if let FieldMenu::Nickname(NameTarget::Member(i), name, _) =
                    self.field_menu.clone()
                    && let Some(c) = self.party.get_mut(i)
                {
                    let name = name.trim().to_string();
                    c.nickname = (!name.is_empty()).then_some(name);
                    let shown = text::creature_name(&data.pack, c);
                    self.log
                        .push(text::tf(&data.pack, "ui.name.named", &[("name", &shown)]));
                    self.save_on_idle = true;
                    self.open(data, FieldMenu::Member(i));
                }
            }
            Entry::TakeHeld => {
                if let FieldMenu::Member(i) = self.field_menu
                    && let Some(c) = self.party.get_mut(i)
                {
                    match monforge_inventory::take_item(&mut self.bag, c) {
                        Ok(item) => {
                            self.log.push(text::tf(
                                &data.pack,
                                "ui.hold.taken",
                                &[("item", &item_name(data, &item))],
                            ));
                            self.save_on_idle = true;
                        }
                        Err(e) => self.log.push(text::hold_error(&data.pack, &e)),
                    }
                    self.overworld_menu(data);
                }
            }
            Entry::Answer(i) => {
                if let Some(runner) = &mut self.script
                    && runner.choose(usize::from(i))
                {
                    self.field_menu = FieldMenu::Main;
                    self.run_script(data);
                }
            }
            Entry::DaycareLeaveMenu => {
                // `open` refuses while the keeper's script is paused.
                self.field_menu = FieldMenu::DaycareLeave;
                self.overworld_menu(data);
            }
            Entry::DaycareLeave(i) => {
                let i = usize::from(i);
                let others_fit = self
                    .party
                    .iter()
                    .enumerate()
                    .any(|(j, c)| j != i && !c.is_fainted());
                let room = self.daycare.boarders.len() < monforge_breeding::DAYCARE_SLOTS;
                if !room || !data.profile.has_breeding() {
                    self.log.push(text::t(&data.pack, "ui.daycare.full"));
                } else if i < self.party.len() && others_fit {
                    let c = self.party.remove(i);
                    let name = text::creature_name(&data.pack, &c);
                    if monforge_breeding::deposit(&data.profile, &mut self.daycare, c).is_ok() {
                        self.log
                            .push(text::tf(&data.pack, "ui.daycare.left", &[("name", &name)]));
                        self.save_on_idle = true;
                    }
                } else {
                    self.log.push(text::t(&data.pack, "ui.party.last_healthy"));
                }
                self.field_menu = FieldMenu::Daycare;
                self.overworld_menu(data);
            }
            Entry::DaycareTake(i) => {
                let i = usize::from(i);
                let fee = self.daycare.boarders.get(i).map(monforge_breeding::fee);
                if let Some(fee) = fee
                    && fee <= self.money
                    && !self.party_full()
                    && let Ok(c) = monforge_breeding::withdraw(&mut self.daycare, i)
                {
                    self.money -= fee;
                    let name = text::creature_name(&data.pack, &c);
                    self.log.push(text::tf(
                        &data.pack,
                        "ui.daycare.took",
                        &[("name", &name), ("fee", &fee)],
                    ));
                    self.party.push(c);
                    self.save_on_idle = true;
                }
                self.overworld_menu(data);
            }
            Entry::DaycareEgg => {
                if !self.party_full()
                    && let Some(egg) = self.daycare.egg.take()
                {
                    self.eggs.push(egg);
                    self.log.push(text::t(&data.pack, "ui.daycare.got_egg"));
                    self.save_on_idle = true;
                }
                self.overworld_menu(data);
            }
            Entry::Buy(item) | Entry::Sell(item) => {
                let sell = matches!(self.field_menu, FieldMenu::Sell(_));
                let (FieldMenu::Shop(shop) | FieldMenu::Sell(shop)) = self.field_menu.clone()
                else {
                    return;
                };
                self.field_menu = FieldMenu::Amount { shop, item, sell };
                self.overworld_menu(data);
            }
            Entry::Amount(n) => {
                let FieldMenu::Amount { shop, item, sell } = self.field_menu.clone() else {
                    return;
                };
                let name = item_name(data, &item);
                let result = if sell {
                    monforge_inventory::sell(&mut self.bag, &mut self.money, &data.pack, &item, n)
                        .map(|earned| {
                            text::tf(
                                &data.pack,
                                "ui.shop.sold",
                                &[("count", &n), ("item", &name), ("earned", &earned)],
                            )
                        })
                } else {
                    monforge_inventory::buy(&mut self.bag, &mut self.money, &data.pack, &item, n)
                        .map(|cost| {
                            text::tf(
                                &data.pack,
                                "ui.shop.bought",
                                &[("count", &n), ("item", &name), ("cost", &cost)],
                            )
                        })
                };
                match result {
                    Ok(line) => {
                        self.log.push(line);
                        self.save_on_idle = true;
                    }
                    Err(e) => self.log.push(text::shop_error(&data.pack, &e)),
                }
                self.field_menu = if sell {
                    FieldMenu::Sell(shop)
                } else {
                    FieldMenu::Shop(shop)
                };
                self.overworld_menu(data);
            }
            Entry::SellMenu => {
                if let FieldMenu::Shop(items) = self.field_menu.clone() {
                    self.field_menu = FieldMenu::Sell(items);
                    self.overworld_menu(data);
                }
            }
            Entry::UseOn(i) => {
                let FieldMenu::ItemTarget(item) = self.field_menu.clone() else {
                    return;
                };
                let inputs = self.evolution_inputs(data, usize::from(i));
                let Some(target) = self.party.get_mut(usize::from(i)) else {
                    return;
                };
                let name = text::creature_name(&data.pack, target);
                match monforge_inventory::use_on_in(
                    &data.profile,
                    &data.pack,
                    &mut self.bag,
                    &item,
                    target,
                    &inputs.context(),
                ) {
                    Ok(outcome) => {
                        let spawn = match &outcome {
                            monforge_inventory::UseOutcome::Evolved { spawn, .. } => spawn.clone(),
                            _ => None,
                        };
                        self.log.push(text::use_outcome(&data.pack, &name, outcome));
                        if let Some(spawn) = spawn {
                            self.spawn_from_evolution(data, usize::from(i), &spawn);
                        }
                        self.save_on_idle = true;
                    }
                    Err(monforge_inventory::UseError::MovesFull) => {
                        self.open(data, FieldMenu::TeachForget(item, usize::from(i)));
                        return;
                    }
                    Err(e) => self.log.push(text::use_error(&data.pack, &e)),
                }
                let menu = if self.bag.contains_key(&item) {
                    FieldMenu::ItemTarget(item)
                } else {
                    FieldMenu::Bag
                };
                self.open(data, menu);
            }
            _ => {}
        }
    }

    /// Maximum length of a name being entered.
    fn name_max_len(&self, data: &GameData, target: NameTarget) -> usize {
        match target {
            NameTarget::Member(_) => data.profile.nickname_max_len(),
            NameTarget::Box(_) => data.profile.box_name_max_len().unwrap_or(0),
        }
    }

    /// The display name of box `index`: the player's name or its number.
    pub(crate) fn box_label(&self, data: &GameData, index: usize) -> String {
        self.storage.name(index).map_or_else(
            || {
                text::tf(
                    &data.pack,
                    "ui.box.default_name",
                    &[("number", &(index + 1))],
                )
            },
            str::to_string,
        )
    }

    fn open(&mut self, data: &GameData, menu: FieldMenu) {
        if self.dialog.is_some() || self.script.is_some() {
            return;
        }
        self.field_menu = menu;
        self.overworld_menu(data);
    }

    /// Living party members (for the HUD).
    pub fn healthy_party(&self) -> impl Iterator<Item = &Creature> {
        self.party.iter().filter(|c| !c.is_fainted())
    }
}

/// Letter groups of the name entry (concept §8.12).
const NAME_GROUPS: [&str; 9] = [
    "ABCDEFG",
    "HIJKLMN",
    "OPQRSTU",
    "VWXYZ -",
    "abcdefg",
    "hijklmn",
    "opqrstu",
    "vwxyz.'",
    "ÄÖÜäöüß",
];

/// The moves a tutor or the reminder offers creature `c`.
fn tutor_options(data: &GameData, tutor: &Tutor, c: &Creature) -> Vec<ContentId> {
    match tutor {
        Tutor::Moves { moves, .. } => monforge_inventory::tutor_moves(&data.pack, c, moves),
        Tutor::Reminder { .. } => monforge_inventory::remindable_moves(&data.pack, c),
    }
}

fn item_name(data: &GameData, id: &ContentId) -> String {
    data.pack
        .item(id)
        .map_or_else(|| id.to_string(), |d| text::tr(&data.pack, &d.name))
}

impl Session {
    /// Party plus carried eggs fill all slots.
    pub(crate) fn party_full(&self) -> bool {
        self.party.len() + self.eggs.len() >= monforge_inventory::MAX_PARTY
    }

    /// Daycare and egg progress for one step of the player.
    fn breeding_step(&mut self, data: &GameData) {
        if !self.daycare.boarders.is_empty() {
            let charms = monforge_breeding::bag_charms(&data.pack, self.bag.keys());
            let events = monforge_breeding::step(
                &data.profile,
                &data.pack,
                &mut self.daycare,
                &charms,
                &mut self.rng,
            );
            if events.contains(&monforge_breeding::DaycareEvent::EggFound) {
                self.log.push(text::t(&data.pack, "ui.daycare.egg_found"));
            }
        }
        if self.eggs.is_empty() {
            return;
        }
        let faster = monforge_breeding::faster_hatching(&data.profile, &data.pack, &self.party);
        let ready = monforge_breeding::step_eggs(&mut self.eggs, faster);
        for i in ready.into_iter().rev() {
            let egg = self.eggs.remove(i);
            let player = text::t(&data.pack, "ui.player");
            let c = monforge_breeding::hatch(egg, &player, 4242);
            let name = text::creature_name(&data.pack, &c);
            let msg = text::tf(&data.pack, "ui.daycare.hatched", &[("name", &name)]);
            self.log.push(msg.clone());
            self.dialog = Some(msg);
            self.party.push(c);
            self.save_on_idle = true;
        }
        if self.dialog.is_some() {
            self.overworld_menu(data);
        }
    }
}

impl Session {
    /// Sends a creature to the boxes (party full); returns the message.
    pub(crate) fn store(
        &mut self,
        data: &GameData,
        c: monforge_domain::Creature,
        name: &str,
    ) -> String {
        match self.storage.store(c) {
            Ok(b) => text::tf(
                &data.pack,
                "ui.result.caught_box",
                &[("name", &name), ("box", &(b + 1))],
            ),
            Err(_) => text::tf(&data.pack, "ui.box.all_full", &[("name", &name)]),
        }
    }
}

/// A value in `min..=max` from the deterministic generator.
fn random_in(rng: &mut monforge_rules::Rng, min: i64, max: i64) -> i64 {
    if max <= min {
        return min;
    }
    let span = max.abs_diff(min).saturating_add(1);
    let draw = match u32::try_from(span) {
        Ok(span) => u64::from(rng.below(span)),
        Err(_) => {
            let wide = (u64::from(rng.below(u32::MAX)) << 32) | u64::from(rng.below(u32::MAX));
            wide % span
        }
    };
    min.wrapping_add_unsigned(draw)
}
