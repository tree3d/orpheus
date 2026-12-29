//! The intermediate level: the same melody with a bass and easy chord notes under it, to play alone.
//!
//! The aim is one pose of the hand for as long as possible. So this looks for the melody's fingering and for what goes
//! under it together, note by note, keeping the best few hundred ways of getting there. Under the main beats it wants a
//! bass that follows the chords, and then one or two notes to fill the chord. It likes open strings best, because they
//! ring by themselves and leave the fingers where they are, then fingers that are already down. Whatever needs a
//! stretch, or a fourth finger, is left out: a thinner chord is better than a hard one. Where the melody holds a long
//! note, the strings of the same pose move on underneath.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{
    fingering::{Fingered, Hand, effort, finger_tune, haste, ways},
    instrument::Instrument,
    theory::Chord,
    time::{Q, floor_to, to_f64, whole},
    tune::{Note, Tune},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// The melody alone.
    #[default]
    Basic,
    /// With a bass and easy chords.
    Intermediate,
}

/// Notes to pluck together, apart from the melody.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Under {
    #[serde(with = "crate::time")]
    pub at: Q,
    /// How long it is written: to the next of these, or to the end of the bar.
    #[serde(with = "crate::time")]
    pub dur: Q,
    /// Lowest first.
    pub notes: Vec<UnderNote>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct UnderNote {
    pub pitch: i32,
    pub place: Fingered,
    /// How long it rings: until its string or its finger is needed again.
    #[serde(with = "crate::time")]
    pub rings: Q,
}

/// Pressed notes at once, the melody's included, and the most strain that is still easy.
const FINGERS: usize = 3;
const EASY: f64 = 0.3;
/// How many ways of getting to a note are kept, and how many ways of playing it are tried from each.
const PATHS: usize = 140;
const CHOICES: usize = 70;

/// One way to play a melody note with something under it.
struct Choice {
    melody: Fingered,
    under: Vec<Fingered>,
    /// Effort by itself, less what the notes are worth there.
    cost: f64,
    /// The lowest pitch under the melody.
    bass: Option<i32>,
}

#[derive(Clone)]
struct Path {
    cost: f64,
    melody: Fingered,
    /// Notes of the pose that are still down or ringing.
    held: Vec<Fingered>,
    bass: Option<i32>,
    from: usize,
    choice: usize,
}

struct Moment<'a> {
    chord: &'a Chord,
    /// How much this beat calls for a bass, from 0 to 1.
    weight: f64,
    changes: bool,
}

/// The melody's places and what goes under it. `None` when some note is off the instrument.
pub fn arrange(tune: &Tune, instrument: &Instrument, hand: Hand) -> Option<(Vec<Fingered>, Vec<Under>)> {
    if tune.chords.is_empty() || tune.melody.is_empty() {
        return Some((finger_tune(tune, instrument, hand)?, vec![]));
    }
    let chords: Vec<(Q, Q, Chord)> = tune.chords.iter().filter_map(|c| Some((c.at, c.end(), Chord::parse(&c.symbol)?))).collect();
    let chord_at = |at: Q| chords.iter().find(|c| c.0 <= at && at < c.1);
    let moment = |at: Q| {
        let weight = weight(tune, at);
        let (from, _, chord) = chord_at(at)?;
        let changes = *from == at;
        (weight > 0.0 || changes).then_some(Moment { chord, weight: if changes { 1.0 } else { weight }, changes })
    };
    let seconds = |length: Q| to_f64(length) * 60.0 / tune.tempo;

    let mut table: Vec<Vec<Path>> = Vec::with_capacity(tune.melody.len());
    let mut chosen: Vec<Vec<Choice>> = Vec::with_capacity(tune.melody.len());
    for (i, note) in tune.melody.iter().enumerate() {
        let choices = choices(note.pitch, moment(note.at).as_ref(), instrument, hand);
        if choices.is_empty() {
            return None;
        }
        let hurry = if i > 0 { haste(seconds(note.at - tune.melody[i - 1].at)) } else { 1.0 };
        let new_chord = chord_at(note.at).is_some_and(|c| c.0 == note.at);
        // Of all paths that end in the same pose, only the best is worth going on with.
        let mut best: HashMap<(Fingered, Vec<Fingered>), Path> = HashMap::new();
        let start = [Path { cost: 0.0, melody: choices[0].melody, held: vec![], bass: None, from: 0, choice: 0 }];
        let before: &[Path] = table.last().map_or(&start, |row| row);
        for (from, path) in before.iter().enumerate() {
            for (c, choice) in choices.iter().enumerate() {
                let step = if i > 0 { hurry * change(path, choice) } else { 0.0 };
                let cost = path.cost + choice.cost + step + bass_line(path.bass, choice, new_chord);
                let held = still_held(path, choice, i == 0);
                let next = Path { cost, melody: choice.melody, held: held.clone(), bass: choice.bass.or(path.bass), from, choice: c };
                best.entry((choice.melody, held)).and_modify(|p| if cost < p.cost { *p = next.clone() }).or_insert(next);
            }
        }
        let mut row: Vec<Path> = best.into_values().collect();
        // A hash map has no order of its own, and the same tune must always come out the same.
        row.sort_by(|a, b| a.cost.total_cmp(&b.cost).then_with(|| (a.from, a.choice).cmp(&(b.from, b.choice))));
        row.truncate(PATHS);
        table.push(row);
        chosen.push(choices);
    }

    let mut state = 0;
    let mut places = Vec::with_capacity(tune.melody.len());
    let mut plucked: Vec<(Q, Vec<Fingered>)> = Vec::new();
    // What is still held during each melody note.
    let mut poses: Vec<Vec<Fingered>> = Vec::with_capacity(tune.melody.len());
    for (i, row) in table.iter().enumerate().rev() {
        let path = &row[state];
        let choice = &chosen[i][path.choice];
        places.push(choice.melody);
        poses.push(path.held.clone());
        if !choice.under.is_empty() {
            plucked.push((tune.melody[i].at, choice.under.clone()));
        }
        state = path.from;
    }
    places.reverse();
    poses.reverse();
    plucked.reverse();
    move_on(tune, instrument, &places, &poses, &mut plucked, &moment);
    Some((places.clone(), written(tune, instrument, &places, &poses, plucked)))
}

