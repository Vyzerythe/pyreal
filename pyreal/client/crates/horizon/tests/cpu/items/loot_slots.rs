//! The loot window's slots follow the open container's items capacity: a house hook's one, a
//! storage chest's 26, and a chest's or corpse's four rows.

use pyreal_client_contract::view::DropTarget;
use pyreal_horizon::draw::Rect;
use pyreal_horizon::ui::game::{GameState, Item};
use pyreal_horizon::ui::kit::Drop;
use pyreal_horizon::ui::panels::WindowId;
use pyreal_primitives::ObjectId;

use crate::Harness;

const HOOK: ObjectId = ObjectId(0x79DA_F092);
const CHEST: ObjectId = ObjectId(0x7000_0001);
const CORPSE: ObjectId = ObjectId(0x8000_0020);

fn things(n: u32) -> Vec<Item> {
    (0..n)
        .map(|i| Item {
            id: ObjectId(0x8000_0300 + i),
            name: format!("Thing {i}"),
            stack: Some(1),
            ..Item::default()
        })
        .collect()
}

/// The loot window open on `container`, and its slots and rectangle.
fn opened(container: ObjectId, name: &str, items: u32, capacity: Option<i32>) -> (usize, Rect) {
    let state = GameState {
        in_world: true,
        name: "Tester".into(),
        loot: Some((container, name.into(), things(items))),
        loot_capacity: capacity,
        ..GameState::default()
    };
    let mut h = Harness::new(Default::default());
    h.frame(&state);
    h.frame(&state);
    let slots =
        h.ui.drops
            .iter()
            .filter(|(_, t)| {
                matches!(t, Some(Drop::Target(DropTarget::ItemListSlot { container: c, .. }))
                if *c == container)
            })
            .count();
    let window =
        h.ui.windows
            .rects(1.0)
            .into_iter()
            .find(|(w, _)| *w == WindowId::Loot)
            .map(|(_, r)| r)
            .expect("the loot window opens with the container");
    (slots, window)
}

fn full_size() -> (f32, f32) {
    WindowId::Loot.geometry().0
}

#[test]
fn a_house_hook_shows_its_one_slot_in_a_small_window() {
    // Every recorded wall, floor, yard, roof and ceiling hook carries an items capacity of 1.
    for items in [0, 1] {
        let (slots, window) = opened(HOOK, "Wall Hook", items, Some(1));
        assert_eq!(slots, 1, "with {items} item(s) on the hook");
        let (w, h) = full_size();
        assert!(
            window.w < w && window.h < h,
            "{window:?} is smaller than {w}x{h}"
        );
    }
}

#[test]
fn a_chest_shows_its_four_rows_in_the_full_window() {
    for capacity in [Some(120), None] {
        let (slots, window) = opened(CHEST, "Chest", 5, capacity);
        assert_eq!(slots, 32, "capacity {capacity:?}");
        assert_eq!((window.w, window.h), full_size());
    }
}

#[test]
fn a_corpse_shows_its_four_rows_in_the_full_window() {
    let (slots, window) = opened(CORPSE, "Corpse of Drudge Skulker", 3, Some(120));
    assert_eq!(slots, 32);
    assert_eq!((window.w, window.h), full_size());
}

#[test]
fn a_storage_chest_shows_its_twenty_six_slots() {
    let (slots, window) = opened(CHEST, "Storage", 5, Some(26));
    assert_eq!(slots, 26);
    assert_eq!((window.w, window.h), full_size());
}
