use flate2::{
    write::{DeflateEncoder, GzEncoder, ZlibEncoder},
    Compression,
};
use std::{
    io::Write,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    body::{to_bytes, Body},
    extract::{Request, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Router,
};
use serde_json::{json, Value};
use shiyin_player_lib::{
    ai::{http_client, run_chat_stream, ChatEngine, ChatMode, SendChatParams},
    bili::{tools::BiliCloudTools, validate_bvid, BiliClient},
    config::{
        secrets::{MemorySecretStore, SecretUpdate},
        AiProvider, ConfigService, SaveSettingsInput,
    },
    db::{Database, DownloadJobDto, JobStatus},
    download::DownloadManager,
    error::AppError,
    library::LibraryService,
    media_server::router_with_bili,
};
use tower::ServiceExt;

const BVID: &str = "BV1234567890";
const TOKEN: &str = "mock-media-token";
const SESSION: &str = "mock-bili-credential";
const COLLECTION_BVID: &str = "BV2468135790";

#[derive(Clone)]
struct MockState {
    base: String,
    calls: Arc<Mutex<Vec<(String, String)>>>,
    playurl_cids: Arc<Mutex<Vec<String>>>,
    slow: bool,
}

fn collection_view(base: &str) -> Value {
    json!({
        "cid": 42, "title": "多 P 视频", "owner": {"name": "视频作者"},
        "duration": 67, "pic": format!("{base}/cover.png"),
        "pages": [
            {"cid": 42, "page": 7, "part": format!("第一集 {SESSION}"), "duration": 22},
            {"cid": 0, "part": "无效分集"},
            {"cid": 99, "part": " ", "duration": 45}
        ],
        "ugc_season": {"id": 10, "title": format!("合集 {SESSION}"), "sections": [
            {"episodes": [
                {"bvid": COLLECTION_BVID, "cid": 42, "title": format!("开场 {SESSION}"), "arc": {
                    "title": "后备标题", "author": {"name": format!("合集作者 {SESSION}")},
                    "duration": 22, "pic": format!("{base}/first.png")
                }},
                {"bvid": "invalid", "cid": 99},
                {"bvid": COLLECTION_BVID, "page": {"cid": 0}}
            ]},
            {"episodes": [
                {"bvid": COLLECTION_BVID, "page": {"cid": 42}, "title": "重复条目"},
                {"bvid": COLLECTION_BVID, "cid": 0, "title": "", "page": {"cid": 99, "duration": 45},
                    "arc": {"title": "第二集", "pic": format!("{base}/cover.png?SESSDATA={SESSION}")}}
            ]}
        ]}
    })
}

#[tokio::test]
async fn bili_view_parses_parts_and_deduplicates_redacted_collection_episodes() {
    let f = Fixture::start(false).await;
    let info = f.bili.get_video_info(COLLECTION_BVID).await.unwrap();
    let info = serde_json::to_value(info).unwrap();
    assert!(!info.to_string().contains(SESSION));
    assert_eq!(info["cid"], 42);
    assert_eq!(
        info["pages"],
        json!([
            {"cid": 42, "page": 7, "part": "第一集 [REDACTED]", "duration": 22},
            {"cid": 99, "page": 3, "part": "P3", "duration": 45}
        ])
    );
    assert_eq!(
        info["collection"],
        json!({"id": 10, "title": "合集 [REDACTED]", "episodes": [
            {"bvid": COLLECTION_BVID, "cid": 42, "title": "开场 [REDACTED]", "author": "合集作者 [REDACTED]",
                "duration": 22, "cover": format!("{}/first.png", f.mock.base)},
            {"bvid": COLLECTION_BVID, "cid": 99, "title": "第二集", "author": "视频作者",
                "duration": 45, "cover": format!("{}/cover.png", f.mock.base)}
        ]})
    );
    assert_eq!(
        f.mock.calls.lock().unwrap().as_slice(),
        [("/x/web-interface/view".into(), "GET".into())]
    );
    let single = serde_json::to_value(f.bili.get_video_info(BVID).await.unwrap()).unwrap();
    assert_eq!(single["pages"], json!([]));
    assert_eq!(single["collection"], Value::Null);
}

#[tokio::test]
async fn media_proxy_uses_explicit_cid_without_fetching_view() {
    for (route, expected_cids) in [("bili", &["99"][..]), ("bili-video", &["99", "99"][..])] {
        let f = Fixture::start(false).await;
        let router = router_with_bili(f.library.clone(), TOKEN.into(), Some(f.bili.clone()));
        let send = |query: &str, authenticated| {
            router.clone().oneshot(
                Request::builder()
                    .uri(format!("/media/{route}/{BVID}?{query}"))
                    .header(
                        "x-shiyin-token",
                        if authenticated { TOKEN } else { "invalid" },
                    )
                    .header(header::RANGE, "bytes=1-3")
                    .body(Body::empty())
                    .unwrap(),
            )
        };
        assert_eq!(
            send("cid=99", false).await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
        for query in [
            "cid=0",
            "cid=abc",
            "cid=-1",
            "cid=",
            "cid=99&cid=42",
            "cid=18446744073709551616",
        ] {
            assert_eq!(
                send(query, true).await.unwrap().status(),
                StatusCode::BAD_REQUEST,
                "{route} {query}"
            );
        }
        assert!(f.mock.calls.lock().unwrap().is_empty());
        let response = send("cid=99", true).await.unwrap();
        assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(to_bytes(response.into_body(), 32).await.unwrap(), "123");
        assert_eq!(
            f.mock.playurl_cids.lock().unwrap().as_slice(),
            expected_cids
        );
        assert!(!f
            .mock
            .calls
            .lock()
            .unwrap()
            .iter()
            .any(|(path, _)| path == "/x/web-interface/view"));
    }
}

fn compressed_danmaku(path: &str) -> Response {
    let xml = "\u{feff}  \n<i><d p=\"2,1,25,255\">测试弹幕</d></i>";
    let mut response = match path {
        "/43.xml" | "/46.xml" | "/47.xml" => {
            let mut encoder = DeflateEncoder::new(Vec::new(), Compression::fast());
            let bomb = format!("<i>{}</i>", " ".repeat(8 * 1024 * 1024));
            encoder
                .write_all(if path == "/47.xml" {
                    bomb.as_bytes()
                } else {
                    xml.as_bytes()
                })
                .unwrap();
            encoder.finish().unwrap().into_response()
        }
        "/44.xml" | "/49.xml" => {
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
            encoder.write_all(xml.as_bytes()).unwrap();
            encoder.finish().unwrap().into_response()
        }
        "/45.xml" | "/48.xml" => {
            let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
            encoder.write_all(xml.as_bytes()).unwrap();
            encoder.finish().unwrap().into_response()
        }
        _ => unreachable!(),
    };
    if let Some(encoding) = match path {
        "/43.xml" | "/44.xml" | "/47.xml" => Some("deflate"),
        "/45.xml" => Some("gzip"),
        _ => None,
    } {
        response
            .headers_mut()
            .insert(header::CONTENT_ENCODING, encoding.parse().unwrap());
    }
    response
}

#[tokio::test]
async fn danmaku_decodes_xml_and_compressed_bodies_with_a_fixed_limit() {
    let f = Fixture::start(false).await;
    let mut results = Vec::new();
    for cid in [42, 43, 44, 45, 46, 48, 49] {
        let expected = if cid == 42 {
            (3, "A")
        } else {
            (1, "测试弹幕")
        };
        let result = f.bili.get_danmaku(None, Some(cid)).await;
        results.push((
            cid,
            result.map(|r| (r.total, r.items[0].text.clone())),
            expected,
        ));
    }
    assert!(matches!(f.bili.get_danmaku(None, Some(47)).await,
        Err(AppError::Internal(message)) if message.contains("8 MB")));
    for (cid, result, (total, text)) in results {
        assert_eq!(
            result.unwrap_or_else(|e| panic!("CID {cid}: {e}")),
            (total, text.into())
        );
    }
}

#[tokio::test]
async fn video_proxy_authenticates_and_preserves_ranges_without_forwarding_cookies() {
    let f = Fixture::start(false).await;
    let router = router_with_bili(f.library.clone(), TOKEN.into(), Some(f.bili.clone()));
    let send = |method, path: &str, token, range: Option<&str>| {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::ORIGIN, "http://tauri.localhost");
        if token {
            request = request.header("x-shiyin-token", TOKEN);
        }
        if let Some(range) = range {
            request = request.header(header::RANGE, range);
        }
        router.clone().oneshot(request.body(Body::empty()).unwrap())
    };
    let path = format!("/media/bili-video/{BVID}");
    for (uri, token, range, expected) in [
        (path.as_str(), false, None, StatusCode::UNAUTHORIZED),
        ("/media/bili-video/bad", true, None, StatusCode::BAD_REQUEST),
        (
            path.as_str(),
            true,
            Some("bytes=1-3,5-6"),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        assert_eq!(
            send("GET", uri, token, range).await.unwrap().status(),
            expected
        );
    }
    assert!(f.mock.calls.lock().unwrap().is_empty());
    assert_eq!(
        send("OPTIONS", &path, true, None).await.unwrap().status(),
        StatusCode::NO_CONTENT
    );
    let partial = send("GET", &path, true, Some("bytes=1-3")).await.unwrap();
    assert_eq!(partial.status(), StatusCode::PARTIAL_CONTENT);
    for (name, value) in [
        ("content-type", "video/mp4"),
        ("content-length", "3"),
        ("content-range", "bytes 1-3/20"),
        ("accept-ranges", "bytes"),
        ("cache-control", "no-store"),
        ("x-content-type-options", "nosniff"),
        ("access-control-allow-origin", "http://tauri.localhost"),
    ] {
        assert_eq!(partial.headers()[name], value);
    }
    assert_eq!(to_bytes(partial.into_body(), 32).await.unwrap(), "123");
    {
        let calls = f.mock.calls.lock().unwrap();
        for cdn in ["/video-primary", "/video"] {
            assert_eq!(
                calls
                    .iter()
                    .filter(|(path, method)| path == cdn && method == "GET")
                    .count(),
                1
            );
        }
        assert_eq!(
            calls
                .iter()
                .filter(|(path, _)| path == "/x/player/wbi/playurl")
                .count(),
            2
        );
    }
    let head = send("HEAD", &path, true, None).await.unwrap();
    assert_eq!(head.status(), StatusCode::OK);
    assert_eq!(head.headers()[header::CONTENT_TYPE], "video/mp4");
    assert_eq!(head.headers()[header::CONTENT_LENGTH], "20");
    assert!(to_bytes(head.into_body(), 32).await.unwrap().is_empty());
    let invalid = send("GET", &path, true, Some("bytes=20-")).await.unwrap();
    assert_eq!(invalid.status(), StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(invalid.headers()[header::CONTENT_RANGE], "bytes */20");
    assert!(matches!(f.bili.get_mp4_videos(BVID, 51).await,
        Err(AppError::NotFound(resource)) if resource == "B站 MP4 视频"));
}

struct Fixture {
    dir: tempfile::TempDir,
    db: Database,
    config: Arc<ConfigService>,
    library: Arc<LibraryService>,
    bili: Arc<BiliClient>,
    mock: MockState,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Fixture {
    async fn start(slow: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let config = Arc::new(
            ConfigService::load(
                dir.path().join("settings.json"),
                dir.path().join("music"),
                Arc::new(MemorySecretStore::default()),
            )
            .unwrap(),
        );
        config
            .save(SaveSettingsInput {
                ffmpeg_bin: Some(dir.path().join("no-ffmpeg").to_string_lossy().into_owned()),
                download_dir: Some(dir.path().join("downloads").to_string_lossy().into_owned()),
                bili_sessdata: SecretUpdate::Set(SESSION.into()),
                ..Default::default()
            })
            .unwrap();
        let db = Database::open(&dir.path().join("library.db")).unwrap();
        let library = Arc::new(
            LibraryService::new(
                db.clone(),
                dir.path().join("covers"),
                dir.path().join("music"),
                Vec::new(),
            )
            .unwrap(),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let mock = MockState {
            base,
            calls: Arc::default(),
            playurl_cids: Arc::default(),
            slow,
        };
        let bili = Arc::new(
            BiliClient::with_origins(config.clone(), &mock.base, &mock.base, &mock.base).unwrap(),
        );
        let app = Router::new()
            .fallback(mock_response)
            .with_state(mock.clone());
        let task = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        Self {
            dir,
            db,
            config,
            library,
            bili,
            mock,
            task,
        }
    }

    fn manager(
        &self,
    ) -> (
        Arc<DownloadManager>,
        tokio::sync::mpsc::UnboundedReceiver<DownloadJobDto>,
    ) {
        let (send, recv) = tokio::sync::mpsc::unbounded_channel();
        let manager = DownloadManager::new(
            self.db.clone(),
            self.bili.clone(),
            self.library.clone(),
            self.config.clone(),
            move |job| {
                let _ = send.send(job);
            },
            |_| {},
        )
        .unwrap();
        (manager, recv)
    }
}

async fn mock_response(State(mock): State<MockState>, request: Request) -> Response {
    let path = request.uri().path();
    let query = request.uri().query().unwrap_or_default();
    mock.calls
        .lock()
        .unwrap()
        .push((path.into(), request.method().to_string()));
    if path == "/x/player/wbi/playurl" {
        let cid = url::form_urlencoded::parse(query.as_bytes())
            .find(|(name, _)| name == "cid")
            .expect("playurl requires CID")
            .1;
        mock.playurl_cids.lock().unwrap().push(cid.into_owned());
    }
    let envelope = |code, data| {
        (
            [(header::CONTENT_TYPE, "application/json")],
            json!({"code":code,"data":data}).to_string(),
        )
            .into_response()
    };
    match path {
        "/x/web-interface/nav" => envelope(-101, json!({"wbi_img":{
            "img_url":"https://example.test/7cd084941338484aae1ad9425b84077c.png",
            "sub_url":"https://example.test/4932caff0ff746eab6f01bf08b70ac45.png"}})),
        "/x/frontend/finger/spi" => envelope(0,json!({"b_3":"MOCK-BUVID"})),
        "/v1/chat/completions" => {
            let turn = mock.calls.lock().unwrap().iter().filter(|(path, _)| path == "/v1/chat/completions").count();
            let delta = match turn {
                1 => json!({"tool_calls":[{"index":0,"id":"search","function":{"name":"search_bili","arguments":"{\"keyword\":\"test\"}"}}]}),
                2 => json!({"tool_calls":[{"index":0,"id":"download","function":{"name":"download_bili_audio","arguments":json!({"bvids":[BVID]}).to_string()}}]}),
                _ => json!({"content":"下载已入队"}),
            };
            let frame = json!({"choices":[{"delta":delta}]});
            ([(header::CONTENT_TYPE, "text/event-stream")], format!("data: {frame}\n\ndata: [DONE]\n\n")).into_response()
        }
        "/x/web-interface/wbi/search/type" => {
            assert!(query.contains("w_rid="));
            assert_eq!(request.headers()[header::COOKIE], format!("SESSDATA={SESSION}; buvid3=MOCK-BUVID"));
            if query.contains("empty") { return envelope(0,Value::Null); }
            envelope(0,json!({"result":[
                {"bvid":BVID,"title":"<em>歌</em> &amp; 名","author":"歌手","duration":"1:02:03","pic":"//i.example.test/c.png"},
                {"bvid":"BV0987654321","title":SESSION,"duration":"12:34"}
            ]}))
        }
        "/x/web-interface/view" if query == format!("bvid={COLLECTION_BVID}") => {
            envelope(0, collection_view(&mock.base))
        }
        "/x/web-interface/view" => envelope(0,json!({"cid":42,"title":"CON/曲目","owner":{"name":"真实作者"},"duration":22,"pic":format!("{}/cover.png",mock.base)})),
        "/x/player/wbi/playurl" if query.contains("fnval=1&") => {
            assert!(query.contains("w_rid="));
            assert!(query.contains("fnver=0"));
            assert!(request.headers().contains_key(header::COOKIE));
            if query.contains("cid=51&") { return envelope(0, Value::Null); }
            if query.contains("platform=html5") {
                assert!(query.contains("qn=80") && query.contains("high_quality=1"));
                return envelope(0, json!({"durl":[{"url":format!("{}/video?SESSDATA={SESSION}",mock.base)}]}));
            }
            assert!(query.contains("qn=64"));
            envelope(0, json!({"durl":[{"url":format!("{}/video-primary",mock.base), "backup_url":[
                format!("{}/video-primary",mock.base),
                format!("{}/video?SESSDATA=another-value",mock.base),
                "file:///invalid.mp4", format!("{}/video",mock.base)
            ],"size":20}]}))
        }
        "/x/player/wbi/playurl" => envelope(0,json!({"dash":{"audio":[
            {"baseUrl":format!("{}/primary",mock.base),"backupUrl":[format!("{}/primary",mock.base),format!("{}/audio",mock.base)],"bandwidth":300,"mimeType":"audio/mp4","codecs":"mp4a"},
            {"base_url":format!("{}/low",mock.base),"bandwidth":100}
        ]}})),
        "/42.xml" => format!("<i><d p=\"2,1,36,255\">B &amp; C</d><d p=\"1,1,18,0\"> A </d><d p=\"bad\">bad</d><d p=\"3,1,25,0\">{SESSION}</d></i>").into_response(),
        "/43.xml" | "/44.xml" | "/45.xml" | "/46.xml" | "/47.xml" | "/48.xml" | "/49.xml" => compressed_danmaku(path),
        "/cover.png" => b"\x89PNG\r\n\x1a\nmock-image".as_slice().into_response(),
        "/primary" => StatusCode::BAD_GATEWAY.into_response(),
        "/video-primary" | "/video" => {
            assert!(!request.headers().contains_key(header::COOKIE));
            assert!(!request.uri().to_string().contains("SESSDATA"));
            assert_eq!(request.headers()[header::REFERER], format!("{}/video/{BVID}",mock.base));
            assert_eq!(request.headers()[header::ACCEPT_ENCODING], "identity");
            if path == "/video-primary" { return StatusCode::BAD_GATEWAY.into_response(); }
            match request.headers().get(header::RANGE).and_then(|range| range.to_str().ok()) {
                Some("bytes=1-3") => (StatusCode::PARTIAL_CONTENT, [(header::CONTENT_TYPE,"video/mp4"),(header::CONTENT_LENGTH,"3"),(header::CONTENT_RANGE,"bytes 1-3/20")], "123").into_response(),
                Some("bytes=20-") => (StatusCode::RANGE_NOT_SATISFIABLE, [(header::CONTENT_RANGE,"bytes */20")]).into_response(),
                None => ([(header::CONTENT_TYPE,"text/html"),(header::CONTENT_LENGTH,"20")], "01234567890123456789").into_response(),
                _ => StatusCode::BAD_REQUEST.into_response(),
            }
        }
        "/audio" => {
            assert!(!request.headers().contains_key(header::COOKIE));
            assert_eq!(request.headers()[header::REFERER], format!("{}/video/{BVID}",mock.base));
            if let Some(range) = request.headers().get(header::RANGE) {
                assert_eq!(range,"bytes=1-3");
                return (StatusCode::PARTIAL_CONTENT, [(header::CONTENT_TYPE,"audio/mp4"),(header::CONTENT_LENGTH,"3"),(header::CONTENT_RANGE,"bytes 1-3/20")], "123").into_response();
            }
            let delay = if mock.slow { Duration::from_secs(20) } else { Duration::from_millis(100) };
            let chunks = futures_util::stream::unfold(0, move |index| async move {
                if index >= 2 { return None; }
                if index == 1 { tokio::time::sleep(delay).await; }
                Some((Ok::<_, std::io::Error>("0123456789"), index + 1))
            });
            ([(header::CONTENT_TYPE,"audio/mp4"),(header::CONTENT_LENGTH,"20")], Body::from_stream(chunks)).into_response()
        }
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

#[tokio::test]
async fn bili_client_signs_search_parses_metadata_and_redacts_credentials() {
    let f = Fixture::start(false).await;
    for bad in [
        "../secret",
        "BV123456789/",
        "bv1234567890",
        " BV1234567890",
        "BV1234567é0",
    ] {
        assert!(validate_bvid(bad).is_err());
    }
    let output = f.bili.search_videos("中文 空格!'()*", 2).await.unwrap();
    assert_eq!(output.videos[0].title, "歌 & 名");
    assert_eq!(output.videos[0].duration, 3723);
    assert_eq!(output.videos[1].duration, 754);
    assert_eq!(output.videos[0].cover, "https://i.example.test/c.png");
    assert!(!serde_json::to_string(&output).unwrap().contains(SESSION));
    assert!(f
        .bili
        .search_videos("empty", 1)
        .await
        .unwrap()
        .videos
        .is_empty());
    assert_eq!(
        f.bili.get_video_info(BVID).await.unwrap().author,
        "真实作者"
    );
    let dash = f.bili.get_dash_audios(BVID, 42).await.unwrap();
    assert_eq!(
        dash.iter().map(|audio| audio.bandwidth).collect::<Vec<_>>(),
        [100, 300]
    );
    let danmaku = f.bili.get_danmaku(None, Some(42)).await.unwrap();
    assert_eq!(danmaku.total, 3);
    assert_eq!(
        (danmaku.items[0].time, danmaku.items[0].size),
        (1.0, "small")
    );
    assert_eq!(
        (
            &*danmaku.items[1].text,
            danmaku.items[1].size,
            &*danmaku.items[1].color
        ),
        ("B & C", "large", "#0000ff")
    );
    assert!(!serde_json::to_string(&danmaku).unwrap().contains(SESSION));
    let requests = f.mock.calls.lock().unwrap();
    assert_eq!(
        requests
            .iter()
            .filter(|(path, _)| path.ends_with("/nav"))
            .count(),
        1
    );
    assert_eq!(
        requests
            .iter()
            .filter(|(path, _)| path.ends_with("/spi"))
            .count(),
        1
    );
}

#[tokio::test]
async fn proxy_authenticates_and_gets_successful_cdn_only_once_after_backup() {
    let f = Fixture::start(false).await;
    let router = router_with_bili(f.library.clone(), TOKEN.into(), Some(f.bili.clone()));
    let path = format!("/media/bili/{BVID}");
    for suffix in ["", "?token=wrong"] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("{path}{suffix}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
    assert!(f.mock.calls.lock().unwrap().is_empty());
    let response = router
        .oneshot(
            Request::builder()
                .uri(format!("{path}?token={TOKEN}"))
                .header(header::RANGE, "bytes=1-3")
                .header(header::ORIGIN, "http://tauri.localhost")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        response.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
        "http://tauri.localhost"
    );
    assert_eq!(response.headers()[header::CONTENT_RANGE], "bytes 1-3/20");
    assert_eq!(response.headers()[header::CONTENT_LENGTH], "3");
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert_eq!(to_bytes(response.into_body(), 32).await.unwrap(), "123");
    let calls = f.mock.calls.lock().unwrap();
    assert_eq!(calls.iter().filter(|(path, _)| path == "/audio").count(), 1);
    assert_eq!(
        calls.iter().filter(|(path, _)| path == "/primary").count(),
        1
    );
    assert!(!calls.iter().any(|(path, _)| path == "/low"));
}

#[tokio::test]
async fn downloads_and_indexes_native_audio_via_the_agent_handlers() {
    let f = Fixture::start(false).await;
    let (manager, mut events) = f.manager();
    assert!(manager.enqueue(vec!["../bad".into()]).await.is_err());
    f.config
        .save(SaveSettingsInput {
            ai_provider: Some(AiProvider::Openai),
            openai_base_url: Some(format!("{}/v1", f.mock.base)),
            openai_api_key: SecretUpdate::Set("mock-ai-only".into()),
            ..Default::default()
        })
        .unwrap();
    let engine = ChatEngine {
        config: f.config.clone(),
        client: http_client().unwrap(),
        db: f.db.clone(),
        cloud: Arc::new(BiliCloudTools {
            client: f.bili.clone(),
            downloads: manager.clone(),
        }),
    };
    let mut trace = Vec::new();
    tokio::time::timeout(
        Duration::from_secs(5),
        run_chat_stream(
            &engine,
            "m3".into(),
            SendChatParams {
                request_id: None,
                message: "搜索并下载这首歌".into(),
                mode: ChatMode::Cloud,
                history: None,
            },
            Default::default(),
            |event| trace.push(serde_json::to_value(event).unwrap()),
        ),
    )
    .await
    .unwrap();
    assert!(trace.iter().any(
        |event| event["tool"] == "search_bili" && event["result"]["videos"][0]["bvid"] == BVID
    ));
    assert!(trace
        .iter()
        .any(|event| event["tool"] == "download_bili_audio"
            && event["result"]["jobs"][0]["status"] == "queued"));
    assert_eq!(trace.last().unwrap()["type"], "done");
    let mut progress = Vec::new();
    let done = loop {
        let update = next(&mut events).await;
        progress.push(update.progress);
        assert_ne!(update.status, JobStatus::Failed, "{:?}", update.error);
        if update.status == JobStatus::Completed {
            break update;
        }
    };
    assert!(progress.iter().any(|p| *p > 0.0 && *p < 90.0));
    assert_eq!(done.progress, 100.0);
    let track = done.track.unwrap();
    assert_eq!(
        (&*track.source, &*track.bvid, &*track.ext),
        ("local", BVID, ".m4a")
    );
    assert_eq!(track.author, "真实作者");
    let (path, _) = f.library.resolve_playable_track(&track.id).unwrap();
    assert!(path.starts_with(f.dir.path().join("downloads").canonicalize().unwrap()));
    assert!(path.with_extension("png").is_file());
    assert!(!track.cover_key.is_empty());
    assert_eq!(std::fs::read(path).unwrap(), b"01234567890123456789");
    assert_eq!(f.library.scan_incremental().await.unwrap().counts.total, 1);
    assert_eq!(
        manager.list().unwrap()[0].track.as_ref().unwrap().id,
        track.id
    );
    assert!(!serde_json::to_string(&manager.list().unwrap())
        .unwrap()
        .contains(SESSION));
}

#[tokio::test]
async fn cancel_cleans_partial_file_and_recovery_marks_interrupted_jobs() {
    let f = Fixture::start(true).await;
    let pending = f.db.enqueue_jobs(&[BVID.into()]).unwrap();
    let reopened = Database::open(&f.dir.path().join("library.db")).unwrap();
    reopened.recover_jobs().unwrap();
    assert_eq!(
        reopened.get_job(&pending[0].id).unwrap().status,
        JobStatus::Failed
    );
    drop(reopened);
    let (manager, mut events) = f.manager();
    let job = manager.retry(pending[0].id.clone()).await.unwrap();
    loop {
        let update = next(&mut events).await;
        if update.progress > 0.0 {
            break;
        }
        assert_ne!(update.status, JobStatus::Failed);
    }
    assert!(manager.cancel(&job.id).unwrap());
    loop {
        if next(&mut events).await.status == JobStatus::Cancelled {
            break;
        }
    }
    tokio::time::timeout(Duration::from_secs(3), manager.wait_idle())
        .await
        .unwrap();
    assert!(!walkdir::WalkDir::new(f.dir.path().join("downloads"))
        .into_iter()
        .filter_map(Result::ok)
        .any(|entry| entry.path().extension().is_some_and(|ext| ext == "part")));
    assert_eq!(f.db.count().unwrap(), 0);
}

#[tokio::test]
async fn raising_concurrency_starts_queued_jobs_and_shutdown_cancels_workers() {
    let f = Fixture::start(true).await;
    f.config
        .save(SaveSettingsInput {
            download_concurrency: Some(1),
            ..Default::default()
        })
        .unwrap();
    let (manager, mut events) = f.manager();
    let jobs = manager
        .enqueue(vec![BVID.into(), BVID.into()])
        .await
        .unwrap();
    while next(&mut events).await.progress == 0.0 {}
    assert_eq!(f.db.get_job(&jobs[1].id).unwrap().status, JobStatus::Queued);
    assert!(!manager
        .apply_settings(f.dir.path().join("downloads"), 2)
        .unwrap());
    manager.settings_changed(false).await;
    loop {
        let job = next(&mut events).await;
        if job.id == jobs[1].id && job.progress > 0.0 {
            break;
        }
    }
    manager.shutdown();
    tokio::time::timeout(Duration::from_secs(5), manager.wait_idle())
        .await
        .unwrap();
    for job in jobs {
        assert_eq!(f.db.get_job(&job.id).unwrap().status, JobStatus::Cancelled);
    }
}

async fn next(events: &mut tokio::sync::mpsc::UnboundedReceiver<DownloadJobDto>) -> DownloadJobDto {
    tokio::time::timeout(Duration::from_secs(5), events.recv())
        .await
        .expect("timed out waiting for job update")
        .unwrap()
}
