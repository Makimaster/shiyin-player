use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

use rand::{rngs::OsRng, TryRngCore};
use tauri::{AppHandle, Emitter, Manager};
use tracing_appender::non_blocking::WorkerGuard;

use crate::{
    ai::{http_client, tools::CloudToolHandler},
    bili::{tools::BiliCloudTools, BiliClient},
    commands::chat::ActiveChats,
    config::{secrets::KeyringSecretStore, ConfigService},
    db::Database,
    download::DownloadManager,
    error::AppError,
    library::{watcher::LibraryWatcher, LibraryService},
    media_server::MediaServer,
};

pub(crate) struct AppState {
    pub(crate) app_version: String,
    pub(crate) log_dir: PathBuf,
    pub(crate) media_token: Arc<str>,
    pub(crate) media_port: u16,
    pub(crate) db: Database,
    pub(crate) library: Arc<LibraryService>,
    pub(crate) config: Arc<ConfigService>,
    pub(crate) http_client: reqwest::Client,
    pub(crate) cloud_tools: Arc<dyn CloudToolHandler>,
    pub(crate) bili: Arc<BiliClient>,
    pub(crate) downloads: Arc<DownloadManager>,
    pub(crate) active_chats: ActiveChats,
    watcher: Mutex<Option<LibraryWatcher>>,
    media_server: Mutex<Option<MediaServer>>,
    log_guard: Mutex<Option<WorkerGuard>>,
}

impl AppState {
    pub(crate) fn new(
        app: &AppHandle,
        log_dir: PathBuf,
        log_guard: WorkerGuard,
    ) -> Result<Self, AppError> {
        let home = app
            .path()
            .home_dir()
            .map_err(|error| AppError::Internal(format!("resolve home: {error}")))?;
        let data_dir = app
            .path()
            .app_data_dir()
            .unwrap_or_else(|_| home.join(".shiyin"));
        let config_dir = app
            .path()
            .app_config_dir()
            .unwrap_or_else(|_| home.join(".shiyin"));
        let config = Arc::new(ConfigService::load(
            config_dir.join("settings.json"),
            home.join("Music").join("shiyin"),
            Arc::new(KeyringSecretStore::new(config_dir.join("secrets.json"))?),
        )?);
        let bili = Arc::new(BiliClient::new(config.clone())?);
        let http_client = http_client()?;
        std::fs::create_dir_all(&data_dir)?;
        let db = Database::open(&data_dir.join("shiyin.db"))?;
        let library = Arc::new(LibraryService::new(
            db.clone(),
            data_dir.join("covers"),
            config.effective_music_dir()?,
            Vec::new(),
        )?);
        let jobs_handle = app.clone();
        let library_handle = app.clone();
        let downloads = DownloadManager::new(
            db.clone(),
            bili.clone(),
            library.clone(),
            config.clone(),
            move |job| {
                if jobs_handle.emit("download://updated", job).is_err() {
                    tracing::warn!("could not emit download update");
                }
            },
            move |update| {
                if library_handle.emit("library://updated", update).is_err() {
                    tracing::warn!("could not emit library update");
                }
            },
        )?;
        let media_token: Arc<str> = generate_media_token()?.into();
        let app_handle = app.clone();
        let (media_server, watcher) = tauri::async_runtime::block_on(async {
            let server =
                MediaServer::start(library.clone(), media_token.clone(), Some(bili.clone()))
                    .await?;
            let watcher = LibraryWatcher::start(library.clone(), move |update| {
                if let Err(error) = app_handle.emit("library://updated", update) {
                    tracing::warn!(%error, "could not emit library update");
                }
            })?;
            Ok::<_, AppError>((server, watcher))
        })?;
        Ok(Self {
            app_version: app.package_info().version.to_string(),
            log_dir,
            media_token,
            media_port: media_server.port,
            db,
            library,
            config,
            http_client,
            cloud_tools: Arc::new(BiliCloudTools {
                client: bili.clone(),
                downloads: downloads.clone(),
            }),
            bili,
            downloads,
            active_chats: ActiveChats::default(),
            watcher: Mutex::new(Some(watcher)),
            media_server: Mutex::new(Some(media_server)),
            log_guard: Mutex::new(Some(log_guard)),
        })
    }

    pub(crate) fn repoint_music_dir(&self, new_dir: PathBuf) -> Result<(), AppError> {
        let mut watcher = self
            .watcher
            .lock()
            .map_err(|_| AppError::Internal("library watcher unavailable".into()))?;
        watcher
            .as_mut()
            .ok_or_else(|| AppError::Internal("library watcher unavailable".into()))?
            .repoint(new_dir)
    }

    pub(crate) fn request_initial_scan(&self) {
        if let Ok(watcher) = self.watcher.lock() {
            if let Some(watcher) = watcher.as_ref() {
                watcher.request_scan();
            }
        }
    }

    pub(crate) fn media_server_ready(&self) -> bool {
        self.media_server
            .lock()
            .is_ok_and(|server| server.as_ref().is_some_and(MediaServer::is_ready))
    }

    pub(crate) fn shutdown(&self) {
        self.downloads.shutdown();
        tauri::async_runtime::block_on(async {
            let _ = tokio::time::timeout(
                std::time::Duration::from_secs(3),
                self.downloads.wait_idle(),
            )
            .await;
        });
        if let Ok(chats) = self.active_chats.lock() {
            for token in chats.values() {
                token.cancel();
            }
        }
        if let Ok(mut watcher) = self.watcher.lock() {
            drop(watcher.take());
        }
        if let Ok(mut server) = self.media_server.lock() {
            drop(server.take());
        }
        if let Ok(mut guard) = self.log_guard.lock() {
            drop(guard.take());
        }
    }
}

fn generate_media_token() -> Result<String, AppError> {
    let mut bytes = [0_u8; 32];
    OsRng
        .try_fill_bytes(&mut bytes)
        .map_err(|error| AppError::Internal(format!("OS random generator failed: {error}")))?;

    let digits = b"0123456789abcdef";
    let mut token = String::with_capacity(2 * bytes.len());
    for byte in bytes {
        token.push(char::from(digits[usize::from(byte >> 4)]));
        token.push(char::from(digits[usize::from(byte & 0x0f)]));
    }
    Ok(token)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn generates_a_256_bit_lowercase_hex_token() {
        let token = generate_media_token().unwrap();
        assert_eq!(token.len(), 64);
        assert!(token
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')));
    }

    #[test]
    fn generates_distinct_tokens() {
        let tokens: HashSet<_> = (0..128).map(|_| generate_media_token().unwrap()).collect();
        assert_eq!(tokens.len(), 128);
    }
}
