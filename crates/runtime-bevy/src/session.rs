//! Game session logic: menus, battles, progression and saving.
//!
//! Everything here runs without a window, renderer or audio device, so
//! the same code is exercised by headless tests and by every platform
//! build. The presentation layer only reads [`Session`] and writes
//! [`Command`]s.

use crate::content::GameData;
use crate::text;
use bevy::prelude::*;
use bevy::window::AppLifecycle;
use monforge_battle::{
    Action, Battle, BattleEvent, BattleFormat, BattleKind, Outcome, Position,
    ai::{AiPolicy, auto_replace, choose_actions},
};
use monforge_breeding::{Daycare, Egg};
use monforge_domain::{
    BattleSetting, ContentId, Creature, CreatureRegister, Dex, EvolutionTrigger, MoveEffect,
    MoveTarget, NonVolatileStatus, TimeOfDay, Type, UseEffect,
};
use monforge_inventory::Storage;
use monforge_persistence::{PlayerState, SaveGame};
use monforge_rules::{Rng, evolution, evolution::EvolutionContext, factory::generate};
use monforge_world::{
    BattleOrigin, Direction, EncounterMethod, GameClock, MapSource, Point, ScriptRunner,
    TrainerDef, WorldState,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::PathBuf;

/// Player input, independent of the device it came from.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Activates menu entry `n` of the current menu.
    Choose(usize),
    /// Returns to the previous menu where possible.
    Back,
    /// Skips the remaining event playback delay.
    Skip,
    /// Writes the save file now.
    Save,
    /// Walks one tile in the overworld.
    Step(Direction),
    /// Talks to / examines what the player is facing, or advances a
    /// dialog.
    Interact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Title,
    Overworld,
    Battle,
    Result,
}

/// What a menu entry does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    NewAdventure,
    ContinueAdventure,
    /// Advances the current dialog.
    Next,
    /// Talks to the NPC in front of the player.
    Talk,
    SaveNow,
    ToTitle,
    StartWild,
    StartDouble,
    Resume,
    Rest,
    Move(u8),
    /// Opens the bag sub-menu.
    Bag,
    Item(ContentId),
    /// Opens the team sub-menu (voluntary switch).
    Team,
    /// Switches to the given party member.
    Switch(u8),
    /// Target for the move chosen before.
    Target(Position),
    /// Reserve that comes in after the pivot move chosen before.
    PivotTo(u8),
    /// Sends in a party member after a faint.
    Replace(u8),
    /// Leaves a sub-menu.
    Back,
    Run,
    /// Battle: struggle when no move has PP left.
    Struggle,
    Continue,
    /// After a battle: forgets the move in this slot for the new one.
    Forget(u8),
    /// After a battle: does not learn the new move.
    KeepMoves,
    /// Overworld: opens a party member's details.
    Member(u8),
    /// Overworld: makes the selected member the lead.
    Lead,
    /// Overworld: moves the selected member into the box.
    Deposit,
    /// Overworld: opens the storage box.
    Storage,
    /// Storage: shows the previous (`false`) or next (`true`) box.
    SwitchBox(bool),
    /// Overworld: opens the bag to choose an item to hold.
    GiveMenu,
    /// Overworld: the selected member holds this item.
    Give(ContentId),
    /// Overworld: takes the selected member's held item.
    TakeHeld,
    /// Overworld: opens the name entry for the selected member.
    Rename,
    /// Box menu: opens the name entry for the current box.
    RenameBox,
    /// Name entry: opens a group of letters.
    LetterGroup(u8),
    /// Name entry: appends a character.
    Letter(char),
    /// Name entry: removes the last character.
    Erase,
    /// Name entry: keeps the entered name (empty restores the species name).
    NameDone,
    /// Overworld: moves a boxed creature into the party.
    Withdraw(u16),
    /// Overworld: lists the boxed creatures to release.
    ReleasePick,
    /// Overworld: asks to confirm releasing boxed creature `n`.
    Release(u16),
    /// Overworld: releases the boxed creature being confirmed.
    ReleaseYes,
    /// Overworld: uses the selected item on a party member.
    UseOn(u8),
    /// Shop: asks how many of the item to buy.
    Buy(ContentId),
    /// Shop: buys or sells this many of the chosen item.
    Amount(u16),
    /// Shop: switches to selling.
    SellMenu,
    /// Shop: asks how many of the item to sell.
    Sell(ContentId),
    /// Title: switches to the next content language.
    Language,
    /// Title: steps the music volume.
    MusicVolume,
    /// Title: steps the sound effect volume.
    EffectsVolume,
    /// Title: opens the save-slot menu.
    Slots,
    /// Save-slot menu: loads this slot (1-based) or starts it empty.
    Slot(u8),
    /// Save-slot menu: lists the slots to copy the active one to.
    SlotCopyMenu,
    /// Save-slot menu: lists the slots that can be deleted.
    SlotDeleteMenu,
    /// Copies the active slot to this slot (asks first if it is used).
    SlotCopy(u8),
    /// Asks to confirm deleting this slot.
    SlotDelete(u8),
    /// Copies the active slot over this used slot.
    SlotCopyYes(u8),
    /// Deletes this slot.
    SlotDeleteYes(u8),
    /// Bag: opens the menu to rearrange items.
    ArrangeMenu,
    /// Bag: moves the item one place up in its pocket.
    ArrangeUp(ContentId),
    /// Bag: sorts every pocket by name.
    SortByName,
    /// Bag: choose an item to throw away.
    TossMenu,
    /// Bag: asks how many of the item to throw away.
    TossPick(ContentId),
    /// Bag: throws this many of the chosen item away.
    Toss(u16),
    /// Overworld: opens the list of fly destinations.
    FlyMenu,
    /// Fly: travels to this map's fly point.
    FlyTo(ContentId),
    /// Overworld: teleports back to the last healing place.
    Teleport,
    /// Overworld: lights the dark map with flash.
    Flash,
    /// Overworld: opens the creature register.
    Register,
    /// Creature register: shows species `n` (index in content order).
    RegisterSpecies(u16),
    /// Daycare: choose a party member to leave there.
    DaycareLeaveMenu,
    /// Daycare: leaves this party member.
    DaycareLeave(u8),
    /// Daycare: takes this boarder back.
    DaycareTake(u8),
    /// Daycare: collects the waiting egg.
    DaycareEgg,
    /// Answers a script choice.
    Answer(u8),
    /// Move tutor: chooses the party member to teach.
    TutorMember(u8),
    /// Move tutor: teaches this move to the chosen member.
    TutorMove(ContentId),
}

/// What the name entry renames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameTarget {
    /// A party member's nickname.
    Member(usize),
    /// A storage box.
    Box(usize),
}

/// A move tutor or the move reminder, opened by a script (concept §8.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tutor {
    /// Teaches these moves for `price` money each.
    Moves { moves: Vec<ContentId>, price: u32 },
    /// Reteaches forgotten level-up moves for one `cost` item each.
    Reminder { cost: Option<ContentId> },
}

/// Overworld menus.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum FieldMenu {
    #[default]
    Main,
    Team,
    Member(usize),
    Storage,
    Bag,
    /// Choosing who receives an item.
    ItemTarget(ContentId),
    /// A shop opened by a script, with its assortment.
    Shop(Vec<ContentId>),
    /// Selling to the shop with this assortment.
    Sell(Vec<ContentId>),
    /// Choosing how many of `item` to buy or sell (`sell`) in the shop
    /// with the assortment `shop`.
    Amount {
        shop: Vec<ContentId>,
        item: ContentId,
        sell: bool,
    },
    /// The daycare, opened by a script.
    Daycare,
    /// Choosing whom to leave at the daycare.
    DaycareLeave,
    /// Choosing an item for party member `n` to hold.
    GiveItem(usize),
    /// A script question (prompt and answer labels, text keys or literals).
    Choice(String, Vec<String>),
    /// Entering a name (party member nickname or box name): text so far
    /// and the open letter group.
    Nickname(NameTarget, String, Option<u8>),
    /// A move-teaching item for party member `n`, who knows four moves:
    /// choosing the move to forget.
    TeachForget(ContentId, usize),
    /// A move tutor: choosing the party member.
    Tutor(Tutor),
    /// A move tutor: choosing a move for party member `n`.
    TutorMoves(Tutor, usize),
    /// A move tutor: member `n` knows four moves; choosing the one to
    /// forget for the new move.
    TutorForget(Tutor, usize, ContentId),
    /// Choosing a fly destination.
    Fly,
    /// Rearranging the items in the bag.
    Arrange,
    /// Choosing a boxed creature to release.
    ReleasePick,
    /// Confirming the release of boxed creature `n`.
    ReleaseConfirm(usize),
    /// Choosing an item to throw away.
    TossPick,
    /// Choosing how many of an item to throw away.
    Toss(ContentId),
    /// The repel wore off: use another of this item? (Gen 5+)
    RepelAgain(ContentId),
    /// The creature register, optionally showing one species (index in
    /// content order).
    Register(Option<u16>),
}

