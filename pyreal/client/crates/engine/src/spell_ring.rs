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
//!
//! A cast's waves are drawn as one ring ([`casts`]): its band laid round a whole hoop ([`hoop`])
//! where they set off, as far out as they are, spinning, with its dressing riding round it.
//!
//! Some ring spells send strikes, not bands (Searing Disc II, Heavy Acid Ring, the Witherings:
//! Acid Stream's trail of puffs, [`STRIKES`]). Cast all round their caster, they are drawn as
//! that ring's.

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
/// A Shock Ring's haze lying round its whole ring: each hoop's reach against the ring's and its
/// strength.
pub const SHOCK_HAZE: [(f32, f32); 2] = [(1.0, 1.0), (0.8, 0.6)];
/// Shock Wave's ring picture laid flat round a Shock Ring's whole ring: each one's reach against
/// the ring's and how much it shows, and how much of its picture's half its ring spans.
pub const SHOCK_FLAT: [(f32, f32); 3] = [(1.0, 1.0), (0.9, 0.55), (0.8, 0.3)];
pub const SHOCK_FLAT_SPAN: f32 = 0.85;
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

/// A wave as it last flew, and since when (the renderer's clock) it has been ending: stopped,
/// its band ended or its object gone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wave {
    pub speed: Vec3,
    pub calm: Option<f64>,
    pub seen: f64,
    /// Where and when it was first seen flying.
    pub from: Vec3,
    pub born: f64,
}

/// Strike trails some ring spells send in place of bands, and the ring each is drawn as: Acid
/// Stream's puffs (Searing Disc II, Heavy Acid Ring, the Witherings).
pub const STRIKES: [(u32, Ring); 1] = [(0x0100_1CCD, Ring::Acid)];

/// The ring a strike's trail `e` drawing picture `id` is drawn as when cast all round its caster
/// ([`STRIKES`]): streamed by the metre and left where it was laid.
#[must_use]
pub fn strike(id: u32, e: &ParticleEmitterInfo) -> Option<Ring> {
    if e.emitter_type & BIRTHRATE_PER_METER == 0 || e.is_parent_local != 0 {
        return None;
    }
    STRIKES.iter().find(|s| s.0 == id).map(|s| s.1)
}

/// The band `ring`'s waves stream ([`WAVES`]).
#[must_use]
pub fn band_of(ring: Ring) -> u32 {
    WAVES.iter().find(|w| w.1 == ring).map_or(0, |w| w.0)
}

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

