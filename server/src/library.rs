//! Everything the app keeps, as plain files that can be read, copied and shared:
//!
//! ```text
//! data/tunes/<tune>.json
//! data/progress/<tune>/<instrument>.json
//! data/takes/<tune>/<take>.json and .flac
//! ```

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tokio::{fs, sync::Mutex};

use crate::{
    abc,
    error::{AppError, Result},
    tune::{Origin, Tune},
};

pub struct Library {
    root: PathBuf,
    /// Progress is read, changed and written back, so only one change may run at a time.
    writing: Mutex<()>,
}

/// What a player has learned of one tune on one instrument. Bars are written bars.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Progress {
    /// Fastest clean pass of each bar, as a percentage of full tempo.
    pub best: BTreeMap<usize, u32>,
    pub missed: BTreeMap<usize, u32>,
    pub passes: u32,
}

#[derive(Debug, Deserialize)]
pub struct Pass {
    pub bars: Vec<usize>,
    /// Percentage of full tempo.
    pub pace: u32,
    pub clean: bool,
    #[serde(default)]
    pub missed: Vec<usize>,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Ids become file names, so nothing but lower-case letters, digits and dashes gets through.
fn checked(id: &str) -> Result<&str> {
    let ok = !id.is_empty() && id.len() <= 80 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if ok { Ok(id) } else { Err(AppError::not_found("tune")) }
}

fn slug(title: &str) -> String {
    let words: Vec<String> = title
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '\'')
        .map(|w| w.replace('\'', "").to_ascii_lowercase())
        .filter(|w| !w.is_empty())
        .collect();
    let joined: String = words.join("-").chars().take(50).collect();
    let trimmed = joined.trim_matches('-');
    if trimmed.is_empty() { "tune".into() } else { trimmed.into() }
}

pub async fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    match fs::read(path).await {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Writes beside the target and then renames, so a crash can't leave half a file.
pub async fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).await?;
    }
    let draft = path.with_extension("part");
    fs::write(&draft, bytes).await?;
    Ok(fs::rename(&draft, path).await?)
}

pub async fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    write_file(path, &serde_json::to_vec_pretty(value)?).await
}

/// Every readable JSON file in a folder. One damaged file must not hide the rest.
pub async fn read_folder<T: DeserializeOwned>(folder: &Path) -> Result<Vec<T>> {
    let mut found = Vec::new();
    let mut entries = match fs::read_dir(folder).await {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(found),
        Err(e) => return Err(e.into()),
    };
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "json") {
            match read_json(&path).await {
                Ok(value) => found.extend(value),
                Err(e) => eprintln!("Skipped {}: {e}", path.display()),
            }
        }
    }
    Ok(found)
}

impl Library {
    /// Opens the library, putting the starter tunes in a new one.
    pub async fn open(root: PathBuf) -> Result<Self> {
        let library = Self { root, writing: Mutex::new(()) };
        if !fs::try_exists(library.root.join("tunes")).await? {
            for tune in starters() {
                library.create(tune).await?;
            }
        }
        Ok(library)
    }

    fn tune_path(&self, id: &str) -> Result<PathBuf> {
        Ok(self.root.join("tunes").join(format!("{}.json", checked(id)?)))
    }

    fn progress_folder(&self, tune: &str) -> Result<PathBuf> {
        Ok(self.root.join("progress").join(checked(tune)?))
    }

    pub fn takes_folder(&self, tune: &str) -> Result<PathBuf> {
        Ok(self.root.join("takes").join(checked(tune)?))
    }

    pub fn take_path(&self, tune: &str, take: &str, extension: &str) -> Result<PathBuf> {
        Ok(self.takes_folder(tune)?.join(format!("{}.{extension}", checked(take)?)))
    }

    pub async fn tunes(&self) -> Result<Vec<Tune>> {
        let mut tunes: Vec<Tune> = read_folder(&self.root.join("tunes")).await?;
        tunes.sort_by_key(|t| std::cmp::Reverse(t.updated));
        Ok(tunes)
    }

    pub async fn tune(&self, id: &str) -> Result<Tune> {
        read_json(&self.tune_path(id)?).await?.ok_or_else(|| AppError::not_found("tune"))
    }

    pub async fn create(&self, mut tune: Tune) -> Result<Tune> {
        tune.validate()?;
        let _guard = self.writing.lock().await;
        let base = slug(&tune.title);
        let mut id = base.clone();
        let mut n = 2;
        while fs::try_exists(self.tune_path(&id)?).await? {
            id = format!("{base}-{n}");
            n += 1;
        }
        tune.id = id;
        tune.updated = now();
        write_json(&self.tune_path(&tune.id)?, &tune).await?;
        Ok(tune)
    }

    pub async fn update(&self, id: &str, mut tune: Tune) -> Result<Tune> {
        tune.validate()?;
        let _guard = self.writing.lock().await;
        let before = self.tune(id).await?;
        tune.id = id.into();
        tune.updated = now();
        write_json(&self.tune_path(id)?, &tune).await?;
        // Progress belongs to the notes that were learned. If they changed, it no longer means anything.
        if (&before.melody, &before.sections, before.metre) != (&tune.melody, &tune.sections, tune.metre) {
            remove_folder(&self.progress_folder(id)?).await?;
        }
        Ok(tune)
    }

