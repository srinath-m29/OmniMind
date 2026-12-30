use std::time::Instant;

use futures_util::StreamExt;
use serde_json::{json, Value};
use tokio::sync::mpsc;

use crate::providers::{
    classify_http_failure, estimate_tokens, infer_input_modalities, parse_retry_after,
    DiscoveredModel, ProviderCallParams, ProviderCompletion, ProviderFailure, ProviderMessage,
};
use crate::types::Provider;

fn resolve_base_url(provider: &Provider, account_id: Option<&str>) -> String {
    let mut base = provider.base_url.trim_end_matches('/').to_string();
    if let Some(acct) = account_id {
        base = base.replace("{account_id}", acct.trim());
    }
    base
}

fn build_message_json(m: &ProviderMessage) -> Value {
    if m.attachments.is_empty() {
        return json!({ "role": m.role, "content": m.content });
    }

    let mut combined_text = m.content.clone();
    let mut media_parts: Vec<Value> = Vec::new();
    for att in &m.attachments {
        if att.kind == "text_file" {
            if let Some(txt) = &att.text_content {
                if !combined_text.is_empty() {
                    combined_text.push_str("\n\n");
                }
                combined_text.push_str(&format!("[Attached file: {}]\n{}", att.name, txt));
            }
        } else if att.kind == "image" {
            if let Some(b64) = &att.base64_data {
                let data_url = format!("data:{};base64,{}", att.mime_type, b64);
                media_parts.push(json!({
                    "type": "image_url",
                    "image_url": { "url": data_url }
                }));
            } else {
                if !combined_text.is_empty() {
                    combined_text.push_str("\n\n");
                }
                combined_text.push_str(&format!("[Previously attached image: {}]", att.name));
            }
        } else if let Some(b64) = &att.base64_data {
            let data_url = format!("data:{};base64,{}", att.mime_type, b64);
            media_parts.push(json!({
                "type": "file",
                "file": {
                    "filename": att.name,
                    "file_data": data_url
                }
            }));
        } else {
            if !combined_text.is_empty() {
                combined_text.push_str("\n\n");
            }
            combined_text.push_str(&format!("[Previously attached file: {}]", att.name));
        }
    }

    if media_parts.is_empty() {
        json!({ "role": m.role, "content": combined_text })
    } else {
        let prompt_text = if combined_text.trim().is_empty() {
            "Please analyze the attached content.".to_string()
        } else {
            combined_text
        };
        let mut parts = Vec::with_capacity(1 + media_parts.len());
        parts.push(json!({ "type": "text", "text": prompt_text }));
        parts.extend(media_parts);
        json!({ "role": m.role, "content": parts })
    }
}

