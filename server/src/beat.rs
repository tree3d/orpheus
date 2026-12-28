//! Finds the beat in a recording to within a few hundredths of a second. Lining up harmonies (`align.rs`) says which
//! bar is playing, but only roughly when it starts, which is not enough to play along to.

use rustfft::{FftPlanner, num_complex::Complex};

use crate::{
    time::{q, to_f64},
    tune::Tune,
};

const WINDOW: usize = 1024;
/// Seconds between frames.
const HOP: f64 = 0.005;

pub struct Beat {
    /// Where each played bar starts, plus where the last one ends, in seconds.
    pub bar_starts: Vec<f64>,
    /// How much more happens on the beat than beside it, in the weakest stretch of the tune. 0 is no beat at all.
    pub pulse: f64,
}

/// Moments when something is struck, bowed or blown: how much louder each frame is than the one before, levelled so
/// that quiet passages count as much as loud ones.
fn starts(samples: &[f32], rate: u32) -> Vec<f64> {
    // Not rounded, or the beat would drift away over a long tune.
    let hop = f64::from(rate) * HOP;
    let fft = FftPlanner::new().plan_fft_forward(WINDOW);
    let shape: Vec<f32> =
        (0..WINDOW).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / WINDOW as f32).cos()).collect();
    let mut before = vec![0f32; WINDOW / 2];
    let raw: Vec<f64> = (0..(samples.len() as f64 / hop) as usize)
        .map(|frame| {
            let first = (frame as f64 * hop) as isize - WINDOW as isize / 2;
            let mut buffer: Vec<Complex<f32>> = (0..WINDOW)
                .map(|i| {
                    let x = usize::try_from(first + i as isize).ok().and_then(|at| samples.get(at)).copied().unwrap_or(0.0);
                    Complex::new(x * shape[i], 0.0)
                })
                .collect();
            fft.process(&mut buffer);
            let mut rise = 0.0;
            for (now, before) in buffer[..WINDOW / 2].iter().zip(&mut before) {
                let loud = (1.0 + 20.0 * now.norm()).ln();
                rise += f64::from((loud - *before).max(0.0));
                *before = loud;
            }
            rise
        })
        .collect();
    let around = (0.75 / HOP) as usize;
    let sums: Vec<(f64, f64)> = std::iter::once((0.0, 0.0))
        .chain(raw.iter().scan((0.0, 0.0), |s, x| {
            *s = (s.0 + x, s.1 + x * x);
            Some(*s)
        }))
        .collect();
    (0..raw.len())
        .map(|i| {
            let (a, b) = (i.saturating_sub(around), (i + around).min(raw.len()));
            let n = (b - a) as f64;
            let mean = (sums[b].0 - sums[a].0) / n;
            let spread = ((sums[b].1 - sums[a].1) / n - mean * mean).max(0.0).sqrt();
            ((raw[i] - mean) / (spread + 0.5)).clamp(-1.0, 4.0)
        })
        .collect()
}

