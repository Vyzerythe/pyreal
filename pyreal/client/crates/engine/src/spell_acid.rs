//! An Acid Stream's liquid: retail's glob drawn as it is, and with the enhanced looks the bubbles
//! it streams and the splash it bursts in drawn as glowing green liquid ([`ACID`], kind
//! [`KIND`] of [`crate::particles::Look::Blob`]): balls that run together where they touch, bend
//! what is behind them, mirror the sky, and drip as blood does.

/// Retail's acid bubble, which an Acid Stream streams, and the splash its impact bursts with.
pub const ACID: [u32; 2] = [0x0100_1614, 0x0100_1132];
/// The liquid kind `blobs.wgsl` draws acid as: after water (0) and blood (1).
pub const KIND: u8 = 2;

/// Whether `e` drawing picture `id` is an acid spell's liquid: retail's acid bubble or splash on
/// a stream emitted by the metre or a burst.
#[must_use]
pub fn liquid(id: u32, e: &pyreal_animation::data::ParticleEmitterInfo) -> bool {
    ACID.contains(&id)
        && (e.emitter_type & pyreal_animation::data::BIRTHRATE_PER_METER != 0
            || crate::spell_fire::burst(e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyreal_animation::data::{ParticleEmitterInfo, BIRTHRATE_PER_METER};

    #[test]
    fn only_an_acid_spells_stream_or_splash_is_liquid() {
        let stream = ParticleEmitterInfo {
            emitter_type: BIRTHRATE_PER_METER,
            ..ParticleEmitterInfo::default()
        };
        let splash = ParticleEmitterInfo {
            emitter_type: 1,
            total_particles: 30,
            ..ParticleEmitterInfo::default()
        };
        let endless = ParticleEmitterInfo {
            emitter_type: 1,
            ..ParticleEmitterInfo::default()
        };
        assert!(liquid(ACID[0], &stream) && liquid(ACID[1], &splash));
        assert!(
            !liquid(ACID[0], &endless),
            "a creature's endless bubbles stay pictures"
        );
        assert!(!liquid(0x0100_1BBE, &stream), "another picture is not acid");
    }
}
