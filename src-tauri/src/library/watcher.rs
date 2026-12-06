use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{new_debouncer, DebounceEventResult, Debouncer};
use tokio::{sync::mpsc, task::JoinHandle};

use super::{
    metadata::{extension, AUDIO_EXTS, COVER_EXTS},
    LibraryService, LibraryUpdate,
};
use crate::error::AppError;

pub struct LibraryWatcher {
    debouncer: Debouncer<RecommendedWatcher>,
    library: Arc<LibraryService>,
    request_scan: mpsc::Sender<()>,
    worker: JoinHandle<()>,
}

impl LibraryWatcher {
    pub fn start(
        library: Arc<LibraryService>,
        on_update: impl Fn(LibraryUpdate) + Send + 'static,
    ) -> Result<Self, AppError> {
        let root = library.music_root()?;
        let (request_scan, mut requests) = mpsc::channel(1);
        let debouncer = watch(&root, request_scan.clone())?;
        let service = Arc::clone(&library);
        let worker = tokio::spawn(async move {
            while requests.recv().await.is_some() {
                match service.scan_for_update().await {
                    Ok(update) if update.changed() => on_update(update),
                    Ok(_) => {}
                    Err(error) => tracing::warn!(%error, "library refresh failed"),
                }
            }
        });
        Ok(Self {
            debouncer,
            library,
            request_scan,
            worker,
        })
    }

    pub fn request_scan(&self) {
        let _ = self.request_scan.try_send(());
    }

    pub fn repoint(&mut self, new_root: PathBuf) -> Result<(), AppError> {
        std::fs::create_dir_all(&new_root)?;
        let new_root = new_root.canonicalize()?;
        if new_root == self.library.music_root()? {
            return Ok(());
        }
        let next = watch(&new_root, self.request_scan.clone())?;
        self.library.set_music_root(new_root)?;
        self.debouncer = next;
        self.request_scan();
        Ok(())
    }
}

impl Drop for LibraryWatcher {
    fn drop(&mut self) {
        self.worker.abort();
    }
}

fn watch(root: &Path, sender: mpsc::Sender<()>) -> Result<Debouncer<RecommendedWatcher>, AppError> {
    let mut debouncer = new_debouncer(
        Duration::from_millis(300),
        move |events: DebounceEventResult| {
            match events {
                Ok(events) if !events.iter().any(|event| affects_library(&event.path)) => return,
                Ok(_) => {}
                Err(error) => tracing::warn!(%error, "library watcher reported an error"),
            }
            let _ = sender.try_send(());
        },
    )
    .map_err(watch_error)?;
    debouncer
        .watcher()
        .watch(root, RecursiveMode::Recursive)
        .map_err(watch_error)?;
    Ok(debouncer)
}

fn affects_library(path: &Path) -> bool {
    extension(path)
        .is_some_and(|ext| AUDIO_EXTS.contains(&ext.as_str()) || COVER_EXTS.contains(&ext.as_str()))
        || !path.is_file()
}

fn watch_error(error: notify::Error) -> AppError {
    AppError::Internal(format!("library watcher: {error}"))
}
