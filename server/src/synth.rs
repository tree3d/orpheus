//! A plucked string: a burst of noise going round a short feedback loop (Karplus-Strong).
//! Exact, instant and made of separate parts, which is what practice needs.

use std::f32::consts::PI;

use crate::{instrument::Voice, sketch::Rng};

pub const RATE: usize = 44_100;

pub fn frequency(pitch: i32) -> f64 {
    440.0 * 2f64.powf(f64::from(pitch - 69) / 12.0)
}

pub struct Pluck {
    pub start: f64,
    pub seconds: f64,
    pub frequency: f64,
    /// 0 to 1.
    pub strength: f32,
}

/// Adds one note to `out`.
pub fn pluck(out: &mut [f32], voice: &Voice, note: &Pluck, rng: &mut Rng) {
    string(out, voice, note, rng);
    if voice.double_course {
        // The second string of a pair: a hair sharp and a hair late.
        let twin = Pluck {
            start: note.start + 0.004,
            seconds: note.seconds,
            frequency: note.frequency * 2f64.powf(5.0 / 1200.0),
            strength: note.strength * 0.8,
        };
        string(out, voice, &twin, rng);
    }
}

fn string(out: &mut [f32], voice: &Voice, note: &Pluck, rng: &mut Rng) {
    // One trip round the loop takes one period. The damping filter uses `damping` samples of it, whole samples
    // of delay use most of the rest, and an all-pass filter supplies the last fraction so the note is in tune.
    let period = RATE as f64 / note.frequency;
    let whole = (period - voice.damping - 0.2).floor();
    let fraction = period - voice.damping - whole;
    let allpass = ((1.0 - fraction) / (1.0 + fraction)) as f32;
    let size = whole as usize;
    let damping = voice.damping as f32;
    // High strings ring for less time than low ones.
    let ring = voice.ring * (220.0 / note.frequency).powf(0.35);
    let gain = 10f64.powf(-3.0 / (note.frequency * ring)) as f32;

    let mut line = excitation(size, voice, note.strength, rng);
    let start = (note.start * RATE as f64) as usize;
    let length = (note.seconds * RATE as f64) as usize;
    let release = (0.05 * RATE as f64) as usize;
    let attack = 40;
    let (mut at, mut last, mut allpass_in, mut allpass_out) = (0, 0f32, 0f32, 0f32);
    for (i, sample) in out.iter_mut().skip(start).take(length + release).enumerate() {
        let current = line[at];
        let envelope = if i < attack {
            i as f32 / attack as f32
        } else if i > length {
            1.0 - (i - length) as f32 / release as f32
        } else {
            1.0
        };
        *sample += current * envelope;
        let damped = gain * ((1.0 - damping) * current + damping * last);
        last = current;
        allpass_out = allpass * (damped - allpass_out) + allpass_in;
        allpass_in = damped;
        line[at] = allpass_out;
        at = (at + 1) % size;
    }
}

/// The pick: noise, softened, with the overtones missing that have a still point where the string is plucked.
fn excitation(size: usize, voice: &Voice, strength: f32, rng: &mut Rng) -> Vec<f32> {
    let mut burst: Vec<f32> = (0..size).map(|_| rng.unit() as f32 * 2.0 - 1.0).collect();
    // Playing harder is brighter as well as louder.
    let brightness = (voice.brightness as f32 * (0.7 + 0.3 * strength)).clamp(0.05, 0.98);
    for _ in 0..2 {
        let mut smooth = burst[size - 1];
        for x in &mut burst {
            smooth += brightness * (*x - smooth);
            *x = smooth;
        }
    }
    let gap = ((size as f64 * voice.pick_position) as usize).max(1);
    let combed: Vec<f32> = (0..size).map(|i| burst[i] - 0.85 * burst[(i + size - gap) % size]).collect();
    let mean = combed.iter().sum::<f32>() / size as f32;
    let loudness = (combed.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / size as f32).sqrt().max(1e-6);
    combed.iter().map(|x| (x - mean) / loudness * strength * 0.25).collect()
}

