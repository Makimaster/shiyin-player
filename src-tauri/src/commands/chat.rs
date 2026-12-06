use std::{
    collections::{hash_map::Entry, HashMap},
    sync::{Arc, Mutex},
};

use tauri::{ipc::Channel, State};
use tokio_util::sync::CancellationToken;

use crate::{
    ai::{run_chat_stream, AgentEvent, ChatEngine, SendChatParams},
    error::AppError,
    state::AppState,
};

pub(crate) type ActiveChats = Arc<Mutex<HashMap<String, CancellationToken>>>;

struct ActiveChat {
    chats: ActiveChats,
    id: String,
    token: CancellationToken,
}

impl ActiveChat {
    fn register(chats: ActiveChats, id: String) -> Result<Self, AppError> {
        let token = CancellationToken::new();
        {
            let mut entries = chats.lock().map_err(|_| registry_error())?;
            match entries.entry(id.clone()) {
                Entry::Vacant(entry) => {
                    entry.insert(token.clone());
                }
                Entry::Occupied(_) => {
                    return Err(AppError::InvalidInput("request ID already active".into()))
                }
            }
        }
        Ok(Self { chats, id, token })
    }
}

impl Drop for ActiveChat {
    fn drop(&mut self) {
        if let Ok(mut entries) = self.chats.lock() {
            entries.remove(&self.id);
        }
    }
}

#[tauri::command]
pub(crate) async fn send_chat(
    state: State<'_, AppState>,
    params: SendChatParams,
    on_event: Channel<AgentEvent>,
) -> Result<String, AppError> {
    if params.message.trim().is_empty() {
        return Err(AppError::InvalidInput(
            "chat message must not be empty".into(),
        ));
    }
    let id = params
        .request_id
        .clone()
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    if id.trim().is_empty() || id.len() > 128 {
        return Err(AppError::InvalidInput("invalid request ID".into()));
    }
    let config = state.config.clone();
    let candidate = id.clone();
    crate::library::blocking(move || config.validate_request_id(&candidate)).await?;
    let chat = ActiveChat::register(state.active_chats.clone(), id.clone())?;
    let engine = ChatEngine {
        config: state.config.clone(),
        client: state.http_client.clone(),
        db: state.db.clone(),
        cloud: state.cloud_tools.clone(),
    };
    tauri::async_runtime::spawn(async move {
        let cancel = chat.token.clone();
        run_chat_stream(&engine, chat.id.clone(), params, cancel.clone(), |event| {
            if on_event.send(event).is_err() {
                cancel.cancel();
            }
        })
        .await;
        drop(chat);
    });
    Ok(id)
}

#[tauri::command]
pub(crate) fn cancel_chat(
    state: State<'_, AppState>,
    request_id: String,
) -> Result<bool, AppError> {
    let chats = state.active_chats.lock().map_err(|_| registry_error())?;
    Ok(chats.get(&request_id).is_some_and(|token| {
        token.cancel();
        true
    }))
}

fn registry_error() -> AppError {
    AppError::Internal("chat registry unavailable".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_id_is_released_on_drop_and_cannot_be_overwritten() {
        let chats = ActiveChats::default();
        let chat = ActiveChat::register(chats.clone(), "chat-id".into()).unwrap();
        assert!(ActiveChat::register(chats.clone(), "chat-id".into()).is_err());
        chats.lock().unwrap()["chat-id"].cancel();
        assert!(chat.token.is_cancelled());
        drop(chat);
        assert!(chats.lock().unwrap().is_empty());
        assert!(ActiveChat::register(chats, "chat-id".into()).is_ok());
    }
}
