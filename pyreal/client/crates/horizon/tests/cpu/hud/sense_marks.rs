//! Sense's marks over the world: the nearest three finds are each ringed where they stand inside
//! the window or pointed out by an arrow at the screen's edge, and none show with the switch off.

use pyreal_horizon::ui::game::{Blip, BlipKind, GameState};
use pyreal_horizon::ui::hud::sense_marks::Drawn;
use pyreal_horizon::ui::sense::{Marked, Spot};
use pyreal_primitives::ObjectId;

use crate::Harness;

fn thing(id: u32, name: &str, dx: f32, dy: f32) -> Blip {
    Blip {
        id: ObjectId(id),
        dx,
        dy,
        kind: BlipKind::Creature,
        colour: 0,
        shape: 0,
        name: name.into(),
    }
}

fn placed(id: u32, spot: Spot) -> Marked {
    Marked {
        id: ObjectId(id),
        spot: Some(spot),
        look: None,
        icon: None,
    }
}

/// Four soldiers, the nearest first, facing north; the world places the first three.
fn four_soldiers() -> GameState {
    GameState {
        in_world: true,
        name: "Tester".into(),
        radar_range: 75.0,
        targets: vec![
            thing(4, "Olthoi Soldier", 0.0, 90.0),
            thing(1, "Olthoi Soldier", 0.0, 20.0),
            thing(3, "Olthoi Soldier", -50.0, 0.0),
            thing(2, "Olthoi Soldier", 30.0, 0.0),
        ],
        sense_marked: vec![
            placed(1, Spot::At(900.0, 500.0)),
            placed(2, Spot::Off(90.0)),
            placed(3, Spot::Off(270.0)),
        ],
        ..GameState::default()
    }
}

fn marked(state: &GameState) -> Vec<(ObjectId, Drawn)> {
    let mut h = Harness::new(Default::default());
    h.ui.windows.sense.add("olthoi");
    h.frame(state);
    h.ui.hud.sense_drawn().to_vec()
}

#[test]
fn the_nearest_three_finds_are_marked_and_no_more() {
    let ids: Vec<ObjectId> = marked(&four_soldiers()).iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, [ObjectId(1), ObjectId(2), ObjectId(3)]);
}

#[test]
fn a_find_in_view_is_ringed_and_one_out_of_view_has_an_arrow_at_its_side() {
    let drawn = marked(&four_soldiers());
    assert_eq!(drawn[0].1, Drawn::Ring(900.0, 500.0));
    let Drawn::Arrow { x, degrees, .. } = drawn[1].1 else {
        panic!("an arrow for the soldier to the right: {drawn:?}");
    };
    assert!(x > 1800.0 && degrees == 90.0, "{drawn:?}");
    let Drawn::Arrow { x, degrees, .. } = drawn[2].1 else {
        panic!("an arrow for the soldier to the left: {drawn:?}");
    };
    assert!(x < 120.0 && degrees == 270.0, "{drawn:?}");
}

#[test]
fn a_find_the_world_has_not_placed_is_pointed_out_by_the_way_it_lies() {
    let way = |dx: f32, dy: f32, camera: f32| {
        let state = GameState {
            in_world: true,
            name: "Tester".into(),
            radar_range: 75.0,
            camera_heading: camera,
            targets: vec![thing(1, "Olthoi Soldier", dx, dy)],
            ..GameState::default()
        };
        match marked(&state)[0].1 {
            Drawn::Arrow { degrees, .. } => degrees,
            Drawn::Ring(..) => panic!("not placed, so not ringed"),
        }
    };
    // Ahead and to the right; behind on the left, so turn left; to the east of a camera
    // looking east, straight ahead.
    assert!((way(40.0, 40.0, 0.0) - 45.0).abs() < 0.01);
    assert!((way(-10.0, -40.0, 0.0) - 270.0).abs() < 0.01);
    assert!(way(40.0, 0.0, 90.0).abs() < 0.01);
}

#[test]
fn with_the_switch_off_or_sense_turned_off_by_the_world_nothing_is_marked() {
    use pyreal_plugin_api::{FeatureRule, WorldPolicy};
    let mut h = Harness::new(Default::default());
    h.ui.windows.sense.add("olthoi");
    h.ui.windows.sense.in_world = false;
    h.frame(&four_soldiers());
    assert!(h.ui.hud.sense_drawn().is_empty());

    let mut state = four_soldiers();
    let mut policy = WorldPolicy::published(std::collections::BTreeMap::new());
    policy.features.insert("sense".into(), FeatureRule::Deny);
    state.world_policy = std::sync::Arc::new(policy);
    let mut h = Harness::new(Default::default());
    h.ui.windows.sense.add("olthoi");
    h.frame(&state);
    assert!(h.ui.hud.sense_drawn().is_empty());
}

#[test]
fn a_find_ahead_but_outside_the_window_has_an_arrow_and_each_find_is_judged_alone() {
    // The engine places all three in front of the camera; only the first falls in the window.
    let mut state = four_soldiers();
    state.sense_marked = vec![
        placed(1, Spot::At(900.0, 500.0)),
        placed(2, Spot::At(2600.0, 540.0)),
        placed(3, Spot::At(960.0, -400.0)),
    ];
    let drawn = marked(&state);
    assert_eq!(drawn[0].1, Drawn::Ring(900.0, 500.0));
    let Drawn::Arrow { x, degrees, .. } = drawn[1].1 else {
        panic!("an arrow for the soldier past the right edge: {drawn:?}");
    };
    assert!(x > 1800.0 && (degrees - 90.0).abs() < 0.5, "{drawn:?}");
    let Drawn::Arrow { y, degrees, .. } = drawn[2].1 else {
        panic!("an arrow for the soldier over the top: {drawn:?}");
    };
    assert!(y < 120.0 && degrees.abs() < 0.5, "{drawn:?}");
}
