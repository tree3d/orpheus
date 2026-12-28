//! Tells a plucked string from a bowed one. A plucked note is loudest at once and its overtones die away fast;
//! a bow keeps feeding them. YuE2 likes to bring in a bow, often halfway through.

use rustfft::{FftPlanner, num_complex::Complex};

use crate::{time::to_f64, tune::Tune};

const WINDOW: usize = 512;
const SIZE: usize = 2048;
/// Seconds between frames.
const HOP: f64 = 0.005;
/// Seconds between the moments judged, and how far around each to listen.
const STEP: f64 = 0.5;
const AROUND: f64 = 1.8;
/// A bow is only believed after this many moments in a row.
const SHORTEST: usize = 3;
/// How fast overtones fade in decibels a second. Takes known to be plucked mostly gave 25 to 45, bowed ones under 5.
const PLUCKED: f64 = 14.0;

/// The moments that could be judged, in seconds, and whether each sounded bowed.
pub fn listen(tune: &Tune, bar_starts: &[f64], samples: &[f32], rate: u32) -> Vec<(f64, bool)> {
    let step = (rate / 16_000).max(1) as usize;
    let low: Vec<f32> = samples.chunks_exact(step).map(|c| c.iter().sum::<f32>() / step as f32).collect();
    let rate = f64::from(rate) / step as f64;
    let per_quarter = 60.0 / tune.tempo;
    let bar = to_f64(tune.bar_length());
    let heard_at = |at: f64| {
        let index = ((at / bar) as usize).min(bar_starts.len() - 2);
        bar_starts[index] + (at / bar - index as f64) * (bar_starts[index + 1] - bar_starts[index])
    };

    let fft = FftPlanner::new().plan_fft_forward(SIZE);
    let shape: Vec<f32> =
        (0..WINDOW).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / WINDOW as f32).cos()).collect();
    let fades: Vec<(f64, f64)> = tune
        .unfold()
        .melody
        .iter()
        .filter_map(|(_, n)| {
            let length = to_f64(n.dur) * per_quarter;
            let start = heard_at(to_f64(n.at));
            let pitch = crate::synth::frequency(n.pitch);
            if length < 0.14 {
                return None;
            }
            let first = ((start - 0.2) * rate) as isize - WINDOW as isize / 2;
            let frames = ((length.min(1.3) + 0.25) / HOP) as usize;
            let hop = (HOP * rate) as usize;
            let first = usize::try_from(first).unwrap_or(0);
            if first + frames * hop + WINDOW > low.len() {
                return None;
            }
            // How loud each overtone is, frame by frame.
            let bands: Vec<(usize, usize)> = (1..=12)
                .map(|h| pitch * f64::from(h))
                .take_while(|f| *f < 5000.0)
                .map(|f| {
                    let reach = (f * 0.02).max(18.0);
                    let bin = |f: f64| f * SIZE as f64 / rate;
                    (bin(f - reach).ceil().max(0.0) as usize, bin(f + reach).floor() as usize)
                })
                .collect();
            let loudness: Vec<Vec<f64>> = (0..frames)
                .map(|frame| {
                    let mut buffer = vec![Complex::new(0f32, 0.0); SIZE];
                    for i in 0..WINDOW {
                        buffer[i].re = low[first + frame * hop + i] * shape[i];
                    }
                    fft.process(&mut buffer);
                    bands
                        .iter()
                        .map(|&(a, b)| 20.0 * f64::from(buffer[a..=b].iter().map(|x| x.norm()).fold(0f32, f32::max) + 1e-6).log10())
                        .collect()
                })
                .collect();
            fade(&loudness, length).map(|fade| (start + length / 2.0, fade))
        })
        .collect();

    let seconds = low.len() as f64 / rate;
    let mut moments: Vec<(f64, bool)> = (0..(seconds / STEP) as usize)
        .filter_map(|i| {
            let at = i as f64 * STEP;
            let near: Vec<f64> = fades.iter().filter(|(t, _)| (t - at).abs() < AROUND).map(|(_, f)| *f).collect();
            (near.len() >= 3).then(|| (at, median(near) < PLUCKED))
        })
        .collect();
    // One soft note is not a bow.
    for run in moments.chunk_by_mut(|a, b| a.1 == b.1).filter(|run| run.len() < SHORTEST) {
        run.iter_mut().for_each(|m| m.1 = false);
    }
    moments
}

