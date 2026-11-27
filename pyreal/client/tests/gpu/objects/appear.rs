//! Objects ease into view when they come while the character plays, and not when they come with
//! the land at log-in; a missile the server deletes in flight goes as a ghost, and one that hit
//! does not. Fixture: the retail dats and a graphics device.

use std::time::{Duration, Instant};

use pyreal_client::app::App;
use pyreal_client_net::client_session::SessionEvent;
use pyreal_client_runtime::config::Config;
use pyreal_client_runtime::scene::SceneConfig;
use pyreal_engine::appear::{Show, ARRIVAL_QUIET, VANISH_SECONDS};
use pyreal_primitives::{LocalTime, ObjectId, Quat, Vec3};
use pyreal_protocol::objects::{
    ItemCreateObject, ItemDeleteObject, ItemSetState, ObjectCreatePayload,
};
use pyreal_protocol::types::physicsdesc::flags;
use pyreal_protocol::Message;

use crate::common::gpu_lock;

/// The academy door's setup, and Flame Bolt's.
const DOOR: u32 = 0x0200_05DA;
const BOLT: u32 = 0x0200_040D;
/// `PhysicsState`'s missile, no-draw and ethereal bits.
const MISSILE: u32 = 0x40;
const NODRAW: u32 = 0x20;
const ETHEREAL: u32 = 0x4;

fn app() -> App {
    let mut app = App::new(Config {
        headless: true,
        width: 320,
        height: 240,
        sound: false,
        ui: false,
        dat_dir: pyreal_dat::testing::dat_dir(),
        ..Default::default()
    })
    .expect("a headless App over the retail dats");
    app.load_static_scene(SceneConfig {
        character: true,
        land_radius: 1,
        scenery_radius: 0,
        ..Default::default()
    })
    .expect("real terrain and a body");
    app
}

/// Server object `id` of `setup` with state word `state`, `ahead` metres in front of the camera.
fn create(app: &mut App, id: ObjectId, setup: u32, state: u32, ahead: f32) {
    let (block, camera) = {
        let w = app.world_state().expect("a world");
        (
            w.viewer_block().expect("the viewer block"),
            w.camera.frame(),
        )
    };
    let mut p = ObjectCreatePayload {
        id,
        ..Default::default()
    };
    p.physicsdesc.bitfield |= flags::SETUP | flags::POSITION;
    p.physicsdesc.setup_id = Some(setup);
    p.physicsdesc.state = state;
    p.physicsdesc.position = Some(pyreal_protocol::types::PositionWire {
        objcell_id: (u32::try_from(block.0).expect("a block") << 24)
            | (u32::try_from(block.1).expect("a block") << 16)
            | 1,
        frame: pyreal_protocol::types::Frame {
            origin: pyreal_physics::math::localtoglobal(&camera, Vec3::new(0.0, ahead, -1.0))
                .into(),
            orientation: Quat::IDENTITY.into(),
        },
    });
    p.physicsdesc.timestamps.instance = 1;
    app.probe_mut().objects_mut().apply_event(
        &SessionEvent::WorldObject {
            opcode: ItemCreateObject::OPCODE,
            body: pyreal_protocol::write_body(&ItemCreateObject(p)).expect("a create"),
        },
        LocalTime(1.0),
    );
}

fn showing(app: &App, id: ObjectId) -> Option<Show> {
    app.renderer().bridge.as_ref()?.showing(id)
}

/// Frames until `done` says so, at most `most`; whether it did.
fn frames_until(app: &mut App, most: Duration, mut done: impl FnMut(&App) -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < most {
        assert!(app.frame());
        if done(app) {
            return true;
        }
    }
    false
}

