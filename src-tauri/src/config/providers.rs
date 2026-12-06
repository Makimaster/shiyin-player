use serde::{Deserialize, Serialize};

use super::secrets::SecretKey;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AiProvider {
    Deepseek,
    Qwen,
    Kimi,
    Zhipu,
    Minimax,
    Volcengine,
    Siliconflow,
    Openai,
    #[default]
    Anthropic,
    Gemini,
    Custom,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AiProtocol {
    Openai,
    Anthropic,
    Gemini,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ProviderPreset {
    name: &'static str,
    pub(super) protocol: AiProtocol,
    pub(super) default_base_url: &'static str,
    pub(super) default_model: &'static str,
    key_url: Option<&'static str>,
}

impl AiProvider {
    pub(super) const ALL: [Self; 11] = [
        Self::Deepseek,
        Self::Qwen,
        Self::Kimi,
        Self::Zhipu,
        Self::Minimax,
        Self::Volcengine,
        Self::Siliconflow,
        Self::Openai,
        Self::Anthropic,
        Self::Gemini,
        Self::Custom,
    ];

    pub(super) fn preset(self) -> ProviderPreset {
        use AiProtocol::{Anthropic, Gemini, Openai};
        let (name, protocol, default_base_url, default_model, key_url) = match self {
            Self::Deepseek => (
                "DeepSeek",
                Openai,
                "https://api.deepseek.com/v1",
                "deepseek-chat",
                Some("https://platform.deepseek.com"),
            ),
            Self::Qwen => (
                "阿里百炼 · 通义千问",
                Openai,
                "https://dashscope.aliyuncs.com/compatible-mode/v1",
                "qwen-plus",
                Some("https://bailian.console.aliyun.com"),
            ),
            Self::Kimi => (
                "Kimi · 月之暗面",
                Openai,
                "https://api.moonshot.cn/v1",
                "moonshot-v1-8k",
                Some("https://platform.moonshot.cn"),
            ),
            Self::Zhipu => (
                "智谱 GLM",
                Openai,
                "https://open.bigmodel.cn/api/paas/v4",
                "glm-4-flash",
                Some("https://open.bigmodel.cn"),
            ),
            Self::Minimax => (
                "MiniMax",
                Openai,
                "https://api.minimaxi.com/v1",
                "MiniMax-Text-01",
                Some("https://platform.minimaxi.com"),
            ),
            Self::Volcengine => (
                "火山引擎 · 豆包 Ark",
                Openai,
                "https://ark.cn-beijing.volces.com/api/v3",
                "doubao-pro-32k",
                Some("https://console.volcengine.com/ark"),
            ),
            Self::Siliconflow => (
                "硅基流动",
                Openai,
                "https://api.siliconflow.cn/v1",
                "Qwen/Qwen2.5-7B-Instruct",
                Some("https://cloud.siliconflow.cn"),
            ),
            Self::Openai => (
                "OpenAI",
                Openai,
                "https://api.openai.com/v1",
                "gpt-4o",
                Some("https://platform.openai.com"),
            ),
            Self::Anthropic => (
                "Anthropic Claude",
                Anthropic,
                "https://api.anthropic.com",
                "claude-sonnet-4-20250514",
                Some("https://console.anthropic.com"),
            ),
            Self::Gemini => (
                "Google Gemini",
                Gemini,
                "https://generativelanguage.googleapis.com",
                "gemini-2.5-flash",
                Some("https://aistudio.google.com/apikey"),
            ),
            Self::Custom => (
                "自定义 OpenAI 兼容",
                Openai,
                "http://127.0.0.1:11434/v1",
                "qwen2.5:7b",
                None,
            ),
        };
        ProviderPreset {
            name,
            protocol,
            default_base_url,
            default_model,
            key_url,
        }
    }

    pub(super) fn key(self) -> SecretKey {
        match self {
            Self::Deepseek => SecretKey::DeepseekApiKey,
            Self::Qwen => SecretKey::QwenApiKey,
            Self::Kimi => SecretKey::KimiApiKey,
            Self::Zhipu => SecretKey::ZhipuApiKey,
            Self::Minimax => SecretKey::MinimaxApiKey,
            Self::Volcengine => SecretKey::VolcengineApiKey,
            Self::Siliconflow => SecretKey::SiliconflowApiKey,
            Self::Openai => SecretKey::OpenAiApiKey,
            Self::Anthropic => SecretKey::AnthropicApiKey,
            Self::Gemini => SecretKey::GeminiApiKey,
            Self::Custom => SecretKey::CustomApiKey,
        }
    }
}
