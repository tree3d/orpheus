//! Lines a recording up with the score that asked for it, by comparing which notes of the octave sound when
//! (chroma) and finding the cheapest way to stretch one onto the other (dynamic time warping).

use rustfft::{FftPlanner, num_complex::Complex};

use crate::{time::to_f64, tune::Tune};

/// Seconds between frames.
const HOP: f64 = 0.1;
const WINDOW: usize = 4096;

type Chroma = [f32; 12];

pub struct Alignment {
    /// Where each played bar starts in the recording, in seconds, plus where the last one ends.
    pub bar_starts: Vec<f64>,
    /// How alike the two are along the best path, from 0 to 1.
    pub likeness: f64,
}

fn normalised(mut c: Chroma) -> Chroma {
    let size = c.iter().map(|x| x * x).sum::<f32>().sqrt();
    if size > 1e-6 {
        c.iter_mut().for_each(|x| *x /= size);
    }
    c
}

/// `samples` is one channel at `rate`.
fn recording_chroma(samples: &[f32], rate: u32) -> Vec<Chroma> {
    // A quarter of the rate still reaches far above any note we care about.
    let step = (rate / 12_000).max(1) as usize;
    let low: Vec<f32> = samples.chunks_exact(step).map(|c| c.iter().sum::<f32>() / step as f32).collect();
    let rate = f64::from(rate) / step as f64;
    let hop = rate * HOP;
    let fft = FftPlanner::new().plan_fft_forward(WINDOW);
    let shape: Vec<f32> =
        (0..WINDOW).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / WINDOW as f32).cos()).collect();
    let class_of: Vec<Option<usize>> = (0..WINDOW / 2)
        .map(|bin| {
            let f = bin as f64 * rate / WINDOW as f64;
            (65.0..1800.0).contains(&f).then(|| (69.0 + 12.0 * (f / 440.0).log2()).round().rem_euclid(12.0) as usize)
        })
        .collect();
    (0..(low.len() as f64 / hop) as usize)
        .map(|frame| {
            let centre = (frame as f64 * hop) as isize;
            let mut buffer: Vec<Complex<f32>> = (0..WINDOW)
                .map(|i| {
                    let at = centre + i as isize - WINDOW as isize / 2;
                    let x = usize::try_from(at).ok().and_then(|a| low.get(a)).copied().unwrap_or(0.0);
                    Complex::new(x * shape[i], 0.0)
                })
                .collect();
            fft.process(&mut buffer);
            let mut chroma = [0f32; 12];
            for (bin, class) in class_of.iter().enumerate() {
                if let Some(class) = class {
                    chroma[*class] += buffer[bin].norm().sqrt();
                }
            }
            let floor = chroma.iter().copied().fold(f32::MAX, f32::min);
            normalised(chroma.map(|x| x - floor))
        })
        .collect()
}

fn score_chroma(tune: &Tune, seconds: f64) -> Vec<Chroma> {
    let played = tune.unfold();
    let per_quarter = 60.0 / tune.tempo;
    let mut frames = vec![[0f32; 12]; (seconds / HOP).ceil() as usize];
    let mut add = |from: f64, to: f64, pitch_class: i32, weight: f32| {
        let (first, last) = ((from * per_quarter / HOP) as usize, (to * per_quarter / HOP) as usize);
        let end = frames.len();
        for frame in &mut frames[first.min(end)..=last.min(end - 1)] {
            frame[pitch_class.rem_euclid(12) as usize] += weight;
        }
    };
    for (_, n) in &played.melody {
        add(to_f64(n.at), to_f64(n.end()), n.pitch, 1.0);
    }
    for n in &played.harmony {
        add(to_f64(n.at), to_f64(n.end()), n.pitch, 0.6);
    }
    for c in &played.chords {
        if let Some(chord) = crate::theory::Chord::parse(&c.symbol) {
            for class in chord.pitch_classes() {
                add(to_f64(c.at), to_f64(c.end()), class, 0.4);
            }
        }
    }
    frames.into_iter().map(normalised).collect()
}

