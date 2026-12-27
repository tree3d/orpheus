//! The optional AI side: YuE2, run on this computer's own GPU. Orpheus works without it.
//!
//! YuE2 is a Python package, so a small script (`yue2/worker.py`) calls it, and this file runs that script: it starts
//! it when first needed, gives it one job at a time, and stops it when it has been idle, which frees the GPU.
//!
//! YuE2 itself is not part of this project. Its weights and code are licensed CC BY-NC 4.0 by its authors, and
//! each user installs them separately.

use std::{
    path::PathBuf,
    process::Stdio,
    sync::Arc,
    time::{Duration, Instant},
};

use base64::{Engine, prelude::BASE64_STANDARD};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
    sync::Mutex,
    time::{sleep, timeout},
};

use crate::{
    abc,
    error::{AppError, Result},
    instrument::Instrument,
    tune::{Origin, Tune},
};

/// A long recording says nothing until it is finished, and slower GPUs need far longer, so this has to be generous.
const LONGEST_JOB: Duration = Duration::from_secs(30 * 60);
/// How long the model stays loaded after a job, in case another follows.
const IDLE: Duration = Duration::from_secs(5 * 60);
/// How YuE2 counts time.
pub const TOKENS_PER_SECOND: f64 = 25.0;
const NO_WORDS: &str = "[Instrumental]\n";

pub struct Yue2 {
    pub python: PathBuf,
    pub script: PathBuf,
    pub models: PathBuf,
    /// What to tell someone who hasn't installed it.
    help: &'static str,
    /// Holding this is having the GPU: there is one job at a time.
    worker: Arc<Mutex<Option<Worker>>>,
}

struct Worker {
    /// Never read, but the process ends when this is dropped.
    _process: Child,
    requests: ChildStdin,
    answers: BufReader<ChildStdout>,
    last_used: Instant,
}

pub struct Performance {
    pub flac: Vec<u8>,
    /// What YuE2 composed, [`TOKENS_PER_SECOND`] of them, from which it made the sound.
    pub tokens: Vec<u32>,
}

#[derive(Debug, Serialize)]
pub struct Health {
    pub ready: bool,
    pub detail: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Answer {
    Ok(Value),
    Error(String),
}

impl Worker {
    async fn ask(&mut self, job: &Value) -> std::io::Result<Answer> {
        self.requests.write_all(format!("{job}\n").as_bytes()).await?;
        let mut line = String::new();
        self.answers.read_line(&mut line).await?;
        Ok(serde_json::from_str(&line)?)
    }
}

impl Yue2 {
    pub fn new(python: PathBuf, script: PathBuf, models: PathBuf, help: &'static str) -> Self {
        Self { python, script, models, help, worker: Arc::default() }
    }

    /// Looks without starting anything, so asking costs nothing.
    pub async fn health(&self) -> Health {
        let missing = |detail: &str| Health { ready: false, detail: detail.into() };
        let install = |what: &str| Health { ready: false, detail: format!("{what} {}", self.help) };
        if !self.python.is_file() {
            return install("YuE2 isn't installed.");
        }
        if !["YuE2-3B", "YuE2-Vae"].iter().all(|m| self.models.join(m).join("model.safetensors").is_file()) {
            return install("YuE2's model files aren't downloaded yet.");
        }
        let gpu = Command::new("nvidia-smi").args(["--query-gpu=name", "--format=csv,noheader"]).output().await;
        match gpu {
            Ok(found) if found.status.success() => {
                let names = String::from_utf8_lossy(&found.stdout);
                Health { ready: true, detail: format!("YuE2 is ready on {}.", names.lines().next().unwrap_or("a GPU").trim()) }
            }
            _ => missing("YuE2 needs an NVIDIA GPU, and there is none here."),
        }
    }

