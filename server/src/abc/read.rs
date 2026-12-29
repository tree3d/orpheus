use crate::{
    theory::{Chord, Key, Mode, fifth_of_name},
    time::{FINEST, Q, floor_to, q, whole},
    tune::{BEASTS, ChordAt, Note, Origin, Section, Tune},
};

/// What the key signature does to a letter.
pub(super) fn signature_alter(signature: i32, letter: char) -> i32 {
    let place = "FCGDAEB".find(letter).unwrap_or(0) as i32;
    if signature > place { 1 } else if -signature > 6 - place { -1 } else { 0 }
}

#[derive(Default, Clone)]
struct Bar {
    /// Times are from the start of the bar.
    notes: Vec<(Q, Q, i32)>,
    chords: Vec<(Q, String)>,
    length: Q,
    /// The last note rings on into the next bar.
    tied_out: bool,
    starts_repeat: bool,
    /// Followed by a double bar line, where folk tunes change part.
    ends_part: bool,
    ends_repeat: bool,
    ending: Option<u8>,
    label: Option<String>,
}

#[derive(Default)]
struct Voice {
    bars: Vec<Bar>,
    current: Bar,
    /// Accidentals already used in this bar: letter, octave, alteration.
    accidentals: Vec<(char, i32, i32)>,
}

impl Voice {
    fn close_bar(&mut self) {
        self.accidentals.clear();
        if self.current.length > whole(0) {
            self.bars.push(std::mem::take(&mut self.current));
        }
    }
}

struct Header {
    title: Option<String>,
    metre: Option<(u32, u32)>,
    unit: Option<Q>,
    tempo: Option<f64>,
    key: Option<Key>,
}

fn metre(text: &str) -> Option<(u32, u32)> {
    match text.trim() {
        "C" => Some((4, 4)),
        "C|" => Some((2, 2)),
        other => {
            let (a, b) = other.split_once('/')?;
            Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
        }
    }
}

fn key(text: &str) -> Option<Key> {
    let text = text.trim();
    let accidental = usize::from(text[1.min(text.len())..].starts_with(['#', 'b']));
    let (tonic, mode) = text.split_at_checked(1 + accidental)?;
    fifth_of_name(tonic)?;
    let mode = mode.split_whitespace().next().unwrap_or("").to_lowercase();
    let mode = match mode.get(..3).unwrap_or(&mode) {
        "" | "maj" | "ion" => Mode::Major,
        "m" | "min" | "aeo" => Mode::Minor,
        "dor" => Mode::Dorian,
        "mix" => Mode::Mixolydian,
        _ => return None,
    };
    let key = Key { tonic: tonic.into(), mode };
    key.is_valid().then_some(key)
}

/// `1/4=96`, `3/8=64` or just `96`, as quarter notes a minute.
fn tempo(text: &str, unit: Q) -> Option<f64> {
    let text = text.split('"').nth(if text.trim_start().starts_with('"') { 2 } else { 0 }).unwrap_or(text);
    match text.split_once('=') {
        Some((beat, rate)) => {
            let beat = crate::time::parse(beat.trim())? * 4;
            Some(rate.trim().parse::<f64>().ok()? * crate::time::to_f64(beat))
        }
        None => Some(text.trim().parse::<f64>().ok()? * crate::time::to_f64(unit)),
    }
}

