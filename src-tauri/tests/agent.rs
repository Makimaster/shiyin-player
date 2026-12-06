use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    body::Body,
    extract::{Request, State},
    response::Response,
    routing::post,
    Router,
};
use serde_json::{json, Value};
use shiyin_player_lib::{
    ai::{
        http_client, run_chat_stream,
        tools::{tools_for_mode, CloudResult, CloudToolHandler},
        AgentEvent, ChatEngine, ChatHistoryItem, ChatMode, SendChatParams, MAX_TOOL_TURNS,
    },
    config::{
        secrets::{MemorySecretStore, SecretUpdate},
        AiProvider, ConfigService, SaveProviderInput, SaveSettingsInput,
    },
    db::{Database, TrackRecord},
    error::AppError,
};
use tokio_util::sync::CancellationToken;

const KEY: &str = "test-provider-secret-47";
const COOKIE: &str = "test-bili-cookie-58";

struct RejectingCloudTools;

impl CloudToolHandler for RejectingCloudTools {
    fn search_bili(&self, _: String, _: u32) -> CloudResult<'_> {
        Box::pin(async { Err(AppError::InvalidInput("mock rejection".into())) })
    }

    fn get_bili_info(&self, _: String) -> CloudResult<'_> {
        Box::pin(async { unreachable!("unexpected tool") })
    }

    fn download_bili_audio(&self, _: Vec<String>) -> CloudResult<'_> {
        Box::pin(async { unreachable!("unexpected tool") })
    }
}

struct MockResponse {
    status: u16,
    frames: Vec<String>,
    hang: bool,
}

impl MockResponse {
    fn sse(frames: impl IntoIterator<Item = String>) -> Self {
        Self {
            status: 200,
            frames: frames.into_iter().collect(),
            hang: false,
        }
    }
}

struct Captured {
    path: String,
    auth: Option<String>,
    provider_version: Option<String>,
    body: Value,
}

struct Mock {
    url: String,
    requests: Arc<Mutex<Vec<Captured>>>,
    task: tokio::task::JoinHandle<()>,
}

impl Mock {
    async fn start(responses: Vec<MockResponse>) -> Self {
        #[derive(Clone)]
        struct Shared {
            replies: Arc<Mutex<VecDeque<MockResponse>>>,
            requests: Arc<Mutex<Vec<Captured>>>,
        }
        async fn handler(State(shared): State<Shared>, request: Request) -> Response {
            let (parts, body) = request.into_parts();
            let body = axum::body::to_bytes(body, 2_000_000).await.unwrap();
            let get = |header| {
                parts
                    .headers
                    .get(header)
                    .and_then(|value| value.to_str().ok())
                    .map(str::to_owned)
            };
            shared.requests.lock().unwrap().push(Captured {
                path: parts.uri.to_string(),
                auth: get("authorization")
                    .or_else(|| get("x-api-key"))
                    .or_else(|| get("x-goog-api-key")),
                provider_version: get("anthropic-version"),
                body: serde_json::from_slice(&body).unwrap(),
            });
            let Some(response) = shared.replies.lock().unwrap().pop_front() else {
                return Response::builder().status(500).body(Body::empty()).unwrap();
            };
            let chunks = futures_util::stream::iter(
                response.frames.into_iter().map(Ok::<_, std::io::Error>),
            );
            let tail = futures_util::stream::poll_fn(move |_| {
                if response.hang {
                    std::task::Poll::Pending
                } else {
                    std::task::Poll::Ready(None)
                }
            });
            let body = Body::from_stream(futures_util::StreamExt::chain(chunks, tail));
            Response::builder()
                .status(response.status)
                .header("content-type", "text/event-stream")
                .body(body)
                .unwrap()
        }
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let shared = Shared {
            replies: Arc::new(Mutex::new(responses.into())),
            requests: requests.clone(),
        };
        let router = Router::new().fallback(post(handler)).with_state(shared);
        let task = tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        });
        Self {
            url,
            requests,
            task,
        }
    }
}