/// The pictures a wave among `pictures` draws besides its band: the card, an Acid Ring's drops,
/// a Shock Ring's rings and a band's hoops; and a strike's ring's band.
#[must_use]
pub fn pictures(pictures: &[u32]) -> Vec<u32> {
    let struck: Vec<u32> = pictures
        .iter()
        .filter_map(|p| STRIKES.iter().find(|s| s.0 == *p))
        .map(|s| band_of(s.1))
        .collect();
    let pictures: Vec<u32> = pictures.iter().chain(&struck).copied().collect();
    let rings: Vec<Ring> = pictures
        .iter()
        .filter_map(|p| WAVES.iter().find(|w| w.0 == *p).map(|w| w.1))
        .collect();
    let mut out = struck;
    if !rings.is_empty() || pictures.iter().any(|p| is_band(*p)) {
        out.push(CARD);
    }
    if rings.contains(&Ring::Acid) {
        out.push(crate::spell_acid::ACID[0]);
    }
    if rings.contains(&Ring::Shock) {
        out.push(crate::spell_haze::RINGS[0]);
    }
    for b in pictures.iter().filter(|p| is_band(**p)) {
        out.extend((0..HOOP_STEPS).filter_map(|k| hoop_id(*b, k)));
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

/// The ring pictures cut round ([`round_band`]): every band a ring spell's or a creature's ring
/// streams along its wave, each a three-segment arc in the files. Shock Wave's is a flat puff.
pub const BANDS: [u32; 23] = [
    0x0100_1CB3,
    0x0100_1CB7,
    0x0100_1CB8,
    0x0100_1CB9,
    0x0100_1CC6,
    0x0100_1CC7,
    0x0100_29E3,
    0x0100_29F4,
    0x0100_3E58,
    0x0100_3E59,
    0x0100_3E5A,
    0x0100_3E5B,
    0x0100_3E5C,
    0x0100_3E5D,
    0x0100_3E5E,
    0x0100_3E5F,
    0x0100_3E67,
    0x0100_453B,
    0x0100_4BD9,
    0x0100_4DDF,
    0x0100_4DE1,
    0x0100_4E12,
    0x0100_4E13,
];

/// The most a band's arc turns, radians, between two of its cuts.
pub const BAND_STEP: f32 = 0.05;

/// Whether picture `id` drawn by emitter `e` is a ring's band streamed along its wave.
#[must_use]
pub fn streamed_band(id: u32, e: &ParticleEmitterInfo) -> bool {
    is_band(id) && e.emitter_type & BIRTHRATE_PER_METER != 0 && e.is_parent_local != 0
}

/// Whether picture `id` is a ring's band, drawn cut round.
#[must_use]
pub fn is_band(id: u32) -> bool {
    BANDS.contains(&id)
}

/// Band `mesh` cut round: the circle its arc lies on fitted to its points (seen from above),
/// and each triangle sliced across its arc every [`BAND_STEP`] with its points placed round
/// that circle, so its three straight segments become a smooth curve. `None` when it is no arc.
#[must_use]
pub fn round_band(mesh: &crate::asset::mesh::MeshData) -> Option<crate::asset::mesh::MeshData> {
    rounded(mesh).map(|r| r.0)
}

/// [`round_band`], with the centre its arc turns about and its mean distance from it.
fn rounded(
    mesh: &crate::asset::mesh::MeshData,
) -> Option<(crate::asset::mesh::MeshData, (f32, f32), f32)> {
    use crate::asset::mesh::{MeshData, Vertex};
    let (centre, radius) = fit_rows(mesh)?;
    let angle = |p: [f32; 3]| math::atan2f(p[1] - centre.1, p[0] - centre.0);
    let first = angle(mesh.vertices.first()?.position);
    // A vertex as its turn about the centre from the first's (within half a turn), its distance
    // from the centre, its height, its picture place and its normal across and along the arc:
    // blended along an edge, then turned back into a vertex.
    let polar: Vec<[f32; 8]> = mesh
        .vertices
        .iter()
        .map(|v| {
            let mut t = angle(v.position) - first;
            if t > std::f32::consts::PI {
                t -= std::f32::consts::TAU;
            } else if t < -std::f32::consts::PI {
                t += std::f32::consts::TAU;
            }
            let (c, s) = (math::cosf(t + first), math::sinf(t + first));
            let (dx, dy) = (v.position[0] - centre.0, v.position[1] - centre.1);
            let n = v.normal;
            [
                t,
                (dx * dx + dy * dy).sqrt(),
                v.position[2],
                v.uv[0],
                v.uv[1],
                n[0] * c + n[1] * s,
                -n[0] * s + n[1] * c,
                n[2],
            ]
        })
        .collect();
    let (lo, hi) = polar
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p[0]), h.max(p[0])));
    if !(0.3..std::f32::consts::PI).contains(&(hi - lo)) || !(1.0..20.0).contains(&radius) {
        return None;
    }
    let vertex = |p: &[f32; 8], extra: [u32; 2]| {
        let (c, s) = (math::cosf(p[0] + first), math::sinf(p[0] + first));
        let normal =
            Vec3::new(p[5] * c - p[6] * s, p[5] * s + p[6] * c, p[7]).normalize_or(Vec3::Z);
        Vertex {
            position: [centre.0 + p[1] * c, centre.1 + p[1] * s, p[2]],
            normal: normal.to_array(),
            uv: [p[3], p[4]],
            extra,
        }
    };
    let lerp = |a: &[f32; 8], b: &[f32; 8], t: f32| -> [f32; 8] {
        let w = if (b[0] - a[0]).abs() > 1e-6 {
            ((t - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0)
        } else {
            0.0
        };
        std::array::from_fn(|q| a[q] + (b[q] - a[q]) * w)
    };
    // Which way a triangle of polar points faces, by turn, distance and height.
    let facing = |a: &[f32; 8], b: &[f32; 8], c: &[f32; 8]| {
        let (u, v) = (
            Vec3::new(b[0] - a[0], b[1] - a[1], b[2] - a[2]),
            Vec3::new(c[0] - a[0], c[1] - a[1], c[2] - a[2]),
        );
        u.cross(v)
    };
    let mut out = MeshData::default();
    let mut cut = false;
    for sub in &mesh.submeshes {
        let first_index = u32::try_from(out.indices.len()).ok()?;
        let start = sub.first_index as usize;
        let end = start + sub.index_count as usize;
        for t in mesh.indices.get(start..end)?.as_chunks::<3>().0 {
            let extra = mesh.vertices[t[0] as usize].extra;
            let corners = [t[0], t[1], t[2]].map(|k| polar[k as usize]);
            let way = facing(&corners[0], &corners[1], &corners[2]);
            let mut by_turn = corners;
            by_turn.sort_by(|p, q| p[0].total_cmp(&q[0]));
            let [a, b, c] = by_turn;
            let span = c[0] - a[0];
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a few slices
            let slices = (span / BAND_STEP).ceil().clamp(1.0, 64.0) as u32;
            cut |= slices > 1;
            // The slicing lines across the arc: evenly from the first corner to the last, and
            // through the middle one.
            let mut lines: Vec<f32> = (0..=slices)
                .map(|k| {
                    #[allow(clippy::cast_precision_loss)]
                    let w = k as f32 / slices as f32;
                    a[0] + span * w
                })
                .chain([b[0]])
                .collect();
            lines.sort_by(f32::total_cmp);
            lines.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
            let cross: Vec<([f32; 8], [f32; 8])> = lines
                .iter()
                .map(|&l| {
                    let side = if l <= b[0] {
                        lerp(&a, &b, l)
                    } else {
                        lerp(&b, &c, l)
                    };
                    (lerp(&a, &c, l), side)
                })
                .collect();
            for pair in cross.windows(2) {
                let ((p0, q0), (p1, q1)) = (pair[0], pair[1]);
                for tri in [[p0, q0, q1], [p0, q1, p1]] {
                    let f = facing(&tri[0], &tri[1], &tri[2]);
                    if f.length_squared() < 1e-14 {
                        continue;
                    }
                    let tri = if f.dot(way) < 0.0 {
                        [tri[0], tri[2], tri[1]]
                    } else {
                        tri
                    };
                    let base = u32::try_from(out.vertices.len()).ok()?;
                    out.vertices.extend(tri.iter().map(|p| vertex(p, extra)));
                    out.indices.extend([base, base + 1, base + 2]);
                }
            }
        }
        let mut s = sub.clone();
        s.first_index = first_index;
        s.index_count = u32::try_from(out.indices.len()).ok()? - first_index;
        out.submeshes.push(s);
    }
    if !cut {
        return None;
    }
    out.fit_bounds();
    Some((out, centre, radius))
}