/// Battle sub-menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Submenu {
    #[default]
    Main,
    Bag,
    Team,
    /// Choosing the target of the given move slot.
    Target(u8),
    /// Choosing who comes in after a pivot move (slot, chosen target).
    Pivot(u8, Option<Position>),
    /// A fainted creature must be replaced.
    Replace,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuEntry {
    pub label: String,
    pub entry: Entry,
    pub enabled: bool,
}

/// What the presentation shows for a field position. Updated while the
/// event stream is played back, so it lags behind the simulation exactly
/// as long as the animations take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotView {
    pub species: ContentId,
    pub name: String,
    pub level: u8,
    pub hp: u16,
    pub max_hp: u16,
    pub status: Option<NonVolatileStatus>,
    pub fainted: bool,
}

/// Where saves are written.
#[derive(Resource, Debug, Clone)]
pub struct SavePath(pub PathBuf);

/// Event playback pacing. `interval_ms == 0` presents everything at once
/// (headless runs and tests).
#[derive(Resource, Debug, Clone)]
pub struct Playback {
    pub interval_ms: u32,
    elapsed_ms: u32,
}

impl Playback {
    pub fn new(interval_ms: u32) -> Self {
        Self {
            interval_ms,
            elapsed_ms: 0,
        }
    }
}

/// An event that has just been presented, for audio and effects.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct Presented(pub BattleEvent);

#[derive(Resource)]
pub struct Session {
    pub screen: Screen,
    pub party: Vec<Creature>,
    pub storage: Storage,
    pub bag: BTreeMap<ContentId, u16>,
    pub money: u32,
    /// In-game clock (time of day).
    pub clock: GameClock,
    /// Steps left on an active repel.
    pub repel_steps: u16,
    /// Script variables.
    pub vars: BTreeMap<String, i64>,
    /// Creatures at the daycare.
    pub daycare: Daycare,
    /// Eggs carried by the player (count towards the party size).
    pub eggs: Vec<Egg>,
    pub flags: BTreeSet<String>,
    pub battle: Option<Battle>,
    /// Events not yet presented.
    pub queue: VecDeque<BattleEvent>,
    /// Text log of presented events (most recent last).
    pub log: Vec<String>,
    pub field: HashMap<Position, SlotView>,
    /// Player choices collected for the current turn (double battles).
    pub pending: Vec<(Position, Action)>,
    pub menu: Vec<MenuEntry>,
    pub prompt: String,
    /// Increases whenever the menu changes, so the UI can rebuild it.
    pub menu_version: u64,
    pub wins: u32,
    pub captures: u32,
    /// The open battle sub-menu.
    pub submenu: Submenu,
    /// The open overworld menu.
    pub field_menu: FieldMenu,
    /// The player's place in the overworld once an adventure started.
    pub world: Option<WorldState>,
    /// A running event script.
    pub script: Option<ScriptRunner>,
    /// Dialog text waiting for confirmation.
    pub dialog: Option<String>,
    /// Why the current battle was started.
    pub origin: Option<BattleOrigin>,
    /// Increases whenever the map, NPC visibility or position changes.
    pub world_version: u64,
    /// The project defines an overworld start.
    pub adventure_available: bool,
    pub(crate) rng: Rng,
    pub(crate) save_on_idle: bool,
    /// Steps walked since the last save (checkpoints, concept §13).
    pub steps_since_save: u32,
    /// The last battle was lost (black-out handling).
    pub(crate) lost: bool,
    /// Display name of the content language, if there is a choice.
    pub language: Option<String>,
    /// The player asked for the next language.
    pub(crate) language_requested: bool,
    /// A script `wait` in progress (milliseconds left).
    pub script_wait_ms: u32,
    /// The active save slot (1-based, concept §13).
    pub slot: u8,
    /// A loaded save asks for this content language.
    pub(crate) language_wanted: Option<String>,
    /// Player settings such as volumes (stored with the save).
    pub settings: monforge_persistence::Settings,
    /// Entry the cursor starts on in the current menu (default: the first
    /// enabled one).
    pub menu_focus: Option<usize>,
    /// Moves party members could not learn with four known moves
    /// (party index, move); asked about after the battle.
    pub pending_moves: Vec<(usize, ContentId)>,
    /// Species seen and caught (concept §8.6).
    pub register: CreatureRegister,
    /// The device is held upside down; set by the platform layer (e.g. a
    /// mobile orientation sensor) for upside-down evolutions. Not saved.
    pub device_upside_down: bool,
    /// Visited maps with a fly point (fly destinations, concept §8.10).
    pub visited: BTreeSet<ContentId>,
    /// The last healing place: map and player position (concept §8.10).
    pub respawn: Option<(ContentId, monforge_world::Point)>,
    /// The player's item order in the bag (concept §8.12).
    pub bag_order: Vec<ContentId>,
    /// Steps towards the next friendship point (concept §8.8).
    pub friendship_steps: u32,
    /// The repel item used last (offered again when it wears off).
    pub(crate) last_repel: Option<ContentId>,
    /// How the next wild battle was encountered (ball bonuses).
    pub(crate) encounter: Option<EncounterMethod>,
}

impl Session {
    pub fn new(data: &GameData, seed: u64) -> Self {
        let mut s = Self {
            screen: Screen::Title,
            party: Vec::new(),
            storage: Storage::new(&data.profile),
            bag: BTreeMap::new(),
            money: 3000,
            clock: GameClock::default(),
            repel_steps: 0,
            daycare: Daycare::default(),
            vars: BTreeMap::new(),
            eggs: Vec::new(),
            flags: BTreeSet::new(),
            battle: None,
            queue: VecDeque::new(),
            log: Vec::new(),
            field: HashMap::new(),
            pending: Vec::new(),
            menu: Vec::new(),
            prompt: String::new(),
            menu_version: 0,
            wins: 0,
            captures: 0,
            submenu: Submenu::Main,
            field_menu: FieldMenu::Main,
            world: None,
            script: None,
            dialog: None,
            origin: None,
            world_version: 0,
            adventure_available: false,
            rng: Rng::from_seed(seed),
            save_on_idle: false,
            steps_since_save: 0,
            lost: false,
            language: None,
            language_requested: false,
            script_wait_ms: 0,
            slot: 1,
            language_wanted: None,
            settings: monforge_persistence::Settings::default(),
            menu_focus: None,
            pending_moves: Vec::new(),
            register: CreatureRegister::default(),
            visited: BTreeSet::new(),
            device_upside_down: false,
            respawn: None,
            bag_order: Vec::new(),
            encounter: None,
            last_repel: None,
            friendship_steps: 0,
        };
        s.adventure_available = data.start.is_some();
        s.title_menu(data, false);
        s
    }

    /// No events are waiting to be presented.
    pub fn is_idle(&self) -> bool {
        self.queue.is_empty()
    }

    pub(crate) fn set_menu(&mut self, prompt: impl Into<String>, menu: Vec<MenuEntry>) {
        self.prompt = prompt.into();
        self.menu = menu;
        self.menu_focus = None;
        self.menu_version += 1;
    }

    pub(crate) fn title_menu(&mut self, data: &GameData, can_resume: bool) {
        let entry = |key: &str, entry, enabled| MenuEntry {
            label: text::t(&data.pack, key),
            entry,
            enabled,
        };
        let mut menu = Vec::new();
        if can_resume {
            menu.push(entry("ui.title.resume_battle", Entry::Resume, true));
        }
        if self.adventure_available {
            if self.world.is_some() && !can_resume {
                menu.push(entry("ui.title.continue", Entry::ContinueAdventure, true));
            }
            menu.push(entry("ui.title.new", Entry::NewAdventure, true));
            menu.push(MenuEntry {
                label: text::tf(&data.pack, "ui.title.slots", &[("slot", &self.slot)]),
                entry: Entry::Slots,
                enabled: true,
            });
        }
        // The battle lab lends a team only outside an adventure.
        let lab = self.world.is_none() || self.party.iter().any(|c| !c.is_fainted());
        menu.push(entry("ui.title.lab_wild", Entry::StartWild, lab));
        menu.push(entry("ui.title.lab_double", Entry::StartDouble, lab));
        // Healing and practice rewards would bypass the adventure.
        menu.push(entry("ui.title.rest", Entry::Rest, self.world.is_none()));
        if data.languages.len() > 1
            && let Some(language) = data.language()
        {
            menu.push(MenuEntry {
                label: text::tf(
                    &data.pack,
                    "ui.title.language",
                    &[("language", &text::language_name(language))],
                ),
                entry: Entry::Language,
                enabled: true,
            });
        }
        for (key, entry, value) in [
            (
                "ui.title.music_volume",
                Entry::MusicVolume,
                self.settings.music_volume,
            ),
            (
                "ui.title.effects_volume",
                Entry::EffectsVolume,
                self.settings.effects_volume,
            ),
        ] {
            menu.push(MenuEntry {
                label: text::tf(&data.pack, key, &[("percent", &value)]),
                entry,
                enabled: true,
            });
        }
        let prompt = text::tf(
            &data.pack,
            "ui.title.stats",
            &[
                ("wins", &self.wins),
                ("captures", &self.captures),
                ("team", &self.party.len()),
            ],
        );
        self.set_menu(prompt, menu);
    }

