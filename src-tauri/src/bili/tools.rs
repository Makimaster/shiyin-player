use std::sync::Arc;

use serde_json::json;

use super::BiliClient;
use crate::{
    ai::tools::{CloudResult, CloudToolHandler},
    download::DownloadManager,
    error::AppError,
};

pub struct BiliCloudTools {
    pub client: Arc<BiliClient>,
    pub downloads: Arc<DownloadManager>,
}

impl CloudToolHandler for BiliCloudTools {
    fn search_bili(&self, keyword: String, page: u32) -> CloudResult<'_> {
        Box::pin(async move {
            serde_json::to_value(self.client.search_videos(&keyword, page).await?)
                .map_err(|_| json_error())
        })
    }

    fn get_bili_info(&self, bvid: String) -> CloudResult<'_> {
        Box::pin(async move {
            serde_json::to_value(self.client.get_video_info(&bvid).await?).map_err(|_| json_error())
        })
    }

    fn download_bili_audio(&self, bvids: Vec<String>) -> CloudResult<'_> {
        Box::pin(async move { Ok(json!({ "jobs": self.downloads.enqueue(bvids).await? })) })
    }
}

fn json_error() -> AppError {
    AppError::Internal("B站工具结果序列化失败".into())
}
