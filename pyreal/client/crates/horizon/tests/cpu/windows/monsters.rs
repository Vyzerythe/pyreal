//! The Journal's Spawns tab: a creature on the radar joins the list, its icon tabs name and switch
//! its pages, and a world that turns the tab off has no tab and records nothing.

use pyreal_horizon::ui::game::{Blip, BlipKind, GameState};
use pyreal_horizon::ui::panels::{JournalTab, WindowId};
use pyreal_plugin_api::{FeatureRule, WorldPolicy};
use pyreal_primitives::ObjectId;

use crate::Harness;

fn near_a_prowler() -> GameState {
    GameState {
        in_world: true,
        connected: true,
        name: "Tester".into(),
        coords: Some((40.8, 33.5)),
        blips: vec![Blip {
            id: ObjectId(0x8000_0101),
            dx: 10.0,
            dy: 0.0,
            kind: BlipKind::Creature,
            colour: 0,
            shape: 0,
            name: "Drudge Prowler".into(),
        }],
        ..GameState::default()
    }
}

#[test]
fn a_creature_on_the_radar_joins_the_list_and_the_tab_shows_it() {
    let mut h = Harness::with_built_in_art();
    let state = near_a_prowler();
    h.frame(&state);
    assert_eq!(h.ui.windows.monsters.by_name["drudge prowler"].seen, 1);
    h.ui.windows.open(WindowId::Journal, 0.0);
    h.ui.windows.show_journal_tab(JournalTab::Spawns);
    h.frame(&state);
    assert_eq!(h.ui.windows.journal_page(), JournalTab::Spawns);
}

#[test]
fn a_world_that_turns_monsters_off_has_no_tab_and_records_nothing() {
    let mut h = Harness::with_built_in_art();
    let mut state = near_a_prowler();
    let mut policy = WorldPolicy::published(std::collections::BTreeMap::new());
    policy.features.insert("monsters".into(), FeatureRule::Deny);
    state.world_policy = std::sync::Arc::new(policy);
    h.frame(&state);
    assert!(h.ui.windows.monsters.by_name.is_empty());
    h.ui.windows.open(WindowId::Journal, 0.0);
    h.ui.windows.show_journal_tab(JournalTab::Spawns);
    h.frame(&state);
    assert_ne!(h.ui.windows.journal_page(), JournalTab::Spawns);
}

#[test]
fn the_spawns_tab_s_icon_tabs_name_their_pages_and_switch_them() {
    use pyreal_horizon::ui::panels::monsters_tab::{INFORMATION, LOOT_DROPS};
    let mut h = Harness::with_built_in_art();
    let state = near_a_prowler();
    h.frame(&state);
    h.ui.windows.open(WindowId::Journal, 0.0);
    h.ui.windows.show_journal_tab(JournalTab::Spawns);
    h.ui.windows.choose_monster("Drudge Prowler");
    h.frame(&state);
    for (label, loot) in [(LOOT_DROPS, true), (INFORMATION, false)] {
        let r =
            h.ui.windows
                .monster_buttons()
                .iter()
                .find(|(l, _)| *l == label)
                .map(|(_, r)| *r)
                .unwrap_or_else(|| panic!("no {label} tab"));
        h.move_to(r.x + r.w / 2.0, r.y + r.h / 2.0);
        h.frame(&state);
        assert_eq!(
            h.ui.windows.tip().map(|(t, _)| t.as_str()),
            Some(label),
            "its tooltip"
        );
        h.press();
        h.frame(&state);
        h.release();
        h.frame(&state);
        assert_eq!(h.ui.windows.monster_loot_shown(), loot, "{label} shown");
    }
}
