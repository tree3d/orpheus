//! Changes to a whole tune. Each takes a tune and gives back a new one, so the workshop can always undo.

use serde::Deserialize;

use crate::{
    fingering::{Hand, awkwardness, finger_tune},
    instrument::Instrument,
    theory::Chord,
    time::{Q, floor_to, q, whole},
    tune::{ChordAt, Dynamic, Note, Tune},
};

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Change {
    Transpose { semitones: i32 },
    /// Keep only what falls on the stronger half of each beat.
    Simplify,
    /// Add turns and passing notes to the longer notes.
    Ornament,
    /// Write a second voice under the melody.
    Harmonise,
    /// Swap straight 4/4 for a lilting 6/8, or back.
    Lilt,
}

pub fn apply(tune: &Tune, change: &Change) -> Result<Tune, String> {
    match change {
        Change::Transpose { semitones } => {
            if semitones.abs() > 24 {
                return Err("That's more than two octaves away.".into());
            }
            Ok(transpose(tune, *semitones))
        }
        Change::Simplify => Ok(simplify(tune)),
        Change::Ornament => Ok(ornament(tune)),
        Change::Harmonise => Ok(harmonise(tune)),
        Change::Lilt => lilt(tune),
    }
}

pub fn transpose(tune: &Tune, semitones: i32) -> Tune {
    let key = tune.key.transposed(semitones);
    let shift = |notes: &[Note]| notes.iter().map(|n| Note { pitch: n.pitch + semitones, ..*n }).collect();
    let chords = tune.chords.iter().map(|c| {
        let symbol = Chord::parse(&c.symbol).map_or(c.symbol.clone(), |chord| chord.transposed(semitones, &key));
        ChordAt { symbol, ..*c }
    });
    Tune { melody: shift(&tune.melody), harmony: shift(&tune.harmony), chords: chords.collect(), key, ..tune.clone() }
}

/// How a tune was moved so that an instrument can play it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Fit {
    pub semitones: i32,
    /// Notes moved by an octave on their own because no single shift fits them all.
    pub folded: usize,
}

/// How much easier a tune has to become to be moved one semitone further from where it was written.
const FARTHER: f64 = 0.02;

/// Moves a tune onto an instrument: whole octaves if that works, then any shift, then note by note. Of several that
/// work, it takes the one that lies best under the hand. Just fitting is not enough: high up, a tune ends up on one
/// string.
pub fn fit(tune: &Tune, instrument: &Instrument) -> (Tune, Fit) {
    let (low, high) = (instrument.lowest(), instrument.highest());
    let bounds = tune.melody.iter().map(|n| n.pitch).fold(None, |range: Option<(i32, i32)>, p| {
        Some(range.map_or((p, p), |(a, b)| (a.min(p), b.max(p))))
    });
    let Some((lowest, highest)) = bounds else { return (tune.clone(), Fit::default()) };
    let fits = |s: &i32| lowest + s >= low && highest + s <= high;
    let trouble = |semitones: &i32| {
        let played = finger_tune(&transpose(tune, *semitones), instrument, Hand::Free).map_or(f64::MAX, |places| awkwardness(&places));
        played + FARTHER * f64::from(semitones.abs())
    };
    let easiest = |shifts: Vec<i32>| {
        // Working out the fingering takes a moment, so not where there is nothing to choose.
        if shifts.len() < 2 {
            return shifts.first().copied();
        }
        shifts.into_iter().map(|s| (trouble(&s), s)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, s)| s)
    };
    let octaves = (-3..=3).map(|o| o * 12).filter(fits).collect();
    if let Some(semitones) = easiest(octaves).or_else(|| easiest((-11..=11).filter(fits).collect())).or_else(|| (-36..=36).filter(fits).min_by_key(|s| s.abs())) {
        return (transpose(tune, semitones), Fit { semitones, folded: 0 });
    }
    let mut folded = 0;
    let mut fitted = tune.clone();
    for n in &mut fitted.melody {
        let original = n.pitch;
        while n.pitch < low {
            n.pitch += 12;
        }
        while n.pitch > high {
            n.pitch -= 12;
        }
        folded += usize::from(n.pitch != original);
    }
    (fitted, Fit { semitones: 0, folded })
}

