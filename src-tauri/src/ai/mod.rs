mod anthropic;
mod gemini;
mod models;
mod openai;
mod prompts;
mod sse;
pub mod tools;

use std::{sync::Arc, time::Duration};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio_util::sync::CancellationToken;
use url::Url;

use crate::{
    config::{redact, AiProtocol, ConfigService, RuntimeAiConfig},
    db::Database,
    error::AppError,
    library::blocking,
};
pub use models::{fetch_provider_models, FetchModelsParams, ModelOption};
use tools::{
    execute_tool, tools_for_mode, CloudToolHandler, ToolOutcome, ToolSpec, TrackCandidate,
};

pub const MAX_TOOL_TURNS: usize = 8;

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ChatMode {
    Local,
    Cloud,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatHistoryItem {
    pub role: String,
    pub content: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendChatParams {
    pub request_id: Option<String>,
    pub message: String,
    pub mode: ChatMode,
    pub history: Option<Vec<ChatHistoryItem>>,
}

#[derive(Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AgentEvent {
    Status {
        status: String,
    },
    TextDelta {
        delta: String,
    },
    ToolUse {
        tool: String,
        args: Value,
    },
    ToolResult {
        tool: String,
        result: Value,
        is_error: bool,
    },
    Tracks {
        tracks: Vec<TrackCandidate>,
    },
    Done {
        request_id: String,
    },
    Error {
        code: String,
        message: String,
    },
}

pub struct ChatEngine {
    pub config: Arc<ConfigService>,
    pub client: reqwest::Client,
    pub db: Database,
    pub cloud: Arc<dyn CloudToolHandler>,
}

pub fn http_client() -> Result<reqwest::Client, AppError> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .referer(false)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            // `previous` includes the initial request, so length 3 allows hop 3.
            if attempt.previous().len() <= 3
                && attempt
                    .previous()
                    .last()
                    .is_some_and(|previous| is_safe_redirect(previous, attempt.url()))
            {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(|_| AppError::Internal("AI HTTP client initialization failed".into()))
}

fn is_safe_redirect(previous: &Url, target: &Url) -> bool {
    let (Some(previous_host), Some(target_host)) = (previous.host_str(), target.host_str()) else {
        return false;
    };
    if !previous_host.eq_ignore_ascii_case(target_host)
        || !target.username().is_empty()
        || target.password().is_some()
    {
        return false;
    }
    match (previous.scheme(), target.scheme()) {
        ("http", "https") => true,
        ("http", "http") | ("https", "https") => {
            previous.port_or_known_default() == target.port_or_known_default()
        }
        _ => false,
    }
}

#[cfg(test)]
mod redirect_tests {
    use super::*;

    #[test]
    fn redirect_allows_only_same_host_and_safe_scheme_transitions() {
        for (from, to, allowed) in [
            ("http://example.test/a", "http://Example.TEST:80/b", true),
            ("http://example.test/a", "https://example.test/b", true),
            ("https://example.test/a", "http://example.test/b", false),
            ("http://example.test/a", "http://example.test:8080/b", false),
            ("https://example.test/a", "https://other.test/b", false),
            (
                "http://example.test/a",
                "https://user@example.test/b",
                false,
            ),
            ("https://example.test/a", "ftp://example.test/b", false),
        ] {
            assert_eq!(
                is_safe_redirect(&Url::parse(from).unwrap(), &Url::parse(to).unwrap()),
                allowed
            );
        }
    }
}

struct ToolCall {
    id: String,
    name: String,
    args: Option<Value>,
}

struct Turn {
    // Provider-native assistant content preserves tool call order and provider metadata.
    message: Value,
    calls: Vec<ToolCall>,
}

struct ProviderSession<'a> {
    config: &'a RuntimeAiConfig,
    key: &'a str,
    client: &'a reqwest::Client,
    prompt: &'static str,
    tools: &'a [ToolSpec],
    messages: Vec<Value>,
}

