use tauri::{AppHandle, Manager, State};

use crate::{
    ai::{self, FetchModelsParams, ModelOption},
    config::{PublicSettingsDto, SaveSettingsInput},
    error::AppError,
    library::blocking,
    state::AppState,
};

#[tauri::command]
pub(crate) async fn fetch_provider_models(
    state: State<'_, AppState>,
    params: FetchModelsParams,
) -> Result<Vec<ModelOption>, AppError> {
    ai::fetch_provider_models(&state.http_client, state.config.clone(), params).await
}

#[tauri::command]
pub(crate) async fn get_settings(
    state: State<'_, AppState>,
) -> Result<PublicSettingsDto, AppError> {
    let config = state.config.clone();
    blocking(move || config.public_dto()).await
}

#[tauri::command]
pub(crate) async fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    patch: SaveSettingsInput,
) -> Result<PublicSettingsDto, AppError> {
    let config = state.config.clone();
    let downloads = state.downloads.clone();
    let manager = downloads.clone();
    let (dto, changed) = blocking(move || {
        let root_changed = std::cell::Cell::new(false);
        config
            .save_with_downloads(
                patch,
                |dir| app.state::<AppState>().repoint_music_dir(dir),
                |dir, limit| {
                    root_changed.set(manager.apply_settings(dir, limit)?);
                    Ok(())
                },
            )
            .map(|(dto, _)| (dto, root_changed.get()))
    })
    .await?;
    downloads.settings_changed(changed).await;
    Ok(dto)
}
