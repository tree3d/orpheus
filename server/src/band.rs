//! A background to practise over: YuE2 plays the chords as a band and leaves the melody to the player.

use serde::{Deserialize, Serialize};

use crate::{
    theory::Chord,
    time::{Q, whole},
    tune::{ChordAt, Note, Tune},
};

/// Who plays. Unlike in a solo recording, anything goes that isn't a lead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Band {
    Session,
    Strings,
    Cafe,
    Night,
    Film,
    /// Only what the player asks for.
    Own,
}

impl Band {
    fn sounds_like(self) -> &'static str {
        match self {
            Band::Session => "traditional folk session, strummed acoustic guitar chords, soft bodhran, upright bass, quiet fiddle holding long harmony notes",
            Band::Strings => "warm chamber strings, sustained cellos and violas, pizzicato double bass on the beat, gentle harp chords",
            Band::Cafe => "acoustic jazz trio, brushed drums, walking upright bass, soft piano chords",
            Band::Night => "mellow lo-fi, warm electric piano chords, soft drums, round bass, vinyl warmth",
            Band::Film => "cinematic orchestra, slow swelling strings, soft horns, deep drums keeping the pulse, harp",
            Band::Own => "",
        }
    }
}

pub fn style(tune: &Tune, band: Band, mood: &str) -> String {
    let beats = if tune.is_compound() { tune.tempo / 1.5 } else { tune.tempo };
    let mode = tune.key.mode.in_words();
    let words = [band.sounds_like(), mood.trim()].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(", ");
    format!(
        "Instrumental backing track, accompaniment only, no lead melody, {words}, steady pulse, {}/{}, {mode}, {beats:.0} BPM",
        tune.metre.0, tune.metre.1,
    )
}

/// The tune with its melody taken out. YuE2 always wants a line to play, so it gets a slow one made of the chords,
/// which keeps out of the way.
pub fn score(tune: &Tune) -> Tune {
    let chords = if tune.chords.is_empty() { guess_chords(tune) } else { tune.chords.clone() };
    let bar = tune.bar_length();
    // Half a bar where that is a whole number of beats.
    let step = if (bar / 2 / tune.beat()).is_integer() { bar / 2 } else { bar };
    let mut melody = Vec::new();
    let (mut at, mut last) = (whole(0), 64_i32);
    while at < tune.length() {
        let chord = chords.iter().rev().find(|c| c.at <= at && c.end() > at).and_then(|c| Chord::parse(&c.symbol));
        if let Some(chord) = chord {
            let classes = chord.pitch_classes();
            let sung = tune.melody.iter().find(|n| n.at <= at && n.end() > at).map(|n| n.pitch.rem_euclid(12));
            // The nearest note of the chord that moves and that the melody doesn't have.
            let pitch = (57_i32..=76)
                .filter(|p| classes.contains(&p.rem_euclid(12)) && *p != last)
                .min_by_key(|p| (p - last).abs() + if sung == Some(p.rem_euclid(12)) { 4 } else { 0 });
            if let Some(pitch) = pitch {
                melody.push(Note { at, dur: step, pitch });
                last = pitch;
            }
        }
        at += step;
    }
    Tune { melody, harmony: vec![], chords, ..tune.clone() }
}

/// For tunes without chords: in each bar, the chord of the key that shares most with the melody.
fn guess_chords(tune: &Tune) -> Vec<ChordAt> {
    let bar = tune.bar_length();
    let choices: Vec<(String, Vec<i32>)> = [0, 3, 4, 5, 2, 1, 6]
        .into_iter()
        .map(|degree| tune.key.triad(degree))
        .filter_map(|symbol| Chord::parse(&symbol).map(|c| (symbol, c.pitch_classes())))
        .collect();
    (0..tune.bar_count() as i64)
        .map(|b| {
            let from = bar * whole(b);
            let shared = |classes: &[i32]| -> Q {
                tune.melody
                    .iter()
                    .filter(|n| n.at < from + bar && n.end() > from && classes.contains(&n.pitch.rem_euclid(12)))
                    .map(|n| n.end().min(from + bar) - n.at.max(from))
                    .sum()
            };
            // On a tie the first wins, and the commonest chords come first.
            let (symbol, _) = choices.iter().rev().max_by_key(|(_, classes)| shared(classes)).expect("a key has chords");
            ChordAt { at: from, dur: bar, symbol: symbol.clone() }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        sketch::{Brief, Dance, sketch},
        theory::{Key, Mode},
    };

    #[test]
    fn keeps_the_bars_and_chords_but_not_the_melody() {
        for dance in [Dance::Jig, Dance::Reel, Dance::Waltz, Dance::Air] {
            let tune = sketch(&Brief { style: Default::default(), contrast: 0.5, instrument: None, dance, key: Key { tonic: "E".into(), mode: Mode::Dorian }, busy: 0.7, seed: 9 });
            let score = score(&tune);
            score.validate().unwrap();
            assert_eq!((&score.sections, &score.chords), (&tune.sections, &tune.chords));
            assert!(score.melody.len() <= tune.bar_count() * 2, "{dance:?}: too busy for a background");
        }
    }

    #[test]
    fn finds_chords_for_a_tune_without_any() {
        let mut tune = crate::tune::tests::small_jig();
        tune.key = Key { tonic: "A".into(), mode: Mode::Minor };
        tune.chords.clear();
        let bar = tune.bar_length();
        // One bar each of A minor, F, G and A minor, spelled out.
        let bars = [[57, 60, 64], [53, 57, 60], [55, 59, 62], [57, 60, 64]];
        tune.melody = (0..4)
            .flat_map(|b| (0..3).map(move |i| Note { at: bar * whole(b) + bar / 3 * i, dur: bar / 3, pitch: bars[b as usize][i as usize] }))
            .collect();
        let symbols: Vec<String> = score(&tune).chords.into_iter().map(|c| c.symbol).collect();
        assert_eq!(symbols, ["Am", "F", "G", "Am"]);
    }
}