fn simplify(tune: &Tune) -> Tune {
    // In a jig the light notes are the 2nd and 3rd eighths; in simple time, anything off the half beat.
    let strong = |n: &Note| {
        let in_beat = n.at - floor_to(n.at, tune.beat());
        in_beat == whole(0) || (!tune.is_compound() && in_beat == q(1, 2) && n.dur > q(1, 2)) || (tune.is_compound() && in_beat == whole(1) && n.dur >= whole(1))
    };
    let mut melody: Vec<Note> = Vec::new();
    for n in &tune.melody {
        match melody.last_mut() {
            Some(held) if !strong(n) && held.end() == n.at && tune.bar_of(held.at) == tune.bar_of(n.at) => held.dur += n.dur,
            _ => melody.push(*n),
        }
    }
    Tune { melody, ..tune.clone() }
}

/// The scale note above or below a pitch.
fn neighbour(tune: &Tune, pitch: i32, up: bool) -> i32 {
    let scale: Vec<i32> = tune.key.mode.steps().iter().map(|s| (s + tune.key.tonic_pitch_class()) % 12).collect();
    let direction = if up { 1 } else { -1 };
    (1..=3).map(|d| pitch + d * direction).find(|p| scale.contains(&p.rem_euclid(12))).unwrap_or(pitch + 2 * direction)
}

fn ornament(tune: &Tune) -> Tune {
    let mut melody = Vec::with_capacity(tune.melody.len() * 2);
    for (i, n) in tune.melody.iter().enumerate() {
        let next = tune.melody.get(i + 1);
        let on_beat = n.at == floor_to(n.at, tune.beat());
        let mut push = |parts: &[(Q, i32)]| {
            let mut at = n.at;
            for &(dur, pitch) in parts {
                melody.push(Note { at, dur, pitch });
                at += dur;
            }
        };
        let (above, below) = (neighbour(tune, n.pitch, true), neighbour(tune, n.pitch, false));
        if on_beat && tune.is_compound() && n.dur == q(3, 2) {
            push(&[(q(1, 2), n.pitch), (q(1, 2), above), (q(1, 2), n.pitch)]);
        } else if on_beat && !tune.is_compound() && n.dur == whole(1) {
            // A turn squeezed into the first half of the beat.
            let third = q(1, 6);
            push(&[(third, n.pitch), (third, above), (third, n.pitch), (q(1, 2), below.max(tune.melody.iter().map(|m| m.pitch).min().unwrap_or(below)))]);
        } else if let Some(next) = next
            && n.dur >= whole(1)
            && next.at == n.end()
            && matches!((next.pitch - n.pitch).abs(), 3 | 4)
        {
            push(&[(n.dur - q(1, 2), n.pitch), (q(1, 2), neighbour(tune, n.pitch, next.pitch > n.pitch))]);
        } else {
            push(&[(n.dur, n.pitch)]);
        }
    }
    Tune { melody, ..tune.clone() }
}

fn harmonise(tune: &Tune) -> Tune {
    let chord_at = |at: Q| {
        let found = tune.chords.iter().find(|c| c.at <= at && at < c.end())?;
        Some(Chord::parse(&found.symbol)?.pitch_classes())
    };
    let mut harmony: Vec<Note> = Vec::new();
    for n in &tune.melody {
        let third_below = neighbour(tune, neighbour(tune, n.pitch, false), false);
        let on_beat = n.at == floor_to(n.at, tune.beat());
        // On the beat, settle on the nearest chord note at least a minor third below.
        let pitch = match chord_at(n.at) {
            Some(tones) if on_beat => (n.pitch - 9..=n.pitch - 3).rev().find(|p| tones.contains(&p.rem_euclid(12))).unwrap_or(third_below),
            _ => third_below,
        };
        match harmony.last_mut() {
            Some(held) if held.pitch == pitch && held.end() == n.at && !on_beat => held.dur += n.dur,
            _ => harmony.push(Note { pitch, ..*n }),
        }
    }
    Tune { harmony, ..tune.clone() }
}

