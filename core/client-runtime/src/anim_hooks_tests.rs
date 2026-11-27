use std::sync::Arc;

use pyreal_dat::RetailDatStore;
use pyreal_physics::math::V3 as _;
use pyreal_primitives::{LocalTime, ObjectId, Vec3};

use crate::world_state::WorldState;

/// Holtburg with the player's body in it, stepped a frame at a time as the client steps it,
/// the chase camera last.
struct Holtburg {
    store: Arc<RetailDatStore>,
    cfg: crate::scene::SceneConfig,
    ws: WorldState,
    residency: crate::world_build::BlockResidency,
    stream: crate::objects::ObjectStream,
    counters: crate::world_objects::ObjectCounters,
    stats: crate::world_step::StepCounters,
    now: f64,
}

impl Holtburg {
    fn new() -> Self {
        let store = Arc::new(pyreal_dat::testing::open_store().unwrap_or_else(|| {
            panic!(
                "the retail dats are this test's oracle and they are not under {}",
                pyreal_dat::testing::dat_dir().display()
            )
        }));
        let cfg = crate::scene::SceneConfig {
            landblock: 0xA9B4,
            character: true,
            ..crate::scene::SceneConfig::default()
        };
        let (ws, residency) = crate::world_build::load(&store, &cfg).expect("the world loads");
        let mut h = Self {
            store,
            cfg,
            ws,
            residency,
            stream: crate::objects::ObjectStream::new(),
            counters: crate::world_objects::ObjectCounters::default(),
            stats: crate::world_step::StepCounters::default(),
            now: 1.0,
        };
        for _ in 0..30 {
            h.frame();
        }
        h
    }

    fn frame(&mut self) {
        self.now += 1.0 / 30.0;
        crate::world_objects::sync_objects(
            &mut self.ws,
            &self.store,
            &self.cfg,
            &mut self.stream,
            &mut self.counters,
            &mut crate::world_objects::NoAppearance,
        )
        .expect("the objects synchronise");
        if let Some(c) = self.ws.character.as_mut() {
            self.stream
                .sync_physics_at(&self.store, &mut c.world, LocalTime(self.now));
        }
        crate::world_step::update(
            &mut self.ws,
            &mut self.residency,
            &self.cfg,
            crate::camera::CameraInput::default(),
            crate::character::CharacterInput::default(),
            LocalTime(self.now),
            1.0 / 30.0,
            &mut self.stats,
        );
        if let Some(c) = self.ws.character.as_mut() {
            c.update_camera(
                crate::camera::CameraInput::default(),
                LocalTime(self.now),
                1.0 / 30.0,
            );
        }
        self.residency.stream(&mut self.ws, &self.store, &self.cfg);
    }

    fn sweeps_blocked(&self) -> u64 {
        self.ws
            .character
            .as_ref()
            .expect("the body")
            .camera
            .stats
            .sweeps_blocked
    }
}

/// A Frost Ring piece is sent at scale 0.4 and its setup's default script doubles it on the spot.
/// The server spaces the ring around the caster by the sent scale, so the piece must keep that
/// collision size: it flies off as a missile and the camera behind the player passes it.
#[test]
#[cfg_attr(
    not(feature = "retail-dats"),
    ignore = "reads the retail dats: --features retail-dats"
)]
fn a_ring_piece_its_script_doubles_flies_clear_and_the_camera_passes_it() {
    use pyreal_protocol::types::physicsdesc::flags;

    const PIECE: ObjectId = ObjectId(0x8300_0601);
    /// The Frost Ring piece's setup and the scale its weenie is sent at.
    const FROST_RING: u32 = 0x0200_0883;
    const SENT_SCALE: f32 = 0.4;
    /// The state word the server flies a ring piece in, missile bit and all.
    const RING_PIECE: u32 = 0x0002_0B48;

    let mut h = Holtburg::new();
    let (at, pivot, eye, caster_radius) = {
        let c = h.ws.character.as_ref().expect("the body");
        let body = c.world.get(c.handle).expect("the body's physics");
        let state = crate::camera::pivot_state(&c.world, c.handle).expect("the body's pivot");
        (
            body.position,
            c.camera.manager.query_pivot_position(&state).frame.origin,
            c.camera.sought.frame.origin,
            body.geometry.spheres[0].radius * body.scale,
        )
    };
    let blocked_before = h.sweeps_blocked();
    for _ in 0..10 {
        h.frame();
    }
    assert_eq!(
        h.sweeps_blocked(),
        blocked_before,
        "the open-air control was blocked"
    );

    // The server's ring distance from the caster, on the camera's path so a piece left
    // there would block it; the piece flies out along the path.
    let piece_radius = 0.2 * SENT_SCALE;
    let out = 1.2 * (caster_radius + piece_radius);
    let path = eye.sub(pivot);
    let reach = Vec3::new(path.x, path.y, 0.0).mag2().sqrt();
    let behind = Vec3::new(path.x, path.y, 0.0).mul(1.0 / reach);
    let mut spawn = at;
    spawn.frame.origin = pivot.add(path.mul(out / reach));
    spawn.frame.rotation = pyreal_primitives::Quat::IDENTITY;
    let payload = pyreal_protocol::objects::ObjectCreatePayload {
        id: PIECE,
        physicsdesc: pyreal_protocol::types::PhysicsDesc {
            bitfield: flags::POSITION | flags::SETUP | flags::OBJSCALE | flags::VELOCITY,
            state: RING_PIECE,
            setup_id: Some(FROST_RING),
            object_scale: Some(SENT_SCALE),
            velocity: Some(behind.mul(2.0).into()),
            position: Some(pyreal_protocol::types::PositionWire {
                objcell_id: spawn.cell.0,
                frame: pyreal_protocol::types::Frame {
                    origin: spawn.frame.origin.into(),
                    orientation: spawn.frame.rotation.into(),
                },
            }),
            timestamps: pyreal_protocol::types::PhysicsTimestamps {
                instance: 1,
                ..pyreal_protocol::types::PhysicsTimestamps::default()
            },
            ..pyreal_protocol::types::PhysicsDesc::default()
        },
        ..Default::default()
    };
    let body = pyreal_protocol::write_body(&pyreal_protocol::objects::ItemCreateObject(payload))
        .expect("encode");
    h.stream.apply_event(
        &pyreal_client_net::client_session::SessionEvent::WorldObject {
            opcode: pyreal_protocol::Opcode::ITEM_CREATE_OBJECT,
            body,
        },
        LocalTime(h.now),
    );
    let blocked_before = h.sweeps_blocked();
    for _ in 0..30 {
        h.frame();
    }

    let drawn =
        h.ws.objects
            .get(&PIECE)
            .expect("the piece is made")
            .sim
            .driver
            .borrow()
            .scale;
    let c = h.ws.character.as_ref().expect("the body");
    let piece = c
        .world
        .by_object_id(PIECE)
        .and_then(|p| c.world.get(p))
        .expect("the piece has a body");
    let flown = piece
        .position
        .frame
        .origin
        .sub(spawn.frame.origin)
        .mag2()
        .sqrt();
    assert!(
        (drawn - 2.0).abs() < 1e-6,
        "the default script draws the piece doubled: {drawn}"
    );
    assert!(
        (piece.scale - SENT_SCALE).abs() < 1e-6,
        "the piece collides at the scale it was sent: {}",
        piece.scale
    );
    assert!(piece.state.is_missile(), "the piece is still in flight");
    assert!(flown > 1.5, "the piece flew {flown} m from its caster");
    assert_eq!(
        h.sweeps_blocked(),
        blocked_before,
        "the camera stopped at the ring piece"
    );
}