    // ----------------------------------------------------------------
    // Starting battles
    // ----------------------------------------------------------------

    fn ensure_team(&mut self, data: &GameData) {
        if !self.party.is_empty() || self.world.is_some() {
            return;
        }
        let mut make = |species: &str, level: u8, item: Option<&str>| {
            let id = ContentId::new(species).expect("valid id");
            let mut c = generate(&data.profile, &data.pack, &id, level, &mut self.rng)
                .expect("starter content exists");
            c.origin.original_trainer = text::t(&data.pack, "ui.player");
            c.held_item = item.and_then(|i| ContentId::new(i).ok());
            c
        };
        self.party = vec![
            make("demo:emberkit", 9, Some("demo:pith_berry")),
            make("demo:sparkwing", 8, None),
            make("demo:pebblin", 8, Some("demo:moss_wrap")),
        ];
        for (item, n) in [
            ("demo:tonic", 5),
            ("demo:cure_all", 2),
            ("demo:rekindle", 1),
            ("demo:snare_orb", 10),
            ("demo:focus_draught", 2),
        ] {
            self.bag.insert(ContentId::new(item).expect("valid id"), n);
        }
    }

    fn start_battle(&mut self, data: &GameData, double: bool) {
        self.ensure_team(data);
        if self.party.iter().all(Creature::is_fainted) {
            self.rest(data);
        }
        let pool = [
            "demo:dustmite",
            "demo:sproutle",
            "demo:rippleon",
            "demo:lumoth",
            "demo:sparkwing",
            "demo:pebblin",
        ];
        let avg = (self.party.iter().map(|c| u32::from(c.level)).sum::<u32>()
            / self.party.len().max(1) as u32) as u8;
        let foe = |rng: &mut Rng, bonus: u8| {
            let species = pool[rng.below(pool.len() as u32) as usize];
            let id = ContentId::new(species).expect("valid id");
            let level = (avg.saturating_sub(2) + rng.below(3) as u8 + bonus).clamp(2, 100);
            generate(&data.profile, &data.pack, &id, level, rng).expect("pool content exists")
        };
        let (kind, format, name, foes) = if double {
            let foes = (0..3).map(|_| foe(&mut self.rng, 1)).collect();
            (
                BattleKind::Trainer,
                BattleFormat::Double,
                "Trainerin Mara",
                foes,
            )
        } else {
            (
                BattleKind::Wild,
                BattleFormat::Single,
                "Wild",
                vec![foe(&mut self.rng, 0)],
            )
        };
        let intro = if double {
            text::tf(&data.pack, "ui.battle.challenge", &[("name", &name)])
        } else {
            text::t(&data.pack, "ui.battle.wild_appears")
        };
        self.begin_battle(
            data,
            kind,
            format,
            name,
            foes,
            BattleOrigin::Practice,
            intro,
        );
    }

