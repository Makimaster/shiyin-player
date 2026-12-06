use tauri::State;

use crate::{db::DownloadJobDto, error::AppError, library::blocking, state::AppState};

#[tauri::command]
pub(crate) async fn enqueue_downloads(
    state: State<'_, AppState>,
    bvids: Vec<String>,
) -> Result<Vec<DownloadJobDto>, AppError> {
    state.downloads.enqueue(bvids).await
}

#[tauri::command]
pub(crate) async fn list_downloads(
    state: State<'_, AppState>,
) -> Result<Vec<DownloadJobDto>, AppError> {
    let downloads = state.downloads.clone();
    blocking(move || downloads.list()).await
}

#[tauri::command]
pub(crate) async fn retry_download(
    state: State<'_, AppState>,
    job_id: String,
) -> Result<DownloadJobDto, AppError> {
    state.downloads.retry(job_id).await
}

#[tauri::command]
pub(crate) async fn cancel_download(
    state: State<'_, AppState>,
    job_id: String,
) -> Result<bool, AppError> {
    let downloads = state.downloads.clone();
    blocking(move || downloads.cancel(&job_id)).await
}
