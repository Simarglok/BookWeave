//! What the program can do with the computer in front of the reader: bring its
//! window to the front, put a book into the folder for downloads, show it there.
//!
//! Only the program with the icon does this ([`Desktop`], from `src/tray/`);
//! without it each call answers 404 `no_window`. The window cannot save a file
//! the way a browser does: the web views of both systems leave that to the
//! program. So it does all of it here, and can tell exactly what went wrong.
//! No caller names a path: a book goes only into that one folder, under a name
//! nothing has yet, and only a file that was saved here is shown.

use super::api::{blocking, json_answer, known, with_library, Answer, Of};
use super::names::file_name;
use super::problem::Problem;
use super::update::Going;
use super::Shared;
use crate::follow::announce::Fresh;
use crate::store::BookState;
use axum::extract::{Path as UrlPath, State};
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Extension, Router};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

type Files = HashMap<(String, String), PathBuf>;

pub struct Desktop {
    /// The system's folder for downloads.
    downloads: Option<PathBuf>,
    pub(super) act: Box<dyn Fn(Wish) + Send + Sync>,
    allowed: Box<dyn Fn() -> Allowed + Send + Sync>,
    /// Where the books of this run were saved last, by site and ID.
    saved: Mutex<Files>,
}

/// Whether the system lets the program show notifications.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Allowed {
    Yes,
    /// The user has refused it. Only the settings of the system can allow it.
    No,
    /// macOS has not asked the user yet.
    Unasked,
    /// This system or this copy of the program cannot do it.
    Impossible,
}

/// What the program is asked to do. It must not wait for it.
#[derive(Debug, PartialEq)]
pub enum Wish {
    Window,
    /// Show this file in the Finder or the File Explorer.
    Show(PathBuf),
    /// Tell that there is a newer version, with this label.
    Newer(String),
    /// End the program: the new one waits for that.
    End,
    /// A check has found new chapters.
    News(Fresh),
    /// The user has turned the notifications on or off.
    Notify(bool),
    /// Open the settings of the system where notifications are allowed.
    NotificationSettings,
}

impl Desktop {
    /// `allowed` may take a moment: it asks the system.
    pub fn new(
        downloads: Option<PathBuf>,
        act: impl Fn(Wish) + Send + Sync + 'static,
        allowed: impl Fn() -> Allowed + Send + Sync + 'static,
    ) -> Self {
        Self {
            downloads,
            act: Box::new(act),
            allowed: Box::new(allowed),
            saved: Mutex::default(),
        }
    }

