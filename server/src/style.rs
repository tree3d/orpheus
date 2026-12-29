//! Composes in a style, the way a player of that style improvises: from the outside in.
//!
//! 1. **Form.** The style's rules (`styles/*.json`) say how a dance is laid out: which bars come back, where it leaves
//!    home and where it closes. Baroque phrases are chains of the named patterns that composers of the time learned by
//!    heart, each with its chords, the main notes of its melody and its bass.
//! 2. **Light and shade.** Tension rises and falls over the whole tune, and higher tension means darker chords and more
//!    notes. The line moves in waves of its own: every phrase rises and falls, and whatever climbs comes back.
//! 3. **Skeleton.** One main note for every beat, in one voice or two, each leading smoothly to the next of its voice.
//! 4. **Surface.** Motifs made up for this one tune fill in the skeleton, and are varied, turned over, broken up and
//!    carried through sequences. Every small note has to be reached and left properly.
//!
//! Opera works differently. There a tune is a drama, and tension rules everything at once: every phrase has a mood, such
//! as a hush, a surge or a peak, which says how high, how loud and how busy it is, and whether it ends in silence.
//!
//! An upbeat leads into the first bar and, by way of first and second endings, into every repeat.
//!
//! No bar comes from an existing tune. The real tunes in `styles/real` only serve the tests, to show that.

use std::{collections::HashMap, sync::OnceLock};

use serde::Deserialize;

use crate::{
    fingering::{Hand, awkwardness, finger},
    instrument::{self, Instrument},
    sketch::{Brief, Dance, Rng, name_a_tune},
    theory::{Chord, Key, Mode, fifth_of_name, name_of_fifth},
    time::{self, Q, whole},
    tune::{ChordAt, Dynamic, Loudness, Note, Origin, Section, Tune},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    /// The small composer in `sketch.rs`.
    #[default]
    Plain,
    Folk,
    Baroque,
    Opera,
}

/// How many versions of a tune are written to keep one, and how much it counts that it lies well on the instrument.
const VERSIONS: usize = 12;
const UNDER_THE_HAND: f64 = 3.0;

// ---------------------------------------------------------------- the rules, as written in the files

#[derive(Deserialize)]
struct Rules {
    /// The fifth is always major in a minor key, and leading notes are raised. Folk tunes keep the plain scale.
    strict: bool,
    /// Shapes for a beat: `1` is a step up, `c1` the next note of the chord, `p` a low note to swing against, and `=`
    /// the main note again.
    gestures: Vec<(String, f64)>,
    dances: HashMap<String, DanceRules>,
    forms: HashMap<String, Vec<Vec<PartRules>>>,
    schemas: Vec<Schema>,
    /// What a phrase can be in a drama. Only opera has these.
    #[serde(default)]
    moods: HashMap<String, Mood>,
}

/// The part a phrase plays in the tension. Each pair is its start and its end.
#[derive(Deserialize)]
struct Mood {
    /// From 0 for the lowest note in reach to 1 for the highest.
    height: (f64, f64),
    /// From 0 for a whisper to 5 for full force.
    loud: (f64, f64),
    /// How busy it is, as in the rhythms of the dances.
    pulse: (f64, f64),
    /// It ends in silence.
    #[serde(default)]
    breath: bool,
    /// Its motif is broken up towards the end, so that it seems to hurry.
    #[serde(default)]
    presses: bool,
    gestures: Vec<(String, f64)>,
}

#[derive(Deserialize)]
struct DanceRules {
    name: String,
    metre: (u32, u32),
    tempo: f64,
    /// Ways to divide a bar into beats, with their weights.
    divide: Vec<(String, f64)>,
    /// Which beats belong to the upper and which to the lower voice.
    voices: Vec<(String, f64)>,
    form: String,
    /// Rhythms for one beat: weight, and how busy it feels.
    cells: Vec<(String, f64, f64)>,
    gestures: Option<Vec<(String, f64)>>,
    /// How often such a dance starts with an upbeat, and the rhythms it can have.
    #[serde(default)]
    upbeat: (f64, Vec<(String, f64)>),
    /// The second part begins with the motif upside down, as gigues do.
    #[serde(default)]
    turned: bool,
}

#[derive(Deserialize)]
struct PartRules {
    times: usize,
    /// The middle of the line, in steps above home, and how much higher the part goes before it returns there.
    #[serde(default)]
    height: f64,
    #[serde(default)]
    lift: f64,
    /// Tension at its start and at its peak.
    #[serde(default)]
    shade: (f64, f64),
    /// Bars one by one, as `chord:motif`.
    #[serde(default)]
    bars: Vec<String>,
    /// Or phrases, as `role key motifs`, with one motif for each bar. In opera a mood follows. `c` and `h` close, and
    /// `o` is one long note.
    #[serde(default)]
    phrases: Vec<String>,
}

/// A pattern that baroque composers learned by heart: a skeleton to improvise on.
#[derive(Deserialize)]
struct Schema {
    #[expect(dead_code, reason = "for whoever reads the rules")]
    name: String,
    role: String,
    /// Only in this mode, if it says so.
    mode: Option<Mode>,
    /// Its second half is its first half moved by this many steps.
    by: Option<i32>,
    chords: String,
    melody: Vec<i32>,
    bass: Vec<i32>,
}

fn rules(style: Style) -> Option<&'static Rules> {
    static FOLK: OnceLock<Rules> = OnceLock::new();
    static BAROQUE: OnceLock<Rules> = OnceLock::new();
    static OPERA: OnceLock<Rules> = OnceLock::new();
    let (cell, text) = match style {
        Style::Plain => return None,
        Style::Folk => (&FOLK, include_str!("../styles/folk.json")),
        Style::Baroque => (&BAROQUE, include_str!("../styles/baroque.json")),
        Style::Opera => (&OPERA, include_str!("../styles/opera.json")),
    };
    Some(cell.get_or_init(|| serde_json::from_str(text).expect("the rules of a style are valid")))
}

/// Whether a style has a dance in a mode.
pub fn offers(style: Style, dance: Dance, mode: Mode) -> bool {
    match rules(style) {
        None => matches!(dance, Dance::Jig | Dance::Reel | Dance::Waltz | Dance::Air | Dance::Lullaby),
        Some(rules) => rules.dances.contains_key(dance.id()) && (!rules.strict || matches!(mode, Mode::Major | Mode::Minor)),
    }
}

// ---------------------------------------------------------------- harmony

/// The key a passage is in. Steps are always counted from the home note of the whole tune.
#[derive(Clone, Debug, PartialEq)]
struct Area {
    key: Key,
    /// Its home note, in steps above the tune's.
    step: i32,
    /// The pitch of that note.
    base: i32,
}