/// A ring's hoop: its band laid round a whole circle ([`hoop`]), made at each of these radii,
/// metres (each step this much wider), so its band keeps its own thickness as the ring grows.
pub const HOOP_LEAST: f32 = 0.6;
pub const HOOP_GROWTH: f32 = 1.3;
pub const HOOP_STEPS: u32 = 15;
/// The ids a band's hoops are prepared under: this, the band's place in [`BANDS`] and the step.
const HOOP_IDS: u32 = 0x7F00_0000;

/// The id of band `band`'s hoop at step `step`, when it is a band.
#[must_use]
pub fn hoop_id(band: u32, step: u32) -> Option<u32> {
    let k = u32::try_from(BANDS.iter().position(|b| *b == band)?).ok()?;
    (step < HOOP_STEPS).then_some(HOOP_IDS | k << 8 | step)
}

/// The band and step of hoop id `id`, when it is one.
#[must_use]
pub fn hoop_of(id: u32) -> Option<(u32, u32)> {
    if id & 0xFF00_0000 != HOOP_IDS {
        return None;
    }
    let band = *BANDS.get(((id >> 8) & 0xFF) as usize)?;
    let step = id & 0xFF;
    (step < HOOP_STEPS).then_some((band, step))
}

/// A hoop's radius at step `step`, metres.
#[must_use]
pub fn hoop_radius(step: u32) -> f32 {
    #[allow(clippy::cast_precision_loss)] // a few steps
    let k = step as f32;
    HOOP_LEAST * math::powf(HOOP_GROWTH, k)
}

/// The step whose hoop best fits a ring `radius` metres out, and how much to widen it by.
#[must_use]
pub fn hoop_step(radius: f32) -> (u32, f32) {
    #[allow(clippy::cast_precision_loss)]
    let most = (HOOP_STEPS - 1) as f32;
    let k = (math::logf(radius.max(1e-3) / HOOP_LEAST) / math::logf(HOOP_GROWTH))
        .round()
        .clamp(0.0, most);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 0 to 14
    let step = k as u32;
    (step, radius / hoop_radius(step))
}

/// Band `mesh` cut round ([`round_band`]) and laid round a whole circle `radius` metres out
/// about the origin: as many copies as its arc fits, each stretched a little to close the ring,
/// each keeping its own thickness, height and picture. `None` when it is no arc.
#[must_use]
pub fn hoop(
    mesh: &crate::asset::mesh::MeshData,
    radius: f32,
) -> Option<crate::asset::mesh::MeshData> {
    use crate::asset::mesh::{MeshData, Vertex};
    use std::f32::consts::{PI, TAU};
    let (round, centre, mean) = rounded(mesh)?;
    let angle = |p: [f32; 3]| math::atan2f(p[1] - centre.1, p[0] - centre.0);
    let first = angle(round.vertices.first()?.position);
    let turns: Vec<f32> = round
        .vertices
        .iter()
        .map(|v| {
            let t = angle(v.position) - first;
            if t > PI {
                t - TAU
            } else if t < -PI {
                t + TAU
            } else {
                t
            }
        })
        .collect();
    let (lo, hi) = turns
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), t| (l.min(*t), h.max(*t)));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a handful
    let copies = (TAU / (hi - lo)).round().max(3.0) as u32;
    #[allow(clippy::cast_precision_loss)]
    let stretch = TAU / (copies as f32 * (hi - lo));
    let count = u32::try_from(round.vertices.len()).ok()?;
    let across = |v: &Vertex| {
        let (dx, dy) = (v.position[0] - centre.0, v.position[1] - centre.1);
        (dx * dx + dy * dy).sqrt() - mean
    };
    let inner = round.vertices.iter().map(across).fold(f32::MAX, f32::min);
    let wide = (round.vertices.iter().map(across).fold(f32::MIN, f32::max) - inner).max(1e-3);
    let mut out = MeshData::default();
    for k in 0..copies {
        #[allow(clippy::cast_precision_loss)]
        let base = k as f32 * TAU / copies as f32;
        for (v, t) in round.vertices.iter().zip(&turns) {
            // Its band stood up across into a wall flaring out as it rises, each copy rising
            // highest at its middle: a crown.
            let up = (across(v) - inner) / wide;
            let tall = CROWN.0 + (CROWN.1 - CROWN.0) * math::sinf(PI * (t - lo) / (hi - lo));
            let r = (radius + up * FLARE).max(0.05);
            let z = v.position[2] + up * tall;
            let to = (t - lo) * stretch + base;
            let (c, s) = (math::cosf(to), math::sinf(to));
            let turn = to - (t + first);
            let (tc, ts) = (math::cosf(turn), math::sinf(turn));
            let n = v.normal;
            out.vertices.push(Vertex {
                position: [r * c, r * s, z],
                normal: [n[0] * tc - n[1] * ts, n[0] * ts + n[1] * tc, n[2]],
                uv: v.uv,
                extra: v.extra,
            });
        }
    }
    for sub in &round.submeshes {
        let first_index = u32::try_from(out.indices.len()).ok()?;
        let start = sub.first_index as usize;
        let run = round.indices.get(start..start + sub.index_count as usize)?;
        for k in 0..copies {
            out.indices.extend(run.iter().map(|i| i + k * count));
        }
        let mut s = sub.clone();
        s.first_index = first_index;
        s.index_count = u32::try_from(out.indices.len()).ok()? - first_index;
        // Its near side shows whichever way its band faced.
        s.sides = crate::asset::mesh::Sides::Both;
        out.submeshes.push(s);
    }
    out.fit_bounds();
    Some(out)
}

