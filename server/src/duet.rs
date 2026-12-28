//! Lays one recording under another. YuE2 plays the melody and what goes under it separately, and no two takes keep
//! quite the same time, so the second is stretched, bar by bar, to follow the first.

use crate::{beat, stretch::stretch, tune::Tune};

/// A recording and the score it was made from.
pub struct Part<'a> {
    pub score: &'a Tune,
    pub channels: &'a [Vec<f32>],
    pub mono: &'a [f32],
    /// Where its bars start, roughly.
    pub bars: &'a [f64],
}

pub struct Duet {
    pub channels: Vec<Vec<f32>>,
    pub bar_starts: Vec<f64>,
}

/// How loud the accompaniment is next to the melody.
const BELOW: f32 = 0.8;
/// Seconds in which it fades away after the last bar.
const FADE: f64 = 1.5;

/// `None` if the two don't have the same bars.
pub fn join(melody: &Part, under: &Part, rate: u32) -> Option<Duet> {
    if melody.bars.len() != under.bars.len() || melody.bars.len() < 2 || melody.channels.len() != under.channels.len() {
        return None;
    }
    let lead = beat::find(melody.score, melody.bars, melody.mono, rate).bar_starts;
    let follow = beat::find(under.score, under.bars, under.mono, rate).bar_starts;
    let last = lead.len() - 2;
    let place = |at: f64| {
        let bar = lead.iter().rposition(|s| *s <= at).unwrap_or(0).min(last);
        // Before the first bar and after the last, time runs on as it does inside them.
        let along = (at - lead[bar]) / (lead[bar + 1] - lead[bar]).max(0.05);
        follow[bar] + along * (follow[bar + 1] - follow[bar])
    };
    let samples = melody.channels[0].len();
    let seconds = samples as f64 / f64::from(rate);
    let low = stretch(under.channels, rate, seconds, place);

    let over = lead[last + 1];
    let inside = (lead[0].max(0.0) * f64::from(rate)) as usize..((over * f64::from(rate)) as usize).min(samples);
    let power = |channels: &[Vec<f32>]| {
        let sum: f32 = channels.iter().map(|c| c[inside.start.min(c.len())..inside.end.min(c.len())].iter().map(|x| x * x).sum::<f32>()).sum();
        (sum / (inside.len().max(1) * channels.len()) as f32).sqrt()
    };
    let gain = BELOW * power(melody.channels) / power(&low).max(1e-4);
    let mut channels: Vec<Vec<f32>> = melody
        .channels
        .iter()
        .zip(&low)
        .map(|(high, low)| {
            high.iter()
                .enumerate()
                .map(|(i, x)| {
                    let after = (i as f64 / f64::from(rate) - over).max(0.0);
                    let fade = (1.0 - after / FADE).max(0.0) as f32;
                    x + low.get(i).copied().unwrap_or(0.0) * gain * fade
                })
                .collect()
        })
        .collect();
    let peak = channels.iter().flatten().fold(0f32, |m, x| m.max(x.abs()));
    if peak > 0.95 {
        channels.iter_mut().flatten().for_each(|x| *x *= 0.95 / peak);
    }
    Some(Duet { channels, bar_starts: lead })
}

/// As a FLAC file of 24 bits.
pub fn flac(channels: &[Vec<f32>], rate: u32) -> Option<Vec<u8>> {
    use flacenc::{component::BitRepr, error::Verify};
    let full = (1i32 << 23) as f32 - 1.0;
    let samples: Vec<i32> = (0..channels[0].len()).flat_map(|i| channels.iter().map(move |c| (c[i].clamp(-1.0, 1.0) * full) as i32)).collect();
    let config = flacenc::config::Encoder::default().into_verified().ok()?;
    let source = flacenc::source::MemSource::from_samples(&samples, channels.len(), 24, rate as usize);
    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size).ok()?;
    let mut out = flacenc::bitsink::ByteSink::new();
    stream.write(&mut out).ok()?;
    Some(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        time::{q, to_f64, whole},
        tune::{Note, Section, tests::small_jig},
    };

    const RATE: u32 = 24_000;

    /// Eight bars of eighths, clicked at `speed` times their tempo, starting after `late` seconds.
    fn part(speed: f64, late: f64) -> (Tune, Vec<f32>, Vec<f64>) {
        let mut tune = small_jig();
        tune.sections = vec![Section { name: "A".into(), bars: 8, times: 1, endings: 0 }];
        tune.chords.clear();
        tune.melody = (0..48).map(|i| Note { at: q(i, 2), dur: q(1, 2), pitch: 60 }).collect();
        let per_quarter = 60.0 / (tune.tempo * speed);
        let mut sound = vec![0f32; ((24.0 * per_quarter + late + 1.0) * f64::from(RATE)) as usize];
        for n in &tune.melody {
            let strong = (n.at / q(3, 2)).is_integer();
            let from = ((to_f64(n.at) * per_quarter + late) * f64::from(RATE)) as usize;
            for i in 0..900 {
                sound[from + i] = (1.0 - i as f32 / 900.0) * if strong { 0.5 } else { 0.25 } * (i as f32 * 0.35).sin();
            }
        }
        // Found by ear, so a little off.
        let bars = (0..=8).map(|b| to_f64(whole(3 * b)) * per_quarter + late + if b % 2 == 0 { 0.04 } else { -0.03 }).collect();
        (tune, sound, bars)
    }

    #[test]
    fn the_second_take_follows_the_first() {
        let ((a, first, first_bars), (b, second, second_bars)) = (part(1.0, 0.1), part(1.03, 0.25));
        let lead = Part { score: &a, channels: std::slice::from_ref(&first), mono: &first, bars: &first_bars };
        let under = Part { score: &b, channels: std::slice::from_ref(&second), mono: &second, bars: &second_bars };
        let duet = join(&lead, &under, RATE).unwrap();
        assert_eq!(duet.channels[0].len(), first.len());
        // Take the melody away again: what is left has to be loudest right where the melody's beats are.
        let left: Vec<f32> = duet.channels[0].iter().zip(&first).map(|(mix, x)| mix - x).collect();
        let per_quarter = 60.0 / a.tempo;
        for beat in 2..14 {
            let wanted = ((f64::from(beat) * 1.5 * per_quarter + 0.1) * f64::from(RATE)) as usize;
            let near = &left[wanted - 2400..wanted + 2400];
            let loudest = near.iter().fold(0f32, |m, x| m.max(x.abs()));
            let start = near.iter().position(|x| x.abs() > loudest * 0.5).unwrap() as f64 - 2400.0;
            assert!(start.abs() / f64::from(RATE) < 0.03, "beat {beat} is {start} samples out");
        }
    }

    #[test]
    fn writes_flac_that_reads_back() {
        let wave: Vec<f32> = (0..20_000).map(|i| (i as f32 * 0.05).sin() * 0.7).collect();
        let bytes = flac(&[wave.clone(), wave.clone()], 48_000).unwrap();
        let mut reader = claxon::FlacReader::new(&bytes[..]).unwrap();
        assert_eq!((reader.streaminfo().channels, reader.streaminfo().sample_rate), (2, 48_000));
        let back: Vec<i32> = reader.samples().map(|s| s.unwrap()).collect();
        assert_eq!(back.len(), 40_000);
        assert!(back.iter().step_by(2).zip(&wave).all(|(a, b)| (*a as f32 / 8_388_607.0 - b).abs() < 1e-4));
    }
}
