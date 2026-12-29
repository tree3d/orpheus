use std::collections::BTreeSet;

use super::*;
use crate::abc;

const DANCES: [Dance; 11] = [
    Dance::Jig,
    Dance::Reel,
    Dance::Waltz,
    Dance::Air,
    Dance::Lullaby,
    Dance::SlipJig,
    Dance::Hornpipe,
    Dance::Sarabande,
    Dance::Gavotte,
    Dance::Bourree,
    Dance::Prelude,
];
const MODES: [Mode; 4] = [Mode::Major, Mode::Minor, Mode::Dorian, Mode::Mixolydian];

fn briefs(style: Style, dance: Dance) -> impl Iterator<Item = Brief> {
    MODES.into_iter().filter(move |mode| offers(style, dance, *mode)).flat_map(move |mode| {
        ["D", "A", "Bb"].into_iter().flat_map(move |tonic| {
            (0..12).map(move |seed| Brief {
                style,
                contrast: (seed * 5 % 12) as f64 / 11.0,
                instrument: Some("octave-mandolin".into()),
                dance,
                key: Key { tonic: tonic.into(), mode },
                busy: seed as f64 / 11.0,
                seed,
            })
        })
    })
}

/// The bars of a tune by themselves: rhythm, and shape in half steps. Bars of up to four notes are common property.
fn shapes(tune: &Tune) -> Vec<Option<(Vec<Q>, Vec<i32>)>> {
    let mut bars: Vec<Vec<&Note>> = vec![vec![]; tune.bar_count()];
    tune.melody.iter().for_each(|n| bars[tune.bar_of(n.at)].push(n));
    let shape = |bar: &Vec<&Note>| (bar.iter().map(|n| n.dur).collect(), bar.windows(2).map(|w| w[1].pitch - w[0].pitch).collect());
    bars.iter().map(|bar| (bar.len() > 4).then(|| shape(bar))).collect()
}

fn real_tunes() -> Vec<Tune> {
    [include_str!("../../styles/real/folk.abc"), include_str!("../../styles/real/baroque.abc")]
        .iter()
        .flat_map(|book| book.split("\nX:").skip(1))
        .map(|tune| abc::read(&format!("X:{tune}")).expect("a readable tune"))
        .collect()
}

/// Whole, at home at the end, not too wide, and never two bars in a row of a real tune.
fn check(style: Style) {
    let real: Vec<Vec<_>> = real_tunes().iter().map(shapes).collect();
    let known: BTreeSet<_> = real.iter().flatten().flatten().collect();
    let pairs: Vec<_> = real.iter().flat_map(|t| t.windows(2)).filter(|w| w[0].is_some() && w[1].is_some()).collect();
    let counts = std::thread::scope(|threads| {
        let work: Vec<_> = DANCES
            .iter()
            .map(|dance| {
                let (known, pairs) = (&known, &pairs);
                threads.spawn(move || {
                    let (mut all, mut same) = (0, 0);
                    for brief in briefs(style, *dance) {
                        let tune = compose(&brief).unwrap_or_else(|| panic!("{brief:?} gave nothing"));
                        tune.validate().unwrap_or_else(|e| panic!("{brief:?}: {e}"));
                        // Only an opening upbeat has silence before it. Played with its repeats, all of it has chords.
                        let played = tune.unfold();
                        let silence = tune.melody[0].at;
                        assert!(silence < tune.bar_length() && (silence == whole(0) || tune.sections[0].name == "Upbeat"), "{brief:?}");
                        assert!(played.melody.windows(2).all(|w| w[0].1.end() == w[1].1.at), "{brief:?} has gaps");
                        let opening = if silence > whole(0) { tune.bar_length() } else { whole(0) };
                        let end = tune.bar_length() * whole(played.bars.len() as i64);
                        assert_eq!(played.melody.last().unwrap().1.end(), end, "{brief:?} stops early");
                        assert_eq!(played.chords.iter().map(|c| c.dur).sum::<Q>(), end - opening, "{brief:?} loses its chords");
                        assert_eq!(tune.melody.last().unwrap().pitch.rem_euclid(12), brief.key.tonic_pitch_class(), "{brief:?}");
                        let pitches = || tune.melody.iter().map(|n| n.pitch);
                        assert!(pitches().max().unwrap() - pitches().min().unwrap() <= 38, "{brief:?} is too wide");
                        let bars = shapes(&tune);
                        for pair in bars.windows(2) {
                            assert!(!pairs.contains(&pair), "{brief:?} quotes a real tune");
                        }
                        all += bars.iter().flatten().count();
                        same += bars.iter().flatten().filter(|b| known.contains(b)).count();
                    }
                    (all, same)
                })
            })
            .collect();
        work.into_iter().map(|w| w.join().unwrap()).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
    });
    println!("{style:?}: {} of {} bars are also in a real tune", counts.1, counts.0);
    // Some bars are common property, such as a plain broken chord.
    assert!(counts.1 * 20 < counts.0, "{style:?}: {} of {} bars are in a real tune", counts.1, counts.0);
}

