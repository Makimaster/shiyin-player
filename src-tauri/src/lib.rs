use serde::{Deserialize, Serialize};
use std::process::{Child, Command};
use std::sync::{
    atomic::{AtomicU16, Ordering},
    Mutex,
};
use std::thread;
use std::time::Duration;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager,
};

/// 管理 Python FastAPI 后端进程的生命周期
struct PythonBackend(Mutex<Option<Child>>);

impl Drop for PythonBackend {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.0.lock() {
            if let Some(ref mut child) = *guard {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

#[cfg(debug_assertions)]
/// 查找项目根目录（含 python_backend/ 的那一级），仅用于开发模式
fn find_project_root() -> std::path::PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));

    if cwd.join("python_backend").exists() {
        return cwd;
    }
    if let Some(parent) = cwd.parent() {
        if parent.join("python_backend").exists() {
            return parent.to_path_buf();
        }
    }
    cwd
}

#[cfg(debug_assertions)]
/// 获取 Python 可执行文件路径，优先使用项目 .venv（仅开发模式）
fn get_python_command(project_root: &std::path::Path) -> String {
    #[cfg(target_os = "windows")]
    let venv_python = project_root.join(".venv").join("Scripts").join("python.exe");
    #[cfg(not(target_os = "windows"))]
    let venv_python = project_root.join(".venv").join("bin").join("python");

    if venv_python.exists() {
        venv_python.to_string_lossy().into_owned()
    } else {
        #[cfg(target_os = "windows")]
        return "python".to_string();
        #[cfg(not(target_os = "windows"))]
        return "python3".to_string();
    }
}

/// 获取打包后的 sidecar 二进制路径
#[cfg(not(debug_assertions))]
fn get_sidecar_path(app: &tauri::AppHandle) -> Option<std::path::PathBuf> {
    let resource_dir = app.path().resource_dir().ok()?;
    #[cfg(target_os = "windows")]
    let sidecar = resource_dir.join("shiyin_backend").join("shiyin_backend.exe");
    #[cfg(not(target_os = "windows"))]
    let sidecar = resource_dir.join("shiyin_backend").join("shiyin_backend");
    if sidecar.exists() {
        Some(sidecar)
    } else {
        None
    }
}

#[derive(Deserialize)]
struct RuntimeInfo {
    port: u16,
    pid: u32,
    token: String,
}

/// 后端实际端口的全局共享（0 = 未就绪）
static BACKEND_PORT: AtomicU16 = AtomicU16::new(0);
static BACKEND_STATUS: std::sync::OnceLock<Mutex<BackendStatus>> = std::sync::OnceLock::new();

fn backend_status() -> &'static Mutex<BackendStatus> {
    BACKEND_STATUS.get_or_init(|| Mutex::new(BackendStatus {
        phase: "starting".into(), port: None, error: None,
    }))
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct BackendStatus {
    phase: String,
    port: Option<u16>,
    error: Option<String>,
}

fn emit_backend_status(app: &tauri::AppHandle, phase: &str, port: Option<u16>, error: Option<String>) {
    if let Ok(mut status) = backend_status().lock() {
        status.phase = phase.into();
        status.port = port;
        status.error = error.clone();
    }
    let _ = app.emit(
        "backend://status",
        BackendStatus {
            phase: phase.into(),
            port,
            error,
        },
    );
}

#[tauri::command]
fn get_backend_status() -> BackendStatus {
    backend_status().lock().map(|status| status.clone()).unwrap_or(BackendStatus {
        phase: "failed".into(), port: None, error: Some("状态不可用".into()),
    })
}

#[tauri::command]
fn get_backend_port() -> u16 {
    BACKEND_PORT.load(Ordering::SeqCst)
}

#[tauri::command]
fn restart_backend(app: tauri::AppHandle) -> Result<(), String> {
    let token = uuid::Uuid::new_v4().to_string();
    std::env::set_var("SHIYIN_HANDSHAKE_TOKEN", &token);
    BACKEND_PORT.store(0, Ordering::SeqCst);
    cleanup_stale_backend();

    let parent_pid = std::process::id();
    let backend_state = app.state::<PythonBackend>();
    {
        let mut guard = backend_state.0.lock().map_err(|_| "后端进程锁已损坏".to_string())?;
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        *guard = Some(spawn_backend(&app, &token, parent_pid)?);
    }

    emit_backend_status(&app, "starting", None, None);
    let app_handle = app.clone();
    thread::spawn(move || match wait_for_handshake(&token) {
        Ok(port) => {
            BACKEND_PORT.store(port, Ordering::SeqCst);
            emit_backend_status(&app_handle, "ready", Some(port), None);
        }
        Err(error) => emit_backend_status(&app_handle, "failed", None, Some(error)),
    });

    Ok(())
}

