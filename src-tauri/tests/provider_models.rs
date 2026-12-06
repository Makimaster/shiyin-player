use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

use axum::{
    extract::Request,
    http::{header, Method, StatusCode},
    response::{IntoResponse, Response},
    Router,
};
use serde_json::{json, Value};
use shiyin_player_lib::{
    ai::{fetch_provider_models, http_client, FetchModelsParams},
    config::{secrets::MemorySecretStore, ConfigService, SaveSettingsInput},
    error::AppError,
};

const TEMPORARY_KEY: &str = "temporary-test-credential";
const STORED_KEY: &str = "stored-test-credential";

fn settings(path: &std::path::Path) -> ConfigService {
    ConfigService::load(
        path.join("settings.json"),
        path.join("music"),
        Arc::new(MemorySecretStore::default()),
    )
    .unwrap()
}

#[tokio::test]
async fn follows_three_redirects_and_stops_before_the_fourth() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = Router::new().fallback(|request: Request| async move {
        assert_eq!(request.method(), Method::POST);
        assert_eq!(
            request.headers()[header::AUTHORIZATION],
            format!("Bearer {TEMPORARY_KEY}")
        );
        let hop = request
            .uri()
            .path()
            .trim_start_matches('/')
            .parse::<u8>()
            .unwrap();
        (
            StatusCode::PERMANENT_REDIRECT,
            [(header::LOCATION, format!("/{}", hop + 1))],
        )
            .into_response()
    });
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let response = http_client()
        .unwrap()
        .post(format!("{base}/0"))
        .bearer_auth(TEMPORARY_KEY)
        .body("{}")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::PERMANENT_REDIRECT);
    assert_eq!(response.url().path(), "/3");
    assert_eq!(response.headers()[header::LOCATION], "/4");
    server.abort();
}

#[tokio::test]
async fn follows_same_host_308_and_redacts_model_list() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = Router::new().fallback(|request: Request| async move {
        assert_eq!(request.method(), Method::GET);
        assert_eq!(
            request.headers()[header::AUTHORIZATION],
            format!("Bearer {TEMPORARY_KEY}")
        );
        match request.uri().path() {
            "/redirect/models" => (
                StatusCode::PERMANENT_REDIRECT,
                [(header::LOCATION, "/redirect/models/")],
            )
                .into_response(),
            "/redirect/models/" => {
                model_json(json!({"data": [{"id": "model-a"}, {"id": TEMPORARY_KEY}]}))
            }
            _ => StatusCode::NOT_FOUND.into_response(),
        }
    });
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let root = tempfile::tempdir().unwrap();
    let models = fetch_provider_models(&http_client().unwrap(), Arc::new(settings(root.path())),
        params(json!({"providerId": "custom", "apiKey": TEMPORARY_KEY, "baseUrl": format!("{base}/redirect")}))).await.unwrap();
    assert_eq!(
        serde_json::to_value(models).unwrap(),
        json!([{"id":"model-a","label":"model-a"}])
    );
    server.abort();
}

#[tokio::test]
async fn stops_cross_host_308_before_sending_any_request() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let arrivals = Arc::new(AtomicUsize::new(0));
    let router = Router::new().fallback({
        let arrivals = arrivals.clone();
        move |request: Request| {
            let arrivals = arrivals.clone();
            async move {
                if request.uri().path() == "/foreign" {
                    arrivals.fetch_add(1, Ordering::Relaxed);
                    return StatusCode::BAD_REQUEST.into_response();
                }
                (
                    StatusCode::PERMANENT_REDIRECT,
                    [(
                        header::LOCATION,
                        format!("http://localhost:{}/foreign", address.port()),
                    )],
                    TEMPORARY_KEY,
                )
                    .into_response()
            }
        }
    });
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let root = tempfile::tempdir().unwrap();
    let config = Arc::new(settings(root.path()));
    let client = http_client().unwrap();
    for provider in ["custom", "anthropic", "gemini"] {
        let error = fetch_provider_models(&client, config.clone(),
            params(json!({"providerId": provider, "apiKey": TEMPORARY_KEY, "baseUrl": format!("http://{address}/blocked")}))).await.unwrap_err();
        let payload = serde_json::to_string(&error).unwrap();
        assert!(payload.contains("308"));
        assert!(!payload.contains(TEMPORARY_KEY));
    }
    assert_eq!(arrivals.load(Ordering::Relaxed), 0);
    server.abort();
}

fn model_json(value: Value) -> Response {
    ([("content-type", "application/json")], value.to_string()).into_response()
}

fn params(data: Value) -> FetchModelsParams {
    serde_json::from_value(data).unwrap()
}