/// How much a moment calls for something under it: most at the start of a bar, less on the other main beats, and on the
/// small beats only when they are slow.
fn weight(tune: &Tune, at: Q) -> f64 {
    let in_bar = at - floor_to(at, tune.bar_length());
    if in_bar == whole(0) {
        return 1.0;
    }
    let beat = tune.beat();
    if !(in_bar / beat).is_integer() {
        return 0.0;
    }
    let slow = to_f64(beat) * 60.0 / tune.tempo >= 0.55;
    let main = tune.is_compound() || (tune.metre.0.is_multiple_of(2) && (in_bar / (tune.bar_length() / 2)).is_integer());
    match (main, slow) {
        (true, _) => 0.7,
        (false, true) => 0.4,
        (false, false) => 0.0,
    }
}

/// Every good way to play a note, with nothing under it or with as much as the hand can easily hold.
fn choices(pitch: i32, moment: Option<&Moment>, instrument: &Instrument, hand: Hand) -> Vec<Choice> {
    let mut all: Vec<Choice> = Vec::new();
    for way in ways(pitch, instrument, hand) {
        all.push(Choice { melody: way.place, under: vec![], cost: way.here, bass: None });
        let Some(moment) = moment else { continue };
        let tones = moment.chord.pitch_classes();
        // What every lower string could add from here.
        let strings: Vec<Vec<(Fingered, f64)>> = (way.place.string + 1..instrument.strings.len())
            .map(|string| {
                let open = instrument.strings[string];
                let mut found = Vec::new();
                let mut add = |fret: i32, finger: u8, strain: f64| {
                    let sounds = open + fret;
                    if sounds <= pitch - 3 && tones.contains(&sounds.rem_euclid(12)) && fret <= instrument.max_fret {
                        found.push((Fingered { string, fret, finger, position: way.place.position }, strain));
                    }
                };
                add(0, 0, 0.0);
                for &(finger, above, strain) in instrument.reach.iter().filter(|r| r.2 <= EASY) {
                    add(way.place.position + above, finger, strain);
                }
                found
            })
            .collect();
        let mut partial: Vec<Vec<(Fingered, f64)>> = vec![vec![]];
        for (skip, options) in strings.iter().enumerate() {
            let mut longer = Vec::new();
            for under in &partial {
                // A pick has to cross every string on its way, so it can't leave one out.
                if instrument.pick && under.len() != skip {
                    continue;
                }
                for option in options {
                    if under.len() < 2 && fits(way.place, under, option.0) {
                        longer.push(under.iter().copied().chain([*option]).collect::<Vec<_>>());
                    }
                }
            }
            for under in &longer {
                if let Some(choice) = judged(&way.place, way.here, under, moment, instrument) {
                    all.push(choice);
                }
            }
            partial.extend(longer);
        }
    }
    all.sort_by(|a, b| a.cost.total_cmp(&b.cost));
    // Some plain ways always stay, so that a run through the melody never gets stuck.
    let mut plain = 0;
    let mut full = 0;
    all.retain(|c| {
        let count = if c.under.is_empty() { &mut plain } else { &mut full };
        *count += 1;
        *count <= CHOICES / 2
    });
    all
}

