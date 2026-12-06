use eventsource_stream::Eventsource;
use futures_util::{stream, StreamExt};
use serde_json::Value;

use super::StreamError;

pub(super) async fn read(
    request: reqwest::RequestBuilder,
    mut event: impl FnMut(&str, Value) -> Result<bool, StreamError>,
) -> Result<bool, StreamError> {
    let response = request.send().await.map_err(|_| StreamError::Transport)?;
    if !response.status().is_success() {
        return Err(StreamError::Http(response.status().as_u16()));
    }
    // The parser dispatches only at a blank line. Finish an unterminated final frame at EOF.
    let mut frames = response
        .bytes_stream()
        .chain(stream::iter([Ok("\n\n".into())]))
        .eventsource();
    while let Some(frame) = frames.next().await {
        let frame = frame.map_err(|_| StreamError::Protocol)?;
        let data = frame.data.trim();
        if data.is_empty() {
            continue;
        }
        if data == "[DONE]" {
            return Ok(true);
        }
        if frame.event == "error" {
            return Err(StreamError::Protocol);
        }
        let data: Value = serde_json::from_str(data).map_err(|_| StreamError::Protocol)?;
        if data.get("error").is_some_and(|error| !error.is_null()) {
            return Err(StreamError::Protocol);
        }
        if event(&frame.event, data)? {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) fn key(value: &str) -> Result<reqwest::header::HeaderValue, StreamError> {
    let mut header =
        reqwest::header::HeaderValue::from_str(value).map_err(|_| StreamError::Protocol)?;
    header.set_sensitive(true);
    Ok(header)
}