#[test]
fn folk_tunes_are_whole_and_new() {
    check(Style::Folk);
}

#[test]
fn baroque_tunes_are_whole_and_new() {
    check(Style::Baroque);
}

#[test]
fn a_seed_always_gives_the_same_tune() {
    let brief = briefs(Style::Baroque, Dance::Jig).nth(17).unwrap();
    assert_eq!(compose(&brief), compose(&brief));
}

#[test]
fn chords_follow_the_key_a_passage_is_in() {
    let home = Key { tonic: "G".into(), mode: Mode::Major };
    let spell = |area: i32, text: &str| Harmony::read(text).symbol(&Area::on(&home, area), true);
    assert_eq!([spell(0, "V/ii"), spell(0, "ii"), spell(0, "V7"), spell(4, "V7"), spell(4, "I")], ["E7", "Am", "D7", "A7", "D"]);
    let minor = Key { tonic: "D".into(), mode: Mode::Minor };
    let spell = |area: i32, text: &str| Harmony::read(text).symbol(&Area::on(&minor, area), true);
    assert_eq!([spell(0, "V/iv"), spell(0, "iv"), spell(0, "V/III"), spell(0, "III"), spell(0, "V")], ["D7", "Gm", "C7", "F", "A"]);
}

#[test]
fn a_shape_can_be_turned_over() {
    assert_eq!(turned_over("0 1 c-2 p"), "0 -1 c2 p");
}

/// Real folk tunes climb steadily in about one of four, and real baroque pieces hardly ever. The first version of this
/// composer did it in seven of ten, because its line rose with the tension.
#[test]
fn tunes_move_in_waves_and_come_back_down() {
    let share = |found: usize, all: usize| found as f64 / all as f64;
    let (mut all, mut climbing, mut falling, mut above) = (0, 0, 0, 0);
    for (style, dance) in [(Style::Folk, Dance::Air), (Style::Folk, Dance::Reel), (Style::Baroque, Dance::Prelude), (Style::Baroque, Dance::Waltz)] {
        for brief in briefs(style, dance) {
            let tune = compose(&brief).unwrap();
            let climb = climb(&tune.melody, tune.bar_count(), tune.bar_length());
            let middle = tune.melody.iter().map(|n| n.pitch).sum::<i32>() / tune.melody.len() as i32;
            all += 1;
            climbing += usize::from(climb > 0.5);
            falling += usize::from(climb < -0.5);
            above += usize::from(tune.melody.last().unwrap().pitch > middle);
        }
    }
    assert!(share(climbing, all) < 0.25 && share(falling, all) < 0.25, "{climbing} climb and {falling} fall, of {all}");
    assert!(share(above, all) < 0.5, "{above} of {all} end above their middle");
}