/// Whether a hand can add a note to what it holds.
fn fits(melody: Fingered, under: &[(Fingered, f64)], new: Fingered) -> bool {
    if new.fret == 0 {
        return true;
    }
    let pressed = || std::iter::once(melody).chain(under.iter().map(|u| u.0)).filter(|p| p.fret > 0);
    pressed().count() < FINGERS
        && pressed().all(|p| match p.fret.cmp(&new.fret) {
            std::cmp::Ordering::Less => p.finger < new.finger,
            std::cmp::Ordering::Greater => p.finger > new.finger,
            // One finger can lie flat over neighbouring strings.
            std::cmp::Ordering::Equal => p.finger != new.finger || p.string.abs_diff(new.string) == 1,
        })
}

fn judged(melody: &Fingered, here: f64, under: &[(Fingered, f64)], moment: &Moment, instrument: &Instrument) -> Option<Choice> {
    let pitch = |p: &Fingered| instrument.strings[p.string] + p.fret;
    let top = pitch(melody);
    // Half a step against the melody, in any octave, is a wrong note to most ears.
    if under.iter().any(|(p, _)| matches!((top - pitch(p)).rem_euclid(12), 1 | 11)) {
        return None;
    }
    let bass = under.iter().map(|(p, _)| pitch(p)).min()?;
    let root = moment.chord.root();
    let place = moment.chord.intervals.iter().position(|i| (root + i - bass).rem_euclid(12) == 0).unwrap_or(3);
    // The bass says which chord it is, so a new chord wants its root. After that the others make a line.
    let wrong = if moment.changes { [0.0, 0.35, 0.5, 0.8] } else { [0.1, 0.1, 0.05, 0.4] }[place.min(3)];
    let worth = moment.weight * (1.7 + if under.len() > 1 { 0.6 } else { 0.0 } - wrong) - if top - bass < 7 { 0.25 } else { 0.0 };
    let mut work = 0.0;
    for (i, (p, strain)) in under.iter().enumerate() {
        work += match p.fret {
            // An open string costs nothing, rings on, and leaves the finger free.
            0 => -0.15,
            _ => 0.4 + strain + if p.finger == 4 { 0.25 } else { 0.0 },
        };
        let flat = std::iter::once(melody).chain(under[..i].iter().map(|u| &u.0)).any(|q| q.finger == p.finger && p.fret > 0);
        work += if flat { 0.15 } else { 0.0 };
    }
    Some(Choice { melody: *melody, under: under.iter().map(|u| u.0).collect(), cost: here + work - worth, bass: Some(bass) })
}

/// The effort of changing from one pose to the next.
fn change(path: &Path, to: &Choice) -> f64 {
    // With a chord to hold as well, the melody has less room for awkward ways.
    let mut cost = 1.4 * effort(&path.melody, &to.melody);
    let moved = path.melody.position != to.melody.position;
    let pressed = path.held.iter().filter(|h| h.fret > 0);
    if moved && pressed.clone().count() > 0 {
        // An open melody string doesn't free a hand that is holding a chord.
        cost += 0.8;
    }
    for note in to.under.iter().filter(|u| u.fret > 0) {
        if !moved && path.held.contains(note) {
            cost -= 0.35;
        } else if path.melody.finger == note.finger && path.melody != *note {
            cost += 0.6 + 0.1 * f64::from((path.melody.fret - note.fret).abs());
        } else if let Some(h) = pressed.clone().find(|h| h.finger == note.finger) {
            cost += 0.3 + 0.1 * f64::from((h.fret - note.fret).abs());
        }
    }
    if to.under.is_empty() {
        // The melody takes a finger or a string away from the pose.
        cost += 0.3 * pressed.filter(|h| clashes(h, &to.melody)).count() as f64;
    }
    cost
}

