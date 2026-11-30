//! Contracts for house hooks.
//! Fixture: shared recorded messages.

use crate::common::model_replay::*;

/// Wall, floor, ceiling, yard and roof hooks.
const HOOK_WCIDS: [u32; 5] = [9686, 11697, 11698, 12679, 12678];

#[test]
fn every_recorded_house_hook_holds_one_item_and_no_pack() {
    let mut hooks = std::collections::BTreeSet::new();
    for (name, blobs) in corpus::load_all() {
        for b in blobs.iter().filter(|b| b.dir == Dir::S2c) {
            if b.opcode() != OP_ITEM_CREATE_OBJECT {
                continue;
            }
            let m = read_body::<pyreal_protocol::objects::ItemCreateObject>(b.body())
                .unwrap_or_else(|e| panic!("{name}: 0xF745 at t={}: {e}", b.t));
            let w = &m.0.wdesc;
            if !HOOK_WCIDS.contains(&w.wcid) {
                continue;
            }
            let items = w.items_capacity.map(pyreal_rules::capacity::capacity);
            let packs = w.containers_capacity.map(pyreal_rules::capacity::capacity);
            assert_eq!(
                (items, packs),
                (Some(1), Some(0)),
                "{name}: {} {:?}",
                w.name,
                m.0.id
            );
            hooks.insert(w.wcid);
        }
    }
    assert_eq!(
        hooks.len(),
        HOOK_WCIDS.len(),
        "every kind of hook is recorded"
    );
}

#[test]
fn opening_a_recorded_wall_hook_lists_at_most_its_one_item() {
    let blobs = corpus::load("house-purchase-and-trade");
    let mut hooks = std::collections::BTreeSet::new();
    let mut opened = Vec::new();
    for b in blobs.iter().filter(|b| b.dir == Dir::S2c) {
        if b.opcode() == OP_ITEM_CREATE_OBJECT {
            let m = read_body::<pyreal_protocol::objects::ItemCreateObject>(b.body()).unwrap();
            if HOOK_WCIDS.contains(&m.0.wdesc.wcid) {
                hooks.insert(m.0.id);
            }
        }
        if let Some((_, _, EV_ON_VIEW_CONTENTS, body)) = b.as_event() {
            let m = read_body::<pyreal_protocol::objects::ItemOnViewContents>(body).unwrap();
            if hooks.contains(&m.container) {
                opened.push(m.contents.len());
            }
        }
    }
    // Opened empty, then with the decoration put on it, twice over.
    assert_eq!(opened, [0, 1, 0, 1]);
}