impl Area {
    fn on(home: &Key, step: i32) -> Area {
        let base = home.pitch_at_step(60 + home.tonic_pitch_class(), step);
        if step == 0 {
            return Area { key: home.clone(), step, base };
        }
        let mode = if home.triad(step).contains('m') { Mode::Minor } else { Mode::Major };
        Area { key: Key { tonic: name_of_fifth(home.fifth_for_pitch_class(base)), mode }, step, base }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Harmony {
    /// The root, as a step of the area's scale.
    root: i32,
    /// Major whatever the scale says, because it leads to the chord a fifth below.
    dominant: bool,
    seventh: bool,
    colour: Colour,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Colour {
    Plain,
    /// The major chord a half step above home, `N`: a shadow over the way to the fifth.
    Neapolitan,
    /// A chord of small thirds that belongs nowhere, a half step below home, `o7`, or below the fifth, `o7/V`.
    Diminished,
}

const HOME: Harmony = Harmony { root: 0, dominant: false, seventh: false, colour: Colour::Plain };

impl Harmony {
    fn plain(root: i32) -> Harmony {
        Harmony { root: root.rem_euclid(7), ..HOME }
    }

    fn read(text: &str) -> Harmony {
        let numeral = |t: &str| ["i", "ii", "iii", "iv", "v", "vi", "vii"].iter().position(|n| t.eq_ignore_ascii_case(n)).map(|n| n as i32);
        if let Some(to) = text.strip_prefix("V/").and_then(numeral) {
            return Harmony { root: (to + 4) % 7, dominant: true, seventh: true, ..HOME };
        }
        match text {
            "N" => return Harmony { root: 1, colour: Colour::Neapolitan, ..HOME },
            "o7" => return Harmony { root: 6, colour: Colour::Diminished, ..HOME },
            "o7/V" => return Harmony { root: 3, colour: Colour::Diminished, ..HOME },
            _ => {}
        }
        let (name, seventh) = text.strip_suffix('7').map_or((text, false), |t| (t, true));
        let root = numeral(name).unwrap_or_else(|| panic!("\"{text}\" isn't a chord in the rules of a style"));
        Harmony { root, seventh, ..HOME }
    }

    fn symbol(&self, area: &Area, strict: bool) -> String {
        let home = fifth_of_name(&area.key.tonic).unwrap_or(0);
        match self.colour {
            Colour::Neapolitan => return name_of_fifth(home - 5),
            Colour::Diminished => return format!("{}dim7", name_of_fifth(home + if self.root == 6 { 5 } else { 6 })),
            Colour::Plain => {}
        }
        let triad = area.key.triad(self.root);
        if self.dominant || (strict && self.root == 4) {
            let root = triad.trim_end_matches("dim").trim_end_matches('m');
            return format!("{root}{}", if self.seventh { "7" } else { "" });
        }
        triad
    }

    /// How dark it is, from 0 at home to 1.
    fn tension(&self) -> f64 {
        if self.dominant { 0.95 } else { [0.0, 0.5, 0.45, 0.4, 0.65, 0.35, 0.7][self.root as usize] }
    }
}

/// A chord in its place, with the notes it allows.
#[derive(Clone)]
struct Stage {
    at: Q,
    harmony: Harmony,
    symbol: String,
    /// How much each step of the area's scale is raised or lowered while it sounds.
    bent: [i32; 7],
    /// Which steps above the tune's home note belong to it.
    tones: [bool; 7],
    root: i32,
    /// The skeleton's notes here, if the pattern sets them, as steps above the tune's home note.
    melody: Option<i32>,
    bass: Option<i32>,
}

impl Stage {
    fn new(at: Q, harmony: Harmony, area: &Area, strict: bool, melody: Option<i32>, bass: Option<i32>) -> Stage {
        let symbol = harmony.symbol(area, strict);
        let mut bent = [0; 7];
        let mut tones = [false; 7];
        if let Some(chord) = Chord::parse(&symbol) {
            let scale = area.key.mode.steps();
            let root = chord.root_fifth * 7 - area.key.tonic_pitch_class();
            for (place, interval) in chord.intervals.iter().enumerate().take(4) {
                let step = (harmony.root as usize + 2 * place) % 7;
                let by = (root + interval - scale[step] + 6).rem_euclid(12) - 6;
                if by.abs() == 1 {
                    bent[step] = by;
                }
                tones[(step + area.step as usize) % 7] = true;
            }
        }
        let from_home = |degree: i32| (degree - 1 + area.step).rem_euclid(7);
        Stage { at, harmony, symbol, bent, tones, root: (harmony.root + area.step) % 7, melody: melody.map(from_home), bass: bass.map(from_home) }
    }

    fn has(&self, step: i32) -> bool {
        self.tones[step.rem_euclid(7) as usize]
    }

    /// The nth note of the chord above a step, or below it if n is negative.
    fn along(&self, from: i32, n: i32) -> i32 {
        let mut step = from;
        for _ in 0..n.abs() {
            step += n.signum();
            while !self.has(step) {
                step += n.signum();
            }
        }
        step
    }
}

// ---------------------------------------------------------------- the plan

#[derive(Clone, Copy, Debug, PartialEq)]
enum Make {
    /// Improvise on a motif.
    Invent { motif: char, flip: bool, broken: bool },
    /// The same as an earlier bar, or nearly: a player seldom plays it twice the same way.
    Again { of: usize, freely: bool },
    /// An earlier bar, moved.
    Moved { of: usize, by: i32 },
}

#[derive(Clone)]
struct Bar {
    area: Area,
    stages: Vec<Stage>,
    make: Make,
    /// Tension from 0 to 1.
    shade: f64,
    /// The middle of the line, at the start of the bar and at its end.
    height: (f64, f64),
    /// It ends a phrase on a long note: on the home note of its area, or on any note of its chord.
    closes: bool,
    rests_at_home: bool,
    /// How much of its end is silent.
    silence: Q,
    drama: Option<Drama>,
}

/// What the mood of its phrase makes of a bar.
#[derive(Clone)]
struct Drama {
    mood: String,
    pulse: f64,
    /// How loud the phrase starts and ends, if this is its first bar.
    loud: Option<(f64, f64)>,
}

struct Planner<'a> {
    rules: &'a Rules,
    dance: &'a DanceRules,
    home: &'a Key,
    contrast: f64,
    length: Q,
    bars: Vec<Bar>,
    /// How far along a part its tension peaks. Another place in every tune.
    peak: f64,
    /// Tunes made together have consecutive seeds, so each gets a layout of its own.
    seed: usize,
}

fn weighted<'a, T>(rng: &mut Rng, from: &'a [T], weight: impl Fn(&T) -> f64) -> &'a T {
    let mut roll = rng.unit() * from.iter().map(&weight).sum::<f64>();
    from.iter()
        .find(|x| {
            roll -= weight(x);
            roll < 0.0
        })
        .unwrap_or(&from[from.len() - 1])
}

