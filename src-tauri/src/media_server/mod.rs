mod range;

use std::{net::Ipv4Addr, path::PathBuf, sync::Arc};

use axum::{
    body::Body,
    extract::{Path, Query, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use futures_util::TryStreamExt;
use serde::Deserialize;
use subtle::ConstantTimeEq;
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncSeekExt, SeekFrom},
    net::TcpListener,
    sync::oneshot,
    task::JoinHandle,
};
use tokio_util::io::ReaderStream;

use crate::{
    bili::{validate_bvid, BiliClient},
    error::AppError,
    library::{blocking, LibraryService},
};
pub use range::parse_byte_range;

const TOKEN_HEADER: &str = "x-shiyin-token";
const ALLOWED_ORIGINS: &[&str] = &[
    "http://tauri.localhost",
    "https://tauri.localhost",
    "tauri://localhost",
    "http://127.0.0.1:5173",
    "http://localhost:5173",
];

#[derive(Clone)]
struct MediaState {
    library: Arc<LibraryService>,
    token: Arc<str>,
    bili: Option<Arc<BiliClient>>,
}

async fn bili_preflight(Path(bvid): Path<String>) -> Result<StatusCode, StatusCode> {
    validate_bvid(&bvid).map_err(status)?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct BiliStreamQuery {
    cid: Option<String>,
}

async fn bili_audio(
    State(state): State<MediaState>,
    Path(bvid): Path<String>,
    Query(query): Query<BiliStreamQuery>,
    method: Method,
    request_headers: HeaderMap,
) -> Result<Response, StatusCode> {
    bili_stream(state, bvid, query, method, request_headers, false).await
}

async fn bili_video(
    State(state): State<MediaState>,
    Path(bvid): Path<String>,
    Query(query): Query<BiliStreamQuery>,
    method: Method,
    request_headers: HeaderMap,
) -> Result<Response, StatusCode> {
    bili_stream(state, bvid, query, method, request_headers, true).await
}

async fn bili_stream(
    state: MediaState,
    bvid: String,
    query: BiliStreamQuery,
    method: Method,
    request_headers: HeaderMap,
    video: bool,
) -> Result<Response, StatusCode> {
    let bvid = validate_bvid(&bvid).map_err(status)?;
    let cid = query
        .cid
        .map(|value| {
            if !value.bytes().all(|digit| digit.is_ascii_digit()) {
                return Err(StatusCode::BAD_REQUEST);
            }
            value
                .parse::<u64>()
                .ok()
                .filter(|cid| *cid > 0)
                .ok_or(StatusCode::BAD_REQUEST)
        })
        .transpose()?;
    let bili = state.bili.ok_or(StatusCode::NOT_FOUND)?;
    let mut ranges = request_headers.get_all(header::RANGE).iter();
    let range = ranges
        .next()
        .map(|value| value.to_str().map_err(|_| StatusCode::BAD_REQUEST))
        .transpose()?;
    if ranges.next().is_some() || range.is_some_and(|value| value.contains(',')) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let range = if method == Method::HEAD { None } else { range };
    let (upstream, prefix, fallback_mime) = if video {
        (
            bili.open_video_stream_with_cid(&bvid, cid, range).await,
            "video/",
            "video/mp4",
        )
    } else {
        (
            bili.open_audio_stream_with_cid(&bvid, cid, range).await,
            "audio/",
            "audio/mp4",
        )
    };
    let upstream = upstream.map_err(|error| match error {
        AppError::NotFound(_) => StatusCode::NOT_FOUND,
        AppError::InvalidInput(_) => StatusCode::BAD_REQUEST,
        _ => StatusCode::BAD_GATEWAY,
    })?;
    let code = upstream.response.status();
    let mut headers = HeaderMap::new();
    for name in [
        header::CONTENT_LENGTH,
        header::CONTENT_RANGE,
        header::CONTENT_ENCODING,
    ] {
        if let Some(value) = upstream.response.headers().get(&name) {
            headers.insert(name, value.clone());
        }
    }
    let mime = upstream
        .response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .filter(|value| value.starts_with(prefix) || *value == "application/octet-stream");
    let mime = mime.or_else(|| {
        upstream
            .mime_type
            .starts_with(prefix)
            .then_some(upstream.mime_type.as_str())
    });
    headers.insert(
        header::CONTENT_TYPE,
        mime.and_then(|value| HeaderValue::from_str(value).ok())
            .unwrap_or_else(|| HeaderValue::from_static(fallback_mime)),
    );
    headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    let body = if method == Method::HEAD {
        Body::empty()
    } else {
        Body::from_stream(
            upstream
                .response
                .bytes_stream()
                .map_err(|_| std::io::Error::other("B站媒体流中断")),
        )
    };
    Ok((code, headers, body).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use tokio::{io::AsyncWriteExt, net::TcpStream};

    #[tokio::test]
    async fn binds_a_loopback_port_and_authenticates_over_tcp() {
        let dir = tempfile::tempdir().unwrap();
        let library = Arc::new(
            LibraryService::new(
                Database::open_in_memory().unwrap(),
                dir.path().join("covers"),
                dir.path().join("music"),
                Vec::new(),
            )
            .unwrap(),
        );
        let server = MediaServer::start(library, "test-token".into(), None)
            .await
            .unwrap();
        assert!(server.is_ready());
        let mut socket = TcpStream::connect((Ipv4Addr::LOCALHOST, server.port))
            .await
            .unwrap();
        socket.write_all(b"GET /media/track/0123456789abcdef HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n").await.unwrap();
        let mut response = Vec::new();
        tokio::time::timeout(
            std::time::Duration::from_secs(5),
            socket.read_to_end(&mut response),
        )
        .await
        .unwrap()
        .unwrap();
        assert!(response.starts_with(b"HTTP/1.1 401"));
    }
}

pub(crate) struct MediaServer {
    pub(crate) port: u16,
    shutdown: Option<oneshot::Sender<()>>,
    task: JoinHandle<()>,
}

impl MediaServer {
    pub(crate) async fn start(
        library: Arc<LibraryService>,
        token: Arc<str>,
        bili: Option<Arc<BiliClient>>,
    ) -> Result<Self, AppError> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let port = listener.local_addr()?.port();
        let (shutdown, stop) = oneshot::channel();
        let task = tokio::spawn(async move {
            if let Err(error) = axum::serve(listener, router_with_bili(library, token, bili))
                .with_graceful_shutdown(async {
                    let _ = stop.await;
                })
                .await
            {
                tracing::error!(%error, "media server stopped");
            }
        });
        Ok(Self {
            port,
            shutdown: Some(shutdown),
            task,
        })
    }

    pub(crate) fn is_ready(&self) -> bool {
        !self.task.is_finished()
    }
}

impl Drop for MediaServer {
    fn drop(&mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            let _ = shutdown.send(());
        }
    }
}