#[test]
fn gavottes_start_in_the_middle_of_a_bar_and_sarabandes_do_not() {
    for brief in briefs(Style::Baroque, Dance::Gavotte) {
        let tune = compose(&brief).unwrap();
        // The last part needs two endings: one leads back into it, and one is the end.
        assert_eq!((tune.melody[0].at, tune.sections[2].endings), (whole(2), 1), "{brief:?}");
    }
    assert!(briefs(Style::Baroque, Dance::Sarabande).all(|b| compose(&b).unwrap().melody[0].at == whole(0)));
}

#[test]
fn tunes_are_written_for_the_hand() {
    let on = instrument::find("octave-mandolin").unwrap();
    for (style, dance) in [(Style::Baroque, Dance::Prelude), (Style::Baroque, Dance::Reel), (Style::Baroque, Dance::Jig), (Style::Folk, Dance::Jig)] {
        let highest = |brief: Brief| {
            let (tune, _) = crate::arrange::fit(&compose(&brief).unwrap(), on);
            let pitches: Vec<i32> = tune.melody.iter().map(|n| n.pitch).collect();
            finger(&pitches, on, Hand::Free).unwrap().iter().map(|p| p.fret).max().unwrap()
        };
        let frets: Vec<i32> = briefs(style, dance).map(highest).collect();
        let far = frets.iter().filter(|f| **f > 9).count();
        assert!(far * 10 < frets.len(), "{dance:?}: {far} of {} go beyond the ninth fret", frets.len());
    }
}

#[test]
fn tunes_made_together_differ() {
    for (style, dance) in [(Style::Folk, Dance::Hornpipe), (Style::Folk, Dance::Jig), (Style::Baroque, Dance::Gavotte)] {
        let four = |start: u64| {
            let brief = briefs(style, dance).next().unwrap();
            (start..start + 4).map(move |seed| {
                let tune = compose(&Brief { seed, busy: 0.5, contrast: 0.5, ..brief.clone() }).unwrap();
                // Which bars of the first part have the same rhythm: the plan of a tune, as the ear hears it.
                let from = usize::from(tune.sections[0].name == "Upbeat");
                let bars = shapes_of_all(&tune);
                (from..from + 7).map(|b| bars[from..].iter().position(|x| x.0 == bars[b].0).unwrap()).collect::<Vec<_>>()
            })
        };
        let different: usize = (0..10).map(|k| four(k * 50).collect::<BTreeSet<_>>().len()).sum();
        assert!(different >= 35, "{dance:?}: only {different} of 40 plans are different");
    }
}

fn shapes_of_all(tune: &Tune) -> Vec<(Vec<Q>, Vec<i32>)> {
    let mut bars: Vec<(Vec<Q>, Vec<i32>)> = vec![(vec![], vec![]); tune.bar_count()];
    for n in &tune.melody {
        let bar = &mut bars[tune.bar_of(n.at)];
        bar.0.push(n.dur);
        bar.1.push(n.pitch);
    }
    bars
}

const SCENES: [Dance; 5] = [Dance::Aria, Dance::Lament, Dance::Barcarolle, Dance::Storm, Dance::Overture];

/// How loud a tune is at each note, with the note.
fn heard(tune: &Tune) -> Vec<(f64, &Note)> {
    tune.melody.iter().map(|n| (tune.loudness(n.at).expect("opera says how loud it is"), n)).collect()
}