    /// Starts a battle of the player's party against `foes`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn begin_battle(
        &mut self,
        data: &GameData,
        kind: BattleKind,
        format: BattleFormat,
        name: &str,
        foes: Vec<Creature>,
        origin: BattleOrigin,
        intro: String,
    ) {
        let seed = u64::from(self.rng.next_u32()) << 32 | u64::from(self.rng.next_u32());
        let weather = self
            .world
            .as_ref()
            .and_then(|w| data.pack.map(&w.map))
            .and_then(|m| m.weather);
        let created = Battle::with_field_weather(
            data.profile.clone(),
            &data.pack,
            kind,
            format,
            [
                (text::t(&data.pack, "ui.player"), self.party.clone()),
                (name.into(), foes),
            ],
            seed,
            weather,
        );
        let (mut battle, events) = match created {
            Ok(ok) => ok,
            Err(e) => {
                self.log.push(text::tf(
                    &data.pack,
                    "ui.battle.cannot_start",
                    &[("error", &e)],
                ));
                return;
            }
        };
        let bag = self
            .bag
            .iter()
            .filter(|(id, _)| {
                data.pack
                    .item(id)
                    .is_some_and(|d| d.usable_in_battle && d.use_effect.is_some())
            })
            .map(|(id, n)| (id.clone(), *n))
            .collect();
        battle.set_bag(0, bag);
        self.update_register();
        battle.caught_species = u16::try_from(self.register.caught_count()).unwrap_or(u16::MAX);
        battle.settings = self.battle_settings(data);
        battle.caught_before = battle.sides[1]
            .party
            .iter()
            .map(|c| c.creature.species.clone())
            .filter(|s| self.register.has_caught(s))
            .collect();
        self.log.clear();
        self.field.clear();
        self.log.push(intro);
        self.battle = Some(battle);
        self.origin = Some(origin);
        self.queue.extend(events);
        self.pending.clear();
        self.submenu = Submenu::Main;
        self.screen = Screen::Battle;
        self.save_on_idle = true;
        self.battle_menu(data);
    }

    pub(crate) fn rest(&mut self, data: &GameData) {
        for c in &mut self.party {
            if let Some(stats) = evolution::creature_stats(&data.profile, &data.pack, c) {
                c.current_hp = stats.hp;
            }
            c.status = None;
            for m in &mut c.moves {
                m.pp = m.max_pp;
            }
        }
        self.log.push(text::t(&data.pack, "ui.team_healed"));
    }

    // ----------------------------------------------------------------
    // Battle menus
    // ----------------------------------------------------------------

    /// The player position that needs a choice next.
    pub fn acting_position(&self) -> Option<Position> {
        let battle = self.battle.as_ref()?;
        battle
            .live_slots(0)
            .into_iter()
            .filter(|p| battle.forced_action(*p).is_none())
            .find(|p| !self.pending.iter().any(|(q, _)| q == p))
    }

    fn battle_menu(&mut self, data: &GameData) {
        // Every player position is bound to a charged move: the turn
        // plays without a menu.
        if let Some(battle) = &self.battle
            && !battle.is_over()
            && !battle.needs_replacement(0)
            && self.pending.is_empty()
            && self.acting_position().is_none()
        {
            self.resolve_turn(data);
            return;
        }
        let Some(battle) = &self.battle else { return };
        let entry = |label: String, entry, enabled| MenuEntry {
            label,
            entry,
            enabled,
        };
        let back = || entry(text::t(&data.pack, "ui.back"), Entry::Back, true);
        let member = |i: usize| {
            let c = &battle.side(0).party[i];
            text::member_line(
                &data.pack,
                &text::creature_name(&data.pack, &c.creature),
                c.creature.level,
                c.hp(),
                c.max_hp(),
                c.creature.status,
            )
        };
        if self.submenu == Submenu::Replace {
            let Some(pos) = battle.pending_replacements(0).first().copied() else {
                return;
            };
            let menu = battle
                .side(0)
                .reserves()
                .into_iter()
                .map(|i| entry(member(i), Entry::Replace(i as u8), true))
                .collect();
            let prompt = text::tf(
                &data.pack,
                "ui.battle.replace",
                &[(
                    "name",
                    &text::creature_name(&data.pack, &battle.combatant(pos).creature),
                )],
            );
            self.set_menu(prompt, menu);
            return;
        }
        let Some(pos) = self.acting_position() else {
            return;
        };
        let c = battle.combatant(pos);
        let legal = battle.legal_actions(pos);
        let party_index = battle.side(0).active[usize::from(pos.slot)];
        let mut menu = Vec::new();
        match self.submenu {
            Submenu::Bag => {
                for (id, n) in &battle.side(0).bag {
                    let Some(def) = data.pack.item(id) else {
                        continue;
                    };
                    let action = item_action(battle, def.use_effect.as_ref(), id, party_index);
                    let Some(action) = action else { continue };
                    menu.push(entry(
                        format!("{} x{n}", text::tr(&data.pack, &def.name)),
                        Entry::Item(id.clone()),
                        battle.validate(&data.pack, pos, &action).is_ok(),
                    ));
                }
                menu.push(back());
                let prompt = text::tf(
                    &data.pack,
                    "ui.battle.bag_for",
                    &[("name", &self.name_at(data, pos))],
                );
                self.set_menu(prompt, menu);
                return;
            }
            Submenu::Team => {
                // Creatures already chosen to switch in this turn are excluded.
                let chosen: Vec<u8> = self
                    .pending
                    .iter()
                    .filter_map(|(_, a)| match a {
                        Action::Switch { party } => Some(*party),
                        _ => None,
                    })
                    .collect();
                for i in battle.side(0).reserves() {
                    let ok = !chosen.contains(&(i as u8));
                    menu.push(entry(member(i), Entry::Switch(i as u8), ok));
                }
                menu.push(back());
                let prompt = text::tf(
                    &data.pack,
                    "ui.battle.switch_for",
                    &[("name", &self.name_at(data, pos))],
                );
                self.set_menu(prompt, menu);
                return;
            }
            Submenu::Target(slot) => {
                for t in target_candidates(battle, data, pos, slot) {
                    let name = text::creature_name(&data.pack, &battle.combatant(t).creature);
                    let label = if t.side == 0 {
                        text::tf(&data.pack, "ui.battle.partner", &[("name", &name)])
                    } else {
                        text::tf(&data.pack, "ui.battle.foe", &[("name", &name)])
                    };
                    menu.push(entry(label, Entry::Target(t), true));
                }
                menu.push(back());
                self.set_menu(text::t(&data.pack, "ui.battle.target"), menu);
                return;
            }
            Submenu::Pivot(slot, _) => {
                for i in self.pivot_choices(data, pos, slot) {
                    menu.push(entry(member(usize::from(i)), Entry::PivotTo(i), true));
                }
                menu.push(back());
                let prompt = text::tf(
                    &data.pack,
                    "ui.battle.pivot_to",
                    &[("name", &self.name_at(data, pos))],
                );
                self.set_menu(prompt, menu);
                return;
            }
            Submenu::Main | Submenu::Replace => {}
        }
        menu.extend(c.creature.moves.iter().enumerate().map(|(i, m)| {
            let name = data
                .pack
                .move_def(&m.id)
                .map_or_else(|| m.id.to_string(), |d| text::tr(&data.pack, &d.name));
            entry(
                format!("{name}  {}/{}", m.pp, m.max_pp),
                Entry::Move(i as u8),
                legal.contains(&Action::mv(i as u8)),
            )
        }));
        if legal.contains(&Action::Struggle) {
            menu.push(entry(
                text::t(&data.pack, "ui.menu.struggle"),
                Entry::Struggle,
                true,
            ));
        }
        menu.push(entry(
            text::t(&data.pack, "ui.menu.bag"),
            Entry::Bag,
            !battle.side(0).bag.is_empty(),
        ));
        menu.push(entry(
            text::t(&data.pack, "ui.menu.team"),
            Entry::Team,
            legal.iter().any(|a| matches!(a, Action::Switch { .. })),
        ));
        if legal.contains(&Action::Run) {
            menu.push(entry(text::t(&data.pack, "ui.menu.run"), Entry::Run, true));
        }
        let prompt = text::tf(
            &data.pack,
            "ui.battle.what_will",
            &[("name", &self.name_at(data, pos))],
        );
        self.set_menu(prompt, menu);
    }

    /// Reserves that may come in after the pivot move in `slot` (empty
    /// for other moves); creatures already chosen to switch in are left
    /// out.
    fn pivot_choices(&self, data: &GameData, pos: Position, slot: u8) -> Vec<u8> {
        let Some(battle) = &self.battle else {
            return Vec::new();
        };
        let pivot = data.profile.has_pivot_moves()
            && battle
                .combatant(pos)
                .creature
                .moves
                .get(usize::from(slot))
                .and_then(|m| data.pack.move_def(&m.id))
                .is_some_and(|d| d.effects.contains(&MoveEffect::Pivot));
        if !pivot {
            return Vec::new();
        }
        let chosen: Vec<u8> = self
            .pending
            .iter()
            .filter_map(|(_, a)| match a {
                Action::Switch { party } => Some(*party),
                _ => None,
            })
            .collect();
        battle
            .side(0)
            .reserves()
            .into_iter()
            .map(|i| i as u8)
            .filter(|i| !chosen.contains(i))
            .collect()
    }

    fn name_at(&self, data: &GameData, pos: Position) -> String {
        self.battle.as_ref().map_or_else(String::new, |b| {
            text::creature_name(&data.pack, &b.combatant(pos).creature)
        })
    }

    fn choose_in_battle(&mut self, data: &GameData, entry: Entry) {
        if let Entry::Replace(party) = entry {
            self.replace(data, party);
            return;
        }
        let Some(pos) = self.acting_position() else {
            return;
        };
        let Some(battle) = &self.battle else { return };
        let party_index = battle.side(0).active[usize::from(pos.slot)];
        let action = match entry {
            Entry::Bag | Entry::Team | Entry::Back => {
                self.submenu = match entry {
                    Entry::Bag => Submenu::Bag,
                    Entry::Team => Submenu::Team,
                    _ => Submenu::Main,
                };
                self.battle_menu(data);
                return;
            }
            Entry::Move(slot) => {
                // Ask for a target when the choice matters (double battles).
                if target_candidates(battle, data, pos, slot).len() > 1 {
                    self.submenu = Submenu::Target(slot);
                    self.battle_menu(data);
                    return;
                }
                if self.pivot_choices(data, pos, slot).len() > 1 {
                    self.submenu = Submenu::Pivot(slot, None);
                    self.battle_menu(data);
                    return;
                }
                Action::mv(slot)
            }
            Entry::Target(t) => {
                let Submenu::Target(slot) = self.submenu else {
                    return;
                };
                if self.pivot_choices(data, pos, slot).len() > 1 {
                    self.submenu = Submenu::Pivot(slot, Some(t));
                    self.battle_menu(data);
                    return;
                }
                Action::Move {
                    slot,
                    target: Some(t),
                    switch_to: None,
                }
            }
            Entry::PivotTo(party) => {
                let Submenu::Pivot(slot, target) = self.submenu else {
                    return;
                };
                Action::Move {
                    slot,
                    target,
                    switch_to: Some(party),
                }
            }
            Entry::Switch(party) => Action::Switch { party },
            Entry::Run => Action::Run,
            Entry::Struggle => Action::Struggle,
            Entry::Item(id) => {
                let def = data.pack.item(&id);
                match item_action(
                    battle,
                    def.and_then(|d| d.use_effect.as_ref()),
                    &id,
                    party_index,
                ) {
                    Some(a) => a,
                    None => return,
                }
            }
            _ => return,
        };
        if battle.validate(&data.pack, pos, &action).is_err() {
            return;
        }
        self.pending.push((pos, action));
        self.submenu = Submenu::Main;
        if self.acting_position().is_some() {
            self.battle_menu(data);
            return;
        }
        self.resolve_turn(data);
    }

    /// Sends in the player's replacement for the first pending slot.
    fn replace(&mut self, data: &GameData, party: u8) {
        let Some(battle) = self.battle.as_mut() else {
            return;
        };
        let Some(pos) = battle.pending_replacements(0).first().copied() else {
            return;
        };
        match battle.replace(pos, party) {
            Ok(events) => {
                self.queue.extend(events);
                self.save_on_idle = true;
                self.menu.clear();
                self.menu_version += 1;
            }
            Err(_) => self.log.push(text::t(&data.pack, "ui.invalid_choice")),
        }
        if self.queue.is_empty() {
            self.after_playback(data);
        }
    }

    fn resolve_turn(&mut self, data: &GameData) {
        let Some(mut battle) = self.battle.take() else {
            return;
        };
        let mut choices = std::mem::take(&mut self.pending);
        let policy = match &self.origin {
            _ if battle.kind == BattleKind::Wild => AiPolicy::Random,
            Some(BattleOrigin::Trainer { trainer }) => data
                .pack
                .trainers
                .get(trainer)
                .map_or(AiPolicy::Greedy, |t| t.ai),
            _ => AiPolicy::Greedy,
        };
        choices.extend(choose_actions(
            &battle,
            &data.pack,
            1,
            policy,
            &mut self.rng,
        ));
        match battle.play_turn_with(&data.pack, choices) {
            Ok(events) => self.queue.extend(events),
            Err(e) => self.log.push(text::tf(
                &data.pack,
                "ui.battle.invalid_action",
                &[("error", &e)],
            )),
        }
        if !battle.is_over() {
            // The opponent replaces immediately; the player chooses after
            // the turn has been presented (see `after_playback`).
            self.queue.extend(auto_replace(&mut battle, 1));
        }
        self.battle = Some(battle);
        self.save_on_idle = true;
        self.menu.clear();
        self.menu_version += 1;
    }

    /// Called once all events of a turn are presented.
    fn after_playback(&mut self, data: &GameData) {
        let Some(battle) = &self.battle else { return };
        if !battle.is_over() {
            self.submenu = if battle.needs_replacement(0) {
                Submenu::Replace
            } else {
                Submenu::Main
            };
            self.battle_menu(data);
            return;
        }
        let battle = self.battle.take().expect("checked above");
        self.bag = synced_bag(data, &self.bag, &battle);
        let outcome = battle.outcome;
        let [mut party, foes] = battle.into_parties();
        let origin = self.origin.clone().unwrap_or(BattleOrigin::Practice);
        let msg = match outcome {
            Some(Outcome::Won { winner: 0 }) => {
                self.wins += 1;
                let reward = match &origin {
                    BattleOrigin::Trainer { trainer } => {
                        self.flags.insert(TrainerDef::defeat_flag(trainer));
                        data.pack.trainers.get(trainer).map_or(0, |t| t.reward)
                    }
                    BattleOrigin::Practice if self.world.is_none() => 200,
                    BattleOrigin::Practice => 0,
                    BattleOrigin::Wild => 0,
                };
                self.money += reward;
                if reward > 0 {
                    text::tf(&data.pack, "ui.result.won_reward", &[("reward", &reward)])
                } else {
                    text::t(&data.pack, "ui.result.won")
                }
            }
            Some(Outcome::Caught { party: p, .. }) => {
                self.captures += 1;
                let mut caught = foes[usize::from(p)].clone();
                caught.origin.original_trainer = text::t(&data.pack, "ui.player");
                let name = text::creature_name(&data.pack, &caught);
                if party.len() + self.eggs.len() < monforge_inventory::MAX_PARTY {
                    party.push(caught);
                    text::tf(&data.pack, "ui.result.caught_team", &[("name", &name)])
                } else {
                    self.store(data, caught, &name)
                }
            }
            Some(Outcome::Fled { side: 0 }) => text::t(&data.pack, "ui.result.fled"),
            Some(Outcome::Fled { .. }) => text::t(&data.pack, "ui.result.foe_fled"),
            _ => {
                for c in &mut party {
                    c.status = None;
                }
                self.lost = true;
                text::t(&data.pack, "ui.result.lost")
            }
        };
        // Level-up evolutions for members that gained a level.
        let leveled: Vec<bool> = party
            .iter()
            .enumerate()
            .map(|(i, c)| self.party.get(i).is_none_or(|old| c.level > old.level))
            .collect();
        self.party = party;
        for (i, up) in leveled.into_iter().enumerate() {
            if up {
                self.try_evolve(data, i, &EvolutionTrigger::LevelUp);
            }
        }
        self.log.push(msg.clone());
        self.screen = Screen::Result;
        self.save_on_idle = true;
        self.set_menu(
            msg,
            vec![MenuEntry {
                label: text::t(&data.pack, "ui.result.continue"),
                entry: Entry::Continue,
                enabled: true,
            }],
        );
    }

    // ----------------------------------------------------------------
    // Commands and playback
    // ----------------------------------------------------------------

    pub fn handle(&mut self, data: &GameData, cmd: &Command, save: &SavePath) {
        match cmd {
            Command::Save => self.write_save(data, save),
            Command::Skip => {}
            Command::Step(dir) => self.step(data, *dir),
            Command::Interact => self.interact(data),
            Command::Back => {
                let leavable = !matches!(self.submenu, Submenu::Main | Submenu::Replace);
                if self.screen == Screen::Battle && leavable && self.is_idle() {
                    self.submenu = Submenu::Main;
                    self.battle_menu(data);
                }
                if self.screen == Screen::Overworld && self.field_menu != FieldMenu::Main {
                    self.field_back(data);
                }
            }
            Command::Choose(i) => {
                if !self.is_idle() {
                    return;
                }
                let Some(entry) = self.menu.get(*i).filter(|e| e.enabled).cloned() else {
                    return;
                };
                match (self.screen, entry.entry) {
                    (Screen::Title, Entry::StartWild) => self.start_battle(data, false),
                    (Screen::Title, Entry::StartDouble) => self.start_battle(data, true),
                    (Screen::Title, Entry::Rest) => {
                        self.ensure_team(data);
                        self.rest(data);
                        self.title_menu(data, false);
                        self.write_save(data, save);
                    }
                    (Screen::Title, Entry::Resume) => self.resume(data, save),
                    (Screen::Battle, e) => self.choose_in_battle(data, e),
                    (Screen::Result, Entry::Continue) => self.after_result(data),
                    (Screen::Result, Entry::Forget(slot)) => {
                        self.resolve_new_move(data, Some(usize::from(slot)));
                        self.after_result(data);
                    }
                    (Screen::Result, Entry::KeepMoves) => {
                        self.resolve_new_move(data, None);
                        self.after_result(data);
                    }
                    (Screen::Title, Entry::NewAdventure) => self.new_adventure(data),
                    (Screen::Title, Entry::Language) => self.language_requested = true,
                    (Screen::Title, kind @ (Entry::MusicVolume | Entry::EffectsVolume)) => {
                        let v = if kind == Entry::MusicVolume {
                            &mut self.settings.music_volume
                        } else {
                            &mut self.settings.effects_volume
                        };
                        *v = monforge_persistence::Settings::next_volume(*v);
                        let running = self.battle.is_some();
                        self.title_menu(data, running);
                        self.menu_focus = self.menu.iter().position(|e| e.entry == kind);
                        // Stored with existing progress (an empty game has no save).
                        self.write_save(data, save);
                    }
                    (Screen::Title, Entry::ContinueAdventure) => self.enter_overworld(data),
                    (Screen::Title, Entry::Slots) => self.slot_menu(data, save),
                    (Screen::Title, Entry::Slot(n)) => self.switch_slot(data, save, n),
                    (
                        Screen::Title,
                        e @ (Entry::SlotCopyMenu
                        | Entry::SlotDeleteMenu
                        | Entry::SlotCopy(_)
                        | Entry::SlotDelete(_)
                        | Entry::SlotCopyYes(_)
                        | Entry::SlotDeleteYes(_)),
                    ) => self.slot_action(data, save, e),
                    (Screen::Title, Entry::Back) => {
                        let running = self.battle.is_some();
                        self.title_menu(data, running);
                    }
                    (Screen::Overworld, e) => self.choose_in_overworld(data, e, save),
                    _ => {}
                }
            }
        }
        self.update_register();
    }

    /// Where and when a battle takes place: night from the clock (Gen 2+),
    /// cave and water from the encounter method.
    fn battle_settings(&mut self, data: &GameData) -> Vec<BattleSetting> {
        let mut out = Vec::new();
        if data.profile.gen_no() >= 2 && self.clock.time_of_day() == TimeOfDay::Night {
            out.push(BattleSetting::Night);
        }
        match self.encounter.take() {
            Some(EncounterMethod::Cave) => out.push(BattleSetting::Cave),
            Some(
                EncounterMethod::Grass | EncounterMethod::RockSmash | EncounterMethod::Headbutt,
            )
            | None => {}
            Some(_) => out.push(BattleSetting::Water),
        }
        out
    }

    /// Records owned creatures as caught and the opponents on the field
    /// as seen.
    pub(crate) fn update_register(&mut self) {
        let owned = self
            .party
            .iter()
            .chain(self.storage.boxes.iter().flatten())
            .chain(self.daycare.boarders.iter().map(|b| &b.creature));
        for c in owned {
            self.register.catch(&c.species);
        }
        if let Some(b) = &self.battle {
            for &i in &b.sides[1].active {
                if let Some(c) = b.sides[1].party.get(i) {
                    self.register.see(&c.creature.species);
                }
            }
        }
    }

    /// Presents the next queued event. Returns it for audio/effects.
    pub fn present_next(&mut self, data: &GameData) -> Option<BattleEvent> {
        let event = self.queue.pop_front()?;
        self.apply_view(data, &event);
        if let BattleEvent::MoveNotLearned {
            side: 0,
            party,
            move_id,
        } = &event
        {
            self.pending_moves
                .push((usize::from(*party), move_id.clone()));
        }
        if let Some(line) = text::describe(&event, &self.field, &data.pack) {
            self.log.push(line);
            let excess = self.log.len().saturating_sub(64);
            self.log.drain(..excess);
        }
        if self.queue.is_empty() {
            self.after_playback(data);
        }
        Some(event)
    }

    fn apply_view(&mut self, data: &GameData, event: &BattleEvent) {
        let set_hp = |field: &mut HashMap<Position, SlotView>, pos: &Position, hp: u16| {
            if let Some(v) = field.get_mut(pos) {
                v.hp = hp;
            }
        };
        match event {
            BattleEvent::SwitchedIn {
                pos,
                party,
                species,
                hp,
                max_hp,
            } => {
                let creature = self
                    .battle
                    .as_ref()
                    .and_then(|b| b.side(pos.side).party.get(usize::from(*party)))
                    .map(|c| c.creature.clone());
                let (name, level, status) = creature.map_or_else(
                    || (species.to_string(), 1, None),
                    |c| (text::creature_name(&data.pack, &c), c.level, c.status),
                );
                self.field.insert(
                    *pos,
                    SlotView {
                        species: species.clone(),
                        name,
                        level,
                        hp: *hp,
                        max_hp: *max_hp,
                        status,
                        fainted: *hp == 0,
                    },
                );
            }
            BattleEvent::Damaged { target, hp, .. } => set_hp(&mut self.field, target, *hp),
            BattleEvent::Healed { pos, hp, .. }
            | BattleEvent::Recoil { pos, hp, .. }
            | BattleEvent::HurtItself { pos, hp, .. }
            | BattleEvent::HazardDamage { pos, hp, .. }
            | BattleEvent::SeedDrain { pos, hp, .. }
            | BattleEvent::TrapDamage { pos, hp, .. }
            | BattleEvent::CurseLaid { pos, hp, .. }
            | BattleEvent::CurseDamage { pos, hp, .. }
            | BattleEvent::ResidualDamage { pos, hp, .. }
            | BattleEvent::WeatherDamage { pos, hp, .. } => set_hp(&mut self.field, pos, *hp),
            BattleEvent::StatusApplied { pos, status } => {
                if let Some(v) = self.field.get_mut(pos) {
                    v.status = Some(*status);
                }
            }
            BattleEvent::StatusCured { pos, .. }
            | BattleEvent::WokeUp { pos }
            | BattleEvent::Thawed { pos } => {
                if let Some(v) = self.field.get_mut(pos) {
                    v.status = None;
                }
            }
            BattleEvent::Fainted { pos, .. } => {
                if let Some(v) = self.field.get_mut(pos) {
                    v.hp = 0;
                    v.fainted = true;
                }
            }
            BattleEvent::LevelUp { side, party, level } => {
                let on_field = self.battle.as_ref().and_then(|b| {
                    b.side(*side)
                        .active
                        .iter()
                        .position(|a| *a == usize::from(*party))
                });
                if let Some(slot) = on_field
                    && let Some(v) = self.field.get_mut(&Position::new(*side, slot as u8))
                {
                    v.level = *level;
                }
            }
            _ => {}
        }
    }

    // ----------------------------------------------------------------
    // Saving
    // ----------------------------------------------------------------

    pub fn to_save(&self, data: &GameData) -> SaveGame {
        let mut variables = BTreeMap::new();
        variables.insert("wins".into(), i64::from(self.wins));
        variables.insert("captures".into(), i64::from(self.captures));
        variables.insert("friendship_steps".into(), i64::from(self.friendship_steps));
        for (k, v) in &self.vars {
            variables.insert(format!("{SCRIPT_VAR_PREFIX}{k}"), *v);
        }
        let bag = match &self.battle {
            Some(b) => synced_bag(data, &self.bag, b),
            None => self.bag.clone(),
        };
        SaveGame {
            rules: data.profile.clone(),
            content_version: data.content_version.clone(),
            player: PlayerState {
                name: text::t(&data.pack, "ui.player"),
                trainer_id: 4242,
                money: self.money,
                map: self.world.as_ref().map(|w| w.map.clone()),
                position: self.world.as_ref().map_or((0, 0), |w| (w.pos.x, w.pos.y)),
                facing: self.world.as_ref().map(|w| w.facing).unwrap_or_default(),
                clock: self.clock,
                surfing: self.world.as_ref().is_some_and(|w| w.surfing),
                cycling: self.world.as_ref().is_some_and(|w| w.cycling),
                repel_steps: self.repel_steps,
            },
            party: self.party.clone(),
            boxes: self.storage.boxes.clone(),
            current_box: self.storage.current,
            box_names: if self.storage.names.iter().all(String::is_empty) {
                Vec::new()
            } else {
                self.storage.names.clone()
            },
            inventory: bag,
            flags: self.flags.clone(),
            variables,
            rng: self.rng.clone(),
            active_battle: self.battle.clone(),
            pending_transactions: Vec::new(),
            active_script: self.script.clone(),
            language: data.language().map(str::to_string),
            battle_origin: self.battle.as_ref().and(self.origin.clone()),
            daycare: self.daycare.clone(),
            eggs: self.eggs.clone(),
            register: self.register.clone(),
            visited: self.visited.clone(),
            respawn: self.respawn.clone(),
            bag_order: self.bag_order.clone(),
            settings: self.settings,
        }
    }

    /// The file of the active save slot.
    pub fn save_file(&self, base: &SavePath) -> PathBuf {
        monforge_persistence::slot_path(&base.0, self.slot)
    }

    /// Lists the save slots with a preview of each (concept §13).
    pub(crate) fn slot_menu(&mut self, data: &GameData, base: &SavePath) {
        let mut menu = Vec::new();
        for n in 1..=monforge_persistence::DEFAULT_SLOTS {
            let path = monforge_persistence::slot_path(&base.0, n);
            let label = if !path.exists() && !monforge_persistence::backup_path(&path).exists() {
                text::tf(&data.pack, "ui.slot.empty", &[("slot", &n)])
            } else {
                match monforge_persistence::peek(&path) {
                    Ok(s) => {
                        let map = s
                            .map
                            .as_ref()
                            .and_then(|m| data.pack.map(m))
                            .map_or_else(String::new, |m| text::tr(&data.pack, &m.name));
                        let level = s.party.iter().map(|(_, l)| *l).max().unwrap_or(0);
                        text::tf(
                            &data.pack,
                            "ui.slot.filled",
                            &[
                                ("slot", &n),
                                ("map", &map),
                                ("team", &s.party.len()),
                                ("level", &level),
                                ("day", &(s.clock.day() + 1)),
                                ("hour", &s.clock.hour()),
                                ("money", &s.money),
                            ],
                        )
                    }
                    Err(_) => text::tf(&data.pack, "ui.slot.damaged", &[("slot", &n)]),
                }
            };
            let label = if n == self.slot {
                format!("> {label}")
            } else {
                label
            };
            menu.push(MenuEntry {
                label,
                entry: Entry::Slot(n),
                enabled: true,
            });
        }
        let others_used =
            (1..=monforge_persistence::DEFAULT_SLOTS).any(|n| n != self.slot && slot_used(base, n));
        menu.push(MenuEntry {
            label: text::t(&data.pack, "ui.slot.copy"),
            entry: Entry::SlotCopyMenu,
            enabled: self.has_progress(),
        });
        menu.push(MenuEntry {
            label: text::t(&data.pack, "ui.slot.delete"),
            entry: Entry::SlotDeleteMenu,
            enabled: others_used,
        });
        menu.push(MenuEntry {
            label: text::t(&data.pack, "ui.back"),
            entry: Entry::Back,
            enabled: true,
        });
        self.set_menu(text::t(&data.pack, "ui.slot.prompt"), menu);
    }

    /// Progress worth saving exists (an empty game writes no save).
    fn has_progress(&self) -> bool {
        !self.party.is_empty() || self.world.is_some()
    }

    /// Copying and deleting save slots (concept §13). The active slot
    /// cannot be deleted; copying saves the active slot first.
    fn slot_action(&mut self, data: &GameData, base: &SavePath, entry: Entry) {
        let path = |n: u8| monforge_persistence::slot_path(&base.0, n);
        let others = (1..=monforge_persistence::DEFAULT_SLOTS).filter(|n| *n != self.slot);
        let yes_no = |yes: Entry, prompt: String| {
            let menu = vec![
                MenuEntry {
                    label: text::t(&data.pack, "ui.yes"),
                    entry: yes,
                    enabled: true,
                },
                MenuEntry {
                    label: text::t(&data.pack, "ui.no"),
                    entry: Entry::Slots,
                    enabled: true,
                },
            ];
            (prompt, menu)
        };
        match entry {
            Entry::SlotCopyMenu | Entry::SlotDeleteMenu => {
                let copy = entry == Entry::SlotCopyMenu;
                let mut menu: Vec<MenuEntry> = others
                    .map(|n| MenuEntry {
                        label: text::tf(&data.pack, "ui.slot.target", &[("slot", &n)]),
                        entry: if copy {
                            Entry::SlotCopy(n)
                        } else {
                            Entry::SlotDelete(n)
                        },
                        enabled: copy || slot_used(base, n),
                    })
                    .collect();
                menu.push(MenuEntry {
                    label: text::t(&data.pack, "ui.back"),
                    entry: Entry::Slots,
                    enabled: true,
                });
                let key = if copy {
                    "ui.slot.copy_to"
                } else {
                    "ui.slot.delete_which"
                };
                self.set_menu(text::t(&data.pack, key), menu);
            }
            Entry::SlotCopy(n) if slot_used(base, n) => {
                let (prompt, menu) = yes_no(
                    Entry::SlotCopyYes(n),
                    text::tf(&data.pack, "ui.slot.overwrite", &[("slot", &n)]),
                );
                self.set_menu(prompt, menu);
            }
            Entry::SlotDelete(n) => {
                let (prompt, menu) = yes_no(
                    Entry::SlotDeleteYes(n),
                    text::tf(&data.pack, "ui.slot.delete_confirm", &[("slot", &n)]),
                );
                self.set_menu(prompt, menu);
            }
            Entry::SlotCopy(n) | Entry::SlotCopyYes(n) if n != self.slot && self.has_progress() => {
                self.write_save(data, base);
                match monforge_persistence::copy(&self.save_file(base), &path(n)) {
                    Ok(()) => self.log.push(text::tf(
                        &data.pack,
                        "ui.slot.copied",
                        &[("from", &self.slot), ("slot", &n)],
                    )),
                    Err(e) => {
                        self.log
                            .push(text::tf(&data.pack, "ui.save_failed", &[("error", &e)]))
                    }
                }
                self.slot_menu(data, base);
            }
            Entry::SlotDeleteYes(n) if n != self.slot => {
                match monforge_persistence::delete(&path(n)) {
                    Ok(()) => {
                        self.log
                            .push(text::tf(&data.pack, "ui.slot.deleted", &[("slot", &n)]))
                    }
                    Err(e) => {
                        self.log
                            .push(text::tf(&data.pack, "ui.save_failed", &[("error", &e)]))
                    }
                }
                self.slot_menu(data, base);
            }
            _ => self.slot_menu(data, base),
        }
    }

    /// Makes `slot` the active slot: saves the current progress, then
    /// loads the slot or starts from an empty state.
    pub(crate) fn switch_slot(&mut self, data: &GameData, base: &SavePath, slot: u8) {
        if slot != self.slot {
            self.write_save(data, base);
            let seed = u64::from(self.rng.below(u32::MAX));
            let language = self.language.take();
            *self = Session::new(data, seed);
            self.language = language;
            self.slot = slot;
            let loaded = monforge_persistence::load(&self.save_file(base))
                .and_then(|s| monforge_persistence::apply_aliases(s, &data.pack.aliases));
            match loaded {
                Ok(save) => {
                    self.language_wanted = save.language.clone();
                    self.restore(data, save);
                    // Marks the slot as the most recently used one.
                    self.write_save(data, base);
                }
                Err(e) => info!("slot {slot} starts empty: {e}"),
            }
        }
        let running = self.battle.is_some();
        self.title_menu(data, running);
    }

    pub fn write_save(&mut self, data: &GameData, path: &SavePath) {
        self.steps_since_save = 0;
        if self.party.is_empty() && self.world.is_none() {
            return;
        }
        let file = self.save_file(path);
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match monforge_persistence::write(&file, &self.to_save(data)) {
            Ok(()) => info!("saved to {}", file.display()),
            Err(e) => {
                warn!("saving failed: {e}");
                self.log
                    .push(text::tf(&data.pack, "ui.save_failed", &[("error", &e)]));
            }
        }
    }

    /// Restores progress from a save file. Returns whether a battle was
    /// running when it was written.
    pub fn restore(&mut self, data: &GameData, save: SaveGame) -> bool {
        self.party = save.party;
        self.storage = Storage::from_saved(&data.profile, save.boxes, save.current_box)
            .with_names(save.box_names);
        self.bag = save.inventory;
        self.money = save.player.money;
        self.clock = save.player.clock;
        self.daycare = save.daycare;
        self.eggs = save.eggs;
        self.register = save.register;
        self.visited = save.visited;
        self.respawn = save.respawn;
        self.bag_order = save.bag_order;
        self.settings = save.settings;
        self.flags = save.flags;
        self.wins = save.variables.get("wins").copied().unwrap_or(0) as u32;
        self.captures = save.variables.get("captures").copied().unwrap_or(0) as u32;
        self.friendship_steps = save.variables.get("friendship_steps").copied().unwrap_or(0) as u32;
        self.vars = save
            .variables
            .iter()
            .filter_map(|(k, v)| Some((k.strip_prefix(SCRIPT_VAR_PREFIX)?.to_string(), *v)))
            .collect();
        self.rng = save.rng;
        self.battle = save.active_battle;
        self.origin = save.battle_origin;
        self.script = save.active_script;
        self.world = save.player.map.map(|map| WorldState {
            map,
            pos: Point::new(save.player.position.0, save.player.position.1),
            facing: save.player.facing,
            moved: Default::default(),
            surfing: save.player.surfing,
            cycling: save.player.cycling,
            strength: false,
            changed: Vec::new(),
            // Like strength, light is lost when the game is loaded.
            lit: false,
        });
        self.repel_steps = save.player.repel_steps;
        self.world_version += 1;
        // Older saves have no register: record what the player owns.
        self.update_register();
        let running = self.battle.is_some();
        self.title_menu(data, running);
        running
    }

    fn resume(&mut self, data: &GameData, path: &SavePath) {
        let Some(battle) = &self.battle else {
            if let Ok(save) = monforge_persistence::load(&self.save_file(path)) {
                self.restore(data, save);
            }
            return;
        };
        // Rebuild the field view from the restored battle state.
        self.field.clear();
        for pos in battle.positions() {
            let c = battle.combatant(pos);
            self.field.insert(
                pos,
                SlotView {
                    species: c.creature.species.clone(),
                    name: text::creature_name(&data.pack, &c.creature),
                    level: c.creature.level,
                    hp: c.hp(),
                    max_hp: c.max_hp(),
                    status: c.creature.status,
                    fainted: c.is_fainted(),
                },
            );
        }
        self.log.clear();
        self.log.push(text::tf(
            &data.pack,
            "ui.battle.resumed",
            &[("turn", &battle.turn)],
        ));
        self.pending.clear();
        self.screen = Screen::Battle;
        self.after_playback(data);
    }
}

