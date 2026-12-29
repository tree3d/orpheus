//! Files to take away: MIDI for other programs, LilyPond source and PDF for paper.

use std::{fmt::Write, path::Path, time::Duration};

use midly::{
    Format, Header, MetaMessage, MidiMessage, Smf, Timing, Track, TrackEvent, TrackEventKind,
    num::{u4, u7, u15, u24, u28},
};

use crate::{
    engrave::{Bar, UnderEvent},
    error::{AppError, Result},
    fuller::{self, Under},
    instrument::Instrument,
    theory::{Chord, Mode},
    time::{Q, whole},
    tune::{Note, Tune},
};

/// Divisible by every note length a tune may contain.
const TICKS: i64 = 480;

pub fn midi(tune: &Tune, under: &[Under]) -> Vec<u8> {
    let played = tune.unfold();
    let conductor = vec![
        meta(0, MetaMessage::TrackName(tune.title.as_bytes())),
        meta(0, MetaMessage::Tempo(u24::new((60_000_000.0 / tune.tempo) as u32))),
        meta(0, MetaMessage::TimeSignature(tune.metre.0 as u8, tune.metre.1.trailing_zeros() as u8, 24, 8)),
        meta(0, MetaMessage::EndOfTrack),
    ];
    let bar = tune.bar_length();
    let velocity = |at: Q| tune.loudness(played.written(at, bar)).map_or(88, |level| (30.0 + 90.0 * level) as u8);
    let melody: Vec<Note> = played.melody.iter().map(|(_, n)| *n).collect();
    let mut tracks = vec![conductor, notes_track(b"Melody", 0, &melody, velocity)];
    if !under.is_empty() {
        let low: Vec<Note> = fuller::unfold(under, tune).into_iter().map(|(_, _, n)| n).collect();
        tracks.push(notes_track(b"Bass and chords", 2, &low, velocity));
    }
    if !played.harmony.is_empty() {
        tracks.push(notes_track(b"Harmony", 1, &played.harmony, velocity));
    }
    let mut out = Vec::new();
    let file = Smf { header: Header::new(Format::Parallel, Timing::Metrical(u15::new(TICKS as u16))), tracks };
    file.write_std(&mut out).expect("writing to memory can't fail");
    out
}

fn meta(delta: u32, message: MetaMessage<'_>) -> TrackEvent<'_> {
    TrackEvent { delta: u28::new(delta), kind: TrackEventKind::Meta(message) }
}

fn notes_track<'a>(name: &'a [u8], channel: u8, notes: &[Note], velocity: impl Fn(Q) -> u8) -> Track<'a> {
    let tick = |t: Q| (t * whole(TICKS)).round().to_integer() as u32;
    let mut track = vec![meta(0, MetaMessage::TrackName(name))];
    let mut now = 0;
    let mut send = |at: u32, message: MidiMessage| {
        let kind = TrackEventKind::Midi { channel: u4::new(channel), message };
        track.push(TrackEvent { delta: u28::new(at - now), kind });
        now = at;
    };
    send(0, MidiMessage::ProgramChange { program: u7::new(24) });
    // Notes may overlap, so everything goes in order of time, and what ends goes before what starts.
    let both = |n: &Note| [(tick(n.at), true, n.pitch, velocity(n.at)), (tick(n.end()), false, n.pitch, 0)];
    let mut changes: Vec<(u32, bool, i32, u8)> = notes.iter().flat_map(both).collect();
    changes.sort_by_key(|c| (c.0, c.1));
    for (at, starts, pitch, vel) in changes {
        let key = u7::new(pitch as u8);
        send(at, if starts { MidiMessage::NoteOn { key, vel: u7::new(vel) } } else { MidiMessage::NoteOff { key, vel: u7::new(0) } });
    }
    track.push(meta(0, MetaMessage::EndOfTrack));
    track
}

fn lily_name(letter: char, alter: i32) -> String {
    let accidental = if alter < 0 { "es" } else { "is" };
    format!("{}{}", letter.to_ascii_lowercase(), accidental.repeat(alter.unsigned_abs() as usize))
}

fn lily_pitch(letter: char, alter: i32, octave: i32) -> String {
    let ticks = if octave >= 3 { "'" } else { "," };
    format!("{}{}", lily_name(letter, alter), ticks.repeat((octave - 3).unsigned_abs() as usize))
}

