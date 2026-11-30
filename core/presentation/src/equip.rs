//! Which of an item's requirement lines the character does not meet, and where the item goes.
//!
//! The examine window and the item tooltips both draw an unmet line in the lowered-stat red and
//! open with [`CANNOT_EQUIP`] when the server would refuse to wield the item, or [`CANNOT_ACTIVATE`]
//! when it can be worn but its magic will not work. The rules follow the
//! server's wield check: buffed skill, attribute and vital for the plain requirements, base for
//! the raw ones, the retired weapon skills read as their replacements.

use pyreal_client_contract::view::{AppraisalView, WielderSkill, WielderView};
use pyreal_client_contract::WieldRequirementView;
use pyreal_rules::slots::loc;

/// The line under the rule of an item the character cannot equip.
pub const CANNOT_EQUIP: &str = "This item cannot be equipped.";

/// The line under the rule of an item the character can wear but whose magic will not work.
pub const CANNOT_ACTIVATE: &str = "This item cannot be activated.";

/// The blocker line of armour or clothing the character's heritage cannot wear.
pub const HERITAGE_CANNOT_WEAR: &str =
    "Your heritage can only wear armor and clothing made for it.";

/// Arcane Lore, the skill an item's difficulty is measured against.
const ARCANE_LORE: u32 = 14;
/// The retired melee skills (Axe, Dagger, Mace, Spear, Staff, Sword, Unarmed Combat).
const RETIRED_MELEE: [u32; 7] = [1, 4, 5, 9, 10, 11, 13];
/// The retired missile skills (Bow, Crossbow, Sling, Thrown Weapon).
const RETIRED_MISSILE: [u32; 4] = [2, 3, 8, 12];
/// Heavy, Light and Finesse Weapons, which replaced the retired melee skills.
const MODERN_MELEE: [u32; 3] = [44, 45, 46];
/// Missile Weapons, which replaced the retired missile skills.
const MODERN_MISSILE: u32 = 47;
/// The heritages that can wear only armour and clothing made for them: Gear Knight and Olthoi.
const OWN_ARMOR_ONLY: [i32; 3] = [6, 12, 13];

/// The skills a check may read for `skill`: itself, and its replacements when it is retired.
#[must_use]
pub fn skills_read_for(skill: u32) -> Vec<u32> {
    let mut out = vec![skill];
    if RETIRED_MELEE.contains(&skill) {
        out.extend(MODERN_MELEE);
    } else if RETIRED_MISSILE.contains(&skill) {
        out.push(MODERN_MISSILE);
    }
    out
}

/// Every skill id `p`'s requirements read, for the host filling [`WielderView::skills`].
#[must_use]
pub fn skills_asked(p: &AppraisalView) -> Vec<u32> {
    let mut ids: Vec<u32> = Vec::new();
    for r in &p.wield_requirements {
        if matches!(r.requirement, 1 | 2 | 8) {
            ids.push(r.skill as u32);
        }
    }
    let a = p.activation_ids;
    ids.extend(a.skill.map(|s| s as u32));
    ids.extend(p.use_requires_skill_ids.0.map(|s| s as u32));
    ids.extend(p.use_requires_skill_ids.1.map(|s| s as u32));
    if p.item_difficulty.is_some_and(|d| d > 0) {
        ids.push(ARCANE_LORE);
    }
    let mut out: Vec<u32> = ids.into_iter().flat_map(skills_read_for).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The character's skill as the server reads it: a retired weapon skill the character has not
/// trained is the best of the skills that replaced it.
fn skill(w: &WielderView, id: i32) -> Option<WielderSkill> {
    let id = u32::try_from(id).ok()?;
    let own = w.skills.iter().find(|s| s.id == id).copied();
    let read = skills_read_for(id);
    if read.len() == 1 || own.is_some_and(|s| s.sac >= 2) {
        return own;
    }
    read[1..]
        .iter()
        .filter_map(|r| w.skills.iter().find(|s| s.id == *r))
        .max_by_key(|s| s.buffed)
        .copied()
        .or(own)
}

/// Primary attribute `id` (1 Strength ... 6 Self), `(base, buffed)`.
fn attribute(w: &WielderView, id: i32) -> Option<(i32, i32)> {
    w.attributes
        .get(usize::try_from(id).ok()?.checked_sub(1)?)
        .copied()
}

/// Vital maximum `id` (1 health, 3 stamina, 5 mana), `(base, buffed)`.
fn vital(w: &WielderView, id: i32) -> Option<(i32, i32)> {
    let i = usize::try_from(id).ok()?.checked_sub(1)?;
    (i % 2 == 0).then(|| w.vitals.get(i / 2).copied()).flatten()
}

/// Whether the character meets one wield requirement. Anything not known counts as met.
#[must_use]
pub fn wield_requirement_met(r: &WieldRequirementView, w: &WielderView) -> bool {
    let d = r.difficulty;
    let at_least = |have: Option<i32>| have.is_none_or(|v| v >= d);
    match r.requirement {
        1 => at_least(skill(w, r.skill).map(|s| s.buffed)),
        2 => at_least(skill(w, r.skill).map(|s| s.base)),
        3 => at_least(attribute(w, r.skill).map(|a| a.1)),
        4 => at_least(attribute(w, r.skill).map(|a| a.0)),
        5 => at_least(vital(w, r.skill).map(|v| v.1)),
        6 => at_least(vital(w, r.skill).map(|v| v.0)),
        7 => w.level >= d,
        8 => at_least(skill(w, r.skill).map(|s| s.sac as i32)),
        9 => {
            let key = r.skill as u32;
            at_least(Some(
                w.ints
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map_or(0, |(_, v)| *v),
            ))
        }
        10 => {
            let key = r.skill as u32;
            w.bools
                .iter()
                .find(|(k, _)| *k == key)
                .is_some_and(|(_, v)| *v)
                == (d != 0)
        }
        11 => w.creature_type == d,
        12 => w.heritage == d,
        _ => true,
    }
}

/// The requirement lines the character does not meet. All `false` when the character is not
/// known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Unmet {
    /// The item is bound to someone else.
    pub allowed_wielder: bool,
    /// The item is armour for another heritage.
    pub heritage_armor: bool,
    /// The character's heritage wears only its own armour and clothing, and this is not that.
    pub own_armor_only: bool,
    /// Each wield-requirement triple, in the view's order.
    pub wield: [bool; 3],
    /// *"Use requires level"*, *"Use requires %s of at least"*, *"Use requires specialized"*.
    pub use_level: bool,
    pub use_skill: bool,
    pub use_skill_spec: bool,
    /// The activation terms: Arcane Lore, allegiance rank, heritage, skill, attribute, vital.
    pub activation: [bool; 6],
    /// *"This item can only be activated by"* someone else.
    pub allowed_activator: bool,
}