#[test]
fn opera_goes_from_a_whisper_to_one_great_peak_and_back() {
    let known: Vec<Vec<_>> = real_tunes().iter().map(shapes).collect();
    let pairs: Vec<_> = known.iter().flat_map(|t| t.windows(2)).filter(|w| w[0].is_some() && w[1].is_some()).collect();
    std::thread::scope(|threads| {
        for scene in SCENES {
            let pairs = &pairs;
            threads.spawn(move || {
                for brief in briefs(Style::Opera, scene) {
                    let tune = compose(&brief).unwrap_or_else(|| panic!("{brief:?} gave nothing"));
                    tune.validate().unwrap_or_else(|e| panic!("{brief:?}: {e}"));
                    let end = tune.melody.last().unwrap();
                    assert_eq!((end.pitch.rem_euclid(12), end.end()), (brief.key.tonic_pitch_class(), tune.length()), "{brief:?}");
                    let heard = heard(&tune);
                    let middle = |of: &dyn Fn(f64) -> bool| {
                        let pitches: Vec<f64> = heard.iter().filter(|h| of(h.0)).map(|h| f64::from(h.1.pitch)).collect();
                        assert!(!pitches.is_empty(), "{brief:?} is never that loud, or never that quiet");
                        pitches.iter().sum::<f64>() / pitches.len() as f64
                    };
                    // Quiet is low and loud is high, by a good distance.
                    let (loudest, quietest) = heard.iter().fold((0f64, 1f64), |(l, q), h| (l.max(h.0), q.min(h.0)));
                    assert!(loudest - quietest > 0.35, "{brief:?} is too even");
                    let rise = middle(&|l| l > loudest - 0.05) - middle(&|l| l < quietest + 0.05);
                    assert!(rise > 4.0, "{brief:?}: the peak is only {rise:.1} half steps above the hush");
                    // The peak comes late, but is never the end.
                    let at = heard.iter().rfind(|h| h.0 > loudest - 0.01).unwrap().1.at / tune.length();
                    assert!((0.5..0.95).contains(&time::to_f64(at)), "{brief:?}");
                    // The breath is held at least twice, and then even the chords stop.
                    let silences = tune.melody.windows(2).filter(|w| w[0].end() < w[1].at).collect::<Vec<_>>();
                    assert!(silences.len() >= 2, "{brief:?} never holds its breath");
                    for w in silences {
                        assert!(!tune.chords.iter().any(|c| c.at < w[1].at && c.end() > w[0].end()), "{brief:?} has chords in a silence");
                    }
                    // Suspense, not frenzy: a player has to get through it.
                    let shortest = tune.melody.iter().map(|n| n.dur).min().unwrap();
                    assert!(tune.tempo / 60.0 / time::to_f64(shortest) < 5.5, "{brief:?} is too fast to play");
                    for pair in shapes(&tune).windows(2) {
                        assert!(!pairs.contains(&pair), "{brief:?} quotes a real tune");
                    }
                }
            });
        }
    });
}

#[test]
fn opera_rises_and_falls_more_than_once() {
    let (mut all, mut waves, mut climbing) = (0, 0, 0);
    for scene in SCENES {
        for brief in briefs(Style::Opera, scene) {
            let tune = compose(&brief).unwrap();
            let mut loud = false;
            let mut rises = 0;
            for (level, _) in heard(&tune) {
                rises += usize::from(!loud && level > 0.55);
                loud = if loud { level > 0.3 } else { level > 0.55 };
            }
            all += 1;
            waves += usize::from(rises >= 2);
            climbing += usize::from(climb(&tune.melody, tune.bar_count(), tune.bar_length()) > 0.5);
        }
    }
    println!("{waves} of {all} rise more than once, {climbing} climb steadily");
    assert!(waves * 10 > all * 9, "only {waves} of {all} rise more than once");
    assert!(climbing * 4 < all, "{climbing} of {all} climb steadily");
}

#[test]
fn opera_knows_its_dark_chords() {
    let spell = |tonic: &str, mode: Mode, text: &str| Harmony::read(text).symbol(&Area::on(&Key { tonic: tonic.into(), mode }, 0), true);
    assert_eq!([spell("A", Mode::Minor, "N"), spell("A", Mode::Minor, "o7"), spell("A", Mode::Minor, "o7/V")], ["Bb", "G#dim7", "D#dim7"]);
    assert_eq!([spell("F", Mode::Major, "N"), spell("F", Mode::Major, "o7/V")], ["Gb", "Bdim7"]);
}