/// Bends time inside each beat: a straight pair of eighths becomes a long and a short, or the reverse.
fn lilt(tune: &Tune) -> Result<Tune, String> {
    let (beat_from, beat_to, turn_from, turn_to, metre) = match tune.metre {
        (4, 4) => (whole(1), q(3, 2), q(1, 2), whole(1), (12, 8)),
        (2, 4) => (whole(1), q(3, 2), q(1, 2), whole(1), (6, 8)),
        (6, 8) => (q(3, 2), whole(1), whole(1), q(1, 2), (2, 4)),
        (12, 8) => (q(3, 2), whole(1), whole(1), q(1, 2), (4, 4)),
        _ => return Err("Only 2/4, 4/4, 6/8 and 12/8 tunes can swap between straight and lilting.".into()),
    };
    let straightening = beat_to < beat_from;
    let bend = |t: Q| {
        let beats = (t / beat_from).floor();
        let inside = t - beats * beat_from;
        let bent = if straightening {
            // Three even eighths stay three even notes, as a triplet.
            inside * beat_to / beat_from
        } else if inside < turn_from {
            inside * turn_to / turn_from
        } else {
            turn_to + (inside - turn_from) * (beat_to - turn_to) / (beat_from - turn_from)
        };
        beats * beat_to + bent
    };
    let notes = |v: &[Note]| v.iter().map(|n| Note { at: bend(n.at), dur: bend(n.end()) - bend(n.at), ..*n }).collect();
    let chords = tune.chords.iter().map(|c| ChordAt { at: bend(c.at), dur: bend(c.end()) - bend(c.at), symbol: c.symbol.clone() });
    let bent = Tune {
        metre,
        tempo: (tune.tempo * crate::time::to_f64(beat_to / beat_from)).round(),
        melody: notes(&tune.melody),
        harmony: notes(&tune.harmony),
        chords: chords.collect(),
        dynamics: tune.dynamics.iter().map(|d| Dynamic { at: bend(d.at), ..*d }).collect(),
        ..tune.clone()
    };
    bent.validate().map_err(|_| "This tune's rhythm is too fine to bend that way.".to_string())?;
    Ok(bent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{instrument, tune::tests::small_jig};

    #[test]
    fn every_change_gives_a_valid_tune() {
        for change in [Change::Transpose { semitones: 5 }, Change::Simplify, Change::Ornament, Change::Harmonise, Change::Lilt] {
            let changed = apply(&small_jig(), &change).unwrap();
            changed.validate().unwrap_or_else(|e| panic!("{change:?}: {e}"));
        }
    }

    #[test]
    fn transposing_moves_notes_chords_and_key_together() {
        let up = transpose(&small_jig(), 2);
        assert_eq!((up.key.tonic.as_str(), up.chords[0].symbol.as_str(), up.melody[0].pitch), ("B", "Bm", 59));
        assert_eq!(transpose(&up, -2), small_jig());
    }

    #[test]
    fn a_straight_pair_becomes_long_short_and_keeps_its_bars() {
        let mut tune = small_jig();
        tune.metre = (4, 4);
        tune.sections[0].bars = 3;
        tune.melody = vec![Note { at: whole(0), dur: q(1, 2), pitch: 60 }, Note { at: q(1, 2), dur: q(1, 2), pitch: 62 }];
        let bent = lilt(&tune).unwrap();
        assert_eq!((bent.melody[0].dur, bent.melody[1].dur), (whole(1), q(1, 2)));
        assert_eq!((bent.metre, bent.bar_count()), ((12, 8), 3));
    }

    #[test]
    fn puts_a_high_tune_where_it_can_be_played() {
        // It fits an octave mandolin as written, but only on the top string, up to the twelfth fret.
        let mut tune = small_jig();
        for (n, pitch) in tune.melody.iter_mut().zip([64, 69, 72, 76, 74, 72, 71, 69, 67, 69, 72, 69]) {
            n.pitch = pitch;
        }
        let mandolin = instrument::find("octave-mandolin").unwrap();
        assert_eq!(fit(&tune, mandolin).1.semitones, -12);
        // One that already lies well stays where it is.
        assert_eq!(fit(&small_jig(), mandolin).1.semitones, 0);
    }

    #[test]
    fn fits_every_instrument() {
        let mut wide = small_jig();
        wide.melody[0].pitch = 30;
        wide.melody[1].pitch = 100;
        for instrument in instrument::all() {
            for tune in [small_jig(), wide.clone()] {
                let (fitted, _) = fit(&tune, instrument);
                assert!(fitted.melody.iter().all(|n| (instrument.lowest()..=instrument.highest()).contains(&n.pitch)));
            }
        }
    }
}
