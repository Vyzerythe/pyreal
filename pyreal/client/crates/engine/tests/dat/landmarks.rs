//! The far landmarks chosen from the retail world: by size and degrade, foliage as its far tree
//! card, houses only with every building.

use std::collections::HashMap;

use pyreal_engine::landmarks::{gather, Kind, Rule, Scenery, Sizing, LANDMARK_RADIUS, LEAFY};
use pyreal_primitives::DataId;

/// A mesa north of the stream test's start (0x8764), a pine the scenery places (0x020002D3) and a
/// pair of pines placed only as statics (0x02001C39): the mesa is a landmark under both rules
/// (its grass top is cut-out, under [`LEAFY`]), the pines their cards, and with the rule off none
/// is.
#[test]
fn big_statics_are_landmarks_and_trees_are_their_cards() {
    let store = pyreal_dat::testing::open_store_or_fail();
    let scenery = Scenery::of(&store);
    let rock = DataId(0x0100_46D8);
    let s = Sizing::of(&store, rock);
    assert!(s.radius > LANDMARK_RADIUS && s.leafy < LEAFY, "{s:?}");
    for rule in [Rule::Landmarks, Rule::Buildings] {
        let (kind, reach) = rule
            .choose(s, false, scenery.uses(rock))
            .expect("the mesa is a landmark");
        assert_eq!(kind, Kind::Model);
        assert!(reach > 4000.0, "{reach} m");
    }
    assert_eq!(Rule::Off.choose(s, false, false), None);
    for tree in [DataId(0x0200_02D3), DataId(0x0200_1C39)] {
        let s = Sizing::of(&store, tree);
        let used = scenery.uses(tree);
        assert!(used || s.leafy > LEAFY, "{tree}: {s:?}");
        assert_eq!(
            Rule::Landmarks.choose(s, false, used).map(|(k, _)| k),
            Some(Kind::Card),
            "{tree}"
        );
    }
}

/// Round Holtburg (0xA9B4 and its eight neighbours) the small statics (signs, lamps, fences) are
/// never landmarks; its cottages are only with every building, and every building is then one.
#[test]
fn small_statics_stay_and_houses_come_with_every_building() {
    let store = pyreal_dat::testing::open_store_or_fail();
    let scenery = Scenery::of(&store);
    let mut sizes: HashMap<u32, Sizing> = HashMap::new();
    let (mut small, mut houses, mut every) = (0, 0, 0);
    for bx in 0xA8..=0xAA {
        for by in 0xB3..=0xB5 {
            let id = u16::try_from((bx << 8) | by).expect("a block");
            let did = pyreal_world_data::landblock::lbi_did(id);
            let Ok(bytes) = store.read_typed(pyreal_dat::DbType::Lbi, did) else {
                continue;
            };
            let info: pyreal_assets::LandblockInfo =
                pyreal_assets::Decode::decode_payload_in(store.era_of(did), did, &bytes)
                    .expect("decodes");
            let marks = gather(&store, (bx, by), Rule::Landmarks, &scenery, &mut sizes);
            let all = gather(&store, (bx, by), Rule::Buildings, &scenery, &mut sizes);
            for o in &info.objects {
                let s = sizes
                    .get(&o.id.0)
                    .copied()
                    .unwrap_or_else(|| Sizing::of(&store, o.id));
                if s.radius < 5.0 && s.leafy < LEAFY && !scenery.uses(o.id) {
                    small += 1;
                    assert!(marks.iter().chain(&all).all(|m| m.id != o.id), "{}", o.id);
                }
            }
            houses += info.buildings.len();
            assert!(
                marks.iter().filter(|m| m.building).count() < info.buildings.len().max(1),
                "{id:04X}: not every cottage is a landmark"
            );
            let built = all.iter().filter(|m| m.building).count();
            assert_eq!(built, info.buildings.len(), "{id:04X}: every building");
            every += built;
        }
    }
    assert!(small > 20, "{small} small statics");
    assert!(
        houses > 10 && every == houses,
        "{every} of {houses} buildings"
    );
}

