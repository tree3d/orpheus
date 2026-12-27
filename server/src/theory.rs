//! Keys, note names and chord symbols.
//!
//! Names live on the line of fifths (... Bb F C G D A E B F# ...), where C is 0. That one number says both
//! the letter and the accidental, and makes "how would this key spell that note" a matter of distance.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Major,
    Minor,
    Dorian,
    Mixolydian,
}

impl Mode {
    /// The word for YuE2, which only knows two kinds.
    pub fn in_words(self) -> &'static str {
        match self {
            Mode::Major | Mode::Mixolydian => "major key",
            Mode::Minor | Mode::Dorian => "minor key",
        }
    }

    /// Semitones of the seven scale steps above the tonic.
    pub fn steps(self) -> [i32; 7] {
        match self {
            Mode::Major => [0, 2, 4, 5, 7, 9, 11],
            Mode::Minor => [0, 2, 3, 5, 7, 8, 10],
            Mode::Dorian => [0, 2, 3, 5, 7, 9, 10],
            Mode::Mixolydian => [0, 2, 4, 5, 7, 9, 10],
        }
    }

    /// How far the key signature sits from the major key on the same tonic.
    fn signature_offset(self) -> i32 {
        match self {
            Mode::Major => 0,
            Mode::Mixolydian => -1,
            Mode::Dorian => -2,
            Mode::Minor => -3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    pub tonic: String,
    pub mode: Mode,
}

/// A written note name: letter, accidental and octave.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Spelled {
    pub letter: char,
    pub alter: i32,
    pub octave: i32,
}

pub fn fifth_of_name(name: &str) -> Option<i32> {
    let mut chars = name.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    let base = "FCGDAEB".find(letter)? as i32 - 1;
    let alter: i32 = chars.map(|c| match c {
        '#' => Some(1),
        'b' => Some(-1),
        _ => None,
    }).sum::<Option<i32>>()?;
    (alter.abs() <= 2).then_some(base + 7 * alter)
}

pub fn pitch_class_of_fifth(fifth: i32) -> i32 {
    (fifth * 7).rem_euclid(12)
}

fn letter_and_alter(fifth: i32) -> (char, i32) {
    let letter = b"FCGDAEB"[(fifth + 1).rem_euclid(7) as usize] as char;
    (letter, (fifth + 1).div_euclid(7))
}

pub fn name_of_fifth(fifth: i32) -> String {
    let (letter, alter) = letter_and_alter(fifth);
    let accidental = if alter < 0 { "b" } else { "#" };
    format!("{letter}{}", accidental.repeat(alter.unsigned_abs() as usize))
}

impl Key {
    pub fn is_valid(&self) -> bool {
        fifth_of_name(&self.tonic).is_some() && self.signature().abs() <= 7
    }

    fn tonic_fifth(&self) -> i32 {
        fifth_of_name(&self.tonic).unwrap_or(0)
    }

    pub fn tonic_pitch_class(&self) -> i32 {
        pitch_class_of_fifth(self.tonic_fifth())
    }

    /// Sharps in the key signature; negative means flats.
    pub fn signature(&self) -> i32 {
        self.tonic_fifth() + self.mode.signature_offset()
    }

    /// The twelve names this key prefers run from its flat third to its sharp fifth.
    pub fn fifth_for_pitch_class(&self, pitch_class: i32) -> i32 {
        let lowest = self.signature() - 3;
        (lowest..lowest + 12)
            .find(|f| pitch_class_of_fifth(*f) == pitch_class.rem_euclid(12))
            .expect("twelve neighbouring fifths cover every pitch class")
    }

    pub fn spell(&self, pitch: i32) -> Spelled {
        let (letter, alter) = letter_and_alter(self.fifth_for_pitch_class(pitch));
        // Take the accidental off first: B sharp belongs to the octave below the C it sounds like.
        Spelled { letter, alter, octave: (pitch - alter).div_euclid(12) - 1 }
    }

    pub fn transposed(&self, semitones: i32) -> Key {
        let target = (self.tonic_pitch_class() + semitones).rem_euclid(12);
        let tonic = (-8..=10)
            .filter(|f| pitch_class_of_fifth(*f) == target)
            .min_by_key(|f| (f + self.mode.signature_offset()).abs())
            .expect("every pitch class has a name");
        Key { tonic: name_of_fifth(tonic), mode: self.mode }
    }

    /// The scale note `step` steps above the tonic that sits nearest `middle`'s octave base.
    pub fn pitch_at_step(&self, base: i32, step: i32) -> i32 {
        base + 12 * step.div_euclid(7) + self.mode.steps()[step.rem_euclid(7) as usize]
    }