impl Unmet {
    /// Whether any activation term is unmet, which turns the joined line red.
    #[must_use]
    pub fn activation_line(&self) -> bool {
        self.activation.iter().any(|b| *b)
    }

    /// Whether the server refuses to wield the item.
    #[must_use]
    pub fn cannot_equip(&self) -> bool {
        self.allowed_wielder
            || self.heritage_armor
            || self.own_armor_only
            || self.wield.iter().any(|b| *b)
    }

    /// Whether the server lets the character wear the item but refuses its magic: an activation
    /// or "Use requires" line, which the server checks when the item's spells turn on.
    #[must_use]
    pub fn cannot_activate(&self) -> bool {
        self.activation_line()
            || self.allowed_activator
            || self.use_level
            || self.use_skill
            || self.use_skill_spec
    }
}

/// The name is the character's, or not known.
fn is_wielder(name: Option<&str>, w: &WielderView) -> bool {
    name.is_none_or(|n| w.name.is_empty() || n.eq_ignore_ascii_case(&w.name))
}

/// The lines of `p` the character does not meet.
#[must_use]
pub fn unmet(p: &AppraisalView) -> Unmet {
    let Some(w) = p.wielder.as_ref() else {
        return Unmet::default();
    };
    let mut out = Unmet {
        allowed_wielder: p.has_allowed_wielder && !is_wielder(p.craftsman_name.as_deref(), w),
        allowed_activator: p.has_allowed_activator && !is_wielder(p.craftsman_name.as_deref(), w),
        ..Unmet::default()
    };
    match p.heritage_specific_armor_id.filter(|h| *h != 0) {
        Some(h) => out.heritage_armor = h != w.heritage,
        None => {
            out.own_armor_only = OWN_ARMOR_ONLY.contains(&w.heritage)
                && p.valid_locations & (loc::CLOTHING | loc::ARMOR) != 0;
        }
    }
    for (slot, r) in out.wield.iter_mut().zip(&p.wield_requirements) {
        *slot = !wield_requirement_met(r, w);
    }
    let skill_below = |id: Option<i32>, level: i32| {
        id.and_then(|id| skill(w, id))
            .is_some_and(|s| s.buffed < level)
    };
    out.use_level = p.use_requires_level.is_some_and(|l| l > 0 && w.level < l);
    if let Some((_, level)) = p.use_requires_skill {
        let id = p.use_requires_skill_ids.0;
        out.use_skill = id
            .and_then(|id| skill(w, id))
            .is_some_and(|s| s.sac < 2 || s.buffed < level);
    }
    if p.use_requires_skill_spec.is_some() {
        out.use_skill_spec = p
            .use_requires_skill_ids
            .1
            .and_then(|id| skill(w, id))
            .is_some_and(|s| s.sac < 3);
    }
    let a = p.activation_ids;
    let below = |have: Option<(i32, i32)>, level: i32| have.is_some_and(|v| v.1 < level);
    out.activation = [
        p.item_difficulty
            .is_some_and(|d| d > 0 && skill_below(Some(ARCANE_LORE as i32), d)),
        p.allegiance_rank_limit
            .is_some_and(|r| r > 0 && w.allegiance_rank < r),
        p.heritage_group.is_some() && a.heritage.is_some_and(|h| h != 0 && h != w.heritage),
        p.activation_skill
            .as_ref()
            .is_some_and(|(_, level)| skill_below(a.skill, *level)),
        p.activation_attribute
            .as_ref()
            .is_some_and(|(_, level)| below(a.attribute.and_then(|id| attribute(w, id)), *level)),
        p.activation_attribute_2nd
            .as_ref()
            .is_some_and(|(_, level)| below(a.vital.and_then(|id| vital(w, id)), *level)),
    ];
    out
}

/// The red line under the rule: [`CANNOT_EQUIP`] when the server would refuse to wield the item,
/// else [`CANNOT_ACTIVATE`] when it would refuse its magic.
#[must_use]
pub fn blocked_line(p: &AppraisalView) -> Option<&'static str> {
    let u = unmet(p);
    if u.cannot_equip() {
        Some(CANNOT_EQUIP)
    } else if u.cannot_activate() {
        Some(CANNOT_ACTIVATE)
    } else {
        None
    }
}

/// The `"Slot: ..."` line of an item that goes in a slot.
#[must_use]
pub fn slot_line(p: &AppraisalView) -> Option<String> {
    pyreal_rules::slots::slot_name(p.valid_locations).map(|s| format!("Slot: {s}"))
}

#[cfg(test)]
#[path = "equip_tests.rs"]
mod tests;
