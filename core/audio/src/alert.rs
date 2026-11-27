//! The chat alert's chime, made once in code at the device's rate. **Not retail**: retail has no
//! alert sound. Two glockenspiel notes a fourth apart, rising, each a sum of sine partials with
//! their own decays, struck softly.

use std::f64::consts::{PI, TAU};

use pyreal_primitives::num::math;

/// The loudest sample of the chime at full volume.
pub const PEAK: f32 = 0.45;

/// How long the chime lasts, in seconds.
pub const SECONDS: f64 = 1.1;

/// A bar's partials: its frequency as a multiple of the note's, its loudness and its decay time
/// in seconds (to a third of its loudness).
const BAR: [(f64, f64, f64); 4] = [
    (1.0, 1.0, 0.45),
    (2.0, 0.08, 0.2),
    (2.756, 0.22, 0.1),
    (5.404, 0.06, 0.04),
];

/// Each note: when it starts, its frequency and its loudness. A high B, then the E above it.
const NOTES: [(f64, f64, f64); 2] = [(0.0, 987.8, 0.85), (0.15, 1318.5, 1.0)];

/// How long a strike takes to reach full loudness, in seconds.
const STRIKE: f64 = 0.0015;

/// How long the end fades to nothing, in seconds.
const TAIL: f64 = 0.1;

/// The chime, mono, at `rate` samples a second, peaking at [`PEAK`].
#[must_use]
pub fn render(rate: u32) -> Vec<f32> {
    let rate = f64::from(rate.max(1));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let len = (SECONDS * rate) as usize;
    let mut out = vec![0.0f64; len];
    let nyquist = rate * 0.45;
    for (at, hz, gain) in NOTES {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let from = (at * rate) as usize;
        for (i, v) in out.iter_mut().enumerate().skip(from) {
            #[allow(clippy::cast_precision_loss)]
            let t = (i - from) as f64 / rate;
            // A raised-cosine strike, so the note starts without a click.
            let strike = if t < STRIKE {
                0.5 - 0.5 * math::cos(PI * t / STRIKE)
            } else {
                1.0
            };
            let mut s = 0.0;
            for (ratio, amp, decay) in BAR {
                if hz * ratio < nyquist {
                    s += amp * math::exp(-t / decay) * math::sin(TAU * hz * ratio * t);
                }
            }
            *v += s * strike * gain;
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let tail = (TAIL * rate).min(len as f64);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    for k in 0..tail as usize {
        #[allow(clippy::cast_precision_loss)]
        let f = k as f64 / tail.max(1.0);
        out[len - 1 - k] *= f;
    }
    let peak = out.iter().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-9);
    #[allow(clippy::cast_possible_truncation)]
    out.iter()
        .map(|v| (v / peak * f64::from(PEAK)) as f32)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chime_is_short_peaks_where_it_should_and_starts_and_ends_silent() {
        for rate in [44_100, 48_000] {
            let s = render(rate);
            assert!(s.len() <= rate as usize * 2);
            let peak = s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!((peak - PEAK).abs() < 1e-3, "peaks at {peak}");
            assert!(s[0].abs() < 1e-3 && s[s.len() - 1].abs() < 1e-6);
        }
    }

    /// Writes the chime to `alert.wav` in `PYREAL_ALERT_WAVS`, for a person to hear.
    #[test]
    #[ignore = "writes a file for a person to hear"]
    fn write_the_chime_for_a_person_to_hear() {
        let Some(dir) = std::env::var_os("PYREAL_ALERT_WAVS") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("alert.wav"), wav(&render(48_000), 48_000)).unwrap();
    }

    /// 16-bit mono WAV bytes of `s` at `rate`.
    fn wav(s: &[f32], rate: u32) -> Vec<u8> {
        let data = u32::try_from(s.len() * 2).unwrap();
        let mut b = Vec::with_capacity(44 + s.len() * 2);
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * 2).to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&data.to_le_bytes());
        for v in s {
            #[allow(clippy::cast_possible_truncation)]
            let q = (v.clamp(-1.0, 1.0) * 32767.0).round() as i16;
            b.extend_from_slice(&q.to_le_bytes());
        }
        b
    }
}
