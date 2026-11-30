//! The far landmarks streamed with the land: each far block's are placed while it is in the far
//! terrain's reach and outside the placed square, and taken out when it leaves or its own statics
//! come in; walking a block on hands the blocks left behind to their landmarks in the same switch.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use glam::Vec2;
use pyreal_engine::landmarks::{gather, seen, tree_reach, Kind, Rule, Scenery};
use pyreal_engine::stream::Stream;
use pyreal_engine::world::AssetLoader;

/// A block with retail rock formations a few blocks north of it.
const START: (i32, i32) = (0x88, 0x60);
const FAR: i32 = 6;

/// The landmarks each far block round `c` should draw under `rule` with no pack (no cards):
/// those within their reach of `c`'s middle, for blocks in `far` and outside the square of
/// `radius`.
fn expected(
    store: &pyreal_dat::RetailDatStore,
    c: (i32, i32),
    radius: i32,
    far: i32,
    rule: Rule,
) -> BTreeMap<(i32, i32), usize> {
    let mut sizes = HashMap::new();
    let scenery = Scenery::of(store);
    let mut out = BTreeMap::new();
    for bx in c.0 - far..=c.0 + far {
        for by in c.1 - far..=c.1 + far {
            if (bx - c.0).abs().max((by - c.1).abs()) <= radius {
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            let offset = Vec2::new((bx - c.0) as f32, (by - c.1) as f32) * 192.0;
            let n = gather(store, (bx, by), rule, &scenery, &mut sizes)
                .iter()
                .filter(|m| m.kind == Kind::Model)
                .filter(|m| {
                    let at = offset + m.at.translation.truncate();
                    seen(
                        m,
                        at.distance(Vec2::splat(96.0)),
                        far,
                        tree_reach(radius, far),
                    )
                })
                .count();
            if n > 0 {
                out.insert((bx, by), n);
            }
        }
    }
    out
}

fn drawn(stream: &Stream) -> BTreeMap<(i32, i32), usize> {
    stream.landmark_blocks().filter(|(_, n)| *n > 0).collect()
}

/// Round the rock formations the far blocks draw the landmarks the rule chooses within their reach, none of
/// the square's blocks draws any, and a block east the blocks left behind draw theirs as soon as
/// the switch is made; with the rule off, none.
#[test]
fn far_landmarks_come_and_go_with_their_blocks() {
    let (store, region) = super::stream::setup();
    let mut engine = super::engine();
    let mut loader = AssetLoader::default();
    let mut stream = Stream::new(Arc::clone(&store), Arc::clone(&region), 1, FAR, &loader);
    assert_eq!(stream.landmarks, Rule::Landmarks);
    let eye = Vec2::new(96.0, 96.0);
    stream.finish(&mut engine, &mut loader, START, eye);
    let want = expected(&store, START, 1, FAR, Rule::Landmarks);
    assert!(want.len() >= 3, "landmarks round the start: {want:?}");
    assert_eq!(drawn(&stream), want);
    assert_eq!(stream.stats.landmarks, want.values().sum::<usize>());
    // A block east: the square's switch hands the blocks left behind to their landmarks at once.
    let next = (START.0 + 1, START.1);
    super::stream::settle(
        &mut stream,
        &mut engine,
        &mut loader,
        next,
        Vec2::new(40.0, 96.0),
    );
    let left: Vec<(i32, i32)> = (START.1 - 1..=START.1 + 1)
        .map(|y| (START.0 - 1, y))
        .collect();
    let after = expected(&store, next, 1, FAR, Rule::Landmarks);
    let now = drawn(&stream);
    for b in left.iter().filter(|b| after.contains_key(b)) {
        assert_eq!(now.get(b), after.get(b), "block {b:?} just left the square");
    }
    for b in stream.blocks() {
        assert!(
            !now.contains_key(&b),
            "block {b:?} of the square draws no landmark"
        );
    }
    stream.finish(&mut engine, &mut loader, next, Vec2::new(40.0, 96.0));
    assert_eq!(drawn(&stream), after);
    // Every building as well draws more.
    let mut engine = super::engine();
    let mut loader = AssetLoader::default();
    let mut stream = Stream::new(Arc::clone(&store), Arc::clone(&region), 1, FAR, &loader);
    stream.landmarks = Rule::Buildings;
    stream.finish(&mut engine, &mut loader, START, eye);
    let every = expected(&store, START, 1, FAR, Rule::Buildings);
    assert_eq!(drawn(&stream), every);
    assert!(every.values().sum::<usize>() > want.values().sum::<usize>());
    // Off draws none.
    let mut engine = super::engine();
    let mut loader = AssetLoader::default();
    let mut stream = Stream::new(store, region, 1, FAR, &loader);
    stream.landmarks = Rule::Off;
    stream.finish(&mut engine, &mut loader, START, eye);
    assert_eq!(stream.landmark_blocks().count(), 0);
}
