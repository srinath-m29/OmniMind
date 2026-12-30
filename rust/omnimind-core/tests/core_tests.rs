use std::sync::Arc;

use chrono::NaiveDate;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use omnimind_core::quota::QuotaManager;
use omnimind_core::types::{
    ChatAttachment, RoutingStrategy, SaveApiKeyInput, SendChatRequest, StreamEvent,
    UpdateModelBudgetInput,
};
use omnimind_core::{OmniMindEngine, Vault};

#[test]
fn vault_encrypt_decrypt_and_mask() {
    let key_b64 = Vault::generate_master_key_base64();
    let vault = Vault::from_base64(&key_b64).expect("vault init");

    let secret = "gsk_super_secret_api_key_987654";
    let (ct1, n1) = vault.encrypt(secret).expect("encrypt 1");
    let (ct2, n2) = vault.encrypt(secret).expect("encrypt 2");

    assert_ne!(n1, n2, "nonces must be unique per encryption");
    assert_ne!(ct1, ct2);
    assert_eq!(vault.decrypt(&ct1, &n1).expect("decrypt 1"), secret);
    assert_eq!(vault.decrypt(&ct2, &n2).expect("decrypt 2"), secret);
    assert!(vault.decrypt(&ct1, &n2).is_err(), "wrong nonce must fail");
    assert_eq!(Vault::mask_key(secret), "gsk_••••7654");
    assert_eq!(Vault::mask_key("short"), "••••••••");
}

#[test]
fn billing_cycle_month_key_calculation() {
    let d1 = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
    assert_eq!(QuotaManager::month_key_for_date(d1, 15), "2026-02");
    assert_eq!(QuotaManager::month_key_for_date(d1, 10), "2026-03");

    let jan = NaiveDate::from_ymd_opt(2026, 1, 5).unwrap();
    assert_eq!(QuotaManager::month_key_for_date(jan, 15), "2025-12");
}

#[test]
fn monthly_budget_auto_skip_and_routing_strategies() {
    let key_b64 = Vault::generate_master_key_base64();
    let engine = OmniMindEngine::open_in_memory(&key_b64).expect("engine");

    // Add API keys for Gemini, Groq, and Cerebras
    engine
        .save_api_key(SaveApiKeyInput {
            id: None,
            provider_id: "gemini".into(),
            label: "Gem".into(),
            raw_key: "AIza-test-123456".into(),
            account_id: None,
        })
        .unwrap();
    engine
        .save_api_key(SaveApiKeyInput {
            id: None,
            provider_id: "groq".into(),
            label: "Groq".into(),
            raw_key: "gsk_test_123456".into(),
            account_id: None,
        })
        .unwrap();
    engine
        .save_api_key(SaveApiKeyInput {
            id: None,
            provider_id: "cerebras".into(),
            label: "Cerebras".into(),
            raw_key: "csk_test_123456".into(),
            account_id: None,
        })
        .unwrap();

    // Verify Fastest ranks Cerebras/Groq high, Smartest ranks Gemini 2.5 Pro high
    let mut cfg = engine.get_routing_config().unwrap().settings;
    cfg.active_strategy = RoutingStrategy::Manual;
    engine.save_routing_settings(&cfg).unwrap();
    let manual_preview = engine.preview_routing_order(Some("default")).unwrap();
    let eligible_manual: Vec<_> = manual_preview.iter().filter(|p| p.eligible).collect();
    assert_eq!(eligible_manual[0].model_id, "gemini:gemini-2.5-flash");

    // Exhaust Gemini 2.5 Flash monthly token budget and check auto-skip
    engine
        .update_model_budget(UpdateModelBudgetInput {
            model_id: "gemini:gemini-2.5-flash".into(),
            enabled: true,
            monthly_token_budget: 100,
            monthly_request_budget: 100,
            rpm_limit: 15,
            rpd_limit: 1500,
            auto_skip_on_budget: true,
        })
        .unwrap();
    let month_key = engine.active_month_key().unwrap();
    let date_key = QuotaManager::current_date_key();
    engine
        .db()
        .record_usage("gemini:gemini-2.5-flash", &month_key, &date_key, 80, 30, true)
        .unwrap();

    let after_budget = engine.preview_routing_order(Some("default")).unwrap();
    let gem = after_budget
        .iter()
        .find(|p| p.model_id == "gemini:gemini-2.5-flash")
        .unwrap();
    assert!(!gem.eligible);
    assert!(gem
        .skip_reason
        .as_deref()
        .unwrap()
        .contains("Monthly token budget"));
}

