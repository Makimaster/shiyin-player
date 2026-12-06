pub mod ai;
pub mod bili;
mod commands;
pub mod config;
pub mod db;
pub mod download;
pub mod error;
pub mod library;
mod logging;
pub mod media_server;
mod state;

use commands::{
    bili::{bili_danmaku, bili_info, bili_search},
    chat::{cancel_chat, send_chat},
    config::{fetch_provider_models, get_settings, save_settings},
    download::{cancel_download, enqueue_downloads, list_downloads, retry_download},
    library::{
        delete_track_to_trash, import_tracks, list_tracks, remove_track_from_library,
        restore_hidden_tracks, scan_library, search_local,
    },
    system::{get_app_info, get_media_server_info, health_check},
};
use error::AppError;
use state::AppState;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, RunEvent,
};

/// 只有发布构建注入了真实签名配置时才注册 updater 插件。
/// 普通开发/本地构建不携带 updater 端点，也不会向插件提供伪造发布信息。
fn updater_is_configured() -> bool {
    updater_values_are_configured(
        option_env!("TAURI_UPDATER_PUBLIC_KEY"),
        option_env!("TAURI_UPDATER_ENDPOINT"),
    )
}

fn updater_values_are_configured(public_key: Option<&str>, endpoint: Option<&str>) -> bool {
    let public_key = public_key.unwrap_or("").trim();
    let endpoint = endpoint.unwrap_or("").trim();
    !public_key.is_empty() && !endpoint.is_empty()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default().plugin(tauri_plugin_dialog::init());
    if updater_is_configured() {
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }

    builder
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            health_check,
            get_media_server_info,
            scan_library,
            list_tracks,
            search_local,
            import_tracks,
            remove_track_from_library,
            delete_track_to_trash,
            restore_hidden_tracks,
            get_settings,
            save_settings,
            fetch_provider_models,
            send_chat,
            cancel_chat,
            bili_search,
            bili_info,
            bili_danmaku,
            enqueue_downloads,
            list_downloads,
            retry_download,
            cancel_download
        ])
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                fit_main_window(&window)?;
            }
            let (log_dir, log_guard) = logging::init(app.handle())?;
            let state = AppState::new(app.handle(), log_dir, log_guard)?;
            tracing::info!(version = %state.app_version, "Shiyin Player started");
            app.manage(state);
            app.state::<AppState>().request_initial_scan();

            let show = MenuItem::with_id(app, "show", "显示窗口", true, None::<&str>)?;
            let hide = MenuItem::with_id(app, "hide", "隐藏窗口", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &hide, &quit])?;
            let icon = app
                .default_window_icon()
                .cloned()
                .ok_or_else(|| AppError::Internal("default window icon is missing".into()))?;

            if let Some(window) = app.get_webview_window("main") {
                if let Err(error) = window.set_icon(icon.clone()) {
                    tracing::warn!(%error, "could not set main window icon");
                }
            }

            TrayIconBuilder::new()
                .icon(icon)
                .menu(&menu)
                .show_menu_on_left_click(false)
                .tooltip("拾音 Shiyin Player")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => set_main_window_visible(app, true),
                    "hide" => set_main_window_visible(app, false),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            set_main_window_visible(app, !window.is_visible().unwrap_or(false));
                        }
                    }
                })
                .build(app)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("拾音播放器启动失败")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                if let Some(state) = app.try_state::<AppState>() {
                    state.shutdown();
                }
            }
        });
}

fn fit_main_window(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    let Some(monitor) = window.current_monitor()? else {
        return Ok(());
    };
    let area = monitor.work_area();
    let size = window.inner_size()?;
    let width = size.width.min(area.size.width);
    let height = size.height.min(area.size.height);
    if width != size.width || height != size.height {
        window.set_size(tauri::PhysicalSize::new(width, height))?;
        window.set_position(tauri::PhysicalPosition::new(
            area.position.x + ((area.size.width - width) / 2) as i32,
            area.position.y + ((area.size.height - height) / 2) as i32,
        ))?;
    }
    Ok(())
}

fn set_main_window_visible(app: &tauri::AppHandle, visible: bool) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let result = if visible {
        window.show().and_then(|()| window.set_focus())
    } else {
        window.hide()
    };
    if let Err(error) = result {
        tracing::warn!(%error, visible, "could not change main window visibility");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updater_requires_nonblank_key_and_endpoint() {
        let endpoint = Some("https://example.test/latest.json");
        assert!(!updater_values_are_configured(None, None));
        assert!(!updater_values_are_configured(Some("key"), None));
        assert!(!updater_values_are_configured(None, endpoint));
        assert!(!updater_values_are_configured(Some(" \t"), endpoint));
        assert!(!updater_values_are_configured(Some("key"), Some(" ")));
        assert!(updater_values_are_configured(Some(" key "), endpoint));
    }
}
