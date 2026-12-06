use std::collections::BTreeMap;

use serde_json::{json, Value};

use super::{sse, ProviderSession, StreamError, ToolCall, Turn};

#[derive(Default)]
struct Call {
    id: String,
    name: String,
    args: String,
}

pub(super) async fn turn(
    session: &ProviderSession<'_>,
    mut emit: impl FnMut(&str),
) -> Result<Turn, StreamError> {
    let endpoint = session.endpoint(&["chat", "completions"])?;
    let messages = std::iter::once(json!({"role":"system","content":session.prompt}))
        .chain(session.messages.iter().cloned())
        .collect::<Vec<_>>();
    let tools = session.tools.iter().map(|spec| json!({"type":"function","function":{"name":spec.name,"description":spec.description,"parameters":spec.schema}})).collect::<Vec<_>>();
    let request = session
        .client
        .post(endpoint)
        .header(
            "authorization",
            sse::key(&format!("Bearer {}", session.key))?,
        )
        .json(
            &json!({"model":session.config.model,"stream":true,"messages":messages,"tools":tools}),
        );
    let mut calls = BTreeMap::<u64, Call>::new();
    let mut content = String::new();
    let mut finished = false;
    let marker = sse::read(request, |_, frame| {
        if let Some(choices) = frame["choices"].as_array() {
            for choice in choices
                .iter()
                .filter(|choice| choice["index"].as_u64().unwrap_or(0) == 0)
            {
                let delta = &choice["delta"];
                if let Some(text) = delta["content"].as_str() {
                    emit(text);
                    content.push_str(text);
                }
                if let Some(parts) = delta["tool_calls"].as_array() {
                    for part in parts {
                        let index = part["index"].as_u64().ok_or(StreamError::Protocol)?;
                        let call = calls.entry(index).or_default();
                        call.id.push_str(part["id"].as_str().unwrap_or_default());
                        call.name
                            .push_str(part["function"]["name"].as_str().unwrap_or_default());
                        call.args
                            .push_str(part["function"]["arguments"].as_str().unwrap_or_default());
                    }
                }
                finished |= choice["finish_reason"].is_string();
            }
        }
        Ok(false)
    })
    .await?;
    if !marker && !finished {
        return Err(StreamError::Protocol);
    }
    let mut wire_calls = Vec::new();
    let mut parsed = Vec::new();
    for (_, call) in calls {
        if call.id.is_empty() || call.name.is_empty() {
            return Err(StreamError::Protocol);
        }
        let args = serde_json::from_str::<Value>(&call.args)
            .ok()
            .filter(Value::is_object);
        wire_calls.push(json!({"id":call.id,"type":"function","function":{"name":call.name,"arguments":call.args}}));
        parsed.push(ToolCall {
            id: call.id,
            name: call.name,
            args,
        });
    }
    let message = json!({"role":"assistant","content": if content.is_empty() { Value::Null } else { json!(content) },"tool_calls":wire_calls});
    Ok(Turn {
        message,
        calls: parsed,
    })
}
