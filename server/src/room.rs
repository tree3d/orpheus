//! Everything the practice room needs to show one tune on one instrument.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::{
    arrange::{self, Fit},
    engrave::{self, Bar},
    fingering::{Fingered, Hand, finger_tune},
    fuller::{self, Level, Under},
    instrument::Instrument,
    theory::Chord,
    time::to_f64,
    tune::Tune,
};

/// A tune moved onto an instrument, with a place to play every note.
pub struct Placed {
    pub tune: Tune,
    pub fit: Fit,
    pub places: Vec<Fingered>,
    /// What is played under the melody, at the intermediate level.
    pub under: Vec<Under>,
}

#[derive(Serialize)]
pub struct Room {
    pub tune: Tune,
    pub fit: Fit,
    pub places: Vec<Fingered>,
    pub under: Vec<Under>,
    pub bars: Vec<Bar>,
    /// Chord shapes, a fret for each string from string 1.
    pub shapes: BTreeMap<String, Vec<Option<i32>>>,
    pub playing: Playing,
    pub hard_bars: Vec<HardBar>,
}

/// The tune in playing order, in quarter notes.
#[derive(Serialize)]
pub struct Playing {
    pub bar_length: f64,
    pub beat: f64,
    /// The written bar behind each played one.
    pub bars: Vec<usize>,
    pub notes: Vec<PlayedNote>,
    /// The notes under the melody. Their index is that of the `under` they belong to.
    pub under: Vec<PlayedNote>,
}

#[derive(Serialize)]
pub struct PlayedNote {
    pub index: usize,
    pub at: f64,
    pub dur: f64,
    pub pitch: i32,
}

#[derive(Serialize)]
pub struct HardBar {
    pub bar: usize,
    pub reason: String,
}

pub fn place(tune: &Tune, instrument: &Instrument, hand: Hand, level: Level) -> Placed {
    let (tune, fit) = arrange::fit(tune, instrument);
    let placed = match level {
        Level::Basic => finger_tune(&tune, instrument, hand).map(|places| (places, vec![])),
        Level::Intermediate => fuller::arrange(&tune, instrument, hand),
    };
    let (places, under) = placed.expect("a fitted tune is playable");
    Placed { tune, fit, places, under }
}

pub fn room(tune: &Tune, instrument: &Instrument, hand: Hand, level: Level) -> Room {
    let Placed { tune, fit, places, under } = place(tune, instrument, hand, level);
    let bars = engrave::engrave(&tune, instrument, &places, &under);
    let shapes = tune
        .chords
        .iter()
        .filter_map(|c| Some((c.symbol.clone(), instrument.chord_shape(&Chord::parse(&c.symbol)?)?)))
        .collect();
    let played = tune.unfold();
    let notes = played.melody.iter().map(|(index, n)| PlayedNote {
        index: *index,
        at: to_f64(n.at),
        dur: to_f64(n.dur),
        pitch: n.pitch,
    });
    let playing = Playing {
        bar_length: to_f64(tune.bar_length()),
        beat: to_f64(tune.beat()),
        notes: notes.collect(),
        under: fuller::unfold(&under, &tune)
            .iter()
            .map(|(index, _, n)| PlayedNote { index: *index, at: to_f64(n.at), dur: to_f64(n.dur), pitch: n.pitch })
            .collect(),
        bars: played.bars,
    };
    Room { hard_bars: hard_bars(&tune, &places), bars, shapes, playing, fit, places, under, tune }
}

/// The three bars most worth looping: where the hand moves most, then where the notes come fastest.
fn hard_bars(tune: &Tune, places: &[Fingered]) -> Vec<HardBar> {
    let mut moves = vec![0usize; tune.bar_count()];
    let mut stretch = vec![0i32; tune.bar_count()];
    let mut count = vec![0usize; tune.bar_count()];
    for (i, n) in tune.melody.iter().enumerate() {
        let bar = tune.bar_of(n.at);
        count[bar] += 1;
        if i > 0 && places[i].position != places[i - 1].position {
            moves[bar] += 1;
            stretch[bar] += (places[i].position - places[i - 1].position).abs();
        }
    }
    let mut order: Vec<usize> = (0..moves.len()).filter(|b| count[*b] > 0).collect();
    order.sort_by_key(|&b| std::cmp::Reverse((moves[b] * 4 + stretch[b] as usize, count[b])));
    // Repeated music is hard in the same way each time, so show it once.
    let mut seen: Vec<Vec<i32>> = Vec::new();
    order.retain(|&bar| {
        let content: Vec<i32> = tune.melody.iter().filter(|n| tune.bar_of(n.at) == bar).map(|n| n.pitch).collect();
        let new = !seen.contains(&content);
        seen.push(content);
        new
    });
    order
        .into_iter()
        .take(3)
        .map(|bar| {
            let reason = match moves[bar] {
                0 => format!("{} notes in one bar", count[bar]),
                1 => "The hand moves once".to_string(),
                n => format!("The hand moves {n} times"),
            };
            HardBar { bar, reason }
        })
        .collect()
}