pub fn router(library: Arc<LibraryService>, token: Arc<str>) -> Router {
    router_with_bili(library, token, None)
}

pub fn router_with_bili(
    library: Arc<LibraryService>,
    token: Arc<str>,
    bili: Option<Arc<BiliClient>>,
) -> Router {
    let state = MediaState {
        library,
        token,
        bili,
    };
    Router::new()
        .route("/media/track/{track_id}", get(track).options(preflight))
        .route("/media/cover/{cover_key}", get(cover).options(preflight))
        .route(
            "/media/bili/{bvid}",
            get(bili_audio).options(bili_preflight),
        )
        .route(
            "/media/bili-video/{bvid}",
            get(bili_video).options(bili_preflight),
        )
        .fallback(StatusCode::NOT_FOUND)
        .layer(middleware::from_fn_with_state(state.clone(), authorize))
        .with_state(state)
}

#[derive(Deserialize)]
struct TokenQuery {
    token: Option<String>,
}

async fn authorize(State(state): State<MediaState>, request: Request, next: Next) -> Response {
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .filter(|value| {
            value
                .to_str()
                .is_ok_and(|origin| ALLOWED_ORIGINS.contains(&origin))
        })
        .cloned();
    let query_token = Query::<TokenQuery>::try_from_uri(request.uri())
        .ok()
        .and_then(|query| query.0.token);
    let valid = |value: &[u8]| bool::from(state.token.as_bytes().ct_eq(value));
    let authorized = query_token
        .as_deref()
        .is_some_and(|value| valid(value.as_bytes()))
        | request
            .headers()
            .get(TOKEN_HEADER)
            .is_some_and(|value| valid(value.as_bytes()));
    let mut response = if authorized {
        next.run(request).await
    } else {
        StatusCode::UNAUTHORIZED.into_response()
    };
    let headers = response.headers_mut();
    headers.insert(header::VARY, HeaderValue::from_static("Origin"));
    if headers.contains_key(header::ETAG) {
        // A shared cache must not replay a header-authenticated cover to an anonymous request.
        headers.append(header::VARY, HeaderValue::from_static("X-Shiyin-Token"));
    }
    headers.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    if let Some(origin) = origin {
        headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            HeaderValue::from_static("GET, HEAD, OPTIONS"),
        );
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            HeaderValue::from_static("Range, X-Shiyin-Token"),
        );
        headers.insert(
            header::ACCESS_CONTROL_EXPOSE_HEADERS,
            HeaderValue::from_static("Content-Length, Content-Range, Accept-Ranges"),
        );
    }
    response
}

