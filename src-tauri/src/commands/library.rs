use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

use crate::{
    db::TrackRecord,
    error::AppError,
    library::{blocking, ImportTracksResult, LibraryUpdate, ScanResult},
    state::AppState,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TrackPage {
    total: u64,
    offset: u32,
    limit: u32,
    tracks: Vec<TrackRecord>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct SearchLocalParams {
    query: String,
    title: String,
    author: String,
    subdir: String,
    limit: Option<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TrackSearchResult {
    total: usize,
    tracks: Vec<TrackRecord>,
}

#[tauri::command]
pub(crate) async fn scan_library(state: State<'_, AppState>) -> Result<ScanResult, AppError> {
    state.library.scan_incremental().await
}

#[tauri::command]
pub(crate) async fn import_tracks(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<ImportTracksResult, AppError> {
    let result = state.library.import_tracks(paths).await?;
    emit_update(
        &app,
        LibraryUpdate {
            total: result.total,
            added: result.added,
            updated: 0,
            removed: 0,
        },
    );
    Ok(result)
}

#[tauri::command]
pub(crate) async fn remove_track_from_library(
    app: AppHandle,
    state: State<'_, AppState>,
    track_id: String,
) -> Result<bool, AppError> {
    let update = state.library.remove_track_from_library(&track_id).await?;
    if let Some(update) = update {
        emit_update(&app, update);
    }
    Ok(update.is_some())
}

#[tauri::command]
pub(crate) async fn delete_track_to_trash(
    app: AppHandle,
    state: State<'_, AppState>,
    track_id: String,
) -> Result<bool, AppError> {
    let update = state.library.delete_track_to_trash(&track_id).await?;
    if let Some(update) = update {
        emit_update(&app, update);
    }
    Ok(update.is_some())
}

#[tauri::command]
pub(crate) async fn restore_hidden_tracks(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<usize, AppError> {
    let (update, restored) = state.library.restore_hidden_tracks().await?;
    emit_update(&app, update);
    Ok(restored)
}

fn emit_update(app: &AppHandle, update: LibraryUpdate) {
    if let Err(error) = app.emit("library://updated", update) {
        tracing::warn!(%error, "could not emit library update");
    }
}

#[tauri::command]
pub(crate) async fn list_tracks(
    state: State<'_, AppState>,
    offset: Option<u32>,
    limit: Option<u32>,
) -> Result<TrackPage, AppError> {
    let db = state.db.clone();
    blocking(move || {
        let offset = offset.unwrap_or(0);
        let limit = limit.unwrap_or(100).min(2000);
        let (total, tracks) = db.page(offset, limit)?;
        Ok(TrackPage {
            total,
            offset,
            limit,
            tracks,
        })
    })
    .await
}

#[tauri::command]
pub(crate) async fn search_local(
    state: State<'_, AppState>,
    params: SearchLocalParams,
) -> Result<TrackSearchResult, AppError> {
    let db = state.db.clone();
    blocking(move || {
        let tracks = db.search(
            &params.query,
            &params.title,
            &params.author,
            &params.subdir,
            params.limit.unwrap_or(50),
        )?;
        Ok(TrackSearchResult {
            total: tracks.len(),
            tracks,
        })
    })
    .await
}
