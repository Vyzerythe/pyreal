//! A ring spell's waves: retail's eight bands sent out from the caster, each one drawn as it is,
//! and with the enhanced looks dressed as its bolt is along its front ([`front`]): embers off a
//! Flame Ring, drops of acid off an Acid Ring, motes of frost off a Frost Ring, arcs crackling
//! along a Lightning Ring ([`arc`]), heat haze round a Shock Ring, glints along a Blade Ring and
//! a Frost Ring ([`glints`]) and white-gold light and streaks of speed on a Force Ring. Each wave but the Shock
//! Ring's and the Blade Ring's lights the ground in its colour. A Shock Ring's hoops of haze each
//! ring Shock Wave's own ring picture, so the wave shows. What it draws fades out near the eye.
//!
//! A wave is one of retail's ring bands ([`WAVES`]) streamed by the metre, held to its wave
//! ([`wave`]).

use glam::Vec3;
use pyreal_animation::data::{ParticleEmitterInfo, BIRTHRATE_PER_METER};
use pyreal_primitives::num::math;

use crate::bolts::Strike;

/// Which ring a wave is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ring {
    Flame,
    Acid,
    Frost,
    Lightning,
    Shock,
    Blade,
    Force,
}

/// Retail's ring bands, each ring's own; a Shock Ring's wave is Shock Wave's grey puff.
pub const WAVES: [(u32, Ring); 7] = [
    (0x0100_1CB3, Ring::Flame),
    (0x0100_1CB7, Ring::Acid),
    (0x0100_1CB8, Ring::Frost),
    (0x0100_1CB9, Ring::Lightning),
    (0x0100_116C, Ring::Shock),
    (0x0100_1CC7, Ring::Blade),
    (0x0100_1CC6, Ring::Force),
];
/// The card its glows, embers and motes are drawn on (a ring's band is a curved mesh): Frost
/// Bolt's snowflake.
pub const CARD: u32 = 0x0100_112F;
/// How far its front reaches either side of its middle, metres.
pub const FRONT_HALF: f32 = 1.1;
/// How often a wave sheds what it sheds (an ember, a drop, a mote, an arc), seconds.
pub const EVERY: f64 = 0.025;
/// The size of a Flame Ring's embers and a Frost Ring's motes against a bolt's.
pub const EMBER_SCALE: f32 = 3.5;
pub const MOTE_SCALE: f32 = 2.0;
/// Nearer the eye than this, metres, its glows show none; past the second, all of them (a ring
/// sweeps out through a camera behind its caster).
pub const NEAR: (f32, f32) = (0.8, 2.5);
/// A drop of acid one slot in this many.
pub const DROP_ODDS: u64 = 3;
/// Its light: how bright and how far it falls off.
pub const LIGHT_INTENSITY: f32 = 2.0;
pub const LIGHT_FALLOFF: f32 = 6.0;
/// The glows along its front: how many, their radius and strength.
pub const GLOWS: u32 = 5;
pub const GLOW_SIZE: f32 = 0.35;
pub const GLOW_STRENGTH: f32 = 0.45;
/// A Shock Ring's haze: how many hoops across its front, each one's radius, metres, and how long
/// its emitter lives for its strength ([`crate::spell_haze::ring`]); each hoop rings Shock Wave's
/// own ring picture, this strong.
pub const SHOCK_RING_SHOWS: f32 = 0.9;
pub const SHOCK_HOOPS: u32 = 3;
pub const SHOCK_REACH: f32 = 0.6;
pub const SHOCK_LIFE: f32 = 1.0;
/// A Blade Ring's and a Frost Ring's glints: how many along its front, their radius and how fast
/// they twinkle; a Blade Ring's are gold and larger, to show on its white band.
pub const GLINTS: u32 = 7;
pub const GLINT_SIZE: f32 = 0.16;
pub const BLADE_GLINT_SIZE: f32 = 0.24;
pub const BLADE_GLINT: Vec3 = Vec3::new(1.0, 0.74, 0.3);
const GLINT_RATE: f32 = 9.0;
/// A Lightning Ring's arc: its length, metres, and the most one wave has alive.
const ARC_LENGTH: (f32, f32) = (0.35, 0.8);
pub const ARC_MOST: usize = 4;
/// A Force Ring's streaks: at how many points of its front, how much longer than a bolt's (a
/// ring's waves fly slowly), their radius, metres, and colour.
pub const STREAK_POINTS: u32 = 3;
pub const STREAK_RUSH: f32 = 6.0;
pub const DASH_SIZE: f32 = 0.06;
pub const DASH: Vec3 = Vec3::new(1.0, 0.95, 0.8);

/// The ring a wave emitter `e` drawing picture `id` belongs to: one of retail's ring bands,
/// streamed by the metre and held to its wave.
#[must_use]
pub fn wave(id: u32, e: &ParticleEmitterInfo) -> Option<Ring> {
    if e.emitter_type & BIRTHRATE_PER_METER == 0 || e.is_parent_local == 0 {
        return None;
    }
    WAVES.iter().find(|w| w.0 == id).map(|w| w.1)
}