/// Valid targets for a single-target move in a double battle: live
/// opponents first, then the ally. Empty for moves without a choice.
fn target_candidates(battle: &Battle, data: &GameData, pos: Position, slot: u8) -> Vec<Position> {
    let Some(mv) = battle
        .combatant(pos)
        .creature
        .moves
        .get(usize::from(slot))
        .and_then(|m| data.pack.move_def(&m.id))
    else {
        return Vec::new();
    };
    if mv.target != MoveTarget::Opponent {
        return Vec::new();
    }
    let mut out = battle.adjacent_opponents(pos);
    out.extend(
        battle
            .live_slots(0)
            .into_iter()
            .filter(|p| *p != pos && battle.adjacent(pos, *p)),
    );
    out
}

/// The battle action for using a bag item from the given creature's slot.
fn item_action(
    battle: &Battle,
    effect: Option<&UseEffect>,
    id: &ContentId,
    party_index: usize,
) -> Option<Action> {
    let party = match effect? {
        UseEffect::Ball { .. } | UseEffect::StatBoost { .. } | UseEffect::Focus => None,
        UseEffect::Evolve | UseEffect::Fish { .. } | UseEffect::Repel { .. } | UseEffect::Bike => {
            return None;
        }
        UseEffect::Revive { .. } => battle
            .side(0)
            .party
            .iter()
            .position(|c| c.is_fainted())
            .map(|i| i as u8),
        _ => Some(party_index as u8),
    };
    if matches!(effect?, UseEffect::Revive { .. }) && party.is_none() {
        return None;
    }
    Some(Action::UseItem {
        item: id.clone(),
        party,
    })
}