    fn files(&self) -> MutexGuard<'_, Files> {
        self.saved.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn routes() -> Router<Arc<Shared>> {
    let routes = Router::new();
    #[cfg(feature = "update-test")]
    let routes = routes.route("/api/news/{site}/{id}", post(invented_news));
    routes
        .route("/api/window", post(window))
        .route("/api/notifications/settings", post(notification_settings))
        .route("/api/works/{site}/{id}/save", post(save))
        .route("/api/works/{site}/{id}/show", post(show))
}

pub(super) fn desktop(shared: &Shared) -> Result<&Desktop, Problem> {
    shared.desktop.get().ok_or_else(|| {
        Problem::new(
            StatusCode::NOT_FOUND,
            "no_window",
            "Этот BookWeave работает без окна.",
            "This BookWeave runs without a window.",
        )
    })
}

async fn window(State(shared): State<Arc<Shared>>) -> Answer {
    (desktop(&shared)?.act)(Wish::Window);
    Ok(json_answer(json!({})))
}

/// As if a check had found a new chapter: tools/notice_check.py asks no site.
#[cfg(feature = "update-test")]
async fn invented_news(State(shared): State<Arc<Shared>>, of: Of) -> Answer {
    let UrlPath((site, id)) = of.map_err(|_| Problem::not_found())?;
    let (key, number) = (site.clone(), id.clone());
    let work = with_library(shared.clone(), move |library| known(library, &key, &number));
    let title = work.await?.title;
    let fresh = Fresh {
        site,
        id,
        title,
        new: 1,
    };
    // As the follower does: away from the thread that answers.
    blocking(move || {
        (desktop(&shared)?.act)(Wish::News(fresh));
        Ok(json_answer(json!({})))
    })
    .await
}

async fn notification_settings(State(shared): State<Arc<Shared>>) -> Answer {
    (desktop(&shared)?.act)(Wish::NotificationSettings);
    Ok(json_answer(json!({})))
}

/// For `GET /api/settings`. Null without an icon: then nothing can show them.
/// On a thread that may wait.
pub(super) fn notifications(shared: &Shared, on: bool) -> Value {
    shared.desktop.get().map_or(Value::Null, |desktop| {
        let system = match (desktop.allowed)() {
            Allowed::Yes => "allowed",
            Allowed::No => "denied",
            Allowed::Unasked => "unasked",
            Allowed::Impossible => "impossible",
        };
        json!({ "on": on, "system": system })
    })
}

async fn save(
    State(shared): State<Arc<Shared>>,
    Extension(going): Extension<Arc<Going>>,
    of: Of,
) -> Answer {
    let UrlPath(key) = of.map_err(|_| Problem::not_found())?;
    let Some(folder) = desktop(&shared)?.downloads.clone() else {
        return Err(not_saved(&io::ErrorKind::NotFound.into()));
    };
    let (site, id) = key.clone();
    let read = with_library(shared.clone(), move |library| {
        let work = known(library, &site, &id)?;
        let (state, epub) = library.read_book(&work)?.ok_or_else(Problem::no_book)?;
        // An outdated book lacks what is new: saving it settles nothing.
        let whole = matches!(state, BookState::Ready | BookState::Waiting(_));
        Ok((file_name(&work), epub, whole.then_some(work.saved)))
    });
    let (name, epub, state) = read.await?;
    let write = move || {
        // A restart waits for the whole file, also when the caller has left.
        let _going = going;
        put(&folder, &name, &epub).map_err(|e| not_saved(&e))
    };
    let path = blocking(write).await?;
    desktop(&shared)?.files().insert(key.clone(), path);
    if let Some(state) = state {
        let (site, id) = key;
        let news = with_library(shared.clone(), move |library| {
            Ok(library.downloaded(&site, &id, state)?)
        });
        news.await?;
    }
    // Not the work: it may have been removed meanwhile, and the file is there.
    Ok(json_answer(json!({})))
}

async fn show(State(shared): State<Arc<Shared>>, of: Of) -> Answer {
    let UrlPath(key) = of.map_err(|_| Problem::not_found())?;
    let desktop = desktop(&shared)?;
    let path = desktop.files().get(&key).cloned();
    let path = path.filter(|path| path.is_file()).ok_or_else(|| {
        Problem::new(
            StatusCode::NOT_FOUND,
            "no_file",
            "Этого файла больше нет на прежнем месте. Скачайте книгу ещё раз.",
            "This file is no longer where it was. Download the book again.",
        )
    })?;
    (desktop.act)(Wish::Show(path));
    Ok(json_answer(json!({})))
}

/// Writes a new file and replaces none: "Name.epub", then "Name (1).epub".
fn put(folder: &Path, name: &str, data: &[u8]) -> io::Result<PathBuf> {
    let stem = name.strip_suffix(".epub").unwrap_or(name);
    for number in 0..10_000 {
        let path = folder.join(match number {
            0 => name.to_string(),
            n => format!("{stem} ({n}).epub"),
        });
        let mut file = match File::options().write(true).create_new(true).open(&path) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            file => file?,
        };
        let written = file.write_all(data).and_then(|()| file.sync_all());
        drop(file);
        return match written {
            Ok(()) => Ok(path),
            Err(e) => {
                let _ = fs::remove_file(&path);
                Err(e)
            }
        };
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

fn not_saved(e: &io::Error) -> Problem {
    Problem::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "not_saved",
        format!("Не удалось сохранить книгу в папку «Загрузки»: {e}"),
        format!("The book could not be saved in the folder “Downloads”: {e}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_file_is_replaced() {
        let folder = std::env::temp_dir().join(format!("bookweave-save-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let name = "Dr. Who - a.epub";
        assert!(put(&folder, name, b"1").is_err());
        fs::create_dir(&folder).unwrap();
        let first = put(&folder, name, b"1").unwrap();
        let second = put(&folder, name, b"2").unwrap();
        assert_eq!(first, folder.join(name));
        assert_eq!(second, folder.join("Dr. Who - a (1).epub"));
        assert_eq!(fs::read(first).unwrap(), b"1");
        assert_eq!(fs::read(second).unwrap(), b"2");
        fs::remove_dir_all(&folder).unwrap();
    }
}