pub fn read(text: &str) -> Result<Tune, String> {
    let mut header = Header { title: None, metre: None, unit: None, tempo: None, key: None };
    let mut tempo_text = None;
    let mut voices: Vec<(String, Voice)> = vec![];
    let mut current = 0;

    for line in text.lines() {
        let line = line.trim();
        if let Some(comment) = line.strip_prefix('%') {
            // YuE2 names its sections in comments. The label belongs to whatever bar comes next in any voice.
            if let Some(label) = section_label(comment) {
                for (_, voice) in &mut voices {
                    voice.current.label = Some(label.clone());
                }
            }
            continue;
        }
        let field = line.split_once(':').filter(|(f, _)| f.len() == 1 && f.starts_with(|c: char| c.is_ascii_alphabetic()));
        if let Some((field, value)) = field {
            match field {
                "X" if !voices.is_empty() => break, // only the first tune of a collection
                "T" if header.title.is_none() && !value.trim().is_empty() => header.title = Some(value.trim().into()),
                "M" if header.metre.is_none() => header.metre = metre(value),
                "L" => header.unit = crate::time::parse(value.trim()).map(|v| v * 4),
                "Q" => tempo_text = Some(value.to_string()),
                "K" if header.key.is_none() => {
                    header.key = Some(key(value).ok_or(format!("\"{}\" isn't a key we can read.", value.trim()))?);
                }
                "V" => {
                    let name = value.split_whitespace().next().unwrap_or("").to_string();
                    current = voices.iter().position(|(n, _)| *n == name).unwrap_or_else(|| {
                        voices.push((name, Voice::default()));
                        voices.len() - 1
                    });
                }
                _ => {}
            }
            continue;
        }
        let Some(key) = &header.key else { continue };
        if voices.is_empty() {
            voices.push((String::new(), Voice::default()));
        }
        let time = header.metre.unwrap_or((4, 4));
        let unit = header.unit.unwrap_or(if time.0 * 4 < time.1 * 3 { q(1, 4) } else { q(1, 2) });
        let bar_length = Q::new(i64::from(time.0) * 4, i64::from(time.1));
        read_line(line, key, unit, bar_length, &mut voices[current].1)?;
    }

    let key = header.key.ok_or("There's no K: line, so this doesn't look like ABC.")?;
    let metre = header.metre.unwrap_or((4, 4));
    let unit = header.unit.unwrap_or(q(1, 2));
    header.tempo = tempo_text.and_then(|t| tempo(&t, unit));
    for (_, voice) in &mut voices {
        voice.close_bar();
    }
    build(header.title, key, metre, header.tempo, voices.into_iter().map(|(_, v)| v.bars).collect())
}

fn section_label(comment: &str) -> Option<String> {
    let word = comment.trim().to_lowercase();
    let known = ["intro", "verse", "pre-chorus", "chorus", "bridge", "interlude", "outro", "instrumental"];
    known.contains(&word.as_str()).then(|| format!("{}{}", word[..1].to_uppercase(), &word[1..]))
}

struct Scanner<'a> {
    text: &'a [u8],
    at: usize,
}

impl Scanner<'_> {
    fn peek(&self) -> u8 {
        self.text.get(self.at).copied().unwrap_or(0)
    }

    fn take(&mut self, c: u8) -> bool {
        let hit = self.peek() == c;
        self.at += usize::from(hit);
        hit
    }

    fn number(&mut self) -> Option<i64> {
        let start = self.at;
        while self.peek().is_ascii_digit() {
            self.at += 1;
        }
        std::str::from_utf8(&self.text[start..self.at]).ok()?.parse().ok()
    }

    /// `3`, `/`, `//`, `/4` or `3/2`.
    fn length(&mut self) -> Result<Q, String> {
        let top = self.number().unwrap_or(1);
        let mut bottom = 1;
        while self.take(b'/') {
            bottom *= self.number().unwrap_or(2);
        }
        if top == 0 || top > 1000 || !(1..=64).contains(&bottom) {
            return Err("One note has a length that can't be read.".into());
        }
        Ok(Q::new(top, bottom))
    }

    fn skip_past(&mut self, end: u8) {
        while self.at < self.text.len() && !self.take(end) {
            self.at += 1;
        }
    }
}

