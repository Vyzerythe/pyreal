//! The rain's wet ground on Holtburg: the open ground changes as it soaks, while the ground under
//! a roof by the open shed and a room's floor do not.

use glam::{Vec2, Vec3};
use pyreal_engine::weather::Fall;
use pyreal_engine::world::{ground_height, load_area, Area, AssetLoader};
use pyreal_engine::{Camera, Engine, SkyLight};

const SIZE: (u32, u32) = (96, 96);

/// A few frames from `camera` with the ground `wet` (0 to 1) and no puddles, the clock held so
/// the drops and splashes stand still: the last.
fn look(engine: &mut Engine, camera: &Camera, light: &SkyLight, wet: f32) -> Vec<u8> {
    let mut rgba = Vec::new();
    for _ in 0..4 {
        engine.renderer.weather.wet = wet;
        engine.renderer.weather.puddles = 0.0;
        rgba = engine.render_to_rgba(camera, light, SIZE).expect("a frame");
    }
    rgba
}

fn mean_difference(a: &[u8], b: &[u8]) -> f64 {
    let sum: u64 = a
        .iter()
        .zip(b)
        .map(|(x, y)| u64::from(x.abs_diff(*y)))
        .sum();
    #[allow(clippy::cast_precision_loss)]
    let m = sum as f64 / a.len().max(1) as f64;
    m
}

/// Writes `rgba` as `<name>.ppm` into $PYREAL_TEST_OUT, if set.
fn keep(name: &str, rgba: &[u8]) {
    let Some(dir) = std::env::var_os("PYREAL_TEST_OUT") else {
        return;
    };
    let mut out = format!("P6\n{} {}\n255\n", SIZE.0, SIZE.1).into_bytes();
    for p in rgba.as_chunks::<4>().0 {
        out.extend_from_slice(&p[..3]);
    }
    let _ = std::fs::write(std::path::Path::new(&dir).join(format!("{name}.ppm")), out);
}

/// How much soaking the ground changes the view from `camera`, and what two dry views differ by.
fn soaking(engine: &mut Engine, name: &str, camera: &Camera, light: &SkyLight) -> (f64, f64) {
    let dry = look(engine, camera, light, 0.0);
    let dry_again = look(engine, camera, light, 0.0);
    let wet = look(engine, camera, light, 1.0);
    keep(&format!("{name}-dry"), &dry);
    keep(&format!("{name}-wet"), &wet);
    (
        mean_difference(&dry, &wet),
        mean_difference(&dry, &dry_again),
    )
}

/// Looking down from a metre over `p` on Holtburg's ground.
fn down_at(
    store: &pyreal_dat::RetailDatStore,
    region: &pyreal_engine::world::Region,
    p: Vec2,
) -> Camera {
    let z = ground_height(store, region, 0xA9B4, p.x, p.y).expect("the ground");
    Camera {
        position: Vec3::new(p.x, p.y, z + 1.0),
        pitch: -1.5,
        fov_y: 0.7,
        far: 300.0,
        ..Camera::default()
    }
}

#[test]
fn the_rain_wets_the_open_ground_and_not_under_a_roof_or_in_a_room() {
    let store = pyreal_dat::testing::open_store_or_fail();
    let region = pyreal_world_data::landblock::load_region(&store).expect("the region");
    let mut engine = super::engine();
    let mut loader = AssetLoader::default();
    load_area(
        &mut engine,
        &mut loader,
        &store,
        &region,
        Area {
            center: 0xA9B4,
            radius: 0,
        },
    );
    engine.renderer.weather.hard_types = pyreal_engine::weather::hard_types(&region);
    // A fixed exposure: the eye's adaptation runs on the wall clock between frames.
    engine.renderer.exposure = pyreal_engine::post::Exposure::Manual(1.0);
    let light = SkyLight::at(&region, 0, 0.5);
    // The open shed south of the square: rain falling round it, its shelter map drawn.
    let shed = Vec2::new(80.0, 113.0);
    let near = down_at(&store, &region, shed);
    engine.renderer.weather.falls(Fall::Rain, false);
    for _ in 0..8 {
        engine.renderer.clock += 1.0;
        engine.render_to_rgba(&near, &light, SIZE).expect("a frame");
    }
    let at = engine
        .renderer
        .shelter
        .expect("the shelter map is drawn in the rain");
    let ground = |p: Vec2| ground_height(&store, &region, 0xA9B4, p.x, p.y);
    let grid: Vec<Vec2> = (0..=60)
        .flat_map(|j| {
            (0..=60).map(move |i| shed + Vec2::new(i as f32, j as f32) * 0.5 - Vec2::splat(15.0))
        })
        .collect();
    let over = engine
        .renderer
        .weather
        .shelter_heights(&engine.gpu, &at, &grid);
    let roofed = |k: usize| {
        let p = grid[k];
        over[k].zip(ground(p)).is_some_and(|(h, z)| h > z + 2.0)
    };
    // Deep under a roof: roofed a metre and a half round; wholly open: nothing within four metres.
    const SIDE: usize = 61;
    let all_round = |k: usize, reach: usize, f: &dyn Fn(usize) -> bool| {
        let (i, j) = (k % SIDE, k / SIDE);
        i >= reach
            && j >= reach
            && i + reach < SIDE
            && j + reach < SIDE
            && (j - reach..=j + reach).all(|y| (i - reach..=i + reach).all(|x| f(y * SIDE + x)))
    };
    let under = (0..grid.len())
        .find(|&k| all_round(k, 3, &roofed))
        .map(|k| grid[k])
        .expect("ground deep under the shed's roof");
    let open = (0..grid.len())
        .find(|&k| all_round(k, 8, &|k| over[k].is_none()))
        .map(|k| grid[k])
        .expect("open ground near the shed");

    let (wet, floor) = soaking(&mut engine, "open", &down_at(&store, &region, open), &light);
    eprintln!("open ground at {open}: soaked {wet:.2}, two dry frames {floor:.2}");
    assert!(
        wet > floor + 5.0,
        "the open ground soaks: {wet} against {floor}"
    );
    let (wet, floor) = soaking(
        &mut engine,
        "roof",
        &down_at(&store, &region, under),
        &light,
    );
    eprintln!("under the roof at {under}: soaked {wet:.2}, two dry frames {floor:.2}");
    assert!(
        wet < floor + 0.5,
        "the ground under the roof stays dry: {wet} against {floor}"
    );

    // A room of Holtburg's, looking down at its floor from inside it.
    let (id, eye) = engine
        .cells
        .cells()
        .iter()
        .find_map(|c| {
            let v = c.volume.as_ref()?;
            (v.max.z - v.min.z > 2.5)
                .then(|| (c.id, Vec3::new(v.center.x, v.center.y, v.min.z + 1.5)))
        })
        .expect("a room");
    let room = Camera {
        position: eye,
        pitch: -1.4,
        far: 300.0,
        cell: Some(id),
        ..Camera::default()
    };
    let (wet, floor) = soaking(&mut engine, "room", &room, &light);
    eprintln!("in room {id:#X}: soaked {wet:.2}, two dry frames {floor:.2}");
    assert!(
        wet < floor + 0.5,
        "nothing in the room is wet: {wet} against {floor}"
    );
}
