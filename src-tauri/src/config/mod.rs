mod providers;
pub mod secrets;

use std::{
    collections::BTreeMap,
    env, fs, io,
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
};

use serde::{Deserialize, Serialize};
use url::Url;

use crate::error::AppError;
use providers::ProviderPreset;
pub use providers::{AiProtocol, AiProvider};
use secrets::{mask_secret, SecretKey, SecretStore, SecretUpdate};

fn secret_keys() -> impl Iterator<Item = SecretKey> {
    AiProvider::ALL
        .into_iter()
        .map(AiProvider::key)
        .chain([SecretKey::BiliSessdata])
}

fn credential_in_setting(field: &str, secret: &str) -> bool {
    field == secret || (secret.chars().count() >= 8 && field.contains(secret))
}

fn explicit_executable(path: &Path) -> bool {
    if cfg!(windows) && path.is_file() {
        return true;
    }
    is_executable(path)
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct AppSettings {
    ai_provider: AiProvider,
    providers: BTreeMap<AiProvider, ProviderSettings>,
    #[serde(flatten)]
    preferences: Preferences,
    #[serde(flatten, skip_serializing)]
    legacy: LegacyModels,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct ProviderSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    base_url: Option<String>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct LegacyModels {
    anthropic_model: Option<String>,
    anthropic_base_url: Option<String>,
    openai_model: Option<String>,
    openai_base_url: Option<String>,
    gemini_model: Option<String>,
    gemini_base_url: Option<String>,
}

impl LegacyModels {
    fn into_updates(self) -> [(AiProvider, Option<String>, Option<String>); 3] {
        [
            (
                AiProvider::Anthropic,
                self.anthropic_model,
                self.anthropic_base_url,
            ),
            (AiProvider::Openai, self.openai_model, self.openai_base_url),
            (AiProvider::Gemini, self.gemini_model, self.gemini_base_url),
        ]
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct Preferences {
    music_dir: String,
    download_dir: String,
    ffmpeg_bin: String,
    download_concurrency: u8,
    danmaku_enabled: bool,
    low_power_mode: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            music_dir: String::new(),
            download_dir: String::new(),
            ffmpeg_bin: "ffmpeg".into(),
            download_concurrency: 3,
            danmaku_enabled: true,
            low_power_mode: false,
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SaveSettingsInput {
    pub ai_provider: Option<AiProvider>,
    pub provider: Option<SaveProviderInput>,
    pub anthropic_model: Option<String>,
    pub anthropic_base_url: Option<String>,
    pub openai_model: Option<String>,
    pub openai_base_url: Option<String>,
    pub gemini_model: Option<String>,
    pub gemini_base_url: Option<String>,
    pub music_dir: Option<String>,
    pub download_dir: Option<String>,
    pub ffmpeg_bin: Option<String>,
    pub download_concurrency: Option<u8>,
    pub danmaku_enabled: Option<bool>,
    pub low_power_mode: Option<bool>,
    pub anthropic_api_key: SecretUpdate,
    pub openai_api_key: SecretUpdate,
    pub gemini_api_key: SecretUpdate,
    pub bili_sessdata: SecretUpdate,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveProviderInput {
    pub id: AiProvider,
    pub model: Option<String>,
    pub base_url: Option<String>,
    #[serde(default)]
    pub api_key: SecretUpdate,
}

impl AppSettings {
    fn apply(&mut self, patch: &mut SaveSettingsInput) {
        if let Some(provider) = patch.ai_provider {
            self.ai_provider = provider;
        }
        macro_rules! update {
            ($($field:ident),* $(,)?) => { $(if let Some(value) = patch.$field.take() { self.preferences.$field = value; })* };
        }
        update!(
            music_dir,
            download_dir,
            ffmpeg_bin,
            download_concurrency,
            danmaku_enabled,
            low_power_mode
        );
        self.preferences.download_concurrency = self.preferences.download_concurrency.clamp(1, 8);
        let legacy = LegacyModels {
            anthropic_model: patch.anthropic_model.take(),
            anthropic_base_url: patch.anthropic_base_url.take(),
            openai_model: patch.openai_model.take(),
            openai_base_url: patch.openai_base_url.take(),
            gemini_model: patch.gemini_model.take(),
            gemini_base_url: patch.gemini_base_url.take(),
        };
        for (id, model, base_url) in legacy.into_updates() {
            self.update_provider(id, model, base_url);
        }
        if let Some(provider) = &mut patch.provider {
            self.update_provider(provider.id, provider.model.take(), provider.base_url.take());
        }
    }

    fn update_provider(&mut self, id: AiProvider, model: Option<String>, base_url: Option<String>) {
        if model.is_none() && base_url.is_none() {
            return;
        }
        let provider = self.providers.entry(id).or_default();
        if let Some(model) = model {
            provider.model = Some(model.trim().to_owned());
        }
        if let Some(url) = base_url {
            let url = url.trim();
            provider.base_url =
                (!url.is_empty() && url != id.preset().default_base_url).then(|| url.to_owned());
        }
    }

    fn migrate_legacy(&mut self) {
        for (id, model, base_url) in std::mem::take(&mut self.legacy).into_updates() {
            if !self.providers.contains_key(&id) {
                self.update_provider(id, model, base_url);
            }
        }
    }

    fn model(&self, id: AiProvider) -> &str {
        self.providers
            .get(&id)
            .and_then(|settings| settings.model.as_deref())
            .unwrap_or_else(|| id.preset().default_model)
    }

    fn base_url_override(&self, id: AiProvider) -> Option<&str> {
        self.providers
            .get(&id)
            .and_then(|settings| settings.base_url.as_deref())
            .filter(|url| !url.is_empty())
    }

    fn base_url(&self, id: AiProvider) -> &str {
        self.base_url_override(id)
            .unwrap_or_else(|| id.preset().default_base_url)
    }

    fn validate(&self) -> Result<(), AppError> {
        for id in self.providers.keys().copied() {
            parse_base_url(self.base_url(id))?;
            if self.model(id).trim().is_empty() {
                return Err(AppError::InvalidInput("AI model must not be empty".into()));
            }
        }
        Ok(())
    }

    fn paths_and_models(&mut self) -> impl Iterator<Item = &mut String> {
        self.providers
            .values_mut()
            .flat_map(|settings| {
                settings
                    .model
                    .iter_mut()
                    .chain(settings.base_url.iter_mut())
            })
            .chain(self.preferences.paths())
    }
}

impl Preferences {
    fn paths(&mut self) -> [&mut String; 3] {
        [
            &mut self.music_dir,
            &mut self.download_dir,
            &mut self.ffmpeg_bin,
        ]
    }
}

fn parse_base_url(raw: &str) -> Result<Url, AppError> {
    Url::parse(raw)
        .ok()
        .filter(|url| {
            matches!(url.scheme(), "http" | "https")
                && url.host().is_some()
                && url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none()
        })
        .ok_or_else(|| {
            AppError::InvalidInput(
                "base URL must be HTTP(S) without credentials, query, or fragment".into(),
            )
        })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicSettingsDto {
    ai_provider: AiProvider,
    #[serde(flatten)]
    preferences: Preferences,
    #[serde(flatten)]
    legacy_models: LegacyModels,
    providers: Vec<PublicProvider>,
    anthropic_configured: bool,
    anthropic_key_preview: String,
    openai_configured: bool,
    openai_key_preview: String,
    gemini_configured: bool,
    gemini_key_preview: String,
    bili_cookie_configured: bool,
    bili_cookie_preview: String,
    pub ai_configured: bool,
    pub effective_model: String,
    secret_storage: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PublicProvider {
    id: AiProvider,
    #[serde(flatten)]
    preset: ProviderPreset,
    model: String,
    base_url: Option<String>,
    configured: bool,
    key_preview: String,
}

impl PublicSettingsDto {
    pub fn ai_provider(&self) -> AiProvider {
        self.ai_provider
    }
}

pub struct RuntimeAiConfig {
    pub provider: AiProvider,
    pub protocol: AiProtocol,
    pub model: String,
    pub base_url: Url,
    pub(crate) api_key: Option<String>,
    pub(crate) redaction: Vec<String>,
}

impl std::fmt::Debug for RuntimeAiConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimeAiConfig")
            .field("provider", &self.provider)
            .finish_non_exhaustive()
    }
}

pub type MusicDirChange = Option<PathBuf>;
type StoredSecrets = BTreeMap<SecretKey, String>;

pub struct ConfigService {
    settings: RwLock<AppSettings>,
    settings_path: PathBuf,
    secrets: Arc<dyn SecretStore>,
    default_music_dir: PathBuf,
}

impl ConfigService {
    pub fn load(
        settings_path: PathBuf,
        default_music_dir: PathBuf,
        secrets: Arc<dyn SecretStore>,
    ) -> Result<Self, AppError> {
        let mut settings: AppSettings = match fs::File::open(&settings_path) {
            Ok(file) => serde_json::from_reader(file)
                .map_err(|_| AppError::InvalidInput("settings.json is invalid".into()))?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => AppSettings::default(),
            Err(error) => return Err(error.into()),
        };
        settings.migrate_legacy();
        settings.validate()?;
        settings.preferences.download_concurrency =
            settings.preferences.download_concurrency.clamp(1, 8);
        Ok(Self {
            settings: RwLock::new(settings),
            settings_path,
            secrets,
            default_music_dir,
        })
    }

    pub fn public_dto(&self) -> Result<PublicSettingsDto, AppError> {
        let settings = self.settings.read().map_err(|_| lock_error())?;
        Ok(self.dto(&settings, &self.read_secrets()?))
    }

    pub fn effective_music_dir(&self) -> Result<PathBuf, AppError> {
        Ok(self.music_dir(
            &self
                .settings
                .read()
                .map_err(|_| lock_error())?
                .preferences
                .music_dir,
        ))
    }

    pub fn save(
        &self,
        patch: SaveSettingsInput,
    ) -> Result<(PublicSettingsDto, MusicDirChange), AppError> {
        self.save_repointing(patch, |_| Ok(()))
    }

    pub(crate) fn save_repointing(
        &self,
        patch: SaveSettingsInput,
        repoint: impl Fn(PathBuf) -> Result<(), AppError>,
    ) -> Result<(PublicSettingsDto, MusicDirChange), AppError> {
        self.save_with_downloads(patch, repoint, |_, _| Ok(()))
    }

    pub(crate) fn save_with_downloads(
        &self,
        mut patch: SaveSettingsInput,
        repoint: impl Fn(PathBuf) -> Result<(), AppError>,
        downloads: impl Fn(PathBuf, u8) -> Result<(), AppError>,
    ) -> Result<(PublicSettingsDto, MusicDirChange), AppError> {
        let mut settings = self.settings.write().map_err(|_| lock_error())?;
        let mut next = settings.clone();
        next.apply(&mut patch);
        next.validate()?;
        let old_secrets = self.read_secrets()?;
        let mut new_secrets = old_secrets.clone();
        let changes = [
            (SecretKey::AnthropicApiKey, patch.anthropic_api_key),
            (SecretKey::OpenAiApiKey, patch.openai_api_key),
            (SecretKey::GeminiApiKey, patch.gemini_api_key),
            (SecretKey::BiliSessdata, patch.bili_sessdata),
        ];
        let provider_change = patch
            .provider
            .map(|provider| (provider.id.key(), provider.api_key));
        for (key, change) in changes.into_iter().chain(provider_change) {
            match change {
                SecretUpdate::Keep => continue,
                SecretUpdate::Clear => {
                    new_secrets.remove(&key);
                }
                SecretUpdate::Set(value) => {
                    let value = value.trim();
                    if value.is_empty()
                        || (key != SecretKey::BiliSessdata
                            && reqwest::header::HeaderValue::from_str(value).is_err())
                    {
                        return Err(AppError::InvalidInput("invalid credential value".into()));
                    }
                    new_secrets.insert(key, value.to_owned());
                }
            }
        }
        for field in next.paths_and_models() {
            if new_secrets
                .values()
                .chain(old_secrets.values())
                .any(|secret| credential_in_setting(field, secret))
            {
                return Err(AppError::InvalidInput(
                    "a public setting contains a credential".into(),
                ));
            }
        }
        let old_dir = self.music_dir(&settings.preferences.music_dir);
        let new_dir = self.music_dir(&next.preferences.music_dir);
        let moved =
            (canonical_or_original(&old_dir) != canonical_or_original(&new_dir)).then_some(new_dir);
        let pending = prepare_json(&self.settings_path, &next, false)?;
        let old_downloads = self.download_values(&settings);
        let new_downloads = self.download_values(&next);
        let mut applied = Vec::new();
        let mut watcher_changed = false;
        let mut downloads_changed = false;
        let apply = (|| {
            for key in secret_keys() {
                if new_secrets.get(&key) != old_secrets.get(&key) {
                    self.update_secret(key, new_secrets.get(&key).map(String::as_str))?;
                    applied.push(key);
                }
            }
            if let Some(dir) = &moved {
                repoint(dir.clone()).map_err(|_| {
                    AppError::InvalidInput("could not watch the selected music directory".into())
                })?;
                watcher_changed = true;
            }
            if old_downloads != new_downloads {
                downloads(new_downloads.0.clone(), new_downloads.1)
                    .map_err(|_| AppError::InvalidInput("无法使用所选下载目录".into()))?;
                downloads_changed = true;
            }
            pending
                .persist(&self.settings_path)
                .map_err(|err| AppError::from(err.error))?;
            Ok::<_, AppError>(())
        })();
        if let Err(error) = apply {
            let mut rollback_failed = watcher_changed && repoint(old_dir).is_err();
            rollback_failed |=
                downloads_changed && downloads(old_downloads.0, old_downloads.1).is_err();
            for key in applied.into_iter().rev() {
                rollback_failed |= self
                    .update_secret(key, old_secrets.get(&key).map(String::as_str))
                    .is_err();
            }
            if rollback_failed {
                return Err(AppError::Internal(
                    "settings save failed and rollback was incomplete".into(),
                ));
            }
            return Err(error);
        }
        *settings = next;
        Ok((self.dto(&settings, &new_secrets), moved))
    }

    pub fn resolve_runtime_ai_config(&self) -> Result<RuntimeAiConfig, AppError> {
        let settings = self.settings.read().map_err(|_| lock_error())?;
        let secrets = self.read_secrets()?;
        let provider = settings.ai_provider;
        Ok(RuntimeAiConfig {
            provider,
            protocol: provider.preset().protocol,
            model: settings.model(provider).to_owned(),
            base_url: parse_base_url(settings.base_url(provider))?,
            api_key: secrets.get(&provider.key()).cloned(),
            redaction: secrets.into_values().collect(),
        })
    }

    pub(crate) fn resolve_model_request(
        &self,
        provider: AiProvider,
        api_key: Option<String>,
        base_url: Option<String>,
    ) -> Result<RuntimeAiConfig, AppError> {
        let settings = self.settings.read().map_err(|_| lock_error())?;
        let secrets = self.read_secrets()?;
        let preset = provider.preset();
        let api_key = api_key
            .as_deref()
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .or_else(|| secrets.get(&provider.key()).map(String::as_str))
            .ok_or_else(|| AppError::InvalidInput("请先填入 API 密钥".into()))?
            .to_owned();
        let base_url = match base_url.as_deref().map(str::trim) {
            None => settings.base_url(provider),
            Some("") => preset.default_base_url,
            Some(url) => url,
        };
        let mut redaction: Vec<_> = secrets.into_values().collect();
        if !redaction.contains(&api_key) {
            redaction.push(api_key.clone());
        }
        if redaction
            .iter()
            .any(|secret| credential_in_setting(base_url, secret))
        {
            return Err(AppError::InvalidInput(
                "a public setting contains a credential".into(),
            ));
        }
        Ok(RuntimeAiConfig {
            provider,
            protocol: preset.protocol,
            model: settings.model(provider).to_owned(),
            base_url: parse_base_url(base_url)?,
            api_key: Some(api_key),
            redaction,
        })
    }

    pub fn is_ffmpeg_available(&self) -> bool {
        self.settings
            .read()
            .is_ok_and(|settings| executable_available(&settings.preferences.ffmpeg_bin))
    }

    pub fn download_settings(&self) -> Result<(PathBuf, u8, Option<String>), AppError> {
        let settings = self.settings.read().map_err(|_| lock_error())?;
        let prefs = &settings.preferences;
        Ok((
            self.music_dir(&prefs.download_dir),
            prefs.download_concurrency,
            executable_available(&prefs.ffmpeg_bin).then(|| prefs.ffmpeg_bin.clone()),
        ))
    }

    pub(crate) fn bili_session(&self) -> Result<Option<String>, AppError> {
        self.secrets.get(SecretKey::BiliSessdata)
    }

    fn download_values(&self, settings: &AppSettings) -> (PathBuf, u8) {
        (
            self.music_dir(&settings.preferences.download_dir),
            settings.preferences.download_concurrency,
        )
    }

    pub(crate) fn validate_request_id(&self, id: &str) -> Result<(), AppError> {
        if self
            .read_secrets()?
            .values()
            .any(|secret| id.contains(secret))
        {
            return Err(AppError::InvalidInput(
                "request ID contains a credential".into(),
            ));
        }
        Ok(())
    }

    pub(crate) fn redact_public_text(&self, value: &str) -> Result<String, AppError> {
        let secrets = self.read_secrets()?.into_values().collect::<Vec<_>>();
        Ok(redact(value, &secrets))
    }

    fn read_secrets(&self) -> Result<StoredSecrets, AppError> {
        let mut values = StoredSecrets::new();
        for key in secret_keys() {
            if let Some(value) = self
                .secrets
                .get(key)?
                .filter(|value| !value.trim().is_empty())
            {
                values.insert(key, value);
            }
        }
        Ok(values)
    }

    fn update_secret(&self, key: SecretKey, value: Option<&str>) -> Result<(), AppError> {
        match value {
            Some(value) => self.secrets.set(key, value),
            None => self.secrets.delete(key),
        }
    }

    fn dto(&self, settings: &AppSettings, secrets: &StoredSecrets) -> PublicSettingsDto {
        let secret_values = secrets.values().cloned().collect::<Vec<_>>();
        let preview = |key: SecretKey| {
            redact(
                &secrets
                    .get(&key)
                    .map(String::as_str)
                    .map_or_else(String::new, mask_secret),
                &secret_values,
            )
        };
        let safe = |value: &str| redact(value, &secret_values);
        let mut preferences = settings.preferences.clone();
        for value in preferences.paths() {
            *value = redact(value, &secret_values);
        }
        let legacy_models = LegacyModels {
            anthropic_model: Some(safe(settings.model(AiProvider::Anthropic))),
            anthropic_base_url: Some(safe(settings.base_url(AiProvider::Anthropic))),
            openai_model: Some(safe(settings.model(AiProvider::Openai))),
            openai_base_url: Some(safe(settings.base_url(AiProvider::Openai))),
            gemini_model: Some(safe(settings.model(AiProvider::Gemini))),
            gemini_base_url: Some(safe(settings.base_url(AiProvider::Gemini))),
        };
        let providers = AiProvider::ALL
            .into_iter()
            .map(|id| PublicProvider {
                id,
                preset: id.preset(),
                model: safe(settings.model(id)),
                base_url: settings.base_url_override(id).map(safe),
                configured: secrets.contains_key(&id.key()),
                key_preview: preview(id.key()),
            })
            .collect();
        PublicSettingsDto {
            ai_provider: settings.ai_provider,
            preferences,
            legacy_models,
            providers,
            anthropic_configured: secrets.contains_key(&SecretKey::AnthropicApiKey),
            anthropic_key_preview: preview(SecretKey::AnthropicApiKey),
            openai_configured: secrets.contains_key(&SecretKey::OpenAiApiKey),
            openai_key_preview: preview(SecretKey::OpenAiApiKey),
            gemini_configured: secrets.contains_key(&SecretKey::GeminiApiKey),
            gemini_key_preview: preview(SecretKey::GeminiApiKey),
            bili_cookie_configured: secrets.contains_key(&SecretKey::BiliSessdata),
            bili_cookie_preview: preview(SecretKey::BiliSessdata),
            ai_configured: secrets.contains_key(&settings.ai_provider.key()),
            effective_model: safe(settings.model(settings.ai_provider)),
            secret_storage: self.secrets.backend_name(),
        }
    }

    fn music_dir(&self, value: &str) -> PathBuf {
        if value.trim().is_empty() {
            self.default_music_dir.clone()
        } else {
            PathBuf::from(value.trim())
        }
    }
}

pub(crate) fn redact(value: &str, secrets: &[String]) -> String {
    let mut output = String::new();
    let mut rest = value;
    while !rest.is_empty() {
        if let Some(secret) = secrets
            .iter()
            .filter(|secret| !secret.is_empty() && rest.starts_with(secret.as_str()))
            .max_by_key(|secret| secret.len())
        {
            output.push_str("[REDACTED]");
            rest = &rest[secret.len()..];
        } else if let Some(ch) = rest.chars().next() {
            output.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    output
}

fn canonical_or_original(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

fn lock_error() -> AppError {
    AppError::Internal("settings lock unavailable".into())
}

fn prepare_json(
    path: &Path,
    value: &impl Serialize,
    private: bool,
) -> Result<tempfile::NamedTempFile, AppError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::PermissionsExt;
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    let _ = private;
    serde_json::to_writer_pretty(file.as_file_mut(), value)
        .map_err(|_| AppError::Internal("could not write settings data".into()))?;
    file.as_file().sync_all()?;
    Ok(file)
}

fn write_json(path: &Path, value: &impl Serialize, private: bool) -> Result<(), AppError> {
    prepare_json(path, value, private)?
        .persist(path)
        .map_err(|err| AppError::from(err.error))?;
    Ok(())
}

fn executable_available(command: &str) -> bool {
    let path = Path::new(command.trim());
    if path.as_os_str().is_empty() {
        return false;
    }
    if path.is_absolute() || command.contains('/') || (cfg!(windows) && command.contains('\\')) {
        return explicit_executable(path);
    }
    env::var_os("PATH")
        .is_some_and(|paths| env::split_paths(&paths).any(|dir| is_executable(&dir.join(path))))
}

#[cfg(not(windows))]
fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    path.is_file()
}

#[cfg(windows)]
fn is_executable(path: &Path) -> bool {
    let extensions = env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
    extensions
        .split(';')
        .map(|ext| ext.trim_start_matches('.'))
        .filter(|ext| !ext.is_empty())
        .any(|ext| {
            path.extension().map_or_else(
                || path.with_extension(ext).is_file(),
                |actual| actual.eq_ignore_ascii_case(ext) && path.is_file(),
            )
        })
}
