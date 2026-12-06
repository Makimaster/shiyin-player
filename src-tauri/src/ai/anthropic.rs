use std::collections::BTreeMap;

use serde_json::{json, Value};

use super::{sse, ProviderSession, StreamError, ToolCall, Turn};

struct Block {
    value: Value,
    args: String,
    complete: bool,
}

pub(super) async fn turn(
    session: &ProviderSession<'_>,
    mut emit: impl FnMut(&str),
) -> Result<Turn, StreamError> {
    let path: &[&str] = if session
        .config
        .base_url
        .path()
        .trim_end_matches('/')
        .ends_with("/v1")
    {
        &["messages"]
    } else {
        &["v1", "messages"]
    };
    let endpoint = session.endpoint(path)?;
    let tools = session.tools.iter().map(|spec| json!({"name":spec.name,"description":spec.description,"input_schema":spec.schema})).collect::<Vec<_>>();
    let request = session.client.post(endpoint).header("x-api-key", sse::key(session.key)?)
        .header("anthropic-version", "2023-06-01")
        .json(&json!({"model":session.config.model,"max_tokens":4096,"stream":true,"system":session.prompt,"messages":session.messages,"tools":tools}));
    let mut blocks = BTreeMap::<u64, Block>::new();
    let ended = sse::read(request, |event, frame| {
        let kind = frame["type"].as_str().unwrap_or(event);
        let index = || frame["index"].as_u64().ok_or(StreamError::Protocol);
        match kind {
            "content_block_start" => {
                let value = frame["content_block"].clone();
                if let Some(text) = value["text"].as_str() {
                    emit(text);
                }
                if blocks
                    .insert(
                        index()?,
                        Block {
                            value,
                            args: String::new(),
                            complete: false,
                        },
                    )
                    .is_some()
                {
                    return Err(StreamError::Protocol);
                }
            }
            "content_block_delta" => {
                let block = blocks.get_mut(&index()?).ok_or(StreamError::Protocol)?;
                let delta = &frame["delta"];
                let (field, value) = match delta["type"].as_str() {
                    Some("text_delta") => ("text", delta["text"].as_str()),
                    Some("thinking_delta") => ("thinking", delta["thinking"].as_str()),
                    Some("signature_delta") => ("signature", delta["signature"].as_str()),
                    Some("input_json_delta") => {
                        block.args.push_str(
                            delta["partial_json"]
                                .as_str()
                                .ok_or(StreamError::Protocol)?,
                        );
                        return Ok(false);
                    }
                    _ => return Ok(false),
                };
                if let Some(value) = value {
                    let mut current = block.value[field].as_str().unwrap_or_default().to_owned();
                    current.push_str(value);
                    block.value[field] = json!(current);
                    if field == "text" {
                        emit(value);
                    }
                }
            }
            "content_block_stop" => {
                blocks
                    .get_mut(&index()?)
                    .ok_or(StreamError::Protocol)?
                    .complete = true
            }
            "message_stop" => return Ok(true),
            "error" => return Err(StreamError::Protocol),
            _ => {}
        }
        Ok(false)
    })
    .await?;
    if !ended || blocks.values().any(|block| !block.complete) {
        return Err(StreamError::Protocol);
    }
    let mut calls = Vec::new();
    let mut content = Vec::new();
    for (_, mut block) in blocks {
        if block.value["type"] == "tool_use" {
            let args = if block.args.is_empty() {
                Some(block.value["input"].clone())
            } else {
                serde_json::from_str::<Value>(&block.args).ok()
            }
            .filter(Value::is_object);
            let id = block.value["id"]
                .as_str()
                .filter(|id| !id.is_empty())
                .ok_or(StreamError::Protocol)?
                .to_owned();
            let name = block.value["name"]
                .as_str()
                .filter(|name| !name.is_empty())
                .ok_or(StreamError::Protocol)?
                .to_owned();
            block.value["input"] = args.clone().unwrap_or_else(|| json!({}));
            calls.push(ToolCall { id, name, args });
        }
        content.push(block.value);
    }
    Ok(Turn {
        message: json!({"role":"assistant","content":content}),
        calls,
    })
}
