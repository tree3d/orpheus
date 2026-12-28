//! The HTTP face. Routes that only turn a tune into something else take the tune itself, so a sketch can be
//! seen and heard before it is kept.

use std::{
    collections::{HashMap, VecDeque},
    hash::{DefaultHasher, Hash, Hasher},
    path::PathBuf,
    sync::Arc,
};

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, FromRequest, Path, Request, State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio::sync::Mutex;
use tower_http::services::ServeFile;

use crate::{
    abc,
    arrange::{self, Change},
    band::Band,
    engrave::engrave,
    error::{AppError, Result},
    export,
    fingering::Hand,
    fuller::Level,
    instrument::{self, Instrument},
    library::{Library, Pass, Progress},
    room::{self, Room},
    sketch::{self, Brief},
    style,
    stems::{self, Stem},
    synth,
    takes::{Studio, Take},
    tune::Tune,
};

pub struct App {
    pub library: Arc<Library>,
    pub studio: Arc<Studio>,
    pub lilypond: Option<PathBuf>,
    pub sounds: Mutex<SoundCache>,
}

type Shared = State<Arc<App>>;

/// Recently made stems. Moving between two tempos should not mean making them again.
#[derive(Default)]
pub struct SoundCache {
    made: HashMap<u64, Bytes>,
    order: VecDeque<u64>,
    size: usize,
}

impl SoundCache {
    const LIMIT: usize = 300 << 20;

    fn keep(&mut self, key: u64, sound: Bytes) {
        if self.made.contains_key(&key) {
            return;
        }
        self.size += sound.len();
        self.made.insert(key, sound);
        self.order.push_back(key);
        while self.size > Self::LIMIT
            && let Some(oldest) = self.order.pop_front()
        {
            self.size -= self.made.remove(&oldest).map_or(0, |s| s.len());
        }
    }
}

