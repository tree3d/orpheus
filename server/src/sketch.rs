//! A small composer with no AI in it. It writes dance tunes the way the tradition builds them: two eight-bar
//! parts, each grown from a couple of one-bar ideas that come back over changing chords, ending on the tonic.

use serde::Deserialize;

use crate::{
    style::{self, Style},
    theory::{Key, Mode},
    time::{Q, q, whole},
    tune::{BEASTS, ChordAt, Note, Origin, Section, Tune},
};

/// SplitMix64: tiny, and the same seed gives the same tune on every machine.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// 0 up to but not including 1.
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    pub fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[self.below(from.len())]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dance {
    Jig,
    Reel,
    Waltz,
    Air,
    Lullaby,
    // Only the styles have these.
    SlipJig,
    Hornpipe,
    Sarabande,
    Gavotte,
    Bourree,
    Prelude,
    Aria,
    Lament,
    Barcarolle,
    Storm,
    Overture,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Brief {
    #[serde(default)]
    pub style: Style,
    pub dance: Dance,
    pub key: Key,
    /// 0 is sparse and calm, 1 is busy.
    pub busy: f64,
    pub seed: u64,
    /// 0 keeps to one light, 1 goes from light to dark and back. Only the styles paint with it.
    #[serde(default = "half")]
    pub contrast: f64,
    /// The instrument it should lie well on, if a style can choose.
    #[serde(default)]
    pub instrument: Option<String>,
}

fn half() -> f64 {
    0.5
}

/// The rhythm of one beat group: note lengths, and how busy it feels from 0 to 1.
type Cell = (&'static [Q], f64);

struct Pattern {
    metre: (u32, u32),
    tempo: f64,
    /// How long one cell lasts.
    cell: Q,
    cells: &'static [Cell],
    name: &'static str,
}

const EIGHTH: Q = q(1, 2);
const QUARTER: Q = q(1, 1);
const SIXTEENTH: Q = q(1, 4);
const DOTTED_QUARTER: Q = q(3, 2);
const HALF: Q = q(2, 1);
const DOTTED_HALF: Q = q(3, 1);

const JIG: &[Cell] = &[(&[EIGHTH, EIGHTH, EIGHTH], 0.9), (&[QUARTER, EIGHTH], 0.45), (&[DOTTED_QUARTER], 0.1)];
const REEL: &[Cell] = &[
    (&[EIGHTH, EIGHTH, EIGHTH, EIGHTH], 0.85),
    (&[QUARTER, EIGHTH, EIGHTH], 0.55),
    (&[EIGHTH, EIGHTH, QUARTER], 0.5),
    (&[QUARTER, QUARTER], 0.25),
    (&[DOTTED_QUARTER, EIGHTH], 0.35),
];
const WALTZ: &[Cell] = &[
    (&[QUARTER, EIGHTH, EIGHTH, QUARTER], 0.75),
    (&[QUARTER, QUARTER, EIGHTH, EIGHTH], 0.75),
    (&[QUARTER, QUARTER, QUARTER], 0.45),
    (&[HALF, QUARTER], 0.25),
    (&[DOTTED_QUARTER, EIGHTH, QUARTER], 0.5),
    (&[DOTTED_HALF], 0.0),
];
const AIR: &[Cell] = &[
    (&[DOTTED_QUARTER, EIGHTH], 0.45),
    (&[QUARTER, EIGHTH, EIGHTH], 0.6),
    (&[EIGHTH, SIXTEENTH, SIXTEENTH, QUARTER], 0.9),
    (&[QUARTER, QUARTER], 0.3),
    (&[HALF], 0.05),
];

impl Dance {
    /// Its name in the rules of a style.
    pub fn id(self) -> &'static str {
        match self {
            Dance::Jig => "jig",
            Dance::Reel => "reel",
            Dance::Waltz => "waltz",
            Dance::Air => "air",
            Dance::Lullaby => "lullaby",
            Dance::SlipJig => "slipjig",
            Dance::Hornpipe => "hornpipe",
            Dance::Sarabande => "sarabande",
            Dance::Gavotte => "gavotte",
            Dance::Bourree => "bourree",
            Dance::Prelude => "prelude",
            Dance::Aria => "aria",
            Dance::Lament => "lament",
            Dance::Barcarolle => "barcarolle",
            Dance::Storm => "storm",
            Dance::Overture => "overture",
        }
    }

    fn style(self) -> Pattern {
        match self {
            Dance::Jig => Pattern { metre: (6, 8), tempo: 150.0, cell: DOTTED_QUARTER, cells: JIG, name: "Jig" },
            Dance::Reel => Pattern { metre: (4, 4), tempo: 152.0, cell: HALF, cells: REEL, name: "Reel" },
            Dance::Waltz => Pattern { metre: (3, 4), tempo: 116.0, cell: DOTTED_HALF, cells: WALTZ, name: "Waltz" },
            Dance::Lullaby => Pattern { metre: (6, 8), tempo: 72.0, cell: DOTTED_QUARTER, cells: JIG, name: "Lullaby" },
            _ => Pattern { metre: (4, 4), tempo: 68.0, cell: HALF, cells: AIR, name: "Air" },
        }
    }
}

/// Eight bars of scale degrees (0 = tonic). The last two always bring the part home.
fn progressions(mode: Mode) -> &'static [[i32; 8]] {
    match mode {
        Mode::Major => &[
            [0, 0, 3, 0, 0, 3, 4, 0],
            [0, 3, 0, 4, 0, 3, 4, 0],
            [0, 5, 3, 4, 0, 5, 4, 0],
            [3, 0, 3, 4, 3, 0, 4, 0],
            [5, 3, 0, 4, 5, 3, 4, 0],
        ],
        Mode::Minor => &[
            [0, 0, 6, 6, 0, 0, 6, 0],
            [0, 5, 2, 6, 0, 5, 6, 0],
            [0, 6, 5, 6, 0, 6, 4, 0],
            [2, 6, 0, 0, 2, 6, 4, 0],
            [5, 6, 0, 0, 5, 6, 4, 0],
        ],
        Mode::Dorian => &[
            [0, 0, 6, 6, 0, 0, 6, 0],
            [0, 3, 0, 6, 0, 3, 6, 0],
            [0, 6, 0, 3, 0, 6, 6, 0],
            [2, 6, 0, 3, 2, 6, 6, 0],
        ],
        Mode::Mixolydian => &[
            [0, 0, 6, 6, 0, 0, 6, 0],
            [0, 6, 3, 0, 0, 6, 6, 0],
            [0, 3, 0, 6, 0, 3, 6, 0],
            [6, 0, 6, 3, 6, 0, 6, 0],
        ],
    }
}

