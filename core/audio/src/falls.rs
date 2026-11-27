//! The waterfalls' own sound, made as it plays. **Not retail**: retail lays the sea's wave wash,
//! looped, on a fall's cells. Nothing here is a recording, so nothing loops.
//!
//! A fall is steady broadband noise, as its masking-noise precedent has it: a low rumble of the
//! water's weight, a wide roar over it, the hiss of its spray, and the churn at its foot. From far
//! off only the rumble and the low roar carry; near, the roar opens up and the hiss and the churn
//! come in. Each layer wanders a little in loudness on its own, so it never stands still, and the
//! two ears hear it apart the nearer it is.

use crate::rain::{Band, Low, Pink};

/// What the waterfalls near the listener ask of the sound, set each frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FallSound {
    /// How loud they are heard, 0 to 1: their size and how near they stand.
    pub level: f32,
    /// Where they lie, -1 at the left to 1 at the right.
    pub pan: f32,
    /// How near the nearest stands, 0 far off to 1 at its foot.
    pub near: f32,
    /// How loud, from the sound preferences: 0 for none.
    pub gain: f32,
}

/// The overall level: a fall at its foot peaks well under full scale at gain 1.
const MASTER: f32 = 0.17;
/// Each layer's loudness: the rumble, the far roar, the near roar, the hiss and the churn.
const RUMBLE: f32 = 5.0;
const FAR_ROAR: f32 = 3.2;
const NEAR_ROAR: f32 = 2.6;
const HISS: f32 = 0.42;
const CHURN: f32 = 3.0;
/// How far each layer's loudness wanders, and how fast, cycles a second.
const WANDER: f32 = 0.12;
const WANDER_RATE: f32 = 0.6;
/// How fast the churn beats, cycles a second.
const CHURN_RATE: f32 = 11.0;

/// The generator, one frame at a time.
#[derive(Debug)]
pub(crate) struct FallBed {
    pink: [Pink; 3],
    rumble: [(Band, Low); 2],
    floor: [[Low; 2]; 2],
    air: [Low; 2],
    far: [Band; 2],
    near: [Band; 2],
    hiss: [Band; 2],
    churn: [Band; 2],
    beat: [Low; 2],
    beat_gain: f32,
    wander: [Low; 3],
    wander_gain: f32,
    muffle: [[Low; 2]; 2],
}

/// What a slow wander through `low` of noise even over -1 to 1 is scaled by to swing about one.
fn swing(cut: f32, rate: f32) -> f32 {
    let a = 1.0 - pyreal_primitives::num::math::expf(-std::f32::consts::TAU * cut / rate);
    1.0 / (a / (3.0 * (2.0 - a))).sqrt()
}

impl FallBed {
    pub(crate) fn new(rate: f32) -> Self {
        let nyq = rate * 0.45;
        Self {
            pink: [Pink::default(); 3],
            rumble: [(Band::new(45.0, 130.0, rate), Low::new(160.0, rate)); 2],
            floor: [[Low::new(60.0, rate); 2]; 2],
            air: [Low::new(6500.0f32.min(nyq), rate); 2],
            far: [Band::new(90.0, 750.0, rate); 2],
            near: [Band::new(350.0, 3800.0f32.min(nyq), rate); 2],
            hiss: [Band::new(2600.0f32.min(nyq * 0.5), 8000.0f32.min(nyq), rate); 2],
            churn: [Band::new(220.0, 820.0, rate); 2],
            beat: [Low::new(CHURN_RATE, rate); 2],
            beat_gain: swing(CHURN_RATE, rate),
            wander: [Low::new(WANDER_RATE, rate); 3],
            wander_gain: swing(WANDER_RATE, rate),
            muffle: [[Low::new(500.0, rate); 2]; 2],
        }
    }

