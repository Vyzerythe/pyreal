//! The Experience Tracker: a kill line counts, Reset starts the session over, and a world that
//! turns the tracker off draws nothing and leaves the EXP bar's tooltip without a rate.

use pyreal_horizon::ui::game::{ChatLine, GameState};
use pyreal_plugin_api::{FeatureRule, WorldPolicy};

use crate::Harness;

fn hunting() -> GameState {
    GameState {
        in_world: true,
        connected: true,
        name: "Tester".into(),
        level: 60,
        total_xp: 1_000_000,
        xp_this: Some(40_000),
        xp_next: Some(100_000),
        ..GameState::default()
    }
}

fn kill_line() -> ChatLine {
    ChatLine {
        text: "You killed the Drudge Prowler!".into(),
        chat_type: 0,
        window: 0,
    }
}

/// Whether anything is drawn over the point `(x, y)` this frame.
fn drawn_at(h: &Harness, x: f32, y: f32) -> bool {
    h.list.quads.iter().any(|q| q.dst.contains(x, y))
}

#[test]
fn a_kill_counts_and_reset_starts_the_session_over() {
    let mut h = Harness::with_built_in_art();
    h.ui.options.experience_tracker = true;
    let mut state = hunting();
    h.frame(&state);
    state.new_chat = vec![kill_line()];
    h.frame(&state);
    state.new_chat.clear();
    let now = h.ui.time;
    assert_eq!(h.ui.windows.xp_tracker.rates.rates(&state, now).kills, 1);
    // Reset stands at the right end of the tracker's heading, under the radar.
    let (x, y) = pyreal_horizon::ui::panels::tracker::panel_origin(1.0, h.screen);
    h.move_to(x + 230.0, y + 13.0);
    h.frame(&state);
    h.press();
    h.frame(&state);
    h.release();
    h.frame(&state);
    let now = h.ui.time;
    assert_eq!(h.ui.windows.xp_tracker.rates.rates(&state, now).kills, 0);
}

#[test]
fn a_world_that_turns_the_tracker_off_draws_no_tracker() {
    let mut h = Harness::with_built_in_art();
    h.ui.options.experience_tracker = true;
    let state = hunting();
    // The setting reaches the tracker after the first frame's HUD is drawn.
    h.frame(&state);
    h.frame(&state);
    let (x, y) = pyreal_horizon::ui::panels::tracker::panel_origin(1.0, h.screen);
    assert!(drawn_at(&h, x + 120.0, y + 40.0), "the tracker is drawn");
    let mut denied = hunting();
    let mut policy = WorldPolicy::published(std::collections::BTreeMap::new());
    policy.features.insert("tracker".into(), FeatureRule::Deny);
    denied.world_policy = std::sync::Arc::new(policy);
    let mut h = Harness::with_built_in_art();
    h.ui.options.experience_tracker = true;
    h.frame(&denied);
    h.frame(&denied);
    assert!(!drawn_at(&h, x + 120.0, y + 40.0), "nothing is drawn there");
    assert!(h.ui.windows.session_rates(&denied, h.ui.time).is_none());
}
