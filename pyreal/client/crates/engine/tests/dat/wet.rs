//! The rain's hard ground: the terrain types it wets most.

use pyreal_world_data::landblock::load_region;

/// Rock, obsidian, lava rock and the road are hard; grass, dirt, sand (rock-strewn too), snow,
/// ice and water are not.
#[test]
fn the_rain_wets_rock_and_road_hardest() {
    let store = pyreal_dat::testing::open_store_or_fail();
    let region = load_region(&store).expect("the region");
    let hard = pyreal_engine::weather::hard_types(&region);
    let named = |name: &str| {
        let k = region
            .terrain_types
            .iter()
            .take(32)
            .position(|t| t.terrain_name.eq_ignore_ascii_case(name))
            .unwrap_or_else(|| panic!("terrain type {name}"));
        hard & (1 << k) != 0
    };
    for name in [
        "BarrenRock",
        "SemiBarrenRock",
        "SedimentaryRock",
        "ObsidianPlain",
    ] {
        assert!(named(name), "{name} is hard ground");
    }
    for name in [
        "Grassland",
        "LushGrass",
        "PackedDirt",
        "MudRichDirt",
        "sand-yellow",
        "sand-rockStrewn",
        "forestfloor",
        "Snow",
        "Ice",
    ] {
        assert!(!named(name), "{name} is soft ground");
    }
}