    /// One frame of `s`, left and right, `indoors` 0 to 1, from eight fresh `noise` values even
    /// over -1 to 1.
    pub(crate) fn frame(&mut self, s: FallSound, indoors: f32, noise: [f32; 8]) -> [f32; 2] {
        let near = s.near.clamp(0.0, 1.0);
        // The ears hear a near fall apart and a far one as one sound.
        let apart = 0.35 + 0.6 * near;
        let (own, shared) = (apart.sqrt(), (1.0 - apart).sqrt());
        let common = self.pink[2].run(noise[2]);
        let mut wander = [0.0f32; 3];
        for (k, w) in wander.iter_mut().enumerate() {
            let m = (self.wander[k].run(noise[3 + k]) * self.wander_gain * 0.5).clamp(-1.0, 1.0);
            *w = 1.0 + WANDER * m;
        }
        // A fall off to one side is louder in that ear; at its foot it is all round.
        let side = s.pan.clamp(-1.0, 1.0) * (1.0 - 0.7 * near);
        let ears = [(0.5 * (1.0 - side)).sqrt(), (0.5 * (1.0 + side)).sqrt()];
        let mut out = [0.0f32; 2];
        for (c, v) in out.iter_mut().enumerate() {
            let x = self.pink[c].run(noise[c]) * own + common * shared;
            let low = self.rumble[c].0.run(x);
            let rumble = self.rumble[c].1.run(low) * RUMBLE * (0.6 + 0.4 * near) * wander[0];
            let far = self.far[c].run(x) * FAR_ROAR * (1.0 - 0.45 * near) * wander[1];
            let open = self.near[c].run(x) * NEAR_ROAR * near * wander[1];
            let hiss = self.hiss[c].run(noise[c]) * HISS * near * near.sqrt() * wander[2];
            let beat =
                0.5 + 0.5 * (self.beat[c].run(noise[6 + c]) * self.beat_gain).clamp(-1.0, 1.0);
            let churn = self.churn[c].run(x) * CHURN * near * beat;
            let all = rumble + far + open + hiss + churn;
            // Nothing under the lowest a fall is heard at: it would only eat the headroom.
            let over = all - self.floor[c][0].run(all);
            let heard = self.air[c].run(over - self.floor[c][1].run(over));
            let once = self.muffle[c][0].run(heard);
            let walled = self.muffle[c][1].run(once) * 0.5;
            *v = (heard + (walled - heard) * indoors.clamp(0.0, 1.0))
                * ears[c]
                * std::f32::consts::SQRT_2
                * MASTER
                * s.level.clamp(0.0, 1.0)
                * s.gain;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use crate::rain::{WeatherBed, WeatherSound};

    use super::*;

    const RATE: u32 = 48_000;

    fn falls(level: f32, pan: f32, near: f32) -> WeatherSound {
        WeatherSound {
            falls: FallSound {
                level,
                pan,
                near,
                gain: 1.0,
            },
            ..WeatherSound::default()
        }
    }

    /// Four seconds of `w`, stereo, after three for the glide to settle.
    fn render(w: WeatherSound) -> Vec<f32> {
        let mut bed = WeatherBed::new(RATE);
        bed.set(w);
        let mut settle = vec![0.0; RATE as usize * 2 * 3];
        bed.add_to(&mut settle, 2);
        let mut out = vec![0.0; RATE as usize * 2 * 4];
        bed.add_to(&mut out, 2);
        out
    }

    fn rms(v: impl Iterator<Item = f32>) -> f32 {
        let (mut sum, mut n) = (0.0f32, 0.0f32);
        for s in v {
            sum += s * s;
            n += 1.0;
        }
        (sum / n.max(1.0)).sqrt()
    }

    fn side(v: &[f32], c: usize) -> f32 {
        rms(v.iter().skip(c).step_by(2).copied())
    }

    #[test]
    fn a_fall_is_heard_with_no_weather_and_never_past_full_scale() {
        let out = render(falls(1.0, 0.0, 1.0));
        let loud = rms(out.iter().copied());
        let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(loud > 0.05, "a fall at its foot at {loud}");
        assert!(
            peak < 1.0 && out.iter().all(|s| s.is_finite()),
            "peak {peak}"
        );
    }

    #[test]
    fn no_fall_near_is_silence_and_costs_nothing() {
        let mut bed = WeatherBed::new(RATE);
        bed.set(falls(0.0, 0.0, 0.0));
        let mut out = vec![0.25; 4096];
        bed.add_to(&mut out, 2);
        assert!(out.iter().all(|s| *s == 0.25));
        assert!(bed.is_silent());
    }

    #[test]
    fn a_far_fall_has_lost_its_hiss() {
        // The hiss: what changes from one frame to the next, against the whole.
        let hiss =
            |v: &[f32]| rms(v.windows(3).step_by(2).map(|w| w[2] - w[0])) / rms(v.iter().copied());
        let (near, far) = (render(falls(1.0, 0.0, 1.0)), render(falls(1.0, 0.0, 0.0)));
        assert!(
            hiss(&far) < hiss(&near) * 0.5,
            "{} {}",
            hiss(&far),
            hiss(&near)
        );
    }

    #[test]
    fn a_fall_to_the_right_is_louder_in_the_right_ear() {
        let out = render(falls(1.0, 1.0, 0.2));
        assert!(side(&out, 1) > side(&out, 0) * 1.5);
    }

    #[test]
    fn it_never_repeats_itself() {
        let out = render(falls(1.0, 0.0, 1.0));
        let (a, b) = out.split_at(out.len() / 2);
        assert!(a.iter().zip(b).filter(|(x, y)| x == y).count() < 16);
    }
}