/// Decibels a second lost by the middle overtone, from just after the note starts.
fn fade(loudness: &[Vec<f64>], length: f64) -> Option<f64> {
    let total: Vec<f64> = loudness.iter().map(|f| f.iter().sum::<f64>() / f.len() as f64).collect();
    let rise = 4;
    let search = ((0.4 / HOP) as usize).min(total.len().checked_sub(rise + 1)?);
    let onset = (0..search).max_by(|a, b| (total[a + rise] - total[*a]).total_cmp(&(total[b + rise] - total[*b])))?;
    let start = onset + rise + 2;
    let end = (start + ((length - 0.09).clamp(0.07, 0.7) / HOP) as usize).min(loudness.len());
    if end < start + (0.06 / HOP) as usize {
        return None;
    }
    let note = &loudness[start..end];
    let loudest: Vec<f64> = (0..note[0].len()).map(|h| note[..3].iter().map(|f| f[h]).fold(f64::MIN, f64::max)).collect();
    let top = loudest.iter().copied().fold(f64::MIN, f64::max);
    let middle = (note.len() - 1) as f64 / 2.0;
    let spread: f64 = (0..note.len()).map(|i| (i as f64 - middle).powi(2)).sum();
    let slopes = (0..loudest.len())
        .filter(|h| loudest[*h] > top - 40.0)
        .map(|h| -note.iter().enumerate().map(|(i, f)| (i as f64 - middle) * f[h]).sum::<f64>() / spread / HOP)
        .collect();
    Some(median(slopes))
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    if values.len().is_multiple_of(2) { (values[middle - 1] + values[middle]) / 2.0 } else { values[middle] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fingering::{Hand, finger},
        instrument,
        stems::{Stem, render},
        synth::{RATE, frequency},
        tune::tests::small_jig,
    };

    #[test]
    fn hears_where_a_bow_comes_in() {
        let mut tune = small_jig();
        tune.tempo = 90.0;
        let mandolin = instrument::find("octave-mandolin").unwrap();
        let pitches: Vec<i32> = tune.melody.iter().map(|n| n.pitch).collect();
        let places = finger(&pitches, mandolin, Hand::Free).unwrap();
        let bar = to_f64(tune.bar_length()) * 60.0 / tune.tempo;
        let bars = tune.unfold().bars.len();
        let starts: Vec<f64> = (0..=bars).map(|b| b as f64 * bar).collect();
        let mut sound = render(&tune, mandolin, &places, &[], Stem::Melody, 1.0)[(bar * RATE as f64) as usize..].to_vec();
        sound.resize(((bars as f64 + 1.0) * bar * RATE as f64) as usize, 0.0);
        assert!(listen(&tune, &starts, &sound, RATE as u32).iter().all(|(_, bowed)| !bowed));

        // From the fourth bar on, the same notes held the way a bow holds them.
        let change = 3.0 * bar;
        sound[(change * RATE as f64) as usize..].fill(0.0);
        for (_, n) in tune.unfold().melody {
            let (from, length) = (to_f64(n.at) * 60.0 / tune.tempo, to_f64(n.dur) * 60.0 / tune.tempo);
            if from + 0.01 < change {
                continue;
            }
            for i in 0..(length * RATE as f64) as usize {
                let t = i as f64 / RATE as f64;
                let swell = (t / 0.08).min(1.0) * ((length - t) / 0.03).min(1.0);
                let tone: f64 = (1..=8).map(|h| (std::f64::consts::TAU * frequency(n.pitch) * f64::from(h) * t).sin() / f64::from(h)).sum();
                sound[(from * RATE as f64) as usize + i] += (0.2 * swell * tone) as f32;
            }
        }
        let heard = listen(&tune, &starts, &sound, RATE as u32);
        let first = heard.iter().find(|(_, bowed)| *bowed).unwrap().0;
        assert!((first - change).abs() < 1.6, "heard the bow at {first:.1}, it comes in at {change:.1}");
        assert!(heard.iter().filter(|(t, _)| *t > change + 1.5).all(|(_, bowed)| *bowed));
    }
}