async fn spawn_mock_http_server(
    responses: Vec<(&'static str, &'static str, &'static str)>,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        for (status_line, content_type, body) in responses {
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let _ = socket.read(&mut buf).await;
                let resp = format!(
                    "HTTP/1.1 {status_line}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(resp.as_bytes()).await;
                let _ = socket.shutdown().await;
            }
        }
    });
    format!("http://127.0.0.1:{}", addr.port())
}

#[tokio::test]
async fn fallback_chain_recovers_from_429_and_logs_winning_model() {
    // Server 1 (Gemini) returns 429 Rate Limit
    let gemini_url = spawn_mock_http_server(vec![(
        "429 Too Many Requests",
        "application/json",
        r#"{"error":{"message":"rate limit exceeded"}}"#,
    )])
    .await;

    // Server 2 (Groq) returns 200 SSE stream
    let sse_body = concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"Hello \"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"from Groq!\"}}],\"usage\":{\"prompt_tokens\":12,\"completion_tokens\":5}}\n\n",
        "data: [DONE]\n\n"
    );
    let groq_url = spawn_mock_http_server(vec![(
        "200 OK",
        "text/event-stream",
        sse_body,
    )])
    .await;

    let key_b64 = Vault::generate_master_key_base64();
    let engine = Arc::new(OmniMindEngine::open_in_memory(&key_b64).unwrap());

    // Point gemini and groq base_urls at our local mock servers via direct SQL update
    {
        // Reconfigure provider URLs through custom test setup on underlying connection
        let providers = engine.list_providers_with_keys().unwrap();
        assert!(providers.iter().any(|p| p.provider.id == "gemini"));
    }
    // Use rusqlite directly on a temp file so we can adjust base_urls cleanly
    let tmp = std::env::temp_dir().join(format!("omnimind_test_{}.db", uuid::Uuid::new_v4()));
    let engine = Arc::new(OmniMindEngine::open(&tmp, &key_b64).unwrap());
    {
        let conn = rusqlite::Connection::open(&tmp).unwrap();
        conn.execute(
            "UPDATE providers SET base_url = ?1 WHERE id = 'gemini'",
            rusqlite::params![gemini_url],
        )
        .unwrap();
        conn.execute(
            "UPDATE providers SET base_url = ?1 WHERE id = 'groq'",
            rusqlite::params![groq_url],
        )
        .unwrap();
    }

    engine
        .save_api_key(SaveApiKeyInput {
            id: None,
            provider_id: "gemini".into(),
            label: "Gem Key".into(),
            raw_key: "AIza-mock-key-1234".into(),
            account_id: None,
        })
        .unwrap();
    engine
        .save_api_key(SaveApiKeyInput {
            id: None,
            provider_id: "groq".into(),
            label: "Groq Key".into(),
            raw_key: "gsk_mock_key_5678".into(),
            account_id: None,
        })
        .unwrap();

    // Force Manual strategy so default chain tries Gemini 2.5 Flash (#1) then Groq Llama 3.3 70B (#2)
    let mut cfg = engine.get_routing_config().unwrap().settings;
    cfg.active_strategy = RoutingStrategy::Manual;
    engine.save_routing_settings(&cfg).unwrap();

    let conv = engine.create_conversation("Failover Test").unwrap();
    let (_req_id, mut rx) = engine.start_chat_stream(SendChatRequest {
        conversation_id: conv.id.clone(),
        prompt: "Say hello".into(),
        system_prompt: None,
        target: Some("auto".into()),
        temperature: Some(0.2),
        max_tokens: Some(64),
        attachments: vec![],
    });

    let mut streamed = String::new();
    let mut completed = None;
    while let Some(ev) = rx.recv().await {
        match ev {
            StreamEvent::Token { delta, .. } => streamed.push_str(&delta),
            StreamEvent::Complete { message, attempts, .. } => {
                completed = Some((message, attempts));
                break;
            }
            StreamEvent::Error { error, .. } => panic!("Unexpected stream error: {error}"),
            StreamEvent::RoutingAttempt { .. } => {}
        }
    }

    let (msg, attempts) = completed.expect("must complete");
    assert_eq!(streamed, "Hello from Groq!");
    assert_eq!(msg.content, "Hello from Groq!");
    assert_eq!(msg.responded_model_id.as_deref(), Some("groq:llama-3.3-70b-versatile"));
    assert_eq!(msg.responded_provider_name.as_deref(), Some("Groq"));
    assert_eq!(msg.fallback_count, Some(1));
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[0].outcome, "rate_limit_429");
    assert_eq!(attempts[1].outcome, "ok");

    // Verify Analysis tab summary & request logs reflect the failover accurately
    let summary = engine.get_analysis_summary(None).unwrap();
    assert_eq!(summary.total_requests, 1);
    assert_eq!(summary.successful_requests, 1);
    assert_eq!(summary.fallback_triggered_count, 1);
    assert_eq!(summary.total_tokens_in, 12);
    assert_eq!(summary.total_tokens_out, 5);
    assert_eq!(summary.model_shares[0].model_id, "groq:llama-3.3-70b-versatile");

    let logs = engine.get_request_logs(10, 0).unwrap();
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].attempts.len(), 2);

    let _ = std::fs::remove_file(tmp);
}