    fn start(&self) -> Result<Worker> {
        let mut process = Command::new(&self.python)
            .arg(&self.script)
            .env("ORPHEUS_YUE2_MODELS", &self.models)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| AppError::upstream(format!("YuE2 could not start: {e}")))?;
        let requests = process.stdin.take().expect("stdin is piped");
        let answers = BufReader::new(process.stdout.take().expect("stdout is piped"));
        Ok(Worker { _process: process, requests, answers, last_used: Instant::now() })
    }

    async fn ask<T: DeserializeOwned>(&self, job: Value) -> Result<T> {
        let mut slot = self.worker.lock().await;
        // The worker only goes back after a success. If the job fails, takes too long, or whoever asked has left, it is
        // dropped, which ends the process and frees the GPU. The next job starts a new one.
        let mut worker = match slot.take() {
            Some(worker) => worker,
            None => self.start()?,
        };
        let answer = timeout(LONGEST_JOB, worker.ask(&job))
            .await
            .map_err(|_| AppError::upstream("YuE2 took too long, so we stopped it."))?
            .map_err(|_| AppError::upstream("YuE2 stopped unexpectedly. The window Orpheus runs in may say why."))?;
        let value = match answer {
            Answer::Ok(value) => value,
            Answer::Error(reason) => return Err(AppError::upstream(format!("YuE2 could not do it: {reason}"))),
        };
        let done = Instant::now();
        worker.last_used = done;
        *slot = Some(worker);
        drop(slot);

        let worker = Arc::clone(&self.worker);
        tokio::spawn(async move {
            sleep(IDLE).await;
            worker.lock().await.take_if(|w| w.last_used == done);
        });

        serde_json::from_value(value).map_err(|_| AppError::upstream("YuE2 sent something unreadable."))
    }

    /// A prompt becomes a draft score, without any sound.
    pub async fn plan(&self, prompt: &str, seed: u64) -> Result<Tune> {
        #[derive(Deserialize)]
        struct Draft {
            abc: String,
        }
        let style = format!("Instrumental, {prompt}");
        let draft: Draft = self.ask(json!({ "do": "draft", "style": style, "lyrics": NO_WORDS, "seed": seed })).await?;
        let mut tune = abc::read(&draft.abc).map_err(|e| AppError::upstream(format!("YuE2 wrote a score we can't use: {e}")))?;
        tune.origin = Origin::Yue2 { prompt: prompt.into(), seed };
        Ok(tune)
    }

    /// Records a score that lasts `seconds`. YuE2 has to be told, or it often improvises on after the end.
    /// `kept` is the start of an earlier performance to go on from, or nothing.
    pub async fn record(&self, score: &str, style: &str, seed: u64, seconds: f64, kept: &[u32]) -> Result<Performance> {
        #[derive(Deserialize)]
        struct Song {
            flac: String,
            tokens: Vec<u32>,
        }
        let job = json!({
            "do": "record", "style": style, "lyrics": NO_WORDS, "abc": score, "seed": seed, "seconds": seconds, "kept": kept,
        });
        let song: Song = self.ask(job).await?;
        let flac =
            BASE64_STANDARD.decode(song.flac).map_err(|_| AppError::upstream("YuE2's recording arrived damaged."))?;
        Ok(Performance { flac, tokens: song.tokens })
    }
}

/// The words YuE2 gets. They say how the sound is made, ask for a single player, and name no instrument that
/// shouldn't be heard.
pub fn style(tune: &Tune, instrument: &Instrument, mood: &str) -> String {
    let beats = if tune.is_compound() { tune.tempo / 1.5 } else { tune.tempo };
    let speed = if beats < 76.0 { "slow" } else if beats < 116.0 { "moderate" } else { "lively" };
    let mode = tune.key.mode.in_words();
    let mood = mood.trim();
    let mood = if mood.is_empty() { String::new() } else { format!("{mood}, ") };
    format!(
        "Instrumental, {}, {speed}, {mood}{mode}, folk, sparse, intimate, {beats:.0} BPM",
        instrument.sounds_like,
    )
}
