use std::sync::Arc;

use serde_json::{json, Value};
use shiyin_player_lib::config::{
    secrets::{mask_secret, MemorySecretStore, SecretKey, SecretStore, SecretUpdate},
    AiProvider, ConfigService, SaveSettingsInput,
};

fn settings_patch(value: Value) -> SaveSettingsInput {
    serde_json::from_value(value).unwrap()
}

#[test]
fn migrates_legacy_settings_and_keeps_provider_credentials_independent() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let secrets = Arc::new(MemorySecretStore::default());
    secrets
        .set(SecretKey::OpenAiApiKey, "legacy-credential-test")
        .unwrap();
    std::fs::write(
        &path,
        json!({ "aiProvider": "openai", "openaiModel": "legacy-model",
            "openaiBaseUrl": "https://example.com/v1" })
        .to_string(),
    )
    .unwrap();
    let config = ConfigService::load(path.clone(), dir.path().into(), secrets.clone()).unwrap();
    let legacy = config.resolve_runtime_ai_config().unwrap();
    assert_eq!(legacy.model, "legacy-model");
    assert_eq!(legacy.base_url.as_str(), "https://example.com/v1");
    let (deepseek, _) = config
        .save(settings_patch(json!({
            "aiProvider": "deepseek", "provider": {
                "id": "deepseek", "apiKey": { "action": "set", "value": "deepseek-credential-test" }
            }
        })))
        .unwrap();
    assert!(deepseek.ai_configured);
    assert_eq!(deepseek.effective_model, "deepseek-chat");
    let (qwen, _) = config.save(settings_patch(json!({
        "aiProvider": "qwen", "provider": { "id": "qwen", "model": "qwen-max",
            "baseUrl": "https://example.com/qwen/v1", "apiKey": { "action": "set", "value": "qwen-credential-test" }
        }
    }))).unwrap();
    let qwen_dto = serde_json::to_value(qwen).unwrap();
    let providers = qwen_dto["providers"].as_array().unwrap();
    assert_eq!(providers.len(), 11);
    assert_eq!(
        providers.iter().find(|p| p["id"] == "qwen").unwrap()["configured"],
        true
    );
    assert_eq!(
        providers.iter().find(|p| p["id"] == "deepseek").unwrap()["configured"],
        true
    );
    assert_eq!(
        providers.iter().find(|p| p["id"] == "openai").unwrap()["configured"],
        true
    );
    let (cleared, _) = config
        .save(settings_patch(json!({
            "provider": { "id": "deepseek", "apiKey": { "action": "clear" } }
        })))
        .unwrap();
    assert!(cleared.ai_configured);
    assert_eq!(cleared.effective_model, "qwen-max");
    let stored = std::fs::read_to_string(&path).unwrap();
    let stored_json: Value = serde_json::from_str(&stored).unwrap();
    assert!(stored_json.get("openaiModel").is_none());
    assert_eq!(stored_json["providers"]["openai"]["model"], "legacy-model");
    assert_eq!(
        stored_json["providers"]["qwen"]["baseUrl"],
        "https://example.com/qwen/v1"
    );
    for full_key in [
        "legacy-credential-test",
        "deepseek-credential-test",
        "qwen-credential-test",
    ] {
        assert!(!stored.contains(full_key));
        assert!(!qwen_dto.to_string().contains(full_key));
    }
    let reopened = ConfigService::load(path, dir.path().into(), secrets).unwrap();
    assert_eq!(
        reopened.resolve_runtime_ai_config().unwrap().model,
        "qwen-max"
    );
    let (cleared, _) = reopened
        .save(settings_patch(json!({
            "provider": { "id": "qwen", "baseUrl": "", "apiKey": { "action": "keep" } }
        })))
        .unwrap();
    assert!(cleared.ai_configured);
    assert_eq!(
        reopened
            .resolve_runtime_ai_config()
            .unwrap()
            .base_url
            .as_str(),
        "https://dashscope.aliyuncs.com/compatible-mode/v1"
    );
}