/// The bag after a battle: items handed to the battle are replaced by
/// what is left of them.
fn synced_bag(
    data: &GameData,
    bag: &BTreeMap<ContentId, u16>,
    battle: &Battle,
) -> BTreeMap<ContentId, u16> {
    let mut out = bag.clone();
    for (id, n) in out.iter_mut() {
        if data
            .pack
            .item(id)
            .is_some_and(|d| d.usable_in_battle && d.use_effect.is_some())
        {
            *n = battle
                .side(0)
                .bag
                .iter()
                .find(|(i, _)| i == id)
                .map_or(0, |(_, c)| *c);
        }
    }
    out.retain(|_, n| *n > 0);
    out
}

// --------------------------------------------------------------------
// Systems
// --------------------------------------------------------------------

pub(crate) fn handle_commands(
    mut commands: MessageReader<Command>,
    mut session: ResMut<Session>,
    mut data: ResMut<GameData>,
    path: Res<SavePath>,
    mut playback: ResMut<Playback>,
) {
    for cmd in commands.read() {
        if *cmd == Command::Skip {
            playback.elapsed_ms = playback.interval_ms;
        }
        session.handle(&data, cmd, &path);
        if std::mem::take(&mut session.language_requested) {
            data.next_language();
        }
        if let Some(language) = session.language_wanted.take()
            && data.languages.contains(&language)
        {
            data.pack.set_language(&language);
            let running = session.battle.is_some();
            session.title_menu(&data, running);
        }
    }
    // A language switch relabels the title menu.
    let label = data.language().map(str::to_string);
    if session.language != label {
        session.language = label;
        if session.screen == Screen::Title {
            let resume = session.menu.iter().any(|e| e.entry == Entry::Resume);
            session.title_menu(&data, resume);
        }
    }
}