async fn preflight() -> StatusCode {
    StatusCode::NO_CONTENT
}

async fn track(
    State(state): State<MediaState>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let (path, mime) = blocking(move || state.library.resolve_playable_track(&id))
        .await
        .map_err(status)?;
    let (file, size) = open_file(path).await?;
    let mut ranges = headers.get_all(header::RANGE).iter();
    // Tracks have no strong representation validator, so an If-Range condition cannot match.
    let range_header = (method == Method::GET && !headers.contains_key(header::IF_RANGE))
        .then(|| ranges.next())
        .flatten();
    let range = match range_header {
        None => None,
        Some(value) => {
            let parsed = value
                .to_str()
                .ok()
                .and_then(|value| parse_byte_range(value, size));
            match parsed.filter(|_| ranges.next().is_none()) {
                Some(range) => Some(range),
                None => {
                    return Ok((
                        StatusCode::RANGE_NOT_SATISFIABLE,
                        [
                            (header::CONTENT_RANGE, format!("bytes */{size}")),
                            (header::ACCEPT_RANGES, "bytes".into()),
                        ],
                    )
                        .into_response())
                }
            }
        }
    };
    let (status, start, len) = range.map_or((StatusCode::OK, 0, size), |(start, end)| {
        (StatusCode::PARTIAL_CONTENT, start, end - start + 1)
    });
    let body = stream(file, &method, start, len).await?;
    let mut response = (
        status,
        [
            (header::CONTENT_TYPE, mime.to_owned()),
            (header::CONTENT_LENGTH, len.to_string()),
            (header::ACCEPT_RANGES, "bytes".into()),
            (header::CACHE_CONTROL, "no-store".into()),
        ],
        body,
    )
        .into_response();
    if let Some((start, end)) = range {
        response.headers_mut().insert(
            header::CONTENT_RANGE,
            HeaderValue::from_str(&format!("bytes {start}-{end}/{size}"))
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        );
    }
    Ok(response)
}

async fn cover(
    State(state): State<MediaState>,
    Path(key): Path<String>,
    method: Method,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let (path, mime) = {
        let key = key.clone();
        blocking(move || state.library.resolve_cover_file(&key))
            .await
            .map_err(status)?
    };
    let (file, size) = open_file(path).await?;
    let etag = format!("\"{key}\"");
    let cache_headers = [
        (header::ETAG, etag.clone()),
        (header::CACHE_CONTROL, "public, max-age=86400".into()),
    ];
    if headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .any(|value| value == "*" || value.strip_prefix("W/").unwrap_or(value) == etag)
    {
        return Ok((StatusCode::NOT_MODIFIED, cache_headers).into_response());
    }
    let body = stream(file, &method, 0, size).await?;
    Ok((
        cache_headers,
        [
            (header::CONTENT_TYPE, mime.to_owned()),
            (header::CONTENT_LENGTH, size.to_string()),
        ],
        body,
    )
        .into_response())
}

async fn open_file(path: PathBuf) -> Result<(File, u64), StatusCode> {
    let missing = |error: std::io::Error| status(error.into());
    let file = File::open(&path).await.map_err(missing)?;
    let metadata = file.metadata().await.map_err(missing)?;
    if !metadata.is_file() || tokio::fs::canonicalize(&path).await.map_err(missing)? != path {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok((file, metadata.len()))
}

async fn stream(mut file: File, method: &Method, start: u64, len: u64) -> Result<Body, StatusCode> {
    if *method == Method::HEAD || len == 0 {
        return Ok(Body::empty());
    }
    if start > 0 {
        file.seek(SeekFrom::Start(start))
            .await
            .map_err(|error| status(error.into()))?;
    }
    Ok(Body::from_stream(ReaderStream::new(file.take(len))))
}

fn status(error: AppError) -> StatusCode {
    match error {
        AppError::InvalidInput(_) => StatusCode::BAD_REQUEST,
        AppError::NotFound(_) => StatusCode::NOT_FOUND,
        AppError::PermissionDenied(_) => StatusCode::FORBIDDEN,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    }
}
