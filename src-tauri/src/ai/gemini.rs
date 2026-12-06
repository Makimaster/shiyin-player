use serde_json::{json, Value};

use super::{sse, ProviderSession, StreamError, ToolCall, Turn};

pub(super) async fn turn(
    session: &ProviderSession<'_>,
    mut emit: impl FnMut(&str),
) -> Result<Turn, StreamError> {
    let model = session
        .config
        .model
        .strip_prefix("models/")
        .unwrap_or(&session.config.model);
    let model = format!("{model}:streamGenerateContent");
    let path: &[&str] = if session
        .config
        .base_url
        .path()
        .trim_end_matches('/')
        .ends_with("/v1beta")
    {
        &["models", &model]
    } else {
        &["v1beta", "models", &model]
    };
    let mut endpoint = session.endpoint(path)?;
    endpoint.query_pairs_mut().append_pair("alt", "sse");
    let declarations = session.tools.iter().map(|spec| json!({"name":spec.name,"description":spec.description,"parameters":spec.schema})).collect::<Vec<_>>();
    let request = session.client.post(endpoint).header("x-goog-api-key", sse::key(session.key)?)
        .json(&json!({"systemInstruction":{"parts":[{"text":session.prompt}]},"contents":session.messages,"tools":[{"functionDeclarations":declarations}]}));
    let mut parts = Vec::new();
    let mut calls = Vec::new();
    let mut finished = false;
    let marker = sse::read(request, |_, frame| {
        if frame["promptFeedback"]["blockReason"].is_string() {
            return Err(StreamError::Protocol);
        }
        if let Some(candidates) = frame["candidates"].as_array() {
            if let Some(candidate) = candidates
                .iter()
                .find(|candidate| candidate["index"].as_u64().unwrap_or(0) == 0)
            {
                if let Some(reason) = candidate["finishReason"].as_str() {
                    if !matches!(reason, "STOP" | "MAX_TOKENS") {
                        return Err(StreamError::Protocol);
                    }
                    finished = true;
                }
                if let Some(incoming) = candidate["content"]["parts"].as_array() {
                    for part in incoming {
                        if part["thought"] != true {
                            if let Some(text) = part["text"].as_str() {
                                emit(text);
                            }
                        }
                        if let Some(call) = part.get("functionCall") {
                            let name = call["name"]
                                .as_str()
                                .filter(|name| !name.is_empty())
                                .ok_or(StreamError::Protocol)?
                                .to_owned();
                            let id = call["id"].as_str().unwrap_or_default().to_owned();
                            let args = call
                                .get("args")
                                .cloned()
                                .or_else(|| Some(json!({})))
                                .filter(Value::is_object);
                            calls.push(ToolCall { id, name, args });
                        }
                        parts.push(part.clone());
                    }
                }
            }
        }
        Ok(false)
    })
    .await?;
    if !marker && !finished {
        return Err(StreamError::Protocol);
    }
    Ok(Turn {
        message: json!({"role":"model","parts":parts}),
        calls,
    })
}
