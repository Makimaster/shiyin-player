use std::{collections::BTreeMap, sync::Arc, time::Duration};

use reqwest::header::AUTHORIZATION;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    config::{redact, AiProtocol, AiProvider, ConfigService},
    error::AppError,
    library::blocking,
};

use super::{endpoint, sse};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchModelsParams {
    pub provider_id: AiProvider,
    pub api_key: Option<String>,
    pub base_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ModelOption {
    pub id: String,
    pub label: String,
}

pub async fn fetch_provider_models(
    client: &reqwest::Client,
    config: Arc<ConfigService>,
    params: FetchModelsParams,
) -> Result<Vec<ModelOption>, AppError> {
    let config = blocking(move || {
        config.resolve_model_request(params.provider_id, params.api_key, params.base_url)
    })
    .await?;
    let key = config
        .api_key
        .as_deref()
        .ok_or_else(|| AppError::InvalidInput("请先填入 API 密钥".into()))?;
    let path = config.base_url.path().trim_end_matches('/');
    let segments: &[&str] = match config.protocol {
        AiProtocol::Anthropic if !path.ends_with("/v1") => &["v1", "models"],
        AiProtocol::Gemini if !path.ends_with("/v1beta") => &["v1beta", "models"],
        _ => &["models"],
    };
    let target = endpoint(config.base_url, segments)
        .map_err(|_| AppError::InvalidInput("模型服务地址无效".into()))?;
    let invalid_key = |_| AppError::InvalidInput("API 密钥格式无效".into());
    let request = client.get(target).timeout(Duration::from_secs(15));
    let request = match config.protocol {
        AiProtocol::Openai => request.header(
            AUTHORIZATION,
            sse::key(&format!("Bearer {key}")).map_err(invalid_key)?,
        ),
        AiProtocol::Anthropic => request
            .header("x-api-key", sse::key(key).map_err(invalid_key)?)
            .header("anthropic-version", "2023-06-01"),
        AiProtocol::Gemini => request.header("x-goog-api-key", sse::key(key).map_err(invalid_key)?),
    };
    let response = request
        .send()
        .await
        .map_err(|_| AppError::Internal("无法连接模型服务".into()))?;
    let status = response.status();
    if !status.is_success() {
        // A stopped redirect also arrives here. Use only the status, never its URL or body.
        return Err(AppError::InvalidInput(format!(
            "获取模型失败（HTTP {}），可以手动输入模型名称",
            status.as_u16()
        )));
    }
    let invalid_models = || AppError::InvalidInput("无法读取模型列表，请手动输入模型名称".into());
    let response: Value = response.json().await.map_err(|_| invalid_models())?;
    let (list_field, id_field, label_field) = match config.protocol {
        AiProtocol::Gemini => ("models", "name", "displayName"),
        AiProtocol::Anthropic => ("data", "id", "display_name"),
        AiProtocol::Openai => ("data", "id", "id"),
    };
    let entries = response[list_field].as_array().ok_or_else(invalid_models)?;
    let mut models = BTreeMap::new();
    for model in entries {
        let Some(id) = model[id_field].as_str().map(str::trim) else {
            continue;
        };
        let id = if matches!(config.protocol, AiProtocol::Gemini) {
            if !model["supportedGenerationMethods"]
                .as_array()
                .is_some_and(|methods| methods.iter().any(|method| method == "generateContent"))
            {
                continue;
            }
            id.strip_prefix("models/").unwrap_or(id)
        } else {
            id
        };
        if id.is_empty() || redact(id, &config.redaction) != id {
            continue;
        }
        let label = model[label_field]
            .as_str()
            .filter(|label| !label.trim().is_empty())
            .unwrap_or(id);
        models.entry(id).or_insert_with(|| ModelOption {
            id: id.to_owned(),
            label: redact(label, &config.redaction),
        });
    }
    Ok(models.into_values().collect())
}