    /// The plain triad on a scale degree (0 = tonic), as a chord symbol.
    pub fn triad(&self, degree: i32) -> String {
        let tone = |i: i32| self.pitch_at_step(0, degree + i);
        let (third, fifth) = (tone(2) - tone(0), tone(4) - tone(0));
        let quality = match (third, fifth) {
            (3, 6) => "dim",
            (3, _) => "m",
            _ => "",
        };
        let root = self.tonic_pitch_class() + tone(0);
        format!("{}{quality}", name_of_fifth(self.fifth_for_pitch_class(root)))
    }
}

/// A parsed chord symbol.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chord {
    pub root_fifth: i32,
    pub suffix: String,
    /// Semitones above the root, root first.
    pub intervals: Vec<i32>,
    pub bass_fifth: Option<i32>,
}

impl Chord {
    pub fn parse(symbol: &str) -> Option<Chord> {
        let (body, bass) = match symbol.split_once('/') {
            Some((body, bass)) => (body, Some(fifth_of_name(bass)?)),
            None => (symbol, None),
        };
        let accidentals = body.chars().skip(1).take_while(|c| matches!(c, '#' | 'b')).count();
        let (name, suffix) = body.split_at_checked(1 + accidentals)?;
        if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return None;
        }
        let intervals: &[i32] = match suffix {
            "" | "maj" | "M" => &[0, 4, 7],
            "m" | "min" | "-" => &[0, 3, 7],
            "7" | "9" | "13" => &[0, 4, 7, 10],
            "maj7" | "M7" | "maj9" => &[0, 4, 7, 11],
            "m7" | "min7" | "-7" | "m9" => &[0, 3, 7, 10],
            "6" => &[0, 4, 7, 9],
            "m6" => &[0, 3, 7, 9],
            "add9" => &[0, 4, 7, 2],
            "sus2" => &[0, 2, 7],
            "sus4" | "sus" | "7sus4" => &[0, 5, 7],
            "dim" | "o" => &[0, 3, 6],
            "dim7" | "o7" => &[0, 3, 6, 9],
            "m7b5" => &[0, 3, 6, 10],
            "aug" | "+" => &[0, 4, 8],
            "5" => &[0, 7],
            _ if suffix.starts_with('m') && !suffix.starts_with("maj") => &[0, 3, 7],
            _ => &[0, 4, 7],
        };
        Some(Chord { root_fifth: fifth_of_name(name)?, suffix: suffix.into(), intervals: intervals.into(), bass_fifth: bass })
    }

    pub fn root(&self) -> i32 {
        pitch_class_of_fifth(self.root_fifth)
    }

    pub fn pitch_classes(&self) -> Vec<i32> {
        self.intervals.iter().map(|i| (self.root() + i) % 12).collect()
    }

    /// The symbol moved by some semitones and spelled the way `key` would.
    pub fn transposed(&self, semitones: i32, key: &Key) -> String {
        let name = |fifth| name_of_fifth(key.fifth_for_pitch_class(pitch_class_of_fifth(fifth) + semitones));
        let bass = self.bass_fifth.map(|b| format!("/{}", name(b))).unwrap_or_default();
        format!("{}{}{bass}", name(self.root_fifth), self.suffix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(tonic: &str, mode: Mode) -> Key {
        Key { tonic: tonic.into(), mode }
    }

    fn spelled(k: &Key, pitch: i32) -> String {
        let s = k.spell(pitch);
        format!("{}{}{}", s.letter, if s.alter < 0 { "b".repeat(-s.alter as usize) } else { "#".repeat(s.alter as usize) }, s.octave)
    }

    #[test]
    fn signatures() {
        assert_eq!(key("A", Mode::Minor).signature(), 0);
        assert_eq!(key("E", Mode::Dorian).signature(), 2);
        assert_eq!(key("D", Mode::Mixolydian).signature(), 1);
        assert_eq!(key("Eb", Mode::Major).signature(), -3);
    }

    #[test]
    fn spells_the_way_the_key_would() {
        assert_eq!(spelled(&key("A", Mode::Minor), 68), "G#4");
        assert_eq!(spelled(&key("D", Mode::Minor), 70), "Bb4");
        assert_eq!(spelled(&key("G", Mode::Major), 61), "C#4");
        assert_eq!(spelled(&key("C#", Mode::Major), 60), "B#3");
        assert_eq!(spelled(&key("C", Mode::Major), 60), "C4");
    }

    #[test]
    fn triads_follow_the_mode() {
        let k = key("A", Mode::Minor);
        assert_eq!((0..7).map(|d| k.triad(d)).collect::<Vec<_>>(), ["Am", "Bdim", "C", "Dm", "Em", "F", "G"]);
        assert_eq!(key("E", Mode::Dorian).triad(3), "A");
    }

    #[test]
    fn chords_transpose_with_their_key() {
        let to = key("A", Mode::Minor).transposed(5);
        assert_eq!(to.tonic, "D");
        assert_eq!(Chord::parse("F").unwrap().transposed(5, &to), "Bb");
        assert_eq!(Chord::parse("Am7/G").unwrap().transposed(5, &to), "Dm7/C");
        assert!(Chord::parse("nonsense").is_none());
    }
}