fn lily_events(bar: &Bar, instrument: &Instrument) -> String {
    let mut out = String::new();
    let mut marks = bar.dynamics.iter().peekable();
    let mut bracket = None;
    for e in &bar.events {
        // An empty chord carries a mark, whatever comes after it.
        while let Some(d) = marks.next_if(|d| d.at <= crate::time::to_f64(e.at)) {
            let swell = d.to.map_or("", |to| if to > d.mark { "\\<" } else { "\\>" });
            let _ = write!(out, "<>\\{}{swell} ", d.mark.mark());
        }
        if e.triplet != bracket {
            if bracket.is_some() {
                out += "} ";
            }
            if e.triplet.is_some() {
                out += "\\tuplet 3/2 { ";
            }
            bracket = e.triplet;
        }
        let length = format!("{}{}", e.value, ".".repeat(e.dots.into()));
        match &e.note {
            None if e.value == 1 && e.dots == 0 => write!(out, "R1*{} ", e.dur / 4),
            None => write!(out, "r{length} "),
            Some(n) => {
                // `treble_8` already means "sounds an octave lower".
                let s = n.spelled;
                let pitch = lily_pitch(s.letter, s.alter, s.octave - instrument.written_octaves_up);
                write!(out, "{pitch}{length}\\{}{} ", n.place.string + 1, if n.tied { "~" } else { "" })
            }
        }
        .expect("writing to a string can't fail");
    }
    if bracket.is_some() {
        out += "} ";
    }
    out
}

fn lily_under(events: &[UnderEvent], instrument: &Instrument) -> String {
    let mut out = String::new();
    let mut bracket = None;
    for e in events {
        if e.triplet != bracket {
            out += if bracket.is_some() { "} " } else { "" };
            out += if e.triplet.is_some() { "\\tuplet 3/2 { " } else { "" };
            bracket = e.triplet;
        }
        let length = format!("{}{}", e.value, ".".repeat(e.dots.into()));
        if e.notes.is_empty() {
            let _ = write!(out, "s{length} ");
            continue;
        }
        let name = |n: &crate::engrave::LowNote| {
            let s = n.spelled;
            format!("{}\\{}", lily_pitch(s.letter, s.alter, s.octave - instrument.written_octaves_up), n.place.string + 1)
        };
        let names: Vec<String> = e.notes.iter().map(name).collect();
        let _ = write!(out, "<{}>{length}{} ", names.join(" "), if e.tied { "~" } else { "" });
    }
    if bracket.is_some() {
        out += "} ";
    }
    out
}