/// How tall a hoop's wall stands at the ends of each copy of its band and at its middle, and how
/// far out its top flares, metres.
pub const CROWN: (f32, f32) = (0.5, 1.2);
pub const FLARE: f32 = 0.45;

/// How fast a ring spins, radians a second, and its hoop's echoes behind it as it spins: how
/// many, how far apart, seconds, and how much the first shows.
pub const SPIN: f32 = 8.0;
pub const ECHOES: u32 = 6;
pub const ECHO_EVERY: f32 = 0.02;
pub const ECHO_SHOWS: f32 = 0.6;
/// How far back along its flight each echo trails, seconds (retail streams its band behind it).
pub const TRAIL_EVERY: f32 = 0.06;
/// How far a hoop leans as it spins, radians, and how fast its lean comes round against its spin.
pub const WOBBLE: f32 = 0.07;
pub const WOBBLE_RATE: f32 = 0.35;
/// The streaks of light whipping round a ring: how many, how far each trails round behind it,
/// radians, in how many glows, and their size and strength.
pub const STREAKS: u32 = 5;
pub const STREAK_TAIL: f32 = 0.9;
pub const STREAK_GLOWS: u32 = 18;
pub const STREAK_SIZE: f32 = 0.26;
pub const STREAK_STRENGTH: f32 = 0.8;
/// How much of its spin what a wave sheds is flung round with.
pub const FLING: f32 = 0.3;
/// A ring's second hoop, inside its first and spinning the other way: how far in, how fast
/// against the first and how much it shows.
pub const INNER: f32 = 0.82;
pub const INNER_SPIN: f32 = -0.6;
pub const INNER_SHOWS: f32 = 0.45;
/// How far from its caster a wave sets off, metres (the server spreads a ring's waves out a
/// little), and how close together in time a cast's waves first fly, seconds.
pub const SET_OFF: f32 = 0.8;
pub const TOGETHER: f64 = 0.25;
/// A cast of strikes is a ring when this many or more fly out with no wider gap between their
/// headings than this, radians.
pub const ROUND_LEAST: usize = 6;
pub const ROUND_GAP: f32 = 1.6;

/// A ring's wave this frame, gathered with the rest of its cast ([`casts`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub seed: u32,
    /// Its band, when its hoop is drawn ([`BANDS`]), and which ring it dresses as.
    pub band: Option<u32>,
    pub ring: Option<Ring>,
    pub head: Vec3,
    pub ahead: Vec3,
    /// Where and when it was first seen flying.
    pub from: Vec3,
    pub born: f64,
    pub shows: f32,
    pub cell: u32,
    /// A strike ([`STRIKES`]): its cast is a ring only when it flies out all round its caster.
    pub strike: bool,
}

/// One cast's ring: where its waves fly out from, how far out they are, the turn each one's
/// share of the ring spans, and when it set off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Round {
    pub centre: Vec3,
    pub radius: f32,
    pub slot: f32,
    pub born: f64,
    /// How fast its waves fly out, metres a second.
    pub speed: f32,
    /// How its ring's height rises a metre east and a metre north: its waves follow the ground.
    pub slope: (f32, f32),
}

impl Round {
    /// The turn it has spun through at `clock`.
    #[must_use]
    pub fn spun(&self, clock: f64) -> f32 {
        #[allow(clippy::cast_possible_truncation)] // a ring's few seconds
        let t = (clock - self.born).max(0.0) as f32;
        (t * SPIN).rem_euclid(std::f32::consts::TAU)
    }

    /// Its ring's height at `at`.
    #[must_use]
    pub fn height(&self, at: Vec3) -> f32 {
        self.centre.z
            + self.slope.0 * (at.x - self.centre.x)
            + self.slope.1 * (at.y - self.centre.y)
    }

    /// How its ring leans to lie on its waves.
    #[must_use]
    pub fn tilt(&self) -> glam::Quat {
        let up = Vec3::new(-self.slope.0, -self.slope.1, 1.0).normalize_or(Vec3::Z);
        glam::Quat::from_rotation_arc(Vec3::Z, up)
    }