async fn model_endpoint(request: Request) -> Response {
    assert_eq!(request.method(), Method::GET);
    let headers = request.headers();
    let auth = |name| headers.get(name).and_then(|value| value.to_str().ok());
    match request.uri().to_string().as_str() {
        "/deepseek/v1/models"
            if auth("authorization") == Some("Bearer temporary-test-credential") =>
        {
            model_json(
                json!({ "data": [ { "id": "zeta" }, { "id": "alpha" }, { "id": "alpha" },
                { "id": TEMPORARY_KEY }, { "id": format!("echo-{STORED_KEY}") } ] }),
            )
        }
        "/qwen/compatible-mode/v1/models"
            if auth("authorization") == Some("Bearer stored-test-credential") =>
        {
            model_json(json!({ "data": [ { "id": "qwen-test" } ] }))
        }
        "/anthropic/v1/models"
            if auth("x-api-key") == Some(TEMPORARY_KEY)
                && auth("anthropic-version") == Some("2023-06-01") =>
        {
            model_json(json!({ "data": [ { "id": "claude-test" } ] }))
        }
        "/gemini/v1beta/models" if auth("x-goog-api-key") == Some(TEMPORARY_KEY) => {
            model_json(json!({ "models": [
                { "name": "models/gemini-test", "displayName": format!("A model {TEMPORARY_KEY}"), "supportedGenerationMethods": ["generateContent"] },
                { "name": "models/embed", "supportedGenerationMethods": ["embedContent"] }
            ] }))
        }
        "/error/models" => (
            StatusCode::UNAUTHORIZED,
            format!("rejected {TEMPORARY_KEY} and {STORED_KEY}"),
        )
            .into_response(),
        _ => StatusCode::BAD_REQUEST.into_response(),
    }
}

#[tokio::test]
async fn fetches_protocol_lists_with_temporary_and_stored_keys_without_echoing_them() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let router = Router::new().fallback(model_endpoint);
        axum::serve(listener, router).await.unwrap();
    });
    let root = tempfile::tempdir().unwrap();
    let config = Arc::new(settings(root.path()));
    for (provider, path) in [
        ("deepseek", "deepseek/v1"),
        ("qwen", "qwen/compatible-mode/v1/"),
    ] {
        config
            .save(
                serde_json::from_value::<SaveSettingsInput>(json!({
                    "provider": {"id": provider, "baseUrl": format!("{base}/{path}"),
                        "apiKey": {"action": "set", "value": STORED_KEY}}
                }))
                .unwrap(),
            )
            .unwrap();
    }
    let client = http_client().unwrap();
    let cases = [
        (
            json!({"providerId":"deepseek", "apiKey":TEMPORARY_KEY}),
            vec!["alpha", "zeta"],
        ),
        (
            json!({"providerId":"qwen", "apiKey":" "}),
            vec!["qwen-test"],
        ),
        (
            json!({"providerId":"anthropic", "apiKey":TEMPORARY_KEY, "baseUrl":format!("{base}/anthropic/v1/")}),
            vec!["claude-test"],
        ),
        (
            json!({"providerId":"gemini", "apiKey":TEMPORARY_KEY, "baseUrl":format!("{base}/gemini")}),
            vec!["gemini-test"],
        ),
    ];
    for (query, expected) in cases {
        let models = fetch_provider_models(&client, config.clone(), params(query))
            .await
            .unwrap();
        assert_eq!(
            models
                .iter()
                .map(|model| model.id.as_str())
                .collect::<Vec<_>>(),
            expected
        );
        let payload = serde_json::to_string(&models).unwrap();
        assert!(!payload.contains(TEMPORARY_KEY) && !payload.contains(STORED_KEY));
    }
    let error = fetch_provider_models(
        &client,
        config,
        params(json!({
            "providerId":"deepseek", "apiKey":TEMPORARY_KEY, "baseUrl":format!("{base}/error")
        })),
    )
    .await
    .unwrap_err();
    let payload = serde_json::to_string(&error).unwrap();
    assert!(payload.contains("401"));
    assert!(!payload.contains(TEMPORARY_KEY) && !payload.contains(STORED_KEY));
    server.abort();
}

#[tokio::test]
async fn returns_actionable_error_when_key_is_missing() {
    let root = tempfile::tempdir().unwrap();
    let config = Arc::new(settings(root.path()));
    let error = fetch_provider_models(
        &http_client().unwrap(),
        config,
        params(json!({"providerId":"deepseek"})),
    )
    .await
    .unwrap_err();
    assert!(matches!(error, AppError::InvalidInput(message) if message == "请先填入 API 密钥"));
}