/// `rough` is where the bars start according to the harmonies.
pub fn find(tune: &Tune, rough: &[f64], samples: &[f32], rate: u32) -> Beat {
    let struck = starts(samples, rate);
    let struck_at = |at: f64| {
        let frame = at / HOP;
        if frame < 1.0 || frame as usize + 2 >= struck.len() {
            return 0.0;
        }
        // The loudest of the frames around it, so that a hair early or late still counts.
        let i = frame.round() as usize;
        struck[i - 1].max(struck[i]).max(struck[i + 1])
    };
    let bar = to_f64(tune.bar_length()) * 60.0 / tune.tempo;
    let beat = to_f64(tune.beat()) * 60.0 / tune.tempo;
    let bars = rough.len() - 1;
    // Where things tend to happen in a bar, and how much each says about where the bar is.
    let small = if tune.is_compound() { q(1, 2) } else { tune.beat() / 2 };
    let places: Vec<(f64, f64)> = (0..(tune.bar_length() / small).to_integer())
        .map(|i| {
            let at = small * i;
            let weight = if i == 0 { 1.5 } else if (at / tune.beat()).is_integer() { 1.0 } else { 0.3 };
            (to_f64(at / tune.bar_length()), weight)
        })
        .collect();
    let weights: f64 = places.iter().map(|(_, w)| w).sum();
    let bar_score = |from: f64, length: f64| places.iter().map(|(p, w)| w * struck_at(from + p * length)).sum::<f64>() / weights;

    // YuE2 mostly keeps an even tempo, so first look for the even beat that fits best.
    let middle = bars as f64 / 2.0;
    let centre = rough.iter().sum::<f64>() / rough.len() as f64;
    let mut even = (f64::MIN, bar, centre);
    let slips = (0.45 * beat / 0.01) as i64;
    let finest = (0.012 / (middle * bar).max(1.0)).min(0.002);
    for speed in -((0.03 / finest) as i64)..=(0.03 / finest) as i64 {
        let length = bar * (1.0 + speed as f64 * finest);
        for slip in -slips..=slips {
            let at = centre + slip as f64 * 0.01;
            let score = (0..bars).map(|b| bar_score(at + (b as f64 - middle) * length, length)).sum::<f64>();
            if score > even.0 {
                even = (score, length, at);
            }
        }
    }
    let line: Vec<f64> = (0..=bars).map(|b| even.2 + (b as f64 - middle) * even.1).collect();

    // Then let each bar sit a little early or late, as long as its neighbours agree. A take that really wanders is
    // followed from where the harmonies put it.
    let settle = |base: &[f64]| -> (f64, Vec<f64>) {
        let step = 0.005;
        let reach = (0.12f64.min(beat * 0.2) / step) as i64;
        let choices: Vec<f64> = (-reach..=reach).map(|i| i as f64 * step).collect();
        let score = |b: usize, c: f64| bar_score(base[b] + c, (base[b + 1] - base[b]).max(bar * 0.5));
        let mut totals: Vec<f64> = choices.iter().map(|c| score(0, *c)).collect();
        let mut came = Vec::new();
        for b in 1..bars {
            let (next, from): (Vec<f64>, Vec<usize>) = choices
                .iter()
                .map(|c| {
                    let (from, best) = choices
                        .iter()
                        .zip(&totals)
                        .map(|(p, t)| t - ((c - p) / 0.02).powi(2) * 0.15)
                        .enumerate()
                        .max_by(|a, b| a.1.total_cmp(&b.1))
                        .expect("there are choices");
                    (best + score(b, *c), from)
                })
                .unzip();
            totals = next;
            came.push(from);
        }
        let (mut at, total) = totals.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).expect("there are choices");
        let mut slips = vec![choices[at]];
        for from in came.iter().rev() {
            at = from[at];
            slips.push(choices[at]);
        }
        slips.reverse();
        slips.push(slips[bars - 1]);
        (total / bars as f64, base.iter().zip(&slips).map(|(b, s)| b + s).collect())
    };
    let (steady, wandering) = (settle(&line), settle(rough));
    // Following every whim always fits a little better, so it has to be clearly better.
    let bar_starts = if wandering.0 > steady.0 + 0.25 { wandering.1 } else { steady.1 };

    // A band that loses the beat halfway is no use, however firm it was before, so an average would not do.
    let on_beat: Vec<f64> = (0..bars)
        .map(|b| {
            let length = bar_starts[b + 1] - bar_starts[b];
            let beats = (length / beat).round().max(1.0) as i64;
            let strength = |slip: f64| {
                (0..beats).map(|i| struck_at(bar_starts[b] + (i as f64 / beats as f64) * length + slip)).sum::<f64>() / beats as f64
            };
            // Beside the beat, but not on its halves or thirds, where a band plays too.
            let beside = [0.17, 0.42, 0.58, 0.83].map(|part| strength(part * beat));
            strength(0.0) - beside.iter().sum::<f64>() / beside.len() as f64
        })
        .collect();
    let stretch = 4.min(bars);
    let pulse = on_beat.windows(stretch).map(|w| w.iter().sum::<f64>() / stretch as f64).fold(f64::MAX, f64::min);
    Beat { bar_starts, pulse }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fingering::{Hand, finger},
        instrument,
        sketch::{Brief, Dance, sketch},
        stems::{Stem, render},
        synth::RATE,
        theory::{Key, Mode},
    };

    #[test]
    fn finds_the_beat_of_a_band_that_drifts() {
        for (dance, pace) in [(Dance::Air, 1.02), (Dance::Jig, 0.985), (Dance::Reel, 1.0)] {
            let tune = sketch(&Brief { style: Default::default(), contrast: 0.5, instrument: None, dance, key: Key { tonic: "D".into(), mode: Mode::Major }, busy: 0.5, seed: 3 });
            let guitar = instrument::find("classical-guitar").unwrap();
            let pitches: Vec<i32> = tune.melody.iter().map(|n| n.pitch).collect();
            let places = finger(&pitches, guitar, Hand::Free);
            let Some(places) = places else { continue };
            let sound = render(&tune, guitar, &places, &[], Stem::Backing, pace);
            let bar = to_f64(tune.bar_length()) * 60.0 / tune.tempo / pace;
            let bars = tune.unfold().bars.len();
            // The stem has a bar of lead-in. The rough guess is out by up to a tenth of a second, here and there.
            let rough: Vec<f64> = (0..=bars).map(|b| (b + 1) as f64 * bar + 0.1 * (b as f64 * 1.7).sin()).collect();
            let beat = find(&tune, &rough, &sound, RATE as u32);
            for (b, at) in beat.bar_starts.iter().enumerate() {
                let wanted = (b + 1) as f64 * bar;
                assert!((at - wanted).abs() < 0.015, "{dance:?}: bar {b} found at {at:.3}, is at {wanted:.3}");
            }
            assert!(beat.pulse > 0.8, "{dance:?}: {}", beat.pulse);
        }
    }
}