pub(crate) fn play_events(
    time: Res<Time>,
    mut playback: ResMut<Playback>,
    mut session: ResMut<Session>,
    data: Res<GameData>,
    mut presented: MessageWriter<Presented>,
) {
    if session.queue.is_empty() {
        return;
    }
    if playback.interval_ms == 0 {
        while let Some(e) = session.present_next(&data) {
            presented.write(Presented(e));
        }
        return;
    }
    playback.elapsed_ms = playback
        .elapsed_ms
        .saturating_add(time.delta().as_millis() as u32);
    if playback.elapsed_ms >= playback.interval_ms {
        playback.elapsed_ms = 0;
        // Events without text are presented immediately with the next one.
        while let Some(e) = session.present_next(&data) {
            let visible = text::describe(&e, &session.field, &data.pack).is_some();
            presented.write(Presented(e));
            if visible {
                break;
            }
        }
    }
}

/// Autosaves once a turn has been fully presented.
pub(crate) fn autosave(mut session: ResMut<Session>, data: Res<GameData>, path: Res<SavePath>) {
    if session.save_on_idle && session.is_idle() {
        session.save_on_idle = false;
        session.write_save(&data, &path);
    }
}

/// Saves when the OS is about to suspend the app (mobile background,
/// concept §7.4) and on exit.
pub(crate) fn lifecycle(
    mut lifecycle: MessageReader<AppLifecycle>,
    mut exit: MessageReader<AppExit>,
    mut session: ResMut<Session>,
    data: Res<GameData>,
    path: Res<SavePath>,
) {
    let suspend = lifecycle
        .read()
        .any(|e| matches!(e, AppLifecycle::WillSuspend | AppLifecycle::Suspended));
    if suspend || exit.read().next().is_some() {
        // Present everything that is queued so the saved state is final.
        while session.present_next(&data).is_some() {}
        session.write_save(&data, &path);
    }
}

