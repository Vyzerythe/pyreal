//! The vendor's Add New Spells: which scrolls in stock teach a spell the character can learn now.
//!
//! A scroll's spell is in its public description, so stock needs no assessing. The rule is the
//! game's (ACE `Player.CanReadScroll`, and the June 2002 notes): a spell of power 50 to 299
//! (levels 2 to 6) needs its school trained and the skill at its power less 50. Levels 1 and 7 and
//! up need no skill, but a school the character has not trained is still left out.

use std::collections::BTreeSet;

use pyreal_client_contract::view::SkillEntry;
use pyreal_primitives::ObjectId;

/// Why a scroll is or is not put on the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    New,
    Known,
    /// Its school is not trained, or its spell is not in the table.
    Untrained,
    /// The skill is below what its level needs.
    TooHard,
}

/// The skill a school's spells are cast with: 1 War, 2 Life, 3 Item, 4 Creature, 5 Void.
#[must_use]
pub const fn school_skill(school: u32) -> Option<u32> {
    match school {
        1 => Some(34),
        2 => Some(33),
        3 => Some(32),
        4 => Some(31),
        5 => Some(43),
        _ => None,
    }
}

/// Whether a spell of `school` and `power` can be learned, given the character's skills.
#[must_use]
pub fn verdict(known: bool, school: u32, power: i32, skills: &[SkillEntry]) -> Verdict {
    if known {
        return Verdict::Known;
    }
    let skill = school_skill(school).and_then(|id| skills.iter().find(|s| s.id == id));
    let Some(skill) = skill.filter(|s| s.sac >= 2) else {
        return Verdict::Untrained;
    };
    if (50..300).contains(&power) && skill.effective < power - 50 {
        return Verdict::TooHard;
    }
    Verdict::New
}

/// The game's facts the pick reads.
#[allow(missing_debug_implementations)]
pub struct Facts<'a> {
    /// Whether the character knows a spell; `None` before its description.
    pub known: &'a dyn Fn(u32) -> Option<bool>,
    /// A spell's school and power, from the spell table.
    pub spell: &'a dyn Fn(u32) -> Option<(u32, i32)>,
    pub skills: &'a [SkillEntry],
    /// Spells the character carries an unread scroll of.
    pub carried: &'a BTreeSet<u32>,
    /// Stock rows on the buy list already.
    pub listed: &'a BTreeSet<ObjectId>,
}

/// The rows of `stock` (each item and its scroll's spell) to put on the list: one per spell, in
/// stock order.
#[must_use]
pub fn pick(stock: &[(ObjectId, u32)], f: &Facts<'_>) -> Vec<ObjectId> {
    let mut seen = BTreeSet::new();
    stock
        .iter()
        .filter(|(item, spell)| {
            if f.listed.contains(item) || f.carried.contains(spell) || seen.contains(spell) {
                return false;
            }
            let (Some(known), Some((school, power))) = ((f.known)(*spell), (f.spell)(*spell))
            else {
                return false;
            };
            verdict(known, school, power, f.skills) == Verdict::New && seen.insert(*spell)
        })
        .map(|(item, _)| *item)
        .collect()
}