#[test]
fn what_comes_with_the_land_shows_at_once_and_what_comes_later_eases_in() {
    let _gpu = gpu_lock();
    let mut app = app();
    for _ in 0..4 {
        assert!(app.frame());
    }
    // A create with the log-in's land: drawn whole from its first frame.
    let early = ObjectId(0x7000_0050);
    create(&mut app, early, DOOR, 0, 8.0);
    assert!(app.frame());
    assert_eq!(
        showing(&app, early),
        Some(Show::Whole),
        "log-in objects do not ease in"
    );

    // Past the quiet after the land loaded, a create eases in, and is whole in its time.
    let quiet = Duration::from_secs_f64(ARRIVAL_QUIET + 0.3);
    let _ = frames_until(&mut app, quiet, |_| false);
    let later = ObjectId(0x7000_0051);
    create(&mut app, later, DOOR, 0, 6.0);
    assert!(app.frame());
    let first = showing(&app, later);
    assert!(
        matches!(first, Some(Show::Coming { .. })),
        "a create while playing eases in: {first:?}"
    );
    assert!(first.is_some_and(|s| s.left_out() > 0.3), "{first:?}");
    let start = Instant::now();
    assert!(
        frames_until(&mut app, Duration::from_secs(3), |a| {
            showing(a, later) == Some(Show::Whole)
        }),
        "whole in its time"
    );
    // The bridge's clock is the frames' own, each step at most a quarter second.
    assert!(
        start.elapsed() >= Duration::from_millis(300),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(showing(&app, early), Some(Show::Whole));
}

/// A spell that missed is deleted in flight: it goes as a ghost.
#[test]
fn a_missile_deleted_in_flight_goes_as_a_ghost() {
    let _gpu = gpu_lock();
    let mut app = app();
    for _ in 0..4 {
        assert!(app.frame());
    }
    let bolt = ObjectId(0x7000_0060);
    create(&mut app, bolt, BOLT, MISSILE, 6.0);
    assert!(app.frame());
    assert!(showing(&app, bolt).is_some(), "the bolt is drawn");
    app.probe_mut().objects_mut().apply_event(
        &SessionEvent::WorldObject {
            opcode: ItemDeleteObject::OPCODE,
            body: pyreal_protocol::write_body(&ItemDeleteObject {
                id: bolt,
                instance_sequence: 1,
            })
            .expect("a delete"),
        },
        LocalTime(2.0),
    );
    assert!(app.frame());
    let bridge = app.renderer().bridge.as_ref().expect("a bridge");
    assert_eq!(bridge.showing(bolt), None, "the world let it go");
    assert_eq!(bridge.number_of(bolt), None, "nothing can pick it");
    assert_eq!(bridge.ghosts(), 1, "drawn on as a ghost");
    let most = Duration::from_secs_f32(VANISH_SECONDS + 2.0);
    assert!(
        frames_until(&mut app, most, |a| a
            .renderer()
            .bridge
            .as_ref()
            .is_some_and(|b| b.ghosts() == 0)),
        "the ghost goes once its model has dissolved"
    );
}

/// A spell that hits is hidden by its impact (the server's state word with no-draw, beside its
/// Explode script) before its delete, and ends as it did: no ghost.
#[test]
fn a_missile_that_hit_goes_at_its_delete() {
    let _gpu = gpu_lock();
    let mut app = app();
    for _ in 0..4 {
        assert!(app.frame());
    }
    let bolt = ObjectId(0x7000_0061);
    create(&mut app, bolt, BOLT, MISSILE, 6.0);
    assert!(app.frame());
    let timestamps = pyreal_protocol::types::physicsdesc::PhysicsEventStamp {
        instance: 1,
        event: 1,
    };
    app.probe_mut().objects_mut().apply_event(
        &SessionEvent::WorldObject {
            opcode: ItemSetState::OPCODE,
            body: pyreal_protocol::write_body(&ItemSetState {
                state: MISSILE | NODRAW | ETHEREAL,
                id: bolt,
                timestamps,
            })
            .expect("a state"),
        },
        LocalTime(2.0),
    );
    assert!(app.frame());
    app.probe_mut().objects_mut().apply_event(
        &SessionEvent::WorldObject {
            opcode: ItemDeleteObject::OPCODE,
            body: pyreal_protocol::write_body(&ItemDeleteObject {
                id: bolt,
                instance_sequence: 1,
            })
            .expect("a delete"),
        },
        LocalTime(3.0),
    );
    assert!(app.frame());
    let bridge = app.renderer().bridge.as_ref().expect("a bridge");
    assert_eq!(bridge.showing(bolt), None, "the world let it go");
    assert_eq!(bridge.ghosts(), 0, "a missile that hit leaves no ghost");
}