fn clashes(held: &Fingered, melody: &Fingered) -> bool {
    let same_spot = held.string == melody.string && held.fret == melody.fret;
    let hand_left = held.fret > 0 && held.position != melody.position;
    let finger_taken = held.fret > 0 && held.finger == melody.finger;
    (held.string == melody.string && !same_spot) || hand_left || finger_taken
}

fn still_held(path: &Path, choice: &Choice, first: bool) -> Vec<Fingered> {
    let mut held: Vec<Fingered> = if !choice.under.is_empty() {
        choice.under.clone()
    } else if first {
        vec![]
    } else {
        path.held.iter().filter(|h| !clashes(h, &choice.melody)).copied().collect()
    };
    // An open string is the same wherever the hand is.
    held.iter_mut().filter(|h| h.fret == 0).for_each(|h| h.position = 1);
    held.sort_by_key(|h| h.string);
    held
}

/// A bass is a voice too: it likes to move by step, or stay with its chord, and not to say the same note for ever.
fn bass_line(before: Option<i32>, choice: &Choice, new_chord: bool) -> f64 {
    let (Some(before), Some(bass)) = (before, choice.bass) else { return 0.0 };
    match (bass - before).abs() {
        0 => if new_chord { 0.05 } else { 0.25 },
        1..=2 => -0.2,
        3..=7 => 0.0,
        _ => 0.15,
    }
}

/// Under a long melody note, the pose goes on alone: other strings of it, one at a time, on the beats that would stay
/// empty.
fn move_on<'a>(
    tune: &Tune,
    instrument: &Instrument,
    places: &[Fingered],
    poses: &[Vec<Fingered>],
    plucked: &mut Vec<(Q, Vec<Fingered>)>,
    moment: &impl Fn(Q) -> Option<Moment<'a>>,
) {
    let beat = tune.beat();
    let pitch = |p: &Fingered| instrument.strings[p.string] + p.fret;
    let mut added: Vec<(Q, Vec<Fingered>)> = Vec::new();
    for (i, note) in tune.melody.iter().enumerate() {
        let mut at = floor_to(note.at, beat) + beat;
        let mut turn = 0;
        while at < note.end() {
            // On these beats a chord may have changed under the held note, so ask again what belongs to it.
            let chord = moment(at).or_else(|| moment(floor_to(at, tune.bar_length()))).map(|m| m.chord.clone());
            let chord = tune.chords.iter().find(|c| c.at <= at && at < c.end()).and_then(|c| Chord::parse(&c.symbol)).or(chord);
            if let Some(chord) = chord {
                let tones = chord.pitch_classes();
                // The melody only rings by now, so an open string above it may answer too.
                let free = |s: &usize| *s != places[i].string && !poses[i].iter().any(|h| h.string == *s);
                let open = (0..instrument.strings.len()).filter(free).map(|string| Fingered { string, fret: 0, finger: 0, position: places[i].position });
                let mut can: Vec<Fingered> = poses[i].iter().copied().chain(open).collect();
                can.retain(|p| tones.contains(&pitch(p).rem_euclid(12)) && (pitch(p) - pitch(&places[i])).abs() >= 3);
                // In a drama height means tension, so nothing may lie above the melody.
                can.retain(|p| tune.dynamics.is_empty() || pitch(p) < pitch(&places[i]));
                can.sort_by_key(|p| std::cmp::Reverse(pitch(p)));
                // From the top of the pose down to its bass, and round again.
                // One note alone would only hammer, so it leaves every other beat empty.
                if can.len() > 1 || (can.len() == 1 && turn % 2 == 1) {
                    added.push((at, vec![can[turn % can.len()]]));
                }
            }
            turn += 1;
            at += beat;
        }
    }
    plucked.extend(added);
    plucked.sort_by_key(|p| p.0);
}