    /// The point a share `u` (-1 to 1) of the way across the wave at `head`'s share of the ring,
    /// spun on by `spun`, and the way out from the centre there.
    #[must_use]
    pub fn front(&self, head: Vec3, u: f32, spun: f32) -> (Vec3, Vec3) {
        let d = Vec3::new(head.x - self.centre.x, head.y - self.centre.y, 0.0);
        let r = d.length();
        let at = math::atan2f(d.y, d.x);
        let half = self.slot * 0.5;
        let off = (u * half + spun + half).rem_euclid(self.slot) - half;
        let out = Vec3::new(math::cosf(at + off), math::sinf(at + off), 0.0);
        let p = Vec3::new(self.centre.x, self.centre.y, 0.0) + out * r;
        let rise = head.z - self.height(head);
        (Vec3::new(p.x, p.y, self.height(p) + rise), out)
    }
}

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, v.y, 0.0)
}

/// `pieces` gathered into casts: waves of one band (or ring) that first flew together near one
/// another. Each cast's ring and its pieces.
#[must_use]
pub fn casts(pieces: &[Piece]) -> Vec<(Round, Vec<usize>)> {
    let reach = |p: &Piece| flat(p.head - p.from).length() + SET_OFF;
    let mut taken = vec![false; pieces.len()];
    let mut out = Vec::new();
    for i in 0..pieces.len() {
        if taken[i] {
            continue;
        }
        let a = &pieces[i];
        let members: Vec<usize> = (i..pieces.len())
            .filter(|&j| {
                let b = &pieces[j];
                !taken[j]
                    && b.band == a.band
                    && b.ring == a.ring
                    && (b.born - a.born).abs() < TOGETHER
                    && flat(b.head - a.head).length() <= reach(a) + reach(b) + 1.0
            })
            .collect();
        for &j in &members {
            taken[j] = true;
        }
        let own: Vec<&Piece> = members.iter().map(|&j| &pieces[j]).collect();
        let centre = meet(&own, reach);
        if own.iter().any(|p| p.strike) && !all_round(&own, centre) {
            continue;
        }
        #[allow(clippy::cast_precision_loss)] // a few waves
        let n = own.len() as f32;
        let radius = own
            .iter()
            .map(|p| flat(p.head - centre).length())
            .sum::<f32>()
            / n;
        let slot = if own.len() >= 3 {
            std::f32::consts::TAU / n
        } else {
            2.0 * FRONT_HALF / radius.max(0.5)
        };
        let born = own.iter().map(|p| p.born).fold(f64::MAX, f64::min);
        let speed = own.iter().map(|p| flat(p.ahead).length()).sum::<f32>() / n;
        let (centre, slope) = lie(&own, centre);
        out.push((
            Round {
                centre,
                radius,
                slot,
                born,
                speed,
                slope,
            },
            members,
        ));
    }
    out
}

/// Whether `pieces` fly out all round `centre` as a ring's waves do ([`ROUND_LEAST`],
/// [`ROUND_GAP`]), not at one target.
fn all_round(pieces: &[&Piece], centre: Vec3) -> bool {
    if pieces.len() < ROUND_LEAST {
        return false;
    }
    let mut turns = Vec::with_capacity(pieces.len());
    for p in pieces {
        let out = flat(p.head - centre);
        if out.dot(flat(p.ahead)) <= 0.0 {
            return false;
        }
        turns.push(math::atan2f(out.y, out.x));
    }
    turns.sort_by(f32::total_cmp);
    let wrap = turns[0] + std::f32::consts::TAU - turns[turns.len() - 1];
    turns.windows(2).map(|w| w[1] - w[0]).fold(wrap, f32::max) < ROUND_GAP
}

/// The plane `pieces` lie on (least squares; level when they lie along one line), as `centre`
/// lifted onto it and its slope east and north.
fn lie(pieces: &[&Piece], centre: Vec3) -> (Vec3, (f32, f32)) {
    #[allow(clippy::cast_precision_loss)] // a few waves
    let n = pieces.len().max(1) as f32;
    let mean = pieces.iter().fold(Vec3::ZERO, |a, p| a + p.head) / n;
    let (mut xx, mut xy, mut yy, mut xz, mut yz) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for p in pieces {
        let d = p.head - mean;
        (xx, xy, yy, xz, yz) = (
            xx + d.x * d.x,
            xy + d.x * d.y,
            yy + d.y * d.y,
            xz + d.x * d.z,
            yz + d.y * d.z,
        );
    }
    let det = xx * yy - xy * xy;
    let slope = if pieces.len() >= 3 && det > 1e-3 * (xx + yy).max(1e-6).powi(2) {
        (
            ((xz * yy - xy * yz) / det).clamp(-SLOPE_MOST, SLOPE_MOST),
            ((xx * yz - xy * xz) / det).clamp(-SLOPE_MOST, SLOPE_MOST),
        )
    } else {
        (0.0, 0.0)
    };
    let z = mean.z + slope.0 * (centre.x - mean.x) + slope.1 * (centre.y - mean.y);
    (Vec3::new(centre.x, centre.y, z), slope)
}

/// The steepest a ring leans, its rise a metre.
pub const SLOPE_MOST: f32 = 0.7;