fn runtime_file() -> Option<std::path::PathBuf> {
    dirs::home_dir().map(|home| home.join(".shiyin").join("runtime.json"))
}

fn parse_valid_runtime(text: &str, expected_token: &str) -> Option<RuntimeInfo> {
    let info: RuntimeInfo = serde_json::from_str(text).ok()?;
    if info.token == expected_token {
        Some(info)
    } else {
        None
    }
}

fn read_valid_runtime(expected_token: &str) -> Option<RuntimeInfo> {
    let path = runtime_file()?;
    let text = std::fs::read_to_string(path).ok()?;
    parse_valid_runtime(&text, expected_token)
}

fn clear_runtime_file() {
    if let Some(path) = runtime_file() {
        let _ = std::fs::remove_file(path);
    }
}

fn pid_matches_shiyin_backend(pid: u32) -> bool {
    #[cfg(target_os = "windows")]
    {
        let script = format!(
            "(Get-CimInstance Win32_Process -Filter \"ProcessId = {}\").CommandLine",
            pid
        );
        return Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .ok()
            .map(|output| String::from_utf8_lossy(&output.stdout).to_lowercase())
            .map(|cmd| cmd.contains("shiyin_backend") || cmd.contains("python_backend") || cmd.contains("main.py"))
            .unwrap_or(false);
    }
    #[cfg(not(target_os = "windows"))]
    {
        return Command::new("ps")
            .args(["-p", &pid.to_string(), "-o", "command="])
            .output()
            .ok()
            .map(|output| String::from_utf8_lossy(&output.stdout).to_lowercase())
            .map(|cmd| cmd.contains("shiyin_backend") || cmd.contains("python_backend") || cmd.contains("main.py"))
            .unwrap_or(false);
    }
}

/// 终结指定 PID 的进程（清理上一轮残留后端）
fn kill_pid(pid: u32) {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("taskkill")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .output();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = Command::new("kill").args(["-9", &pid.to_string()]).output();
    }
}

/// 启动前清理上一轮可能残留的后端，再删除握手文件。
fn cleanup_stale_backend() {
    if let Some(path) = runtime_file() {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(info) = serde_json::from_str::<RuntimeInfo>(&text) {
                if pid_matches_shiyin_backend(info.pid) {
                    kill_pid(info.pid);
                }
            }
        }
    }
    clear_runtime_file();
}

/// 检查 Python 后端是否已经就绪
fn is_backend_ready_on_port(port: u16) -> bool {
    reqwest::blocking::get(format!("http://127.0.0.1:{}/api/health", port))
        .map(|res| res.status() == 200)
        .unwrap_or(false)
}

/// 启动 Python 后端进程（dev=源码，prod=sidecar 二进制）
fn spawn_backend(app: &tauri::AppHandle, token: &str, parent_pid: u32) -> Result<Child, String> {
    #[allow(unused_mut)]
    let mut common_env = vec![
        ("SHIYIN_HANDSHAKE_TOKEN".to_string(), token.to_string()),
        ("SHIYIN_PARENT_PID".to_string(), parent_pid.to_string()),
        ("SHIYIN_PORT".to_string(), "dynamic".to_string()),
    ];

    #[cfg(debug_assertions)]
    {
        common_env.retain(|(key, _)| key != "SHIYIN_PORT");
        common_env.push(("SHIYIN_PORT".to_string(), "57400".to_string()));
    }

    #[cfg(not(debug_assertions))]
    {
        if let Some(sidecar_path) = get_sidecar_path(app) {
            return Command::new(&sidecar_path)
                .envs(common_env.iter().cloned())
                .spawn()
                .map_err(|err| format!("无法启动 shiyin_backend sidecar: {}", err));
        }
        return Err("未找到打包的 shiyin_backend sidecar".to_string());
    }

    #[cfg(debug_assertions)]
    {
        let project_root = find_project_root();
        let backend_dir = project_root.join("python_backend");
        let python_cmd = get_python_command(&backend_dir);
        Command::new(&python_cmd)
            .current_dir(&backend_dir)
            .args(["main.py"])
            .envs(common_env.iter().cloned())
            .spawn()
            .map_err(|err| format!("无法启动 Python 后端: {}", err))
    }
}

