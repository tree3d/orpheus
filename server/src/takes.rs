//! Recordings YuE2 has made of a tune, each kept with the words, seed and score that made it, and checked.
//! The checks catch faults in the sound. Whether it is any good is for a person to say.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use tokio::{fs, sync::Mutex};

use crate::{
    abc,
    align::align,
    error::{AppError, Result},
    instrument::Instrument,
    library::{Library, now, read_folder, read_json, write_file, write_json},
    plucked,
    solo::solo,
    time::to_f64,
    tune::Tune,
    yue2::{self, TOKENS_PER_SECOND, Yue2},
};

/// A trace of bowing this small is not worth playing a take again for.
const TRACE: f64 = 0.03;
/// How often to have a take played again from where a bow came in, and for how long to go on trying.
const RETRIES: u64 = 5;
const PATIENCE: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Take {
    pub id: String,
    pub instrument: String,
    pub style: String,
    pub seed: u64,
    pub abc: String,
    /// The tune as it was when recorded, so later edits can't put the cursor out.
    pub tune: Tune,
    pub created: u64,
    pub status: Status,
    /// What the listener decided.
    #[serde(default)]
    pub kept: Option<bool>,
    #[serde(default)]
    pub report: Option<Report>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Status {
    Recording,
    Ready,
    Failed { reason: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    pub seconds: f64,
    pub checks: Vec<Check>,
    /// Where each played bar starts in the recording, plus the end. Empty when the score couldn't be followed.
    pub bar_starts: Vec<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Check {
    pub name: String,
    pub verdict: Verdict,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Good,
    Doubtful,
    Bad,
}

/// The name of the check for bowing.
const PLUCKED: &str = "Plucked";

pub struct Studio {
    pub library: Arc<Library>,
    pub yue2: Yue2,
    /// Takes being made by this process, to tell them from ones a restart cut off.
    busy: Mutex<Vec<String>>,
}

impl Studio {
    pub fn new(library: Arc<Library>, yue2: Yue2) -> Self {
        Self { library, yue2, busy: Mutex::default() }
    }

    pub async fn takes(&self, tune: &str) -> Result<Vec<Take>> {
        let mut takes: Vec<Take> = read_folder(&self.library.takes_folder(tune)?).await?;
        let busy = self.busy.lock().await;
        for take in &mut takes {
            if take.status == Status::Recording && !busy.contains(&take.id) {
                take.status = Status::Failed { reason: "Orpheus was closed while this was being recorded.".into() };
            }
        }
        takes.sort_by_key(|t| std::cmp::Reverse(t.created));
        Ok(takes)
    }

    pub async fn take(&self, tune: &str, id: &str) -> Result<Take> {
        read_json(&self.library.take_path(tune, id, "json")?).await?.ok_or_else(|| AppError::not_found("recording"))
    }

    /// Starts a recording and returns at once; the take's status says how it is going.
    pub async fn start(self: &Arc<Self>, tune: Tune, instrument: &'static Instrument, mood: &str, seed: u64) -> Result<Take> {
        let (fitted, _) = crate::arrange::fit(&tune, instrument);
        let created = now();
        let take = Take {
            id: format!("take-{created}"),
            instrument: instrument.id.clone(),
            style: yue2::style(&fitted, instrument, mood),
            seed,
            abc: abc::write_for_yue2(&solo(&fitted, instrument)),
            tune: fitted,
            created,
            status: Status::Recording,
            kept: None,
            report: None,
        };
        self.busy.lock().await.push(take.id.clone());
        write_json(&self.library.take_path(&tune.id, &take.id, "json")?, &take).await?;
        let (studio, mut job) = (Arc::clone(self), take.clone());
        tokio::spawn(async move {
            match studio.make(&tune.id, &job, instrument).await {
                Ok(report) => (job.status, job.report) = (Status::Ready, Some(report)),
                Err(e) => job.status = Status::Failed { reason: e.message },
            }
            // The tune may have been deleted meanwhile; then there is nowhere to put the result.
            if studio.library.tune(&tune.id).await.is_ok()
                && let Ok(path) = studio.library.take_path(&tune.id, &job.id, "json")
                && let Err(e) = write_json(&path, &job).await
            {
                eprintln!("Could not save {}: {e}", job.id);
            }
            studio.busy.lock().await.retain(|id| *id != job.id);
        });
        Ok(take)
    }

    /// YuE2 often starts out plucked and then brings in a bow. So when that happens, what came before is kept, and it
    /// plays on from there again. The take with the fewest
    /// other faults and then the least bowing wins.
    async fn make(&self, tune: &str, take: &Take, instrument: &Instrument) -> Result<Report> {
        let score = Arc::new(solo(&take.tune, instrument));
        let started = Instant::now();
        let mut best: Option<((usize, f64), Vec<u8>, Report)> = None;
        let (mut kept, mut from, mut back) = (Vec::new(), 0.0, 0.0);
        for again in 0..=RETRIES {
            let seed = take.seed + again;
            let performance = match self.yue2.record(&take.abc, &take.style, seed, length(&take.tune), &kept).await {
                Ok(performance) => performance,
                // A take with some bowing is better than none.
                Err(e) if best.is_none() => return Err(e),
                Err(_) => break,
            };
            self.library.tune(tune).await?;
            let (score, flac) = (Arc::clone(&score), performance.flac);
            let (report, bowing, flac) = tokio::task::spawn_blocking(move || check(&score, &flac).map(|(r, b)| (r, b, flac)))
                .await
                .map_err(|_| AppError::upstream("The recording arrived, but checking it failed."))??;
            let faults = report.checks.iter().filter(|c| c.verdict == Verdict::Bad && c.name != PLUCKED).count();
            if best.as_ref().is_none_or(|(least, ..)| (faults, bowing.share) < *least) {
                best = Some(((faults, bowing.share), flac, report));
            }
            let more = bowing.share >= TRACE && started.elapsed() < PATIENCE;
            let Some(bow) = bowing.first.filter(|_| more) else { break };
            // The moment it is noticed is a little late. If going on from here failed before, go back further.
            let at = (bow - 1.0).max(0.0);
            back = if at < from + 1.0 { back + 2.0 } else { 0.0 };
            from = at;
            kept = performance.tokens;
            kept.truncate(((at - back).max(0.0) * TOKENS_PER_SECOND) as usize);
        }
        let (_, flac, report) = best.expect("the first try either gives a take or returns");
        write_file(&self.library.take_path(tune, &take.id, "flac")?, &flac).await?;
        Ok(report)
    }

    pub async fn judge(&self, tune: &str, id: &str, kept: Option<bool>) -> Result<Take> {
        let mut take = self.take(tune, id).await?;
        take.kept = kept;
        write_json(&self.library.take_path(tune, id, "json")?, &take).await?;
        Ok(take)
    }

    pub async fn remove(&self, tune: &str, id: &str) -> Result<()> {
        if self.busy.lock().await.iter().any(|b| b == id) {
            return Err(AppError::bad("This one is still being recorded."));
        }
        self.take(tune, id).await?;
        fs::remove_file(self.library.take_path(tune, id, "json")?).await?;
        match fs::remove_file(self.library.take_path(tune, id, "flac")?).await {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}

struct Sound {
    mono: Vec<f32>,
    rate: u32,
    clipped: usize,
}

fn decode(flac: &[u8]) -> Result<Sound> {
    let damaged = |_| AppError::upstream("The recording can't be read.");
    let mut reader = claxon::FlacReader::new(flac).map_err(damaged)?;
    let info = reader.streaminfo();
    let channels = info.channels as usize;
    let full = (1i64 << (info.bits_per_sample - 1)) as f32;
    let (mut mono, mut clipped) = (Vec::new(), 0);
    let (mut sum, mut count) = (0f32, 0);
    for sample in reader.samples() {
        let x = sample.map_err(damaged)? as f32 / full;
        clipped += usize::from(x.abs() >= 0.9999);
        sum += x;
        count += 1;
        if count == channels {
            mono.push(sum / channels as f32);
            (sum, count) = (0.0, 0);
        }
    }
    Ok(Sound { mono, rate: info.sample_rate, clipped })
}

/// How many seconds a tune lasts, repeats included.
fn length(tune: &Tune) -> f64 {
    to_f64(tune.bar_length()) * 60.0 / tune.tempo * tune.unfold().bars.len() as f64
}

struct Bowing {
    /// The part of the take that sounds bowed, from 0 to 1.
    share: f64,
    /// When that starts, in seconds.
    first: Option<f64>,
}

/// `tune` is the tune as YuE2 was given it.
fn check(tune: &Tune, flac: &[u8]) -> Result<(Report, Bowing)> {
    let sound = decode(flac)?;
    let seconds = sound.mono.len() as f64 / f64::from(sound.rate);
    let played = tune.unfold();
    let wanted = length(tune);
    let mut checks = Vec::new();
    let mut add = |name: &str, verdict, detail: String| checks.push(Check { name: name.into(), verdict, detail });

    let (verdict, detail) = if seconds < wanted * 0.92 {
        (Verdict::Bad, format!("Stops after {seconds:.0} of about {wanted:.0} seconds."))
    } else {
        (Verdict::Good, format!("{seconds:.0} seconds, as the score asks."))
    };
    add("Complete", verdict, detail);

    let (verdict, detail) = match sound.clipped {
        0 => (Verdict::Good, "No distortion from clipping.".to_string()),
        n if n < 500 => (Verdict::Doubtful, format!("{n} samples hit the ceiling. You may not hear it.")),
        n => (Verdict::Bad, format!("{n} samples hit the ceiling, so it probably crackles.")),
    };
    add("Clean", verdict, detail);

    let found = align(tune, &sound.mono, sound.rate);
    let mut bar_starts = Vec::new();
    // Where the score can't be followed, the notes are looked for on the beat.
    let on_the_beat = || (0..=played.bars.len()).map(|b| b as f64 * wanted / played.bars.len() as f64).collect();
    let starts = found.as_ref().filter(|f| f.likeness >= 0.55).map_or_else(on_the_beat, |f| f.bar_starts.clone());
    let moments = plucked::listen(tune, &starts, &sound.mono, sound.rate);
    let bowed: Vec<f64> = moments.iter().filter(|(_, bowed)| *bowed).map(|(at, _)| *at).collect();
    let bowing = Bowing { share: bowed.len() as f64 / moments.len().max(1) as f64, first: bowed.first().copied() };
    let (verdict, detail) = match bowing.first {
        _ if moments.is_empty() => (Verdict::Doubtful, "Too few notes to tell whether they are plucked.".to_string()),
        None => (Verdict::Good, "Sounds plucked throughout.".to_string()),
        Some(first) => (
            if bowing.share < 0.15 { Verdict::Doubtful } else { Verdict::Bad },
            format!("{:.0}% sounds bowed, like a cello or fiddle, from {}:{:02}.", (bowing.share * 100.0).max(1.0), first as u64 / 60, first as u64 % 60),
        ),
    };
    add(PLUCKED, verdict, detail);
    match found {
        Some(found) if found.likeness >= 0.55 => {
            let first = found.bar_starts[0];
            let last = *found.bar_starts.last().expect("there is at least one bar");
            let speed = wanted / (last - first).max(1.0);
            let wander = found
                .bar_starts
                .iter()
                .enumerate()
                .map(|(i, at)| (at - first - (last - first) * i as f64 / played.bars.len() as f64).abs())
                .fold(0.0, f64::max);
            let verdict = if wander < 1.5 && (speed - 1.0).abs() < 0.04 {
                Verdict::Good
            } else if wander < 4.0 && (speed - 1.0).abs() < 0.1 {
                Verdict::Doubtful
            } else {
                Verdict::Bad
            };
            let speed_words = match (speed - 1.0) * 100.0 {
                p if p.abs() < 0.5 => "On tempo".to_string(),
                p if p > 0.0 => format!("{p:.1}% fast"),
                p => format!("{:.1}% slow", -p),
            };
            let verdict_steady = verdict;
            add("Steady", verdict, format!("{speed_words}, wandering by up to {wander:.1} seconds."));

            let silent: Vec<usize> = (0..played.bars.len())
                .filter(|&bar| {
                    let edge = |i: usize| ((found.bar_starts[i] * f64::from(sound.rate)) as usize).min(sound.mono.len());
                    let slice = &sound.mono[edge(bar)..edge(bar + 1).max(edge(bar))];
                    let loudness = (slice.iter().map(|x| x * x).sum::<f32>() / slice.len().max(1) as f32).sqrt();
                    let start = tune.bar_length() * crate::time::whole(bar as i64);
                    let scored = played.melody.iter().any(|(_, n)| n.at < start + tune.bar_length() && n.end() > start);
                    scored && loudness < 0.003
                })
                .collect();
            let (verdict, detail) = if silent.is_empty() {
                (Verdict::Good, "Every bar with notes makes a sound.".to_string())
            } else {
                (Verdict::Bad, format!("{} bars that should sound are silent, from bar {}.", silent.len(), silent[0] + 1))
            };
            add("No gaps", verdict, detail);
            // A cursor led by a bad match would point at the wrong bars.
            if verdict_steady != Verdict::Bad {
                bar_starts = found.bar_starts;
            }
        }
        _ => add("Steady", Verdict::Bad, "The recording doesn't seem to follow the score.".into()),
    }
    Ok((Report { seconds, checks, bar_starts }, bowing))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks a real recording: `TAKE_ABC=x.abc TAKE_FLAC=x.flac cargo test real_take -- --ignored --nocapture`
    #[test]
    #[ignore = "needs a recording"]
    fn real_take() {
        let score = std::fs::read_to_string(std::env::var("TAKE_ABC").unwrap()).unwrap();
        let tune = abc::read(&score).unwrap();
        let flac = std::fs::read(std::env::var("TAKE_FLAC").unwrap()).unwrap();
        let sound = decode(&flac).unwrap();
        println!("likeness {:?}", align(&tune, &sound.mono, sound.rate).map(|a| a.likeness));
        let (report, _) = check(&tune, &flac).unwrap();
        for c in &report.checks {
            println!("{:?} {}: {}", c.verdict, c.name, c.detail);
        }
    }
}