/// Where `pieces`' lines of flight meet, seen from above (least squares), at their mean height;
/// where each set off when they meet nowhere ahead of them all.
fn meet(pieces: &[&Piece], reach: impl Fn(&Piece) -> f32) -> Vec3 {
    #[allow(clippy::cast_precision_loss)] // a few waves
    let n = pieces.len().max(1) as f32;
    let z = pieces.iter().map(|p| p.head.z).sum::<f32>() / n;
    let start = pieces
        .iter()
        .map(|p| p.head - flat(p.ahead).normalize_or(Vec3::Y) * reach(p))
        .fold(Vec3::ZERO, |a, b| a + b)
        / n;
    let fallback = Vec3::new(start.x, start.y, z);
    // Σ (I - d dᵀ) c = Σ (I - d dᵀ) p.
    let (mut m, mut r) = ([[0.0f32; 2]; 2], [0.0f32; 2]);
    for p in pieces {
        let d = flat(p.ahead).normalize_or(Vec3::Y);
        let k = [[1.0 - d.x * d.x, -d.x * d.y], [-d.x * d.y, 1.0 - d.y * d.y]];
        for a in 0..2 {
            for b in 0..2 {
                m[a][b] += k[a][b];
            }
            r[a] += k[a][0] * p.head.x + k[a][1] * p.head.y;
        }
    }
    let det = m[0][0] * m[1][1] - m[0][1] * m[1][0];
    if pieces.len() < 2 || det.abs() < 0.05 * n * n {
        return fallback;
    }
    let c = Vec3::new(
        (r[0] * m[1][1] - m[0][1] * r[1]) / det,
        (m[0][0] * r[1] - m[1][0] * r[0]) / det,
        z,
    );
    let ahead = pieces
        .iter()
        .all(|p| flat(p.head - c).dot(flat(p.ahead)) > 0.0);
    if ahead {
        c
    } else {
        fallback
    }
}

/// The centre the rows of band `mesh` turn about, and its mean distance from it: a first
/// circle through all its points, then the one centre its rows share (each row its own picture
/// row, height and side, at its own distance). `None` when it is no arc.
fn fit_rows(mesh: &crate::asset::mesh::MeshData) -> Option<((f32, f32), f32)> {
    let flat =
        |v: &crate::asset::mesh::Vertex| (f64::from(v.position[0]), f64::from(v.position[1]));
    let (rough, _) = fit_circle(mesh.vertices.iter().map(flat))?;
    // Each row's points, by picture row, height and which way it faces from the rough centre.
    let mut rows: std::collections::BTreeMap<(i64, i64, bool), Vec<(f64, f64)>> =
        std::collections::BTreeMap::new();
    for v in &mesh.vertices {
        let (x, y) = flat(v);
        let out =
            f64::from(v.normal[0]) * (x - rough.0) + f64::from(v.normal[1]) * (y - rough.1) >= 0.0;
        #[allow(clippy::cast_possible_truncation)] // a coarse key
        let key = (
            (f64::from(v.uv[1]) * 100.0).round() as i64,
            (f64::from(v.position[2]) * 100.0).round() as i64,
            out,
        );
        rows.entry(key).or_default().push((x, y));
    }
    // 2 (p - mean p) · c = |p|² - mean |p|² for every point, its row's means taken: the rows'
    // own distances drop out.
    let (mut m, mut r) = ([[0.0f64; 2]; 2], [0.0f64; 2]);
    for points in rows.values().filter(|p| p.len() >= 2) {
        #[allow(clippy::cast_precision_loss)]
        let n = points.len() as f64;
        let mean = points
            .iter()
            .fold((0.0, 0.0), |a, p| (a.0 + p.0 / n, a.1 + p.1 / n));
        let mean_sq = points.iter().map(|p| p.0 * p.0 + p.1 * p.1).sum::<f64>() / n;
        for p in points {
            let row = [2.0 * (p.0 - mean.0), 2.0 * (p.1 - mean.1)];
            let rhs = p.0 * p.0 + p.1 * p.1 - mean_sq;
            for a in 0..2 {
                for b in 0..2 {
                    m[a][b] += row[a] * row[b];
                }
                r[a] += row[a] * rhs;
            }
        }
    }
    let det = m[0][0] * m[1][1] - m[0][1] * m[1][0];
    let centre = if det.abs() > 1e-9 {
        (
            (r[0] * m[1][1] - m[0][1] * r[1]) / det,
            (m[0][0] * r[1] - m[1][0] * r[0]) / det,
        )
    } else {
        rough
    };
    #[allow(clippy::cast_precision_loss)]
    let count = mesh.vertices.len() as f64;
    let mean = mesh
        .vertices
        .iter()
        .map(|v| {
            let (x, y) = flat(v);
            ((x - centre.0).powi(2) + (y - centre.1).powi(2)).sqrt()
        })
        .sum::<f64>()
        / count;
    #[allow(clippy::cast_possible_truncation)] // metres
    (mean.is_finite() && centre.0.is_finite() && centre.1.is_finite())
        .then_some(((centre.0 as f32, centre.1 as f32), mean as f32))
}