/// One bar's worth of tune, in scale steps relative to its chord's root, so it can return over another chord.
#[derive(Clone)]
struct Idea {
    rhythm: Vec<Q>,
    steps: Vec<i32>,
}

struct Composer {
    rng: Rng,
    style: Pattern,
    busy: f64,
}

impl Composer {
    fn rhythm(&mut self) -> Vec<Q> {
        let bar = Q::new(i64::from(self.style.metre.0) * 4, i64::from(self.style.metre.1));
        let mut lengths = Vec::new();
        for _ in 0..(bar / self.style.cell).to_integer() {
            let weights: Vec<f64> =
                self.style.cells.iter().map(|(_, busy)| (-((busy - self.busy) / 0.28).powi(2)).exp() + 0.02).collect();
            let mut roll = self.rng.unit() * weights.iter().sum::<f64>();
            let chosen = weights.iter().position(|w| {
                roll -= w;
                roll < 0.0
            });
            lengths.extend_from_slice(self.style.cells[chosen.unwrap_or(0)].0);
        }
        lengths
    }

    fn is_strong(&self, at: Q) -> bool {
        let pulse = if self.style.metre.1 == 8 { DOTTED_QUARTER } else { QUARTER };
        (at / pulse).is_integer()
    }

    /// An idea travelling from one height towards another, both in steps above the chord's root.
    fn idea(&mut self, from: i32, to: i32) -> Idea {
        let rhythm = self.rhythm();
        let bar: Q = rhythm.iter().sum();
        let mut at = whole(0);
        let mut steps: Vec<i32> = Vec::with_capacity(rhythm.len());
        for dur in &rhythm {
            let along = crate::time::to_f64(at / bar);
            let aim = f64::from(from) + f64::from(to - from) * along;
            let last = steps.last().copied();
            let step = if last.is_none() || self.is_strong(at) {
                let wander = (self.rng.unit() - 0.5) * 3.0;
                let mut tone = nearest_chord_step(aim + wander);
                if last == Some(tone) && self.rng.unit() < 0.7 {
                    tone = nearest_chord_step(aim + if wander > 0.0 { -2.5 } else { 2.5 });
                }
                tone
            } else {
                // Between beats, mostly walk by step towards where the line is heading.
                let last = last.unwrap_or(from);
                let towards = if aim >= f64::from(last) { 1 } else { -1 };
                match self.rng.unit() {
                    r if r < 0.55 => last + towards,
                    r if r < 0.80 => last - towards,
                    _ => nearest_chord_step(f64::from(last) + 2.2 * f64::from(towards)),
                }
            };
            steps.push(step);
            at += dur;
        }
        Idea { rhythm, steps }
    }