pub fn align(tune: &Tune, samples: &[f32], rate: u32) -> Option<Alignment> {
    let played_bars = tune.unfold().bars.len();
    let bar_seconds = to_f64(tune.bar_length()) * 60.0 / tune.tempo;
    let score = score_chroma(tune, played_bars as f64 * bar_seconds);
    let heard = recording_chroma(samples, rate);
    let (rows, columns) = (score.len(), heard.len());
    // Twenty minutes against twenty minutes would need a gigabyte; no tune here is near that.
    if rows < 10 || columns < 10 || rows * columns > 60_000_000 {
        return None;
    }

    let distance = |r: usize, c: usize| 1.0 - score[r].iter().zip(&heard[c]).map(|(a, b)| a * b).sum::<f32>();
    let mut cost = vec![f32::INFINITY; rows * columns];
    let mut came = vec![0u8; rows * columns];
    // Holding still in one while the other moves on costs a little extra, or silence would swallow whole bars.
    let hold = 0.12;
    for r in 0..rows {
        for c in 0..columns {
            let here = distance(r, c);
            let at = r * columns + c;
            if r == 0 && c == 0 {
                cost[at] = here;
                continue;
            }
            let both = if r > 0 && c > 0 { cost[at - columns - 1] } else { f32::INFINITY };
            let score_only = if r > 0 { cost[at - columns] + hold } else { f32::INFINITY };
            let sound_only = if c > 0 { cost[at - 1] + hold } else { f32::INFINITY };
            let (best, from) = if both <= score_only && both <= sound_only {
                (both, 0)
            } else if score_only <= sound_only {
                (score_only, 1)
            } else {
                (sound_only, 2)
            };
            cost[at] = best + here;
            came[at] = from;
        }
    }

    // The recording may run on after the tune ends, so finish wherever the last score frame fits best.
    let bottom = (rows - 1) * columns;
    let mut c = (columns / 2..columns).min_by(|a, b| {
        let settled = |c: &usize| cost[bottom + c] / (rows + c) as f32;
        settled(a).total_cmp(&settled(b))
    })?;
    let mut r = rows - 1;
    let mut sums = vec![(0f64, 0u32); rows];
    let (mut alike, mut steps) = (0f64, 0u32);
    loop {
        sums[r].0 += c as f64;
        sums[r].1 += 1;
        alike += f64::from(1.0 - distance(r, c));
        steps += 1;
        if r == 0 && c == 0 {
            break;
        }
        match came[r * columns + c] {
            0 => (r, c) = (r - 1, c - 1),
            1 => r -= 1,
            _ => c -= 1,
        }
    }
    let heard_at: Vec<f64> = sums.iter().map(|(sum, n)| sum / f64::from(*n) * HOP).collect();
    let mut bar_starts: Vec<f64> = (0..=played_bars)
        .map(|bar| heard_at[((bar as f64 * bar_seconds / HOP) as usize).min(rows - 1)])
        .collect();
    for i in 1..bar_starts.len() {
        bar_starts[i] = bar_starts[i].max(bar_starts[i - 1]);
    }
    Some(Alignment { bar_starts, likeness: alike / f64::from(steps) })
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
    fn follows_a_performance_that_drifts() {
        let key = Key { tonic: "A".into(), mode: Mode::Minor };
        let tune = sketch(&Brief { style: Default::default(), contrast: 0.5, instrument: None, dance: Dance::Air, key, busy: 0.4, seed: 5 });
        let guitar = instrument::find("classical-guitar").unwrap();
        let (tune, _) = crate::arrange::fit(&tune, guitar);
        let pitches: Vec<i32> = tune.melody.iter().map(|n| n.pitch).collect();
        let places = finger(&pitches, guitar, Hand::Free).unwrap();
        // Played 4% fast, after the one bar of lead-in every stem has.
        let sound = render(&tune, guitar, &places, &[], Stem::Melody, 1.04);
        let bar = 4.0 * 60.0 / tune.tempo / 1.04;
        let sound = &sound[(bar * RATE as f64) as usize..];

        let found = align(&tune, sound, RATE as u32).unwrap();
        for (i, start) in found.bar_starts.iter().enumerate() {
            let wanted = i as f64 * bar;
            assert!((start - wanted).abs() < 0.45, "bar {i} found at {start:.2}, is at {wanted:.2}");
        }
        assert!(found.likeness > 0.6, "{}", found.likeness);
    }
}