impl Drop for Mock {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn engine(
    dir: &tempfile::TempDir,
    provider: AiProvider,
    endpoint: &str,
    configured: bool,
) -> ChatEngine {
    let config = Arc::new(
        ConfigService::load(
            dir.path().join("settings.json"),
            dir.path().join("music"),
            Arc::new(MemorySecretStore::default()),
        )
        .unwrap(),
    );
    let settings = SaveSettingsInput {
        ai_provider: Some(provider),
        provider: Some(SaveProviderInput {
            id: provider,
            model: None,
            base_url: Some(match provider {
                AiProvider::Anthropic | AiProvider::Gemini => endpoint.into(),
                _ => format!("{endpoint}/v1"),
            }),
            api_key: if configured {
                SecretUpdate::Set(KEY.into())
            } else {
                SecretUpdate::Keep
            },
        }),
        bili_sessdata: SecretUpdate::Set(COOKIE.into()),
        ..Default::default()
    };
    config.save(settings).unwrap();
    let db = Database::open_in_memory().unwrap();
    db.upsert_batch(&[TrackRecord {
        id: "0123456789abcdef".into(),
        abs_path: "private.wav".into(),
        rel_path: "song.wav".into(),
        subdir: String::new(),
        title: "测试曲目".into(),
        author: "测试作者".into(),
        album: String::new(),
        duration: 1.0,
        ext: ".wav".into(),
        size: 0,
        mtime_ms: 0,
        bvid: String::new(),
        source: "local".into(),
        cover_key: String::new(),
        added_at: "2026-12-05T00:00:00Z".into(),
    }])
    .unwrap();
    ChatEngine {
        config,
        db,
        client: http_client().unwrap(),
        cloud: Arc::new(RejectingCloudTools),
    }
}

fn params(mode: ChatMode) -> SendChatParams {
    SendChatParams {
        request_id: None,
        message: "请推荐音乐".into(),
        mode,
        history: None,
    }
}

fn frame(value: Value) -> String {
    format!("data: {value}\r\n\r\n")
}

fn openai_call(name: &str) -> MockResponse {
    MockResponse::sse([
        frame(
            json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call-1","function":{"name":name,"arguments":"{}"}}]}}]}),
        ),
        "data: [DONE]\n\n".into(),
    ])
}

async fn run(engine: &ChatEngine, params: SendChatParams) -> Vec<Value> {
    let mut events = Vec::new();
    tokio::time::timeout(
        Duration::from_secs(5),
        run_chat_stream(
            engine,
            "request-1".into(),
            params,
            CancellationToken::new(),
            |event| {
                events.push(serde_json::to_value(event).unwrap());
            },
        ),
    )
    .await
    .unwrap();
    events
}

#[tokio::test]
async fn openai_merges_fragments_and_emits_playable_recommendations_without_leaking_secrets() {
    let split = KEY.len() / 2;
    let first = MockResponse::sse([
        frame(
            json!({"choices":[{"delta":{"content":format!("推荐 {}", &KEY[..split]),"tool_calls":[{
                "index":0,"id":"call-","function":{"name":"recommend_","arguments":"{\"tracks\":["}
            }]}}]}),
        ),
        frame(
            json!({"choices":[{"delta":{"content":&KEY[split..],"tool_calls":[{"index":0,"id":"1","function":{"name":"tracks","arguments":
                format!("{{\"title\":\"测试曲目\",\"author\":\"测试作者\",\"reason\":\"{COOKIE}\"}}]}}")
            }}]}}]}),
        ),
        "data: \r\n\r\n".into(),
        "data: [DONE] \r\n\r\n".into(),
    ]);
    let last = MockResponse::sse(["data: {\"choices\":[\r\ndata: {\"delta\":{\"content\":\"好了\"},\"finish_reason\":\"stop\"}]}".into()]);
    let mock = Mock::start(vec![first, last]).await;
    let dir = tempfile::tempdir().unwrap();
    let engine = engine(&dir, AiProvider::Openai, &mock.url, true);
    let mut input = params(ChatMode::Local);
    input.history = Some(
        (0..24)
            .map(|index| ChatHistoryItem {
                role: if index == 10 {
                    "system"
                } else if index % 2 == 0 {
                    "user"
                } else {
                    "assistant"
                }
                .into(),
                content: format!("history-{index:02}"),
            })
            .collect(),
    );
    let events = run(&engine, input).await;
    let text: String = events
        .iter()
        .filter_map(|event| event["delta"].as_str())
        .collect();
    assert_eq!(text, "推荐 [REDACTED]好了");
    let tracks = events
        .iter()
        .find(|event| event["type"] == "tracks")
        .unwrap();
    assert_eq!(tracks["tracks"][0]["track"]["id"], "0123456789abcdef");
    assert_eq!(tracks["tracks"][0]["reason"], "[REDACTED]");
    let tool_index = events
        .iter()
        .position(|event| event["type"] == "toolResult")
        .unwrap();
    assert_eq!(events[tool_index]["isError"], false);
    assert_eq!(events[tool_index + 1]["type"], "tracks");
    assert_eq!(
        events.last().unwrap(),
        &json!({"type":"done","requestId":"request-1"})
    );
    let output = serde_json::to_string(&events).unwrap();
    assert!(!output.contains(KEY) && !output.contains(COOKIE));
    let requests = mock.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].path, "/v1/chat/completions");
    assert_eq!(
        requests[0].auth.as_deref(),
        Some(format!("Bearer {KEY}").as_str())
    );
    let messages = requests[0].body["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 21);
    assert_eq!(messages[1]["content"], "history-04");
    assert!(messages
        .iter()
        .all(|message| message["content"] != "history-10"));
    assert_eq!(
        requests[1].body["messages"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()["tool_call_id"],
        "call-1"
    );
}

#[tokio::test]
async fn anthropic_replays_tool_block_and_keeps_cloud_tools_out_of_local_mode() {
    let first = MockResponse::sse([
        frame(
            json!({"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"tu-1","name":"search_bili","input":{}}}),
        ),
        frame(
            json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"keyword\":"}}),
        ),
        frame(
            json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"\"music\"}"}}),
        ),
        frame(json!({"type":"content_block_stop","index":0})),
        frame(json!({"type":"message_stop"})),
    ]);
    let last = MockResponse::sse([
        frame(
            json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}),
        ),
        frame(
            json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"模式已隔离"}}),
        ),
        frame(json!({"type":"content_block_stop","index":0})),
        frame(json!({"type":"message_stop"})),
    ]);
    let mock = Mock::start(vec![first, last]).await;
    let dir = tempfile::tempdir().unwrap();
    let engine = engine(&dir, AiProvider::Anthropic, &mock.url, true);
    assert!(!tools_for_mode(ChatMode::Local)
        .iter()
        .any(|tool| tool.name == "search_bili"));
    let events = run(&engine, params(ChatMode::Local)).await;
    assert!(events
        .iter()
        .any(|event| event["type"] == "toolResult" && event["isError"] == true));
    assert!(events.iter().any(|event| event["delta"] == "模式已隔离"));
    assert_eq!(events.last().unwrap()["type"], "done");
    let requests = mock.requests.lock().unwrap();
    assert_eq!(requests[0].path, "/v1/messages");
    assert_eq!(requests[0].auth.as_deref(), Some(KEY));
    assert_eq!(requests[0].provider_version.as_deref(), Some("2023-06-01"));
    let messages = requests[1].body["messages"].as_array().unwrap();
    assert_eq!(messages[1]["content"][0]["input"]["keyword"], "music");
    assert_eq!(messages[2]["content"][0]["tool_use_id"], "tu-1");
    assert_eq!(messages[2]["content"][0]["is_error"], true);
}