impl ProviderSession<'_> {
    async fn turn(&self, text: impl FnMut(&str) + Send) -> Result<Turn, StreamError> {
        match self.config.protocol {
            AiProtocol::Openai => openai::turn(self, text).await,
            AiProtocol::Anthropic => anthropic::turn(self, text).await,
            AiProtocol::Gemini => gemini::turn(self, text).await,
        }
    }

    fn push_text(&mut self, role: &str, text: &str) {
        use serde_json::json;
        self.messages.push(match self.config.protocol {
            AiProtocol::Gemini => json!({"role":if role == "assistant" { "model" } else { "user" },"parts":[{"text":text}]}),
            _ => json!({"role":role,"content":text}),
        });
    }

    fn push_results(&mut self, turn: Turn, results: Vec<ToolOutcome>) {
        use serde_json::json;
        self.messages.push(turn.message);
        let parts = turn.calls.into_iter().zip(results).map(|(call, result)| match self.config.protocol {
            AiProtocol::Openai => json!({"role":"tool","tool_call_id":call.id,"content":result.result.to_string()}),
            AiProtocol::Anthropic => json!({"type":"tool_result","tool_use_id":call.id,"content":result.result.to_string(),"is_error":result.is_error}),
            AiProtocol::Gemini => {
                let mut part = json!({"name":call.name,"response":result.result});
                if !call.id.is_empty() { part["id"] = json!(call.id); }
                json!({"functionResponse":part})
            }
        });
        match self.config.protocol {
            AiProtocol::Openai => self.messages.extend(parts),
            AiProtocol::Anthropic => self
                .messages
                .push(json!({"role":"user","content":parts.collect::<Vec<_>>()})),
            AiProtocol::Gemini => self
                .messages
                .push(json!({"role":"user","parts":parts.collect::<Vec<_>>()})),
        }
    }

    fn endpoint(&self, path: &[&str]) -> Result<Url, StreamError> {
        endpoint(self.config.base_url.clone(), path)
    }
}

fn endpoint(mut url: Url, path: &[&str]) -> Result<Url, StreamError> {
    url.path_segments_mut()
        .map_err(|_| StreamError::Protocol)?
        .pop_if_empty()
        .extend(path);
    Ok(url)
}

#[derive(Debug)]
enum StreamError {
    Http(u16),
    Transport,
    Protocol,
}

impl StreamError {
    fn event(self) -> AgentEvent {
        match self {
            Self::Http(status) => failure("AI_HTTP_ERROR", format!("模型服务返回 HTTP {status}")),
            Self::Transport => failure("AI_CONNECTION_ERROR", "无法连接模型服务或读取流式响应"),
            Self::Protocol => failure("AI_STREAM_ERROR", "模型服务返回了无效或不完整的流式响应"),
        }
    }
}

pub async fn run_chat_stream(
    engine: &ChatEngine,
    request_id: String,
    params: SendChatParams,
    cancel: CancellationToken,
    mut emit: impl FnMut(AgentEvent) + Send,
) {
    let service = engine.config.clone();
    let credentials = tokio::select! {
        biased;
        _ = cancel.cancelled() => { emit(cancelled()); return; }
        config = blocking(move || service.resolve_runtime_ai_config()) => config,
    };
    let Ok(config) = credentials else {
        emit(failure("AI_CONFIG_ERROR", "无法读取 AI 配置或钥匙串"));
        return;
    };
    let Some(key) = config.api_key.as_deref() else {
        emit(failure(
            "AI_NOT_CONFIGURED",
            "请先配置当前 AI 提供商的 API Key",
        ));
        return;
    };
    let mode = params.mode;
    let specs = tools_for_mode(mode);
    let mut session = ProviderSession {
        config: &config,
        key,
        client: &engine.client,
        tools: &specs,
        messages: Vec::new(),
        prompt: match mode {
            ChatMode::Local => prompts::LOCAL_MODE_PROMPT,
            ChatMode::Cloud => prompts::CLOUD_MODE_PROMPT,
        },
    };
    let history = params.history.unwrap_or_default();
    let start = history.len().saturating_sub(20);
    for item in history
        .into_iter()
        .skip(start)
        .filter(|item| matches!(item.role.as_str(), "user" | "assistant"))
    {
        session.push_text(&item.role, &redact(&item.content, &config.redaction));
    }
    session.push_text("user", &redact(&params.message, &config.redaction));
    emit(AgentEvent::Status {
        status: "thinking".into(),
    });
    let mut text = StreamRedactor {
        pending: String::new(),
        secrets: &config.redaction,
    };
    let terminal = async {
        for _ in 0..MAX_TOOL_TURNS {
            let turn = tokio::select! {
                biased;
                _ = cancel.cancelled() => return cancelled(),
                turn = session.turn(|delta| {
                    let delta = text.push(delta);
                    if !delta.is_empty() { emit(AgentEvent::TextDelta { delta }); }
                }) => turn,
            };
            let turn = match turn {
                Ok(turn) => turn,
                Err(error) => return error.event(),
            };
            if turn.calls.is_empty() {
                return AgentEvent::Done { request_id: redact(&request_id, &config.redaction) };
            }
            let mut results = Vec::with_capacity(turn.calls.len());
            for call in &turn.calls {
                let tool = redact(&call.name, &config.redaction);
                let mut args = call.args.clone().unwrap_or(Value::Null);
                redact_json(&mut args, &config.redaction);
                emit(AgentEvent::ToolUse { tool: tool.clone(), args });
                let mut result = tokio::select! {
                    biased;
                    _ = cancel.cancelled() => return cancelled(),
                    result = execute_tool(mode, &specs, &engine.db, engine.cloud.as_ref(), call) => result,
                };
                redact_json(&mut result.result, &config.redaction);
                emit(AgentEvent::ToolResult { tool, result: result.result.clone(), is_error: result.is_error });
                if !result.tracks.is_empty() {
                    for candidate in &mut result.tracks { redact_candidate(candidate, &config.redaction); }
                    emit(AgentEvent::Tracks { tracks: std::mem::take(&mut result.tracks) });
                }
                results.push(result);
            }
            session.push_results(turn, results);
        }
        failure("MAX_TURNS_EXCEEDED", "已达到 8 轮工具调用上限")
    }.await;
    if !text.pending.is_empty() && !cancel.is_cancelled() {
        // Only an incomplete credential prefix can be buffered here.
        emit(AgentEvent::TextDelta {
            delta: "[REDACTED]".into(),
        });
    }
    emit(terminal);
}

