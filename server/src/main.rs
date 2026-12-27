//! Orpheus: make instrumental tunes and learn to play them.

mod abc;
mod align;
mod api;
mod arrange;
mod band;
mod beat;
mod engrave;
mod error;
mod export;
mod fingering;
mod instrument;
mod library;
mod plucked;
mod room;
mod sketch;
mod solo;
mod stems;
mod stretch;
mod synth;
mod takes;
mod theory;
mod time;
mod tune;
mod yue2;

use std::{
    env,
    path::{Path, PathBuf},
    sync::Arc,
};

use tower_http::services::{ServeDir, ServeFile};

use crate::{api::App, library::Library, takes::Studio, yue2::Yue2};

fn setting(name: &str, default: &str) -> String {
    env::var(name).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| default.into())
}

/// `ORPHEUS_LILYPOND`, or whatever `lilypond` is on the path.
fn find_lilypond() -> Option<PathBuf> {
    if let Some(set) = env::var_os("ORPHEUS_LILYPOND").map(PathBuf::from) {
        return set.is_file().then_some(set);
    }
    let name = format!("lilypond{}", env::consts::EXE_SUFFIX);
    env::split_paths(&env::var_os("PATH")?).map(|folder| folder.join(&name)).find(|p| p.is_file())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap_or(Path::new("."));
    let folder = |name: &str, default: &str| env::var_os(name).map_or_else(|| project.join(default), PathBuf::from);
    let data = folder("ORPHEUS_DATA", "data");
    let web = folder("ORPHEUS_WEB", "web/.output/public");
    let port: u16 = setting("ORPHEUS_PORT", "5758").parse()?;

    let library = Arc::new(Library::open(data.clone()).await.map_err(|e| e.message)?);
    let yue2 = Yue2::new(
        folder("ORPHEUS_YUE2_PYTHON", if cfg!(windows) { "yue2/.venv/Scripts/python.exe" } else { "yue2/.venv/bin/python" }),
        project.join("yue2/worker.py"),
        folder("ORPHEUS_YUE2_MODELS", "yue2/models"),
    );
    let app = App {
        studio: Arc::new(Studio::new(Arc::clone(&library), yue2)),
        library,
        lilypond: find_lilypond(),
        sounds: Default::default(),
    };
    // The web app finds its own way from any address, so unknown pages get its start page.
    let pages = ServeDir::new(&web).fallback(ServeFile::new(web.join("200.html")));
    let routes = api::routes(Arc::new(app)).fallback_service(pages);

    // Only this computer can reach it: there are no accounts, and it writes files.
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    println!("Orpheus is at http://127.0.0.1:{port} and keeps its tunes in {}", data.display());
    axum::serve(listener, routes).with_graceful_shutdown(async { drop(tokio::signal::ctrl_c().await) }).await?;
    Ok(())
}