/// The open shop's scrolls: whether it stocks any, and those [`pick`] puts on the list.
#[must_use]
pub fn shop_scrolls(
    world: &pyreal_client_model::World,
    hud: &crate::hud::Hud,
) -> (bool, Vec<ObjectId>) {
    use pyreal_client_model::inventory::scrolls::scroll_spell;
    let s = &world.shop;
    let stock: Vec<(ObjectId, u32)> = s
        .stock
        .iter()
        .filter_map(|p| Some((p.iid, scroll_spell(&p.pwd)?)))
        .collect();
    if stock.is_empty() {
        return (false, Vec::new());
    }
    let carried: BTreeSet<u32> = world
        .unknown_scrolls()
        .iter()
        .filter_map(|id| scroll_spell(&world.weenie(*id)?.pwd))
        .collect();
    let listed: BTreeSet<ObjectId> = s.buy_list.iter().map(|(id, _)| *id).collect();
    let known = |spell| world.knows_spell(spell);
    let spell = |id| {
        let b = hud.spell_table.as_ref()?.spells.get(&id)?;
        Some((b.school, b.power))
    };
    let facts = Facts {
        known: &known,
        spell: &spell,
        skills: &hud.skills,
        carried: &carried,
        listed: &listed,
    };
    (true, pick(&stock, &facts))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIFE: u32 = 2;
    const WAR: u32 = 1;

    fn skill(id: u32, sac: u32, effective: i32) -> SkillEntry {
        SkillEntry {
            id,
            name: String::new(),
            icon: None,
            min_level: 0,
            sac,
            level: effective,
            effective,
            vitae: 0,
        }
    }

    /// Life Magic specialised at 160, War Magic untrained. Spells 1 to 4 are Life of power 1
    /// (level 1), 150 (level 4), 250 (level 6) and 300 (level 7); spell 5 is War of power 50.
    fn table(id: u32) -> Option<(u32, i32)> {
        Some(match id {
            1 => (LIFE, 1),
            2 => (LIFE, 150),
            3 => (LIFE, 250),
            4 => (LIFE, 300),
            5 => (WAR, 50),
            _ => return None,
        })
    }

    fn picked(stock: &[(u32, u32)], known: &[u32], carried: &[u32], listed: &[u32]) -> Vec<u32> {
        let skills = [skill(33, 3, 160), skill(34, 1, 5)];
        let known_set: BTreeSet<u32> = known.iter().copied().collect();
        let carried: BTreeSet<u32> = carried.iter().copied().collect();
        let listed: BTreeSet<ObjectId> = listed.iter().map(|i| ObjectId(*i)).collect();
        let known = |s| Some(known_set.contains(&s));
        let facts = Facts {
            known: &known,
            spell: &table,
            skills: &skills,
            carried: &carried,
            listed: &listed,
        };
        let stock: Vec<(ObjectId, u32)> = stock.iter().map(|(i, s)| (ObjectId(*i), *s)).collect();
        pick(&stock, &facts).iter().map(|i| i.0).collect()
    }

    #[test]
    fn a_scroll_of_an_unknown_spell_of_a_trained_school_is_picked_and_a_known_one_is_not() {
        assert_eq!(picked(&[(10, 1), (11, 2)], &[1], &[], &[]), vec![11]);
    }

    #[test]
    fn a_scroll_of_a_school_not_trained_is_left_out_whatever_its_level() {
        assert_eq!(picked(&[(10, 5), (11, 1)], &[], &[], &[]), vec![11]);
        assert_eq!(
            verdict(false, WAR, 1, &[skill(34, 1, 5)]),
            Verdict::Untrained
        );
    }

    #[test]
    fn a_level_the_skill_is_too_low_for_is_left_out_and_level_seven_needs_no_skill() {
        // Level 6 needs 200, the character has 160.
        assert_eq!(picked(&[(10, 3), (11, 4)], &[], &[], &[]), vec![11]);
        assert_eq!(
            verdict(false, LIFE, 250, &[skill(33, 2, 160)]),
            Verdict::TooHard
        );
        assert_eq!(
            verdict(false, LIFE, 250, &[skill(33, 2, 200)]),
            Verdict::New
        );
    }

    #[test]
    fn a_row_already_on_the_list_or_a_spell_already_carried_or_repeated_is_left_out() {
        assert_eq!(picked(&[(10, 1), (11, 2)], &[], &[], &[10]), vec![11]);
        assert_eq!(picked(&[(10, 1), (11, 2)], &[], &[2], &[]), vec![10]);
        assert_eq!(picked(&[(10, 1), (11, 1)], &[], &[], &[]), vec![10]);
    }

    #[test]
    fn nothing_is_picked_before_the_character_s_spellbook_is_known() {
        let skills = [skill(33, 3, 160)];
        let empty = BTreeSet::new();
        let listed = BTreeSet::new();
        let known = |_| None;
        let facts = Facts {
            known: &known,
            spell: &table,
            skills: &skills,
            carried: &empty,
            listed: &listed,
        };
        assert!(pick(&[(ObjectId(10), 1)], &facts).is_empty());
    }
}