/// The circle through `points` (least squares): its centre and radius, `None` when they lie on
/// no circle (in a line, or too few).
fn fit_circle(points: impl Iterator<Item = (f64, f64)>) -> Option<((f64, f64), f64)> {
    // x² + y² + a·x + b·y + c = 0, from its normal equations.
    let mut m = [[0.0f64; 3]; 3];
    let mut r = [0.0f64; 3];
    let mut count = 0;
    for (x, y) in points {
        let row = [x, y, 1.0];
        let rhs = -(x * x + y * y);
        for a in 0..3 {
            for b in 0..3 {
                m[a][b] += row[a] * row[b];
            }
            r[a] += row[a] * rhs;
        }
        count += 1;
    }
    if count < 3 {
        return None;
    }
    let det = |m: &[[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let d = det(&m);
    if d.abs() < 1e-9 {
        return None;
    }
    let solve = |k: usize| {
        let mut mk = m;
        for row in 0..3 {
            mk[row][k] = r[row];
        }
        det(&mk) / d
    };
    let (a, b, c) = (solve(0), solve(1), solve(2));
    let (cx, cy) = (-a / 2.0, -b / 2.0);
    let r2 = cx * cx + cy * cy - c;
    (r2 > 0.0 && r2.is_finite()).then(|| ((cx, cy), r2.sqrt()))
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
    /// A three-segment arc (two rows, a band's inner and outer edges) is cut into a smooth one:
    /// no corner along its edges, no slice wider than the step, facing as it did; a flat
    /// quad is no arc.
    #[test]
    fn a_band_is_cut_round() {
        use crate::asset::mesh::{MeshData, Sides, SubMesh, Vertex};
        let at = |r: f32, t: f32, v: f32| Vertex {
            position: [r * math::cosf(t), r * math::sinf(t) - 3.0, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [t, v],
            extra: [0, 0],
        };
        let turns = [1.0f32, 1.4, 1.8, 2.2];
        let mut mesh = MeshData::default();
        for &t in &turns {
            mesh.vertices.push(at(3.0, t, 0.0));
            mesh.vertices.push(at(3.5, t, 1.0));
        }
        for k in 0..3u32 {
            let (a, b, c, d) = (2 * k, 2 * k + 1, 2 * k + 2, 2 * k + 3);
            mesh.indices.extend([a, c, b, b, c, d]);
        }
        mesh.submeshes.push(SubMesh {
            surface_index: 0,
            surface: None,
            sides: Sides::One,
            first_index: 0,
            index_count: 18,
        });
        let facing = |m: &MeshData, t: &[u32]| {
            let p: Vec<Vec3> = t
                .iter()
                .map(|&k| Vec3::from(m.vertices[k as usize].position))
                .collect();
            (p[1] - p[0]).cross(p[2] - p[0]).z.signum()
        };
        let was = facing(&mesh, &mesh.indices[..3]);
        let round = round_band(&mesh).expect("an arc");
        assert!(round.indices.len() > mesh.indices.len() * 4);
        // Along each edge it turns a little at a time, where it turned 0.4 at each corner.
        for edge in [0.0f32, 1.0] {
            let mut row: Vec<(f32, Vec3)> = round
                .vertices
                .iter()
                .filter(|v| (v.uv[1] - edge).abs() < 1e-5)
                .map(|v| (v.uv[0], Vec3::from(v.position)))
                .collect();
            row.sort_by(|a, b| a.0.total_cmp(&b.0));
            row.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-5);
            assert!(row.len() > 12, "{row:?}");
            for w in row.windows(3) {
                let (a, b) = (w[1].1 - w[0].1, w[2].1 - w[1].1);
                let bend = math::acosf(a.normalize().dot(b.normalize()).clamp(-1.0, 1.0));
                assert!(bend < 2.0 * BAND_STEP, "a corner at {:?}: {bend}", w[1]);
            }
        }
        for t in round.indices.as_chunks::<3>().0 {
            assert!((facing(&round, t) - was).abs() < 1e-6, "faces as before");
            let u: Vec<f32> = t
                .iter()
                .map(|&k| round.vertices[k as usize].uv[0])
                .collect();
            let span = u.iter().fold(f32::MIN, |a, &b| a.max(b))
                - u.iter().fold(f32::MAX, |a, &b| a.min(b));
            assert!(span <= BAND_STEP + 1e-4, "{span}");
        }
        let quad = MeshData {
            vertices: vec![
                at(0.1, 0.0, 0.0),
                at(0.1, 1.0, 0.0),
                at(0.1, 2.0, 1.0),
                at(0.1, 3.0, 1.0),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            submeshes: mesh.submeshes.clone(),
            ..MeshData::default()
        };
        assert!(round_band(&quad).is_none(), "too small to be a ring's arc");
    }

    fn waves(centre: Vec3, n: u32, out: f32, born: f64, slope: f32) -> Vec<Piece> {
        (0..n)
            .map(|k| {
                #[allow(clippy::cast_precision_loss)]
                let a = k as f32 * std::f32::consts::TAU / n as f32;
                let d = Vec3::new(math::cosf(a), math::sinf(a), 0.0);
                let at = |r: f32| {
                    let p = centre + d * r;
                    Vec3::new(p.x, p.y, centre.z + slope * (p.x - centre.x))
                };
                Piece {
                    seed: k + 1,
                    band: Some(BANDS[0]),
                    ring: Some(Ring::Flame),
                    head: at(out),
                    ahead: d * 2.0,
                    from: at(SET_OFF),
                    born,
                    shows: 1.0,
                    cell: 0,
                    strike: false,
                }
            })
            .collect()
    }

    #[test]
    fn a_casts_waves_make_one_ring_about_where_they_set_off() {
        let centre = Vec3::new(40.0, 60.0, 12.0);
        let mut pieces = waves(centre, 8, 3.5, 10.0, 0.2);
        // Another caster's ring a moment later, well away.
        pieces.extend(waves(Vec3::new(80.0, 60.0, 12.0), 8, 1.5, 10.9, 0.0));
        let found = casts(&pieces);
        assert_eq!(found.len(), 2);
        let (round, members) = &found[0];
        assert_eq!(members.len(), 8);
        assert!(round.centre.distance(centre) < 1e-3, "{:?}", round.centre);
        assert!((round.radius - 3.5).abs() < 1e-3);
        assert!((round.slot - std::f32::consts::TAU / 8.0).abs() < 1e-5);
        assert!((round.slope.0 - 0.2).abs() < 1e-3 && round.slope.1.abs() < 1e-3);
        assert!((round.speed - 2.0).abs() < 1e-4);
        // Its dressing lies on it.
        for u in [-1.0, -0.3, 0.6] {
            let (at, out) = round.front(pieces[2].head, u, 0.4);
            let flat = Vec3::new(at.x - centre.x, at.y - centre.y, 0.0);
            assert!((flat.length() - 3.5).abs() < 1e-3);
            assert!((at.z - round.height(at)).abs() < 1e-3, "on its slope");
            assert!(flat.normalize().dot(out) > 0.999);
        }
    }

    #[test]
    fn a_lone_wave_rings_round_where_it_set_off() {
        let pieces = waves(Vec3::new(5.0, 5.0, 1.0), 1, 4.0, 0.0, 0.0);
        let (round, _) = casts(&pieces)[0];
        assert!(round.centre.distance(Vec3::new(5.0, 5.0, 1.0)) < 1e-3);
        assert!((round.radius - 4.0).abs() < 1e-3);
        assert!(round.slot < 1.0, "it spans its own front");
    }

    #[test]
    fn strikes_make_a_ring_only_when_they_fly_out_all_round() {
        let struck = |mut p: Vec<Piece>| {
            for w in &mut p {
                (w.strike, w.band, w.ring) = (true, Some(band_of(Ring::Acid)), Some(Ring::Acid));
            }
            p
        };
        let centre = Vec3::new(5.0, 5.0, 1.0);
        let ring = casts(&struck(waves(centre, 9, 4.0, 0.0, 0.0)));
        assert_eq!(ring.len(), 1);
        assert!(ring[0].0.centre.distance(centre) < 1e-3);
        assert!(
            casts(&struck(waves(centre, 1, 4.0, 0.0, 0.0))).is_empty(),
            "one strike"
        );
        assert!(
            casts(&struck(waves(centre, 4, 4.0, 0.0, 0.0))).is_empty(),
            "a few"
        );
        let mut half = struck(waves(centre, 16, 4.0, 0.0, 0.0));
        half.truncate(8);
        assert!(casts(&half).is_empty(), "flying one way");
        let mut inward = struck(waves(centre, 9, 4.0, 0.0, 0.0));
        for w in &mut inward {
            w.ahead = -w.ahead;
        }
        assert!(casts(&inward).is_empty(), "closing on a target");
        assert_eq!(band_of(Ring::Acid), WAVES[1].0);
        assert!(pictures(&[STRIKES[0].0]).contains(&band_of(Ring::Acid)));
    }

    #[test]
    fn a_ring_spins_its_dressing_round_and_wraps_in_its_share() {
        let round = Round {
            centre: Vec3::ZERO,
            radius: 4.0,
            slot: std::f32::consts::FRAC_PI_4,
            born: 2.0,
            speed: 2.0,
            slope: (0.0, 0.0),
        };
        let head = Vec3::new(4.0, 0.0, 0.0);
        assert_eq!(round.spun(1.0), 0.0, "not before it sets off");
        let a = round.spun(2.1);
        assert!((a - SPIN * 0.1).abs() < 1e-4);
        let turn = |p: Vec3| math::atan2f(p.y, p.x);
        let (p0, _) = round.front(head, 0.0, 0.0);
        let (p1, _) = round.front(head, 0.0, 0.1);
        assert!((turn(p1) - turn(p0) - 0.1).abs() < 1e-4, "spins on");
        for spun in [0.0, 0.3, 1.0, 5.0] {
            for u in [-1.0, 0.0, 0.99] {
                let (p, _) = round.front(head, u, spun);
                assert!(turn(p).abs() <= round.slot * 0.5 + 1e-4, "within its share");
            }
        }
    }

    #[test]
    fn a_hoop_step_fits_the_ring_closely() {
        for r in [0.7, 1.0, 2.5, 6.0, 12.0] {
            let (step, widen) = hoop_step(r);
            assert!((0.85..1.16).contains(&widen), "{r}: {widen}");
            assert!((hoop_radius(step) * widen - r).abs() < 1e-4);
        }
        assert_eq!(hoop_step(200.0).0, HOOP_STEPS - 1);
        assert_eq!(hoop_id(0x0100_116C, 0), None, "Shock Wave's puff has none");
        assert_eq!(hoop_of(0x0100_1CB3), None);
        let id = hoop_id(BANDS[5], 3).expect("a band's hoop");
        assert_eq!(hoop_of(id), Some((BANDS[5], 3)));
        let hoops = pictures(&[BANDS[7]]);
        assert!(
            hoops.contains(&hoop_id(BANDS[7], 0).expect("a hoop")),
            "prepared with its band"
        );
    }
}