fn written(tune: &Tune, instrument: &Instrument, places: &[Fingered], poses: &[Vec<Fingered>], plucked: Vec<(Q, Vec<Fingered>)>) -> Vec<Under> {
    let bar = tune.bar_length();
    let starts: Vec<Q> = plucked.iter().map(|p| p.0).collect();
    let mut out = Vec::with_capacity(plucked.len());
    for (n, (at, notes)) in plucked.iter().enumerate() {
        let bar_end = floor_to(*at, bar) + bar;
        let hush = tune.hush_after(*at);
        let dur = starts.get(n + 1).map_or(bar_end, |next| (*next).min(bar_end)).min(hush.unwrap_or(bar_end)) - at;
        let ring = |place: &Fingered| {
            // Until the string is plucked again, or the finger has to leave, or two bars have gone by.
            let again = plucked[n + 1..].iter().find(|(_, others)| others.iter().any(|o| o.string == place.string)).map(|p| p.0);
            let gone = tune.melody.iter().zip(places).zip(poses).find(|((m, p), pose)| {
                m.at > *at && (p.string == place.string || (place.fret > 0 && !pose.iter().any(|h| h.string == place.string && h.fret == place.fret)))
            });
            // An open string of the old chord would blur a new one.
            let chord = tune.chords.iter().find(|c| c.at > *at).map(|c| c.at);
            let chord_end = if place.fret == 0 { chord } else { None };
            [again, gone.map(|g| g.0.0.at), chord_end, hush, Some(at + bar * 2), Some(tune.length())].into_iter().flatten().min().unwrap_or(bar_end) - at
        };
        let mut notes: Vec<UnderNote> =
            notes.iter().map(|p| UnderNote { pitch: instrument.strings[p.string] + p.fret, place: *p, rings: ring(p) }).collect();
        notes.sort_by_key(|n| n.pitch);
        out.push(Under { at: *at, dur, notes });
    }
    out
}

