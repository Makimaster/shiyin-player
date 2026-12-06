use serde::Serialize;
use tauri::State;

use crate::{config::AiProvider, error::AppError, library::blocking, state::AppState};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppInfo {
    version: String,
    platform: &'static str,
    log_dir: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HealthCheck {
    status: &'static str,
    music_dir: String,
    track_count: u64,
    media_server_ready: bool,
    ai_configured: bool,
    ai_provider: AiProvider,
    ai_model: String,
    ffmpeg_available: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MediaServerInfo {
    base_url: String,
    token: String,
}

#[tauri::command]
pub(crate) fn get_app_info(state: State<'_, AppState>) -> Result<AppInfo, AppError> {
    Ok(AppInfo {
        version: state.app_version.clone(),
        platform: std::env::consts::OS,
        log_dir: state.log_dir.to_string_lossy().into_owned(),
    })
}

#[tauri::command]
pub(crate) async fn health_check(state: State<'_, AppState>) -> Result<HealthCheck, AppError> {
    let db = state.db.clone();
    let config = state.config.clone();
    let library = state.library.clone();
    let (track_count, music_dir, settings, ffmpeg_available) = blocking(move || {
        let music_dir = config.redact_public_text(&library.music_root()?.to_string_lossy())?;
        Ok((
            db.count()?,
            music_dir,
            config.public_dto()?,
            config.is_ffmpeg_available(),
        ))
    })
    .await?;
    Ok(HealthCheck {
        status: "ok",
        music_dir,
        track_count,
        media_server_ready: state.media_server_ready(),
        ai_configured: settings.ai_configured,
        ai_provider: settings.ai_provider(),
        ai_model: settings.effective_model,
        ffmpeg_available,
    })
}

#[tauri::command]
pub(crate) fn get_media_server_info(
    state: State<'_, AppState>,
) -> Result<MediaServerInfo, AppError> {
    if !state.media_server_ready() {
        return Err(AppError::Internal("media server unavailable".into()));
    }
    Ok(MediaServerInfo {
        base_url: format!("http://127.0.0.1:{}", state.media_port),
        token: state.media_token.to_string(),
    })
}
