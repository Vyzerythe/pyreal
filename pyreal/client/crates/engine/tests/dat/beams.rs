//! Rods of light are found by their own shape: the K'nath lasers' rod, and no other emitter's.

use std::sync::Arc;

use pyreal_animation::data::AnimAssets;
use pyreal_dat::{DbType, RetailDatStore};
use pyreal_engine::beams::{beam_of, still};
use pyreal_world_data::anim_assets::DatAnimAssets;

/// Every emitter in `store` drawn as a beam: its id and its rod's length at its scale, metres.
fn beams(store: RetailDatStore) -> Vec<(u32, f32)> {
    let store = Arc::new(store);
    let assets = DatAnimAssets::new(Arc::clone(&store));
    store
        .ids_of(DbType::ParticleEmitter)
        .into_iter()
        .filter_map(|id| {
            let e = assets.emitter_info(id)?;
            let gfx = pyreal_engine::particles::sprite_of(&e);
            let b = beam_of(&store, gfx)?;
            still(&e).then_some((id.0, b.half * 2.0 * e.start_scale))
        })
        .collect()
}

/// End of Retail's K'nath lasers (0x320009AE: a 5 m cyan rod at scale 3) are the only beams; the
/// 2005 and launch worlds have none.
#[test]
fn the_knath_lasers_are_the_only_beams() {
    let store = pyreal_dat::testing::open_store_or_fail();
    let colour = beam_of(&store, pyreal_primitives::DataId(0x0100_413F)).map(|b| b.colour);
    assert_eq!(colour, Some(glam::Vec3::new(0.0, 1.0, 1.0)));
    let eor = beams(store);
    assert_eq!(eor.len(), 1, "{eor:?}");
    assert_eq!(eor[0].0, 0x3200_09AE);
    assert!((eor[0].1 - 15.0).abs() < 0.01, "{eor:?}");
    assert!(beams(pyreal_dat::testing::open_classic_store_or_fail()).is_empty());
    assert!(beams(pyreal_dat::testing::open_launch_store_or_fail()).is_empty());
}
