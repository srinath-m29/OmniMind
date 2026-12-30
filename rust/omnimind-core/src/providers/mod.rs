pub mod gemini;
pub mod openai_compat;

use tokio::sync::mpsc;

use crate::types::{AdapterKind, ChatAttachment, Provider};

#[derive(Debug, Clone)]
pub struct ProviderMessage {
    pub role: String,
    pub content: String,
    pub attachments: Vec<ChatAttachment>,
}

#[derive(Debug, Clone)]
pub struct ProviderCallParams {
    pub provider: Provider,
    pub model_slug: String,
    pub api_key: String,
    pub account_id: Option<String>,
    pub messages: Vec<ProviderMessage>,
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct ProviderCompletion {
    pub full_text: String,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub ttft_ms: u64,
    pub total_ms: u64,
}

#[derive(Debug, Clone)]
pub struct ProviderFailure {
    pub outcome: String,
    pub http_status: Option<u16>,
    pub retry_after_secs: Option<u64>,
    pub message: String,
    pub latency_ms: u64,
}

pub async fn stream_completion(
    client: &reqwest::Client,
    params: ProviderCallParams,
    delta_tx: mpsc::UnboundedSender<String>,
) -> std::result::Result<ProviderCompletion, ProviderFailure> {
    match params.provider.adapter_kind {
        AdapterKind::OpenAiCompat => openai_compat::stream_chat(client, params, delta_tx).await,
        AdapterKind::Gemini => gemini::stream_chat(client, params, delta_tx).await,
    }
}

pub async fn test_provider_key(
    client: &reqwest::Client,
    provider: &Provider,
    api_key: &str,
    account_id: Option<&str>,
    sample_model_slug: &str,
) -> (bool, Option<u16>, u64, String) {
    match provider.adapter_kind {
        AdapterKind::OpenAiCompat => {
            openai_compat::test_key(client, provider, api_key, account_id, sample_model_slug).await
        }
        AdapterKind::Gemini => gemini::test_key(client, provider, api_key, sample_model_slug).await,
    }
}

#[derive(Debug, Clone)]
pub struct DiscoveredModel {
    pub slug: String,
    pub display_name: String,
    pub context_window: u32,
    pub capability_tier: u8,
    pub speed_tier: u8,
    pub tags: Vec<String>,
    pub input_modalities: Vec<String>,
}

pub fn infer_input_modalities(provider_id: &str, slug: &str) -> Vec<String> {
    let lower = slug.to_lowercase();
    let mut mods = vec!["text".to_string()];

    let mut add = |m: &str| {
        if !mods.iter().any(|x| x == m) {
            mods.push(m.to_string());
        }
    };

    if provider_id == "gemini" || lower.contains("gemini") {
        if lower.contains("gemma-3-1b") {
            return mods;
        }
        if lower.contains("gemma-3") {
            add("image");
            return mods;
        }
        add("image");
        add("file");
        add("audio");
        add("video");
        return mods;
    }

    let supports_image = lower.contains("vision")
        || lower.contains("-vl")
        || lower.contains("_vl")
        || lower.contains("vl-")
        || lower.contains("pixtral")
        || lower.contains("llava")
        || lower.contains("neva")
        || lower.contains("kosmos")
        || lower.contains("paligemma")
        || lower.contains("internvl")
        || lower.contains("molmo")
        || lower.contains("minicpm-v")
        || lower.contains("cogvlm")
        || lower.contains("phi-4-multimodal")
        || lower.contains("phi-3.5-vision")
        || lower.contains("llama-4-maverick")
        || lower.contains("llama-4-scout")
        || (lower.contains("gemma-3") && !lower.contains("1b"))
        || lower.contains("gpt-4o")
        || lower.contains("gpt-4.1")
        || lower.contains("gpt-4.5")
        || lower.contains("gpt-5")
        || lower.contains("claude-3")
        || lower.contains("claude-sonnet-4")
        || lower.contains("claude-opus-4")
        || lower.contains("claude-haiku-4")
        || lower.contains("mistral-small-3.1")
        || lower.contains("mistral-small-3.2")
        || lower.contains("mistral-medium-3")
        || lower.contains("magistral")
        || lower.contains("qvq")
        || lower.contains("kimi-vl")
        || lower.contains("cosmos-reason")
        || lower.contains("omni")
        || lower.contains("glm-4v");

    if supports_image {
        add("image");
    }

    let supports_file = lower.contains("gpt-4o")
        || lower.contains("gpt-4.1")
        || lower.contains("gpt-5")
        || lower.contains("claude-3")
        || lower.contains("claude-sonnet-4")
        || lower.contains("claude-opus-4")
        || lower.contains("claude-haiku-4")
        || lower.contains("mistral-ocr")
        || lower.contains("mistral-medium-3")
        || lower.contains("mistral-large");

    if supports_file {
        add("file");
    }

    if lower.contains("audio") || lower.contains("omni") {
        add("audio");
    }

    mods
}

pub async fn fetch_available_models(
    client: &reqwest::Client,
    provider: &Provider,
    api_key: &str,
    account_id: Option<&str>,
) -> std::result::Result<Vec<DiscoveredModel>, String> {
    match provider.adapter_kind {
        AdapterKind::OpenAiCompat => {
            openai_compat::fetch_models(client, provider, api_key, account_id).await
        }
        AdapterKind::Gemini => gemini::fetch_models(client, provider, api_key).await,
    }
}

pub(crate) fn classify_http_failure(status: u16, body: &str, retry_after_secs: Option<u64>, latency_ms: u64) -> ProviderFailure {
    let outcome = match status {
        429 => "rate_limit_429",
        401 | 403 => "auth_error",
        408 | 504 => "timeout",
        500..=599 => "server_5xx",
        _ => "http_error",
    };
    let snippet: String = body.trim().chars().take(240).collect();
    let message = if snippet
        .to_lowercase()
        .contains("content safety screening is temporarily unavailable")
    {
        "NVIDIA NIM's upstream image safety filter returned HTTP 503 (temporarily unavailable). Text chat works normally; add a Google Gemini or OpenRouter key in Keys for image & PDF support.".to_string()
    } else if snippet.is_empty() {
        format!("HTTP {status}")
    } else {
        format!("HTTP {status}: {snippet}")
    };
    ProviderFailure {
        outcome: outcome.to_string(),
        http_status: Some(status),
        retry_after_secs,
        message,
        latency_ms,
    }
}

pub(crate) fn parse_retry_after(headers: &reqwest::header::HeaderMap) -> Option<u64> {
    headers
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
}

pub(crate) fn estimate_tokens(text: &str) -> u64 {
    let chars = text.chars().count() as u64;
    chars.div_ceil(4).max(1)
}