/// 等待握手文件出现且 token 匹配，返回端口；超时返回 Err
fn wait_for_handshake(expected_token: &str) -> Result<u16, String> {
    let mut interval_ms: u64 = 50;
    let max_interval_ms: u64 = 800;
    let timeout_ms: u64 = 20_000;
    let start = std::time::Instant::now();

    loop {
        if start.elapsed().as_millis() > timeout_ms as u128 {
            return Err(format!("后端启动超时 ({:.0}s)", timeout_ms as f64 / 1000.0));
        }
        if let Some(info) = read_valid_runtime(expected_token) {
            if is_backend_ready_on_port(info.port) {
                return Ok(info.port);
            }
        }
        thread::sleep(Duration::from_millis(interval_ms));
        interval_ms = (interval_ms * 2).min(max_interval_ms);
    }
}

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
    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init());

    if updater_is_configured() {
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }

    builder
        .invoke_handler(tauri::generate_handler![get_backend_port, get_backend_status, restart_backend])
        .setup(|app| {
            // ── 准备握手：生成 token，清理上一轮残留 ──────
            let token = uuid::Uuid::new_v4().to_string();
            std::env::set_var("SHIYIN_HANDSHAKE_TOKEN", &token);
            cleanup_stale_backend();

            // ── 启动 Python 后端（动态端口）──────────────
            let parent_pid = std::process::id();
            let spawn_result = spawn_backend(app.handle(), &token, parent_pid);
            let spawn_error = spawn_result.as_ref().err().cloned();
            app.manage(PythonBackend(Mutex::new(spawn_result.ok())));

            // ── 立即显示窗口（不阻塞）────────────────────
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.show();
                let _ = win.set_focus();
            }

            // ── 后台线程：握手轮询 + emit 状态 ───────────
            let app_handle = app.handle().clone();
            let token_clone = token.clone();
            thread::spawn(move || {
                emit_backend_status(&app_handle, "starting", None, None);

                if let Some(error) = spawn_error {
                    emit_backend_status(&app_handle, "failed", None, Some(error));
                    return;
                }

                match wait_for_handshake(&token_clone) {
                    Ok(port) => {
                        BACKEND_PORT.store(port, Ordering::SeqCst);
                        emit_backend_status(&app_handle, "ready", Some(port), None);
                    }
                    Err(error) => {
                        emit_backend_status(&app_handle, "failed", None, Some(error));
                    }
                }
            });

            // ── 系统托盘 ─────────────────────────────────
            let show_item = MenuItem::with_id(app, "show", "显示窗口", true, None::<&str>)?;
            let hide_item = MenuItem::with_id(app, "hide", "隐藏窗口", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;

            let menu = Menu::with_items(app, &[&show_item, &hide_item, &quit_item])?;

            let _tray = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("拾音 Shiyin Player")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "hide" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.hide();
                        }
                    }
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
                            if window.is_visible().unwrap_or(false) {
                                let _ = window.hide();
                            } else {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                    }
                })
                .build(app)?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("拾音播放器启动失败");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_command_prefers_python_backend_venv() {
        let root = std::env::temp_dir().join(format!("shiyin-test-{}", uuid::Uuid::new_v4()));
        #[cfg(target_os = "windows")]
        let python = root
            .join("python_backend")
            .join(".venv")
            .join("Scripts")
            .join("python.exe");
        #[cfg(not(target_os = "windows"))]
        let python = root
            .join("python_backend")
            .join(".venv")
            .join("bin")
            .join("python");
        std::fs::create_dir_all(python.parent().expect("python parent")).expect("create test venv dir");
        std::fs::write(&python, "").expect("create test python exe");

        let command = get_python_command(&root.join("python_backend"));

        assert_eq!(command, python.to_string_lossy());
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn parses_runtime_when_token_matches() {
        let json = r#"{"port":54321,"pid":123,"token":"tok","version":"1.1.0"}"#;

        let info = parse_valid_runtime(json, "tok").expect("runtime should parse");

        assert_eq!(info.port, 54321);
        assert_eq!(info.pid, 123);
        assert_eq!(info.token, "tok");
    }

    #[test]
    fn rejects_runtime_when_token_mismatches() {
        let json = r#"{"port":54321,"pid":123,"token":"other","version":"1.1.0"}"#;

        assert!(parse_valid_runtime(json, "tok").is_none());
    }

    #[test]
    fn rejects_broken_runtime_json() {
        assert!(parse_valid_runtime("{broken", "tok").is_none());
    }

    #[test]
    fn updater_is_disabled_without_compile_time_release_config() {
        assert!(!updater_values_are_configured(None, None));
        assert!(!updater_values_are_configured(Some("key"), None));
        assert!(!updater_values_are_configured(None, Some("https://example.test/latest.json")));
    }
}