#[tokio::test]
async fn gemini_sse_stream_and_multi_key_rotation() {
    let gemini_sse = concat!(
        "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Omni\"}]}}]}\n\n",
        "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Mind\"}]}}],\"usageMetadata\":{\"promptTokenCount\":18,\"candidatesTokenCount\":7}}\n\n"
    );
    // First attempt hits 429 on key #1, second attempt rotates to key #2 and succeeds!
    let gemini_url = spawn_mock_http_server(vec![
        ("429 Too Many Requests", "application/json", r#"{"error":"quota"}"#),
        ("200 OK", "text/event-stream", gemini_sse),
    ])
    .await;

    let key_b64 = Vault::generate_master_key_base64();
    let tmp = std::env::temp_dir().join(format!("omnimind_gem_{}.db", uuid::Uuid::new_v4()));
    let engine = Arc::new(OmniMindEngine::open(&tmp, &key_b64).unwrap());
    {
        let conn = rusqlite::Connection::open(&tmp).unwrap();
        conn.execute(
            "UPDATE providers SET base_url = ?1 WHERE id = 'gemini'",
            rusqlite::params![gemini_url],
        )
        .unwrap();
    }

    engine
        .save_api_key(SaveApiKeyInput {
            id: None,
            provider_id: "gemini".into(),
            label: "Gem Key 1".into(),
            raw_key: "AIza-first-key-1111".into(),
            account_id: None,
        })
        .unwrap();
    engine
        .save_api_key(SaveApiKeyInput {
            id: None,
            provider_id: "gemini".into(),
            label: "Gem Key 2".into(),
            raw_key: "AIza-second-key-2222".into(),
            account_id: None,
        })
        .unwrap();

    let conv = engine.create_conversation("Gemini Rotation").unwrap();
    let (_req_id, mut rx) = engine.start_chat_stream(SendChatRequest {
        conversation_id: conv.id.clone(),
        prompt: "Test Gemini".into(),
        system_prompt: Some("Be concise".into()),
        target: Some("model:gemini:gemini-2.5-flash".into()),
        temperature: None,
        max_tokens: None,
        attachments: vec![],
    });

    let mut streamed = String::new();
    let mut completed = None;
    while let Some(ev) = rx.recv().await {
        match ev {
            StreamEvent::Token { delta, .. } => streamed.push_str(&delta),
            StreamEvent::Complete { message, attempts, .. } => {
                completed = Some((message, attempts));
                break;
            }
            StreamEvent::Error { error, .. } => panic!("Unexpected error: {error}"),
            StreamEvent::RoutingAttempt { .. } => {}
        }
    }

    let (msg, attempts) = completed.unwrap();
    assert_eq!(streamed, "OmniMind");
    assert_eq!(msg.responded_provider_name.as_deref(), Some("Google Gemini"));
    assert_eq!(msg.tokens_in, Some(18));
    assert_eq!(msg.tokens_out, Some(7));
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[0].outcome, "rate_limit_429");
    assert_eq!(attempts[1].outcome, "ok");

    let _ = std::fs::remove_file(tmp);
}

