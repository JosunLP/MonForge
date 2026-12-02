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
use monforge_rules::evolution::{apply_evolution, creature_stats, find_evolution};
use std::collections::BTreeMap;

/// Item counts as stored in save data.
pub type Bag = BTreeMap<ContentId, u16>;

/// Largest stack of a single item.
pub const MAX_STACK: u16 = 999;
/// Party size limit.
pub const MAX_PARTY: usize = 6;
/// Creatures per storage box.
pub const BOX_SIZE: usize = 30;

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
            UseOutcome::Evolved { into: method.into }
        }
        Some(UseEffect::Ball { .. } | UseEffect::StatBoost { .. }) | None => {
            return Err(UseError::NotUsable(item.clone()));
        }
    };
    remove(bag, item, 1);
    Ok(outcome)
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

/// Moves a party member into a box.
pub fn deposit(
    party: &mut Vec<Creature>,
    storage: &mut Vec<Creature>,
    index: usize,
) -> Result<(), PartyError> {
    if index >= party.len() {
        return Err(PartyError::NoSuchMember(index));
    }
    if storage.len() >= BOX_SIZE {
        return Err(PartyError::BoxFull);
    }
    let healthy_left = party
        .iter()
        .enumerate()
        .any(|(i, o)| i != index && !o.is_fainted());
    if !healthy_left {
        return Err(PartyError::LastHealthy);
    }
    storage.push(party.remove(index));
    Ok(())
}

/// Moves a boxed creature into the party.
pub fn withdraw(
    party: &mut Vec<Creature>,
    storage: &mut Vec<Creature>,
    index: usize,
) -> Result<(), PartyError> {
    if index >= storage.len() {
        return Err(PartyError::NoSuchBoxed(index));
    }
    if party.len() >= MAX_PARTY {
        return Err(PartyError::PartyFull);
    }
    party.push(storage.remove(index));
    Ok(())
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