#[tokio::test]
async fn gemini_keeps_model_parts_and_returns_native_function_responses() {
    let call = json!({"functionCall":{"id":"g-1","name":"search_bili","args":{"keyword":"音乐"}},"thoughtSignature":"keep"});
    let first = MockResponse::sse([frame(
        json!({"candidates":[{"finishReason":"STOP","content":{"parts":[{"text":"查找"},call]}}]}),
    )]);
    let last = MockResponse::sse([frame(
        json!({"candidates":[{"finishReason":"STOP","content":{"parts":[{"text":"稍后可用"}]}}]}),
    )]);
    let mock = Mock::start(vec![first, last]).await;
    let dir = tempfile::tempdir().unwrap();
    let engine = engine(&dir, AiProvider::Gemini, &mock.url, true);
    let events = run(&engine, params(ChatMode::Cloud)).await;
    assert!(events.iter().any(|event| event["type"] == "toolResult"
        && event["tool"] == "search_bili"
        && event["isError"] == true));
    assert_eq!(events.last().unwrap()["type"], "done");
    let requests = mock.requests.lock().unwrap();
    assert_eq!(
        requests[0].path,
        "/v1beta/models/gemini-2.5-flash:streamGenerateContent?alt=sse"
    );
    assert_eq!(requests[0].auth.as_deref(), Some(KEY));
    let contents = &requests[1].body["contents"];
    assert_eq!(contents[1]["role"], "model");
    assert_eq!(contents[1]["parts"][1], call);
    assert_eq!(contents[2]["role"], "user");
    let response = &contents[2]["parts"][0]["functionResponse"];
    assert_eq!(response["name"], "search_bili");
    assert_eq!(response["id"], "g-1");
    assert!(response["response"]["error"].is_string());
}