/// Every note of these as it is played, with the repeats: its index, its place, and when and how long it sounds.
pub fn unfold(under: &[Under], tune: &Tune) -> Vec<(usize, Fingered, Note)> {
    let flat: Vec<(usize, Fingered, Note)> = under
        .iter()
        .enumerate()
        .flat_map(|(i, u)| u.notes.iter().map(move |n| (i, n.place, Note { at: u.at, dur: n.rings, pitch: n.pitch })))
        .collect();
    let line = Tune { melody: flat.iter().map(|f| f.2).collect(), harmony: vec![], chords: vec![], ..tune.clone() };
    line.unfold().melody.into_iter().map(|(i, note)| (flat[i].0, flat[i].1, note)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        abc, instrument,
        sketch::{Brief, Dance},
        style::{self, Style},
        theory::{Key, Mode},
        time::q,
    };

    fn tunes() -> Vec<Tune> {
        let starters = [include_str!("../starters/greensleeves.abc"), include_str!("../starters/the-kesh.abc"), include_str!("../starters/ode-to-joy.abc")];
        let sketch = |(style, dance, mode, seed)| {
            let key = Key { tonic: "D".into(), mode };
            let instrument = Some("octave-mandolin".into());
            style::compose(&Brief { style, dance, key, busy: 0.5, contrast: 0.5, seed, instrument }).unwrap()
        };
        let sketches = [
            (Style::Folk, Dance::Air, Mode::Minor, 1),
            (Style::Folk, Dance::Reel, Mode::Dorian, 2),
            (Style::Baroque, Dance::Prelude, Mode::Minor, 3),
            (Style::Baroque, Dance::Gavotte, Mode::Major, 4),
        ];
        starters.iter().map(|s| abc::read(s).unwrap()).chain(sketches.into_iter().map(sketch)).collect()
    }

    /// What sounds or is held at each strum, checked against what a hand can do.
    #[test]
    fn everything_under_the_melody_can_be_played() {
        for instrument in instrument::all() {
            for tune in tunes() {
                let (tune, _) = crate::arrange::fit(&tune, instrument);
                let (places, under) = arrange(&tune, instrument, Hand::Free).unwrap();
                let name = format!("{} on {}", tune.title, instrument.id);
                assert_eq!(places.len(), tune.melody.len());
                assert!(under.windows(2).all(|w| w[0].at + w[0].dur <= w[1].at), "{name}");
                for u in &under {
                    let sounding = tune.melody.iter().zip(&places).find(|(n, _)| n.at <= u.at && u.at < n.end());
                    let (note, melody) = sounding.unwrap_or_else(|| panic!("{name}: nothing to be under"));
                    let chord = tune.chords.iter().find(|c| c.at <= u.at && u.at < c.end()).unwrap();
                    let tones = Chord::parse(&chord.symbol).unwrap().pitch_classes();
                    let mut hand: Vec<Fingered> = u.notes.iter().map(|n| n.place).collect();
                    for n in &u.notes {
                        assert_eq!(instrument.strings[n.place.string] + n.place.fret, n.pitch, "{name}");
                        assert!(tones.contains(&n.pitch.rem_euclid(12)), "{name}: {} isn't in {}", n.pitch, chord.symbol);
                        assert!(n.place.string != melody.string, "{name}");
                        assert!(n.pitch < note.pitch || note.at < u.at, "{name}: the melody stays on top");
                        assert!(n.rings > whole(0));
                    }
                    if instrument.pick && note.at == u.at {
                        let strings: Vec<usize> = hand.iter().map(|p| p.string).collect();
                        assert!((melody.string + 1..=*strings.iter().max().unwrap()).all(|s| strings.contains(&s)), "{name}: a pick can't jump a string");
                    }
                    hand.push(*melody);
                    let pressed: Vec<&Fingered> = hand.iter().filter(|p| p.fret > 0).collect();
                    assert!(pressed.len() <= FINGERS, "{name}");
                    for a in &pressed {
                        for b in &pressed {
                            assert!(a.fret >= b.fret || a.finger < b.finger, "{name}: crossed fingers at {}", u.at);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_new_bar_mostly_gets_a_bass_and_the_hand_mostly_stays() {
        for id in ["octave-mandolin", "classical-guitar"] {
            let on = instrument::find(id).unwrap();
            let (mut bars, mut basses, mut moves, mut open, mut notes) = (0, 0, 0, 0, 0);
            for tune in tunes() {
                let (tune, _) = crate::arrange::fit(&tune, on);
                let (places, under) = arrange(&tune, on, Hand::Free).unwrap();
                bars += tune.bar_count();
                basses += under.iter().filter(|u| (u.at / tune.bar_length()).is_integer()).count();
                moves += places.windows(2).filter(|w| w[0].finger > 0 && w[1].finger > 0 && w[0].position != w[1].position).count();
                open += under.iter().flat_map(|u| &u.notes).filter(|n| n.place.fret == 0).count();
                notes += under.iter().map(|u| u.notes.len()).sum::<usize>();
            }
            assert!(basses * 10 > bars * 7, "{id}: {basses} basses in {bars} bars");
            assert!(moves * 5 < bars, "{id}: the hand moves {moves} times in {bars} bars");
            assert!(open * 5 > notes * 2, "{id}: only {open} of {notes} notes are open strings");
        }
    }

    #[test]
    fn a_drama_keeps_its_silences_and_its_low_notes_low() {
        let on = instrument::find("octave-mandolin").unwrap();
        for (seed, dance) in [Dance::Aria, Dance::Lament, Dance::Barcarolle, Dance::Storm, Dance::Overture].into_iter().enumerate() {
            let key = Key { tonic: "A".into(), mode: Mode::Minor };
            let brief = Brief { style: Style::Opera, dance, key, busy: 0.5, seed: seed as u64, contrast: 0.7, instrument: Some(on.id.clone()) };
            let (tune, _) = crate::arrange::fit(&style::compose(&brief).unwrap(), on);
            let (_, under) = arrange(&tune, on, Hand::Free).unwrap();
            assert!(under.len() > tune.bar_count(), "{dance:?}");
            for u in &under {
                let above = tune.melody.iter().rfind(|n| n.at <= u.at).unwrap();
                assert!(u.notes.iter().all(|n| n.pitch < above.pitch), "{dance:?}: something is above the melody at {}", u.at);
                let hush = tune.hush_after(u.at).unwrap_or(tune.length());
                assert!(u.at + u.dur <= hush && u.notes.iter().all(|n| u.at + n.rings <= hush), "{dance:?}: something sounds in the silence after {}", u.at);
            }
        }
    }

    #[test]
    fn without_chords_there_is_only_the_melody() {
        let mut tune = tunes().remove(0);
        tune.chords.clear();
        let on = instrument::find("ukulele").unwrap();
        let (tune, _) = crate::arrange::fit(&tune, on);
        let (places, under) = arrange(&tune, on, Hand::Free).unwrap();
        assert_eq!((places.len(), under.len()), (tune.melody.len(), 0));
    }

    #[test]
    fn repeats_bring_the_bass_back() {
        let tune = tunes().remove(1);
        let on = instrument::find("octave-mandolin").unwrap();
        let (tune, _) = crate::arrange::fit(&tune, on);
        let (_, under) = arrange(&tune, on, Hand::Free).unwrap();
        let played = unfold(&under, &tune);
        // The Kesh: two parts of eight bars, both played twice.
        let starts = |bar: i64| played.iter().filter(|(_, _, n)| n.at >= q(3, 1) * whole(bar) && n.at < q(3, 1) * whole(bar + 8)).count();
        assert!(starts(0) > 0);
        assert_eq!((starts(0), starts(16)), (starts(8), starts(24)));
    }
}