fn read_line(line: &str, key: &Key, unit: Q, bar_length: Q, voice: &mut Voice) -> Result<(), String> {
    let mut s = Scanner { text: line.as_bytes(), at: 0 };
    let mut tuplet: Option<(Q, i64)> = None; // scale, notes left
    let mut broken: Option<Q> = None; // scale owed to the next note
    let mut tie_from_last = voice.current.notes.is_empty() && voice.bars.last().is_some_and(|b| b.tied_out);

    while s.at < s.text.len() {
        let c = s.peek();
        match c {
            b'%' => break,
            b'"' => {
                s.at += 1;
                let start = s.at;
                s.skip_past(b'"');
                let symbol = String::from_utf8_lossy(&s.text[start..s.at.saturating_sub(1).max(start)]).into_owned();
                // Text such as "^slowly" is an annotation; anything else unreadable is simply not a chord.
                if Chord::parse(&symbol).is_some() {
                    let at = voice.current.length;
                    voice.current.chords.push((at, symbol));
                }
            }
            b'!' | b'+' => {
                s.at += 1;
                s.skip_past(c);
            }
            b'{' => s.skip_past(b'}'),
            b'|' | b':' => {
                read_bar_line(&mut s, voice);
                tie_from_last = voice.bars.last().is_some_and(|b| b.tied_out);
            }
            b'[' if s.text.get(s.at + 1).is_some_and(u8::is_ascii_digit) => {
                s.at += 1;
                voice.current.ending = s.number().map(|n| n.min(2) as u8);
            }
            b'[' if s.text.get(s.at + 1) == Some(&b'|') => {
                read_bar_line(&mut s, voice);
            }
            b'[' if s.text.get(s.at + 2) == Some(&b':') => s.skip_past(b']'),
            b'(' if s.text.get(s.at + 1).is_some_and(u8::is_ascii_digit) => {
                s.at += 1;
                let p = s.number().unwrap_or(3);
                let default_q = if matches!(p, 2 | 4 | 8) { 3 } else { 2 };
                let into = if s.take(b':') { s.number().unwrap_or(default_q) } else { default_q };
                let count = if s.take(b':') { s.number().unwrap_or(p) } else { p };
                if p == 0 {
                    return Err("One tuplet can't be read.".into());
                }
                tuplet = Some((Q::new(into, p), count));
            }
            b'>' | b'<' => {
                let mut dots = 0;
                while s.take(c) {
                    dots += 1;
                }
                let short = Q::new(1, 1 << dots.min(3));
                let (first, second) = if c == b'>' { (whole(2) - short, short) } else { (short, whole(2) - short) };
                if let Some((_, dur, _)) = voice.current.notes.last_mut() {
                    let before = *dur;
                    *dur *= first;
                    voice.current.length += *dur - before;
                }
                broken = Some(second);
            }
            b'Z' => {
                s.at += 1;
                let bars = s.number().unwrap_or(1).min(64);
                for i in 0..bars {
                    voice.current.length = bar_length;
                    if i + 1 < bars {
                        voice.close_bar();
                    }
                }
                tie_from_last = false;
            }
            b'z' | b'x' => {
                s.at += 1;
                let mut dur = s.length()? * unit * broken.take().unwrap_or(whole(1));
                dur *= use_tuplet(&mut tuplet);
                voice.current.length += dur;
                tie_from_last = false;
            }
            b'[' | b'^' | b'_' | b'=' | b'A'..=b'G' | b'a'..=b'g' => {
                let chord = s.take(b'[');
                let mut top: Option<i32> = None;
                let mut inner = whole(1);
                loop {
                    let pitch = read_pitch(&mut s, key, &mut voice.accidentals).ok_or("One note can't be read.")?;
                    let length = s.length()?;
                    if top.is_none() {
                        inner = length;
                    }
                    // The tune is one note at a time, so a chord gives its highest note.
                    top = Some(top.map_or(pitch, |t| t.max(pitch)));
                    if !chord || s.take(b']') {
                        break;
                    }
                    if s.at >= s.text.len() {
                        return Err("One chord is missing its closing bracket.".into());
                    }
                }
                let outer = if chord { s.length()? } else { whole(1) };
                let mut dur = inner * outer * unit * broken.take().unwrap_or(whole(1));
                dur *= use_tuplet(&mut tuplet);
                let pitch = top.unwrap_or(60);
                let at = voice.current.length;
                let joined = tie_from_last && voice.current.notes.last().is_some_and(|(a, d, p)| *p == pitch && *a + *d == at);
                if joined {
                    if let Some((_, held, _)) = voice.current.notes.last_mut() {
                        *held += dur;
                    }
                } else {
                    voice.current.notes.push((at, dur, pitch));
                }
                voice.current.length += dur;
                tie_from_last = s.take(b'-');
                voice.current.tied_out = tie_from_last;
            }
            _ => s.at += 1, // spaces, slurs, ornaments and anything else we don't draw
        }
    }
    Ok(())
}

