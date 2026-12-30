use std::time::Instant;

use futures_util::StreamExt;
use serde_json::{json, Value};
use tokio::sync::mpsc;

use crate::providers::{
    classify_http_failure, estimate_tokens, infer_input_modalities, parse_retry_after,
    DiscoveredModel, ProviderCallParams, ProviderCompletion, ProviderFailure,
};
use crate::types::Provider;

pub async fn stream_chat(
    client: &reqwest::Client,
    params: ProviderCallParams,
    delta_tx: mpsc::UnboundedSender<String>,
) -> Result<ProviderCompletion, ProviderFailure> {
    let started = Instant::now();
    let base = params.provider.base_url.trim_end_matches('/');
    let url = format!(
        "{base}/models/{}:streamGenerateContent?alt=sse&key={}",
        params.model_slug,
        params.api_key.trim()
    );

    let mut system_parts: Vec<Value> = Vec::new();
    let mut contents: Vec<Value> = Vec::new();

    for msg in &params.messages {
        if msg.role == "system" {
            system_parts.push(json!({ "text": msg.content }));
        } else {
            let role = if msg.role == "assistant" { "model" } else { "user" };
            let mut combined_text = msg.content.clone();
            let mut parts: Vec<Value> = Vec::new();

            for att in &msg.attachments {
                if att.kind == "text_file" {
                    if let Some(txt) = &att.text_content {
                        if !combined_text.is_empty() {
                            combined_text.push_str("\n\n");
                        }
                        combined_text.push_str(&format!("[Attached file: {}]\n{}", att.name, txt));
                    }
                } else if let Some(b64) = &att.base64_data {
                    parts.push(json!({
                        "inlineData": {
                            "mimeType": att.mime_type,
                            "data": b64
                        }
                    }));
                }
            }

            if !combined_text.trim().is_empty() {
                parts.insert(0, json!({ "text": combined_text }));
            } else if parts.is_empty() {
                parts.push(json!({ "text": "" }));
            }

            contents.push(json!({
                "role": role,
                "parts": parts
            }));
        }
    }

    let mut gen_cfg = serde_json::Map::new();
    if let Some(temp) = params.temperature {
        gen_cfg.insert("temperature".into(), json!(temp));
    }
    if let Some(max_tok) = params.max_tokens {
        gen_cfg.insert("maxOutputTokens".into(), json!(max_tok));
    }

    let mut body = json!({ "contents": contents });
    if !system_parts.is_empty() {
        body["systemInstruction"] = json!({ "parts": system_parts });
    }
    if !gen_cfg.is_empty() {
        body["generationConfig"] = Value::Object(gen_cfg);
    }

    let resp = client.post(&url).json(&body).send().await.map_err(|e| {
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
                if let Some(usage) = val.get("usageMetadata") {
                    if let Some(pt) = usage.get("promptTokenCount").and_then(|v| v.as_u64()) {
                        tokens_in = Some(pt);
                    }
                    if let Some(ct) = usage.get("candidatesTokenCount").and_then(|v| v.as_u64()) {
                        tokens_out = Some(ct);
                    }
                }
                if let Some(parts) = val
                    .get("candidates")
                    .and_then(|c| c.get(0))
                    .and_then(|c| c.get("content"))
                    .and_then(|c| c.get("parts"))
                    .and_then(|p| p.as_array())
                {
                    for part in parts {
                        if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
                            if !text.is_empty() {
                                if ttft_ms.is_none() {
                                    ttft_ms = Some(started.elapsed().as_millis() as u64);
                                }
                                full_text.push_str(text);
                                let _ = delta_tx.send(text.to_string());
                            }
                        }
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
    _sample_model_slug: &str,
) -> (bool, Option<u16>, u64, String) {
    let started = Instant::now();
    let base = provider.base_url.trim_end_matches('/');
    let url = format!("{base}/models?key={}", api_key.trim());
    match client.get(&url).send().await {
        Ok(resp) => {
            let code = resp.status().as_u16();
            let ms = started.elapsed().as_millis() as u64;
            if resp.status().is_success() {
                (true, Some(code), ms, "Gemini API key verified".into())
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

pub async fn fetch_models(
    client: &reqwest::Client,
    provider: &Provider,
    api_key: &str,
) -> Result<Vec<DiscoveredModel>, String> {
    let base = provider.base_url.trim_end_matches('/');
    let url = format!("{base}/models?key={}&pageSize=100", api_key.trim());
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Network error fetching Gemini models: {e}"))?;

    if !resp.status().is_success() {
        let code = resp.status().as_u16();
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!("HTTP {code}: {}", txt.chars().take(160).collect::<String>()));
    }

    let val: Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid Gemini /models JSON: {e}"))?;
    let arr = val
        .get("models")
        .and_then(|m| m.as_array())
        .ok_or_else(|| "Unexpected Gemini /models format".to_string())?;

    let mut out = Vec::new();
    for entry in arr {
        let Some(full_name) = entry.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let supports_gen = entry
            .get("supportedGenerationMethods")
            .and_then(|m| m.as_array())
            .map(|methods| methods.iter().any(|x| x.as_str() == Some("generateContent")))
            .unwrap_or(false);
        if !supports_gen {
            continue;
        }
        let slug = full_name.strip_prefix("models/").unwrap_or(full_name);
        let lower = slug.to_lowercase();
        if lower.contains("embedding") || lower.contains("imagen") || lower.contains("aqa") {
            continue;
        }
        let display_name = entry
            .get("displayName")
            .and_then(|v| v.as_str())
            .unwrap_or(slug)
            .to_string();
        let context_window = entry
            .get("inputTokenLimit")
            .and_then(|v| v.as_u64())
            .map(|v| v.clamp(4096, 2_000_000) as u32)
            .unwrap_or(1_000_000);

        let mut tags = vec!["general".to_string()];
        let (cap, speed) = if lower.contains("pro") {
            tags.push("reasoning".into());
            tags.push("coding".into());
            (96, 68)
        } else {
            tags.push("fast".into());
            tags.push("coding".into());
            (88, 90)
        };

        let input_modalities = infer_input_modalities(&provider.id, slug);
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