/// `Json`, but a bad request is answered in our own error format.
struct Body<T>(T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for Body<T> {
    type Rejection = AppError;

    async fn from_request(request: Request, state: &S) -> Result<Self> {
        match Json::<T>::from_request(request, state).await {
            Ok(Json(value)) => Ok(Self(value)),
            Err(e) => Err(AppError { status: JsonRejection::status(&e), message: format!("The request can't be read: {}", e.body_text()) }),
        }
    }
}

pub fn routes(app: Arc<App>) -> Router {
    Router::new()
        .route("/api/extras", get(extras))
        .route("/api/instruments", get(async || Json(instrument::all())))
        .route("/api/tunes", get(list_tunes).post(create_tune))
        .route("/api/tunes/{id}", get(get_tune).put(update_tune).delete(remove_tune))
        .route("/api/tunes/{id}/progress/{instrument}", get(get_progress).post(record_pass))
        .route("/api/tunes/{id}/takes", get(list_takes).post(start_take))
        .route("/api/tunes/{id}/takes/{take}", axum::routing::patch(judge_take).delete(remove_take))
        .route("/api/tunes/{id}/takes/{take}/sound", get(take_sound))
        .route("/api/read-abc", post(read_abc))
        .route("/api/sketch", post(make_sketches))
        .route("/api/plan", post(make_plan))
        .route("/api/arrange", post(rearrange))
        .route("/api/room", post(open_room))
        .route("/api/stem", post(make_stem))
        .route("/api/export/{format}", post(make_export))
        .route("/api/{*rest}", axum::routing::any(async || AppError::not_found("route")))
        .layer(DefaultBodyLimit::max(8 << 20))
        .with_state(app)
}

async fn extras(State(app): Shared) -> Json<Value> {
    Json(json!({ "yue2": app.studio.yue2.health().await, "lilypond": app.lilypond.is_some() }))
}

#[derive(Serialize)]
struct Listed {
    #[serde(flatten)]
    tune: Tune,
    bar_count: usize,
    progress: Progress,
}

async fn list_tunes(State(app): Shared) -> Result<Json<Vec<Listed>>> {
    let mut listed = Vec::new();
    for tune in app.library.tunes().await? {
        let progress = app.library.best_progress(&tune.id).await?;
        listed.push(Listed { bar_count: tune.bar_count(), progress, tune });
    }
    Ok(Json(listed))
}

async fn create_tune(State(app): Shared, Body(tune): Body<Tune>) -> Result<(StatusCode, Json<Tune>)> {
    Ok((StatusCode::CREATED, Json(app.library.create(tune).await?)))
}

async fn get_tune(State(app): Shared, Path(id): Path<String>) -> Result<Json<Tune>> {
    Ok(Json(app.library.tune(&id).await?))
}

async fn update_tune(State(app): Shared, Path(id): Path<String>, Body(tune): Body<Tune>) -> Result<Json<Tune>> {
    Ok(Json(app.library.update(&id, tune).await?))
}

async fn remove_tune(State(app): Shared, Path(id): Path<String>) -> Result<StatusCode> {
    app.library.remove(&id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Progress is kept for an instrument, and by itself for its intermediate level: `ukulele`, `ukulele-intermediate`.
fn player(id: &str) -> Result<&'static Instrument> {
    instrument::find(id.strip_suffix("-intermediate").unwrap_or(id))
}

async fn get_progress(State(app): Shared, Path((id, instrument)): Path<(String, String)>) -> Result<Json<Progress>> {
    player(&instrument)?;
    Ok(Json(app.library.progress(&id, &instrument).await?))
}

async fn record_pass(
    State(app): Shared,
    Path((id, instrument)): Path<(String, String)>,
    Body(pass): Body<Pass>,
) -> Result<Json<Progress>> {
    player(&instrument)?;
    Ok(Json(app.library.record_pass(&id, &instrument, &pass).await?))
}

async fn list_takes(State(app): Shared, Path(id): Path<String>) -> Result<Json<Vec<Take>>> {
    Ok(Json(app.studio.takes(&id).await?))
}

#[derive(Deserialize)]
struct TakeRequest {
    instrument: String,
    #[serde(default)]
    level: Level,
    background: Option<Band>,
    #[serde(default)]
    mood: String,
    seed: u64,
}

async fn start_take(State(app): Shared, Path(id): Path<String>, Body(ask): Body<TakeRequest>) -> Result<(StatusCode, Json<Take>)> {
    if ask.mood.len() > 400 {
        return Err(AppError::bad("Describe the mood in a sentence or two."));
    }
    if ask.background == Some(Band::Own) && ask.mood.trim().is_empty() {
        return Err(AppError::bad("Say what the background should sound like."));
    }
    let tune = app.library.tune(&id).await?;
    let take = app.studio.start(tune, instrument::find(&ask.instrument)?, ask.level, ask.background, &ask.mood, ask.seed).await?;
    Ok((StatusCode::ACCEPTED, Json(take)))
}

#[derive(Deserialize)]
struct Judgement {
    kept: Option<bool>,
}

async fn judge_take(State(app): Shared, Path((id, take)): Path<(String, String)>, Body(judged): Body<Judgement>) -> Result<Json<Take>> {
    Ok(Json(app.studio.judge(&id, &take, judged.kept).await?))
}

async fn remove_take(State(app): Shared, Path((id, take)): Path<(String, String)>) -> Result<StatusCode> {
    app.studio.remove(&id, &take).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Served as a file so that the browser can skip about in it.
async fn take_sound(State(app): Shared, Path((id, take)): Path<(String, String)>, request: Request) -> Result<Response> {
    let path = app.library.take_path(&id, &take, "flac")?;
    match ServeFile::new(path).try_call(request).await {
        Ok(response) => Ok(response.map(axum::body::Body::new)),
        Err(e) => Err(e.into()),
    }
}

#[derive(Deserialize)]
struct AbcText {
    abc: String,
}

async fn read_abc(Body(ask): Body<AbcText>) -> Result<Json<Tune>> {
    abc::read(&ask.abc).map(Json).map_err(AppError::bad)
}

#[derive(Deserialize)]
struct SketchRequest {
    #[serde(flatten)]
    brief: Brief,
    count: u64,
}

async fn make_sketches(Body(ask): Body<SketchRequest>) -> Result<Json<Vec<Tune>>> {
    if !ask.brief.key.is_valid() {
        return Err(AppError::bad("That key can't be written."));
    }
    if !style::offers(ask.brief.style, ask.brief.dance, ask.brief.key.mode) {
        return Err(AppError::bad("That style doesn't have this dance in this colour."));
    }
    let seeds = (0..ask.count.clamp(1, 8)).map(|i| ask.brief.seed.wrapping_add(i));
    Ok(Json(seeds.map(|seed| sketch::sketch(&Brief { seed, ..ask.brief.clone() })).collect()))
}

#[derive(Deserialize)]
struct PlanRequest {
    prompt: String,
    seed: u64,
}

async fn make_plan(State(app): Shared, Body(ask): Body<PlanRequest>) -> Result<Json<Tune>> {
    let prompt = ask.prompt.trim();
    if prompt.is_empty() || prompt.len() > 1000 {
        return Err(AppError::bad("Describe the tune in a sentence or two."));
    }
    Ok(Json(app.studio.yue2.plan(prompt, ask.seed).await?))
}

#[derive(Deserialize)]
struct ArrangeRequest {
    tune: Tune,
    change: Change,
}

async fn rearrange(Body(ask): Body<ArrangeRequest>) -> Result<Json<Tune>> {
    ask.tune.validate()?;
    let changed = arrange::apply(&ask.tune, &ask.change).map_err(AppError::bad)?;
    changed.validate()?;
    Ok(Json(changed))
}

#[derive(Deserialize)]
struct OnInstrument {
    tune: Tune,
    instrument: String,
    #[serde(default)]
    hand: Hand,
    #[serde(default)]
    level: Level,
}

impl OnInstrument {
    fn checked(&self) -> Result<&'static Instrument> {
        self.tune.validate()?;
        instrument::find(&self.instrument)
    }
}

async fn open_room(Body(ask): Body<OnInstrument>) -> Result<Json<Room>> {
    let instrument = ask.checked()?;
    Ok(Json(room::room(&ask.tune, instrument, ask.hand, ask.level)))
}

#[derive(Deserialize)]
struct StemRequest {
    #[serde(flatten)]
    on: OnInstrument,
    stem: Stem,
    /// A recorded background to use as the backing.
    background: Option<String>,
    /// 1 is full tempo.
    pace: f64,
}

async fn make_stem(State(app): Shared, body: Bytes) -> Result<Response> {
    let key = {
        let mut hasher = DefaultHasher::new();
        body.hash(&mut hasher);
        hasher.finish()
    };
    let kept = app.sounds.lock().await.made.get(&key).cloned();
    let sound = if let Some(sound) = kept {
        sound
    } else {
        let ask: StemRequest = serde_json::from_slice(&body).map_err(|e| AppError::bad(format!("The request can't be read: {e}")))?;
        let instrument = ask.on.checked()?;
        if !(0.25..=2.0).contains(&ask.pace) {
            return Err(AppError::bad("The pace must be between a quarter and double."));
        }
        let sound = if let (Stem::Backing, Some(take)) = (ask.stem, &ask.background) {
            let (tune, _) = arrange::fit(&ask.on.tune, instrument);
            Bytes::from(app.studio.background(take, &tune, ask.pace).await?)
        } else {
            let made = tokio::task::spawn_blocking(move || {
                let placed = room::place(&ask.on.tune, instrument, ask.on.hand, ask.on.level);
                let sound = stems::render(&placed.tune, instrument, &placed.places, &placed.under, ask.stem, ask.pace);
                Bytes::from(synth::wav(&[sound], synth::RATE as u32))
            });
            made.await.map_err(|_| AppError::bad("This tune could not be turned into sound."))?
        };
        app.sounds.lock().await.keep(key, sound.clone());
        sound
    };
    Ok(([(header::CONTENT_TYPE, "audio/wav")], sound).into_response())
}

async fn make_export(State(app): Shared, Path(format): Path<String>, Body(ask): Body<OnInstrument>) -> Result<Response> {
    let instrument = ask.checked()?;
    let placed = room::place(&ask.tune, instrument, ask.hand, ask.level);
    let score = || export::lilypond(&placed.tune, instrument, &engrave(&placed.tune, instrument, &placed.places, &placed.under));
    let (kind, bytes) = match format.as_str() {
        "mid" => ("audio/midi", export::midi(&placed.tune, &placed.under)),
        "abc" => ("text/vnd.abc", abc::write_for_yue2(&placed.tune).into_bytes()),
        "ly" => ("text/plain; charset=utf-8", score().into_bytes()),
        "pdf" => {
            let lilypond = app.lilypond.as_ref().ok_or_else(|| AppError::bad("LilyPond isn't installed, so there is no PDF."))?;
            ("application/pdf", export::pdf(lilypond, &score()).await?)
        }
        _ => return Err(AppError::not_found("format")),
    };
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, header::HeaderValue::from_static(kind));
    Ok((headers, bytes).into_response())
}