fn use_tuplet(tuplet: &mut Option<(Q, i64)>) -> Q {
    let Some((scale, left)) = tuplet.as_mut() else { return whole(1) };
    let scale = *scale;
    *left -= 1;
    if *left <= 0 {
        *tuplet = None;
    }
    scale
}

fn read_bar_line(s: &mut Scanner, voice: &mut Voice) {
    let start = s.at;
    while matches!(s.peek(), b'|' | b':') || (s.peek() == b']' && s.at > start) || (s.peek() == b'[' && s.text.get(s.at + 1) == Some(&b'|')) {
        s.at += 1;
    }
    let mark = &s.text[start..s.at];
    voice.close_bar();
    if mark.first() == Some(&b':')
        && let Some(last) = voice.bars.last_mut()
    {
        last.ends_repeat = true;
    }
    if mark.starts_with(b"||")
        && let Some(last) = voice.bars.last_mut()
    {
        last.ends_part = true;
    }
    if mark.len() > 1 && mark.last() == Some(&b':') {
        voice.current.starts_repeat = true;
    }
    if s.peek().is_ascii_digit() {
        voice.current.ending = s.number().map(|n| n.min(2) as u8);
    }
}

fn read_pitch(s: &mut Scanner, key: &Key, accidentals: &mut Vec<(char, i32, i32)>) -> Option<i32> {
    let mut mark = None;
    loop {
        match s.peek() {
            b'^' => mark = Some(mark.unwrap_or(0) + 1),
            b'_' => mark = Some(mark.unwrap_or(0) - 1),
            b'=' => mark = Some(0),
            _ => break,
        }
        s.at += 1;
    }
    let c = s.peek() as char;
    if !matches!(c, 'A'..='G' | 'a'..='g') {
        return None;
    }
    s.at += 1;
    let letter = c.to_ascii_uppercase();
    let mut octave = if c.is_ascii_lowercase() { 5 } else { 4 };
    loop {
        if s.take(b'\'') {
            octave += 1;
        } else if s.take(b',') {
            octave -= 1;
        } else {
            break;
        }
    }
    let place = (letter, octave);
    if let Some(alter) = mark {
        accidentals.retain(|(l, o, _)| (*l, *o) != place);
        accidentals.push((letter, octave, alter));
    }
    let alter = accidentals
        .iter()
        .find(|(l, o, _)| (*l, *o) == place)
        .map_or_else(|| signature_alter(key.signature(), letter), |(_, _, a)| *a);
    let natural = [9, 11, 0, 2, 4, 5, 7][(letter as u8 - b'A') as usize];
    Some(12 * (octave + 1) + natural + alter)
}

