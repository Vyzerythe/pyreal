//! The sky's line from each pixel: worked out in `f32` from the point at infinity it holds to the
//! exact line however far the eye is from the scene's origin, through every jitter offset; from a
//! point on the near plane less the eye it shook the sky by pixels.

use glam::{DMat4, DVec3, DVec4, Mat4, Vec2, Vec3, Vec4};
use pyreal_engine::camera::Camera;
use pyreal_engine::renderer::source;
use pyreal_engine::temporal::{jitter, jitter_matrix, JITTER_PHASES};
use pyreal_primitives::num::math::sin_cos;

/// The report's window.
const SIZE: (u32, u32) = (3456, 2104);

fn camera(at: Vec3) -> Camera {
    Camera {
        position: at,
        yaw: -4.016_978_7,
        pitch: 0.775,
        fov_y: 58.343_605_f32.to_radians(),
        ..Camera::default()
    }
}

/// The exact line through `ndc` of the unjittered picture.
fn exact(c: &Camera, aspect: f64, ndc: Vec2) -> DVec3 {
    let p = c.position.as_dvec3();
    let (sy, cy) = sin_cos(f64::from(c.yaw));
    let (sp, cp) = sin_cos(f64::from(c.pitch));
    let view = DMat4::look_to_rh(p, DVec3::new(-sy * cp, cy * cp, sp), DVec3::Z);
    let proj =
        DMat4::perspective_infinite_reverse_rh(f64::from(c.fov_y), aspect, f64::from(c.near));
    let h = (proj * view).inverse() * DVec4::new(f64::from(ndc.x), f64::from(ndc.y), 0.5, 1.0);
    (h.truncate() / h.w - p).normalize()
}

/// `common.wgsl`'s `view_line`.
fn view_line(inv: Mat4, _eye: Vec3, ndc: Vec2) -> Vec3 {
    (inv * Vec4::new(ndc.x, ndc.y, 0.0, 1.0))
        .truncate()
        .normalize()
}

/// The near plane's point less the eye, as the sky's passes worked it out before.
fn through_near(inv: Mat4, eye: Vec3, ndc: Vec2) -> Vec3 {
    let h = inv * Vec4::new(ndc.x, ndc.y, 1.0, 1.0);
    (h.truncate() / h.w - eye).normalize()
}

/// The largest error over a grid of pixels and the jitter's offsets, in pixels.
fn worst(at: Vec3, line: impl Fn(Mat4, Vec3, Vec2) -> Vec3) -> f64 {
    let c = camera(at);
    #[allow(clippy::cast_precision_loss)]
    let aspect = SIZE.0 as f32 / SIZE.1 as f32;
    let pixel = f64::from(c.fov_y) / f64::from(SIZE.1);
    let mut most = 0.0f64;
    for n in 0..JITTER_PHASES {
        let j = jitter(n, SIZE);
        let inv = (jitter_matrix(j) * c.view_projection(aspect)).inverse();
        for gy in 0..9 {
            for gx in 0..9 {
                #[allow(clippy::cast_precision_loss)]
                let ndc = Vec2::new(gx as f32 / 4.0 - 1.0, gy as f32 / 4.0 - 1.0) * 0.95;
                // The jittered picture's `ndc` looks along the plain one's `ndc - j`.
                let want = exact(&c, f64::from(aspect), ndc - j);
                let got = line(inv, c.position, ndc).as_dvec3();
                most = most.max(want.angle_between(got) / pixel);
            }
        }
    }
    most
}

/// Within a twentieth of a pixel ten kilometres from the origin; the near plane's way was pixels
/// off a few hundred metres out (1.3 at 300 m, 36 at 10 km), and differently at each offset.
#[test]
fn the_sky_line_holds_through_the_jitter_far_from_the_origin() {
    for d in [0.0, 300.0, 1000.0, 10_000.0] {
        let at = Vec3::new(d, d * 0.6, 78.3);
        let e = worst(at, view_line);
        assert!(e < 0.05, "{d} m: {e:.3} pixels");
    }
    let old = worst(Vec3::new(300.0, 180.0, 78.3), through_near);
    assert!(old > 0.5, "the near plane's way: {old:.3} pixels");
}

/// The sky's passes take their line from `view_line`, never a near-plane point less the eye.
#[test]
fn the_sky_passes_take_the_line_from_infinity() {
    for (name, wgsl) in [
        ("gbuffer", source::gbuffer()),
        ("lighting", source::lighting()),
        ("clouds", source::clouds()),
        ("cloud history", source::cloud_resolve()),
    ] {
        assert!(wgsl.contains("view_line("), "{name}");
        let near = wgsl.contains("ndc, 1.0, 1.0)") || wgsl.contains(", 1.0) - frame.camera.xyz");
        assert!(!near, "{name} takes a line from the near plane");
    }
    // The clouds are marched, and their history followed, along the line without the jitter.
    for (name, wgsl) in [
        ("clouds", source::clouds()),
        ("cloud history", source::cloud_resolve()),
    ] {
        assert!(wgsl.contains("view_line(ndc + frame.jitter.xy)"), "{name}");
    }
}