#[test]
fn updates_only_explicit_credentials_and_keeps_public_data_safe() {
    let dir = tempfile::tempdir().unwrap();
    let secrets = Arc::new(MemorySecretStore::default());
    let path = dir.path().join("settings.json");
    let config =
        ConfigService::load(path.clone(), dir.path().join("music"), secrets.clone()).unwrap();
    let a = "anthropic-secret-for-test";
    let b = "openai-secret-for-test";
    config
        .save(SaveSettingsInput {
            anthropic_api_key: SecretUpdate::Set(a.into()),
            ..Default::default()
        })
        .unwrap();
    let (settings, _) = config
        .save(SaveSettingsInput {
            ai_provider: Some(AiProvider::Openai),
            openai_api_key: SecretUpdate::Set(b.into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        secrets.get(SecretKey::AnthropicApiKey).unwrap().as_deref(),
        Some(a)
    );
    let public = serde_json::to_string(&settings).unwrap();
    let stored = std::fs::read_to_string(path).unwrap();
    let debug = format!("{:?}", config.resolve_runtime_ai_config().unwrap());
    for value in [public, stored, debug] {
        assert!(!value.contains(a) && !value.contains(b));
    }
    assert!(config
        .save(SaveSettingsInput {
            openai_api_key: SecretUpdate::Set("  ".into()),
            ..Default::default()
        })
        .is_err());
    assert_eq!(
        secrets.get(SecretKey::OpenAiApiKey).unwrap().as_deref(),
        Some(b)
    );
    config
        .save(SaveSettingsInput {
            anthropic_api_key: SecretUpdate::Clear,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(secrets.get(SecretKey::AnthropicApiKey).unwrap(), None);
    assert_eq!(
        secrets.get(SecretKey::OpenAiApiKey).unwrap().as_deref(),
        Some(b)
    );
}

#[test]
fn validates_urls_and_persists_only_public_settings() {
    let dir = tempfile::tempdir().unwrap();
    let default_music = dir.path().join("music");
    let path = dir.path().join("settings.json");
    let secrets = Arc::new(MemorySecretStore::default());
    let config = ConfigService::load(path.clone(), default_music.clone(), secrets.clone()).unwrap();
    for url in [
        "file:///tmp/test",
        "javascript:alert(1)",
        "https://user@example.com/",
        "https://example.com?key=secret",
    ] {
        assert!(config
            .save(SaveSettingsInput {
                gemini_base_url: Some(url.into()),
                ..Default::default()
            })
            .is_err());
    }
    assert!(!path.exists());
    let music = dir.path().join("collection");
    let (dto, changed) = config
        .save(SaveSettingsInput {
            music_dir: Some(music.to_string_lossy().into_owned()),
            download_concurrency: Some(255),
            gemini_base_url: Some("http://127.0.0.1:4000/proxy".into()),
            bili_sessdata: SecretUpdate::Set("local-cookie-for-test".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(changed, Some(music.clone()));
    let public = serde_json::to_value(dto).unwrap();
    assert_eq!(public["downloadConcurrency"], 8);
    assert_eq!(public["biliCookieConfigured"], true);
    assert_eq!(public["biliCookiePreview"], "loc***test");
    assert_eq!(public["secretStorage"], "memory");
    assert!(!public.to_string().contains("local-cookie-for-test"));
    let reopened = ConfigService::load(path, default_music, secrets).unwrap();
    assert_eq!(reopened.effective_music_dir().unwrap(), music);
    assert!(reopened
        .save(SaveSettingsInput {
            low_power_mode: Some(true),
            ..Default::default()
        })
        .unwrap()
        .1
        .is_none());
}

#[test]
fn masks_on_character_boundaries() {
    assert_eq!(mask_secret(""), "");
    assert_eq!(mask_secret("钥匙短"), "***");
    assert_eq!(mask_secret("甲乙丙丁戊己庚辛"), "甲乙丙***戊己庚辛");
}