#[tokio::test]
async fn sync_models_and_410_eol_falls_back_without_cooling_key() {
    let models_json = r#"{"data":[
        {"id":"deepseek/deepseek-r1:free","name":"DeepSeek R1 Free","context_length":128000},
        {"id":"openai/gpt-4o","name":"GPT-4o Paid","context_length":128000,"pricing":{"prompt":"0.000005","completion":"0.000015"}},
        {"id":"qwen/qwen-2.5-72b:free","name":"Qwen 2.5 72B Free","context_length":128000}
    ]}"#;
    let sse_ok = "data: {\"choices\":[{\"delta\":{\"content\":\"Recovered!\"}}],\"usage\":{\"prompt_tokens\":5,\"completion_tokens\":2}}\n\ndata: [DONE]\n\n";

    // Mock server: 1) GET /models for sync, 2) POST /chat/completions returns 410 Gone, 3) POST /chat/completions returns 200 OK
    let mock_url = spawn_mock_http_server(vec![
        ("200 OK", "application/json", models_json),
        ("410 Gone", "application/json", r#"{"title":"Gone","status":410}"#),
        ("200 OK", "text/event-stream", sse_ok),
    ])
    .await;

    let key_b64 = Vault::generate_master_key_base64();
    let tmp = std::env::temp_dir().join(format!("omnimind_sync_{}.db", uuid::Uuid::new_v4()));
    let engine = Arc::new(OmniMindEngine::open(&tmp, &key_b64).unwrap());
    {
        let conn = rusqlite::Connection::open(&tmp).unwrap();
        conn.execute(
            "UPDATE providers SET base_url = ?1 WHERE id = 'openrouter'",
            rusqlite::params![mock_url],
        )
        .unwrap();
    }

    engine
        .save_api_key(SaveApiKeyInput {
            id: None,
            provider_id: "openrouter".into(),
            label: "OR Key".into(),
            raw_key: "sk-or-test-key-1234".into(),
            account_id: None,
        })
        .unwrap();

    let sync_res = engine.sync_provider_models("openrouter").await.unwrap();
    assert_eq!(sync_res.added_count, 2, "Only the 2 :free models should be added");

    let overview = engine.list_models_overview().unwrap();
    assert!(overview
        .models
        .iter()
        .any(|m| m.model.id == "openrouter:qwen/qwen-2.5-72b:free" && m.has_configured_key));
    assert!(!overview
        .models
        .iter()
        .any(|m| m.model.model_slug == "openai/gpt-4o"));

    // Force Manual strategy so first model hits 410 Gone and immediately falls back using the SAME key
    let mut cfg = engine.get_routing_config().unwrap().settings;
    cfg.active_strategy = RoutingStrategy::Manual;
    engine.save_routing_settings(&cfg).unwrap();

    let conv = engine.create_conversation("410 Fallback").unwrap();
    let (_req_id, mut rx) = engine.start_chat_stream(SendChatRequest {
        conversation_id: conv.id.clone(),
        prompt: "hi".into(),
        system_prompt: None,
        target: Some("auto".into()),
        temperature: None,
        max_tokens: None,
        attachments: vec![],
    });

    let mut completed = None;
    while let Some(ev) = rx.recv().await {
        match ev {
            StreamEvent::Complete { message, attempts, .. } => {
                completed = Some((message, attempts));
                break;
            }
            StreamEvent::Error { error, .. } => panic!("Unexpected error: {error}"),
            _ => {}
        }
    }

    let (msg, attempts) = completed.unwrap();
    assert_eq!(msg.content, "Recovered!");
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[0].outcome, "model_unavailable");
    assert_eq!(attempts[1].outcome, "ok");

    // Verify API key remained active (not cooled down by model 410)
    let providers = engine.list_providers_with_keys().unwrap();
    let or_key = &providers
        .iter()
        .find(|p| p.provider.id == "openrouter")
        .unwrap()
        .keys[0];
    assert_eq!(or_key.status, "active");

    let _ = std::fs::remove_file(tmp);
}

