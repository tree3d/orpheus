//! Practice audio. Every part of a tune is its own recording on one shared clock, so they line up exactly and
//! any of them can be muted. A different tempo is simply another render.

use serde::Deserialize;

use crate::{
    fingering::Fingered,
    fuller::{self, Under},
    instrument::{self, Instrument},
    sketch::Rng,
    synth::{self, Pluck, RATE, frequency},
    theory::Chord,
    time::{Q, q, to_f64, whole},
    tune::Tune,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stem {
    Melody,
    Harmony,
    Backing,
    Click,
}

/// Seconds of ringing after the last bar.
const TAIL: f64 = 1.5;

/// One stem. Every stem opens with one bar of lead-in, which only the click fills.
pub fn render(tune: &Tune, instrument: &Instrument, places: &[Fingered], under: &[Under], stem: Stem, pace: f64) -> Vec<f32> {
    let per_quarter = 60.0 / (tune.tempo * pace);
    let played = tune.unfold();
    let bar = tune.bar_length();
    let length = bar * whole(played.bars.len() as i64 + 1);
    let mut out = vec![0f32; ((to_f64(length) * per_quarter + TAIL) * RATE as f64) as usize];
    let seconds = |at: Q| to_f64(at + bar) * per_quarter;
    let mut rng = Rng::new(7);
    let accent = |at: Q| {
        let in_bar = at - crate::time::floor_to(at, bar);
        if in_bar == whole(0) {
            1.0
        } else if (in_bar / tune.beat()).is_integer() {
            0.88
        } else {
            0.72
        }
    };

    // A whisper is about a fifth as strong as full force. A tune without marks is played evenly.
    let loud = |at: Q| tune.loudness(played.written(at, bar)).map_or(1.0, |level| 0.19 * 5.2f64.powf(level)) as f32;
    let hush_after = |at: Q| {
        let on_paper = played.written(at, bar);
        tune.hush_after(on_paper).map(|quiet| at + quiet - on_paper)
    };

    match stem {
        Stem::Melody => {
            let low = fuller::unfold(under, tune);
            for (_, _, n) in &low {
                let note = Pluck {
                    // A pick or a thumb comes from the low strings and gets to the melody last.
                    start: (seconds(n.at) - 0.012).max(0.0),
                    seconds: to_f64(n.dur) * per_quarter,
                    frequency: frequency(n.pitch),
                    strength: accent(n.at) * 0.62 * loud(n.at),
                };
                synth::pluck(&mut out, &instrument.voice, &note, &mut rng);
            }
            for (i, (index, n)) in played.melody.iter().enumerate() {
                let place = places[*index];
                let needed = low.iter().find(|(_, p, u)| u.at > n.at && p.string == place.string).map_or(length, |(_, _, u)| u.at);
                // An open string rings until it is needed again. A pressed one stops when the finger lifts.
                let until = if place.fret == 0 {
                    let again = played.melody[i + 1..].iter().find(|(j, _)| places[*j].string == place.string);
                    again.map_or(length, |(_, later)| later.at).min(n.end() + 2).min(needed)
                } else {
                    n.end().min(needed)
                };
                // Where even the chords stop, the hand silences the strings.
                let until = hush_after(n.at).map_or(until, |quiet| until.min(quiet.max(n.end())));
                let note = Pluck {
                    start: seconds(n.at),
                    seconds: to_f64(until - n.at) * per_quarter,
                    frequency: frequency(n.pitch),
                    strength: accent(n.at) * loud(n.at),
                };
                synth::pluck(&mut out, &instrument.voice, &note, &mut rng);
            }
            synth::body(&mut out, &instrument.voice);
            synth::level_to(&mut out, 0.8);
        }
        Stem::Harmony => {
            for n in &played.harmony {
                let note = Pluck {
                    start: seconds(n.at),
                    seconds: to_f64(n.dur) * per_quarter,
                    frequency: frequency(n.pitch),
                    strength: accent(n.at) * 0.8 * loud(n.at),
                };
                synth::pluck(&mut out, &instrument.voice, &note, &mut rng);
            }
            synth::body(&mut out, &instrument.voice);
            synth::level_to(&mut out, 0.55);
        }
        Stem::Backing => {
            let guitar = instrument::find("classical-guitar").expect("the guitar is built in");
            for strum in accompaniment(tune, &played, per_quarter) {
                let note = Pluck {
                    start: seconds(strum.at) + strum.delay,
                    seconds: to_f64(strum.dur) * per_quarter,
                    frequency: frequency(strum.pitch),
                    strength: strum.strength * loud(strum.at),
                };
                synth::pluck(&mut out, &guitar.voice, &note, &mut rng);
            }
            synth::body(&mut out, &guitar.voice);
            synth::level_to(&mut out, 0.55);
        }
        Stem::Click => {
            let mut at = whole(0);
            while at < length {
                let strong = (at / bar).is_integer();
                synth::tap(&mut out, to_f64(at) * per_quarter, strong);
                at += tune.beat();
            }
        }
    }
    out
}

struct Strum {
    at: Q,
    dur: Q,
    pitch: i32,
    strength: f32,
    /// Seconds after `at`: a hand crosses the strings one by one.
    delay: f64,
}

/// A plain guitar part from the chords: broken chords when slow, bass and strum when quick.
fn accompaniment(tune: &Tune, played: &crate::tune::Unfolded, per_quarter: f64) -> Vec<Strum> {
    let guitar = instrument::find("classical-guitar").expect("the guitar is built in");
    let beat = tune.beat();
    let slow = to_f64(beat) * per_quarter > 0.75;
    let mut out = Vec::new();
    for chord in &played.chords {
        let Some(shape) = Chord::parse(&chord.symbol).and_then(|c| guitar.chord_shape(&c)) else { continue };
        // Low string first.
        let notes: Vec<i32> = guitar.strings.iter().zip(&shape).filter_map(|(open, fret)| Some(open + (*fret)?)).rev().collect();
        let (bass, upper) = (notes[0], &notes[1..]);
        let mut add = |at: Q, dur: Q, pitch: i32, strength: f32, delay: f64| {
            let dur = dur.min(chord.end() - at);
            if at >= chord.at && dur > whole(0) {
                out.push(Strum { at, dur, pitch, strength, delay });
            }
        };
        let mut at = crate::time::floor_to(chord.at, beat);
        while at < chord.end() {
            let number = ((at - crate::time::floor_to(at, tune.bar_length())) / beat).to_integer();
            // Whatever the pattern, a new chord says its bass note at once.
            let on_bass = at <= chord.at || if tune.metre.0 == 3 && !tune.is_compound() { number == 0 } else { number % 2 == 0 };
            if slow {
                let step = q(1, 2);
                let steps = (beat / step).to_integer().max(1);
                for i in 0..steps {
                    let when = at + step * whole(i);
                    if i == 0 && on_bass {
                        add(when, beat * 2, bass, 0.8, 0.0);
                    } else {
                        let turn = [1, 2, 3, 2, 1, 2][((number * steps + i) % 6) as usize];
                        add(when, beat, upper[turn.min(upper.len() - 1)], 0.42, 0.0);
                    }
                }
            } else {
                let strum_at = if tune.is_compound() { at + 1 } else { at };
                if on_bass || tune.is_compound() {
                    add(at, beat, if on_bass { bass } else { upper[0] }, 0.75, 0.0);
                }
                if !on_bass || tune.is_compound() {
                    let dur = at + beat - strum_at;
                    for (i, pitch) in upper.iter().rev().take(3).rev().enumerate() {
                        add(strum_at, dur, *pitch, 0.36, 0.011 * i as f64);
                    }
                }
            }
            at += beat;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fingering::{Hand, finger},
        tune::tests::small_jig,
    };

    #[test]
    fn stems_share_one_clock_and_never_clip() {
        let tune = small_jig();
        let instrument = instrument::find("octave-mandolin").unwrap();
        let pitches: Vec<i32> = tune.melody.iter().map(|n| n.pitch).collect();
        let places = finger(&pitches, instrument, Hand::Free).unwrap();
        for pace in [0.6, 1.0] {
            let stems = [Stem::Melody, Stem::Harmony, Stem::Backing, Stem::Click].map(|s| render(&tune, instrument, &places, &[], s, pace));
            assert!(stems.iter().all(|s| s.len() == stems[0].len() && s.iter().all(|x| x.is_finite() && x.abs() < 1.0)));
            // One bar of lead-in: silent in the melody, counted in the click.
            let bar = (3.0 * 60.0 / (96.0 * pace) * RATE as f64) as usize;
            assert!(stems[0][..bar - 10].iter().all(|x| *x == 0.0));
            assert!(stems[0][bar..bar + 4000].iter().any(|x| x.abs() > 0.1));
            assert!(stems[2][bar..bar + 4000].iter().any(|x| x.abs() > 0.05));
            assert!(stems[3][..4000].iter().any(|x| x.abs() > 0.3));
        }
    }
}