impl Planner<'_> {
    /// Where the second chord of a bar starts, or the third.
    fn division(&self, n: usize, of: usize) -> Q {
        match (self.dance.metre, of) {
            (_, 1) => whole(0),
            ((3, 4), 2) => whole(2 * n as i64),
            ((9, 8), 2) => whole(3 * n as i64),
            _ => self.length * whole(n as i64) / whole(of as i64),
        }
    }

    /// Tension over a part: it rises to its peak, then lets go before the end.
    fn shade(&self, part: &PartRules, bar: usize, of: usize) -> f64 {
        let along = (bar as f64 + 0.5) / of as f64;
        let arc = if along < self.peak { along / self.peak } else { 1.0 - 0.8 * (along - self.peak) / (1.0 - self.peak) };
        // Every phrase of four bars breathes a little of its own.
        let breath = 0.12 * ((bar % 4) as f64 - 1.5) / 1.5 * if bar % 4 == 3 { -1.0 } else { 1.0 };
        let level = part.shade.0 + (part.shade.1 - part.shade.0) * arc + breath;
        (0.5 + (level - 0.5) * (0.4 + 1.2 * self.contrast)).clamp(0.0, 1.0)
    }

    /// The first part takes the next layout for every seed, and the second goes through its own in another order.
    fn layout<'a>(&self, choices: &'a [String]) -> &'a str {
        let step = if self.bars.is_empty() { self.seed } else { self.seed.wrapping_mul(3) + 1 };
        &choices[step % choices.len()]
    }

    /// The path of the line through a part, at every bar line: one wave after another around a level that leaves home
    /// and returns to it. Real tunes turn back all the time, close low, and have their high point anywhere.
    fn waves(&self, height: f64, lift: f64, bars: usize, rng: &mut Rng) -> Vec<f64> {
        // How a phrase of four bars can go, at its five bar lines.
        const SHAPES: [[f64; 5]; 7] = [
            [-0.4, 0.5, 1.0, 0.3, -0.7],
            [-0.3, 1.0, 0.4, -0.2, -0.8],
            [0.9, 0.5, 0.0, -0.5, -0.9],
            [0.6, -0.4, -1.0, -0.3, 0.5],
            [-0.6, 0.6, -0.5, 0.8, -0.5],
            [0.5, -0.6, 0.6, -0.4, -0.6],
            [-0.9, -0.3, 0.3, 0.9, 0.2],
        ];
        let size = 1.2 + 2.6 * self.contrast;
        let phrases = bars.div_ceil(4);
        // Where the level is highest, in phrases: at once, in the middle, or late but never last.
        let crest = rng.below(phrases.max(2) - 1) as f64;
        // A few tunes end on the upper home note instead.
        let ends_up = rng.unit() < 0.2;
        let mut before = SHAPES.len();
        let mut path = vec![0.0; bars + 1];
        for phrase in 0..phrases {
            let last = phrase + 1 == phrases;
            // The last phrase comes down to rest, and no phrase has the shape of the one before it.
            let choices: Vec<usize> = (0..if last { 3 } else { SHAPES.len() }).filter(|s| *s != before).collect();
            let shape = *rng.pick(&choices);
            before = shape;
            let away = (phrase as f64 - crest).abs() / phrases as f64;
            let level = |along: f64| if last { lift * (1.0 - along) * 0.6 } else { lift * (1.0 - away) };
            for (n, wave) in SHAPES[shape].iter().enumerate() {
                let wave = if last && ends_up { -wave } else { *wave };
                let at = phrase * 4 + n;
                if at <= bars {
                    let here = height + level(n as f64 / 4.0) + size * wave;
                    // Where two phrases meet, the line passes between them.
                    path[at] = if n == 0 && phrase > 0 { f64::midpoint(path[at], here) } else { here };
                }
            }
        }
        path
    }

    fn part(&mut self, part: &PartRules, first: Option<usize>, away: i32, goal: i32, rng: &mut Rng) {
        let start = self.bars.len();
        // The second part usually lies higher, by more or less, and now and then lower.
        let lift = part.lift * match rng.unit() {
            r if r < 0.15 => -0.6,
            r => 0.3 + r,
        };
        self.peak = 0.4 + 0.4 * rng.unit();
        if !self.rules.moods.is_empty() {
            let text = self.layout(&part.phrases).to_string();
            for phrase in text.split(',') {
                let words: Vec<&str> = phrase.split_whitespace().collect();
                self.moment(words[0], self.area(words[1], goal), &words[2].chars().collect::<Vec<_>>(), words[3], part, rng);
            }
        } else if part.phrases.is_empty() {
            let text = self.layout(&part.bars).to_string();
            let bars: Vec<&str> = text.split_whitespace().collect();
            let path = self.waves(part.height, lift, bars.len(), rng);
            for (b, bar) in bars.iter().enumerate() {
                let shade = self.shade(part, b, bars.len());
                self.folk_bar(bar, start, first.unwrap_or(0), away, shade, (path[b], path[b + 1]), rng);
            }
        } else {
            let text = self.layout(&part.phrases).to_string();
            let phrases: Vec<(&str, i32, Vec<char>)> = text
                .split(',')
                .map(|phrase| {
                    let words: Vec<&str> = phrase.split_whitespace().collect();
                    (words[0], self.area(words[1], goal), words[2].chars().collect())
                })
                .collect();
            let count = phrases.iter().map(|p| p.2.len()).sum();
            let path = self.waves(part.height, lift, count, rng);
            for (role, area, motifs) in phrases {
                self.phrase(role, area, &motifs, part, &path, start, rng);
            }
        }
        // The end of every part is a place to rest.
        let last = self.bars.len() - 1;
        self.bars[last].closes = true;
        self.bars[last].rests_at_home = self.bars[last].stages.last().is_some_and(|s| s.harmony.root == 0);
    }

    /// The key a phrase is in, as steps above home.
    fn area(&self, name: &str, goal: i32) -> i32 {
        match name {
            "G" => goal,
            "R" => if self.home.mode == Mode::Major { 5 } else { 3 },
            _ => 0,
        }
    }

    /// A phrase of a drama: a pattern like any other, but everything about it obeys its mood.
    fn moment(&mut self, role: &str, to: i32, motifs: &[char], mood: &str, part: &PartRules, rng: &mut Rng) {
        let first = self.bars.len();
        self.phrase(role, to, motifs, part, &vec![0.0; motifs.len() + 1], first, rng);
        let rules = &self.rules.moods[mood];
        let count = motifs.len() as f64;
        // The more drama, the wider apart everything lies.
        let apart = |value: f64, middle: f64, reach: f64| middle + (value - middle) * reach;
        let height = |along: f64| apart(rules.height.0 + (rules.height.1 - rules.height.0) * along, 0.5, 0.65 + 0.4 * self.contrast).clamp(0.02, 1.0);
        let loud = |value: f64| apart(value, 2.5, 0.5 + 0.7 * self.contrast);
        // Within a phrase the line still sways, more in some than in others.
        let sway = if rules.breath { 0.02 } else { 0.03 + 0.05 * rng.unit() } * if rng.unit() < 0.5 { -1.0 } else { 1.0 };
        let beat = if self.dance.metre.1 == 8 { Q::new(3, 2) } else { whole(1) };
        for (b, motif) in motifs.iter().enumerate() {
            let (from, till) = (b as f64 / count, (b + 1) as f64 / count);
            let swayed = if b % 2 == 0 { sway } else { -sway };
            let bar = &mut self.bars[first + b];
            bar.height = (height(from) + if b == 0 { 0.0 } else { -swayed }, height(till) + if b + 1 == motifs.len() { 0.0 } else { swayed });
            bar.shade = 0.4;
            bar.drama = Some(Drama {
                mood: mood.into(),
                pulse: rules.pulse.0 + (rules.pulse.1 - rules.pulse.0) * if motifs.len() > 1 { b as f64 / (count - 1.0) } else { 0.0 },
                loud: (b == 0).then(|| (loud(rules.loud.0), loud(rules.loud.1))),
            });
            if let (true, Make::Invent { broken, .. }) = (rules.presses && b >= 2 && 2 * b >= motifs.len(), &mut bar.make) {
                *broken = true;
            }
            if rules.breath && b + 1 == motifs.len() {
                bar.silence = if *motif == 'o' { self.length / 2 } else { beat };
                bar.closes = true;
            }
        }
    }

    #[expect(clippy::too_many_arguments)]
    fn folk_bar(&mut self, text: &str, start: usize, first: usize, away: i32, shade: f64, height: (f64, f64), rng: &mut Rng) {
        let area = Area::on(self.home, 0);
        if let Some(of) = text.strip_prefix('=') {
            // The end of the first part comes back as it was, because there the two parts rhyme.
            let rhyme = of.strip_prefix('A').and_then(|n| n.parse::<usize>().ok());
            let of = rhyme.map_or_else(|| start + of.parse::<usize>().unwrap_or(1), |n| first + n) - 1;
            self.bars.push(Bar { make: Make::Again { of, freely: rhyme.is_none() }, shade, ..self.bars[of].clone() });
            return;
        }
        if let Some((of, by)) = text.split_once('>') {
            let (of, by) = (start + of.parse::<usize>().unwrap_or(1) - 1, by.parse().unwrap_or(-1));
            let moved = self.moved(of, by, &area, shade);
            self.bars.push(moved);
            return;
        }
        let (chords, motif) = text.split_once(':').expect("a bar is chord:motif");
        let before = self.bars.last().and_then(|b| b.stages.last()).map(|s| s.harmony.root);
        let names: Vec<&str> = chords.split('-').collect();
        // Three beats are too few to change chord on the way to the last long note.
        let names = if self.dance.metre == (3, 4) && motif == "c" { vec!["T"] } else { names };
        let stages = names
            .iter()
            .enumerate()
            .map(|(n, name)| {
                let root = match *name {
                    "T" => 0,
                    "A" => away,
                    _ => self.shaded_chord(before, shade, rng),
                };
                Stage::new(self.division(n, names.len()), Harmony::plain(root), &area, false, None, None)
            })
            .collect();
        self.push(area, stages, motif, shade, height, rng);
    }

    /// A chord for a bar that strays: neither home nor the other pole, and as dark as the moment asks.
    fn shaded_chord(&self, before: Option<i32>, shade: f64, rng: &mut Rng) -> i32 {
        let choices: &[i32] = match self.home.mode {
            Mode::Major => &[3, 5, 1, 4],
            Mode::Minor => &[2, 5, 3, 6],
            Mode::Dorian => &[3, 2, 6],
            Mode::Mixolydian => &[3, 6, 4],
        };
        *weighted(rng, choices, |root| {
            let far = (Harmony::plain(*root).tension() - 0.3 - 0.35 * shade) / 0.2;
            let same = if before == Some(*root) { 0.15 } else { 1.0 };
            // A fifth down is the strongest way for a root to move.
            let falls = if before.is_some_and(|b| (b + 3) % 7 == *root) { 1.8 } else { 1.0 };
            (-far * far).exp().max(0.05) * same * falls
        })
    }

    fn moved(&self, of: usize, by: i32, area: &Area, shade: f64) -> Bar {
        let from = &self.bars[of];
        let away = area.step - from.area.step;
        let stages = from
            .stages
            .iter()
            .map(|s| {
                let mut root = (s.harmony.root + by - away).rem_euclid(7);
                if !self.rules.strict && area.key.triad(root).ends_with("dim") {
                    // Folk players take the plain chord a third below, which has two of its notes.
                    root = (root + 5) % 7;
                }
                let harmony = Harmony { root, ..s.harmony };
                Stage::new(s.at, harmony, area, self.rules.strict, None, None)
            })
            .collect();
        Bar { area: area.clone(), stages, make: Make::Moved { of, by }, shade, ..from.clone() }
    }

    /// A pattern of the period, spread over some bars.
    #[expect(clippy::too_many_arguments)]
    fn phrase(&mut self, role: &str, to: i32, motifs: &[char], part: &PartRules, path: &[f64], start: usize, rng: &mut Rng) {
        let area = Area::on(self.home, to);
        let bars = motifs.len();
        let first = self.bars.len();
        let shade = |me: &Self, b: usize| me.shade(part, first - start + b, path.len() - 1);
        // The first part's cadence again, now at home: the two parts rhyme.
        let rhyme = self.bars[..start].iter().rposition(|b| b.closes && b.rests_at_home && b.area.step != area.step);
        if let ("rhyme", Some(end)) = (role, rhyme) {
            let from = self.bars[end].area.step;
            // Up or down, whichever is nearer to where the line is going.
            let here = path[first - start];
            let gap = |by: &i32| (self.bars[end + 1 - bars].height.0 + f64::from(*by) - here).abs();
            let by = [area.step - from, area.step - from + 7].into_iter().min_by(|a, b| gap(a).total_cmp(&gap(b))).unwrap_or(0);
            for b in 0..bars {
                let moved = self.moved(end + 1 - bars + b, by, &area, shade(self, b));
                self.bars.push(moved);
            }
            return;
        }
        let role = if role == "rhyme" { "cadence" } else { role };
        let choices: Vec<&Schema> = self.rules.schemas.iter().filter(|s| s.role == role && s.mode.is_none_or(|m| m == area.key.mode)).collect();
        let schema = *rng.pick(&choices);
        let chords: Vec<Harmony> = schema.chords.split_whitespace().map(Harmony::read).collect();

        for (b, motif) in motifs.iter().enumerate() {
            // A cadence keeps its last chord for the last bar. Everything else is spread evenly.
            let here: Vec<usize> = if role == "cadence" {
                if b + 1 == bars { vec![chords.len() - 1] } else { (0..chords.len() - 1).collect() }
            } else if chords.len() >= bars {
                let each = chords.len() / bars;
                (b * each..(b + 1) * each).collect()
            } else {
                vec![b * chords.len() / bars]
            };
            // The second half of a sequence is the first half moved.
            if let (Some(by), true) = (schema.by, bars.is_multiple_of(2) && b >= bars / 2) {
                let moved = self.moved(first + b - bars / 2, by, &area, shade(self, b));
                self.bars.push(moved);
                continue;
            }
            let stages = here
                .iter()
                .enumerate()
                .map(|(n, i)| {
                    let at = self.division(n, here.len());
                    Stage::new(at, chords[*i], &area, self.rules.strict, Some(schema.melody[*i]), Some(schema.bass[*i]))
                })
                .collect();
            self.push(area.clone(), stages, &motif.to_string(), shade(self, b), (path[first - start + b], path[first - start + b + 1]), rng);
        }
    }

    fn push(&mut self, area: Area, stages: Vec<Stage>, motif: &str, shade: f64, height: (f64, f64), rng: &mut Rng) {
        let letter = motif.chars().next().unwrap_or('a');
        let flip = motif.contains('~') || (letter.is_ascii_uppercase() && (self.dance.turned || rng.unit() < 0.4));
        let letter = letter.to_ascii_lowercase();
        let closes = letter == 'c' || (letter == 'h' && rng.unit() < 0.6);
        let make = Make::Invent { motif: letter, flip, broken: motif.contains('/') };
        self.bars.push(Bar { area, stages, make, shade, height, closes, rests_at_home: letter == 'c', silence: whole(0), drama: None });
    }
}

