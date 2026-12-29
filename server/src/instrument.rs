//! Instrument profiles (one JSON file each) and the chord shapes worked out from their tunings.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::{
    error::{AppError, Result},
    theory::Chord,
};

#[derive(Debug, Serialize, Deserialize)]
pub struct Instrument {
    pub id: String,
    pub name: String,
    /// Open strings as sounding MIDI pitches, string 1 first.
    pub strings: Vec<i32>,
    pub string_names: Vec<String>,
    pub max_fret: i32,
    /// Which frets each finger gets to: the finger, how many frets above the hand's position, and the strain, where 0 is
    /// natural and 1 is a stretch to avoid.
    pub reach: Vec<(u8, i32, f64)>,
    /// The highest place of the hand that still counts as first position.
    pub first_position: i32,
    /// Played with a pick, which can't leave out a string between two others. Fingers can.
    pub pick: bool,
    /// Guitars are written an octave above where they sound.
    pub written_octaves_up: i32,
    pub voice: Voice,
    /// For YuE2: how the sound is *produced*. Naming other instruments here makes them turn up.
    pub sounds_like: String,
}

/// Settings of the plucked-string synth.
#[derive(Debug, Serialize, Deserialize)]
pub struct Voice {
    /// Seconds a middle string takes to fall by 60 dB.
    pub ring: f64,
    /// 0 keeps high overtones, 0.5 loses them fastest.
    pub damping: f64,
    pub brightness: f64,
    /// Where the string is plucked, as a fraction of its length.
    pub pick_position: f64,
    pub double_course: bool,
    /// Resonances of the body: frequency, width, gain in dB.
    pub body: Vec<(f64, f64, f64)>,
}

static ALL: LazyLock<Vec<Instrument>> = LazyLock::new(|| {
    [
        include_str!("../instruments/octave-mandolin.json"),
        include_str!("../instruments/classical-guitar.json"),
        include_str!("../instruments/mandolin.json"),
        include_str!("../instruments/ukulele.json"),
    ]
    .iter()
    .map(|text| serde_json::from_str(text).expect("built-in instrument files are valid"))
    .collect()
});

pub fn all() -> &'static [Instrument] {
    &ALL
}

pub fn find(id: &str) -> Result<&'static Instrument> {
    ALL.iter().find(|i| i.id == id).ok_or_else(|| AppError::not_found("instrument"))
}

impl Instrument {
    pub fn lowest(&self) -> i32 {
        *self.strings.iter().min().expect("instruments have strings")
    }

    pub fn highest(&self) -> i32 {
        *self.strings.iter().max().expect("instruments have strings") + self.max_fret
    }

    /// The easiest way to hold a chord: a fret for each string, string 1 first, `None` for a string left out.
    pub fn chord_shape(&self, chord: &Chord) -> Option<Vec<Option<i32>>> {
        let tones = chord.pitch_classes();
        let bass = chord.bass_fifth.map_or(chord.root(), crate::theory::pitch_class_of_fifth);
        let mut best: Option<(i32, Vec<Option<i32>>)> = None;
        for lowest_fret in 1..=7 {
            let choices: Vec<Vec<Option<i32>>> = self
                .strings
                .iter()
                .map(|open| {
                    let fretted = lowest_fret..=lowest_fret + 3;
                    let frets = std::iter::once(0).chain(fretted).filter(|f| tones.contains(&((open + f) % 12)));
                    frets.map(Some).chain([None]).collect()
                })
                .collect();
            let mut shape = vec![None; self.strings.len()];
            self.try_shapes(&choices, 0, &mut shape, &mut |shape| {
                if let Some(cost) = self.shape_cost(shape, &tones, bass, lowest_fret)
                    && best.as_ref().is_none_or(|(b, _)| cost < *b)
                {
                    best = Some((cost, shape.to_vec()));
                }
            });
        }
        best.map(|(_, shape)| shape)
    }