#[tokio::test]
async fn missing_key_and_tool_turn_limit_terminate_with_stable_errors() {
    let mock = Mock::start(
        (0..MAX_TOOL_TURNS)
            .map(|_| openai_call("list_all_tracks"))
            .collect(),
    )
    .await;
    let dir = tempfile::tempdir().unwrap();
    let missing = engine(&dir, AiProvider::Openai, &mock.url, false);
    let events = run(&missing, params(ChatMode::Local)).await;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["code"], "AI_NOT_CONFIGURED");
    assert!(mock.requests.lock().unwrap().is_empty());
    let configured = engine(&dir, AiProvider::Openai, &mock.url, true);
    let events = run(&configured, params(ChatMode::Local)).await;
    assert_eq!(
        events
            .iter()
            .filter(|event| event["type"] == "toolUse")
            .count(),
        8
    );
    assert_eq!(events.last().unwrap()["code"], "MAX_TURNS_EXCEEDED");
    assert_eq!(mock.requests.lock().unwrap().len(), 8);
}

#[tokio::test]
async fn cancellation_interrupts_an_inflight_stream() {
    let mock = Mock::start(vec![MockResponse {
        status: 200,
        hang: true,
        frames: vec![frame(json!({"choices":[{"delta":{"content":"开始"}}]}))],
    }])
    .await;
    let dir = tempfile::tempdir().unwrap();
    let engine = engine(&dir, AiProvider::Openai, &mock.url, true);
    let cancel = CancellationToken::new();
    let mut events = Vec::new();
    tokio::time::timeout(
        Duration::from_secs(2),
        run_chat_stream(
            &engine,
            "cancel-me".into(),
            params(ChatMode::Local),
            cancel.clone(),
            |event| {
                if matches!(event, AgentEvent::TextDelta { .. }) {
                    cancel.cancel();
                }
                events.push(serde_json::to_value(event).unwrap());
            },
        ),
    )
    .await
    .unwrap();
    assert_eq!(events.last().unwrap()["code"], "CHAT_CANCELLED");
    assert!(events.iter().all(|event| event["type"] != "done"));
}

#[tokio::test]
async fn upstream_error_bodies_are_never_forwarded() {
    let mock = Mock::start(vec![MockResponse {
        status: 401,
        hang: false,
        frames: vec![format!("{KEY} {COOKIE}")],
    }])
    .await;
    let dir = tempfile::tempdir().unwrap();
    let engine = engine(&dir, AiProvider::Openai, &mock.url, true);
    let events = run(&engine, params(ChatMode::Local)).await;
    assert_eq!(events.last().unwrap()["code"], "AI_HTTP_ERROR");
    let output = serde_json::to_string(&events).unwrap();
    assert!(!output.contains(KEY) && !output.contains(COOKIE));
}
