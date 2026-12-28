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
    band::{self, Band},
    beat, duet,
    error::{AppError, Result},
    fingering::Hand,
    fuller::Level,
    instrument::Instrument,
    library::{Library, now, read_folder, read_json, write_file, write_json},
    plucked, room,
    solo::{accompaniment, solo},
    stretch::stretch,
    time::to_f64,
    tune::Tune,
    yue2::{self, TOKENS_PER_SECOND, Yue2},
};

/// A trace of bowing this small is not worth playing a take again for.
const TRACE: f64 = 0.03;
/// How often to have a take played again from where a bow came in, and for how long to go on trying.
const RETRIES: u64 = 5;
/// How often to try for a background that keeps time.
const BACKGROUND_TRIES: u64 = 4;
/// How often to try for bass and chords that keep to the score.
const UNDER_TRIES: u64 = 3;
const PATIENCE: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Take {
    pub id: String,
    pub instrument: String,
    pub style: String,
    pub seed: u64,
    /// Who plays, if this is a background to practise over and not the tune itself.
    #[serde(default)]
    pub background: Option<Band>,
    /// With bass and chords, or the melody alone.
    #[serde(default)]
    pub level: Level,
    /// What the player asked for, in their own words.
    #[serde(default)]
    pub mood: String,
    pub abc: String,
    /// The score of the second take, for the bass and chords.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub under: Option<String>,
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
const CLEAN: &str = "Clean";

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
    /// With a band it is a background: the same bars and chords without the melody.
    pub async fn start(
        self: &Arc<Self>,
        tune: Tune,
        instrument: &'static Instrument,
        level: Level,
        background: Option<Band>,
        mood: &str,
        seed: u64,
    ) -> Result<Take> {
        let (fitted, _) = crate::arrange::fit(&tune, instrument);
        let scores = Scores::of(&fitted, instrument, level);
        // A tune without chords has nothing to put under it.
        let level = if background.is_none() && scores.under.is_some() { Level::Intermediate } else { Level::Basic };
        let (style, score) = match background {
            Some(band) => (band::style(&fitted, band, mood), &band::score(&fitted)),
            None => (yue2::style(&fitted, instrument, mood), &scores.melody),
        };
        let created = now();
        let take = Take {
            id: format!("take-{created}"),
            instrument: instrument.id.clone(),
            style,
            seed,
            background,
            level,
            mood: mood.trim().into(),
            abc: abc::write_for_yue2(score),
            under: scores.under.as_ref().filter(|_| level == Level::Intermediate).map(abc::write_for_yue2),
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
            let made = match background {
                Some(_) => studio.make_background(&tune.id, &job).await,
                None => studio.make(&tune.id, &job, Scores::of(&job.tune, instrument, job.level)).await,
            };
            match made {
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
    async fn perform(&self, tune: &str, take: &Take, abc: &str, score: Tune, seed: u64) -> Result<(Vec<u8>, Report)> {
        let score = Arc::new(score);
        let started = Instant::now();
        let mut best: Option<((usize, f64), Vec<u8>, Report)> = None;
        let (mut kept, mut from, mut back) = (Vec::new(), 0.0, 0.0);
        for again in 0..=RETRIES {
            let performance = match self.yue2.record(abc, &take.style, seed + again, length(&take.tune), &kept).await {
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
        Ok((flac, report))
    }

    /// The melody, and at the intermediate level a second take under it.
    async fn make(&self, tune: &str, take: &Take, scores: Scores) -> Result<Report> {
        let (mut flac, mut report) = self.perform(tune, take, &take.abc, scores.melody.clone(), take.seed).await?;
        if let (Some(score), Some(abc)) = (scores.under, &take.under) {
            let mut laid = None;
            for again in 0..UNDER_TRIES {
                // Far from the melody's own seeds, so that neither take is a copy of the other's tries.
                let made = self.perform(tune, take, abc, score.clone(), take.seed + 1000 * (again + 1)).await;
                let Ok((low, low_report)) = made else { break };
                let (high, melody, score) = (flac.clone(), scores.melody.clone(), score.clone());
                let (starts, low_starts) = (report.bar_starts.clone(), low_report.bar_starts.clone());
                laid = tokio::task::spawn_blocking(move || lay_under(&high, &melody, &starts, &low, &score, &low_starts))
                    .await
                    .map_err(|_| AppError::upstream("Putting the two takes together failed."))??;
                if laid.is_some() || report.bar_starts.is_empty() {
                    break;
                }
            }
            let (verdict, detail) = if let Some((both, starts)) = laid {
                (flac, report.bar_starts) = (both, starts);
                (Verdict::Good, "A second take, laid under the melody bar by bar.")
            } else {
                (Verdict::Bad, "Could not be lined up with the melody, so this is the melody alone.")
            };
            report.checks.push(Check { name: "Bass and chords".into(), verdict, detail: detail.into() });
        }
        write_file(&self.library.take_path(tune, &take.id, "flac")?, &flac).await?;
        Ok(report)
    }

    /// Nothing is worse to practise with than a band that doesn't keep time, so that decides which try is kept.
    async fn make_background(&self, tune: &str, take: &Take) -> Result<Report> {
        let score = Arc::new(band::score(&take.tune));
        let started = Instant::now();
        let mut best: Option<((usize, f64), Vec<u8>, Report)> = None;
        for again in 0..BACKGROUND_TRIES {
            let performance = match self.yue2.record(&take.abc, &take.style, take.seed + again, length(&take.tune), &[]).await {
                Ok(performance) => performance,
                Err(e) if best.is_none() => return Err(e),
                Err(_) => break,
            };
            self.library.tune(tune).await?;
            let (score, flac) = (Arc::clone(&score), performance.flac);
            let (report, pulse, flac) =
                tokio::task::spawn_blocking(move || check_background(&score, &flac).map(|(r, p)| (r, p, flac)))
                    .await
                    .map_err(|_| AppError::upstream("The background arrived, but checking it failed."))??;
            let faults = report.checks.iter().filter(|c| c.verdict != Verdict::Good && c.name != CLEAN).count();
            if best.as_ref().is_none_or(|(least, ..)| (faults, -pulse) < *least) {
                best = Some(((faults, -pulse), flac, report));
            }
            if faults == 0 || started.elapsed() >= PATIENCE {
                break;
            }
        }
        let (_, flac, report) = best.expect("the first try either gives a take or returns");
        write_file(&self.library.take_path(tune, &take.id, "flac")?, &flac).await?;
        Ok(report)
    }

    /// A background as a practice stem: on the same clock as the others, at any pace. `tune` is the tune as it is
    /// being practised.
    pub async fn background(&self, id: &str, tune: &Tune, pace: f64) -> Result<Vec<u8>> {
        let take = self.take(&tune.id, id).await?;
        let starts = take.report.as_ref().map(|r| r.bar_starts.clone()).unwrap_or_default();
        if take.background.is_none() || take.status != Status::Ready || starts.len() < 2 {
            return Err(AppError::bad("That background can't be played along to."));
        }
        if !same_ground(&take.tune, tune) {
            return Err(AppError::bad("The tune has changed since that background was recorded. Record a new one."));
        }
        let flac = fs::read(self.library.take_path(&tune.id, id, "flac")?).await?;
        let bar = to_f64(tune.bar_length()) * 60.0 / (tune.tempo * pace);
        tokio::task::spawn_blocking(move || {
            let sound = decode(&flac)?;
            Ok(crate::synth::wav(&on_the_clock(&sound, &starts, bar), sound.rate))
        })
        .await
        .map_err(|_| AppError::bad("That background could not be turned into sound."))?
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

/// What YuE2 is given to play: the melody, and what goes under it at the intermediate level.
struct Scores {
    melody: Tune,
    under: Option<Tune>,
}

impl Scores {
    fn of(tune: &Tune, instrument: &Instrument, level: Level) -> Scores {
        let under = match level {
            Level::Basic => vec![],
            Level::Intermediate => room::place(tune, instrument, Hand::Free, level).under,
        };
        let under = (!under.is_empty()).then(|| accompaniment(tune, &under));
        Scores { melody: solo(tune, instrument), under }
    }
}

/// Both takes in one, and where its bars start. `None` if either lost its place in the score.
fn lay_under(high: &[u8], melody: &Tune, starts: &[f64], low: &[u8], under: &Tune, low_starts: &[f64]) -> Result<Option<(Vec<u8>, Vec<f64>)>> {
    let (high, low) = (decode(high)?, decode(low)?);
    if high.rate != low.rate {
        return Ok(None);
    }
    let lead = duet::Part { score: melody, channels: &high.channels, mono: &high.mono, bars: starts };
    let follow = duet::Part { score: under, channels: &low.channels, mono: &low.mono, bars: low_starts };
    Ok(duet::join(&lead, &follow, high.rate).and_then(|d| Some((duet::flac(&d.channels, high.rate)?, d.bar_starts))))
}

struct Sound {
    channels: Vec<Vec<f32>>,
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
    let (mut parts, mut clipped) = (vec![Vec::new(); channels], 0);
    for (i, sample) in reader.samples().enumerate() {
        let x = sample.map_err(damaged)? as f32 / full;
        clipped += usize::from(x.abs() >= 0.9999);
        parts[i % channels].push(x);
    }
    let mono = (0..parts[channels - 1].len()).map(|i| parts.iter().map(|c| c[i]).sum::<f32>() / channels as f32).collect();
    Ok(Sound { channels: parts, mono, rate: info.sample_rate, clipped })
}

/// How many seconds a tune lasts, repeats included.
fn length(tune: &Tune) -> f64 {
    to_f64(tune.bar_length()) * 60.0 / tune.tempo * tune.unfold().bars.len() as f64
}

/// What any recording has to get right.
fn check_sound(sound: &Sound, wanted: f64) -> Vec<Check> {
    let seconds = sound.mono.len() as f64 / f64::from(sound.rate);
    let complete = if seconds < wanted * 0.92 {
        (Verdict::Bad, format!("Stops after {seconds:.0} of about {wanted:.0} seconds."))
    } else {
        (Verdict::Good, format!("{seconds:.0} seconds, as the score asks."))
    };
    let clean = match sound.clipped {
        0 => (Verdict::Good, "No distortion from clipping.".to_string()),
        n if n < 500 => (Verdict::Doubtful, format!("{n} samples hit the ceiling. You may not hear it.")),
        n => (Verdict::Bad, format!("{n} samples hit the ceiling, so it probably crackles.")),
    };
    [("Complete", complete), (CLEAN, clean)]
        .map(|(name, (verdict, detail))| Check { name: name.into(), verdict, detail })
        .into()
}

/// Checks a background, and says how clear its beat is.
fn check_background(score: &Tune, flac: &[u8]) -> Result<(Report, f64)> {
    let sound = decode(flac)?;
    let seconds = sound.mono.len() as f64 / f64::from(sound.rate);
    let mut checks = check_sound(&sound, length(score));
    let found = align(score, &sound.mono, sound.rate);
    let follows = found.as_ref().is_some_and(|f| f.likeness >= 0.5);
    checks.push(Check {
        name: "Chords".into(),
        verdict: if follows { Verdict::Good } else { Verdict::Doubtful },
        detail: if follows { "Follows the tune's chords." } else { "May not follow the tune's chords everywhere." }.into(),
    });
    let Some(found) = found else {
        return Ok((Report { seconds, checks, bar_starts: vec![] }, 0.0));
    };
    let beat = beat::find(score, &found.bar_starts, &sound.mono, sound.rate);
    let (verdict, detail) = match beat.pulse {
        p if p > 0.5 => (Verdict::Good, "A clear beat to play to."),
        p if p > 0.15 => (Verdict::Doubtful, "A soft beat. Add the click if you lose your place."),
        _ => (Verdict::Bad, "Loses the beat somewhere, so it may not line up with the bars."),
    };
    checks.push(Check { name: "Beat".into(), verdict, detail: detail.into() });
    Ok((Report { seconds, checks, bar_starts: beat.bar_starts }, beat.pulse))
}

/// Whether two versions of a tune have the same bars and chords, whatever the melody does and whichever octave it is in.
fn same_ground(a: &Tune, b: &Tune) -> bool {
    a.metre == b.metre && a.tempo == b.tempo && a.key == b.key && a.sections == b.sections && a.chords == b.chords
}

/// Lays a recording on the practice clock: `starts` are its bars, each to last `bar` seconds, after one empty bar.
fn on_the_clock(sound: &Sound, starts: &[f64], bar: f64) -> Vec<Vec<f32>> {
    let bars = starts.len() - 1;
    let place = |at: f64| {
        let played = at / bar - 1.0;
        let index = (played.max(0.0) as usize).min(bars - 1);
        // Before the first bar and after the last, time runs on as it does inside them.
        starts[index] + (played - index as f64) * (starts[index + 1] - starts[index])
    };
    let mut out = stretch(&sound.channels, sound.rate, (bars + 1) as f64 * bar + 1.5, place);
    let rate = f64::from(sound.rate);
    let (lead, rise) = (((bar - 0.02) * rate) as usize, (0.015 * rate) as usize);
    let samples = out.iter().map(Vec::len).sum::<usize>().max(1);
    let power = (out.iter().flatten().map(|x| x * x).sum::<f32>() / samples as f32).sqrt();
    let peak = out.iter().flatten().fold(0f32, |m, x| m.max(x.abs()));
    // As loud as the synth's own backing, so that the melody stays on top.
    let gain = (0.09 / power.max(1e-4)).min(0.8 / peak.max(1e-4));
    for channel in &mut out {
        for (i, x) in channel.iter_mut().enumerate() {
            *x *= gain * (i.saturating_sub(lead) as f32 / rise as f32).min(1.0);
        }
    }
    out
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
    let mut checks = check_sound(&sound, wanted);
    let mut add = |name: &str, verdict, detail: String| checks.push(Check { name: name.into(), verdict, detail });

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

    /// Lays one real recording under another: `DUET=melody.abc,melody.flac,under.abc,under.flac,out.flac cargo test
    /// real_duet -- --ignored --nocapture`
    #[test]
    #[ignore = "needs two recordings"]
    fn real_duet() {
        let files = std::env::var("DUET").unwrap();
        let files: Vec<&str> = files.split(',').collect();
        let part = |abc: &str, flac: &str| {
            let score = abc::read(&std::fs::read_to_string(abc).unwrap()).unwrap();
            let flac = std::fs::read(flac).unwrap();
            let starts = check(&score, &flac).unwrap().0.bar_starts;
            (score, flac, starts)
        };
        let ((melody, high, starts), (under, low, low_starts)) = (part(files[0], files[1]), part(files[2], files[3]));
        let laid = lay_under(&high, &melody, &starts, &low, &under, &low_starts).unwrap();
        println!("rough {starts:.2?}\n      {low_starts:.2?}");
        let (flac, starts) = laid.expect("both keep to the score");
        println!("fine  {starts:.2?}");
        std::fs::write(files[4], flac).unwrap();
    }

    /// The same for a background: `TAKE_JSON=x.json TAKE_FLAC=x.flac cargo test real_background -- --ignored --nocapture`
    #[test]
    #[ignore = "needs a recording"]
    fn real_background() {
        let take: Take = serde_json::from_slice(&std::fs::read(std::env::var("TAKE_JSON").unwrap()).unwrap()).unwrap();
        let flac = std::fs::read(std::env::var("TAKE_FLAC").unwrap()).unwrap();
        let (report, pulse) = check_background(&band::score(&take.tune), &flac).unwrap();
        println!("pulse {pulse:.2}");
        for c in &report.checks {
            println!("{:?} {}: {}", c.verdict, c.name, c.detail);
        }
    }
}