fn cancelled() -> AgentEvent {
    failure("CHAT_CANCELLED", "对话已取消")
}

fn failure(code: &str, message: impl Into<String>) -> AgentEvent {
    AgentEvent::Error {
        code: code.into(),
        message: message.into(),
    }
}

struct StreamRedactor<'a> {
    pending: String,
    secrets: &'a [String],
}

impl StreamRedactor<'_> {
    fn push(&mut self, delta: &str) -> String {
        self.pending.push_str(delta);
        let mut output = String::new();
        let mut rest = self.pending.as_str();
        while !rest.is_empty() {
            if self
                .secrets
                .iter()
                .any(|secret| secret.len() > rest.len() && secret.starts_with(rest))
            {
                break;
            }
            if let Some(secret) = self
                .secrets
                .iter()
                .filter(|secret| !secret.is_empty() && rest.starts_with(secret.as_str()))
                .max_by_key(|secret| secret.len())
            {
                output.push_str("[REDACTED]");
                rest = &rest[secret.len()..];
            } else if let Some(ch) = rest.chars().next() {
                output.push(ch);
                rest = &rest[ch.len_utf8()..];
            }
        }
        let consumed = self.pending.len() - rest.len();
        self.pending.drain(..consumed);
        output
    }
}

fn redact_json(value: &mut Value, secrets: &[String]) {
    match value {
        Value::String(text) => *text = redact(text, secrets),
        Value::Array(items) => items
            .iter_mut()
            .for_each(|value| redact_json(value, secrets)),
        Value::Object(fields) => {
            for (name, mut value) in std::mem::take(fields) {
                redact_json(&mut value, secrets);
                fields.insert(redact(&name, secrets), value);
            }
        }
        _ => {}
    }
}

fn redact_candidate(candidate: &mut TrackCandidate, secrets: &[String]) {
    for text in [&mut candidate.title, &mut candidate.author] {
        *text = redact(text, secrets);
    }
    for text in [
        &mut candidate.track_id,
        &mut candidate.bvid,
        &mut candidate.cover,
        &mut candidate.reason,
    ]
    .into_iter()
    .filter_map(Option::as_mut)
    {
        *text = redact(text, secrets);
    }
    if let Some(track) = &mut candidate.track {
        for text in [
            &mut track.id,
            &mut track.rel_path,
            &mut track.subdir,
            &mut track.title,
            &mut track.author,
            &mut track.album,
            &mut track.ext,
            &mut track.bvid,
            &mut track.source,
            &mut track.cover_key,
            &mut track.added_at,
        ] {
            *text = redact(text, secrets);
        }
    }
}