    fn try_shapes(
        &self,
        choices: &[Vec<Option<i32>>],
        string: usize,
        shape: &mut Vec<Option<i32>>,
        visit: &mut impl FnMut(&[Option<i32>]),
    ) {
        if string == choices.len() {
            return visit(shape);
        }
        for &fret in &choices[string] {
            shape[string] = fret;
            self.try_shapes(choices, string + 1, shape, visit);
        }
    }

    fn shape_cost(&self, shape: &[Option<i32>], tones: &[i32], bass: i32, lowest_fret: i32) -> Option<i32> {
        let sounded: Vec<(usize, i32)> = shape.iter().enumerate().filter_map(|(s, f)| Some((s, (*f)?))).collect();
        // Only the lowest strings may be left out, so a strum never has to skip one in the middle.
        let left_out = shape.len() - sounded.len();
        if sounded.len() < 3 || sounded.iter().enumerate().any(|(i, (s, _))| i != *s) {
            return None;
        }
        let classes: Vec<i32> = sounded.iter().map(|(s, f)| (self.strings[*s] + f) % 12).collect();
        let missing = tones.iter().filter(|t| !classes.contains(t)).count();
        if missing > usize::from(tones.len() > 3) {
            return None;
        }

        let pressed: Vec<i32> = sounded.iter().map(|(_, f)| *f).filter(|f| *f > 0).collect();
        let at_lowest = pressed.iter().filter(|f| **f == lowest_fret).count();
        let barre = at_lowest > 1 && pressed.len() == sounded.len();
        let fingers = if barre { pressed.len() - at_lowest + 1 } else { pressed.len() };
        if fingers > 4 {
            return None;
        }
        let stretch = pressed.iter().max().unwrap_or(&0) - pressed.iter().min().unwrap_or(&0);
        // With only four strings every one counts, and which is lowest matters less.
        let (silence, inversion) = if shape.len() > 4 { (5, 7) } else { (12, 3) };
        let lowest_note = sounded.iter().map(|(s, f)| self.strings[*s] + f).min()? % 12;
        Some(
            fingers as i32 * 2
                + pressed.iter().sum::<i32>()
                + stretch * 2
                + left_out as i32 * silence
                + missing as i32 * 8
                + if barre { 5 } else { 0 }
                + if lowest_note == bass { 0 } else { inversion },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(instrument: &str, chord: &str) -> String {
        // Low string first, the way players write shapes.
        let shape = find(instrument).unwrap().chord_shape(&Chord::parse(chord).unwrap()).unwrap();
        shape.iter().rev().map(|f| f.map_or("x".into(), |f| f.to_string())).collect()
    }

    #[test]
    fn finds_the_shapes_players_use() {
        assert_eq!(shape("classical-guitar", "Am"), "x02210");
        assert_eq!(shape("classical-guitar", "C"), "x32010");
        assert_eq!(shape("classical-guitar", "Em"), "022000");
        assert_eq!(shape("classical-guitar", "D"), "xx0232");
        assert_eq!(shape("octave-mandolin", "G"), "0023");
        assert_eq!(shape("octave-mandolin", "D"), "2002");
        assert_eq!(shape("ukulele", "C"), "0003");
    }

    #[test]
    fn every_shape_is_the_chord_it_claims() {
        for instrument in all() {
            for root in ["C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"] {
                for suffix in ["", "m", "7", "m7", "maj7", "dim", "dim7", "sus4"] {
                    let chord = Chord::parse(&format!("{root}{suffix}")).unwrap();
                    let shape = instrument.chord_shape(&chord).unwrap_or_else(|| panic!("{} {root}{suffix}", instrument.id));
                    for (open, fret) in instrument.strings.iter().zip(shape) {
                        assert!(fret.is_none_or(|f| chord.pitch_classes().contains(&((open + f) % 12))));
                    }
                }
            }
        }
    }
}