// ---------------------------------------------------------------- motifs

/// What a motif does in one beat.
#[derive(Clone)]
struct Beat {
    length: Q,
    rhythm: Vec<Q>,
    gesture: String,
    /// In the lower of two voices.
    low: bool,
}

fn lengths(text: &str) -> Vec<Q> {
    text.split_whitespace().map(|t| time::parse(t).expect("a length in the rules of a style")).collect()
}

struct Inventor<'a> {
    rules: &'a Rules,
    dance: &'a DanceRules,
    busy: f64,
    contrast: f64,
    /// An upbeat as long as the last beat leaves no room there: the closing note comes on the first.
    closes_early: bool,
    /// Each motif is a bar's worth of beats, made up for one tune.
    motifs: HashMap<char, Vec<Beat>>,
    /// Rhythms and shapes already in the tune. A tune is made of few rhythms and different shapes.
    rhythms: Vec<String>,
    shapes: Vec<String>,
    /// The mood of the bar at hand.
    drama: Option<Drama>,
}

impl Inventor<'_> {
    fn beat(&mut self, length: Q, shade: f64, low: bool, rng: &mut Rng) -> Beat {
        let wanted = match &self.drama {
            Some(drama) => drama.pulse + 0.5 * (self.busy - 0.5),
            None => 0.2 + 0.65 * self.busy + 0.4 * self.contrast * (shade - 0.5),
        };
        let cells: Vec<&(String, f64, f64)> = self.dance.cells.iter().filter(|c| lengths(&c.0).iter().sum::<Q>() == length).collect();
        let (rhythm, ..) = weighted(rng, &cells, |(text, weight, busy)| {
            let far = (busy - wanted) / if self.drama.is_some() { 0.16 } else { 0.3 };
            weight * ((-far * far).exp() + if self.drama.is_some() { 1e-6 } else { 0.01 }) * if self.rhythms.contains(text) { 2.0 } else { 1.0 }
        });
        self.rhythms.push(rhythm.clone());
        let rhythm = lengths(rhythm);
        let gesture = self.shape(rhythm.len(), rng);
        Beat { length, rhythm, gesture, low }
    }

    fn shape(&mut self, notes: usize, rng: &mut Rng) -> String {
        let all = match &self.drama {
            Some(drama) => &self.rules.moods[&drama.mood].gestures,
            None => self.dance.gestures.as_ref().unwrap_or(&self.rules.gestures),
        };
        let fitting: Vec<&(String, f64)> = all.iter().filter(|g| g.0.split(' ').count() == notes).collect();
        if fitting.is_empty() {
            // Longer groups than the rules have shapes for run on by step.
            return (0..notes).map(|n| n.to_string()).collect::<Vec<_>>().join(" ");
        }
        let used = |g: &str| self.shapes.iter().filter(|s| *s == g).count() as i32;
        let shape = weighted(rng, &fitting, |g| g.1 * 0.3f64.powi(used(&g.0))).0.clone();
        self.shapes.push(shape.clone());
        shape
    }

    fn motif(&mut self, letter: char, shade: f64, rng: &mut Rng) -> Vec<Beat> {
        if let Some(known) = self.motifs.get(&letter) {
            return known.clone();
        }
        let divide = lengths(&weighted(rng, &self.dance.divide, |d| d.1).0);
        let voices: Vec<char> = weighted(rng, &self.dance.voices, |v| v.1).0.chars().collect();
        let mut beats: Vec<Beat> = Vec::new();
        for (n, length) in divide.into_iter().enumerate() {
            let low = voices[n % voices.len()] == 'l';
            beats.push(self.beat(length, shade, low, rng));
        }
        self.motifs.insert(letter, beats.clone());
        beats
    }

    /// The beats of one bar: its motif as it is now, bent to what the bar needs.
    fn beats(&mut self, bar: &Bar, flip: bool, letter: char, broken: bool, metre: (u32, u32), rng: &mut Rng) -> Vec<Beat> {
        self.drama.clone_from(&bar.drama);
        if letter == 'o' {
            let length = Q::new(i64::from(metre.0) * 4, i64::from(metre.1));
            return vec![Beat { length, rhythm: vec![length], gesture: "0".into(), low: false }];
        }
        let mut beats = self.motif(letter, bar.shade, rng);
        if broken {
            // Only its beginning, over and over: a motif is broken up to press on.
            let length = beats[0].length;
            if beats.iter().all(|b| b.length == length) {
                beats = vec![beats[0].clone(); beats.len()];
            }
        }
        if flip {
            beats.iter_mut().for_each(|b| b.gesture = turned_over(&b.gesture));
        }
        // In a darker place, one of the calmer beats may start to move.
        if !bar.closes && self.motifs.len() > 1 && rng.unit() < self.contrast * (bar.shade - 0.45) {
            let slowest = (0..beats.len()).max_by_key(|b| beats[*b].length / whole(beats[*b].rhythm.len() as i64)).unwrap_or(0);
            let busier = self.beat(beats[slowest].length, 1.0, beats[slowest].low, rng);
            if busier.rhythm.len() > beats[slowest].rhythm.len() {
                beats[slowest] = busier;
            }
        }
        if bar.closes {
            // A line in two voices mostly comes to rest in the lower one.
            let low = bar.rests_at_home && self.motifs.values().flatten().any(|b| b.low) && rng.unit() < 0.75;
            let rest = |length: Q| Beat { length, rhythm: vec![length], gesture: "0".into(), low };
            beats = match metre {
                _ if self.closes_early => vec![rest(beats.iter().map(|b| b.length).sum())],
                (3, 4) if bar.rests_at_home || rng.unit() < 0.5 => vec![rest(whole(3))],
                (3, 4) => vec![self.beat(whole(1), 0.3, false, rng), rest(whole(2))],
                _ => {
                    let last = beats.pop().map_or(whole(2), |b| b.length);
                    beats.push(rest(last));
                    beats
                }
            };
        }
        beats
    }
}

