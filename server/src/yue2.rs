//! The optional AI side: YuE2, reached through a local gateway. Orpheus works without it.
//!
//! YuE2 itself is not part of this project. Its weights and code are licensed CC BY-NC 4.0 by its authors, and
//! each user installs them separately.

use std::time::Duration;

use base64::{Engine, prelude::BASE64_STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    abc,
    error::{AppError, Result},
    instrument::Instrument,
    theory::Mode,
    tune::{Origin, Tune},
};

pub struct Yue2 {
    base: String,
    http: reqwest::Client,
}

#[derive(Debug, Serialize)]
pub struct Health {
    pub ready: bool,
    pub detail: String,
}

pub struct Recording {
    pub flac: Vec<u8>,
    pub truncated: bool,
}

#[derive(Deserialize)]
struct Music {
    base64: String,
    #[serde(default)]
    truncated: Value,
}

const NO_WORDS: &str = "[Instrumental]\n";

impl Yue2 {
    pub fn new(base: String) -> Self {
        // A long render says nothing until it is finished, so the limit has to be generous.
        let http = reqwest::Client::builder().timeout(Duration::from_secs(900)).build().expect("a plain HTTP client");
        Self { base: base.trim_end_matches('/').into(), http }
    }

    pub async fn health(&self) -> Health {
        let ask = self.http.get(format!("{}/v1/music/health", self.base)).timeout(Duration::from_secs(25)).send();
        let answer = match ask.await {
            Ok(response) => response.json::<Value>().await.ok(),
            Err(_) => None,
        };
        let Some(answer) = answer else {
            return Health { ready: false, detail: format!("No music gateway answers at {}.", self.base) };
        };
        let yes = |path: &str| answer.pointer(path).and_then(Value::as_bool).unwrap_or(false);
        if !yes("/gpu/cudaAvailable") {
            return Health { ready: false, detail: "The gateway is running, but it can't use a GPU.".into() };
        }
        if !yes("/models/modelReady") || !yes("/models/vaeReady") {
            return Health { ready: false, detail: "The gateway is running, but YuE2 isn't downloaded yet.".into() };
        }
        let gpu = answer.pointer("/gpu/name").and_then(Value::as_str).unwrap_or("a GPU");
        Health { ready: true, detail: format!("YuE2 is ready on {gpu}.") }
    }

    async fn post(&self, route: &str, body: Value) -> Result<Value> {
        let response = self
            .http
            .post(format!("{}/v1/music/{route}", self.base))
            .json(&body)
            .send()
            .await
            .map_err(|e| AppError::upstream(if e.is_timeout() { "YuE2 took too long, so we stopped waiting." } else { "The music gateway isn't answering." }))?;
        let status = response.status();
        let answer: Value = response.json().await.map_err(|_| AppError::upstream("The music gateway sent something unreadable."))?;
        if status.is_success() {
            return Ok(answer);
        }
        let reason = answer.pointer("/error/message").and_then(Value::as_str).unwrap_or("no reason given");
        Err(AppError::upstream(format!("YuE2 could not do it: {reason}")))
    }

    /// A prompt becomes a draft score, without any sound.
    pub async fn plan(&self, prompt: &str, seed: u64) -> Result<Tune> {
        let style = format!("Instrumental, {prompt}");
        let answer = self.post("plan", json!({ "style": style, "lyrics": NO_WORDS, "cot": "full", "seed": seed })).await?;
        let text = answer.pointer("/plan/abc").and_then(Value::as_str).ok_or_else(|| AppError::upstream("YuE2 sent no score back."))?;
        let mut tune = abc::read(text).map_err(|e| AppError::upstream(format!("YuE2 wrote a score we can't use: {e}")))?;
        tune.origin = Origin::Yue2 { prompt: prompt.into(), seed };
        Ok(tune)
    }

    pub async fn record(&self, score: &str, style: &str, seed: u64) -> Result<Recording> {
        let body = json!({ "style": style, "lyrics": NO_WORDS, "abc": score, "cot": "full", "seed": seed, "outputFormat": "flac" });
        let mut answer = self.post("edit", body).await?;
        let music: Music = serde_json::from_value(answer["music"].take()).map_err(|_| AppError::upstream("YuE2 sent no recording back."))?;
        let flac = BASE64_STANDARD.decode(music.base64).map_err(|_| AppError::upstream("YuE2's recording arrived damaged."))?;
        let truncated = match &music.truncated {
            Value::Bool(cut) => *cut,
            Value::Object(parts) => parts.values().any(|v| v.as_bool() == Some(true)),
            _ => false,
        };
        Ok(Recording { flac, truncated })
    }
}

/// The words YuE2 gets. They say how the sound is made, and name no instrument that shouldn't be heard.
pub fn style(tune: &Tune, instrument: &Instrument, mood: &str) -> String {
    let beats = if tune.is_compound() { tune.tempo / 1.5 } else { tune.tempo };
    let speed = if beats < 76.0 { "slow" } else if beats < 116.0 { "moderate" } else { "lively" };
    let mode = match tune.key.mode {
        Mode::Major | Mode::Mixolydian => "major key",
        Mode::Minor | Mode::Dorian => "minor key",
    };
    let mood = mood.trim();
    let mood = if mood.is_empty() { String::new() } else { format!("{mood}, ") };
    format!(
        "Instrumental, {speed} {}/{} folk tune, {}, {mood}{mode}, acoustic, no vocals, {beats:.0} BPM",
        tune.metre.0, tune.metre.1, instrument.sounds_like,
    )
}