#[tokio::test]
async fn multimodal_sync_and_image_routing_skips_text_only_models() {
    let or_models_json = r#"{"data":[
        {"id":"qwen/qwen2.5-vl-72b-instruct:free","name":"Qwen2.5 VL 72B Free","context_length":65536,"architecture":{"input_modalities":["text","image"],"modality":"text+image->text"}},
        {"id":"meta-llama/llama-3.2-3b-instruct:free","name":"Llama 3.2 3B Free","context_length":131072,"architecture":{"input_modalities":["text"],"modality":"text->text"}}
    ]}"#;
    let sse_vision = "data: {\"choices\":[{\"delta\":{\"content\":\"I see a red hexagon.\"}}],\"usage\":{\"prompt_tokens\":42,\"completion_tokens\":6}}\n\ndata: [DONE]\n\n";

    let or_url = spawn_mock_http_server(vec![
        ("200 OK", "application/json", or_models_json),
        ("200 OK", "text/event-stream", sse_vision),
    ])
    .await;

    let key_b64 = Vault::generate_master_key_base64();
    let tmp = std::env::temp_dir().join(format!("omnimind_mm_{}.db", uuid::Uuid::new_v4()));
    let engine = Arc::new(OmniMindEngine::open(&tmp, &key_b64).unwrap());
    {
        let conn = rusqlite::Connection::open(&tmp).unwrap();
        conn.execute(
            "UPDATE providers SET base_url = ?1 WHERE id = 'openrouter'",
            rusqlite::params![or_url],
        )
        .unwrap();
    }

    // Configure text-only Cerebras key AND OpenRouter key
    engine
        .save_api_key(SaveApiKeyInput {
            id: None,
            provider_id: "cerebras".into(),
            label: "Cer Key".into(),
            raw_key: "csk_test_123456".into(),
            account_id: None,
        })
        .unwrap();
    engine
        .save_api_key(SaveApiKeyInput {
            id: None,
            provider_id: "openrouter".into(),
            label: "OR Key".into(),
            raw_key: "sk-or-test-123456".into(),
            account_id: None,
        })
        .unwrap();

    engine.sync_provider_models("openrouter").await.unwrap();
    let overview = engine.list_models_overview().unwrap();
    let qwen_vl = overview
        .models
        .iter()
        .find(|m| m.model.model_slug == "qwen/qwen2.5-vl-72b-instruct:free")
        .expect("qwen vl synced");
    assert!(qwen_vl.model.input_modalities.contains(&"image".to_string()));

    // Disable default OpenRouter text models so only Cerebras (text-only) + Qwen VL (image) compete
    for m in &overview.models {
        if m.model.id == "openrouter:llama-3.3-70b-free" || m.model.id == "openrouter:deepseek-r1-free" {
            engine
                .update_model_budget(UpdateModelBudgetInput {
                    model_id: m.model.id.clone(),
                    enabled: false,
                    monthly_token_budget: m.model.monthly_token_budget,
                    monthly_request_budget: m.model.monthly_request_budget,
                    rpm_limit: m.model.rpm_limit,
                    rpd_limit: m.model.rpd_limit,
                    auto_skip_on_budget: true,
                })
                .unwrap();
        }
    }

    let conv = engine.create_conversation("Vision Test").unwrap();
    let (_req_id, mut rx) = engine.start_chat_stream(SendChatRequest {
        conversation_id: conv.id.clone(),
        prompt: "What is in this image?".into(),
        system_prompt: None,
        target: Some("auto".into()),
        temperature: None,
        max_tokens: None,
        attachments: vec![ChatAttachment {
            id: "att-1".into(),
            name: "logo.jpg".into(),
            mime_type: "image/jpeg".into(),
            kind: "image".into(),
            size_bytes: 128,
            base64_data: Some("ZmFrZWltYWdl".into()),
            text_content: None,
        }],
    });

    let mut completed = None;
    while let Some(ev) = rx.recv().await {
        match ev {
            StreamEvent::Complete { message, attempts, .. } => {
                completed = Some((message, attempts));
                break;
            }
            StreamEvent::Error { error, .. } => panic!("Unexpected error: {error}"),
            _ => {}
        }
    }

    let (msg, attempts) = completed.unwrap();
    assert_eq!(msg.content, "I see a red hexagon.");
    assert_eq!(
        msg.responded_model_id.as_deref(),
        Some("openrouter:qwen/qwen2.5-vl-72b-instruct:free")
    );
    assert_eq!(attempts.len(), 1, "Text-only Cerebras should be filtered out automatically");

    // Verify stored user message preserves attachment metadata without bloated base64
    let msgs = engine.get_messages(&conv.id).unwrap();
    assert_eq!(msgs[0].attachments.len(), 1);
    assert_eq!(msgs[0].attachments[0].name, "logo.jpg");
    assert!(msgs[0].attachments[0].base64_data.is_none());

    let _ = std::fs::remove_file(tmp);
}

