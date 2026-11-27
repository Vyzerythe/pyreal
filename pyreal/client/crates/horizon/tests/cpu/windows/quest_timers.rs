//! The Journal's Timers tab on a world without the quest-timers extension: Refresh sends
//! `/myquests` at most once a minute, and a world that turns quest timers off has no Refresh.

use pyreal_horizon::ui::game::GameState;
use pyreal_horizon::ui::panels::{JournalTab, WindowId};
use pyreal_plugin_api::{FeatureRule, WorldPolicy};

use crate::Harness;

fn on_timers(state: &GameState) -> Harness {
    let mut h = Harness::with_built_in_art();
    h.ui.windows.open(WindowId::Journal, 0.0);
    h.ui.windows.show_journal_tab(JournalTab::Timers);
    h.frame(state);
    h.frame(state);
    h
}

/// Press at Refresh's place, at the right of the tab's top, and what was typed.
fn press_refresh(h: &mut Harness, state: &GameState) -> Vec<String> {
    let r =
        h.ui.windows
            .rects(1.0)
            .into_iter()
            .find(|(w, _)| *w == WindowId::Journal)
            .map(|(_, r)| r)
            .expect("the Journal is open");
    h.move_to(r.right() - 58.0, r.y + 78.0);
    h.frame(state);
    h.press();
    let out = h.frame(state);
    h.release();
    h.frame(state);
    out.chat
}

fn world() -> GameState {
    GameState {
        in_world: true,
        connected: true,
        name: "Tester".into(),
        ..GameState::default()
    }
}

#[test]
fn refresh_sends_my_quests_and_then_waits_a_minute() {
    let state = world();
    let mut h = on_timers(&state);
    assert_eq!(press_refresh(&mut h, &state), ["/myquests"]);
    assert!(
        press_refresh(&mut h, &state).is_empty(),
        "not again within the minute"
    );
}

#[test]
fn a_world_that_turns_quest_timers_off_has_no_refresh() {
    let mut state = world();
    let mut policy = WorldPolicy::published(std::collections::BTreeMap::new());
    policy
        .features
        .insert("quest_timers".into(), FeatureRule::Deny);
    state.world_policy = std::sync::Arc::new(policy);
    let mut h = on_timers(&state);
    assert!(press_refresh(&mut h, &state).is_empty());
}