fn build(title: Option<String>, key: Key, metre: (u32, u32), tempo: Option<f64>, voices: Vec<Vec<Bar>>) -> Result<Tune, String> {
    let full = Q::new(i64::from(metre.0) * 4, i64::from(metre.1));
    let count = voices.iter().map(Vec::len).max().unwrap_or(0);
    if count == 0 || voices.iter().flatten().all(|b| b.notes.is_empty()) {
        return Err("There are no notes in it.".into());
    }

    let title = title.unwrap_or_else(|| "Untitled".into());
    let mut tune = Tune {
        id: String::new(),
        beast: BEASTS[title.bytes().map(usize::from).sum::<usize>() % BEASTS.len()].into(),
        title,
        origin: Origin::Written,
        metre,
        tempo: tempo.unwrap_or(if metre.1 == 8 { 150.0 } else { 120.0 }).clamp(20.0, 400.0),
        key,
        sections: vec![],
        melody: vec![],
        harmony: vec![],
        chords: vec![],
        dynamics: vec![],
        updated: 0,
    };

    let mut raw_sections: Vec<RawSection> = vec![];
    let mut start = whole(0);
    let mut tied: [bool; 2] = [false, false];
    for index in 0..count {
        let bars: Vec<&Bar> = voices.iter().filter_map(|v| v.get(index)).collect();
        let marks = |pick: fn(&Bar) -> bool| bars.iter().any(|b| pick(b));
        let ending = bars.iter().find_map(|b| b.ending);
        let label = bars.iter().find_map(|b| b.label.clone());
        let after_repeat = raw_sections.last().is_none_or(|s| s.ended || (s.closed && ending.is_none()));
        if after_repeat || label.is_some() || marks(|b| b.starts_repeat) {
            raw_sections.push(RawSection { name: label, ..RawSection::default() });
        }
        let section = raw_sections.last_mut().expect("a section was just opened");

        // A bar can be short (a pickup) or odd (YuE2 changes metre at times); make it whole bars.
        let longest = bars.iter().map(|b| b.length).max().unwrap_or(full);
        let written = (longest / full).ceil().to_integer().max(1) as usize;
        let space = full * whole(written as i64);
        let lead_in = if index == 0 && longest < full { full - longest } else { whole(0) };

        section.bars += written;
        match ending.or(section.current_ending) {
            Some(1) => section.first += written,
            Some(_) => section.second += written,
            None => {}
        }
        section.current_ending = ending.or(section.current_ending);
        section.closed |= marks(|b| b.ends_repeat);
        section.ended |= marks(|b| b.ends_part);

        // The tune is in the first voice that has notes here; anything under it becomes harmony.
        let sounding: Vec<&&Bar> = bars.iter().filter(|b| !b.notes.is_empty()).take(2).collect();
        for (slot, voice) in [&mut tune.melody, &mut tune.harmony].into_iter().enumerate() {
            let Some(bar) = sounding.get(slot) else {
                tied[slot] = false;
                continue;
            };
            for (i, &(at, dur, pitch)) in bar.notes.iter().enumerate() {
                let at = start + lead_in + at;
                match voice.last_mut() {
                    Some(held) if i == 0 && tied[slot] && held.pitch == pitch && held.end() == at => held.dur += dur,
                    _ => voice.push(Note { at, dur, pitch }),
                }
            }
            tied[slot] = bar.tied_out;
        }
        for bar in &bars {
            for (at, symbol) in &bar.chords {
                let at = start + lead_in + at;
                if let Some(last) = tune.chords.last_mut() {
                    if last.symbol == *symbol && last.end() == at {
                        continue;
                    }
                    last.dur = at - last.at;
                }
                if tune.chords.last().is_none_or(|c| c.at < at) {
                    tune.chords.push(ChordAt { at, dur: full, symbol: symbol.clone() });
                }
            }
        }
        start += space;
        if let Some(last) = tune.chords.last_mut() {
            last.dur = start - last.at;
        }
    }
    tune.chords.retain(|c| c.dur > whole(0));

    for voice in [&mut tune.melody, &mut tune.harmony] {
        // Quintuplets and the like land between the finest grid lines; put them on the nearest one.
        let grid = Q::new(1, FINEST);
        let snap = |t: Q| floor_to(t + grid / 2, grid);
        for n in voice.iter_mut() {
            let end = snap(n.end());
            n.at = snap(n.at);
            n.dur = end - n.at;
        }
        voice.retain(|n| n.dur > whole(0));
    }
    tune.sections = raw_sections.into_iter().enumerate().map(|(i, s)| s.finish(i)).collect();
    tune.validate().map_err(|e| e.message)?;
    Ok(tune)
}

#[derive(Default)]
struct RawSection {
    name: Option<String>,
    bars: usize,
    first: usize,
    second: usize,
    current_ending: Option<u8>,
    /// Has a repeat sign.
    closed: bool,
    ended: bool,
}