/// Prints what each rule takes over the whole world, with the most common ids: a survey, not a check.
#[test]
#[ignore = "a survey; run by name"]
fn survey_far_landmarks() {
    let store = pyreal_dat::testing::open_store_or_fail();
    let mut sizes: HashMap<u32, Sizing> = HashMap::new();
    let scenery = Scenery::of(&store);
    let (mut all, mut statics, mut buildings, mut cards) = (0usize, 0usize, 0usize, 0usize);
    let mut by_id: HashMap<u32, (usize, bool)> = HashMap::new();
    let mut first_at: HashMap<u32, (i32, i32)> = HashMap::new();
    let mut per_block: Vec<((i32, i32), usize, usize)> = Vec::new();
    for bx in 0..=0xFE {
        for by in 0..=0xFE {
            let every = gather(&store, (bx, by), Rule::Buildings, &scenery, &mut sizes);
            let big = gather(&store, (bx, by), Rule::Landmarks, &scenery, &mut sizes);
            all += every.iter().filter(|l| l.kind == Kind::Model).count();
            cards += big.iter().filter(|l| l.kind == Kind::Card).count();
            for l in big.iter().filter(|l| l.kind == Kind::Model) {
                if l.building {
                    buildings += 1;
                } else {
                    statics += 1;
                }
                by_id.entry(l.id.0).or_insert((0, l.building)).0 += 1;
                first_at.entry(l.id.0).or_insert((bx, by));
            }
            if !every.is_empty() {
                per_block.push(((bx, by), big.len(), every.len()));
            }
        }
    }
    println!("landmarks: {statics} statics, {buildings} buildings, {cards} cards; with every building {all}");
    let mut ids: Vec<_> = by_id.into_iter().collect();
    ids.sort_by_key(|(_, (n, _))| std::cmp::Reverse(*n));
    for (id, (n, b)) in ids.iter().take(60) {
        let s = sizes[id];
        println!(
            "{id:08X} x{n} building={b} radius={:.1} reach={:.0} leafy={:.2}",
            s.radius, s.reach, s.leafy
        );
    }
    let mut big: Vec<_> = first_at.iter().collect();
    big.sort_by(|a, b| sizes[b.0].radius.total_cmp(&sizes[a.0].radius));
    for (id, b) in big.iter().take(40) {
        println!(
            "big {id:08X} radius={:.0} at {:02X}{:02X}",
            sizes[id].radius, b.0, b.1
        );
    }
    per_block.sort_by_key(|(_, big, _)| std::cmp::Reverse(*big));
    for (b, big, every) in per_block.iter().take(15) {
        println!(
            "block {:02X}{:02X}: {big} landmarks, {every} with buildings",
            b.0, b.1
        );
    }
    let mut radii: Vec<f32> = sizes.values().map(|s| s.radius).collect();
    radii.sort_by(f32::total_cmp);
    println!("{} distinct objects", radii.len());
    let mut leafy: Vec<_> = sizes.iter().filter(|(_, s)| s.radius > 20.0).collect();
    leafy.sort_by(|a, b| b.1.leafy.total_cmp(&a.1.leafy));
    for (id, s) in leafy.iter().take(60) {
        println!(
            "leafy {id:08X} {:.2} radius {:.0} scenery {}",
            s.leafy,
            s.radius,
            scenery.uses(DataId(**id))
        );
    }
    for bx in 0x86..=0x8A {
        for by in 0x63..=0x67 {
            for l in gather(&store, (bx, by), Rule::Landmarks, &scenery, &mut sizes) {
                let s = sizes[&l.id.0];
                println!(
                    "near the mesas {bx:02X}{by:02X} {:08X} at {:?} radius={:.0} reach={:.0}",
                    l.id.0, l.at.translation, s.radius, l.reach
                );
            }
        }
    }
}
