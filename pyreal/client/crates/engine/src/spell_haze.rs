//! Haze bending what is behind a spell, with the enhanced looks:
//! - round a Shock Wave's ring, heat haze as it flies ([`ring`]), and on impact a shell of it
//!   thrown out and fading ([`shell`]); Force Bolt shares Shock Wave's scripts, and so its haze;
//! - round a Nether Bolt's core, a void drawing what is behind it in, swirling and darkening it
//!   ([`void`]), and on impact a shell of it falling in on itself ([`implosion`]).
//!
//! A Shock Wave's ring is retail's shock ring picture ([`RINGS`]) on a stream emitted by the
//! metre; its impact is a burst of its grey puff ([`BURSTS`]). A Nether Bolt's core and impact
//! are its magenta puff ([`NETHER`]) streamed and burst. Each haze is one particle
//! ([`crate::particles::Look::Haze`]) drawn with the ice by `haze.wgsl` over the copy of the frame
//! behind it.

use glam::{Affine3A, Quat, Vec3};

/// Retail's shock ring picture, and the grey puff a Shock Wave's impact bursts with.
pub const RINGS: [u32; 1] = [0x0100_113E];
pub const BURSTS: [u32; 1] = [0x0100_116C];
/// A Nether Bolt's magenta puff, which its core streams and its impact bursts.
pub const NETHER: [u32; 1] = [0x0100_2166];
/// The kinds of haze `haze.wgsl` draws: heat round a ring, a heat shell, a void ball, a void shell.
pub const RING: u8 = 0;
pub const SHELL: u8 = 1;
pub const VOID: u8 = 2;
pub const VOID_SHELL: u8 = 3;
/// A void's radius over its stream's largest scale, and its strength; an implosion's reach over
/// its burst's largest scale, how long it takes, and its strength.
const VOID_REACH: f32 = 1.1;
const VOID_STRENGTH: f32 = 0.9;
const IMPLODE_REACH: f32 = 1.4;
pub const IMPLODE_SECONDS: f32 = 0.5;
const IMPLODE_STRENGTH: f32 = 1.0;
/// The ring's haze radius over its picture's (its band then stands outside the ring's card, so
/// the ring itself shows crisp), and its strength at the smallest and largest of
/// its emitter's lives (the size tiers live 0.3, 0.6 and 1 second).
const RING_REACH: f32 = 1.25;
const RING_STRENGTH: (f32, f32) = (0.55, 1.0);
/// How long an impact's shell lasts, seconds; how far it reaches over its puffs' largest scale;
/// and how strong it is at first.
pub const SHELL_SECONDS: f32 = 0.55;
const SHELL_REACH: f32 = 1.1;
const SHELL_STRENGTH: f32 = 1.0;

/// Whether `e` drawing picture `id` is a Shock Wave's ring: retail's shock ring, by the metre.
#[must_use]
pub fn ring_stream(id: u32, e: &pyreal_animation::data::ParticleEmitterInfo) -> bool {
    e.emitter_type & pyreal_animation::data::BIRTHRATE_PER_METER != 0 && RINGS.contains(&id)
}

/// Whether `e` drawing picture `id` is a Shock Wave's impact: a burst of its grey puff.
#[must_use]
pub fn burst(id: u32, e: &pyreal_animation::data::ParticleEmitterInfo) -> bool {
    crate::spell_fire::burst(e) && BURSTS.contains(&id)
}

/// The ring's haze at `centre` facing `ahead`: its picture `half` wide at its emitter's `scale`,
/// as strong as its emitter's `life` (seconds) says. The transform carries its radius on every
/// axis and its axis as its third.
#[must_use]
pub fn ring(centre: Vec3, ahead: Vec3, half: f32, scale: f32, life: f32) -> (Affine3A, f32) {
    let axis = ahead.normalize_or(Vec3::Y);
    let radius = RING_REACH * half * scale.max(1.0);
    let t = ((life - 0.3) / 0.7).clamp(0.0, 1.0);
    let strength = RING_STRENGTH.0 + (RING_STRENGTH.1 - RING_STRENGTH.0) * t;
    (
        Affine3A::from_scale_rotation_translation(
            Vec3::splat(radius),
            Quat::from_rotation_arc(Vec3::Z, axis),
            centre,
        ),
        strength,
    )
}

