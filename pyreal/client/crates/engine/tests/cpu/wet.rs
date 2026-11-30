//! The rain's wet ground: how it soaks and dries, how much each surface takes, and none of it
//! under a roof, indoors or on snow.

use pyreal_engine::asset::material::SurfaceKind;
use pyreal_engine::weather::{soaked, surface_wet, wet_target, DRY_SECONDS, RAIN_WET, WET_SECONDS};

/// The wetness after `seconds` of one-second steps toward `target`, from `wet`.
fn after(mut wet: f32, target: f32, seconds: u32) -> f32 {
    for _ in 0..seconds {
        wet = soaked(wet, target, 1.0);
    }
    wet
}

/// A storm soaks dry ground over a minute, half of it in half a minute, and it dries over four
/// minutes once the rain stops, never past either end.
#[test]
fn the_ground_soaks_over_a_minute_and_dries_over_minutes() {
    let storm = wet_target(1.0, 1.0);
    assert!((storm - 1.0).abs() < 1e-6);
    assert!(
        (after(0.0, storm, 30) - 0.5).abs() < 1e-3,
        "half wet in half a minute"
    );
    assert!(after(0.0, storm, 50) < 1.0, "not yet soaked at 50 s");
    assert!(
        (after(0.0, storm, 60) - 1.0).abs() < 1e-3,
        "soaked in a minute"
    );
    assert!(
        (after(0.0, storm, 600) - 1.0).abs() < 1e-6,
        "never past soaked"
    );
    assert!(
        (after(1.0, 0.0, 120) - 0.5).abs() < 1e-3,
        "half dry in two minutes"
    );
    assert!(after(1.0, 0.0, 200) > 0.0, "still damp at 200 s");
    assert!(after(1.0, 0.0, 240) < 1e-3, "dry in four minutes");
    assert!(after(1.0, 0.0, 900) == 0.0, "never past dry");
    let (mut wet, mut last) = (0.0, 0.0);
    for s in 0..400 {
        wet = soaked(wet, if s < 100 { storm } else { 0.0 }, 1.0);
        if s < 100 {
            assert!(wet >= last, "soaks steadily");
        } else {
            assert!(wet <= last, "dries steadily");
        }
        last = wet;
    }
    const { assert!(DRY_SECONDS > 2.0 * WET_SECONDS) };
}

/// The ground is as wet as the rain is hard: a storm wettest, a day's rain less, the rain in a
/// band of snow less again, and none with none falling.
#[test]
fn the_ground_is_as_wet_as_the_rain_is_hard() {
    assert_eq!(wet_target(0.0, 0.0), 0.0);
    assert!((wet_target(1.0, 0.0) - RAIN_WET).abs() < 1e-6);
    assert!(wet_target(0.5, 0.0) < wet_target(1.0, 0.0));
    assert!(wet_target(1.0, 0.0) < wet_target(1.0, 1.0));
    // A steady day's rain soaks short of a storm, toward its own wetness only.
    let rain = wet_target(1.0, 0.0);
    assert!((after(0.0, rain, 600) - rain).abs() < 1e-6);
}

/// Stone takes the most and metal near it, wood and plain surfaces less, earth, cloth and leaves
/// least, and water, snow, ice and molten rock none.
#[test]
fn hard_surfaces_take_the_most_wet() {
    let share = SurfaceKind::wet_share;
    assert_eq!(share(SurfaceKind::Stone), 1.0);
    assert!(share(SurfaceKind::Metal) < share(SurfaceKind::Stone));
    assert!(share(SurfaceKind::Plain) < share(SurfaceKind::Metal));
    assert!(share(SurfaceKind::Wood) < share(SurfaceKind::Metal));
    for soft in [SurfaceKind::Earth, SurfaceKind::Cloth, SurfaceKind::Foliage] {
        assert!(share(soft) > 0.0 && share(soft) < 0.5, "{soft:?}");
    }
    for none in [
        SurfaceKind::Water,
        SurfaceKind::Snow,
        SurfaceKind::Ice,
        SurfaceKind::Molten,
    ] {
        assert_eq!(share(none), 0.0, "{none:?}");
    }
    // Soaked ground facing the sky: stone well past earth.
    let stone = surface_wet(1.0, share(SurfaceKind::Stone), 1.0, 0.0, 1.0, false);
    let earth = surface_wet(1.0, share(SurfaceKind::Earth), 1.0, 0.0, 1.0, false);
    assert!(stone > 2.0 * earth && earth > 0.0);
}

/// Under a roof, indoors and on snow nothing is wet; a wall takes less than the floor before it,
/// and the edge of a roof's shelter fades between.
#[test]
fn nothing_is_wet_under_a_roof_indoors_or_on_snow() {
    let open = surface_wet(1.0, 1.0, 1.0, 0.0, 1.0, false);
    assert!((open - 1.0).abs() < 1e-6);
    assert_eq!(
        surface_wet(1.0, 1.0, 0.0, 0.0, 1.0, false),
        0.0,
        "under a roof"
    );
    assert_eq!(surface_wet(1.0, 1.0, 1.0, 0.0, 1.0, true), 0.0, "indoors");
    assert_eq!(surface_wet(1.0, 1.0, 1.0, 1.0, 1.0, false), 0.0, "on snow");
    assert_eq!(
        surface_wet(0.0, 1.0, 1.0, 0.0, 1.0, false),
        0.0,
        "dry ground"
    );
    let edge = surface_wet(1.0, 1.0, 0.5, 0.0, 1.0, false);
    assert!(edge > 0.0 && edge < open);
    let wall = surface_wet(1.0, 1.0, 1.0, 0.0, 0.0, false);
    assert!(
        (wall - 0.3).abs() < 1e-6,
        "a wall takes 0.3 of the floor's: {wall}"
    );
}
