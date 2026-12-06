use quick_xml::{events::Event, Reader};
use serde::Serialize;

use crate::error::AppError;

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DanmakuItem {
    pub time: f64,
    #[serde(rename = "type")]
    pub kind: u8,
    pub size: &'static str,
    pub color: String,
    pub text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DanmakuResult {
    pub cid: u64,
    pub total: usize,
    pub items: Vec<DanmakuItem>,
}

pub fn parse(xml: &str) -> Result<Vec<DanmakuItem>, AppError> {
    let mut reader = Reader::from_str(xml);
    let mut items = Vec::new();
    let mut item = None;
    let mut depth = 0_usize;
    let mut entry_depth = None;
    loop {
        match reader.read_event().map_err(|_| malformed())? {
            Event::Start(tag) => {
                depth += 1;
                if entry_depth.is_some() {
                    item = None;
                } else if tag.name().as_ref() == b"d" {
                    entry_depth = Some(depth);
                    item = tag
                        .try_get_attribute("p")
                        .ok()
                        .flatten()
                        .and_then(|a| a.unescape_value().ok().and_then(|v| fields(&v)));
                }
            }
            Event::Text(text) => {
                if let Some(entry) = &mut item {
                    match text.unescape() {
                        Ok(text) => entry.text.push_str(&text),
                        Err(_) => item = None,
                    }
                }
            }
            Event::CData(text) => {
                if let Some(entry) = &mut item {
                    match std::str::from_utf8(text.as_ref()) {
                        Ok(text) => entry.text.push_str(text),
                        Err(_) => item = None,
                    }
                }
            }
            Event::Empty(_) if entry_depth.is_some() => item = None,
            Event::End(_) => {
                if entry_depth == Some(depth) {
                    if let Some(mut entry) = item.take() {
                        entry.text = entry.text.trim().to_owned();
                        if !entry.text.is_empty() {
                            items.push(entry);
                        }
                    }
                    entry_depth = None;
                }
                depth = depth.checked_sub(1).ok_or_else(malformed)?;
            }
            Event::DocType(_) => return Err(malformed()),
            Event::Eof if depth == 0 => break,
            Event::Eof => return Err(malformed()),
            _ => {}
        }
    }
    items.sort_by(|a, b| a.time.total_cmp(&b.time));
    Ok(items)
}

fn fields(value: &str) -> Option<DanmakuItem> {
    let mut parts = value.split(',');
    let time: f64 = parts.next()?.parse().ok()?;
    let kind: u8 = parts.next()?.parse().ok()?;
    let size: u16 = parts.next()?.parse().ok()?;
    let color: u32 = parts.next()?.parse().ok()?;
    if !time.is_finite() || time < 0.0 || color > 0xff_ffff || size == 0 || kind == 0 {
        return None;
    }
    let size = match size {
        0..=18 => "small",
        36.. => "large",
        _ => "normal",
    };
    Some(DanmakuItem {
        time,
        kind,
        size,
        color: format!("#{color:06x}"),
        text: String::new(),
    })
}

fn malformed() -> AppError {
    AppError::Internal("B站弹幕 XML 格式异常".into())
}
