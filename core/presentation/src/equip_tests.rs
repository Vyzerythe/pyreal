use super::*;
use crate::appraisal::{item_description_runs, MOD_LOW_FONT};
use pyreal_client_contract::view::ActivationIds;

/// Heavy Weapons 200 base and 250 buffed, Strength 100 base and 140 buffed, level 50, Aluvian.
fn wielder() -> WielderView {
    WielderView {
        name: "Fenwick".into(),
        level: 50,
        heritage: 1,
        creature_type: 31,
        allegiance_rank: 3,
        skills: vec![
            WielderSkill {
                id: 44,
                sac: 2,
                base: 200,
                buffed: 250,
            },
            WielderSkill {
                id: 45,
                sac: 1,
                base: 40,
                buffed: 40,
            },
            WielderSkill {
                id: 14,
                sac: 2,
                base: 150,
                buffed: 190,
            },
            WielderSkill {
                id: 54,
                sac: 2,
                base: 100,
                buffed: 120,
            },
        ],
        attributes: [(100, 140), (60, 60), (60, 60), (60, 60), (60, 60), (60, 60)],
        vitals: [(150, 180), (120, 120), (100, 100)],
        ..WielderView::default()
    }
}

fn req(requirement: i32, skill: i32, difficulty: i32) -> WieldRequirementView {
    WieldRequirementView {
        requirement,
        difficulty,
        skill,
        subject: Some("Heavy Weapons".into()),
    }
}

fn sword(reqs: Vec<WieldRequirementView>) -> AppraisalView {
    AppraisalView {
        success: true,
        valid_locations: loc::MELEE_WEAPON,
        wield_requirements: reqs,
        wielder: Some(wielder()),
        ..AppraisalView::default()
    }
}

#[test]
fn a_buffed_skill_requirement_counts_the_buffed_skill() {
    let w = wielder();
    assert!(wield_requirement_met(&req(1, 44, 250), &w));
    assert!(!wield_requirement_met(&req(1, 44, 251), &w));
}

#[test]
fn a_base_skill_requirement_counts_the_base_skill_only() {
    let w = wielder();
    // Buffed past it, base short of it: the server refuses.
    assert!(!wield_requirement_met(&req(2, 44, 230), &w));
    assert!(wield_requirement_met(&req(2, 44, 200), &w));
}

#[test]
fn attribute_and_vital_requirements_read_base_or_buffed_by_kind() {
    let w = wielder();
    assert!(wield_requirement_met(&req(3, 1, 140), &w));
    assert!(!wield_requirement_met(&req(4, 1, 140), &w));
    assert!(wield_requirement_met(&req(5, 1, 180), &w));
    assert!(!wield_requirement_met(&req(6, 1, 180), &w));
    assert!(!wield_requirement_met(&req(5, 3, 121), &w));
}

#[test]
fn level_training_heritage_and_creature_requirements() {
    let w = wielder();
    assert!(wield_requirement_met(&req(7, 0, 50), &w));
    assert!(!wield_requirement_met(&req(7, 0, 51), &w));
    assert!(wield_requirement_met(&req(8, 44, 2), &w));
    assert!(!wield_requirement_met(&req(8, 44, 3), &w));
    assert!(!wield_requirement_met(&req(8, 45, 2), &w));
    assert!(wield_requirement_met(&req(12, 0, 1), &w));
    assert!(!wield_requirement_met(&req(12, 0, 2), &w));
    assert!(wield_requirement_met(&req(11, 0, 31), &w));
}

#[test]
fn a_retired_weapon_skill_reads_its_best_replacement() {
    let w = wielder();
    // Sword is not on the character; Heavy Weapons at 250 buffed stands in.
    assert!(wield_requirement_met(&req(1, 11, 250), &w));
    assert!(!wield_requirement_met(&req(1, 11, 260), &w));
    // A character who still has Sword trained is measured by it.
    let mut old = wielder();
    old.skills.push(WielderSkill {
        id: 11,
        sac: 2,
        base: 90,
        buffed: 100,
    });
    assert!(!wield_requirement_met(&req(1, 11, 250), &old));
}

#[test]
fn an_unmet_wield_requirement_draws_red_and_the_item_cannot_be_equipped() {
    let mut p = sword(vec![req(1, 44, 300), req(7, 0, 20)]);
    p.wield_requirements[1].subject = Some("level".into());
    let u = unmet(&p);
    assert_eq!(u.wield, [true, false, false]);
    assert!(u.cannot_equip());
    let runs = item_description_runs(&p);
    let colour = |text: &str| runs.iter().find(|r| r.text == text).map(|r| r.color);
    assert_eq!(
        colour("Wield requires Heavy Weapons 300"),
        Some(MOD_LOW_FONT)
    );
    assert_eq!(colour("Wield requires level 20"), Some(0));
}