    pub async fn remove(&self, id: &str) -> Result<()> {
        let _guard = self.writing.lock().await;
        self.tune(id).await?;
        fs::remove_file(self.tune_path(id)?).await?;
        remove_folder(&self.progress_folder(id)?).await?;
        remove_folder(&self.takes_folder(id)?).await
    }

    pub async fn progress(&self, tune: &str, instrument: &str) -> Result<Progress> {
        let path = self.progress_folder(tune)?.join(format!("{}.json", checked(instrument)?));
        Ok(read_json(&path).await?.unwrap_or_default())
    }

    /// The best progress on any instrument, for the library page.
    pub async fn best_progress(&self, tune: &str) -> Result<Progress> {
        let all: Vec<Progress> = read_folder(&self.progress_folder(tune)?).await?;
        Ok(all.into_iter().max_by_key(|p| p.best.values().sum::<u32>()).unwrap_or_default())
    }

    pub async fn record_pass(&self, tune: &str, instrument: &str, pass: &Pass) -> Result<Progress> {
        let bars = self.tune(tune).await?.bar_count();
        if pass.bars.iter().chain(&pass.missed).any(|b| *b >= bars) || !(10..=200).contains(&pass.pace) {
            return Err(AppError::bad("That pass doesn't match the tune."));
        }
        let _guard = self.writing.lock().await;
        let mut progress = self.progress(tune, instrument).await?;
        progress.passes += 1;
        for bar in &pass.bars {
            if pass.clean {
                let best = progress.best.entry(*bar).or_default();
                *best = (*best).max(pass.pace.min(100));
            }
            // A bar played right cancels one earlier miss, so old trouble fades.
            if pass.clean && !pass.missed.contains(bar)
                && let Some(count) = progress.missed.get_mut(bar)
            {
                *count = count.saturating_sub(1);
            }
        }
        for bar in &pass.missed {
            *progress.missed.entry(*bar).or_default() += 1;
        }
        progress.missed.retain(|_, count| *count > 0);
        write_json(&self.progress_folder(tune)?.join(format!("{}.json", checked(instrument)?)), &progress).await?;
        Ok(progress)
    }
}

async fn remove_folder(path: &Path) -> Result<()> {
    match fs::remove_dir_all(path).await {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Traditional tunes, and one by Beethoven. The last is added last, so it shows first.
fn starters() -> impl Iterator<Item = Tune> {
    [
        (include_str!("../starters/drowsy-maggie.abc"), "lynx"),
        (include_str!("../starters/greensleeves.abc"), "stag"),
        (include_str!("../starters/the-kesh.abc"), "hare"),
        (include_str!("../starters/scarborough-fair.abc"), "heron"),
        (include_str!("../starters/ode-to-joy.abc"), "tortoise"),
    ]
    .into_iter()
    .map(|(text, beast)| {
        let tune = abc::read(text).expect("the starter tunes are valid");
        Tune { beast: beast.into(), origin: Origin::Traditional, ..tune }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starters_have_the_shape_they_should() {
        let shapes: Vec<_> = starters()
            .map(|t| (t.title.clone(), t.sections.iter().map(|s| (s.bars, s.times, s.endings)).collect::<Vec<_>>()))
            .collect();
        assert_eq!(
            shapes,
            [
                ("Drowsy Maggie".to_string(), vec![(4, 2, 0), (4, 2, 0)]),
                ("Greensleeves".into(), vec![(9, 1, 0), (8, 1, 0)]),
                ("The Kesh".into(), vec![(8, 2, 0), (8, 2, 0)]),
                ("Scarborough Fair".into(), vec![(18, 1, 0)]),
                ("Ode to Joy".into(), vec![(5, 2, 1), (8, 1, 0)]),
            ]
        );
    }

    #[test]
    fn ids_can_not_leave_the_folder() {
        for bad in ["../secret", "a/b", "", "C:", "Upper"] {
            assert!(checked(bad).is_err());
        }
        assert_eq!(slug("The Hare's Jig!"), "the-hares-jig");
        assert_eq!(slug("海"), "tune");
    }

    #[tokio::test]
    async fn keeps_tunes_and_progress() {
        let root = std::env::temp_dir().join(format!("orpheus-test-{}-{}", std::process::id(), now()));
        let library = Library::open(root.clone()).await.unwrap();
        assert_eq!(library.tunes().await.unwrap().len(), 5);

        let pass = |pace, clean, missed| Pass { bars: vec![0, 1], pace, clean, missed };
        library.record_pass("the-kesh", "mandolin", &pass(80, true, vec![])).await.unwrap();
        library.record_pass("the-kesh", "mandolin", &pass(60, true, vec![])).await.unwrap();
        let progress = library.record_pass("the-kesh", "mandolin", &pass(100, false, vec![1])).await.unwrap();
        assert_eq!((progress.best[&0], progress.missed[&1], progress.passes), (80, 1, 3));

        // Renaming keeps what was learned; changing the notes does not.
        let mut tune = library.tune("the-kesh").await.unwrap();
        tune.title = "Kesh Jig".into();
        library.update("the-kesh", tune.clone()).await.unwrap();
        assert_eq!(library.progress("the-kesh", "mandolin").await.unwrap().passes, 3);
        tune.melody.pop();
        library.update("the-kesh", tune).await.unwrap();
        assert_eq!(library.progress("the-kesh", "mandolin").await.unwrap().passes, 0);

        library.remove("the-kesh").await.unwrap();
        assert!(library.tune("the-kesh").await.is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
