//! The camera's viewer sphere passes through a spell projectile in flight, scaled or not, and
//! stops at one that has landed.
//! Fixture: synthetic state, geometry and reference vectors.

use std::sync::Arc;

use pyreal_physics::geom::Sphere;
use pyreal_physics::{globals, PhysHandle, PhysicsState, PhysicsWorld, SetupGeometry};
use pyreal_primitives::{Frame, LandblockId, ObjectId, Position, Quat, Vec3};

use crate::common::physics_fixture::{flat_world, player_geometry};

/// A ring piece's state word as the server sends it: `INELASTIC | LIGHTING_ON | PATHCLIPPED |
/// ALIGNPATH | MISSILE | REPORT_COLLISIONS`.
const RING_PIECE: u32 = 0x0002_0B48;

fn at(x: f32, y: f32, z: f32) -> Position {
    let mut c = LandblockId::new(0xA9, 0xB4).cell(1);
    let mut origin = Vec3::new(x, y, z);
    pyreal_physics::landdefs::adjust_to_outside(&mut c, &mut origin);
    Position::new(c, Frame::new(Vec3::new(x, y, z), Quat::IDENTITY))
}

fn place(w: &mut PhysicsWorld, id: u32, g: Arc<SetupGeometry>, pos: Position) -> PhysHandle {
    let h = w.create(ObjectId(id), g, true);
    w.enter_cell(h, pos.cell);
    w.get_mut(h).expect("live").position = pos;
    w.calc_cross_cells(h, false);
    h
}

/// The ring setups' one sphere: radius 0.2 about the origin.
fn ring_geometry() -> Arc<SetupGeometry> {
    Arc::new(SetupGeometry {
        spheres: vec![Sphere::new(Vec3::ZERO, 0.2)],
        sorting_sphere: Sphere::new(Vec3::ZERO, 0.2),
        radius: 0.283,
        height: 0.4,
        allow_free_heading: true,
        ..SetupGeometry::default()
    })
}

/// Where the viewer ends, swept from over the player to 4 m behind a ring piece at `scale`.
fn viewer_end(scale: f32, state: u32) -> f32 {
    let mut w = flat_world();
    let player = place(&mut w, 1, player_geometry(), at(100.0, 100.0, 20.0));
    let piece = place(&mut w, 2, ring_geometry(), at(98.0, 100.0, 21.5));
    {
        let o = w.get_mut(piece).expect("live");
        o.state = PhysicsState(state);
        o.scale = scale;
    }
    let from = at(100.0, 100.0, 21.5);
    let to = at(96.0, 100.0, 21.5);
    let t = w
        .sweep_sphere(
            player,
            globals::VIEWER_OBJECT_INFO_STATE,
            Sphere::new(Vec3::ZERO, globals::VIEWER_SPHERE_RADIUS),
            from.cell,
            &from,
            &to,
        )
        .expect("the viewer sweep completes");
    t.sphere_path.curr_pos.frame.origin.x
}

#[test]
fn the_viewer_passes_a_ring_piece_in_flight_at_any_scale() {
    for scale in [1.0, 0.5, 0.4] {
        let x = viewer_end(scale, RING_PIECE);
        assert!(x < 96.01, "scale {scale}: the viewer stopped at x = {x}");
        // The control: the same piece once it has landed is solid.
        let landed = viewer_end(scale, RING_PIECE & PhysicsState::MISSILE_CLEAR_MASK);
        assert!(
            landed > 98.0,
            "scale {scale}: a landed piece let the viewer through"
        );
    }
}
