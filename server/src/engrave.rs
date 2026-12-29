//! Turns a tune into what a page needs: note values, dots, ties, triplets, spelling and tab, bar by bar.
//! The web score and the LilyPond export both draw from this, so they can't disagree.

use serde::Serialize;

use crate::{
    fingering::Fingered,
    fuller::Under,
    instrument::Instrument,
    theory::Spelled,
    time::{Q, floor_to, q, to_f64, whole},
    tune::{Dynamic, Loudness, Tune},
};

#[derive(Debug, Serialize)]
pub struct Bar {
    /// Index into the tune's sections.
    pub section: usize,
    pub first_in_section: bool,
    pub repeat_start: bool,
    pub repeat_end: bool,
    /// 1 or 2 when the bar belongs to an ending.
    pub ending: Option<u8>,
    pub events: Vec<Event>,
    /// The lower voice, if there is one in this bar.
    pub under: Vec<UnderEvent>,
    pub chords: Vec<BarChord>,
    /// Marks for loud and quiet.
    pub dynamics: Vec<BarDynamic>,
    /// The parts of the bar that swell or fade.
    pub swells: Vec<Swell>,
}

#[derive(Debug, Serialize)]
pub struct BarDynamic {
    /// Quarter notes from the start of the bar.
    pub at: f64,
    pub mark: Loudness,
    pub to: Option<Loudness>,
}

/// A piece of a hairpin. One that runs over several bars has a piece in each.
#[derive(Debug, PartialEq, Serialize)]
pub struct Swell {
    pub from: f64,
    pub to: f64,
    /// How far the hairpin is open at either end, from 0 to 1.
    pub open: (f64, f64),
}

#[derive(Debug, Serialize)]
pub struct BarChord {
    /// Quarter notes from the start of the bar.
    pub at: f64,
    pub symbol: String,
}

#[derive(Debug, Serialize)]
pub struct Event {
    #[serde(with = "crate::time")]
    pub at: Q,
    #[serde(with = "crate::time")]
    pub dur: Q,
    /// 1 = whole, 2 = half, 4 = quarter and so on.
    pub value: u8,
    pub dots: u8,
    /// Events with the same number share one triplet bracket.
    pub triplet: Option<u16>,
    /// `None` is a rest.
    pub note: Option<EngravedNote>,
}

