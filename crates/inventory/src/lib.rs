//! # MonForge Inventory
//!
//! Bag handling, item use outside of battle and party/box management
//! (concept §8.12). Pure functions over save data, so editor, runtime
//! and server validate the same way.

use monforge_domain::{
    ContentId, Creature, Dex, EvolutionTrigger, ItemCategory, NonVolatileStatus, UseEffect,
};
use monforge_rules::RuleProfile;
pub use monforge_rules::evolution::EvolutionContext;
use monforge_rules::evolution::{apply_evolution, creature_stats, find_evolution, gain_friendship};
use std::collections::BTreeMap;

/// Item counts as stored in save data.
pub type Bag = BTreeMap<ContentId, u16>;

/// Largest stack of a single item.
pub const MAX_STACK: u16 = 999;
/// Party size limit.
pub const MAX_PARTY: usize = 6;
/// Creatures per storage box from generation 3 on.
pub const BOX_SIZE: usize = 30;

/// Number of boxes and creatures per box of an edition: 12×20 (gen 1),
/// 14×20 (gen 2), 14×30 (gen 3), 18×30 (gen 4), 24×30 (gen 5),
/// 31×30 (gen 6).
pub fn box_layout(profile: &RuleProfile) -> (usize, usize) {
    match profile.gen_no() {
        ..=1 => (12, 20),
        2 => (14, 20),
        3 => (14, BOX_SIZE),
        4 => (18, BOX_SIZE),
        5 => (24, BOX_SIZE),
        _ => (31, BOX_SIZE),
    }
}

/// Storage system: several boxes, one of them selected.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Storage {
    pub boxes: Vec<Vec<Creature>>,
    /// The box deposits go to and the storage menu shows.
    pub current: usize,
    /// Capacity of each box.
    pub box_size: usize,
    /// Player-chosen box names; empty means the default name.
    pub names: Vec<String>,
}

impl Storage {
    /// Empty boxes in the edition's layout.
    pub fn new(profile: &RuleProfile) -> Self {
        let (count, size) = box_layout(profile);
        Self {
            boxes: vec![Vec::new(); count],
            current: 0,
            box_size: size,
            names: vec![String::new(); count],
        }
    }

    /// Restores saved boxes, padding to the edition's layout. Boxes from
    /// a save are kept even if they exceed it.
    pub fn from_saved(
        profile: &RuleProfile,
        mut boxes: Vec<Vec<Creature>>,
        current: usize,
    ) -> Self {
        let (count, size) = box_layout(profile);
        if boxes.len() < count {
            boxes.resize(count, Vec::new());
        }
        Self {
            current: current.min(boxes.len() - 1),
            names: vec![String::new(); boxes.len()],
            boxes,
            box_size: size,
        }
    }

    /// Applies saved box names (extra names are dropped, missing ones stay
    /// empty).
    pub fn with_names(mut self, mut names: Vec<String>) -> Self {
        names.resize(self.boxes.len(), String::new());
        self.names = names;
        self
    }

    /// The player's name for box `index`, if it has one.
    pub fn name(&self, index: usize) -> Option<&str> {
        self.names
            .get(index)
            .map(String::as_str)
            .filter(|n| !n.is_empty())
    }

    /// Renames box `index` (trimmed, at most `max_len` characters; an empty
    /// name restores the default). Returns whether the box exists.
    pub fn rename(&mut self, index: usize, name: &str, max_len: usize) -> bool {
        let Some(slot) = self.names.get_mut(index) else {
            return false;
        };
        *slot = name.trim().chars().take(max_len).collect();
        true
    }

