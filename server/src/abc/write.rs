use crate::{
    time::{Q, floor_to, q, whole},
    tune::{Note, Tune},
};

/// Everything YuE2 reads sits on a grid of 32nd notes.
const GRID: Q = q(1, 8);

/// The tune as YuE2 wants it: unfolded, melody in the instrument voice, chords over rests in the vocal one.
///
/// YuE2 has no tuplets, so triplets are moved to the nearest 32nd here, in this copy only.
pub fn write_for_yue2(tune: &Tune) -> String {
    let played = tune.unfold();
    let bar = tune.bar_length();
    let snap = |t: Q| floor_to(t + GRID / 2, GRID);
    let melody: Vec<Note> = played
        .melody
        .iter()
        .map(|(_, n)| Note { at: snap(n.at), dur: snap(n.end()) - snap(n.at), ..*n })
        .filter(|n| n.dur > whole(0))
        .collect();
    let chords: Vec<(Q, Q, &str)> =
        played.chords.iter().map(|c| (snap(c.at), snap(c.end()), c.symbol.as_str())).filter(|(a, b, _)| b > a).collect();

    let mode = match tune.key.mode {
        crate::theory::Mode::Major => "",
        crate::theory::Mode::Minor => "m",
        crate::theory::Mode::Dorian => "dor",
        crate::theory::Mode::Mixolydian => "mix",
    };
    let mut out = format!(
        "X:1\nT:\nM:{}/{}\nL:1/32\nQ:1/4={}\nV: Vocal clef=treble name=\"Vocal Melody\" snm=\"Vocal\"\nV: Ins clef=treble name=\"Ins Melody\" snm=\"Inst.\"\nK:{}{mode}\n",
        tune.metre.0,
        tune.metre.1,
        tune.tempo.round(),
        tune.key.tonic,
    );

    // A new label wherever the playing order starts a section again.
    let mut first_bars = Vec::new();
    let mut next = 0;
    for s in &tune.sections {
        first_bars.push((next, s.name.to_lowercase()));
        next += s.bars;
    }
    let label = |written: usize| {
        let name = &first_bars.iter().find(|(b, _)| *b == written)?.1;
        Some(if name.contains("intro") { "intro" } else if name.contains("outro") { "outro" } else { "instrumental" })
    };

    let mut index = 0;
    while index < played.bars.len() {
        if let Some(label) = label(played.bars[index]).or((index == 0).then_some("instrumental")) {
            out += &format!("% {label}\n");
        }
        let mut end = index + 1;
        while end < played.bars.len() && end < index + 4 && label(played.bars[end]).is_none() {
            end += 1;
        }
        let bars = (index..end).map(|b| (bar * whole(b as i64), bar * whole(b as i64 + 1)));
        out += "V: Vocal\n";
        for (from, to) in bars.clone() {
            out += &chord_bar(&chords, from, to);
        }
        out += "\nV: Ins\n";
        for (from, to) in bars {
            out += &melody_bar(&melody, tune, from, to);
        }
        out.push('\n');
        index = end;
    }
    out
}

fn units(length: Q) -> i64 {
    (length / GRID).to_integer()
}

/// YuE2 wants lengths one symbol can show, so 5 becomes 4 and 1, tied.
fn pieces(mut length: i64) -> Vec<i64> {
    let mut out = Vec::new();
    while length > 0 {
        let piece = [48, 32, 24, 16, 12, 8, 6, 4, 3, 2, 1].into_iter().find(|p| *p <= length).unwrap_or(1);
        out.push(piece);
        length -= piece;
    }
    out
}

fn rests(length: Q) -> String {
    pieces(units(length)).iter().map(|p| format!("z{p}")).collect()
}

fn chord_bar(chords: &[(Q, Q, &str)], from: Q, to: Q) -> String {
    let mut out = String::new();
    let mut at = from;
    for &(start, end, symbol) in chords.iter().filter(|(a, b, _)| *a < to && *b > from) {
        let (start, end) = (start.max(from), end.min(to));
        if start > at {
            out += &rests(start - at);
        }
        out += &format!("\"{symbol}\"{}", rests(end - start));
        at = end;
    }
    out + &rests(to - at) + "|"
}

fn melody_bar(melody: &[Note], tune: &Tune, from: Q, to: Q) -> String {
    let mut out = String::new();
    let mut at = from;
    let mut accidentals: Vec<(char, i32, i32)> = Vec::new();
    for n in melody.iter().filter(|n| n.at < to && n.end() > from) {
        let (start, end) = (n.at.max(from), n.end().min(to));
        out += &rests(start - at);
        let name = note_name(tune, n.pitch, &mut accidentals);
        let parts = pieces(units(end - start));
        for (i, part) in parts.iter().enumerate() {
            let held = i + 1 < parts.len() || n.end() > to;
            out += &format!("{name}{part}{}", if held { "-" } else { "" });
        }
        at = end;
    }
    out + &rests(to - at) + "|"
}

fn note_name(tune: &Tune, pitch: i32, accidentals: &mut Vec<(char, i32, i32)>) -> String {
    let s = tune.key.spell(pitch);
    let signature = super::read::signature_alter(tune.key.signature(), s.letter);
    let in_force = accidentals.iter().find(|(l, o, _)| (*l, *o) == (s.letter, s.octave)).map_or(signature, |(_, _, a)| *a);
    let mark = if in_force == s.alter {
        ""
    } else {
        accidentals.retain(|(l, o, _)| (*l, *o) != (s.letter, s.octave));
        accidentals.push((s.letter, s.octave, s.alter));
        match s.alter {
            2 => "^^",
            1 => "^",
            -1 => "_",
            -2 => "__",
            _ => "=",
        }
    };
    let (letter, ticks) = if s.octave >= 5 {
        (s.letter.to_ascii_lowercase(), "'".repeat((s.octave - 5) as usize))
    } else {
        (s.letter, ",".repeat((4 - s.octave) as usize))
    };
    format!("{mark}{letter}{ticks}")
}
