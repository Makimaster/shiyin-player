use tauri::State;

use crate::{
    bili::{BiliSearchResult, BiliVideoInfo, DanmakuResult},
    error::AppError,
    state::AppState,
};

#[tauri::command]
pub(crate) async fn bili_search(
    state: State<'_, AppState>,
    keyword: String,
    page: Option<u32>,
) -> Result<BiliSearchResult, AppError> {
    state.bili.search_videos(&keyword, page.unwrap_or(1)).await
}

#[tauri::command]
pub(crate) async fn bili_info(
    state: State<'_, AppState>,
    bvid: String,
) -> Result<BiliVideoInfo, AppError> {
    state.bili.get_video_info(&bvid).await
}

#[tauri::command]
pub(crate) async fn bili_danmaku(
    state: State<'_, AppState>,
    bvid: Option<String>,
    cid: Option<u64>,
) -> Result<DanmakuResult, AppError> {
    state.bili.get_danmaku(bvid.as_deref(), cid).await
}
