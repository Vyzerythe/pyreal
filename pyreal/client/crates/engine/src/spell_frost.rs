//! A Frost Bolt's cold: retail's spinning star and its flakes drawn as they are (the pack makes
//! the star clear ice), and with the enhanced looks a white light glowing from inside the star
//! ([`core()`]), glints twinkling round it ([`glints`]), motes of frost shed into its wake that sink
//! and pale ([`crate::spell_fire::Ember`] with `cold`), its light white and steady, and on impact
//! a flash of that light and a spray of motes.
//!
//! A Frost Bolt is retail's snowflake picture ([`FLAKES`]) on a stream emitted by the metre; its
//! impact is a burst of it.

use glam::Vec3;
use pyreal_primitives::num::math;

/// Retail's snowflake, which a Frost Bolt streams and bursts with.
pub const FLAKES: [u32; 1] = [0x0100_112F];
/// The light inside the star: its radius over the stream's largest scale and its strength; the
/// faint light round it; its colour, white with a breath of ice.
pub const CORE_SIZE: f32 = 0.36;
pub const CORE_STRENGTH: f32 = 1.0;
pub const HALO_SIZE: f32 = 0.75;
pub const HALO_STRENGTH: f32 = 0.3;
pub const WHITE: Vec3 = Vec3::new(0.94, 0.97, 1.0);
/// How far toward the eye, over the scale, the light is drawn: the star's face, so the clear ice
/// in front of its middle does not hide it.
pub const FACE: f32 = 0.6;
/// The glints: how many, how far out over the scale, how big, and how fast they turn round it.
pub const GLINTS: u32 = 5;
const GLINT_OUT: f32 = 0.32;
pub const GLINT_SIZE: f32 = 0.06;
const GLINT_TURN: f32 = 2.2;

/// Whether `e` drawing picture `id` is a Frost Bolt's stream: its snowflake, by the metre.
#[must_use]
pub fn stream(id: u32, e: &pyreal_animation::data::ParticleEmitterInfo) -> bool {
    e.emitter_type & pyreal_animation::data::BIRTHRATE_PER_METER != 0 && FLAKES.contains(&id)
}

/// Whether `e` drawing picture `id` is a Frost Bolt's impact: a burst of its snowflake.
#[must_use]
pub fn burst(id: u32, e: &pyreal_animation::data::ParticleEmitterInfo) -> bool {
    crate::spell_fire::burst(e) && FLAKES.contains(&id)
}

/// The light inside the star, its stream `scale` at its largest: its radius and strength, a slow
/// shimmer on `seconds`.
#[must_use]
pub fn core(scale: f32, seed: u32, seconds: f64) -> (f32, f32) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // a beat's phase
    let t = (seconds % 3600.0) as f32 + (seed % 997) as f32 * 0.37;
    (
        CORE_SIZE * scale,
        CORE_STRENGTH * (0.92 + 0.08 * math::sinf(t * 7.0)),
    )
}

/// The glints round the star at `seconds`: each one's place from its middle and how much it
/// shows, turning round it and twinkling on and off.
#[must_use]
pub fn glints(scale: f32, seed: u32, seconds: f64) -> Vec<(Vec3, f32)> {
    #[allow(clippy::cast_possible_truncation)] // seconds into a turn
    let t = (seconds % 3600.0) as f32;
    (0..GLINTS)
        .map(|k| {
            #[allow(clippy::cast_precision_loss)]
            let kf = k as f32;
            let phase = kf / GLINTS as f32 * std::f32::consts::TAU + (seed % 97) as f32;
            let a = phase + t * GLINT_TURN;
            let tilt = math::sinf(phase * 1.7) * 0.8;
            let r = GLINT_OUT * scale;
            let at = Vec3::new(math::cosf(a) * r, math::sinf(a) * r * 0.6, tilt * r * 0.7);
            let blink = math::sinf(t * (5.0 + kf) + phase).max(0.0);
            (at, blink * blink)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_core_grows_with_the_star() {
        let (small, _) = core(1.0, 3, 1.0);
        let (large, s) = core(2.0, 3, 1.0);
        assert!(large > small && s > 0.8);
    }

    #[test]
    fn the_glints_turn_round_the_star_and_twinkle() {
        let a = glints(2.0, 9, 1.0);
        let b = glints(2.0, 9, 1.2);
        assert_eq!(a.len(), GLINTS as usize);
        assert!(
            a.iter().zip(&b).any(|(x, y)| x.0.distance(y.0) > 0.05),
            "they turn"
        );
        assert!(a.iter().all(|(p, _)| p.length() < GLINT_OUT * 2.0 * 1.3));
        assert!(a.iter().chain(&b).any(|g| g.1 < 0.05) && a.iter().chain(&b).any(|g| g.1 > 0.5));
    }
}