fn turned_over(gesture: &str) -> String {
    let turn = |t: &str| match t {
        "0" | "p" | "=" => t.to_string(),
        _ => {
            let (chord, n) = t.strip_prefix('c').map_or(("", t), |n| ("c", n));
            format!("{chord}{}", n.strip_prefix('-').map_or_else(|| format!("-{n}"), String::from))
        }
    };
    gesture.split(' ').map(turn).collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------- the instrument

/// The notes that lie well: from the lowest string to a hand in first position on the highest.
struct Reach {
    low: i32,
    high: i32,
    /// Half steps from the octave of middle C to where the tune is written.
    octave: i32,
    /// Steps of the scale that this tune does without.
    avoid: Vec<i32>,
}

/// The highest fret that a hand in first position gets to without strain.
const COMFORT: i32 = 7;

impl Reach {
    fn of(instrument: &Instrument, key: &Key, two_voices: bool, avoid: Vec<i32>) -> Reach {
        let home = 60 + key.tonic_pitch_class();
        let top = instrument.strings.iter().max().map_or(127, |s| s + COMFORT);
        let bottom = instrument.lowest();
        // What a tune would like to have, in steps around home. The octave that gives most of it is the one.
        let (down, up) = if two_voices { (-7, 9) } else { (-3, 9) };
        let missing = |octave: &i32| {
            let pitch = |step| key.pitch_at_step(home, step) + octave;
            (bottom - pitch(down)).max(0) + (pitch(up) - top).max(0)
        };
        let octave = [-24, -12, 0, 12].into_iter().min_by_key(missing).unwrap_or(0);
        let inside = |s: &i32| (bottom..=top).contains(&(key.pitch_at_step(home, *s) + octave));
        Reach { low: (-28..=28).find(inside).unwrap_or(-28), high: (-28..=28).rfind(inside).unwrap_or(28), octave, avoid }
    }

    /// Where a line that would leave the comfortable range goes instead: as far back as it would have gone out.
    fn turned_back(&self, step: i32, stage: &Stage) -> i32 {
        let back = if step > self.high { 2 * self.high - step } else if step < self.low { 2 * self.low - step } else { return step };
        let inwards = if step > self.high { -1 } else { 1 };
        if stage.has(back) { back } else { stage.along(back, inwards) }
    }

    /// How many steps a note is out of reach.
    fn beyond(&self, step: i32) -> f64 {
        f64::from((self.low - step).max(0) + (step - self.high).max(0))
    }
}

// ---------------------------------------------------------------- the skeleton

/// One beat of the tune, waiting for its notes.
struct Slot {
    bar: usize,
    at: Q,
    beat: Beat,
    /// The slot this one repeats, and how many steps away.
    of: Option<(usize, i32)>,
    /// It keeps the main note of that slot, but not the small ones.
    played_anew: bool,
    last_of_part: bool,
    /// The melody or bass note that the pattern puts here.
    set: Option<i32>,
    /// The skeleton's motion when this motif was first heard: the slot before and this one, then.
    like: Option<(usize, usize)>,
    flip: bool,
    /// The start of the bar before, if it had the same motif: this time it should say something new.
    fresh: Option<usize>,
}

#[derive(Clone)]
struct Draft {
    cost: f64,
    heads: Vec<i32>,
    /// The last note of the upper and of the lower voice.
    voices: [Option<i32>; 2],
}

/// How well one main note leads to the next.
fn leading(distance: i32) -> f64 {
    match distance.abs() {
        0 => 0.55,
        1 => 0.0,
        2 => 0.12,
        3 => 0.4,
        4 => 0.55,
        n => 0.7 + 0.3 * f64::from(n - 5),
    }
}

fn skeleton(slots: &[Slot], bars: &[Bar], length: Q, reach: &Reach, rng: &mut Rng) -> Option<Vec<i32>> {
    let mut drafts = vec![Draft { cost: 0.0, heads: vec![], voices: [None, None] }];
    for (i, slot) in slots.iter().enumerate() {
        let bar = &bars[slot.bar];
        let stage = stage_at(bar, slot.at);
        let voice = usize::from(slot.beat.low);
        let along = time::to_f64(slot.at / length);
        let centre = bar.height.0 + (bar.height.1 - bar.height.0) * along - if slot.beat.low { 5.5 } else { 0.0 };
        let luck: Vec<f64> = (0..40).map(|_| rng.unit() * 0.5).collect();
        let mut next: Vec<Draft> = Vec::new();
        for draft in &drafts {
            let candidates: Vec<i32> = match slot.of {
                Some((of, by)) => vec![draft.heads[of] + by],
                None => (centre.round() as i32 - 7..=centre.round() as i32 + 7).filter(|s| stage.has(*s)).collect(),
            };
            for (n, step) in candidates.into_iter().enumerate() {
                let mut cost = draft.cost + luck[n] + 2.0 * reach.beyond(step);
                if slot.of.is_none() {
                    let degree = step.rem_euclid(7);
                    if slot.last_of_part && bar.rests_at_home && degree != bar.area.step {
                        continue;
                    }
                    cost += 0.2 * (f64::from(step) - centre).abs();
                    cost += slot.set.map_or(0.0, |s| if s == degree { 0.0 } else { 1.5 });
                    if reach.avoid.contains(&degree) {
                        cost += 0.8;
                    }
                    if slot.beat.low {
                        cost += if degree == stage.root { 0.0 } else { 0.2 };
                    }
                    // A motif keeps its outline when it returns over another chord.
                    if let Some((from, to)) = slot.like {
                        let then = draft.heads[to] - draft.heads[from];
                        let then = if slot.flip { -then } else { then };
                        cost += 0.22 * f64::from((step - draft.heads[i - 1] - then).abs().min(5));
                    }
                }
                if slot.fresh.is_some_and(|f| draft.heads[f] == step) {
                    cost += 1.0;
                }
                if let Some(before) = draft.voices[voice] {
                    cost += leading(step - before);
                }
                // A third time on one note stands still.
                if i > 1 && draft.heads[i - 1] == step && draft.heads[i - 2] == step {
                    cost += 0.8;
                }
                let mut voices = draft.voices;
                voices[voice] = Some(step);
                let mut heads = draft.heads.clone();
                heads.push(step);
                next.push(Draft { cost, heads, voices });
            }
        }
        next.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        next.truncate(40);
        drafts = next;
    }
    drafts.into_iter().next().map(|d| d.heads)
}

fn stage_at(bar: &Bar, at: Q) -> &Stage {
    bar.stages.iter().rfind(|s| s.at <= at).unwrap_or(&bar.stages[0])
}

// ---------------------------------------------------------------- the surface

/// Fills one beat: its main note, then small notes that follow the gesture and lead to the next main note.
fn fill(slot: &Slot, bar: &Bar, head: i32, before: Option<i32>, next: Option<i32>, reach: &Reach, rng: &mut Rng) -> Vec<i32> {
    let mut at = slot.at;
    let mut stages = Vec::new();
    for dur in &slot.beat.rhythm {
        stages.push(stage_at(bar, at));
        at += dur;
    }
    let pedal = (3..=9).map(|d| head - d).find(|s| s.rem_euclid(7) == stages[0].root).unwrap_or(head - 7);
    let aims: Vec<i32> = slot
        .beat
        .gesture
        .split(' ')
        .zip(&stages)
        .map(|(token, stage)| {
            let aim = match token.strip_prefix('c') {
                Some(n) => stage.along(head, n.parse().unwrap_or(0)),
                None if token == "p" => pedal,
                None if token == "=" => head,
                None => head + token.parse::<i32>().unwrap_or(0),
            };
            reach.turned_back(aim, stage)
        })
        .collect();
    let again: Vec<bool> = slot.beat.gesture.split(' ').map(|token| token == "=").collect();
    let inner = aims.len() - 1;
    let luck: Vec<f64> = (0..inner * 3).map(|_| rng.unit() * 0.25).collect();
    let mut best: Option<(f64, Vec<i32>)> = None;
    for way in 0..3usize.pow(inner as u32) {
        let mut steps = vec![head];
        let mut cost = 0.0;
        let mut code = way;
        for n in 0..inner {
            let off = (code % 3) as i32 - 1;
            code /= 3;
            steps.push(aims[n + 1] + off);
            cost += if off != 0 && again[n + 1] { 50.0 } else { 0.0 };
            cost += 0.5 * f64::from(off.abs()) + luck[n * 3 + (off + 1) as usize];
        }
        let line: Vec<i32> = before.into_iter().chain(steps.iter().copied()).chain(next).collect();
        let lead = usize::from(before.is_some());
        for (n, step) in steps.iter().enumerate() {
            let here = n + lead;
            let came = (here > 0).then(|| step - line[here - 1]);
            let goes = line.get(here + 1).map(|s| s - step);
            if n > 0 {
                cost += 2.0 * reach.beyond(*step);
                // A note from outside the chord is only passing: a step to it and a step away.
                if !stages[n].has(*step) {
                    let smooth = |by: Option<i32>| by.is_none_or(|b| b.abs() == 1);
                    cost += if smooth(came) && smooth(goes) { 0.1 } else { 1.7 };
                }
                if reach.avoid.contains(&step.rem_euclid(7)) {
                    cost += 0.9;
                }
            }
            if let Some(goes) = goes {
                cost += match goes.abs() {
                    0 => 1.2,
                    1 => 0.0,
                    2 => 0.1,
                    3 | 4 => 0.3,
                    5..=7 => 0.6,
                    _ => 2.0,
                };
                // Back and forth between two notes, once is an ornament and twice is a drill.
                if here >= 2 && line[here - 2] == *step && line.get(here + 1) == Some(&line[here - 1]) {
                    cost += 0.8;
                }
                // After a leap the line turns back.
                if came.is_some_and(|c| c.abs() >= 3 && c.signum() == goes.signum() && goes.abs() > 1) {
                    cost += 0.6;
                }
            }
        }
        if best.as_ref().is_none_or(|b| cost < b.0) {
            best = Some((cost, steps));
        }
    }
    best.map_or_else(|| vec![head], |b| b.1)
}

// ---------------------------------------------------------------- the whole tune

/// `None` if the style has no such dance.
pub fn compose(brief: &Brief) -> Option<Tune> {
    if !offers(brief.style, brief.dance, brief.key.mode) {
        return None;
    }
    let rules = rules(brief.style)?;
    let dance = rules.dances.get(brief.dance.id())?;
    let mut rng = Rng::new(brief.seed);
    let on = brief.instrument.as_deref().and_then(|id| instrument::find(id).ok());
    let versions = (0..VERSIONS).filter_map(|_| version(brief, rules, dance, on, &mut rng));
    let (_, sections, melody, chords, dynamics) = versions.min_by(|a, b| a.0.total_cmp(&b.0))?;
    let (beast, title) = name_a_tune(&mut rng, &dance.name);
    Some(Tune {
        id: String::new(),
        title,
        beast,
        origin: Origin::Sketch { seed: brief.seed },
        metre: dance.metre,
        tempo: dance.tempo,
        key: brief.key.clone(),
        sections,
        melody,
        harmony: vec![],
        chords,
        dynamics,
        updated: 0,
    })
}

type Written = (f64, Vec<Section>, Vec<Note>, Vec<ChordAt>, Vec<Dynamic>);

fn version(brief: &Brief, rules: &Rules, dance: &DanceRules, on: Option<&Instrument>, rng: &mut Rng) -> Option<Written> {
    let contrast = brief.contrast.clamp(0.0, 1.0);
    let length = Q::new(i64::from(dance.metre.0) * 4, i64::from(dance.metre.1));
    let (sections, mut bars) = plan(brief, rules, dance, contrast, length, rng);
    let avoid = left_out(brief, rules, rng);
    let (often, rhythms) = &dance.upbeat;
    let upbeat = (rng.unit() < *often).then(|| lengths(&weighted(rng, rhythms, |r| r.1).0));
    let closes_early = upbeat.as_ref().is_some_and(|u| u.iter().sum::<Q>() * 2 > length / 2);
    // Some tunes are calmer than others.
    let busy = (brief.busy + 0.3 * (rng.unit() - 0.5)).clamp(0.0, 1.0);
    let slots = lay_out(&bars, rules, dance, busy, contrast, closes_early, rng);
    // A drama needs its low notes as much as a tune in two voices does.
    let drama = !rules.moods.is_empty();
    let two_voices = drama || slots.iter().any(|s| s.beat.low);
    // Without an instrument, a guitar's or octave mandolin's middle will do. `fit` moves it for the others.
    let mut reach = match on {
        Some(i) => Reach::of(i, &brief.key, two_voices, avoid),
        None => Reach { low: -28, high: 28, octave: 0, avoid },
    };
    if drama {
        let (low, high) = if on.is_some() { (f64::from(reach.low), f64::from(reach.high)) } else { (-6.0, 10.0) };
        for bar in &mut bars {
            bar.height = (low + (high - low) * bar.height.0, low + (high - low) * bar.height.1);
        }
    }
    let heads = skeleton(&slots, &bars, length, &reach, rng)?;

    // The surface, in order, because each beat has to follow from the last note before it.
    let mut lines: Vec<Vec<i32>> = Vec::with_capacity(slots.len());
    for (i, slot) in slots.iter().enumerate() {
        let next = heads.get(i + 1).copied();
        let before = lines.last().and_then(|l| l.last()).copied();
        let copied = slot.of.filter(|_| !slot.played_anew).map(|(of, by)| lines[of].iter().map(|s| s + by).collect::<Vec<_>>());
        // The same again, unless it would now have to jump to what follows.
        let leaps = |line: &Vec<i32>| next.zip(line.last()).is_some_and(|(n, l)| (n - l).abs() > 5);
        lines.push(match copied {
            Some(line) if !leaps(&line) => line,
            _ => fill(slot, &bars[slot.bar], heads[i], before, next, &reach, rng),
        });
    }
    let mut melody = sound(&slots, &bars, &lines, length, rules.strict);
    if on.is_none() {
        let middle = f64::from(melody.iter().map(|n| n.pitch).sum::<i32>()) / melody.len() as f64;
        reach.octave = ((62.0 - middle) / 12.0).round() as i32 * 12;
    }
    melody.iter_mut().for_each(|n| n.pitch += reach.octave);
    let all = lines.iter().map(Vec::len).sum::<usize>().max(1) as f64;
    let beyond = lines.iter().flatten().filter(|s| reach.beyond(**s) > 0.0).count() as f64 / all;
    let cost = 12.0 * beyond + if drama { staging(&bars, &melody, length) } else { dullness(&slots, &melody, bars.len(), length) } + on.map_or(0.0, |i| UNDER_THE_HAND * trouble(&melody, i));
    let first_steps: Vec<i32> = sections
        .iter()
        .scan(0, |start, s| Some(std::mem::replace(start, *start + s.bars)))
        .filter_map(|start| slots.iter().position(|s| s.bar == start).map(|i| lines[i][0]))
        .collect();
    let upbeats = upbeat.map(|rhythm| lead_ins(&rhythm, &first_steps, &melody, &sections, length, &brief.key, rules.strict, &reach, rng));
    let (sections, melody, chords) = bind(sections, &melody, &bars, upbeats.as_deref(), length);
    Some((cost, sections, melody, chords, dynamics(&bars, length)))
}

fn plan(brief: &Brief, rules: &Rules, dance: &DanceRules, contrast: f64, length: Q, rng: &mut Rng) -> (Vec<Section>, Vec<Bar>) {
    let major = brief.key.mode == Mode::Major;
    // The chord that a folk tune swings away to, and the key where the first part of a baroque dance arrives.
    let away = if major { if rng.unit() < 0.8 { 4 } else { 3 } } else { 6 };
    let goal = if major || rng.unit() < 0.35 { 4 } else { 2 };
    let mut planner = Planner { rules, dance, home: &brief.key, contrast, length, bars: vec![], peak: 0.6, seed: (brief.seed % 1_000_003) as usize };
    let mut sections: Vec<Section> = Vec::new();
    for (n, part) in rng.pick(&rules.forms[&dance.form]).iter().enumerate() {
        let start = planner.bars.len();
        planner.part(part, (n > 0).then_some(0), away, goal, rng);
        let name = char::from(b'A' + n as u8).to_string();
        sections.push(Section { name, bars: planner.bars.len() - start, times: part.times, endings: 0 });
    }
    (sections, planner.bars)
}

/// Folk tunes often do without one or two notes of the scale.
fn left_out(brief: &Brief, rules: &Rules, rng: &mut Rng) -> Vec<i32> {
    if rules.strict {
        return vec![];
    }
    let gaps: &[&[i32]] = match brief.key.mode {
        Mode::Major => &[&[], &[], &[3], &[6], &[3, 6]],
        Mode::Minor => &[&[], &[5], &[1, 5], &[1]],
        Mode::Dorian => &[&[], &[], &[2], &[5]],
        Mode::Mixolydian => &[&[], &[], &[2], &[3]],
    };
    rng.pick(gaps).to_vec()
}

/// Divides every bar into beats and gives each its rhythm and gesture.
fn lay_out(bars: &[Bar], rules: &Rules, dance: &DanceRules, busy: f64, contrast: f64, closes_early: bool, rng: &mut Rng) -> Vec<Slot> {
    let mut inventor = Inventor { rules, dance, busy, contrast, closes_early, motifs: HashMap::new(), rhythms: vec![], shapes: vec![], drama: None };
    let mut slots: Vec<Slot> = Vec::new();
    let mut starts: Vec<usize> = Vec::new();
    // Where each motif was first heard.
    let mut heard: HashMap<char, usize> = HashMap::new();
    for (b, bar) in bars.iter().enumerate() {
        starts.push(slots.len());
        let (of, by) = match bar.make {
            Make::Again { of, .. } => (Some(of), 0),
            Make::Moved { of, by } => (Some(of), by),
            Make::Invent { .. } => (None, 0),
        };
        if let Some(of) = of {
            // Mostly the last beat is what changes, now and then the one before it. The first says which bar this is.
            let beats = starts[of + 1] - starts[of];
            let freely = matches!(bar.make, Make::Again { freely: true, .. }) && !bar.closes && beats > 1 && rng.unit() < 0.45 + 0.4 * contrast;
            let changed = freely.then(|| if beats > 2 && rng.unit() < 0.35 { beats - 2 } else { beats - 1 });
            for s in starts[of]..starts[of + 1] {
                if changed == Some(s - starts[of]) {
                    let beat = inventor.beat(slots[s].beat.length, bar.shade, slots[s].beat.low, rng);
                    slots.push(Slot { bar: b, of: Some((s, by)), set: None, like: None, fresh: None, beat, at: slots[s].at, played_anew: true, ..slots[s] });
                    continue;
                }
                let slot = Slot { bar: b, of: Some((s, by)), set: None, like: None, fresh: None, beat: slots[s].beat.clone(), at: slots[s].at, played_anew: false, ..slots[s] };
                slots.push(slot);
            }
            continue;
        }
        let Make::Invent { motif, flip, broken } = bar.make else { continue };
        let beats = inventor.beats(bar, flip, motif, broken, dance.metre, rng);
        let known = heard.get(&motif).copied().filter(|h| !bar.closes && slots.iter().filter(|s| s.bar == *h).count() == beats.len());
        heard.entry(motif).or_insert(b);
        let count = beats.len();
        let mut at = whole(0);
        let mut told: [Option<Q>; 2] = [None, None];
        for (n, beat) in beats.into_iter().enumerate() {
            let stage = stage_at(bar, at);
            // Each chord sets one note in each voice, at the first beat that the voice has there.
            let voice = usize::from(beat.low);
            let set = if told[voice] == Some(stage.at) { None } else { if beat.low { stage.bass } else { stage.melody } };
            told[voice] = Some(stage.at);
            let length = beat.length;
            let last_of_part = bar.closes && n + 1 == count;
            let like = known.filter(|_| n > 0).map(|h| (starts[h] + n - 1, starts[h] + n));
            let again = b > 0 && matches!(bars[b - 1].make, Make::Invent { motif: m, .. } if m == motif);
            let fresh = (n == 0 && again && !bar.closes).then(|| starts[b - 1]);
            slots.push(Slot { bar: b, at, beat, of: None, last_of_part, set, like, flip, fresh, played_anew: false });
            at += length;
        }
    }
    slots
}

/// The marks for loud and quiet that the moods ask for.
fn dynamics(bars: &[Bar], length: Q) -> Vec<Dynamic> {
    let mark = |level: f64| Loudness::ALL[level.round().clamp(0.0, 5.0) as usize];
    let mut marks: Vec<Dynamic> = Vec::new();
    for (b, bar) in bars.iter().enumerate() {
        let Some((from, till)) = bar.drama.as_ref().and_then(|d| d.loud) else { continue };
        let (from, till) = (mark(from), mark(till));
        let to = (from != till).then_some(till);
        // The same as before needs no new mark.
        if to.is_some() || marks.last().is_none_or(|m| m.to.is_some() || m.mark != from) {
            marks.push(Dynamic { at: length * whole(b as i64), mark: from, to });
        }
    }
    marks
}

/// How far a drama falls short of its plan: the peak has to be the highest place, and the hush far below it.
fn staging(bars: &[Bar], melody: &[Note], length: Q) -> f64 {
    let within = |moods: &[&str]| -> Vec<i32> {
        let of = |n: &&Note| bars[(n.at / length).to_integer() as usize].drama.as_ref().is_some_and(|d| moods.contains(&d.mood.as_str()));
        melody.iter().filter(of).map(|n| n.pitch).collect()
    };
    let middle = |pitches: &[i32]| f64::from(pitches.iter().sum::<i32>()) / pitches.len().max(1) as f64;
    let (peak, quiet) = (within(&["peak"]), within(&["hush", "plunge", "doubt"]));
    let top = melody.iter().map(|n| n.pitch).max().unwrap_or(0);
    let leaps = melody.windows(2).filter(|w| (w[1].pitch - w[0].pitch).abs() > 9).count() as f64 / melody.len() as f64;
    0.4 * f64::from(top - peak.iter().max().copied().unwrap_or(top)) + 0.15 * (12.0 - middle(&peak) + middle(&quiet)).max(0.0) + 5.0 * (leaps - 0.04).max(0.0)
}

/// What makes a line dull or restless, for choosing between versions.
fn dullness(slots: &[Slot], melody: &[Note], bars: usize, length: Q) -> f64 {
    let moves: Vec<i32> = melody.windows(2).map(|w| w[1].pitch - w[0].pitch).collect();
    let share = |test: fn(&i32) -> bool| moves.iter().filter(|m| test(m)).count() as f64 / moves.len().max(1) as f64;
    let top = melody.iter().map(|n| n.pitch).max().unwrap_or(0);
    let low = melody.iter().map(|n| n.pitch).min().unwrap_or(0);
    // One high point, neither at the very start nor at the very end, and not worn out.
    let peaks: std::collections::BTreeSet<i64> = melody.iter().filter(|n| n.pitch == top).map(|n| (n.at / length).to_integer()).collect();
    let fresh = peaks.iter().filter(|b| slots.iter().any(|s| s.bar as i64 == **b && s.of.is_none())).count();
    let misplaced = peaks.contains(&0) || peaks.contains(&(bars as i64 - 1));
    let repeated = share(|m| *m == 0);
    let leaps = share(|m| m.abs() > 7);
    3.0 * (repeated - 0.06).max(0.0) + 3.0 * (leaps - 0.12).max(0.0) + 0.15 * (fresh as f64 - 2.0).max(0.0)
        + if misplaced { 0.3 } else { 0.0 }
        + 0.8 * (climb(melody, bars, length) - 0.3).max(0.0)
        + 0.08 * f64::from((10 - (top - low)).max(0) + (top - low - 26).max(0))
}

/// How steadily a tune climbs from bar to bar: 1 is a straight way up, 0 is balance.
fn climb(melody: &[Note], bars: usize, length: Q) -> f64 {
    let mut heights = vec![(0.0, 0.0); bars];
    for n in melody {
        let bar = &mut heights[(n.at / length).to_integer() as usize];
        *bar = (bar.0 + f64::from(n.pitch) * time::to_f64(n.dur), bar.1 + time::to_f64(n.dur));
    }
    let heights: Vec<f64> = heights.iter().map(|(sum, time)| sum / time).collect();
    let middle = heights.iter().sum::<f64>() / bars as f64;
    let centre = (bars as f64 - 1.0) / 2.0;
    let along = |b: usize| b as f64 - centre;
    let together: f64 = heights.iter().enumerate().map(|(b, h)| along(b) * (h - middle)).sum();
    let (width, spread) = ((0..bars).map(|b| along(b).powi(2)).sum::<f64>(), heights.iter().map(|h| (h - middle).powi(2)).sum::<f64>());
    together / (width * spread).sqrt().max(1e-9)
}

/// How badly a tune lies under the hand, in the octave that suits the instrument best.
fn trouble(melody: &[Note], instrument: &Instrument) -> f64 {
    let at = |octave: i32| {
        let pitches: Vec<i32> = melody.iter().map(|n| n.pitch + 12 * octave).collect();
        finger(&pitches, instrument, Hand::Free).map(|places| awkwardness(&places))
    };
    (-1..=1).filter_map(at).min_by(f64::total_cmp).unwrap_or(5.0)
}

/// The notes of all bars in a row, in the octave of middle C.
fn sound(slots: &[Slot], bars: &[Bar], lines: &[Vec<i32>], length: Q, strict: bool) -> Vec<Note> {
    let mut melody: Vec<Note> = Vec::new();
    // For each note its step, and whether it leads home in a minor key.
    let mut steps: Vec<(i32, bool)> = Vec::new();
    for (slot, line) in slots.iter().zip(lines) {
        let bar = &bars[slot.bar];
        let mut at = slot.at;
        for (dur, step) in slot.beat.rhythm.iter().zip(line) {
            let local = step - bar.area.step;
            let bend = stage_at(bar, at).bent[local.rem_euclid(7) as usize];
            melody.push(Note { at: length * whole(slot.bar as i64) + at, dur: *dur, pitch: bar.area.key.pitch_at_step(bar.area.base, local) + bend });
            steps.push((*step, strict && bar.area.key.mode == Mode::Minor && local.rem_euclid(7) == 6));
            at += dur;
        }
    }
    let up = |i: usize| steps[i + 1].0 - steps[i].0 == 1;
    for i in (0..melody.len() - 1).rev() {
        if up(i) && steps[i].1 && melody[i + 1].pitch - melody[i].pitch == 2 {
            melody[i].pitch += 1;
        }
    }
    // Raising a note can leave a gap of three half steps under it, or over it, which is hard to sing.
    for i in (0..melody.len() - 1).rev() {
        let gap = melody[i + 1].pitch - melody[i].pitch;
        if up(i) && gap == 3 {
            melody[i].pitch += 1;
        } else if steps[i + 1].0 - steps[i].0 == -1 && gap == -3 {
            melody[i + 1].pitch += 1;
        }
    }
    melody
}

/// The upbeat into each part: a few notes that lead from wherever the line rested to the part's first note.
#[expect(clippy::too_many_arguments)]
fn lead_ins(
    rhythm: &[Q],
    firsts: &[i32],
    melody: &[Note],
    sections: &[Section],
    length: Q,
    key: &Key,
    strict: bool,
    reach: &Reach,
    rng: &mut Rng,
) -> Vec<Vec<(Q, i32)>> {
    let mut like: Option<Vec<i32>> = None;
    let mut bar = 0;
    firsts
        .iter()
        .zip(sections)
        .map(|(&first, section)| {
            let opening = melody.iter().find(|n| n.at == length * whole(bar as i64)).map_or(0, |n| n.pitch);
            bar += section.bars;
            let mut best: (f64, Vec<i32>) = (f64::MAX, vec![]);
            for way in 0..11usize.pow(rhythm.len() as u32) {
                let mut code = way;
                let steps: Vec<i32> = rhythm
                    .iter()
                    .map(|_| {
                        let step = first + (code % 11) as i32 - 5;
                        code /= 11;
                        step
                    })
                    .collect();
                let line: Vec<i32> = steps.iter().copied().chain([first]).collect();
                let mut cost = rng.unit() * 0.6;
                for w in line.windows(2) {
                    let by = w[1] - w[0];
                    cost += match by.abs() {
                        0 => 0.9,
                        1 => 0.0,
                        2 => 0.3,
                        // From the fifth up to home is the oldest upbeat there is.
                        3 if by > 0 && w[1].rem_euclid(7) == 0 => 0.0,
                        3 | 4 => 0.5,
                        _ => 1.2,
                    };
                }
                cost += line.windows(3).filter(|w| (w[1] - w[0]).signum() != (w[2] - w[1]).signum()).count() as f64 * 0.3;
                cost += steps.iter().filter(|s| reach.avoid.contains(&s.rem_euclid(7))).count() as f64;
                // All upbeats of a tune are of one kind.
                if let Some(like) = &like {
                    cost += 0.15 * line.windows(2).zip(like).map(|(w, l)| f64::from((w[1] - w[0] - l).abs())).sum::<f64>();
                }
                if cost < best.0 {
                    best = (cost, line);
                }
            }
            let line = best.1;
            like.get_or_insert_with(|| line.windows(2).map(|w| w[1] - w[0]).collect());
            let home = 60 + key.tonic_pitch_class() + reach.octave;
            let mut after = opening;
            let mut pitches: Vec<i32> = Vec::new();
            for w in line.windows(2).rev() {
                let mut pitch = key.pitch_at_step(home, w[0]);
                let gap = after - pitch;
                let to_home = strict && key.mode == Mode::Minor && w[0].rem_euclid(7) == 6;
                if w[1] - w[0] == 1 && (gap == 3 || (gap == 2 && to_home)) {
                    pitch += 1;
                }
                pitches.push(pitch);
                after = pitch;
            }
            rhythm.iter().copied().zip(pitches.into_iter().rev()).collect()
        })
        .collect()
}

/// Puts the bars in the order they are written, with their repeats. With upbeats, each last bar makes room for the
/// upbeat into what comes next, so a repeated part needs a first and a second ending.
fn bind(sections: Vec<Section>, melody: &[Note], bars: &[Bar], upbeats: Option<&[Vec<(Q, i32)>]>, length: Q) -> (Vec<Section>, Vec<Note>, Vec<ChordAt>) {
    let mut out: (Vec<Section>, Vec<Note>, Vec<ChordAt>) = (vec![], vec![], vec![]);
    let mut written = 0;
    // `fresh` is where a repeat can jump to, so the chord has to be struck again.
    let mut leaf = |out: &mut (Vec<Section>, Vec<Note>, Vec<ChordAt>), from: Option<usize>, fresh: bool, up: Option<&Vec<(Q, i32)>>| {
        let start = length * whole(written);
        written += 1;
        let end = length - up.map_or(whole(0), |u| u.iter().map(|n| n.0).sum());
        if let Some(from) = from {
            let end = end - bars[from].silence;
            let bar_start = length * whole(from as i64);
            for n in melody.iter().filter(|n| n.at >= bar_start && n.at < bar_start + end) {
                let at = n.at - bar_start;
                out.1.push(Note { at: start + at, dur: n.dur.min(end - at), pitch: n.pitch });
            }
            for (i, stage) in bars[from].stages.iter().enumerate() {
                let until = bars[from].stages.get(i + 1).map_or(length, |s| s.at).min(length - bars[from].silence);
                if until <= stage.at {
                    continue;
                }
                let dur = until - stage.at;
                match out.2.last_mut() {
                    Some(held) if held.symbol == stage.symbol && held.end() == start + stage.at && !(fresh && i == 0) => held.dur += dur,
                    _ => out.2.push(ChordAt { at: start + stage.at, dur, symbol: stage.symbol.clone() }),
                }
            }
        }
        let mut at = start + end;
        for (dur, pitch) in up.into_iter().flatten() {
            out.1.push(Note { at, dur: *dur, pitch: *pitch });
            at += dur;
        }
    };
    if let Some(ups) = upbeats {
        out.0.push(Section { name: "Upbeat".into(), bars: 1, times: 1, endings: 0 });
        leaf(&mut out, None, true, Some(&ups[0]));
    }
    let mut first = 0;
    for (p, section) in sections.into_iter().enumerate() {
        let last = first + section.bars - 1;
        for b in first..last {
            leaf(&mut out, Some(b), b == first, None);
        }
        let next = upbeats.and_then(|u| u.get(p + 1));
        // Endings are for when what follows differs.
        let endings = usize::from(section.times == 2 && upbeats.is_some_and(|u| next != Some(&u[p])));
        if endings == 1 {
            leaf(&mut out, Some(last), false, upbeats.map(|u| &u[p]));
        }
        leaf(&mut out, Some(last), endings == 1, next);
        first = last + 1;
        out.0.push(Section { bars: section.bars + endings, endings, ..section });
    }
    out
}

#[cfg(test)]
mod tests;