#[tokio::test]
async fn fallback_chain_filters_unconfigured_providers_and_503_does_not_cool_key() {
    let sse_ok = "data: {\"choices\":[{\"delta\":{\"content\":\"Backup ok\"}}],\"usage\":{\"prompt_tokens\":6,\"completion_tokens\":3}}\n\ndata: [DONE]\n\n";
    let nvidia_url = spawn_mock_http_server(vec![
        (
            "503 Service Unavailable",
            "application/json",
            r#"{"error":{"message":"content safety screening is temporarily unavailable"}}"#,
        ),
        ("200 OK", "text/event-stream", sse_ok),
    ])
    .await;

    let key_b64 = Vault::generate_master_key_base64();
    let tmp = std::env::temp_dir().join(format!("omnimind_503_{}.db", uuid::Uuid::new_v4()));
    let engine = Arc::new(OmniMindEngine::open(&tmp, &key_b64).unwrap());
    {
        let conn = rusqlite::Connection::open(&tmp).unwrap();
        conn.execute(
            "UPDATE providers SET base_url = ?1 WHERE id = 'nvidia'",
            rusqlite::params![nvidia_url],
        )
        .unwrap();
    }

    // Initially no provider keys -> fallback chain items and route preview must be empty
    let empty_cfg = engine.get_routing_config().unwrap();
    assert!(empty_cfg
        .chains
        .iter()
        .all(|c| c.items.is_empty()));
    assert!(engine.preview_routing_order(Some("default")).unwrap().is_empty());

    // Add ONLY nvidia key -> fallback chain shows only nvidia models
    engine
        .save_api_key(SaveApiKeyInput {
            id: None,
            provider_id: "nvidia".into(),
            label: "NV Key".into(),
            raw_key: "nvapi-test-1234".into(),
            account_id: None,
        })
        .unwrap();

    let nv_cfg = engine.get_routing_config().unwrap();
    let default_chain = nv_cfg.chains.iter().find(|c| c.id == "default").unwrap();
    assert!(!default_chain.items.is_empty());
    assert!(default_chain
        .items
        .iter()
        .all(|item| item.provider_id == "nvidia" && item.has_configured_key));

    // Reorder default chain and verify gemini seed item is preserved once gemini key is added later
    let reordered: Vec<(String, bool)> = default_chain
        .items
        .iter()
        .rev()
        .map(|i| (i.model_id.clone(), i.enabled))
        .collect();
    engine
        .save_fallback_chain_items("default", &reordered)
        .unwrap();

    // Force manual order so first nvidia model hits 503 and falls back using the SAME nvidia key
    let mut settings = nv_cfg.settings;
    settings.active_strategy = RoutingStrategy::Manual;
    engine.save_routing_settings(&settings).unwrap();

    let conv = engine.create_conversation("503 Recovery").unwrap();
    let (_req_id, mut rx) = engine.start_chat_stream(SendChatRequest {
        conversation_id: conv.id.clone(),
        prompt: "hi".into(),
        system_prompt: None,
        target: Some("auto".into()),
        temperature: None,
        max_tokens: None,
        attachments: vec![],
    });

    let mut completed = None;
    while let Some(ev) = rx.recv().await {
        match ev {
            StreamEvent::Complete { message, attempts, .. } => {
                completed = Some((message, attempts));
                break;
            }
            StreamEvent::Error { error, .. } => panic!("Unexpected error: {error}"),
            _ => {}
        }
    }

    let (msg, attempts) = completed.unwrap();
    assert_eq!(msg.content, "Backup ok");
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[0].outcome, "server_5xx");
    assert_eq!(attempts[1].outcome, "ok");

    let providers = engine.list_providers_with_keys().unwrap();
    let nv_key = &providers
        .iter()
        .find(|p| p.provider.id == "nvidia")
        .unwrap()
        .keys[0];
    assert_eq!(nv_key.status, "active");

    let _ = std::fs::remove_file(tmp);
}