/// How much of a glow `distance` metres from the eye shows ([`NEAR`]).
#[must_use]
pub fn near_fade(distance: f32) -> f32 {
    let t = ((distance - NEAR.0) / (NEAR.1 - NEAR.0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The pictures a wave among `pictures` draws besides its band: the card, an Acid Ring's drops
/// and a Shock Ring's rings.
#[must_use]
pub fn pictures(pictures: &[u32]) -> Vec<u32> {
    let rings: Vec<Ring> = pictures
        .iter()
        .filter_map(|p| WAVES.iter().find(|w| w.0 == *p).map(|w| w.1))
        .collect();
    let mut out = Vec::new();
    if !rings.is_empty() {
        out.push(CARD);
    }
    if rings.contains(&Ring::Acid) {
        out.push(crate::spell_acid::ACID[0]);
    }
    if rings.contains(&Ring::Shock) {
        out.push(crate::spell_haze::RINGS[0]);
    }
    out
}

/// Whether the emitters `infos` of a body make it a ring spell's wave.
pub fn on_ring<'a>(infos: impl IntoIterator<Item = &'a ParticleEmitterInfo>) -> bool {
    infos
        .into_iter()
        .any(|e| wave(crate::particles::sprite_of(e).0, e).is_some())
}

/// An emitter's `role` on a body that is (`ring`) a ring spell's wave or not. A level 7 ring's
/// wave also plays its bolt's launch: Acid Stream's bubbles there stay retail's discs, as liquid
/// eight streams from the caster pile into one mass.
#[must_use]
pub fn keeps_bubbles(role: crate::roles::Role, ring: bool) -> crate::roles::Role {
    match role {
        crate::roles::Role::Blob(crate::spell_acid::KIND) if ring => crate::roles::Role::Picture,
        r => r,
    }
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

/// The seed of what a wave seeded `body` sheds in slot `slot`.
#[must_use]
pub fn slot_seed(body: u32, slot: u64) -> u32 {
    #[allow(clippy::cast_possible_truncation)] // a slot's low bits
    let s = slot as u32;
    (body ^ s.wrapping_mul(0x85EB_CA77)).wrapping_mul(0xC2B2_AE3D) | 1
}

/// The point of a wave's front at its `head` flying along `ahead`, a share `u` (-1 to 1) of the
/// way out to either side.
#[must_use]
pub fn front(head: Vec3, ahead: Vec3, u: f32) -> Vec3 {
    let flat = Vec3::new(ahead.x, ahead.y, 0.0).normalize_or(Vec3::Y);
    let side = Vec3::Z.cross(flat);
    head + side * u * FRONT_HALF
}

/// A share of the way along a front from `seed`, -1 to 1.
#[must_use]
pub fn along(seed: u32) -> f32 {
    roll(seed, 7) * 2.0 - 1.0
}

/// Where a wave's glints and streaks lie, at its leading edge clear of its band: ahead of its
/// middle and above it, metres.
pub const EDGE_AHEAD: f32 = 0.55;
pub const EDGE_ABOVE: f32 = 0.25;

/// The point `u` along the leading edge of a wave at `head` flying along `ahead` ([`EDGE_AHEAD`]).
#[must_use]
pub fn edge(head: Vec3, ahead: Vec3, u: f32) -> Vec3 {
    let flat = Vec3::new(ahead.x, ahead.y, 0.0).normalize_or(Vec3::Y);
    front(head, ahead, u) + flat * EDGE_AHEAD + Vec3::Z * EDGE_ABOVE
}

/// The `k`th of `n` points evenly along a front, -1 to 1.
#[must_use]
pub fn spaced(k: u32, n: u32) -> f32 {
    #[allow(clippy::cast_precision_loss)] // a handful
    let t = (k as f32 + 0.5) / n.max(1) as f32;
    t * 2.0 - 1.0
}

/// A Lightning Ring's arc seeded `seed` from `at` (relative to its body) on a wave flying along
/// `ahead`: along its front to one side and trailing back a little.
#[must_use]
pub fn arc(seed: u32, at: Vec3, ahead: Vec3, colour: Vec3) -> Strike {
    let flat = Vec3::new(ahead.x, ahead.y, 0.0).normalize_or(Vec3::Y);
    let side = Vec3::Z.cross(flat) * if roll(seed, 1) < 0.5 { -1.0 } else { 1.0 };
    let dir = (side - flat * 0.5 * roll(seed, 2) + Vec3::Z * (roll(seed, 3) - 0.5) * 0.6)
        .normalize_or(side);
    let len = ARC_LENGTH.0 + (ARC_LENGTH.1 - ARC_LENGTH.0) * roll(seed, 4);
    Strike::arc(seed, at, dir, len, colour)
}

/// A Blade Ring's glints along its front at `seconds`: each one's share of the way along and how
/// much it shows, each twinkling on its own beat.
#[must_use]
pub fn glints(seed: u32, seconds: f64) -> Vec<(f32, f32)> {
    #[allow(clippy::cast_possible_truncation)] // a beat's phase
    let t = (seconds % 3600.0) as f32;
    (0..GLINTS)
        .map(|k| {
            let phase = roll(seed, k + 20) * std::f32::consts::TAU;
            let rate = GLINT_RATE * (0.6 + 0.8 * roll(seed, k + 40));
            let s = math::sinf(t * rate + phase).max(0.0);
            (
                spaced(k, GLINTS) + (roll(seed, k + 60) - 0.5) * 0.2,
                s * s * s,
            )
        })
        .collect()
}

/// The colour a ring's wave lights and glows with, from its band's picture `colour`, or none.
#[must_use]
pub fn light(ring: Ring, colour: Vec3) -> Option<Vec3> {
    let own = colour / colour.max_element().max(1e-6);
    match ring {
        Ring::Flame | Ring::Acid | Ring::Lightning => Some(own.lerp(Vec3::ONE, 0.2)),
        Ring::Frost => Some(crate::spell_frost::WHITE),
        Ring::Force => Some(crate::spell_force::GOLD),
        Ring::Shock | Ring::Blade => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_streamed_ring_band_is_a_wave() {
        let mut e = ParticleEmitterInfo {
            emitter_type: BIRTHRATE_PER_METER,
            is_parent_local: 1,
            ..ParticleEmitterInfo::default()
        };
        assert_eq!(wave(0x0100_1CB3, &e), Some(Ring::Flame));
        assert_eq!(wave(0x0100_116C, &e), Some(Ring::Shock));
        assert_eq!(wave(0x0100_113E, &e), None, "Shock Wave's own ring");
        e.emitter_type = 1;
        e.total_particles = 20;
        assert_eq!(wave(0x0100_116C, &e), None, "Shock Wave's impact puff");
    }

    #[test]
    fn the_front_lies_across_the_flight_and_level() {
        let head = Vec3::new(3.0, 0.0, 1.2);
        let a = front(head, Vec3::X, -1.0);
        let b = front(head, Vec3::X, 1.0);
        assert!(((b - a).length() - 2.0 * FRONT_HALF).abs() < 1e-4);
        assert!((b - a).dot(Vec3::X).abs() < 1e-4 && (a.z - head.z).abs() < 1e-4);
    }

    #[test]
    fn a_lightning_rings_arc_runs_along_its_front() {
        for k in 0..50 {
            let s = arc(slot_seed(5, k), Vec3::ZERO, Vec3::X, Vec3::ONE);
            let d = (s.chord.1 - s.chord.0).normalize();
            assert!(d.y.abs() > d.x.abs(), "{d:?}");
            assert!(d.x <= 1e-4, "it trails back: {d:?}");
        }
    }

    #[test]
    fn a_rings_acid_bubbles_stay_discs_and_a_bolts_stay_liquid() {
        use crate::roles::Role;
        let acid = Role::Blob(crate::spell_acid::KIND);
        assert_eq!(keeps_bubbles(acid, true), Role::Picture);
        assert_eq!(keeps_bubbles(acid, false), acid);
        assert_eq!(
            keeps_bubbles(Role::Blob(0), true),
            Role::Blob(0),
            "a golem's water"
        );
        let band = ParticleEmitterInfo {
            emitter_type: BIRTHRATE_PER_METER,
            is_parent_local: 1,
            gfxobj_id: pyreal_primitives::DataId(0x0100_1CB7),
            ..ParticleEmitterInfo::default()
        };
        let bubbles = ParticleEmitterInfo {
            gfxobj_id: pyreal_primitives::DataId(0x0100_1614),
            ..ParticleEmitterInfo::default()
        };
        assert!(on_ring([&band, &bubbles]));
        assert!(!on_ring([&bubbles]));
    }

    #[test]
    fn what_a_ring_draws_fades_out_near_the_eye() {
        assert!(near_fade(0.3) < 1e-6);
        assert!(near_fade(1.5) > 0.0 && near_fade(1.5) < 1.0);
        assert!((near_fade(4.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_shock_ring_brings_shock_waves_ring_and_an_acid_ring_its_drops() {
        let shock = pictures(&[0x0100_116C]);
        assert!(shock.contains(&CARD) && shock.contains(&crate::spell_haze::RINGS[0]));
        let acid = pictures(&[0x0100_1CB7]);
        assert!(acid.contains(&crate::spell_acid::ACID[0]));
        assert!(pictures(&[0x0100_112F]).is_empty(), "not a ring");
    }

    #[test]
    fn glints_twinkle_along_the_whole_front() {
        let early = glints(9, 1.0);
        assert_eq!(early.len(), GLINTS as usize);
        assert!(early
            .iter()
            .all(|(u, s)| u.abs() <= 1.1 && (0.0..=1.0).contains(s)));
        let later = glints(9, 1.05);
        assert!(early
            .iter()
            .zip(&later)
            .any(|(a, b)| (a.1 - b.1).abs() > 0.05));
    }
}
