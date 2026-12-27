//! Which string, fret and finger to play each note with.
//!
//! Most notes can be played in several places. This walks the melody once, keeping the cheapest route to
//! every (string, hand position) pair, and so finds the cheapest route through the whole tune. The notes are
//! always right; the comfort weights are guesses that no player has reviewed yet.

use serde::{Deserialize, Serialize};

use crate::instrument::Instrument;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Hand {
    /// Go wherever is cheapest.
    #[default]
    Free,
    /// Stay at the nut unless a note can't be played there.
    Home,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Fingered {
    /// 0 is string 1, the first in the instrument's list.
    pub string: usize,
    pub fret: i32,
    /// 0 for an open string, otherwise 1 (index) to 4 (little).
    pub finger: u8,
    /// The fret under the first finger.
    pub position: i32,
}

#[derive(Clone, Copy)]
struct Step {
    cost: f64,
    from: usize,
}

/// `None` when some note is off the instrument.
pub fn finger(pitches: &[i32], instrument: &Instrument, hand: Hand) -> Option<Vec<Fingered>> {
    if pitches.is_empty() {
        return Some(vec![]);
    }
    let positions = instrument.max_fret as usize;
    let index = |string: usize, position: usize| string * positions + position - 1;
    let states = instrument.strings.len() * positions;
    let leaving_home = if hand == Hand::Home { 6.0 } else { 0.0 };

    let mut table: Vec<Vec<Option<Step>>> = Vec::with_capacity(pitches.len());
    for &pitch in pitches {
        let mut row = vec![None; states];
        for (string, open) in instrument.strings.iter().enumerate() {
            let fret = pitch - open;
            if !(0..=instrument.max_fret).contains(&fret) {
                continue;
            }
            for position in 1..=positions {
                let place = position as i32;
                if fret > 0 && !(place..=place + instrument.span).contains(&fret) {
                    continue;
                }
                let here = 0.08 * f64::from(fret)
                    + 0.05 * f64::from(place)
                    + if position > 1 { leaving_home } else { 0.0 };
                let step = match table.last() {
                    None => Some(Step { cost: here, from: 0 }),
                    Some(before) => before
                        .iter()
                        .enumerate()
                        .filter_map(|(from, step)| {
                            let (last_string, last_position) = (from / positions, from % positions + 1);
                            let moved = last_position.abs_diff(position) as f64;
                            let skipped = last_string.abs_diff(string).saturating_sub(1) as f64;
                            let shift = if moved > 0.0 { 1.5 + 0.5 * moved } else { 0.0 };
                            Some(Step { cost: (*step)?.cost + here + shift + 0.15 * skipped, from })
                        })
                        .min_by(|a, b| a.cost.total_cmp(&b.cost)),
                };
                row[index(string, position)] = step;
            }
        }
        table.push(row);
    }

    let last = table.last()?;
    let mut state = (0..states).filter(|s| last[*s].is_some()).min_by(|a, b| {
        let cost = |s: &usize| last[*s].map_or(f64::MAX, |step| step.cost);
        cost(a).total_cmp(&cost(b))
    })?;

    let mut route = Vec::with_capacity(pitches.len());
    for (row, &pitch) in table.iter().zip(pitches).rev() {
        let (string, position) = (state / positions, (state % positions + 1) as i32);
        let fret = pitch - instrument.strings[string];
        let finger = if fret == 0 { 0 } else { instrument.fingers[(fret - position) as usize] };
        route.push(Fingered { string, fret, finger, position });
        state = row[state]?.from;
    }
    route.reverse();
    Some(route)
}

/// How badly a fingered tune lies under the hand, per note. Real tunes mostly give less than 0.1 in first position.
/// It counts frets beyond the fifth, moves of the hand, and staying on one string for long, which is what a tune does
/// when it is placed too high.
pub fn awkwardness(places: &[Fingered]) -> f64 {
    let high: f64 = places.iter().map(|p| 0.15 * f64::from((p.fret - 5).max(0))).sum();
    let moves = places.windows(2).filter(|w| w[0].position != w[1].position).count() as f64;
    let stuck: f64 = places.chunk_by(|a, b| a.string == b.string).map(|run| 0.25 * run.len().saturating_sub(8) as f64).sum();
    (high + moves + stuck) / places.len().max(1) as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instrument::{all, find};

    #[test]
    fn every_note_is_the_pitch_asked_for() {
        for instrument in all() {
            let pitches: Vec<i32> = (instrument.lowest()..=instrument.highest())
                .filter(|p| instrument.strings.iter().any(|s| (0..=instrument.max_fret).contains(&(p - s))))
                .collect();
            for hand in [Hand::Free, Hand::Home] {
                for (f, p) in finger(&pitches, instrument, hand).unwrap().iter().zip(&pitches) {
                    assert_eq!(instrument.strings[f.string] + f.fret, *p);
                    assert!(f.fret == 0 || (1..=4).contains(&f.finger));
                }
            }
        }
    }

    #[test]
    fn stays_at_the_nut_for_an_easy_scale() {
        let guitar = find("classical-guitar").unwrap();
        let scale = [45, 47, 48, 50, 52, 53, 55, 57];
        assert!(finger(&scale, guitar, Hand::Free).unwrap().iter().all(|f| f.position == 1));
    }

    #[test]
    fn says_when_a_note_is_off_the_instrument() {
        assert!(finger(&[20], find("ukulele").unwrap(), Hand::Free).is_none());
    }
}
