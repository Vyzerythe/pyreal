//! A Force Bolt's push: retail's glinting dart drawn as it is, and with the enhanced looks a
//! white-gold light round it ([`CORE_SIZE`]), straight streaks of speed trailing behind it in fine
//! dashes ([`streaks`]), a ring of pressed air shimmering round its nose ([`crate::spell_haze::ring`]),
//! its light gold, and on impact a punch: a flash, rays thrown straight out ([`rays`]) and a
//! shell of pressed air.
//!
//! Force Bolt shares Shock Wave's scripts, so it is told from Shock Wave by its body: a Force
//! Bolt draws no shock ring ([`is_force`]).

use glam::Vec3;
use pyreal_animation::MotionDriver;
use pyreal_primitives::num::math;

use crate::bolts::{Piece, Strike};

/// Its colour, white gold.
pub const GOLD: Vec3 = Vec3::new(1.0, 0.86, 0.55);
/// The light round the dart: its radius over the launch's scale and strength; the faint halo.
pub const CORE_SIZE: f32 = 0.14;
pub const CORE_STRENGTH: f32 = 1.0;
pub const HALO_SIZE: f32 = 0.4;
pub const HALO_STRENGTH: f32 = 0.2;
/// Its streaks: how many; how long behind it over its speed, metres a metre a second; how far
/// apart they run, metres; how many dashes each is drawn in, each dash's radius over the launch's
/// scale, and how bright the first is.
const STREAKS: u32 = 5;
const STREAK_LENGTH: f32 = 0.09;
const STREAK_SPREAD: f32 = 0.22;
pub const DASHES: u32 = 7;
pub const DASH_SIZE: f32 = 0.035;
pub const DASH_STRENGTH: f32 = 0.8;
/// A ray's core width, metres, and its brightness.
const RAY_WIDTH: f32 = 0.025;
const RAY_STRENGTH: f32 = 0.7;
/// Its nose ring: how far ahead of the dart, over the scale, and its radius over the picture's.
pub const NOSE_AHEAD: f32 = 0.25;
pub const NOSE_REACH: f32 = 0.45;
/// An impact's rays: how many, how long over the burst's largest scale, how long they last.
const RAYS: u32 = 10;
const RAY_LENGTH: f32 = 0.9;
pub const RAY_LIFE: f32 = 0.3;

/// Whether `driver` is a Force Bolt: Shock Wave's ring launched, but no shock ring drawn.
#[must_use]
pub fn is_force(driver: &MotionDriver) -> bool {
    !driver
        .part_array
        .parts
        .iter()
        .any(|p| crate::spell_haze::RINGS.contains(&p.gfxobj_id.0))
}

/// 0 to 1 from `seed` and a salt.
fn roll(seed: u32, salt: u32) -> f32 {
    let mut h = seed ^ salt.wrapping_mul(0x9E37_79B9);
    h = (h ^ (h >> 16)).wrapping_mul(0x7FEB_352D);
    h = (h ^ (h >> 15)).wrapping_mul(0x846C_A68B);
    h ^= h >> 16;
    #[allow(clippy::cast_precision_loss)] // 24 bits
    let v = (h & 0xFF_FFFF) as f32 / 16_777_215.0;
    v
}

/// A unit at right angles to `d`, turned `t` round it.
fn across(d: Vec3, t: f32) -> Vec3 {
    let u = d.any_orthonormal_vector();
    let v = d.cross(u);
    let (sin, cos) = math::sin_cosf(t);
    u * cos + v * sin
}

/// The dashes of its streaks behind a dart flying at `speed` seeded `seed`, at `seconds`: each
/// one's place from the dart and how much it shows, fading back along its line; the lines shift
/// round its nose a few times a second.
#[must_use]
pub fn streaks(seed: u32, speed: Vec3, seconds: f64) -> Vec<(Vec3, f32)> {
    let ahead = speed.normalize_or(Vec3::Y);
    let len = STREAK_LENGTH * speed.length();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a slot of time
    let slot = (seconds * 12.0).max(0.0) as u32;
    let mut out = Vec::new();
    for k in 0..STREAKS {
        let s = seed ^ slot.wrapping_mul(0x2C1B_3C6D) ^ k;
        let side = across(ahead, roll(s, 1) * std::f32::consts::TAU);
        let from = side * STREAK_SPREAD * (0.35 + 0.65 * roll(s, 2));
        let reach = len * (0.5 + 0.5 * roll(s, 3));
        for d in 0..DASHES {
            #[allow(clippy::cast_precision_loss)]
            let t = d as f32 / (DASHES - 1) as f32;
            out.push((from - ahead * reach * t, (1.0 - t) * (1.0 - t)));
        }
    }
    out
}

/// The rays seeded `seed` an impact at `centre` (relative to its body), its burst `scale` at its
/// largest, throws straight out all round.
#[must_use]
pub fn rays(seed: u32, centre: Vec3, scale: f32, colour: Vec3) -> Strike {
    let mut pieces = Vec::new();
    for k in 0..RAYS {
        let z = roll(seed, k * 3 + 1) * 1.6 - 0.6;
        let a = roll(seed, k * 3 + 2) * std::f32::consts::TAU;
        let r = (1.0 - z * z).max(0.0).sqrt();
        let (sin, cos) = math::sin_cosf(a);
        let dir = Vec3::new(r * cos, r * sin, z);
        let len = RAY_LENGTH * scale * (0.5 + 0.5 * roll(seed, k * 3 + 3));
        pieces.push(Piece {
            a: centre + dir * len * 0.15,
            b: centre + dir * len,
            width: RAY_WIDTH,
            share: 0.7 + 0.3 * roll(seed, k + 60),
        });
    }
    strike(pieces, centre, centre, colour)
}

fn strike(pieces: Vec<Piece>, a: Vec3, b: Vec3, colour: Vec3) -> Strike {
    Strike {
        pieces,
        chord: (a, b),
        colour,
        born: 0.0,
        life: RAY_LIFE,
        body: 0,
        strength: RAY_STRENGTH,
        crackle: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_streaks_trail_behind_fade_back_and_lengthen_with_speed() {
        let slow = streaks(3, Vec3::new(5.0, 0.0, 0.0), 1.0);
        let fast = streaks(3, Vec3::new(15.0, 0.0, 0.0), 1.0);
        assert_eq!(fast.len(), (STREAKS * DASHES) as usize);
        assert!(fast.iter().all(|(p, _)| p.x <= 1e-4), "behind it");
        let reach = |d: &[(Vec3, f32)]| d.iter().map(|(p, _)| -p.x).fold(0.0f32, f32::max);
        assert!(reach(&fast) > reach(&slow));
        assert!(fast[0].1 > fast[DASHES as usize - 1].1, "fading back");
    }

    #[test]
    fn the_rays_go_out_all_round_and_grow_with_the_burst() {
        let small = rays(7, Vec3::ZERO, 1.0, GOLD);
        let large = rays(7, Vec3::ZERO, 1.5, GOLD);
        let reach = |s: &Strike| s.pieces.iter().map(|p| p.b.length()).sum::<f32>();
        assert!(reach(&large) > reach(&small));
        assert!(
            small.pieces.iter().all(|p| p.b.length() > p.a.length()),
            "outward"
        );
    }
}
