use std::{future::Future, pin::Pin};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::{ChatMode, ToolCall};
use crate::{
    db::{Database, TrackRecord},
    error::AppError,
    library::blocking,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub schema: Value,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackCandidate {
    pub title: String,
    pub author: String,
    pub track_id: Option<String>,
    pub bvid: Option<String>,
    pub duration: Option<f64>,
    pub cover: Option<String>,
    pub reason: Option<String>,
    #[serde(skip_deserializing)]
    pub track: Option<TrackRecord>,
}

pub type CloudResult<'a> = Pin<Box<dyn Future<Output = Result<Value, AppError>> + Send + 'a>>;

pub trait CloudToolHandler: Send + Sync {
    fn search_bili(&self, keyword: String, page: u32) -> CloudResult<'_>;
    fn get_bili_info(&self, bvid: String) -> CloudResult<'_>;
    fn download_bili_audio(&self, bvids: Vec<String>) -> CloudResult<'_>;
}

pub struct UnconfiguredCloudTools;

impl CloudToolHandler for UnconfiguredCloudTools {
    fn search_bili(&self, _: String, _: u32) -> CloudResult<'_> {
        Box::pin(async { unavailable() })
    }
    fn get_bili_info(&self, _: String) -> CloudResult<'_> {
        Box::pin(async { unavailable() })
    }
    fn download_bili_audio(&self, _: Vec<String>) -> CloudResult<'_> {
        Box::pin(async { unavailable() })
    }
}

fn unavailable() -> Result<Value, AppError> {
    Err(AppError::InvalidInput(
        "B站工具尚未接入，将在 M3 提供".into(),
    ))
}

pub fn tools_for_mode(mode: ChatMode) -> Vec<ToolSpec> {
    let string = || json!({"type":"string"});
    let integer = || json!({"type":"integer", "minimum":0});
    let spec = |name, description, properties, required| ToolSpec {
        name,
        description,
        schema: json!({"type":"object","properties":properties,"required":required}),
    };
    let mut specs = match mode {
        ChatMode::Local => vec![
            spec(
                "search_local",
                "按关键词或组合条件搜索本地曲库",
                json!({"query":string(),"title":string(),"author":string(),"subdir":string(),"limit":integer()}),
                json!([]),
            ),
            spec(
                "list_all_tracks",
                "分页列出本地曲目",
                json!({"offset":integer(),"limit":integer()}),
                json!([]),
            ),
        ],
        ChatMode::Cloud => vec![
            spec(
                "search_bili",
                "按关键词搜索 B 站音乐",
                json!({"keyword":string(),"page":integer()}),
                json!(["keyword"]),
            ),
            spec(
                "get_bili_info",
                "查询 B 站视频详情",
                json!({"bvid":string()}),
                json!(["bvid"]),
            ),
            spec(
                "download_bili_audio",
                "按用户请求提交 B 站音频下载",
                json!({"bvids":{"type":"array","items":string()}}),
                json!(["bvids"]),
            ),
        ],
    };
    specs.push(spec("recommend_tracks", "在播放器中展示推荐卡片", json!({"tracks":{"type":"array","items":{
        "type":"object","properties":{"title":string(),"author":string(),"trackId":string(),"bvid":string(),"duration":{"type":"number"},"cover":string(),"reason":string()},"required":["title","author"]
    }}}), json!(["tracks"])));
    specs
}

#[derive(Default)]
pub(super) struct ToolOutcome {
    pub result: Value,
    pub is_error: bool,
    pub tracks: Vec<TrackCandidate>,
}

