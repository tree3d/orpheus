//! The tune: the one source of truth that the score, tab, sound, MIDI and ABC are all made from.
//!
//! A tune is stored *folded*, the way it is printed: a section played twice is written once, optionally with
//! different last bars each time. [`Tune::unfold`] gives the order it is actually played in.

use serde::{Deserialize, Serialize};

use crate::{
    error::{AppError, Result},
    theory::{Chord, Key},
    time::{self, FINEST, Q, whole},
};

pub const MAX_BARS: usize = 400;
pub const BEASTS: [&str; 10] =
    ["hare", "fox", "heron", "stag", "owl", "tortoise", "wolf", "dolphin", "lynx", "hedgehog"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tune {
    /// Empty until the tune is kept in the library.
    #[serde(default)]
    pub id: String,
    pub title: String,
    /// The animal whose mosaic stands for this tune.
    pub beast: String,
    pub origin: Origin,
    /// Beats in a bar, and the note value of one beat, as in a time signature.
    pub metre: (u32, u32),
    /// Quarter notes per minute.
    pub tempo: f64,
    pub key: Key,
    pub sections: Vec<Section>,
    pub melody: Vec<Note>,
    #[serde(default)]
    pub harmony: Vec<Note>,
    #[serde(default)]
    pub chords: Vec<ChordAt>,
    /// How loud to play, from each of these moments on. Empty for a tune that is played evenly.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dynamics: Vec<Dynamic>,
    /// Milliseconds since 1970, set by the library.
    #[serde(default)]
    pub updated: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Origin {
    Traditional,
    Sketch { seed: u64 },
    Yue2 { prompt: String, seed: u64 },
    Written,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub name: String,
    /// Bars as written, including every ending.
    pub bars: usize,
    /// How often the section is played: 1 or 2.
    #[serde(default = "once")]
    pub times: usize,
    /// Bars in each of the first and second endings; 0 when both passes end alike.
    #[serde(default)]
    pub endings: usize,
}

fn once() -> usize {
    1
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    #[serde(with = "time")]
    pub at: Q,
    #[serde(with = "time")]
    pub dur: Q,
    /// Sounding MIDI pitch.
    pub pitch: i32,
}

impl Note {
    pub fn end(&self) -> Q {
        self.at + self.dur
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChordAt {
    #[serde(with = "time")]
    pub at: Q,
    #[serde(with = "time")]
    pub dur: Q,
    pub symbol: String,
}

impl ChordAt {
    pub fn end(&self) -> Q {
        self.at + self.dur
    }
}

/// The marks that players know, from a whisper to full force.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Loudness {
    Pp,
    P,
    Mp,
    Mf,
    F,
    Ff,
}

impl Loudness {
    pub const ALL: [Loudness; 6] = [Loudness::Pp, Loudness::P, Loudness::Mp, Loudness::Mf, Loudness::F, Loudness::Ff];

    pub fn mark(self) -> &'static str {
        ["pp", "p", "mp", "mf", "f", "ff"][self as usize]
    }

    /// From 0 for a whisper to 1 for full force.
    fn level(self) -> f64 {
        f64::from(self as u8) / 5.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dynamic {
    #[serde(with = "time")]
    pub at: Q,
    pub mark: Loudness,
    /// Where it swells or fades to by the next mark.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Loudness>,
}

/// The tune in playing order.
pub struct Unfolded {
    /// For each bar played, the written bar it comes from.
    pub bars: Vec<usize>,
    /// Each note with its index in the written melody.
    pub melody: Vec<(usize, Note)>,
    pub harmony: Vec<Note>,
    pub chords: Vec<ChordAt>,
}

impl Unfolded {
    /// The moment on paper that is being played at a moment of the performance.
    pub fn written(&self, at: Q, bar: Q) -> Q {
        let number = (at / bar).to_integer().max(0);
        self.bars.get(number as usize).map_or(at, |written| at + bar * whole(*written as i64 - number))
    }
}

impl Tune {
    /// How loud a written moment is, from 0 to 1, if the tune says so.
    pub fn loudness(&self, at: Q) -> Option<f64> {
        let now = self.dynamics.iter().rposition(|d| d.at <= at)?;
        let Dynamic { at: from, mark, to } = self.dynamics[now];
        let until = self.dynamics.get(now + 1).map_or(self.length(), |d| d.at);
        let along = if until > from { time::to_f64((at - from) / (until - from)).min(1.0) } else { 0.0 };
        Some(mark.level() + to.map_or(0.0, |to| (to.level() - mark.level()) * along))
    }

    /// When the next silence starts in which even the chords stop.
    pub fn hush_after(&self, at: Q) -> Option<Q> {
        let now = self.chords.iter().position(|c| c.end() > at)?;
        let gap = self.chords[now..].windows(2).find(|w| w[0].end() < w[1].at).map(|w| w[0].end());
        gap.filter(|g| *g > at)
    }

    pub fn bar_length(&self) -> Q {
        Q::new(i64::from(self.metre.0) * 4, i64::from(self.metre.1))
    }

    /// 6/8, 9/8 and 12/8 are felt in dotted beats.
    pub fn is_compound(&self) -> bool {
        self.metre.1 == 8 && self.metre.0.is_multiple_of(3)
    }

    pub fn beat(&self) -> Q {
        if self.is_compound() { Q::new(3, 2) } else { Q::new(4, i64::from(self.metre.1)) }
    }

    pub fn bar_count(&self) -> usize {
        self.sections.iter().map(|s| s.bars).sum()
    }

    pub fn length(&self) -> Q {
        self.bar_length() * whole(self.bar_count() as i64)
    }

    pub fn bar_of(&self, at: Q) -> usize {
        (at / self.bar_length()).to_integer().max(0) as usize
    }

    pub fn validate(&self) -> Result<()> {
        let check = |ok: bool, message: &str| if ok { Ok(()) } else { Err(AppError::bad(message)) };
        check(!self.title.trim().is_empty() && self.title.len() <= 120, "Give the tune a title of up to 120 letters.")?;
        check(BEASTS.contains(&self.beast.as_str()), "That animal has no mosaic.")?;
        check(
            (1..=12).contains(&self.metre.0) && matches!(self.metre.1, 2 | 4 | 8),
            "The metre must be something like 4/4, 3/4 or 6/8.",
        )?;
        check((20.0..=400.0).contains(&self.tempo), "The tempo must be between 20 and 400 quarter notes a minute.")?;
        check(self.key.is_valid(), "That key can't be written.")?;
        check((1..=MAX_BARS).contains(&self.bar_count()), "A tune needs between 1 and 400 bars.")?;
        for s in &self.sections {
            let endings_fit = s.endings == 0 || (s.times == 2 && s.endings * 2 < s.bars);
            check(s.bars > 0 && (1..=2).contains(&s.times) && endings_fit, "One section's repeats don't add up.")?;
        }

        let end = self.length();
        let on_grid = |t: Q| FINEST % t.denom() == 0;
        for (voice, what) in [(&self.melody, "melody"), (&self.harmony, "harmony")] {
            let mut free_from = whole(0);
            for n in voice {
                if n.at < free_from || n.dur <= whole(0) || n.end() > end {
                    return Err(AppError::bad(format!("The {what} has notes that overlap or run off the end.")));
                }
                check(on_grid(n.at) && on_grid(n.dur), "One note is on a finer grid than can be written.")?;
                check((12..=108).contains(&n.pitch), "One note is too high or too low to play.")?;
                free_from = n.end();
            }
        }
        // Marks past the end are left alone: the bars they belong to may come back.
        check(self.dynamics.windows(2).all(|w| w[0].at < w[1].at), "The marks for loud and quiet are out of order.")?;
        check(self.dynamics.iter().all(|d| d.at >= whole(0) && on_grid(d.at)), "One mark for loud or quiet is out of place.")?;
        let mut free_from = whole(0);
        for c in &self.chords {
            check(c.at >= free_from && c.dur > whole(0) && c.end() <= end, "The chords overlap or run off the end.")?;
            check(on_grid(c.at) && on_grid(c.dur), "One chord is on a finer grid than can be written.")?;
            if Chord::parse(&c.symbol).is_none() {
                return Err(AppError::bad(format!("\"{}\" isn't a chord we know.", c.symbol)));
            }
            free_from = c.end();
        }
        Ok(())
    }

    /// Runs of written bars, in playing order.
    fn passes(&self) -> Vec<std::ops::Range<usize>> {
        let mut runs = Vec::new();
        let mut first = 0;
        for s in &self.sections {
            let end = first + s.bars;
            if s.times == 2 {
                let body = end - 2 * s.endings;
                runs.push(first..body + s.endings);
                if s.endings > 0 {
                    runs.push(first..body);
                    runs.push(body + s.endings..end);
                } else {
                    runs.push(first..end);
                }
            } else {
                runs.push(first..end);
            }
            first = end;
        }
        runs
    }

    pub fn unfold(&self) -> Unfolded {
        let bar = self.bar_length();
        let mut out = Unfolded { bars: vec![], melody: vec![], harmony: vec![], chords: vec![] };
        for run in self.passes() {
            let (from, to) = (bar * whole(run.start as i64), bar * whole(run.end as i64));
            let shift = bar * whole(out.bars.len() as i64) - from;
            // Anything that rings past the end of the run stops there, where the repeat takes over.
            let cut = |at: Q, dur: Q| (at >= from && at < to).then(|| (at + shift, dur.min(to - at)));
            let note = |n: &Note| cut(n.at, n.dur).map(|(at, dur)| Note { at, dur, ..*n });
            out.melody.extend(self.melody.iter().enumerate().filter_map(|(i, n)| Some((i, note(n)?))));
            out.harmony.extend(self.harmony.iter().filter_map(note));
            out.chords.extend(
                self.chords.iter().filter_map(|c| cut(c.at, c.dur).map(|(at, dur)| ChordAt { at, dur, symbol: c.symbol.clone() })),
            );
            out.bars.extend(run);
        }
        out
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{theory::Mode, time::q};

    /// Four written bars of 6/8, played twice with one-bar endings: 1 2 3 1 2 4.
    pub fn small_jig() -> Tune {
        let melody = [57, 60, 64, 57].iter().enumerate().flat_map(|(bar, &pitch)| {
            let start = whole(3 * bar as i64);
            [Note { at: start, dur: q(1, 1), pitch }, Note { at: start + 1, dur: q(1, 2), pitch: pitch + 3 }, Note { at: start + q(3, 2), dur: q(3, 2), pitch }]
        });
        Tune {
            id: String::new(),
            title: "Small jig".into(),
            beast: "hare".into(),
            origin: Origin::Written,
            metre: (6, 8),
            tempo: 96.0,
            key: Key { tonic: "A".into(), mode: Mode::Minor },
            sections: vec![Section { name: "A".into(), bars: 4, times: 2, endings: 1 }],
            melody: melody.collect(),
            harmony: vec![],
            chords: vec![ChordAt { at: whole(0), dur: whole(12), symbol: "Am".into() }],
            dynamics: vec![],
            updated: 0,
        }
    }

    #[test]
    fn unfolds_endings_in_playing_order() {
        let tune = small_jig();
        tune.validate().unwrap();
        let played = tune.unfold();
        assert_eq!(played.bars, [0, 1, 2, 0, 1, 3]);
        assert_eq!(played.melody.len(), 18);
        assert_eq!(played.melody.last().unwrap().1.at, whole(15) + q(3, 2));
        assert_eq!(played.melody.last().unwrap().0, 11);
        assert!(played.melody.windows(2).all(|w| w[0].1.end() <= w[1].1.at));
    }

    #[test]
    fn refuses_overlaps_and_unknown_chords() {
        let mut tune = small_jig();
        tune.melody[0].dur = whole(2);
        assert!(tune.validate().is_err());
        let mut tune = small_jig();
        tune.chords[0].symbol = "Zebra".into();
        assert!(tune.validate().is_err());
    }

    #[test]
    fn fractions_survive_json() {
        let tune = small_jig();
        let json = serde_json::to_string(&tune).unwrap();
        assert!(json.contains(r#""at":"3/2""#));
        assert_eq!(serde_json::from_str::<Tune>(&json).unwrap(), tune);
        assert!(serde_json::from_str::<Note>(r#"{"at":"1/0","dur":"1","pitch":60}"#).is_err());
    }
}