/// An impact's shell at `centre`, `seconds` after it burst, its puffs `scale` at their largest:
/// swelling fast, then slowing, fading as it goes; none past [`SHELL_SECONDS`].
#[must_use]
pub fn shell(centre: Vec3, scale: f32, seconds: f32) -> Option<(Affine3A, f32)> {
    let t = seconds / SHELL_SECONDS;
    if !(0.0..1.0).contains(&t) {
        return None;
    }
    let grown = 1.0 - (1.0 - t) * (1.0 - t);
    let radius = (SHELL_REACH * scale * grown).max(0.05);
    Some((
        Affine3A::from_scale_rotation_translation(Vec3::splat(radius), Quat::IDENTITY, centre),
        SHELL_STRENGTH * (1.0 - t),
    ))
}

/// Whether `e` drawing picture `id` is a Nether Bolt's core: its magenta puff, by the metre.
#[must_use]
pub fn nether_stream(id: u32, e: &pyreal_animation::data::ParticleEmitterInfo) -> bool {
    e.emitter_type & pyreal_animation::data::BIRTHRATE_PER_METER != 0 && NETHER.contains(&id)
}

/// Whether `e` drawing picture `id` is a Nether Bolt's impact: a burst of its magenta puff.
#[must_use]
pub fn nether_burst(id: u32, e: &pyreal_animation::data::ParticleEmitterInfo) -> bool {
    crate::spell_fire::burst(e) && NETHER.contains(&id)
}

/// The void round a Nether Bolt's core at `centre`, its stream `scale` at its largest.
#[must_use]
pub fn void(centre: Vec3, scale: f32) -> (Affine3A, f32) {
    (
        Affine3A::from_scale_rotation_translation(
            Vec3::splat(VOID_REACH * scale),
            Quat::IDENTITY,
            centre,
        ),
        VOID_STRENGTH,
    )
}

/// A Nether Bolt's impact at `centre`, `seconds` after it burst, its puffs `scale` at their
/// largest: a shell of void falling in on itself, quicker as it goes, strongest as it closes;
/// none past [`IMPLODE_SECONDS`].
#[must_use]
pub fn implosion(centre: Vec3, scale: f32, seconds: f32) -> Option<(Affine3A, f32)> {
    let t = seconds / IMPLODE_SECONDS;
    if !(0.0..1.0).contains(&t) {
        return None;
    }
    let radius = (IMPLODE_REACH * scale * (1.0 - t * t)).max(0.05);
    Some((
        Affine3A::from_scale_rotation_translation(Vec3::splat(radius), Quat::IDENTITY, centre),
        IMPLODE_STRENGTH * (0.4 + 0.6 * t) * (1.0 - t).sqrt(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_faces_its_flight_and_carries_its_radius() {
        let (a, _) = ring(Vec3::ONE, Vec3::X, 0.5, 1.0, 0.3);
        let z = Vec3::from(a.matrix3.z_axis);
        assert!((z.length() - RING_REACH * 0.5).abs() < 1e-4);
        assert!(z.normalize().dot(Vec3::X) > 0.999);
        assert_eq!(Vec3::from(a.translation), Vec3::ONE);
    }

    #[test]
    fn a_longer_lived_ring_bends_harder() {
        let (_, weak) = ring(Vec3::ZERO, Vec3::X, 0.5, 1.0, 0.3);
        let (_, strong) = ring(Vec3::ZERO, Vec3::X, 0.5, 1.5, 1.0);
        assert!(strong > weak);
    }

    #[test]
    fn an_implosion_falls_in_and_is_gone() {
        let (early, _) = implosion(Vec3::ZERO, 1.8, 0.05).expect("early");
        let (late, _) = implosion(Vec3::ZERO, 1.8, 0.4).expect("late");
        assert!(late.matrix3.x_axis.length() < early.matrix3.x_axis.length());
        assert!(implosion(Vec3::ZERO, 1.8, IMPLODE_SECONDS).is_none());
    }

    #[test]
    fn a_void_grows_with_its_stream() {
        let (small, _) = void(Vec3::ZERO, 1.5);
        let (large, _) = void(Vec3::ZERO, 3.5);
        assert!(large.matrix3.x_axis.length() > small.matrix3.x_axis.length());
    }

    #[test]
    fn the_shell_swells_and_fades_then_is_gone() {
        let (early, a) = shell(Vec3::ZERO, 1.5, 0.05).expect("early");
        let (late, b) = shell(Vec3::ZERO, 1.5, 0.45).expect("late");
        assert!(late.matrix3.x_axis.length() > early.matrix3.x_axis.length());
        assert!(b < a);
        assert!(shell(Vec3::ZERO, 1.5, SHELL_SECONDS).is_none());
    }
}