    /// The last bar of a part: a short walk down to a long tonic.
    fn ending(&mut self) -> Idea {
        let compound = self.style.metre.1 == 8;
        let three = self.style.metre == (3, 4);
        let walks: &[(&[Q], &[i32])] = match (compound, three) {
            (true, _) => &[(&[QUARTER, EIGHTH, DOTTED_QUARTER], &[0, 1, 0]), (&[EIGHTH, EIGHTH, EIGHTH, DOTTED_QUARTER], &[2, 1, 0, 0]), (&[DOTTED_HALF], &[0])],
            (_, true) => &[(&[DOTTED_HALF], &[0]), (&[QUARTER, HALF], &[1, 0])],
            _ => &[(&[QUARTER, QUARTER, HALF], &[0, 1, 0]), (&[EIGHTH, EIGHTH, QUARTER, HALF], &[2, 1, 0, 0]), (&[QUARTER, DOTTED_HALF], &[1, 0])],
        };
        let (rhythm, steps) = *self.rng.pick(walks);
        Idea { rhythm: rhythm.into(), steps: steps.into() }
    }

    /// Eight bars around a height given in scale steps above the tonic.
    fn part(&mut self, height: i32, degrees: &[i32; 8]) -> Vec<(i32, Idea)> {
        let lift = self.rng.below(3) as i32;
        let opening = self.idea(0, 2 + lift);
        let answer = self.idea(4, 1);
        let turn = self.idea(2 + lift, 0);
        let climb = self.idea(1, 5);
        let into_end = self.idea(3, 1);
        let home = self.ending();
        let order = match self.rng.below(3) {
            0 => [&opening, &answer, &opening, &turn, &opening, &answer, &into_end, &home],
            1 => [&opening, &answer, &opening, &climb, &opening, &turn, &into_end, &home],
            _ => [&opening, &turn, &climb, &answer, &opening, &turn, &into_end, &home],
        };
        order
            .iter()
            .zip(degrees)
            .enumerate()
            .map(|(bar, (idea, degree))| {
                // Put the chord's root in whichever octave keeps the line near its height.
                let root = if bar == 7 { nearest_octave(0, height) } else { nearest_octave(*degree, height) };
                (root, (*idea).clone())
            })
            .collect()
    }
}

fn nearest_octave(degree: i32, height: i32) -> i32 {
    (-3..=3).map(|o| degree + 7 * o).min_by_key(|s| (s + 2 - height).abs()).unwrap_or(degree)
}

/// Chord notes are the 1st, 3rd and 5th steps: 0, 2 and 4 in each octave of seven.
fn nearest_chord_step(aim: f64) -> i32 {
    let near = |s: &i32| ((f64::from(*s) - aim).abs() * 100.0) as i32;
    (-14i32..=21).filter(|s| matches!(s.rem_euclid(7), 0 | 2 | 4)).min_by_key(near).unwrap_or(0)
}

const PLACES: &[&str] =
    &["at the Well", "in the Barley", "on the Stairs", "at Low Water", "under the Hill", "by Lamplight", "in the Orchard", "on the Ice", "at the Gate", "in the Rushes", "after Rain", "on the Mountain"];

/// Picks an animal, and names the tune after it.
pub fn name_a_tune(rng: &mut Rng, dance: &str) -> (String, String) {
    let beast = *rng.pick(&BEASTS);
    let place = *rng.pick(PLACES);
    let name = format!("{}{}", beast[..1].to_uppercase(), &beast[1..]);
    let title = if rng.below(2) == 0 { format!("The {name} {place}") } else { format!("The {name}'s {dance}") };
    (beast.into(), title)
}