/// Notes under the melody that are plucked together, or a rest if there are none.
#[derive(Debug, Serialize)]
pub struct UnderEvent {
    #[serde(with = "crate::time")]
    pub at: Q,
    pub value: u8,
    pub dots: u8,
    pub triplet: Option<u16>,
    /// Lowest first.
    pub notes: Vec<LowNote>,
    pub tied: bool,
    /// Index into what goes under the tune.
    pub index: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct LowNote {
    pub spelled: Spelled,
    pub place: Fingered,
}

#[derive(Debug, Serialize)]
pub struct EngravedNote {
    /// Index into the tune's melody.
    pub index: usize,
    pub spelled: Spelled,
    /// Held over into the next event.
    pub tied: bool,
    pub place: Fingered,
}

/// The note value for a length, if one symbol can show it.
fn symbol(dur: Q) -> Option<(u8, u8)> {
    [1u8, 2, 4, 8, 16, 32].into_iter().find_map(|value| {
        let plain = q(4, i64::from(value));
        match dur {
            d if d == plain => Some((value, 0)),
            d if d == plain * q(3, 2) && value < 32 => Some((value, 1)),
            _ => None,
        }
    })
}

/// Lengths one symbol can show, longest first.
fn lengths() -> impl Iterator<Item = Q> {
    [q(6, 1), q(4, 1), q(3, 1), q(2, 1), q(3, 2), q(1, 1), q(3, 4), q(1, 2), q(3, 8), q(1, 4), q(1, 8)].into_iter()
}

/// Would a reader still see the beat if a note this long started here?
fn shows_the_beat(at: Q, dur: Q, beat: Q, compound: bool) -> bool {
    let in_beat = at - floor_to(at, beat);
    if in_beat == whole(0) {
        return dur <= beat || !compound || (dur / beat).is_integer();
    }
    let syncopated_quarter = !compound && beat == whole(1) && in_beat == q(1, 2) && dur == whole(1);
    in_beat + dur <= beat || syncopated_quarter
}

fn split_plain(mut at: Q, mut dur: Q, beat: Q, compound: bool) -> Vec<(Q, Q)> {
    let mut parts = Vec::new();
    while dur > whole(0) {
        let part = lengths()
            .find(|l| *l <= dur && symbol(*l).is_some() && shows_the_beat(at, *l, beat, compound))
            .unwrap_or(dur.min(q(1, 8)));
        parts.push((at, part));
        at += part;
        dur -= part;
    }
    parts
}

/// Stretches of a bar that have to be written as triplets, given where each note and rest starts and ends.
fn triplet_windows(pieces: &[(Q, Q)], bar: Q) -> Vec<(Q, Q)> {
    let on_third = |t: Q| t.denom() % 3 == 0;
    let mut windows: Vec<(Q, Q)> = Vec::new();
    for point in pieces.iter().map(|p| p.0).filter(|p| on_third(*p)) {
        if windows.iter().any(|(from, to)| (*from..*to).contains(&point)) {
            continue;
        }
        // The smallest beat-aligned stretch that holds every note it touches. Failing that, a note may be
        // tied over the edge, as long as it isn't cut a third of the way through a beat.
        let window = [false, true].into_iter().find_map(|ties_allowed| {
            [q(1, 2), q(1, 1), q(2, 1), q(4, 1)].into_iter().find_map(|size| {
                let from = floor_to(point, size);
                let to = from + size;
                let fits = |&(a, b): &(Q, Q)| {
                    let over_start = a < from && b > from && (on_third(a) || !ties_allowed);
                    let over_end = a < to && b > to && (on_third(b) || !ties_allowed);
                    let readable = |t: Q| t <= from || t >= to || ((t - from) / (size / 12)).is_integer();
                    !over_start && !over_end && readable(a) && readable(b)
                };
                (to <= bar && pieces.iter().all(fits)).then_some((from, to))
            })
        });
        if let Some((from, to)) = window {
            windows.retain(|(a, b)| *b <= from || *a >= to);
            windows.push((from, to));
        }
    }
    windows.sort();
    windows
}

pub fn engrave(tune: &Tune, instrument: &Instrument, places: &[Fingered], under: &[Under]) -> Vec<Bar> {
    let length = tune.bar_length();
    let (beat, compound) = (tune.beat(), tune.is_compound());
    let mut bars = Vec::with_capacity(tune.bar_count());

    for (section_index, section) in tune.sections.iter().enumerate() {
        let body = section.bars - 2 * section.endings;
        for in_section in 0..section.bars {
            let index = bars.len();
            let start = length * whole(index as i64);
            let ending = (in_section >= body).then(|| if in_section < body + section.endings { 1 } else { 2 });
            let repeats = section.times == 2;
            let chords = tune.chords.iter().filter(|c| c.at >= start && c.at < start + length);
            bars.push(Bar {
                section: section_index,
                first_in_section: in_section == 0,
                repeat_start: repeats && in_section == 0,
                repeat_end: repeats && in_section + 1 == section.bars - section.endings,
                ending,
                events: bar_events(tune, instrument, places, start, beat, compound),
                under: bar_under(tune, instrument, under, start, beat, compound),
                chords: chords.map(|c| BarChord { at: to_f64(c.at - start), symbol: c.symbol.clone() }).collect(),
                dynamics: tune
                    .dynamics
                    .iter()
                    .filter(|d| d.at >= start && d.at < start + length)
                    .map(|d| BarDynamic { at: to_f64(d.at - start), mark: d.mark, to: d.to })
                    .collect(),
                swells: swells(tune, start, start + length),
            });
        }
    }
    bars
}

fn swells(tune: &Tune, start: Q, end: Q) -> Vec<Swell> {
    let piece = |(i, d): (usize, &Dynamic)| {
        let to = d.to.filter(|to| *to != d.mark)?;
        let until = tune.dynamics.get(i + 1).map_or(tune.length(), |next| next.at);
        let (from, till) = (d.at.max(start), until.min(end));
        let open = |at: Q| {
            let along = to_f64((at - d.at) / (until - d.at));
            if to > d.mark { along } else { 1.0 - along }
        };
        (from < till).then(|| Swell { from: to_f64(from - start), to: to_f64(till - start), open: (open(from), open(till)) })
    };
    tune.dynamics.iter().enumerate().filter_map(piece).collect()
}

fn bar_events(tune: &Tune, instrument: &Instrument, places: &[Fingered], start: Q, beat: Q, compound: bool) -> Vec<Event> {
    let length = tune.bar_length();
    let end = start + length;

    let first = tune.melody.partition_point(|n| n.end() <= start);
    let inside = tune.melody.iter().enumerate().skip(first).take_while(|(_, n)| n.at < end);
    let spans = inside.map(|(i, n)| (n.at.max(start) - start, n.end().min(end) - start, i));
    values(spans, length, beat, compound)
        .into_iter()
        .map(|Value { at, dur, value, dots, triplet, item }| {
            let note = item.map(|index| {
                let n = &tune.melody[index];
                EngravedNote {
                    index,
                    spelled: tune.key.spell(n.pitch + 12 * instrument.written_octaves_up),
                    tied: start + at + dur < n.end(),
                    place: places[index],
                }
            });
            Event { at, dur, value, dots, triplet, note }
        })
        .collect()
}

fn bar_under(tune: &Tune, instrument: &Instrument, under: &[Under], start: Q, beat: Q, compound: bool) -> Vec<UnderEvent> {
    let length = tune.bar_length();
    // These never cross a bar line.
    let inside = || under.iter().enumerate().filter(|(_, u)| u.at >= start && u.at < start + length);
    if inside().next().is_none() {
        return vec![];
    }
    values(inside().map(|(i, u)| (u.at - start, u.at + u.dur - start, i)), length, beat, compound)
        .into_iter()
        .map(|Value { at, dur, value, dots, triplet, item }| UnderEvent {
            at,
            value,
            dots,
            triplet,
            tied: item.is_some_and(|i| start + at + dur < under[i].at + under[i].dur),
            notes: item.map_or(vec![], |i| {
                let written = |pitch: i32| tune.key.spell(pitch + 12 * instrument.written_octaves_up);
                under[i].notes.iter().map(|n| LowNote { spelled: written(n.pitch), place: n.place }).collect()
            }),
            index: item,
        })
        .collect()
}

/// One symbol on the page: a note or a rest.
struct Value {
    at: Q,
    dur: Q,
    value: u8,
    dots: u8,
    triplet: Option<u16>,
    item: Option<usize>,
}

/// Covers a whole bar with notes and rests, each as long as one symbol can show.
fn values(notes: impl Iterator<Item = (Q, Q, usize)>, length: Q, beat: Q, compound: bool) -> Vec<Value> {
    let mut pieces: Vec<(Q, Q, Option<usize>)> = Vec::new();
    let mut cursor = whole(0);
    for (from, to, i) in notes {
        if from > cursor {
            pieces.push((cursor, from, None));
        }
        pieces.push((from, to, Some(i)));
        cursor = to;
    }
    if cursor < length {
        pieces.push((cursor, length, None));
    }

    let spans: Vec<(Q, Q)> = pieces.iter().map(|(from, to, _)| (*from, *to)).collect();
    let windows = triplet_windows(&spans, length);
    let mut out = Vec::new();
    for &(from, to, note) in &pieces {
        let mut at = from;
        while at < to {
            let window = windows.iter().position(|(a, b)| (*a..*b).contains(&at));
            let stop = match window {
                Some(w) => windows[w].1.min(to),
                None => windows.iter().map(|(a, _)| *a).find(|a| *a > at).unwrap_or(to).min(to),
            };
            let parts: Vec<(Q, Q, Q)> = match window {
                // Inside a triplet, write lengths as if they were half as long again.
                Some(w) => {
                    let base = windows[w].0;
                    let size = (windows[w].1 - base) * q(3, 2);
                    split_plain((at - base) * q(3, 2), (stop - at) * q(3, 2), size, true)
                        .into_iter()
                        .map(|(a, written)| (base + a * q(2, 3), written * q(2, 3), written))
                        .collect()
                }
                None if note.is_none() && at == whole(0) && stop == length => vec![(at, length, whole(4))],
                None => split_plain(at, stop - at, beat, compound).into_iter().map(|(a, d)| (a, d, d)).collect(),
            };
            for (at, dur, written) in parts {
                let (value, dots) = symbol(written).unwrap_or((32, 0));
                out.push(Value { at, dur, value, dots, triplet: window.map(|w| w as u16), item: note });
            }
            at = stop;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fingering::{Hand, finger},
        instrument::find,
        tune::{Note, tests::small_jig},
    };

    fn engraved(metre: (u32, u32), notes: &[(Q, Q)]) -> Vec<Bar> {
        let mut tune = small_jig();
        tune.metre = metre;
        tune.sections[0].times = 1;
        tune.sections[0].endings = 0;
        tune.chords.clear();
        tune.melody = notes.iter().map(|&(at, dur)| Note { at, dur, pitch: 60 }).collect();
        tune.validate().unwrap();
        let guitar = find("classical-guitar").unwrap();
        let pitches: Vec<i32> = tune.melody.iter().map(|n| n.pitch).collect();
        let bars = engrave(&tune, guitar, &finger(&pitches, guitar, Hand::Free).unwrap(), &[]);
        for bar in &bars {
            assert_eq!(bar.events.iter().map(|e| e.dur).sum::<Q>(), tune.bar_length(), "every bar must add up");
        }
        bars
    }

    fn values(bar: &Bar) -> Vec<(u8, u8, bool)> {
        bar.events.iter().map(|e| (e.value, e.dots, e.note.is_some())).collect()
    }

    #[test]
    fn jig_bars_keep_their_dotted_beats() {
        let bars = engraved((6, 8), &[(whole(0), whole(1)), (whole(1), q(1, 2)), (q(3, 2), q(3, 2))]);
        assert_eq!(values(&bars[0]), [(4, 0, true), (8, 0, true), (4, 1, true)]);
        assert_eq!(values(&bars[1]), [(1, 0, false)]);
    }

    #[test]
    fn notes_across_the_bar_line_are_tied() {
        let bars = engraved((4, 4), &[(whole(3), whole(2))]);
        let last = bars[0].events.last().unwrap();
        assert_eq!((last.value, last.note.as_ref().unwrap().tied), (4, true));
        assert!(!bars[1].events[0].note.as_ref().unwrap().tied);
    }

    #[test]
    fn triplets_are_bracketed_and_nothing_else_is() {
        let t = q(1, 3);
        let bars = engraved((4, 4), &[(whole(0), whole(1)), (whole(1), t), (whole(1) + t, t), (whole(1) + t * 2, t), (whole(2), whole(2))]);
        let shape: Vec<_> = bars[0].events.iter().map(|e| (e.value, e.triplet.is_some())).collect();
        assert_eq!(shape, [(4, false), (8, true), (8, true), (8, true), (2, false)]);
    }

    #[test]
    fn swung_pairs_share_one_triplet() {
        let bars = engraved((4, 4), &[(whole(0), q(2, 3)), (q(2, 3), q(1, 3))]);
        let shape: Vec<_> = bars[0].events.iter().take(2).map(|e| (e.value, e.triplet)).collect();
        assert_eq!(shape, [(4, Some(0)), (8, Some(0))]);
    }
}