/// Loads an existing save at startup.
pub(crate) fn load_save(
    mut session: ResMut<Session>,
    mut data: ResMut<GameData>,
    path: Res<SavePath>,
) {
    // The most recently written slot becomes the active one.
    let latest = (1..=monforge_persistence::DEFAULT_SLOTS)
        .filter_map(|n| {
            let modified = std::fs::metadata(monforge_persistence::slot_path(&path.0, n))
                .and_then(|m| m.modified())
                .ok()?;
            Some((modified, n))
        })
        .max();
    if let Some((_, n)) = latest {
        session.slot = n;
    }
    let loaded = monforge_persistence::load(&session.save_file(&path))
        .and_then(|save| monforge_persistence::apply_aliases(save, &data.pack.aliases));
    match loaded {
        Ok(save) => {
            // The saved language choice applies before any text is built.
            if let Some(language) = &save.language
                && data.languages.contains(language)
            {
                data.pack.set_language(language);
            }
            let running = session.restore(&data, save);
            info!("save loaded (battle running: {running})");
        }
        Err(e) => info!("no save loaded: {e}"),
    }
}

/// Skips the title screen: continues a loaded adventure or starts a new one.
pub(crate) fn autostart(mut session: ResMut<Session>, data: Res<GameData>) {
    if session.screen != Screen::Title {
        return;
    }
    if session.world.is_some() {
        session.enter_overworld(&data);
        info!("autostart: adventure continued");
    } else {
        session.new_adventure(&data);
        info!("autostart: new adventure");
    }
}

/// Save-file prefix of script variables (beside runtime counters).
const SCRIPT_VAR_PREFIX: &str = "script.";

/// Advances the in-game clock while an adventure runs.
pub(crate) fn tick_clock(
    mut session: ResMut<Session>,
    data: Res<GameData>,
    time: Res<Time<Real>>,
    mut carry: Local<f32>,
) {
    if session.world.is_none() {
        return;
    }
    let rate = data.start.as_ref().map_or(60, |w| w.clock_rate);
    *carry += time.delta_secs() * 1000.0;
    let whole = carry.floor();
    if whole >= 1.0 {
        *carry -= whole;
        // Bypass change detection: the clock alone does not redraw the UI.
        session
            .bypass_change_detection()
            .clock
            .advance(whole as u64, rate);
    }
}

/// Counts down a script `wait` and continues the script afterwards.
/// Without playback delay (tests, headless) waits end immediately.
pub(crate) fn tick_script_wait(
    mut session: ResMut<Session>,
    data: Res<GameData>,
    playback: Res<Playback>,
    time: Res<Time<Real>>,
) {
    if session.script_wait_ms == 0 {
        return;
    }
    let left = if playback.interval_ms == 0 {
        0
    } else {
        let elapsed = u32::try_from(time.delta().as_millis()).unwrap_or(u32::MAX);
        session.script_wait_ms.saturating_sub(elapsed)
    };
    if left > 0 {
        session.bypass_change_detection().script_wait_ms = left;
        return;
    }
    session.script_wait_ms = 0;
    session.run_script(&data);
}

/// Owned inputs of an [`EvolutionContext`] (see [`EvolutionInputs::context`]).
pub(crate) struct EvolutionInputs {
    location: Option<String>,
    raining: bool,
    upside_down: bool,
    time: Option<TimeOfDay>,
    party: Vec<(ContentId, Vec<Type>)>,
}

impl EvolutionInputs {
    pub(crate) fn context(&self) -> EvolutionContext<'_> {
        EvolutionContext {
            time: self.time,
            location: self.location.as_deref(),
            party: self.party.clone(),
            traded_for: None,
            raining: self.raining,
            upside_down: self.upside_down,
        }
    }
}

impl Session {
    /// World context for evolution checks of party member `index`.
    pub(crate) fn evolution_inputs(&self, data: &GameData, index: usize) -> EvolutionInputs {
        EvolutionInputs {
            location: self.world.as_ref().map(|w| w.map.to_string()),
            raining: self
                .world
                .as_ref()
                .and_then(|w| data.pack.map(&w.map))
                .is_some_and(|m| m.weather == Some(monforge_domain::Weather::Rain)),
            upside_down: self.device_upside_down,
            time: self.world.as_ref().map(|_| self.clock.time_of_day()),
            party: self
                .party
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != index)
                .map(|(_, c)| {
                    let types = data.pack.species(&c.species).map(|d| d.types.clone());
                    (c.species.clone(), types.unwrap_or_default())
                })
                .collect(),
        }
    }

    /// Evolves party member `index` if a method for `trigger` applies.
    pub(crate) fn try_evolve(&mut self, data: &GameData, index: usize, trigger: &EvolutionTrigger) {
        let inputs = self.evolution_inputs(data, index);
        let Some(c) = self.party.get_mut(index) else {
            return;
        };
        let ctx = inputs.context();
        let Some(method) = evolution::find_evolution(&data.profile, &data.pack, c, trigger, &ctx)
        else {
            return;
        };
        let before = text::creature_name(&data.pack, c);
        if !evolution::apply_evolution(&data.profile, &data.pack, c, &method) {
            return;
        }
        let after = text::creature_name(&data.pack, c);
        self.log.push(text::tf(
            &data.pack,
            "ui.result.evolved",
            &[("before", &before), ("after", &after)],
        ));
        if let Some(spawn) = &method.spawn {
            self.spawn_from_evolution(data, index, spawn);
        }
    }

    /// Adds the extra creature of an evolution when the party has room and
    /// the bag holds the required item (concept §8.8).
    pub(crate) fn spawn_from_evolution(
        &mut self,
        data: &GameData,
        index: usize,
        spawn: &monforge_domain::EvolutionSpawn,
    ) {
        if self.party.len() + self.eggs.len() >= monforge_inventory::MAX_PARTY {
            return;
        }
        if let Some(item) = &spawn.consumes_item
            && self.bag.get(item).copied().unwrap_or(0) == 0
        {
            return;
        }
        let Some(parent) = self.party.get(index) else {
            return;
        };
        let Ok(c) =
            evolution::spawn_creature(&data.profile, &data.pack, parent, spawn, &mut self.rng)
        else {
            return;
        };
        if let Some(item) = &spawn.consumes_item {
            monforge_inventory::remove(&mut self.bag, item, 1);
        }
        let name = text::creature_name(&data.pack, &c);
        self.log.push(text::tf(
            &data.pack,
            "ui.result.spawned",
            &[("name", &name)],
        ));
        self.party.push(c);
    }
}

/// Whether save slot `n` holds a save (or its backup).
fn slot_used(base: &SavePath, n: u8) -> bool {
    let path = monforge_persistence::slot_path(&base.0, n);
    path.exists() || monforge_persistence::backup_path(&path).exists()
}
