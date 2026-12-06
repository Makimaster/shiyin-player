use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::Deserialize;

use super::write_json;
use crate::error::AppError;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SecretKey {
    AnthropicApiKey,
    OpenAiApiKey,
    GeminiApiKey,
    BiliSessdata,
    DeepseekApiKey,
    QwenApiKey,
    KimiApiKey,
    ZhipuApiKey,
    MinimaxApiKey,
    VolcengineApiKey,
    SiliconflowApiKey,
    CustomApiKey,
}

impl SecretKey {
    fn account(self) -> &'static str {
        match self {
            Self::AnthropicApiKey => "anthropic-api-key",
            Self::OpenAiApiKey => "openai-api-key",
            Self::GeminiApiKey => "gemini-api-key",
            Self::BiliSessdata => "bili-sessdata",
            Self::DeepseekApiKey => "ai-provider-deepseek-api-key",
            Self::QwenApiKey => "ai-provider-qwen-api-key",
            Self::KimiApiKey => "ai-provider-kimi-api-key",
            Self::ZhipuApiKey => "ai-provider-zhipu-api-key",
            Self::MinimaxApiKey => "ai-provider-minimax-api-key",
            Self::VolcengineApiKey => "ai-provider-volcengine-api-key",
            Self::SiliconflowApiKey => "ai-provider-siliconflow-api-key",
            Self::CustomApiKey => "ai-provider-custom-api-key",
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(tag = "action", content = "value", rename_all = "camelCase")]
pub enum SecretUpdate {
    #[default]
    Keep,
    Set(String),
    Clear,
}

pub trait SecretStore: Send + Sync {
    fn get(&self, key: SecretKey) -> Result<Option<String>, AppError>;
    fn set(&self, key: SecretKey, value: &str) -> Result<(), AppError>;
    fn delete(&self, key: SecretKey) -> Result<(), AppError>;
    fn backend_name(&self) -> &'static str;
}

type Secrets = BTreeMap<SecretKey, String>;

#[derive(Default)]
pub struct MemorySecretStore(Mutex<Secrets>);

impl SecretStore for MemorySecretStore {
    fn get(&self, key: SecretKey) -> Result<Option<String>, AppError> {
        Ok(self
            .0
            .lock()
            .map_err(|_| storage_error())?
            .get(&key)
            .cloned())
    }
    fn set(&self, key: SecretKey, value: &str) -> Result<(), AppError> {
        self.0
            .lock()
            .map_err(|_| storage_error())?
            .insert(key, value.to_owned());
        Ok(())
    }
    fn delete(&self, key: SecretKey) -> Result<(), AppError> {
        self.0.lock().map_err(|_| storage_error())?.remove(&key);
        Ok(())
    }
    fn backend_name(&self) -> &'static str {
        "memory"
    }
}

pub struct KeyringSecretStore {
    path: PathBuf,
    backend: Mutex<Backend>,
}

enum Backend {
    Undetected,
    Native,
    File,
}

impl KeyringSecretStore {
    pub fn new(path: PathBuf) -> Result<Self, AppError> {
        let backend = match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_file() => {
                restrict_permissions(&path)?;
                Backend::File
            }
            Ok(_) => return Err(storage_error()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Backend::Undetected,
            Err(_) => return Err(storage_error()),
        };
        if matches!(backend, Backend::File) {
            tracing::warn!("using file-based credential storage");
        }
        Ok(Self {
            path,
            backend: Mutex::new(backend),
        })
    }

    fn access<T>(
        &self,
        key: SecretKey,
        native: impl FnOnce(keyring::Entry) -> keyring::Result<T>,
        file: impl FnOnce(&Path) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let mut backend = self.backend.lock().map_err(|_| storage_error())?;
        if !matches!(*backend, Backend::File) {
            match keyring::Entry::new("com.shiyin.player", key.account()).and_then(native) {
                Ok(value) => {
                    *backend = Backend::Native;
                    return Ok(value);
                }
                Err(error) if matches!(*backend, Backend::Undetected) && unavailable(&error) => {
                    if !self.path.exists() {
                        write_json(&self.path, &Secrets::new(), true)
                            .map_err(|_| storage_error())?;
                    }
                    *backend = Backend::File;
                    tracing::warn!("system credential service unavailable, using file-based credential storage");
                }
                Err(_) => return Err(storage_error()),
            }
        }
        file(&self.path)
    }
}

impl SecretStore for KeyringSecretStore {
    fn get(&self, key: SecretKey) -> Result<Option<String>, AppError> {
        self.access(
            key,
            |entry| match entry.get_password() {
                Ok(value) => Ok(Some(value)),
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(error) => Err(error),
            },
            |path| Ok(read_file(path)?.remove(&key)),
        )
    }
    fn set(&self, key: SecretKey, value: &str) -> Result<(), AppError> {
        self.access(
            key,
            |entry| entry.set_password(value),
            |path| {
                let mut secrets = read_file(path)?;
                secrets.insert(key, value.into());
                write_json(path, &secrets, true).map_err(|_| storage_error())
            },
        )
    }
    fn delete(&self, key: SecretKey) -> Result<(), AppError> {
        self.access(
            key,
            |entry| match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(error) => Err(error),
            },
            |path| {
                let mut secrets = read_file(path)?;
                if secrets.remove(&key).is_some() {
                    write_json(path, &secrets, true).map_err(|_| storage_error())?;
                }
                Ok(())
            },
        )
    }
    fn backend_name(&self) -> &'static str {
        if self
            .backend
            .lock()
            .is_ok_and(|backend| matches!(*backend, Backend::File))
        {
            "file"
        } else {
            "keyring"
        }
    }
}

fn unavailable(error: &keyring::Error) -> bool {
    // A locked keychain remains authoritative. Linux commonly has no session bus in headless environments.
    if !cfg!(target_os = "linux") {
        return false;
    }
    let keyring::Error::PlatformFailure(cause) = error else {
        return false;
    };
    let reason = cause.to_string().to_ascii_lowercase();
    [
        "serviceunknown",
        "namehasnoowner",
        "no such file or directory",
        "unable to autolaunch",
        "failed to connect",
        "failed to open connection",
        "connection refused",
        "unable to connect",
        "not provided by any .service",
    ]
    .iter()
    .any(|pattern| reason.contains(pattern))
}

fn read_file(path: &Path) -> Result<Secrets, AppError> {
    restrict_permissions(path)?;
    let file = std::fs::File::open(path).map_err(|_| storage_error())?;
    serde_json::from_reader(file).map_err(|_| storage_error())
}

fn restrict_permissions(path: &Path) -> Result<(), AppError> {
    if !std::fs::symlink_metadata(path)
        .map_err(|_| storage_error())?
        .is_file()
    {
        return Err(storage_error());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
            .map_err(|_| storage_error())?;
    }
    Ok(())
}

fn storage_error() -> AppError {
    AppError::Internal("credential storage operation failed".into())
}

pub fn mask_secret(raw: &str) -> String {
    let chars: Vec<_> = raw.chars().collect();
    match chars.len() {
        0 => String::new(),
        1..=7 => "***".into(),
        len => chars[..3]
            .iter()
            .copied()
            .chain("***".chars())
            .chain(chars[len - 4..].iter().copied())
            .collect(),
    }
}