    /// All stored creatures.
    pub fn len(&self) -> usize {
        self.boxes.iter().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn current_box(&self) -> &[Creature] {
        self.boxes.get(self.current).map_or(&[], Vec::as_slice)
    }

    /// Selects the next (`+1`) or previous (`-1`) box, wrapping around.
    pub fn cycle(&mut self, delta: isize) {
        let n = self.boxes.len().max(1) as isize;
        self.current = (self.current as isize + delta).rem_euclid(n) as usize;
    }

    /// Puts a creature into the first box with room, starting at the
    /// current one (e.g. a catch with a full party). Returns the box.
    pub fn store(&mut self, c: Creature) -> Result<usize, PartyError> {
        let n = self.boxes.len();
        let target = (0..n)
            .map(|i| (self.current + i) % n)
            .find(|&b| self.boxes[b].len() < self.box_size)
            .ok_or(PartyError::BoxFull)?;
        self.boxes[target].push(c);
        Ok(target)
    }
}

/// Pockets in display order.
pub const POCKETS: [ItemCategory; 7] = [
    ItemCategory::Medicine,
    ItemCategory::Ball,
    ItemCategory::Battle,
    ItemCategory::Berry,
    ItemCategory::Held,
    ItemCategory::Key,
    ItemCategory::Other,
];

/// Adds items; returns how many fit (stacks are capped at [`MAX_STACK`]).
pub fn add(bag: &mut Bag, item: &ContentId, n: u16) -> u16 {
    let entry = bag.entry(item.clone()).or_default();
    let added = n.min(MAX_STACK - *entry);
    *entry += added;
    if *entry == 0 {
        bag.remove(item);
    }
    added
}

/// Removes `n` items if available.
pub fn remove(bag: &mut Bag, item: &ContentId, n: u16) -> bool {
    match bag.get_mut(item) {
        Some(c) if *c >= n => {
            *c -= n;
            if *c == 0 {
                bag.remove(item);
            }
            true
        }
        _ => false,
    }
}

/// Items of one pocket, in id order. Unknown items land in `Other`.
pub fn pocket(bag: &Bag, dex: &dyn Dex, category: ItemCategory) -> Vec<(ContentId, u16)> {
    bag.iter()
        .filter(|(id, _)| dex.item(id).map_or(ItemCategory::Other, |d| d.category) == category)
        .map(|(id, n)| (id.clone(), *n))
        .collect()
}

/// Items of one pocket in the player's order (concept §8.12): items named
/// in `order` come first, in that order; the rest follow in id order.
pub fn pocket_in_order(
    bag: &Bag,
    dex: &dyn Dex,
    category: ItemCategory,
    order: &[ContentId],
) -> Vec<(ContentId, u16)> {
    let mut items = pocket(bag, dex, category);
    items.sort_by_key(|(id, _)| order.iter().position(|o| o == id).unwrap_or(usize::MAX));
    items
}

/// Stores the given pocket sequence in `order`, keeping other pockets.
fn store_pocket(order: &mut Vec<ContentId>, items: &[(ContentId, u16)]) {
    order.retain(|o| !items.iter().any(|(id, _)| id == o));
    order.extend(items.iter().map(|(id, _)| id.clone()));
}

/// Moves `item` one place up within its pocket (wrapping to the end).
/// Returns false if the item is not in the bag. Items can be rearranged
/// in every generation.
pub fn move_up(bag: &Bag, dex: &dyn Dex, order: &mut Vec<ContentId>, item: &ContentId) -> bool {
    if !bag.contains_key(item) {
        return false;
    }
    let category = dex.item(item).map_or(ItemCategory::Other, |d| d.category);
    let mut items = pocket_in_order(bag, dex, category, order);
    let Some(i) = items.iter().position(|(id, _)| id == item) else {
        return false;
    };
    if i == 0 {
        let first = items.remove(0);
        items.push(first);
    } else {
        items.swap(i - 1, i);
    }
    store_pocket(order, &items);
    true
}

/// Sorts every pocket by the localised item name (ties by id).
pub fn sort_by_name(bag: &Bag, dex: &dyn Dex, order: &mut Vec<ContentId>) {
    for category in POCKETS {
        let mut items = pocket(bag, dex, category);
        items.sort_by_cached_key(|(id, _)| {
            let name = dex.item(id).map_or_else(
                || id.to_string(),
                |d| dex.text(&d.name).unwrap_or(&d.name).to_lowercase(),
            );
            (name, id.clone())
        });
        store_pocket(order, &items);
    }
    // Forget items that are no longer in the bag.
    order.retain(|o| bag.contains_key(o));
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UseError {
    #[error("unknown item `{0}`")]
    UnknownItem(ContentId),
    #[error("item `{0}` is not in the bag")]
    NotInBag(ContentId),
    #[error("item `{0}` cannot be used here")]
    NotUsable(ContentId),
    #[error("it would have no effect")]
    NoEffect,
    #[error("the creature cannot learn this move")]
    CannotLearn,
    #[error("the creature already knows four moves")]
    MovesFull,
}

/// What an item did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UseOutcome {
    Healed {
        amount: u16,
    },
    Cured {
        status: NonVolatileStatus,
    },
    Revived {
        hp: u16,
    },
    PpRestored,
    /// The creature evolved into this species.
    Evolved {
        into: ContentId,
        /// Extra creature of the method (shed-like); the caller adds it.
        spawn: Option<monforge_domain::EvolutionSpawn>,
    },
    /// A move-teaching item taught a move, maybe replacing another.
    Learned {
        r#move: ContentId,
        forgot: Option<ContentId>,
    },
    /// Only the friendship changed (treats).
    Friendship {
        before: u8,
        after: u8,
    },
}

/// Uses a bag item on a party member outside of battle. The item is only
/// consumed if it has an effect.
pub fn use_on(
    profile: &RuleProfile,
    dex: &dyn Dex,
    bag: &mut Bag,
    item: &ContentId,
    target: &mut Creature,
) -> Result<UseOutcome, UseError> {
    use_on_in(
        profile,
        dex,
        bag,
        item,
        target,
        &EvolutionContext::default(),
    )
}

/// Like [`use_on`], with the world context for evolution items (time of
/// day, location, party).
pub fn use_on_in(
    profile: &RuleProfile,
    dex: &dyn Dex,
    bag: &mut Bag,
    item: &ContentId,
    target: &mut Creature,
    ctx: &EvolutionContext<'_>,
) -> Result<UseOutcome, UseError> {
    let def = dex
        .item(item)
        .ok_or_else(|| UseError::UnknownItem(item.clone()))?;
    if bag.get(item).copied().unwrap_or(0) == 0 {
        return Err(UseError::NotInBag(item.clone()));
    }
    let max_hp = creature_stats(profile, dex, target).map_or(target.current_hp, |s| s.hp);
    let outcome = match &def.use_effect {
        Some(UseEffect::HealHp { amount }) => {
            if target.is_fainted() || target.current_hp >= max_hp {
                return Err(UseError::NoEffect);
            }
            let missing = max_hp - target.current_hp;
            let heal = amount.map_or(missing, |a| a.min(missing));
            target.current_hp += heal;
            UseOutcome::Healed { amount: heal }
        }
        Some(UseEffect::CureStatus { status }) => match target.status {
            Some(s) if !target.is_fainted() && status.is_none_or(|w| w == s) => {
                target.status = None;
                UseOutcome::Cured { status: s }
            }
            _ => return Err(UseError::NoEffect),
        },
        Some(UseEffect::Revive { denominator }) => {
            if !target.is_fainted() {
                return Err(UseError::NoEffect);
            }
            target.current_hp = (max_hp / u16::from((*denominator).max(1))).max(1);
            target.status = None;
            UseOutcome::Revived {
                hp: target.current_hp,
            }
        }
        Some(UseEffect::RestorePp { amount }) => {
            if target.moves.iter().all(|m| m.pp >= m.max_pp) {
                return Err(UseError::NoEffect);
            }
            for m in &mut target.moves {
                m.pp = m.pp.saturating_add(*amount).min(m.max_pp);
            }
            UseOutcome::PpRestored
        }
        Some(UseEffect::Evolve) => {
            let trigger = EvolutionTrigger::UseItem { item: item.clone() };
            let method =
                find_evolution(profile, dex, target, &trigger, ctx).ok_or(UseError::NoEffect)?;
            if !apply_evolution(profile, dex, target, &method) {
                return Err(UseError::NoEffect);
            }
            UseOutcome::Evolved {
                into: method.into,
                spawn: method.spawn,
            }
        }
        Some(UseEffect::TeachMove { .. }) => {
            return teach_move(profile, dex, bag, item, target, None);
        }
        Some(UseEffect::Treat) => {
            let mut probe = target.clone();
            gain_friendship(profile, dex, &mut probe, def.friendship);
            if probe.friendship == target.friendship {
                return Err(UseError::NoEffect);
            }
            UseOutcome::Friendship {
                before: target.friendship,
                after: probe.friendship,
            }
        }
        Some(
            UseEffect::Ball { .. }
            | UseEffect::StatBoost { .. }
            | UseEffect::Focus
            | UseEffect::Fish { .. }
            | UseEffect::Repel { .. }
            | UseEffect::Bike,
        )
        | None => {
            return Err(UseError::NotUsable(item.clone()));
        }
    };
    // Side effect on friendship (vitamins, bitter medicine).
    gain_friendship(profile, dex, target, def.friendship);
    remove(bag, item, 1);
    Ok(outcome)
}

/// Uses a move-teaching item: the species must list the move in its
/// `machine_moves`. With four known moves, `forget` names the slot to
/// replace (otherwise [`UseError::MovesFull`]). The item is used up in
/// Gen 1–4 unless it is reusable (concept §8.12).
pub fn teach_move(
    profile: &RuleProfile,
    dex: &dyn Dex,
    bag: &mut Bag,
    item: &ContentId,
    target: &mut Creature,
    forget: Option<usize>,
) -> Result<UseOutcome, UseError> {
    let def = dex
        .item(item)
        .ok_or_else(|| UseError::UnknownItem(item.clone()))?;
    if bag.get(item).copied().unwrap_or(0) == 0 {
        return Err(UseError::NotInBag(item.clone()));
    }
    let Some(UseEffect::TeachMove { r#move, reusable }) = &def.use_effect else {
        return Err(UseError::NotUsable(item.clone()));
    };
    let learnable = dex
        .species(&target.species)
        .is_some_and(|s| s.machine_moves.contains(r#move));
    if !learnable {
        return Err(UseError::CannotLearn);
    }
    let forgot = learn_move(dex, target, r#move, forget)?;
    if !reusable && !profile.machines_reusable() {
        remove(bag, item, 1);
    }
    Ok(UseOutcome::Learned {
        r#move: r#move.clone(),
        forgot,
    })
}

/// Teaches `target` a move, whatever the source (item, tutor, reminder).
/// With four known moves, `forget` names the slot to replace (otherwise
/// [`UseError::MovesFull`]); the new move starts with full PP. Returns the
/// forgotten move. A move already known is [`UseError::NoEffect`].
pub fn learn_move(
    dex: &dyn Dex,
    target: &mut Creature,
    r#move: &ContentId,
    forget: Option<usize>,
) -> Result<Option<ContentId>, UseError> {
    let move_def = dex
        .move_def(r#move)
        .ok_or_else(|| UseError::UnknownItem(r#move.clone()))?;
    if target.moves.iter().any(|m| &m.id == r#move) {
        return Err(UseError::NoEffect);
    }
    let slot = monforge_domain::MoveSlot {
        id: r#move.clone(),
        pp: move_def.pp,
        max_pp: move_def.pp,
    };
    if target.moves.len() < 4 {
        target.moves.push(slot);
        return Ok(None);
    }
    let i = forget
        .filter(|i| *i < target.moves.len())
        .ok_or(UseError::MovesFull)?;
    Ok(Some(std::mem::replace(&mut target.moves[i], slot).id))
}

/// The moves of `offered` a move tutor can teach `target`: those its
/// species lists in `tutor_moves` and it does not know yet, in offer order
/// (concept §8.3).
pub fn tutor_moves(dex: &dyn Dex, target: &Creature, offered: &[ContentId]) -> Vec<ContentId> {
    let Some(species) = dex.species(&target.species) else {
        return Vec::new();
    };
    offered
        .iter()
        .filter(|m| species.tutor_moves.contains(m))
        .filter(|m| !target.moves.iter().any(|k| &k.id == *m))
        .cloned()
        .collect()
}

/// The level-up moves `target` could have learned by now but does not
/// know: the move reminder's offer, in learnset order without duplicates
/// (concept §8.3).
pub fn remindable_moves(dex: &dyn Dex, target: &Creature) -> Vec<ContentId> {
    let Some(species) = dex.species(&target.species) else {
        return Vec::new();
    };
    let mut out: Vec<ContentId> = Vec::new();
    for (level, m) in &species.learnset {
        if *level <= target.level && !target.moves.iter().any(|k| &k.id == m) && !out.contains(m) {
            out.push(m.clone());
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PartyError {
    #[error("party slot {0} does not exist")]
    NoSuchMember(usize),
    #[error("box slot {0} does not exist")]
    NoSuchBoxed(usize),
    #[error("the party is full")]
    PartyFull,
    #[error("the box is full")]
    BoxFull,
    #[error("at least one creature able to battle must stay in the party")]
    LastHealthy,
    #[error("the bag has no room for the held item")]
    BagFull,
}

/// Swaps two party members (e.g. to change the lead).
pub fn swap(party: &mut [Creature], a: usize, b: usize) -> Result<(), PartyError> {
    for i in [a, b] {
        if i >= party.len() {
            return Err(PartyError::NoSuchMember(i));
        }
    }
    party.swap(a, b);
    Ok(())
}

/// Moves a party member into the current box.
pub fn deposit(
    party: &mut Vec<Creature>,
    storage: &mut Storage,
    index: usize,
) -> Result<(), PartyError> {
    if index >= party.len() {
        return Err(PartyError::NoSuchMember(index));
    }
    if storage.current_box().len() >= storage.box_size {
        return Err(PartyError::BoxFull);
    }
    let healthy_left = party
        .iter()
        .enumerate()
        .any(|(i, o)| i != index && !o.is_fainted());
    if !healthy_left {
        return Err(PartyError::LastHealthy);
    }
    let c = party.remove(index);
    let current = storage.current;
    storage.boxes[current].push(c);
    Ok(())
}

/// Releases a creature of the current box for good (concept §8.12). Its
/// held item goes back into the bag first; the release fails if the bag
/// has no room for it. Returns the released creature.
pub fn release(bag: &mut Bag, storage: &mut Storage, index: usize) -> Result<Creature, PartyError> {
    if index >= storage.current_box().len() {
        return Err(PartyError::NoSuchBoxed(index));
    }
    let current = storage.current;
    if let Some(item) = &storage.boxes[current][index].held_item {
        if bag.get(item).copied().unwrap_or(0) >= MAX_STACK {
            return Err(PartyError::BagFull);
        }
        add(bag, item, 1);
    }
    let mut c = storage.boxes[current].remove(index);
    c.held_item = None;
    Ok(c)
}

/// Moves a creature of the current box into the party.
pub fn withdraw(
    party: &mut Vec<Creature>,
    storage: &mut Storage,
    index: usize,
) -> Result<(), PartyError> {
    if index >= storage.current_box().len() {
        return Err(PartyError::NoSuchBoxed(index));
    }
    if party.len() >= MAX_PARTY {
        return Err(PartyError::PartyFull);
    }
    let current = storage.current;
    party.push(storage.boxes[current].remove(index));
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HoldError {
    #[error("this rule profile has no held items")]
    NotAvailable,
    #[error("item `{0}` is not in the bag")]
    NotInBag(ContentId),
    #[error("item `{0}` cannot be held")]
    CannotHold(ContentId),
    #[error("nothing is held")]
    NothingHeld,
    #[error("the bag has no room for the item")]
    BagFull,
}

/// Gives a bag item to a creature to hold (generation 2+). A previously
/// held item goes back into the bag; returns it.
pub fn give_item(
    profile: &RuleProfile,
    dex: &dyn Dex,
    bag: &mut Bag,
    c: &mut Creature,
    item: &ContentId,
) -> Result<Option<ContentId>, HoldError> {
    if !profile.has_held_items() {
        return Err(HoldError::NotAvailable);
    }
    let def = dex
        .item(item)
        .ok_or_else(|| HoldError::NotInBag(item.clone()))?;
    if def.category == ItemCategory::Key {
        return Err(HoldError::CannotHold(item.clone()));
    }
    if let Some(old) = &c.held_item
        && bag.get(old).copied().unwrap_or(0) >= MAX_STACK
        && old != item
    {
        return Err(HoldError::BagFull);
    }
    if !remove(bag, item, 1) {
        return Err(HoldError::NotInBag(item.clone()));
    }
    let previous = c.held_item.replace(item.clone());
    if let Some(old) = &previous {
        add(bag, old, 1);
    }
    Ok(previous)
}

/// Takes the held item back into the bag.
pub fn take_item(bag: &mut Bag, c: &mut Creature) -> Result<ContentId, HoldError> {
    let item = c.held_item.clone().ok_or(HoldError::NothingHeld)?;
    if add(bag, &item, 1) == 0 {
        return Err(HoldError::BagFull);
    }
    c.held_item = None;
    Ok(item)
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ShopError {
    #[error("unknown item `{0}`")]
    UnknownItem(ContentId),
    #[error("item `{0}` cannot be traded")]
    NotTradable(ContentId),
    #[error("not enough money")]
    NotEnoughMoney,
    #[error("no room for that many in the bag")]
    BagFull,
    #[error("not enough items to sell")]
    NotInBag,
    #[error("the amount must be at least one")]
    ZeroAmount,
}

/// Why an item cannot be thrown away.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TossError {
    #[error("unknown item `{0}`")]
    UnknownItem(ContentId),
    #[error("key item `{0}` cannot be thrown away")]
    KeyItem(ContentId),
    #[error("not enough items")]
    NotInBag,
    #[error("the amount must be at least one")]
    ZeroAmount,
}

/// Whether an item can be thrown away: everything but key items.
pub fn tossable(dex: &dyn Dex, item: &ContentId) -> bool {
    dex.item(item)
        .is_some_and(|d| d.category != ItemCategory::Key)
}

/// Throws `n` items away (concept §8.12).
pub fn toss(bag: &mut Bag, dex: &dyn Dex, item: &ContentId, n: u16) -> Result<(), TossError> {
    let Some(def) = dex.item(item) else {
        return Err(TossError::UnknownItem(item.clone()));
    };
    if def.category == ItemCategory::Key {
        return Err(TossError::KeyItem(item.clone()));
    }
    if n == 0 {
        return Err(TossError::ZeroAmount);
    }
    if !remove(bag, item, n) {
        return Err(TossError::NotInBag);
    }
    Ok(())
}

/// Whether an item can be bought or sold at all: key items and items
/// without a price cannot.
pub fn tradable(dex: &dyn Dex, item: &ContentId) -> bool {
    dex.item(item)
        .is_some_and(|d| d.price > 0 && d.category != ItemCategory::Key)
}

/// Sale price: half the buying price, rounded down (all generations).
pub fn sell_price(dex: &dyn Dex, item: &ContentId) -> u32 {
    dex.item(item).map_or(0, |d| d.price / 2)
}

/// Buys `n` items. Returns the total cost.
pub fn buy(
    bag: &mut Bag,
    money: &mut u32,
    dex: &dyn Dex,
    item: &ContentId,
    n: u16,
) -> Result<u32, ShopError> {
    let def = dex
        .item(item)
        .ok_or_else(|| ShopError::UnknownItem(item.clone()))?;
    if n == 0 {
        return Err(ShopError::ZeroAmount);
    }
    if !tradable(dex, item) {
        return Err(ShopError::NotTradable(item.clone()));
    }
    let cost = def
        .price
        .checked_mul(u32::from(n))
        .ok_or(ShopError::NotEnoughMoney)?;
    if cost > *money {
        return Err(ShopError::NotEnoughMoney);
    }
    if bag.get(item).copied().unwrap_or(0) + n > MAX_STACK {
        return Err(ShopError::BagFull);
    }
    *money -= cost;
    add(bag, item, n);
    Ok(cost)
}

/// Sells `n` items. Returns the money earned.
pub fn sell(
    bag: &mut Bag,
    money: &mut u32,
    dex: &dyn Dex,
    item: &ContentId,
    n: u16,
) -> Result<u32, ShopError> {
    if dex.item(item).is_none() {
        return Err(ShopError::UnknownItem(item.clone()));
    }
    if n == 0 {
        return Err(ShopError::ZeroAmount);
    }
    if !tradable(dex, item) {
        return Err(ShopError::NotTradable(item.clone()));
    }
    if !remove(bag, item, n) {
        return Err(ShopError::NotInBag);
    }
    let earned = sell_price(dex, item) * u32::from(n);
    *money = money.saturating_add(earned);
    Ok(earned)
}

#[cfg(test)]
mod tests;
