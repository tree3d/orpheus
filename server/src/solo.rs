//! The version of a tune YuE2 gets to perform. Given a plain melody, YuE2 hears a song: its long notes call for
//! something that can hold them, so a cello or fiddle comes in, whatever the words ask for. A plucked string can't
//! hold a note, so its players keep picking the chord underneath. Written that way, the tune comes out plucked.
//! The tune itself, and everything exported from it, stays as it was.

use crate::{
    instrument::Instrument,
    theory::Chord,
    time::{Q, floor_to, q, to_f64, whole},
    tune::{Note, Section, Tune},
};

/// Seconds a note lasts before something is picked under it.
const LONG: f64 = 0.55;
/// Seconds of rest after which a player with nobody else around would go on with the chord.
const EMPTY: f64 = 1.5;
/// The slowest picking, in seconds.
const SLOWEST: f64 = 0.5;
/// Which of the chord notes under the melody comes next, nearest first.
const PATTERN: [usize; 4] = [1, 0, 1, 2];

/// The tune in playing order, as one section, because YuE2 takes a new section as the cue for another instrument.
pub fn solo(tune: &Tune, instrument: &Instrument) -> Tune {
    let played = tune.unfold();
    let seconds = |length: Q| to_f64(length) * 60.0 / tune.tempo;
    let step = if seconds(q(1, 2)) > SLOWEST { q(1, 4) } else { q(1, 2) };
    let lowest = instrument.strings.iter().copied().min().unwrap_or(0);
    let tonic = tune.key.tonic_pitch_class();

    // Picks from `at` to `end`, below `top`.
    let pick = |melody: &mut Vec<Note>, mut at: Q, end: Q, top: i32| {
        for turn in PATTERN.iter().cycle() {
            if at >= end {
                break;
            }
            let chord = played.chords.iter().rev().find(|c| c.at <= at).and_then(|c| Chord::parse(&c.symbol));
            // Without chords, the keynote and its fifth suit nearly everything.
            let classes = chord.map_or(vec![tonic, (tonic + 7) % 12], |c| c.pitch_classes().into_iter().take(3).collect());
            let under: Vec<i32> = (lowest.max(top - 19)..=top - 3)
                .rev()
                .filter(|p| classes.contains(&p.rem_euclid(12)))
                .take(3)
                .collect();
            let pitch = under.get(*turn).or(under.first()).copied().unwrap_or(top);
            // Falls in with the beat, wherever the note before it ended.
            let dur = (floor_to(at, step) + step - at).min(end - at);
            melody.push(Note { at, dur, pitch });
            at += dur;
        }
    };

    let mut melody = Vec::new();
    let mut free_from = whole(0);
    let mut last = played.melody.first().map_or(60, |(_, n)| n.pitch);
    let end = tune.bar_length() * whole(played.bars.len() as i64);
    for (_, note) in &played.melody {
        if seconds(note.at - free_from) >= EMPTY {
            pick(&mut melody, free_from, note.at, last);
        }
        (free_from, last) = (note.end(), note.pitch);
        if seconds(note.dur) < LONG || note.dur < step * 2 {
            melody.push(*note);
            continue;
        }
        // The melody note gets a moment to itself before the picking goes on.
        let first = if note.dur >= step * 4 { step * 2 } else { step };
        melody.push(Note { dur: first, ..*note });
        pick(&mut melody, note.at + first, note.end(), note.pitch);
    }
    // The last bars may be empty but for a chord. Leave the final one to ring.
    let ring = end - tune.bar_length();
    if ring > free_from && seconds(ring - free_from) >= EMPTY {
        pick(&mut melody, free_from, ring, last);
    }
    let one = Section { name: "Tune".into(), bars: played.bars.len(), times: 1, endings: 0 };
    Tune { sections: vec![one], melody, harmony: vec![], chords: played.chords, ..tune.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arrange::fit,
        instrument,
        sketch::{Brief, Dance, sketch},
        theory::{Key, Mode},
    };

    #[test]
    fn keeps_the_melody_and_leaves_no_note_to_hold() {
        for instrument in instrument::all() {
            for seed in 0..20 {
                let key = Key { tonic: "A".into(), mode: Mode::Minor };
                let (tune, _) = fit(&sketch(&Brief { style: Default::default(), contrast: 0.5, instrument: None, dance: Dance::Air, key, busy: 0.2, seed }), instrument);
                let solo = solo(&tune, instrument);
                solo.validate().unwrap();
                let played = tune.unfold();
                assert_eq!(solo.bar_count(), played.bars.len());
                for (_, n) in &played.melody {
                    assert!(solo.melody.iter().any(|s| s.at == n.at && s.pitch == n.pitch), "lost a note at {}", n.at);
                }
                let longest = solo.melody.iter().map(|n| n.dur).max().unwrap();
                assert!(to_f64(longest) * 60.0 / tune.tempo < 1.1, "{longest} is still long at {}", tune.tempo);
                let lowest = *instrument.strings.iter().min().unwrap();
                assert!(solo.melody.iter().all(|n| n.pitch >= lowest));
            }
        }
    }

    #[test]
    fn picks_the_chord_that_sounds_at_that_moment() {
        let mut tune = crate::tune::tests::small_jig();
        tune.tempo = 90.0;
        tune.melody = vec![Note { at: whole(0), dur: whole(3), pitch: 69 }];
        tune.chords = vec![
            crate::tune::ChordAt { at: whole(0), dur: q(3, 2), symbol: "Am".into() },
            crate::tune::ChordAt { at: q(3, 2), dur: q(3, 2), symbol: "G".into() },
        ];
        let solo = solo(&tune, instrument::find("octave-mandolin").unwrap());
        let class = |at: Q| solo.melody.iter().find(|n| n.at == at).unwrap().pitch % 12;
        assert_eq!(solo.melody[0].pitch, 69);
        // The three empty bars after the note, which the repeat has twice, and the last one left alone.
        let bars: Vec<usize> = (0..6).filter(|b| solo.melody.iter().any(|n| solo.bar_of(n.at) == *b)).collect();
        assert_eq!(bars, [0, 1, 2, 3, 4]);
        assert!([9, 0, 4].contains(&class(whole(1))));
        assert!([7, 11, 2].contains(&class(q(3, 2))) && [7, 11, 2].contains(&class(q(5, 2))));
    }
}