pub fn sketch(brief: &Brief) -> Tune {
    if let Some(tune) = style::compose(brief) {
        return tune;
    }
    let style = brief.dance.style();
    let mut composer = Composer { rng: Rng::new(brief.seed), busy: brief.busy.clamp(0.0, 1.0), style };
    if brief.dance == Dance::Lullaby {
        composer.busy *= 0.6;
    }
    let beast = *composer.rng.pick(&BEASTS);
    let place = *composer.rng.pick(PLACES);

    let choices = progressions(brief.key.mode);
    let first = composer.rng.below(choices.len());
    let second = (first + 1 + composer.rng.below(choices.len() - 1)) % choices.len();
    let low = composer.part(2, &choices[first]);
    let high = composer.part(7, &choices[second]);

    // Tonic between D3 and C#4: comfortable for a guitar or octave mandolin, and `fit` moves it elsewhere.
    let base = 50 + (brief.key.tonic_pitch_class() - 2).rem_euclid(12);
    let bar = Q::new(i64::from(composer.style.metre.0) * 4, i64::from(composer.style.metre.1));
    let mut melody = Vec::new();
    let mut chords: Vec<ChordAt> = Vec::new();
    for (index, ((root, idea), degree)) in
        low.iter().chain(&high).zip(choices[first].iter().chain(&choices[second])).enumerate()
    {
        let start = bar * whole(index as i64);
        let mut at = start;
        for (dur, step) in idea.rhythm.iter().zip(&idea.steps) {
            let mut pitch = brief.key.pitch_at_step(base, root + step);
            if pitch < 43 {
                pitch += 12;
            }
            // Where two ideas meet far apart, take the nearer octave.
            if let Some(last) = melody.last().map(|n: &Note| n.pitch) {
                while pitch - last > 12 {
                    pitch -= 12;
                }
                while last - pitch > 12 {
                    pitch += 12;
                }
            }
            melody.push(Note { at, dur: *dur, pitch });
            at += dur;
        }
        let symbol = brief.key.triad(*degree);
        match chords.last_mut() {
            Some(held) if held.symbol == symbol && index % 8 != 0 => held.dur += bar,
            _ => chords.push(ChordAt { at: start, dur: bar, symbol }),
        }
    }

    let part = |name: &str| Section { name: name.into(), bars: 8, times: 2, endings: 0 };
    let beast_name = format!("{}{}", beast[..1].to_uppercase(), &beast[1..]);
    Tune {
        id: String::new(),
        title: match composer.rng.below(2) {
            0 => format!("The {beast_name} {place}"),
            _ => format!("The {beast_name}'s {}", composer.style.name),
        },
        beast: beast.into(),
        origin: Origin::Sketch { seed: brief.seed },
        metre: composer.style.metre,
        tempo: composer.style.tempo,
        key: brief.key.clone(),
        sections: vec![part("A"), part("B")],
        melody,
        harmony: vec![],
        chords,
        dynamics: vec![],
        updated: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn briefs() -> impl Iterator<Item = Brief> {
        let dances = [Dance::Jig, Dance::Reel, Dance::Waltz, Dance::Air, Dance::Lullaby];
        let modes = [Mode::Major, Mode::Minor, Mode::Dorian, Mode::Mixolydian];
        dances.into_iter().flat_map(move |dance| {
            modes.into_iter().flat_map(move |mode| {
                (0..40).map(move |seed| Brief { style: Style::Plain, contrast: 0.5, instrument: None, dance, key: Key { tonic: "D".into(), mode }, busy: seed as f64 / 40.0, seed })
            })
        })
    }

    #[test]
    fn sketches_are_valid_singable_and_end_at_home() {
        for brief in briefs() {
            let tune = sketch(&brief);
            tune.validate().unwrap_or_else(|e| panic!("{brief:?}: {e}"));
            assert_eq!(tune.melody.iter().map(|n| n.dur).sum::<Q>(), tune.length(), "no gaps");
            assert_eq!(tune.melody.last().unwrap().pitch % 12, brief.key.tonic_pitch_class());
            let pitches = || tune.melody.iter().map(|n| n.pitch);
            assert!(pitches().max().unwrap() - pitches().min().unwrap() <= 31, "{brief:?} is too wide");
            let widest = tune.melody.windows(2).map(|w| (w[1].pitch - w[0].pitch).abs()).max().unwrap();
            assert!(widest <= 12, "{brief:?} leaps {widest} semitones");
        }
    }

    #[test]
    fn a_seed_always_gives_the_same_tune() {
        let brief = briefs().nth(77).unwrap();
        assert_eq!(sketch(&brief), sketch(&brief));
    }
}
