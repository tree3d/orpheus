//! Plays a recording faster or slower without changing its pitch, by laying short overlapping pieces of it closer
//! together or further apart (WSOLA). Each piece is chosen from nearby so that it carries on smoothly from the last.

const PIECE: usize = 2048;
const STEP: usize = PIECE / 2;
/// How far from its proper place a piece may be taken, in samples. About a hundredth of a second.
const REACH: isize = 480;
/// Pieces are first compared at an eighth of the detail, then exactly.
const COARSE: usize = 8;

/// `place` says which second of the recording should sound at each second of the result.
pub fn stretch(channels: &[Vec<f32>], rate: u32, seconds: f64, place: impl Fn(f64) -> f64) -> Vec<Vec<f32>> {
    let length = channels[0].len();
    let mono: Vec<f32> = (0..length).map(|i| channels.iter().map(|c| c[i]).sum()).collect();
    let rough: Vec<f32> = mono.chunks(COARSE).map(|c| c.iter().sum::<f32>()).collect();
    let shape: Vec<f32> =
        (0..PIECE).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / PIECE as f32).cos()).collect();
    let samples = (seconds * f64::from(rate)) as usize;
    let mut out = vec![vec![0f32; samples + PIECE]; channels.len()];

    let fits = |sound: &[f32], a: isize, b: isize, size: usize| -> Option<f32> {
        let (a, b) = (usize::try_from(a).ok()?, usize::try_from(b).ok()?);
        let (x, y) = (sound.get(a..a + size)?, sound.get(b..b + size)?);
        let energy = y.iter().map(|v| v * v).sum::<f32>();
        Some(x.iter().zip(y).map(|(p, q)| p * q).sum::<f32>() / (energy + 1e-6).sqrt())
    };
    let best = |sound: &[f32], follow: isize, size: usize, around: std::ops::RangeInclusive<isize>| {
        around.filter_map(|at| Some((at, fits(sound, follow, at, size)?))).max_by(|a, b| a.1.total_cmp(&b.1)).map(|(at, _)| at)
    };

    // Where the last piece would go on if nothing were stretched.
    let mut follow: Option<isize> = None;
    let mut start = 0;
    while start < samples {
        // A piece is loudest in its middle, so that is what has to be in the right place.
        let middle = (start + STEP) as f64 / f64::from(rate);
        let wanted = (place(middle) * f64::from(rate)) as isize - STEP as isize;
        let at = match follow {
            Some(follow) if (follow - wanted).abs() <= REACH => follow,
            Some(follow) => {
                let coarse = COARSE as isize;
                let near = best(&rough, follow / coarse, PIECE / COARSE, (wanted - REACH) / coarse..=(wanted + REACH) / coarse);
                near.and_then(|near| best(&mono, follow, PIECE, near * coarse - coarse..=near * coarse + coarse)).unwrap_or(wanted)
            }
            None => wanted,
        };
        for (sound, out) in channels.iter().zip(&mut out) {
            for i in 0..PIECE {
                if let Some(x) = usize::try_from(at + i as isize).ok().and_then(|at| sound.get(at)) {
                    out[start + i] += x * shape[i];
                }
            }
        }
        follow = Some(at + STEP as isize);
        start += STEP;
    }
    out.iter_mut().for_each(|c| c.truncate(samples));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn tone(seconds: f64) -> Vec<f32> {
        (0..(seconds * f64::from(RATE)) as usize)
            .map(|i| {
                let t = i as f64 / f64::from(RATE);
                ((std::f64::consts::TAU * 220.0 * t).sin() * 0.3 + (std::f64::consts::TAU * 331.0 * t).sin() * 0.2) as f32
            })
            .collect()
    }

    #[test]
    fn leaves_sound_alone_when_there_is_nothing_to_stretch() {
        let sound = tone(1.0);
        let same = stretch(std::slice::from_ref(&sound), RATE, 1.0, |t| t);
        let off = sound.iter().zip(&same[0]).skip(PIECE).take(40_000).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
        assert!(off < 1e-3, "{off}");
    }

    #[test]
    fn slows_down_without_changing_pitch_or_loudness() {
        let sound = tone(2.0);
        let slow = &stretch(std::slice::from_ref(&sound), RATE, 3.6, |t| t * 0.5)[0];
        let crossings = |s: &[f32]| s.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f64 / s.len() as f64;
        let ratio = crossings(&slow[5000..160_000]) / crossings(&sound[5000..90_000]);
        assert!((ratio - 1.0).abs() < 0.02, "{ratio}");
        let power = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
        let ratio = power(&slow[5000..160_000]) / power(&sound);
        assert!((ratio - 1.0).abs() < 0.1, "{ratio}");
    }

    #[test]
    fn puts_a_hit_where_it_belongs() {
        let mut sound = vec![0f32; RATE as usize * 4];
        for hit in 0..8 {
            for i in 0..600 {
                sound[hit * 24_000 + i] = (1.0 - i as f32 / 600.0) * if i % 2 == 0 { 0.8 } else { -0.8 };
            }
        }
        let slow = &stretch(&[sound], RATE, 5.5, |t| t / 1.4)[0];
        for hit in 1..7 {
            let wanted = (hit as f64 * 0.5 * 1.4 * f64::from(RATE)) as usize;
            let near = &slow[wanted - 6000..wanted + 6000];
            let loudest = near.iter().map(|x| x.abs()).fold(0f32, f32::max);
            let first = near.iter().position(|x| x.abs() > loudest * 0.3).unwrap() as f64 - 6000.0;
            assert!(first.abs() < f64::from(RATE) * 0.02, "hit {hit} is {first} samples out");
        }
    }
}
