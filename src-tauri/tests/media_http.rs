use std::{fs, sync::Arc};

use axum::{
    body::{to_bytes, Body},
    http::{header, HeaderMap, Method, Request, StatusCode},
    Router,
};
use shiyin_player_lib::{db::Database, library::LibraryService, media_server::router};
use tower::ServiceExt;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const TRACK: &[u8] = b"0123456789abcdefghij";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\ncover";

#[tokio::test]
async fn imported_directory_audio_stays_indexed_and_is_playable_until_removed() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open_in_memory().unwrap();
    let library = Arc::new(
        LibraryService::new(
            db,
            dir.path().join("covers"),
            dir.path().join("music"),
            Vec::new(),
        )
        .unwrap(),
    );
    let outside = dir.path().join("outside");
    let nested = outside.join("nested");
    fs::create_dir_all(&nested).unwrap();
    let path = nested.join("outside.mp3");
    fs::write(&path, TRACK).unwrap();
    let invalid = outside.join("readme.txt");
    fs::write(&invalid, b"private").unwrap();
    let result = library
        .import_tracks(vec![
            outside.to_str().unwrap().into(),
            path.to_str().unwrap().into(),
            invalid.to_str().unwrap().into(),
        ])
        .await
        .unwrap();
    assert_eq!((result.added, result.skipped, result.total), (1, 2, 1));
    let track = &result.tracks[0];
    assert_eq!(
        library.scan_incremental().await.unwrap().tracks[0].id,
        track.id
    );

    let app = router(library.clone(), TOKEN.into());
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/media/track/{}", track.id))
                .header("X-Shiyin-Token", TOKEN)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        to_bytes(response.into_body(), 64).await.unwrap().as_ref(),
        TRACK
    );

    assert!(library
        .remove_track_from_library(&track.id)
        .await
        .unwrap()
        .is_some());
    assert!(path.is_file());
    assert!(library.scan_incremental().await.unwrap().tracks.is_empty());
    assert!(library.resolve_playable_track(&track.id).is_err());
}

struct Fixture {
    _dir: tempfile::TempDir,
    router: Router,
    track: String,
    empty: String,
    cover: String,
}

impl Fixture {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let root = dir.path().join("music");
        let library = Arc::new(
            LibraryService::new(db, dir.path().join("covers"), root.clone(), Vec::new()).unwrap(),
        );
        fs::write(root.join("song.mp3"), TRACK).unwrap();
        fs::write(root.join("song.png"), PNG).unwrap();
        fs::write(root.join("empty.wav"), []).unwrap();
        let result = library.scan_incremental().await.unwrap();
        let track = result
            .tracks
            .iter()
            .find(|track| track.rel_path == "song.mp3")
            .unwrap();
        let empty = result
            .tracks
            .iter()
            .find(|track| track.rel_path == "empty.wav")
            .unwrap();
        Self {
            router: router(library, TOKEN.into()),
            _dir: dir,
            track: format!("/media/track/{}", track.id),
            empty: format!("/media/track/{}", empty.id),
            cover: format!("/media/cover/{}", track.cover_key),
        }
    }

    async fn request(
        &self,
        method: Method,
        path: &str,
        headers: &[(&str, &str)],
    ) -> (StatusCode, HeaderMap, Vec<u8>) {
        let mut builder = Request::builder().method(method).uri(path);
        for (key, value) in headers {
            builder = builder.header(*key, *value);
        }
        let response = self
            .router
            .clone()
            .oneshot(builder.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let (parts, body) = response.into_parts();
        (
            parts.status,
            parts.headers,
            to_bytes(body, 4096).await.unwrap().to_vec(),
        )
    }
}

#[tokio::test]
async fn authentication_is_required_before_media_access() {
    let fixture = Fixture::new().await;
    for path in [&fixture.track, &fixture.cover, "/media/missing"] {
        assert_eq!(
            fixture.request(Method::GET, path, &[]).await.0,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            fixture
                .request(Method::GET, &format!("{path}?token=wrong"), &[])
                .await
                .0,
            StatusCode::UNAUTHORIZED
        );
    }
    assert_eq!(
        fixture.request(Method::HEAD, &fixture.track, &[]).await.0,
        StatusCode::UNAUTHORIZED
    );
    let (status, headers, bytes) = fixture
        .request(
            Method::GET,
            &format!("{}?token={TOKEN}", fixture.track),
            &[],
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_LENGTH], "20");
    assert_eq!(headers[header::CONTENT_TYPE], "audio/mpeg");
    assert_eq!(headers[header::ACCEPT_RANGES], "bytes");
    assert_eq!(bytes, TRACK);
    let (status, headers, bytes) = fixture
        .request(Method::HEAD, &fixture.track, &[("X-Shiyin-Token", TOKEN)])
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_LENGTH], "20");
    assert!(bytes.is_empty());
    assert_eq!(
        fixture
            .request(Method::POST, &fixture.track, &[("X-Shiyin-Token", TOKEN)])
            .await
            .0,
        StatusCode::METHOD_NOT_ALLOWED
    );
}