impl RawSection {
    fn finish(self, index: usize) -> Section {
        let name = self.name.unwrap_or_else(|| char::from(b'A' + (index % 26) as u8).to_string());
        let endings = if self.first == self.second && self.first * 2 < self.bars { self.first } else { 0 };
        // Endings of unequal length can't be folded, so they are played straight through instead.
        let times = if self.closed && (endings > 0 || self.first + self.second == 0) { 2 } else { 1 };
        Section { name, bars: self.bars, times, endings }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abc::write_for_yue2;

    const KESH: &str = "X:1\nT:The Kesh\nM:6/8\nL:1/8\nK:Gmaj\n|:\"G\"G3 GAB|\"D\"A3 ABd|\"G\"edd gdd|\"D\"edB dBA|\"G\"GAG GAB|\"D\"ABA ABd|\"G\"edd gdB|\"D\"AGF \"G\"G3:|\n";

    #[test]
    fn reads_a_folk_tune() {
        let tune = read(KESH).unwrap();
        assert_eq!((tune.title.as_str(), tune.bar_count(), tune.sections[0].times), ("The Kesh", 8, 2));
        assert_eq!(tune.melody[0], Note { at: whole(0), dur: q(3, 2), pitch: 67 });
        // The F in the last bar is sharp because of the key signature.
        assert_eq!(tune.melody[tune.melody.len() - 2].pitch, 66);
        assert_eq!(tune.chords.last().unwrap().at, whole(21) + q(3, 2));
    }

    #[test]
    fn reads_endings_triplets_dotted_pairs_and_ties() {
        let tune = read("X:1\nL:1/8\nM:4/4\nK:D\n|:(3ABA d>e f4-|f8|1 A8:|2 d8|]\n").unwrap();
        assert_eq!((tune.sections[0].bars, tune.sections[0].endings, tune.sections[0].times), (4, 1, 2));
        assert_eq!(tune.melody[0].dur, q(1, 3));
        assert_eq!((tune.melody[3].dur, tune.melody[4].dur), (q(3, 4), q(1, 4)));
        assert_eq!((tune.melody[5].dur, tune.melody[5].pitch), (whole(6), 78));
    }

    #[test]
    fn reads_yue2_blocks_and_merges_the_voices() {
        let abc = "X:1\nT:\nM:2/4\nL:1/32\nQ:1/4=68\nV: Vocal clef=treble name=\"Vocal Melody\"\nV: Ins clef=treble\nK:Dm\n% intro\nV: Vocal\n\"Dm\"z16|\"Bb\"z8\"C\"z8|\nV: Ins\nZ|A8d8-|\n% verse\nV: Vocal\n\"Dm\"f12e4|M:3/8\n\"C\"e12|\nV: Ins\nd8A8|Z|\n";
        let tune = read(abc).unwrap();
        assert_eq!(tune.sections.iter().map(|s| (s.name.as_str(), s.bars)).collect::<Vec<_>>(), [("Intro", 2), ("Verse", 2)]);
        assert_eq!(tune.melody.iter().map(|n| n.pitch).collect::<Vec<_>>(), [69, 74, 77, 76, 76]);
        assert_eq!(tune.harmony.iter().map(|n| n.pitch).collect::<Vec<_>>(), [74, 69]);
        assert_eq!(tune.chords.iter().map(|c| c.symbol.as_str()).collect::<Vec<_>>(), ["Dm", "Bb", "C", "Dm", "C"]);
    }

    #[test]
    fn what_we_write_for_yue2_reads_back_as_the_same_music() {
        let original = read(KESH).unwrap();
        let back = read(&write_for_yue2(&original)).unwrap();
        let played: Vec<Note> = original.unfold().melody.into_iter().map(|(_, n)| n).collect();
        assert_eq!(back.melody, played);
        assert_eq!(back.key, original.key);
    }

    #[test]
    fn explains_what_is_wrong() {
        assert!(read("hello").unwrap_err().contains("K:"));
        assert!(read("X:1\nK:C\n|]").unwrap_err().contains("no notes"));
    }
}