pub(super) async fn execute_tool(
    mode: ChatMode,
    specs: &[ToolSpec],
    db: &Database,
    cloud: &dyn CloudToolHandler,
    call: &ToolCall,
) -> ToolOutcome {
    if !specs.iter().any(|spec| spec.name == call.name) {
        return tool_error("当前对话模式不允许调用此工具");
    }
    let Some(args) = &call.args else {
        return tool_error("工具参数不是有效 JSON 对象");
    };
    let (value, tracks) = match execute(mode, db, cloud, &call.name, args).await {
        Ok(output) => output,
        Err(AppError::InvalidInput(message)) if message == "B站工具尚未接入，将在 M3 提供" => {
            return tool_error(&message)
        }
        Err(AppError::InvalidInput(_)) => return tool_error("工具参数无效"),
        Err(_) => return tool_error("工具执行失败"),
    };
    ToolOutcome {
        result: value,
        tracks,
        is_error: false,
    }
}

fn tool_error(message: &str) -> ToolOutcome {
    ToolOutcome {
        result: json!({ "error": message }),
        is_error: true,
        ..Default::default()
    }
}

async fn execute(
    mode: ChatMode,
    db: &Database,
    cloud: &dyn CloudToolHandler,
    name: &str,
    args: &Value,
) -> Result<(Value, Vec<TrackCandidate>), AppError> {
    let value = match name {
        "search_local" | "list_all_tracks" => {
            #[derive(Deserialize, Default)]
            #[serde(default, rename_all = "camelCase")]
            struct Params {
                query: String,
                title: String,
                author: String,
                subdir: String,
                offset: u32,
                limit: Option<u32>,
            }
            let params: Params = read_args(args)?;
            let db = db.clone();
            let search = name == "search_local";
            blocking(move || {
                let (total, tracks) = if search {
                    let tracks = db.search(
                        &params.query,
                        &params.title,
                        &params.author,
                        &params.subdir,
                        params.limit.unwrap_or(20),
                    )?;
                    (tracks.len() as u64, tracks)
                } else {
                    db.page(params.offset, params.limit.unwrap_or(500))?
                };
                Ok(json!({"total": total, "tracks": tracks}))
            })
            .await?
        }
        "recommend_tracks" => {
            #[derive(Deserialize)]
            struct Params {
                tracks: Vec<TrackCandidate>,
            }
            let mut tracks = read_args::<Params>(args)?.tracks;
            if mode == ChatMode::Local {
                let db = db.clone();
                tracks = blocking(move || {
                    for candidate in &mut tracks {
                        let mut track = match &candidate.track_id {
                            Some(id) => db.get_by_id(id)?,
                            None => None,
                        };
                        if track.is_none() {
                            track = db.find_exact_track(&candidate.title, &candidate.author)?;
                        }
                        if let Some(track) = track {
                            candidate.title.clone_from(&track.title);
                            candidate.author.clone_from(&track.author);
                            candidate.track_id = Some(track.id.clone());
                            candidate.track = Some(track);
                        }
                    }
                    Ok(tracks)
                })
                .await?;
            }
            return Ok((json!({"count":tracks.len()}), tracks));
        }
        "search_bili" => {
            #[derive(Deserialize)]
            struct Params {
                keyword: String,
                page: Option<u32>,
            }
            let p: Params = read_args(args)?;
            cloud
                .search_bili(p.keyword, p.page.unwrap_or(1).max(1))
                .await?
        }
        "get_bili_info" => {
            #[derive(Deserialize)]
            struct Params {
                bvid: String,
            }
            cloud.get_bili_info(read_args::<Params>(args)?.bvid).await?
        }
        "download_bili_audio" => {
            #[derive(Deserialize)]
            struct Params {
                bvids: Vec<String>,
            }
            cloud
                .download_bili_audio(read_args::<Params>(args)?.bvids)
                .await?
        }
        _ => return Err(AppError::InvalidInput("unknown tool".into())),
    };
    Ok((value, Vec::new()))
}

fn read_args<T: serde::de::DeserializeOwned>(value: &Value) -> Result<T, AppError> {
    serde_json::from_value(value.clone())
        .map_err(|_| AppError::InvalidInput("invalid tool arguments".into()))
}