#[tokio::test]
async fn serves_exact_closed_open_suffix_and_clamped_ranges() {
    let fixture = Fixture::new().await;
    for (range, content_range, expected) in [
        ("bytes=0-9", "bytes 0-9/20", &TRACK[..10]),
        ("bytes=10-", "bytes 10-19/20", &TRACK[10..]),
        ("bytes=-5", "bytes 15-19/20", &TRACK[15..]),
        ("bytes=0-999999", "bytes 0-19/20", TRACK),
    ] {
        let (status, headers, bytes) = fixture
            .request(
                Method::GET,
                &fixture.track,
                &[("X-Shiyin-Token", TOKEN), ("range", range)],
            )
            .await;
        assert_eq!(status, StatusCode::PARTIAL_CONTENT);
        assert_eq!(headers[header::CONTENT_RANGE], content_range);
        assert_eq!(headers[header::CONTENT_LENGTH], expected.len().to_string());
        assert_eq!(headers[header::ACCEPT_RANGES], "bytes");
        assert_eq!(bytes, expected);
    }
    let (status, headers, body) = fixture
        .request(
            Method::HEAD,
            &fixture.track,
            &[("X-Shiyin-Token", TOKEN), ("range", "bytes=0-9")],
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_LENGTH], "20");
    assert!(!headers.contains_key(header::CONTENT_RANGE));
    assert!(body.is_empty());

    let (status, headers, body) = fixture
        .request(
            Method::GET,
            &fixture.track,
            &[
                ("X-Shiyin-Token", TOKEN),
                ("range", "bytes=0-9"),
                ("if-range", "\"stale\""),
            ],
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert!(!headers.contains_key(header::CONTENT_RANGE));
    assert_eq!(body, TRACK);
}

#[tokio::test]
async fn rejects_invalid_ranges_and_ranges_on_empty_files() {
    let fixture = Fixture::new().await;
    for range in [
        "bytes=9999-",
        "bytes=10-5",
        "bytes=0-a",
        "bytes=-0",
        "bytes=0-1,4-5",
    ] {
        let (status, headers, _) = fixture
            .request(
                Method::GET,
                &fixture.track,
                &[("X-Shiyin-Token", TOKEN), ("range", range)],
            )
            .await;
        assert_eq!(status, StatusCode::RANGE_NOT_SATISFIABLE, "{range}");
        assert_eq!(headers[header::CONTENT_RANGE], "bytes */20");
    }
    let (status, headers, _) = fixture
        .request(
            Method::GET,
            &fixture.empty,
            &[("X-Shiyin-Token", TOKEN), ("range", "bytes=0-")],
        )
        .await;
    assert_eq!(status, StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(headers[header::CONTENT_RANGE], "bytes */0");
    let (status, headers, bytes) = fixture
        .request(Method::GET, &fixture.empty, &[("X-Shiyin-Token", TOKEN)])
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_LENGTH], "0");
    assert!(bytes.is_empty());
    assert_eq!(
        fixture
            .request(
                Method::GET,
                &fixture.track,
                &[
                    ("X-Shiyin-Token", TOKEN),
                    ("range", "bytes=0-1"),
                    ("range", "bytes=2-3")
                ]
            )
            .await
            .0,
        StatusCode::RANGE_NOT_SATISFIABLE
    );
}

#[tokio::test]
async fn serves_cover_cache_and_honors_matching_etag() {
    let fixture = Fixture::new().await;
    let (status, headers, bytes) = fixture
        .request(Method::GET, &fixture.cover, &[("X-Shiyin-Token", TOKEN)])
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_TYPE], "image/png");
    assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=86400");
    assert!(headers
        .get_all(header::VARY)
        .iter()
        .any(|value| value == "X-Shiyin-Token"));
    let etag = headers[header::ETAG].to_str().unwrap();
    assert_eq!(
        etag,
        format!("\"{}\"", fixture.cover.rsplit('/').next().unwrap())
    );
    assert_eq!(bytes, PNG);
    for value in [
        etag.to_owned(),
        format!("\"other\", W/{etag}"),
        "*".to_owned(),
    ] {
        let (status, headers, body) = fixture
            .request(
                Method::GET,
                &fixture.cover,
                &[("X-Shiyin-Token", TOKEN), ("if-none-match", &value)],
            )
            .await;
        assert_eq!(status, StatusCode::NOT_MODIFIED);
        assert_eq!(headers[header::ETAG], etag);
        assert!(body.is_empty());
    }
}

#[tokio::test]
async fn cors_echoes_only_allowed_origins_and_preflight_requires_a_token() {
    let fixture = Fixture::new().await;
    let path = format!("{}?token={TOKEN}", fixture.track);
    for origin in [
        "http://tauri.localhost",
        "https://tauri.localhost",
        "tauri://localhost",
        "http://127.0.0.1:5173",
        "http://localhost:5173",
    ] {
        let (status, headers, _) = fixture
            .request(
                Method::OPTIONS,
                &path,
                &[
                    ("origin", origin),
                    ("access-control-request-method", "GET"),
                    ("access-control-request-headers", "range,x-shiyin-token"),
                ],
            )
            .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(headers[header::ACCESS_CONTROL_ALLOW_ORIGIN], origin);
        assert_eq!(headers[header::VARY], "Origin");
        assert_eq!(
            headers[header::ACCESS_CONTROL_ALLOW_METHODS],
            "GET, HEAD, OPTIONS"
        );
        assert_eq!(
            headers[header::ACCESS_CONTROL_ALLOW_HEADERS],
            "Range, X-Shiyin-Token"
        );
        assert_eq!(
            headers[header::ACCESS_CONTROL_EXPOSE_HEADERS],
            "Content-Length, Content-Range, Accept-Ranges"
        );
    }
    for origin in [
        "https://evil.example",
        "http://tauri.localhost.evil.example",
        "null",
    ] {
        let (_, headers, _) = fixture
            .request(Method::GET, &path, &[("origin", origin)])
            .await;
        assert!(!headers.contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));
        assert_eq!(headers[header::VARY], "Origin");
    }
    assert_eq!(
        fixture
            .request(
                Method::OPTIONS,
                &fixture.track,
                &[("origin", "http://tauri.localhost")]
            )
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
}
