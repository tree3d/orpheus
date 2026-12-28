//! Orpheus: make instrumental tunes and learn to play them.

mod abc;
mod align;
mod api;
mod arrange;
mod band;
mod beat;
mod duet;
mod engrave;
mod error;
mod export;
mod fingering;
mod fuller;
mod instrument;
mod library;
mod plucked;
mod room;
mod sketch;
mod solo;
mod stems;
mod stretch;
mod style;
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

/// Where things are kept.
struct Places {
    /// The web app, ready to hand out.
    pages: PathBuf,
    /// The player's tunes, progress and recordings.
    data: PathBuf,
    /// The script that runs YuE2.
    script: PathBuf,
    /// Where YuE2 itself is installed.
    yue2: PathBuf,
    /// Started by a double click, by someone who has never seen the source.
    downloaded: bool,
}

/// The download has its pages beside the program. Tunes and YuE2 are kept apart from it, in the player's own folder,
/// so that a new version can simply replace the old one. A build from source keeps everything in the project.
fn places() -> Places {
    let beside = env::current_exe().ok().and_then(|exe| Some(exe.parent()?.to_path_buf()));
    if let Some(home) = beside.filter(|home| home.join("pages/200.html").is_file()) {
        let own = env::var_os("LOCALAPPDATA").map_or_else(|| home.clone(), |folder| PathBuf::from(folder).join("Orpheus"));
        return Places {
            pages: home.join("pages"),
            data: own.join("data"),
            script: home.join("yue2/worker.py"),
            yue2: own.join("yue2"),
            downloaded: true,
        };
    }
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap_or(Path::new("."));
    Places {
        pages: project.join("web/.output/public"),
        data: project.join("data"),
        script: project.join("yue2/worker.py"),
        yue2: project.join("yue2"),
        downloaded: false,
    }
}

fn open_browser(address: &str) {
    if cfg!(windows) {
        // If this fails, the address is still in the window.
        let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", address]).spawn();
    }
}

#[tokio::main]
async fn main() {
    let places = places();
    let downloaded = places.downloaded;
    if let Err(e) = run(places).await {
        eprintln!("Orpheus could not start: {e}");
        if downloaded {
            // The window closes with the program, and would take the reason with it.
            eprintln!("Press Enter to close this window.");
            let _ = std::io::stdin().read_line(&mut String::new());
        }
        std::process::exit(1);
    }
}

async fn run(places: Places) -> Result<(), Box<dyn std::error::Error>> {
    let folder = |name: &str, default: PathBuf| env::var_os(name).map_or(default, PathBuf::from);
    let data = folder("ORPHEUS_DATA", places.data);
    let pages = folder("ORPHEUS_WEB", places.pages);
    let port: u16 = setting("ORPHEUS_PORT", "5758").parse().map_err(|_| "ORPHEUS_PORT has to be a number.")?;
    let address = format!("http://127.0.0.1:{port}");

    // Only this computer can reach it: there are no accounts, and it writes files.
    let listener = match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
        Ok(listener) => listener,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            return Err(format!(
                "something else is using {address}. If that is Orpheus, it is already running and you can open that \
                 address in your browser. If not, set ORPHEUS_PORT to another number."
            )
            .into());
        }
        Err(e) => return Err(e.into()),
    };

    let library = Arc::new(Library::open(data.clone()).await.map_err(|e| e.message)?);
    let yue2 = Yue2::new(
        folder("ORPHEUS_YUE2_PYTHON", places.yue2.join(if cfg!(windows) { ".venv/Scripts/python.exe" } else { ".venv/bin/python" })),
        places.script,
        folder("ORPHEUS_YUE2_MODELS", places.yue2.join("models")),
        if places.downloaded { "Run \"Install AI music\" in Orpheus's folder." } else { "The README explains how." },
    );
    let app = App {
        studio: Arc::new(Studio::new(Arc::clone(&library), yue2)),
        library,
        lilypond: find_lilypond(),
        sounds: Default::default(),
    };
    // The web app finds its own way from any address, so unknown pages get its start page.
    let files = ServeDir::new(&pages).fallback(ServeFile::new(pages.join("200.html")));
    let routes = api::routes(Arc::new(app)).fallback_service(files);

    println!("Orpheus is at {address} and keeps its tunes in {}", data.display());
    if places.downloaded {
        println!("Leave this window open while you play. Closing it stops Orpheus.");
        open_browser(&address);
    }
    axum::serve(listener, routes).with_graceful_shutdown(async { drop(tokio::signal::ctrl_c().await) }).await?;
    Ok(())
}
