//! Which string, fret and finger to play each note with.
//!
//! Most notes can be played in several places, and most places with several fingers. This walks the melody once, keeping
//! the cheapest route to every way of playing each note, and so finds the cheapest route through the whole tune. What
//! costs effort is what players avoid: sliding one finger from fret to fret, above all the little finger, stretching,
//! and moving the hand while it is busy. Fast notes make all of it harder, and an open string gives the hand time.

use serde::{Deserialize, Serialize};

use crate::{
    instrument::Instrument,
    time::to_f64,
    tune::Tune,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Hand {
    /// Go wherever is cheapest.
    #[default]
    Free,
    /// Stay at the nut unless a note can't be played there.
    Home,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct Fingered {
    /// 0 is string 1, the first in the instrument's list.
    pub string: usize,
    pub fret: i32,
    /// 0 for an open string, otherwise 1 (index) to 4 (little).
    pub finger: u8,
    /// The fret under the first finger.
    pub position: i32,
}

/// One way to play a note, and the cheapest route to it.
pub struct Way {
    pub place: Fingered,
    /// What it costs by itself.
    pub here: f64,
    cost: f64,
    from: usize,
}

/// Seconds a note lasts when nobody says: a quick eighth.
const QUICK: f64 = 0.25;

/// Fingers a tune at its own speed.
pub fn finger_tune(tune: &Tune, instrument: &Instrument, hand: Hand) -> Option<Vec<Fingered>> {
    let mut notes: Vec<(i32, f64)> = Vec::with_capacity(tune.melody.len());
    for (i, n) in tune.melody.iter().enumerate() {
        let until = tune.melody.get(i + 1).map_or(n.end(), |next| next.at);
        notes.push((n.pitch, to_f64(until - n.at) * 60.0 / tune.tempo));
    }
    walk(&notes, instrument, hand)
}

/// Fingers a row of quick notes. `None` when some note is off the instrument.
pub fn finger(pitches: &[i32], instrument: &Instrument, hand: Hand) -> Option<Vec<Fingered>> {
    walk(&pitches.iter().map(|p| (*p, QUICK)).collect::<Vec<_>>(), instrument, hand)
}

/// Every way to play a pitch. An open string leaves the hand free to be anywhere.
pub fn ways(pitch: i32, instrument: &Instrument, hand: Hand) -> Vec<Way> {
    let mut all = Vec::new();
    for (string, open) in instrument.strings.iter().enumerate() {
        let fret = pitch - open;
        if !(0..=instrument.max_fret).contains(&fret) {
            continue;
        }
        let mut add = |finger: u8, position: i32, strain: f64| {
            let away = if hand == Hand::Home && position > instrument.first_position { 6.0 } else { 0.0 };
            // The little finger is the weakest, so the others go first.
            let weak = if finger == 4 { 0.12 } else { 0.0 };
            let here = 0.05 * f64::from(fret) + 0.05 * f64::from((position - instrument.first_position).max(0)) + strain + weak + away;
            all.push(Way { place: Fingered { string, fret, finger, position }, here, cost: f64::MAX, from: 0 });
        };
        if fret == 0 {
            (1..=instrument.max_fret).for_each(|position| add(0, position, 0.0));
        } else {
            for &(finger, above, strain) in &instrument.reach {
                if fret - above >= 1 {
                    add(finger, fret - above, strain);
                }
            }
        }
    }
    all
}

/// The effort of getting from one note to the next, at the speed of a quick eighth.
pub fn effort(a: &Fingered, b: &Fingered) -> f64 {
    let moved = f64::from((a.position - b.position).abs());
    let skipped = a.string.abs_diff(b.string).saturating_sub(1) as f64;
    let shift = if moved > 0.0 { 0.5 + 0.4 * moved } else { 0.0 };
    let across = 0.15 * skipped;
    if a.finger == 0 || b.finger == 0 {
        // The hand can move while a string rings by itself.
        return 0.45 * shift + across;
    }
    let frets = f64::from((a.fret - b.fret).abs());
    if a.finger != b.finger {
        // On one fret and string, changing fingers is work for nothing.
        let swap = if a.string == b.string && a.fret == b.fret { 0.8 } else { 0.0 };
        // Out of order, one finger has to climb over the other.
        let crossed = (a.finger < b.finger) != (a.fret < b.fret) && a.fret != b.fret;
        return shift + across + swap + if crossed { 0.6 } else { 0.0 };
    }
    let weak = match a.finger {
        4 => 1.2,
        3 => 0.5,
        _ => 0.0,
    };
    match (a.string == b.string, a.fret == b.fret) {
        (true, true) => shift,
        // Lying flat over two neighbouring strings, or hopping across.
        (false, true) => shift + 0.35 + 0.5 * weak + 0.4 * skipped,
        // A slide. The hand goes along with it, so that isn't counted twice.
        (true, false) => 1.2 + 0.25 * frets + weak + if (moved - frets).abs() < 0.5 { 0.0 } else { shift },
        (false, false) => 1.2 + 0.25 * frets + weak + shift + across,
    }
}

/// The less time there is for a change, the harder it gets.
pub fn haste(seconds: f64) -> f64 {
    (QUICK / seconds.max(0.01)).clamp(0.45, 1.6)
}

fn walk(notes: &[(i32, f64)], instrument: &Instrument, hand: Hand) -> Option<Vec<Fingered>> {
    let mut table: Vec<Vec<Way>> = Vec::with_capacity(notes.len());
    for (i, (pitch, _)) in notes.iter().enumerate() {
        let mut row = ways(*pitch, instrument, hand);
        if row.is_empty() {
            return None;
        }
        // The less time the note before leaves, the harder the change.
        let haste = if i > 0 { haste(notes[i - 1].1) } else { 1.0 };
        for way in &mut row {
            let Some(before) = table.last() else {
                way.cost = way.here;
                continue;
            };
            for (from, last) in before.iter().enumerate() {
                let cost = last.cost + way.here + haste * effort(&last.place, &way.place);
                if cost < way.cost {
                    (way.cost, way.from) = (cost, from);
                }
            }
        }
        table.push(row);
    }
    let Some(last) = table.last() else { return Some(vec![]) };
    let mut state = (0..last.len()).min_by(|a, b| last[*a].cost.total_cmp(&last[*b].cost))?;
    let mut route = Vec::with_capacity(notes.len());
    for row in table.iter().rev() {
        route.push(row[state].place);
        state = row[state].from;
    }
    route.reverse();
    Some(route)
}

/// Whether one finger has to go straight from one fret to another.
pub fn slides(a: &Fingered, b: &Fingered) -> bool {
    a.finger != 0 && a.finger == b.finger && a.fret != b.fret
}

/// How badly a fingered tune lies under the hand, per note. Real tunes mostly give less than 0.1 in first position.
/// It counts frets beyond the fifth, moves of the hand, fingers sliding from fret to fret, and staying on one string for
/// long, which is what a tune does when it is placed too high.
pub fn awkwardness(places: &[Fingered]) -> f64 {
    let high: f64 = places.iter().map(|p| 0.15 * f64::from((p.fret - 5).max(0))).sum();
    let pairs = || places.windows(2).map(|w| (&w[0], &w[1]));
    let moves: f64 = pairs().filter(|(a, b)| a.position != b.position).map(|(a, b)| if a.finger == 0 || b.finger == 0 { 0.4 } else { 1.0 }).sum();
    let sliding: f64 = pairs().filter(|(a, b)| slides(a, b)).map(|(a, _)| if a.finger == 4 { 2.0 } else { 1.0 }).sum();
    let stuck: f64 = places.chunk_by(|a, b| a.string == b.string).map(|run| 0.25 * run.len().saturating_sub(8) as f64).sum();
    (high + moves + sliding + stuck) / places.len().max(1) as f64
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
    fn the_little_finger_does_not_slide() {
        // A bar that a player sent in: B flat, G, A flat, F, C. It had the little finger go from fret 5 to 6.
        let on = find("octave-mandolin").unwrap();
        let places = finger(&[58, 55, 56, 53, 48, 60], on, Hand::Free).unwrap();
        assert_eq!(places.iter().map(|p| p.fret).collect::<Vec<_>>(), [1, 5, 6, 3, 5, 3]);
        assert_eq!(places.iter().map(|p| p.finger).collect::<Vec<_>>()[1..3], [3, 4]);
        // Up and down every half step that first position has, on every instrument.
        for instrument in all() {
            let up: Vec<i32> = (instrument.strings[2]..instrument.strings[0] + 5).collect();
            let run: Vec<i32> = up.iter().chain(up.iter().rev()).copied().collect();
            let places = finger(&run, instrument, Hand::Free).unwrap();
            let little = places.windows(2).filter(|w| slides(&w[0], &w[1]) && w[0].finger == 4).count();
            assert_eq!(little, 0, "{}", instrument.id);
        }
    }

    #[test]
    fn moves_the_hand_while_a_string_rings_open() {
        // Two ways up to a high note on a guitar: the open string in between is the time to go.
        let guitar = find("classical-guitar").unwrap();
        let places = finger(&[65, 67, 64, 74, 76, 77], guitar, Hand::Free).unwrap();
        let moves: Vec<bool> = places.windows(2).map(|w| w[0].position != w[1].position && w[0].finger != 0 && w[1].finger != 0).collect();
        assert!(!moves.contains(&true), "{places:?}");
    }

    #[test]
    fn says_when_a_note_is_off_the_instrument() {
        assert!(finger(&[20], find("ukulele").unwrap(), Hand::Free).is_none());
    }
}
