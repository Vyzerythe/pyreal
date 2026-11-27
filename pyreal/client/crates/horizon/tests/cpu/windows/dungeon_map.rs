//! The Map window in a dungeon: a World tab and a Dungeon tab, opened on the dungeon, unless the
//! world turns the dungeon map off; and the dungeon's floors read from each era's data.

use pyreal_horizon::ui::dungeon::read_floors;
use pyreal_horizon::ui::game::GameState;
use pyreal_horizon::ui::panels::WindowId;

use crate::Harness;

/// Holtburg Dungeon's landblock, and its first room.
const HOLTBURG_DUNGEON: u16 = 0x01F6;

fn in_the_dungeon() -> GameState {
    GameState {
        in_world: true,
        name: "Tester".into(),
        address: "test:1".into(),
        in_dungeon: true,
        cell: Some(u32::from(HOLTBURG_DUNGEON) << 16 | 0x0100),
        local: Some((50.0, -100.0, -12.0)),
        ..GameState::default()
    }
}

#[test]
fn the_map_opens_on_the_dungeon_tab_in_a_dungeon_and_on_the_world_outside() {
    let mut h = Harness::new(Default::default());
    let mut state = in_the_dungeon();
    h.frame(&state);
    h.ui.windows.open(WindowId::Map, 0.0);
    h.frame(&state);
    h.frame(&state);
    assert!(h.ui.windows.dungeon.showing);
    // The world's picture is not drawn under the dungeon's.
    assert_eq!(h.ui.windows.map_picture, None);
    state.in_dungeon = false;
    state.cell = Some(0xA9B4_0003);
    h.frame(&state);
    h.frame(&state);
    assert!(!h.ui.windows.dungeon.showing);
    assert!(h.ui.windows.map_picture.is_some());
}

#[test]
fn a_world_that_turns_the_dungeon_map_off_keeps_the_world_tab_alone() {
    use pyreal_plugin_api::{FeatureRule, WorldPolicy};
    let mut h = Harness::new(Default::default());
    let mut state = in_the_dungeon();
    let mut policy = WorldPolicy::published(std::collections::BTreeMap::new());
    policy
        .features
        .insert("dungeon_map".into(), FeatureRule::Deny);
    state.world_policy = std::sync::Arc::new(policy);
    h.frame(&state);
    h.ui.windows.open(WindowId::Map, 0.0);
    h.frame(&state);
    h.frame(&state);
    assert!(!h.ui.windows.dungeon.showing);
    assert!(h.ui.windows.map_picture.is_some());
}

/// Holtburg Dungeon's floors in one era's data: several levels, each with floor.
fn holtburg_dungeon_reads(store: &pyreal_dat::RetailDatStore, era: &str) {
    let floors = read_floors(store, HOLTBURG_DUNGEON, 0x0100)
        .unwrap_or_else(|| panic!("Holtburg Dungeon's rooms read in the {era} data"));
    assert!(
        floors.levels.len() >= 2,
        "{era}: {} levels",
        floors.levels.len()
    );
    let (w, s, e, n) = floors.bounds;
    assert!(e - w > 20.0 && n - s > 20.0, "{era}: {:?}", floors.bounds);
    let (_, (pw, ph)) = floors.scale();
    assert!(pw <= 1700 && ph <= 1700, "{era}: {pw}x{ph}");
}

#[test]
#[ignore = "reads the End of Retail, February 2005 and 1999 data: PYREAL_TEST_DAT_DIR and the others"]
fn holtburg_dungeon_s_floors_read_in_every_era_s_data() {
    use pyreal_dat::testing as dats;
    holtburg_dungeon_reads(&dats::open_store_or_fail(), "End of Retail");
    holtburg_dungeon_reads(&dats::open_classic_store_or_fail(), "February 2005");
    holtburg_dungeon_reads(&dats::open_launch_store_or_fail(), "1999");
}