pub async fn stream_chat(
    client: &reqwest::Client,
    params: ProviderCallParams,
    delta_tx: mpsc::UnboundedSender<String>,
) -> Result<ProviderCompletion, ProviderFailure> {
    let started = Instant::now();
    let base = resolve_base_url(&params.provider, params.account_id.as_deref());
    let url = format!("{base}/chat/completions");

    let messages_json: Vec<Value> = params
        .messages
        .iter()
        .map(build_message_json)
        .collect();

    let mut body = json!({
        "model": params.model_slug,
        "messages": messages_json,
        "stream": true,
        "stream_options": { "include_usage": true }
    });
    if let Some(temp) = params.temperature {
        body["temperature"] = json!(temp);
    }
    if let Some(max_tok) = params.max_tokens {
        body["max_tokens"] = json!(max_tok);
    }

    let mut req = client
        .post(&url)
        .bearer_auth(params.api_key.trim())
        .json(&body);

    if params.provider.id == "openrouter" {
        req = req
            .header("HTTP-Referer", "https://omnimind.app")
            .header("X-Title", "OmniMind");
    }

    let resp = req.send().await.map_err(|e| {
        let outcome = if e.is_timeout() { "timeout" } else { "network_error" };
        ProviderFailure {
            outcome: outcome.to_string(),
            http_status: e.status().map(|s| s.as_u16()),
            retry_after_secs: None,
            message: e.to_string(),
            latency_ms: started.elapsed().as_millis() as u64,
        }
    })?;

    let status = resp.status();
    if !status.is_success() {
        let retry_after = parse_retry_after(resp.headers());
        let text = resp.text().await.unwrap_or_default();
        return Err(classify_http_failure(
            status.as_u16(),
            &text,
            retry_after,
            started.elapsed().as_millis() as u64,
        ));
    }

    let mut stream = resp.bytes_stream();
    let mut buffer = String::new();
    let mut full_text = String::new();
    let mut ttft_ms: Option<u64> = None;
    let mut tokens_in: Option<u64> = None;
    let mut tokens_out: Option<u64> = None;

    while let Some(chunk_res) = stream.next().await {
        let bytes = chunk_res.map_err(|e| ProviderFailure {
            outcome: "stream_error".into(),
            http_status: Some(status.as_u16()),
            retry_after_secs: None,
            message: e.to_string(),
            latency_ms: started.elapsed().as_millis() as u64,
        })?;
        buffer.push_str(&String::from_utf8_lossy(&bytes));

        while let Some(pos) = buffer.find('\n') {
            let line = buffer[..pos].trim().to_string();
            buffer.drain(..=pos);
            if line.is_empty() || !line.starts_with("data:") {
                continue;
            }
            let payload = line.trim_start_matches("data:").trim();
            if payload == "[DONE]" {
                continue;
            }
            if let Ok(val) = serde_json::from_str::<Value>(payload) {
                if let Some(usage) = val.get("usage") {
                    if let Some(pt) = usage.get("prompt_tokens").and_then(|v| v.as_u64()) {
                        tokens_in = Some(pt);
                    }
                    if let Some(ct) = usage.get("completion_tokens").and_then(|v| v.as_u64()) {
                        tokens_out = Some(ct);
                    }
                }
                if let Some(delta) = val
                    .get("choices")
                    .and_then(|c| c.get(0))
                    .and_then(|c| c.get("delta"))
                    .and_then(|d| d.get("content"))
                    .and_then(|c| c.as_str())
                {
                    if !delta.is_empty() {
                        if ttft_ms.is_none() {
                            ttft_ms = Some(started.elapsed().as_millis() as u64);
                        }
                        full_text.push_str(delta);
                        let _ = delta_tx.send(delta.to_string());
                    }
                }
            }
        }
    }

    let total_ms = started.elapsed().as_millis() as u64;
    let prompt_chars: String = params
        .messages
        .iter()
        .map(|m| m.content.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    Ok(ProviderCompletion {
        tokens_in: tokens_in.unwrap_or_else(|| estimate_tokens(&prompt_chars)),
        tokens_out: tokens_out.unwrap_or_else(|| estimate_tokens(&full_text)),
        ttft_ms: ttft_ms.unwrap_or(total_ms),
        total_ms,
        full_text,
    })
}

pub async fn test_key(
    client: &reqwest::Client,
    provider: &Provider,
    api_key: &str,
    account_id: Option<&str>,
    sample_model_slug: &str,
) -> (bool, Option<u16>, u64, String) {
    let started = Instant::now();
    let base = resolve_base_url(provider, account_id);

    // Try GET /models first where supported; fall back to minimal 1-token chat probe if needed.
    let models_url = format!("{base}/models");
    let res = client
        .get(&models_url)
        .bearer_auth(api_key.trim())
        .send()
        .await;

    match res {
        Ok(resp) if resp.status().is_success() => {
            return (
                true,
                Some(resp.status().as_u16()),
                started.elapsed().as_millis() as u64,
                "Key verified via /models".into(),
            );
        }
        Ok(resp) if resp.status().as_u16() == 401 || resp.status().as_u16() == 403 => {
            let code = resp.status().as_u16();
            return (
                false,
                Some(code),
                started.elapsed().as_millis() as u64,
                format!("Authentication failed (HTTP {code})"),
            );
        }
        _ => {}
    }

    // Minimal completion probe for providers that restrict GET /models (e.g. Cloudflare / GitHub)
    let chat_url = format!("{base}/chat/completions");
    let body = json!({
        "model": sample_model_slug,
        "messages": [{"role": "user", "content": "ping"}],
        "max_tokens": 1,
        "stream": false
    });
    match client
        .post(&chat_url)
        .bearer_auth(api_key.trim())
        .json(&body)
        .send()
        .await
    {
        Ok(resp) => {
            let code = resp.status().as_u16();
            let ms = started.elapsed().as_millis() as u64;
            if resp.status().is_success() {
                (true, Some(code), ms, "Key verified via chat probe".into())
            } else {
                let txt = resp.text().await.unwrap_or_default();
                let snippet: String = txt.trim().chars().take(140).collect();
                (false, Some(code), ms, format!("HTTP {code}: {snippet}"))
            }
        }
        Err(e) => (
            false,
            e.status().map(|s| s.as_u16()),
            started.elapsed().as_millis() as u64,
            e.to_string(),
        ),
    }
}

fn infer_tags_and_tiers(slug: &str) -> (u8, u8, Vec<String>) {
    let lower = slug.to_lowercase();
    let mut tags = vec!["general".to_string()];
    let mut cap = 82u8;
    let mut speed = 78u8;
    if lower.contains("coder") || lower.contains("codestral") || lower.contains("code") {
        tags.push("coding".into());
        cap = cap.max(88);
    }
    if lower.contains("r1")
        || lower.contains("qwq")
        || lower.contains("reason")
        || lower.contains("thinking")
        || lower.contains("o1")
        || lower.contains("o3")
    {
        tags.push("reasoning".into());
        cap = cap.max(92);
        speed = 65;
    }
    if lower.contains("flash")
        || lower.contains("instant")
        || lower.contains("mini")
        || lower.contains("8b")
        || lower.contains("fast")
        || lower.contains("nano")
    {
        tags.push("fast".into());
        speed = speed.max(92);
    }
    if lower.contains("70b") || lower.contains("72b") || lower.contains("405b") || lower.contains("large") {
        cap = cap.max(88);
    }
    (cap, speed, tags)
}

fn is_non_chat_slug(slug: &str) -> bool {
    let l = slug.to_lowercase();
    l.contains("embed")
        || l.contains("whisper")
        || l.contains("tts")
        || l.contains("rerank")
        || l.contains("guard")
        || l.contains("moderation")
        || l.contains("diffusion")
        || l.contains("flux")
        || l.contains("sdxl")
        || l.contains("parakeet")
        || l.contains("bge-")
        || l.contains("nvclip")
        || l.contains("gliner")
        || l.contains("detector")
}

pub async fn fetch_models(
    client: &reqwest::Client,
    provider: &Provider,
    api_key: &str,
    account_id: Option<&str>,
) -> Result<Vec<DiscoveredModel>, String> {
    let base = resolve_base_url(provider, account_id);
    let url = format!("{base}/models");
    let resp = client
        .get(&url)
        .bearer_auth(api_key.trim())
        .send()
        .await
        .map_err(|e| format!("Network error fetching models: {e}"))?;

    if !resp.status().is_success() {
        let code = resp.status().as_u16();
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!("HTTP {code}: {}", txt.chars().take(160).collect::<String>()));
    }

    let val: Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid /models JSON: {e}"))?;
    let arr = val
        .get("data")
        .and_then(|d| d.as_array())
        .or_else(|| val.as_array())
        .ok_or_else(|| "Unexpected /models response format".to_string())?;

    let mut out = Vec::new();
    for entry in arr {
        let Some(slug) = entry.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        if is_non_chat_slug(slug) {
            continue;
        }
        // For OpenRouter, include only free models (:free suffix or 0 prompt & completion pricing)
        if provider.id == "openrouter" {
            let has_free_tag = slug.ends_with(":free");
            let is_zero_price = entry
                .get("pricing")
                .map(|p| {
                    let pr = p.get("prompt").and_then(|x| x.as_str()).unwrap_or("");
                    let cm = p.get("completion").and_then(|x| x.as_str()).unwrap_or("");
                    pr == "0" && cm == "0"
                })
                .unwrap_or(false);
            if !has_free_tag && !is_zero_price {
                continue;
            }
        }

        let display_name = entry
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                slug.split('/')
                    .next_back()
                    .unwrap_or(slug)
                    .to_string()
            });

        let context_window = entry
            .get("context_length")
            .or_else(|| entry.get("context_window"))
            .and_then(|v| v.as_u64())
            .map(|v| v.clamp(4096, 2_000_000) as u32)
            .unwrap_or(128_000);

        let (cap, speed, tags) = infer_tags_and_tiers(slug);
        let mut input_modalities = infer_input_modalities(&provider.id, slug);
        if let Some(arr_mods) = entry
            .get("architecture")
            .and_then(|a| a.get("input_modalities"))
            .and_then(|m| m.as_array())
            .or_else(|| entry.get("input_modalities").and_then(|m| m.as_array()))
        {
            for m in arr_mods {
                if let Some(s) = m.as_str() {
                    let norm = s.to_lowercase();
                    if !input_modalities.iter().any(|x| x == &norm) {
                        input_modalities.push(norm);
                    }
                }
            }
        }
        if let Some(mod_str) = entry
            .get("architecture")
            .and_then(|a| a.get("modality"))
            .and_then(|m| m.as_str())
            .or_else(|| entry.get("modality").and_then(|m| m.as_str()))
        {
            let lower_mod = mod_str.to_lowercase();
            let input_side = lower_mod.split("->").next().unwrap_or(&lower_mod);
            for kind in ["image", "file", "audio", "video"] {
                if input_side.contains(kind) && !input_modalities.iter().any(|x| x == kind) {
                    input_modalities.push(kind.to_string());
                }
            }
        }
        out.push(DiscoveredModel {
            slug: slug.to_string(),
            display_name,
            context_window,
            capability_tier: cap,
            speed_tier: speed,
            tags,
            input_modalities,
        });
    }
    Ok(out)
}