#[test]
fn a_character_who_meets_everything_sees_no_red() {
    let mut p = sword(vec![req(1, 44, 250), req(2, 44, 200), req(7, 0, 50)]);
    p.wield_requirements[1].subject = Some("base Heavy Weapons".into());
    p.wield_requirements[2].subject = Some("level".into());
    p.item_difficulty = Some(190);
    p.allegiance_rank_limit = Some(3);
    p.activation_skill = Some(("Summoning".into(), 120));
    p.activation_ids = ActivationIds {
        skill: Some(54),
        ..ActivationIds::default()
    };
    p.use_requires_level = Some(50);
    assert_eq!(unmet(&p), Unmet::default());
    assert!(item_description_runs(&p)
        .iter()
        .all(|r| r.color != MOD_LOW_FONT));
}

#[test]
fn nothing_is_red_before_the_character_is_known() {
    let mut p = sword(vec![req(1, 44, 900)]);
    p.wielder = None;
    assert!(!unmet(&p).cannot_equip());
}

#[test]
fn armor_for_another_heritage_cannot_be_equipped() {
    let mut p = AppraisalView {
        valid_locations: loc::CHEST_ARMOR,
        heritage_specific_armor: Some("Lugian".into()),
        heritage_specific_armor_id: Some(8),
        wielder: Some(wielder()),
        ..AppraisalView::default()
    };
    assert!(unmet(&p).heritage_armor);
    p.heritage_specific_armor_id = Some(1);
    assert!(!unmet(&p).cannot_equip());
}

#[test]
fn a_gear_knight_cannot_wear_armor_not_made_for_gear_knights() {
    let mut w = wielder();
    w.heritage = 6;
    let p = AppraisalView {
        valid_locations: loc::CHEST_ARMOR,
        wielder: Some(w.clone()),
        ..AppraisalView::default()
    };
    assert!(unmet(&p).own_armor_only);
    let runs = item_description_runs(&p);
    assert!(runs
        .iter()
        .any(|r| r.text == HERITAGE_CANNOT_WEAR && r.color == MOD_LOW_FONT));
    // A ring is not armor.
    let ring = AppraisalView {
        valid_locations: loc::FINGER_WEAR,
        wielder: Some(w),
        ..AppraisalView::default()
    };
    assert!(!unmet(&ring).cannot_equip());
}

#[test]
fn an_item_bound_to_someone_else_cannot_be_equipped() {
    let mut p = sword(Vec::new());
    p.has_allowed_wielder = true;
    p.craftsman_name = Some("Someone Else".into());
    assert!(unmet(&p).allowed_wielder);
    p.craftsman_name = Some("fenwick".into());
    assert!(!unmet(&p).allowed_wielder);
}

#[test]
fn unmet_activation_and_use_lines_are_red_but_do_not_stop_equipping() {
    let mut p = sword(Vec::new());
    p.item_difficulty = Some(250);
    p.use_requires_skill = Some((Some("Light Weapons".into()), 100));
    p.use_requires_skill_ids = (Some(45), None);
    let u = unmet(&p);
    assert!(u.activation_line() && u.use_skill);
    assert!(!u.cannot_equip());
    let runs = item_description_runs(&p);
    let red = |prefix: &str| {
        runs.iter()
            .any(|r| r.text.starts_with(prefix) && r.color == MOD_LOW_FONT)
    };
    assert!(red("Activation requires Arcane Lore: 250"));
    assert!(red("Use requires Light Weapons of at least 100."));
}

#[test]
fn an_item_that_can_be_worn_but_not_activated_says_so() {
    let mut p = sword(vec![req(1, 44, 200)]);
    p.item_difficulty = Some(250);
    assert_eq!(blocked_line(&p), Some(CANNOT_ACTIVATE));
    // A "Use requires" line alone reads the same.
    let mut q = sword(Vec::new());
    q.use_requires_level = Some(60);
    assert_eq!(blocked_line(&q), Some(CANNOT_ACTIVATE));
    // Met, there is no line.
    p.item_difficulty = Some(190);
    assert_eq!(blocked_line(&p), None);
}

#[test]
fn an_item_that_can_be_neither_equipped_nor_activated_says_it_cannot_be_equipped() {
    let mut p = sword(vec![req(1, 44, 300)]);
    p.item_difficulty = Some(250);
    let u = unmet(&p);
    assert!(u.cannot_equip() && u.cannot_activate());
    assert_eq!(blocked_line(&p), Some(CANNOT_EQUIP));
}

#[test]
fn the_slot_line_follows_the_burden() {
    let p = sword(Vec::new());
    let runs = item_description_runs(&p);
    let burden = runs
        .iter()
        .position(|r| r.text.starts_with("Burden"))
        .unwrap();
    assert_eq!(runs[burden + 1].text, "Slot: Main Hand");
    assert!(runs[burden + 1].same_line);
}

#[test]
fn the_skills_asked_include_the_replacements_of_a_retired_skill() {
    let p = sword(vec![req(1, 11, 100)]);
    assert_eq!(skills_asked(&p), vec![11, 44, 45, 46]);
}