/// The hollow body: a few gentle resonances over everything.
pub fn body(samples: &mut [f32], voice: &Voice) {
    for &(centre, width, gain_db) in &voice.body {
        let a = 10f32.powf(gain_db as f32 / 40.0);
        let w = 2.0 * PI * centre as f32 / RATE as f32;
        let alpha = w.sin() / (2.0 * width as f32);
        let a0 = 1.0 + alpha / a;
        let (b0, b1, b2) = ((1.0 + alpha * a) / a0, -2.0 * w.cos() / a0, (1.0 - alpha * a) / a0);
        let (a1, a2) = (b1, (1.0 - alpha / a) / a0);
        let (mut x1, mut x2, mut y1, mut y2) = (0f32, 0f32, 0f32, 0f32);
        for s in samples.iter_mut() {
            let x = *s;
            let y = b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
            (x2, x1, y2, y1) = (x1, x, y1, y);
            *s = y;
        }
    }
}

/// A woodblock tap for the count-in and the click.
pub fn tap(out: &mut [f32], start: f64, strong: bool) {
    let (pitch, level) = if strong { (1320.0, 0.8) } else { (880.0, 0.5) };
    let from = (start * RATE as f64) as usize;
    for (i, sample) in out.iter_mut().skip(from).take(RATE / 14).enumerate() {
        let t = i as f32 / RATE as f32;
        let tone = (2.0 * PI * pitch * t).sin() + 0.4 * (2.0 * PI * pitch * 2.76 * t).sin();
        *sample += level * tone * (-t * 85.0).exp() * (i as f32 / 20.0).min(1.0);
    }
}

pub fn level_to(samples: &mut [f32], peak: f32) {
    let loudest = samples.iter().fold(0f32, |m, s| m.max(s.abs()));
    if loudest > 0.0 {
        let gain = peak / loudest;
        samples.iter_mut().for_each(|s| *s *= gain);
    }
}

pub fn wav(channels: &[Vec<f32>], rate: u32) -> Vec<u8> {
    let count = channels.len() as u16;
    let samples = (0..channels[0].len()).flat_map(|i| channels.iter().map(move |c| c[i]));
    let bytes = (channels[0].len() * channels.len()) as u32 * 2;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes()); // PCM
    out.extend(count.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * 2 * u32::from(count)).to_le_bytes());
    out.extend((2 * count).to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    out.extend(samples.flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instrument::all;

    /// Fundamental near `expected`, by the peak of the autocorrelation with parabolic interpolation.
    fn measured(samples: &[f32], expected: f64) -> f64 {
        let around = RATE as f64 / expected;
        let window = &samples[4000..4000 + 12_000];
        let score = |lag: usize| -> f64 {
            window.iter().zip(&samples[4000 + lag..]).map(|(a, b)| f64::from(a * b)).sum()
        };
        // Look ten periods away: ten times the precision.
        let periods = 10.0;
        let (from, to) = ((around * periods * 0.985) as usize, (around * periods * 1.015) as usize + 1);
        let best = (from..=to).max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap();
        let (l, c, r) = (score(best - 1), score(best), score(best + 1));
        RATE as f64 * periods / (best as f64 + 0.5 * (l - r) / (l - 2.0 * c + r))
    }

    #[test]
    fn every_open_string_and_twelfth_fret_is_in_tune() {
        for instrument in all() {
            for pitch in instrument.strings.iter().flat_map(|s| [*s, s + 7, s + 12]) {
                let wanted = frequency(pitch);
                let mut out = vec![0.0; RATE];
                let note = Pluck { start: 0.0, seconds: 0.9, frequency: wanted, strength: 0.8 };
                string(&mut out, &instrument.voice, &note, &mut Rng::new(1));
                let cents = 1200.0 * (measured(&out, wanted) / wanted).log2();
                assert!(cents.abs() < 3.0, "{} pitch {pitch} is {cents:.1} cents out", instrument.id);
            }
        }
    }
}