pub fn lilypond(tune: &Tune, instrument: &Instrument, bars: &[Bar]) -> String {
    let mode = match tune.key.mode {
        Mode::Major => "major",
        Mode::Minor => "minor",
        Mode::Dorian => "dorian",
        Mode::Mixolydian => "mixolydian",
    };
    let tonic = tune.key.spell(60 + tune.key.tonic_pitch_class());
    let mut music = String::new();
    let mut index = 0;
    for section in &tune.sections {
        let body = section.bars - 2 * section.endings;
        let take = |from: usize, count: usize| -> String {
            let line = |(i, b): (usize, &Bar)| {
                // Four bars to a line makes phrases easy to follow.
                let end = if (from + i + 1).is_multiple_of(4) { " \\break" } else { "" };
                let melody = lily_events(b, instrument);
                if b.under.is_empty() {
                    return format!("    {melody}|{end}\n");
                }
                format!("    << {{ {melody}}} \\\\ {{ {}}} >> |{end}\n", lily_under(&b.under, instrument))
            };
            bars[index + from..index + from + count].iter().enumerate().map(line).collect()
        };
        let _ = writeln!(music, "  \\mark \\markup {{ \\box {:?} }}", section.name);
        if section.times == 2 {
            let _ = write!(music, "  \\repeat volta 2 {{\n{}  }}\n", take(0, body));
            if section.endings > 0 {
                let (first, second) = (take(body, section.endings), take(body + section.endings, section.endings));
                let _ = write!(music, "  \\alternative {{\n  {{\n{first}  }}\n  {{\n{second}  }}\n  }}\n");
            }
        } else {
            music += &take(0, body);
        }
        index += section.bars;
    }

    let mut chords = String::new();
    let mut at = whole(0);
    let skip = |length: Q| format!("s1*{} ", length / 4);
    for c in &tune.chords {
        let Some(chord) = Chord::parse(&c.symbol) else { continue };
        if c.at > at {
            chords += &skip(c.at - at);
        }
        let root = tune.key.spell(60 + chord.root());
        let quality = match chord.suffix.as_str() {
            "m" | "min" | "-" => ":m",
            "7" => ":7",
            "m7" => ":m7",
            "maj7" => ":maj7",
            "dim" | "o" => ":dim",
            "dim7" | "o7" => ":dim7",
            "sus4" | "sus" => ":sus4",
            "sus2" => ":sus2",
            "6" => ":6",
            _ if chord.intervals.get(1) == Some(&3) => ":m",
            _ => "",
        };
        let _ = write!(chords, "{}1*{}{quality} ", lily_name(root.letter, root.alter), c.dur / 4);
        at = c.end();
    }

    let clef = if instrument.written_octaves_up > 0 { "treble_8" } else { "treble" };
    let tuning: Vec<String> = instrument
        .strings
        .iter()
        .rev()
        .map(|p| {
            let s = crate::theory::Key { tonic: "C".into(), mode: Mode::Major }.spell(*p);
            lily_pitch(s.letter, s.alter, s.octave)
        })
        .collect();
    let (beat, rate) = if tune.is_compound() { ("4.", tune.tempo / 1.5) } else { ("4", tune.tempo) };
    format!(
        r#"\version "2.24.0"
\header {{ title = {title:?} subtitle = {subtitle:?} tagline = ##f }}
music = {{
  \key {tonic} \{mode} \time {beats}/{unit} \tempo {beat} = {rate:.0}
{music}  \bar "|."
}}
harmonies = \chordmode {{ {chords}}}
\score {{
  <<
    \new ChordNames \harmonies
    \new Staff {{ \clef "{clef}" \override Staff.StringNumber.stencil = ##f \music }}
    \new TabStaff \with {{ stringTunings = \stringTuning <{tuning}> }} {{ \clef moderntab \music }}
  >>
  \layout {{ indent = 0 }}
}}
"#,
        title = tune.title,
        subtitle = instrument.name,
        tonic = lily_name(tonic.letter, tonic.alter),
        beats = tune.metre.0,
        unit = tune.metre.1,
        tuning = tuning.join(" "),
    )
}

/// Runs the user's own LilyPond in a fresh folder, so a failed run can never hand back an old file.
pub async fn pdf(lilypond: &Path, source: &str) -> Result<Vec<u8>> {
    let stamp = crate::library::now();
    let folder = std::env::temp_dir().join(format!("orpheus-print-{}-{stamp}", std::process::id()));
    tokio::fs::create_dir_all(&folder).await?;
    let result = async {
        tokio::fs::write(folder.join("score.ly"), source).await?;
        let run = tokio::process::Command::new(lilypond)
            .args(["-dno-point-and-click", "-o", "score", "score.ly"])
            .current_dir(&folder)
            .kill_on_drop(true)
            .output();
        let output = tokio::time::timeout(Duration::from_secs(120), run)
            .await
            .map_err(|_| AppError::upstream("LilyPond took more than two minutes, so it was stopped."))??;
        if !output.status.success() {
            let log = String::from_utf8_lossy(&output.stderr);
            let reason = log.lines().find(|l| l.contains("error")).unwrap_or("no reason given").to_string();
            return Err(AppError::upstream(format!("LilyPond could not print this tune: {reason}")));
        }
        Ok(tokio::fs::read(folder.join("score.pdf")).await?)
    }
    .await;
    let _ = tokio::fs::remove_dir_all(&folder).await;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tune::tests::small_jig;

    #[test]
    fn loud_and_quiet_are_in_every_file_and_in_every_repeat() {
        use crate::tune::{Dynamic, Loudness};
        let mut tune = small_jig();
        // Bars 1 2 3 1 2 4: a swell over the first two, and a whisper from the third on.
        tune.dynamics = vec![
            Dynamic { at: whole(0), mark: Loudness::P, to: Some(Loudness::Ff) },
            Dynamic { at: whole(6), mark: Loudness::Pp, to: None },
        ];
        tune.validate().unwrap();
        let bytes = midi(&tune, &[]);
        let strengths: Vec<u8> = Smf::parse(&bytes).unwrap().tracks[1]
            .iter()
            .filter_map(|e| match e.kind {
                TrackEventKind::Midi { message: MidiMessage::NoteOn { vel, .. }, .. } => Some(vel.as_int()),
                _ => None,
            })
            .collect();
        assert_eq!(strengths[..9], strengths[9..], "a repeat is played like the first time");
        assert!(strengths[..6].windows(2).all(|w| w[0] < w[1]) && strengths[6..9] == [30; 3], "{strengths:?}");

        let on = crate::instrument::find("classical-guitar").unwrap();
        let places = crate::fingering::finger_tune(&tune, on, crate::fingering::Hand::Free).unwrap();
        let bars = crate::engrave::engrave(&tune, on, &places, &[]);
        let ly = lilypond(&tune, on, &bars);
        assert!(ly.contains("<>\\p\\< ") && ly.contains("<>\\pp "), "{ly}");
        // The hairpin goes on in the second bar where it stopped in the first.
        assert_eq!((bars[0].swells[0].open, bars[1].swells[0].open, bars[2].swells.len()), ((0.0, 0.5), (0.5, 1.0), 0));
    }

    #[test]
    fn midi_holds_every_note_in_playing_order() {
        let tune = small_jig();
        let bytes = midi(&tune, &[]);
        let file = Smf::parse(&bytes).unwrap();
        let mut now = 0u32;
        let mut heard = Vec::new();
        for event in &file.tracks[1] {
            now += event.delta.as_int();
            if let TrackEventKind::Midi { message: MidiMessage::NoteOn { key, .. }, .. } = event.kind {
                heard.push((now, i32::from(key.as_int())));
            }
        }
        let wanted: Vec<_> = tune.unfold().melody.iter().map(|(_, n)| ((n.at * 480).to_integer() as u32, n.pitch)).collect();
        assert_eq!(heard, wanted);
    }
}
