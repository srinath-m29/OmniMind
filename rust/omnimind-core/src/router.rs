use std::collections::HashMap;
use std::time::Instant;

use chrono::Utc;
use tokio::sync::{mpsc, watch};
use uuid::Uuid;

use crate::db::{Database, DecryptedKey};
use crate::error::{OmniError, Result};
use crate::providers::{stream_completion, ProviderCallParams, ProviderMessage};
use crate::quota::QuotaManager;
use crate::types::{
    AttemptLogEntry, ChatMessage, ModelWithBudget, RequestLogEntry, RouteCandidatePreview,
    RoutingSettings, RoutingStrategy, SendChatRequest, StreamEvent,
};
use crate::vault::Vault;

pub fn score_candidate(
    strategy: RoutingStrategy,
    item: &ModelWithBudget,
    chain_position: usize,
    budget_pct: f64,
    soft_cap_pct: u8,
) -> f64 {
    if strategy == RoutingStrategy::Manual {
        return 10_000.0 - (chain_position as f64);
    }

    let reliability = (item.success_rate * 100.0).clamp(0.0, 100.0);
    let measured_speed = if item.avg_ttft_ms > 0.0 {
        (100.0 - (item.avg_ttft_ms / 40.0)).clamp(10.0, 100.0)
    } else {
        item.model.speed_tier as f64
    };
    let speed = 0.6 * (item.model.speed_tier as f64) + 0.4 * measured_speed;
    let intelligence = item.model.capability_tier as f64;

    let penalty = if budget_pct >= soft_cap_pct as f64 {
        ((budget_pct - soft_cap_pct as f64) * 2.5).min(25.0)
    } else {
        0.0
    };

    let base = match strategy {
        RoutingStrategy::Balanced => 0.50 * reliability + 0.25 * speed + 0.25 * intelligence,
        RoutingStrategy::Fastest => 0.70 * speed + 0.20 * reliability + 0.10 * intelligence,
        RoutingStrategy::Smartest => 0.70 * intelligence + 0.20 * reliability + 0.10 * speed,
        RoutingStrategy::MostReliable => 0.75 * reliability + 0.15 * speed + 0.10 * intelligence,
        RoutingStrategy::Manual => unreachable!(),
    };
    (base - penalty).max(0.0)
}

pub fn preview_route_order(
    db: &Database,
    quota: &QuotaManager,
    chain_id_override: Option<&str>,
) -> Result<Vec<RouteCandidatePreview>> {
    let snapshot = db.get_routing_config_snapshot()?;
    let settings = snapshot.settings;
    let chain_id = chain_id_override.unwrap_or(&settings.active_chain_id);
    let month_key = QuotaManager::current_month_key(settings.billing_cycle_day);
    let date_key = QuotaManager::current_date_key();
    let overview = db.list_models_overview(&month_key, &date_key)?;

    let model_map: HashMap<String, ModelWithBudget> = overview
        .models
        .into_iter()
        .map(|m| (m.model.id.clone(), m))
        .collect();

    let chain = snapshot
        .chains
        .iter()
        .find(|c| c.id == chain_id)
        .or_else(|| snapshot.chains.first())
        .ok_or_else(|| OmniError::NotFound("No fallback chains configured".into()))?;

    let mut previews = Vec::new();
    for (idx, item) in chain.items.iter().enumerate() {
        let Some(model_wb) = model_map.get(&item.model_id) else {
            continue;
        };
        let (within_limits, budget_pct, limit_reason) = quota.check_budget_and_limits(model_wb);

        let skip_reason = if !item.enabled {
            Some("Disabled in fallback chain".into())
        } else if !model_wb.model.enabled {
            Some("Model globally disabled".into())
        } else if !model_wb.has_active_key {
            Some("No active API key (missing or in cooldown)".into())
        } else if !within_limits {
            limit_reason
        } else {
            None
        };

        let eligible = skip_reason.is_none();
        let score = score_candidate(
            settings.active_strategy,
            model_wb,
            idx,
            budget_pct,
            settings.budget_soft_cap_pct,
        );

        previews.push(RouteCandidatePreview {
            rank: 0,
            model_id: model_wb.model.id.clone(),
            display_name: model_wb.model.display_name.clone(),
            provider_id: model_wb.model.provider_id.clone(),
            provider_name: model_wb.model.provider_name.clone(),
            score,
            eligible,
            skip_reason,
            budget_pct_used: budget_pct,
            success_rate: model_wb.success_rate,
            avg_ttft_ms: model_wb.avg_ttft_ms,
        });
    }

    previews.sort_by(|a, b| {
        b.eligible
            .cmp(&a.eligible)
            .then_with(|| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal))
    });

    for (i, p) in previews.iter_mut().enumerate() {
        p.rank = i + 1;
    }

    Ok(previews)
}

#[allow(clippy::too_many_arguments)]
pub async fn execute_chat(
    request_id: String,
    db: &Database,
    vault: &Vault,
    quota: &QuotaManager,
    client: &reqwest::Client,
    req: SendChatRequest,
    event_tx: mpsc::UnboundedSender<StreamEvent>,
    mut cancel_rx: watch::Receiver<bool>,
) {
    let overall_started = Instant::now();
    let now_ts = Utc::now().timestamp();

    let settings = match db.get_routing_settings() {
        Ok(s) => s,
        Err(e) => {
            let _ = event_tx.send(StreamEvent::Error {
                request_id,
                error: e.to_string(),
                attempts: vec![],
            });
            return;
        }
    };

    let month_key = QuotaManager::current_month_key(settings.billing_cycle_day);
    let date_key = QuotaManager::current_date_key();

    if let Err(e) = db.ensure_conversation(&req.conversation_id, &req.prompt) {
        let _ = event_tx.send(StreamEvent::Error {
            request_id,
            error: e.to_string(),
            attempts: vec![],
        });
        return;
    }

    let mut persisted_attachments = req.attachments.clone();
    for att in &mut persisted_attachments {
        att.base64_data = None;
    }

    // Persist user prompt immediately
    let user_msg = ChatMessage {
        id: Uuid::new_v4().to_string(),
        conversation_id: req.conversation_id.clone(),
        role: "user".into(),
        content: req.prompt.clone(),
        created_at: now_ts,
        attachments: persisted_attachments,
        request_log_id: None,
        responded_model_id: None,
        responded_model_name: None,
        responded_provider_name: None,
        latency_ms: None,
        ttft_ms: None,
        tokens_in: None,
        tokens_out: None,
        fallback_count: None,
    };
    if let Err(e) = db.save_message(&user_msg) {
        let _ = event_tx.send(StreamEvent::Error {
            request_id,
            error: e.to_string(),
            attempts: vec![],
        });
        return;
    }

    let history = db.get_messages(&req.conversation_id).unwrap_or_default();
    let mut provider_messages: Vec<ProviderMessage> = Vec::new();
    if let Some(sys) = req.system_prompt.as_deref().filter(|s| !s.trim().is_empty()) {
        provider_messages.push(ProviderMessage {
            role: "system".into(),
            content: sys.trim().to_string(),
            attachments: vec![],
        });
    }
    let start_idx = history.len().saturating_sub(24);
    let last_idx = history.len().saturating_sub(1);
    for (idx, msg) in history[start_idx..].iter().enumerate() {
        let is_current_user = start_idx + idx == last_idx && msg.id == user_msg.id;
        provider_messages.push(ProviderMessage {
            role: msg.role.clone(),
            content: msg.content.clone(),
            attachments: if is_current_user {
                req.attachments.clone()
            } else {
                msg.attachments.clone()
            },
        });
    }

    let mut required_modalities: Vec<String> = Vec::new();
    for att in &req.attachments {
        if matches!(att.kind.as_str(), "image" | "file" | "audio" | "video")
            && !required_modalities.iter().any(|m| m == &att.kind)
        {
            required_modalities.push(att.kind.clone());
        }
    }

    let (chain_id_label, candidates) = match resolve_candidates(
        db,
        quota,
        &settings,
        req.target.as_deref(),
        &required_modalities,
        &month_key,
        &date_key,
    ) {
        Ok(res) => res,
        Err(e) => {
            record_and_emit_failure(
                db,
                &request_id,
                &req,
                &settings,
                "none",
                &month_key,
                overall_started.elapsed().as_millis() as u64,
                vec![],
                e.to_string(),
                &event_tx,
            );
            return;
        }
    };

    if candidates.is_empty() {
        let err_msg = if !required_modalities.is_empty() {
            format!(
                "No active configured model supports {} input. Connect Google Gemini or enable a model marked with {} support in Models.",
                required_modalities.join("/"),
                required_modalities.join("/")
            )
        } else {
            "No eligible models with active API keys and available monthly quota. Add a provider API key in Keys first.".into()
        };
        record_and_emit_failure(
            db,
            &request_id,
            &req,
            &settings,
            &chain_id_label,
            &month_key,
            overall_started.elapsed().as_millis() as u64,
            vec![],
            err_msg,
            &event_tx,
        );
        return;
    }

    let mut attempts: Vec<AttemptLogEntry> = Vec::new();
    let mut attempt_counter: u32 = 0;
    let max_hops = if req.target.as_deref().is_some_and(|t| t.starts_with("model:")) {
        1
    } else {
        settings.max_fallback_hops.max(1) as usize
    };

    for candidate in candidates.into_iter().take(max_hops) {
        if *cancel_rx.borrow() {
            record_and_emit_failure(
                db,
                &request_id,
                &req,
                &settings,
                &chain_id_label,
                &month_key,
                overall_started.elapsed().as_millis() as u64,
                attempts,
                "Cancelled by user".into(),
                &event_tx,
            );
            return;
        }

        let provider = match db.get_provider(&candidate.model.provider_id) {
            Ok(p) => p,
            Err(_) => continue,
        };
        let keys: Vec<DecryptedKey> = db
            .list_decrypted_keys_for_provider(vault, &provider.id)
            .unwrap_or_default()
            .into_iter()
            .filter(|k| k.cooldown_until.is_none_or(|cd| cd <= Utc::now().timestamp()))
            .collect();

        if keys.is_empty() {
            continue;
        }

        for key in keys {
            if *cancel_rx.borrow() {
                break;
            }
            attempt_counter += 1;

            let _ = event_tx.send(StreamEvent::RoutingAttempt {
                request_id: request_id.clone(),
                attempt_index: attempt_counter,
                model_id: candidate.model.id.clone(),
                model_name: candidate.model.display_name.clone(),
                provider_name: provider.name.clone(),
                status: "trying".into(),
                detail: None,
            });

            let (delta_tx, mut delta_rx) = mpsc::unbounded_channel::<String>();
            let call_params = ProviderCallParams {
                provider: provider.clone(),
                model_slug: candidate.model.model_slug.clone(),
                api_key: key.raw_key.clone(),
                account_id: key.account_id.clone(),
                messages: provider_messages.clone(),
                temperature: req.temperature,
                max_tokens: req.max_tokens,
            };

            let req_id_clone = request_id.clone();
            let event_tx_clone = event_tx.clone();
            let forward_handle = tokio::spawn(async move {
                while let Some(delta) = delta_rx.recv().await {
                    let _ = event_tx_clone.send(StreamEvent::Token {
                        request_id: req_id_clone.clone(),
                        delta,
                    });
                }
            });

            let call_fut = stream_completion(client, call_params, delta_tx);
            let result = tokio::select! {
                res = call_fut => Some(res),
                _ = cancel_rx.wait_for(|v| *v) => None,
            };
            let _ = forward_handle.await;

            let Some(res) = result else {
                record_and_emit_failure(
                    db,
                    &request_id,
                    &req,
                    &settings,
                    &chain_id_label,
                    &month_key,
                    overall_started.elapsed().as_millis() as u64,
                    attempts,
                    "Cancelled by user".into(),
                    &event_tx,
                );
                return;
            };

            match res {
                Ok(completion) => {
                    let _ = db.mark_key_success(&key.id);
                    let _ = db.record_usage(
                        &candidate.model.id,
                        &month_key,
                        &date_key,
                        completion.tokens_in,
                        completion.tokens_out,
                        true,
                    );
                    quota.record_sliding_window(
                        &candidate.model.id,
                        completion.tokens_in + completion.tokens_out,
                    );

                    attempts.push(AttemptLogEntry {
                        attempt_index: attempt_counter,
                        model_id: candidate.model.id.clone(),
                        model_name: candidate.model.display_name.clone(),
                        provider_id: provider.id.clone(),
                        provider_name: provider.name.clone(),
                        key_id: key.id.clone(),
                        outcome: "ok".into(),
                        http_status: Some(200),
                        latency_ms: completion.total_ms,
                        ttft_ms: Some(completion.ttft_ms),
                        error_summary: None,
                    });

                    let fallback_count = attempt_counter.saturating_sub(1);
                    let total_latency = overall_started.elapsed().as_millis() as u64;

                    let log = RequestLogEntry {
                        id: request_id.clone(),
                        conversation_id: req.conversation_id.clone(),
                        prompt_preview: req.prompt.chars().take(120).collect(),
                        strategy_used: settings.active_strategy.as_str().to_string(),
                        chain_id: chain_id_label.clone(),
                        status: "ok".into(),
                        winning_model_id: Some(candidate.model.id.clone()),
                        winning_model_name: Some(candidate.model.display_name.clone()),
                        winning_provider_name: Some(provider.name.clone()),
                        total_latency_ms: total_latency,
                        ttft_ms: Some(completion.ttft_ms),
                        tokens_in: completion.tokens_in,
                        tokens_out: completion.tokens_out,
                        fallback_count,
                        created_at: Utc::now().timestamp(),
                        attempts: attempts.clone(),
                    };
                    let _ = db.insert_request_log(&log, &month_key, Some(&provider.id));

                    let assistant_msg = ChatMessage {
                        id: Uuid::new_v4().to_string(),
                        conversation_id: req.conversation_id.clone(),
                        role: "assistant".into(),
                        content: completion.full_text,
                        created_at: Utc::now().timestamp(),
                        attachments: vec![],
                        request_log_id: Some(request_id.clone()),
                        responded_model_id: Some(candidate.model.id.clone()),
                        responded_model_name: Some(candidate.model.display_name.clone()),
                        responded_provider_name: Some(provider.name.clone()),
                        latency_ms: Some(total_latency),
                        ttft_ms: Some(completion.ttft_ms),
                        tokens_in: Some(completion.tokens_in),
                        tokens_out: Some(completion.tokens_out),
                        fallback_count: Some(fallback_count),
                    };
                    let _ = db.save_message(&assistant_msg);

                    let _ = event_tx.send(StreamEvent::Complete {
                        request_id,
                        message: assistant_msg,
                        attempts,
                    });
                    return;
                }
                Err(fail) => {
                    let _ = db.record_usage(&candidate.model.id, &month_key, &date_key, 0, 0, false);
                    let is_model_eol = matches!(fail.http_status, Some(404) | Some(410));
                    let is_payload_error = matches!(fail.http_status, Some(400) | Some(422));
                    let should_cooldown_key =
                        fail.outcome == "auth_error" || fail.outcome == "rate_limit_429";
                    let outcome = if is_model_eol {
                        "model_unavailable".to_string()
                    } else {
                        fail.outcome.clone()
                    };

                    if is_model_eol {
                        // Model is missing/EOL on upstream provider; disable just this model without cooling down the key.
                        let _ = db.disable_model(&candidate.model.id);
                    } else if should_cooldown_key {
                        let cd_secs = QuotaManager::compute_cooldown_secs(
                            settings.base_cooldown_secs,
                            key.consecutive_failures,
                            fail.retry_after_secs,
                        );
                        let status_label = if fail.outcome == "auth_error" {
                            "invalid"
                        } else {
                            "cooldown"
                        };
                        let _ = db.mark_key_cooldown(&key.id, cd_secs, status_label, &fail.message);
                    }

                    let _ = event_tx.send(StreamEvent::RoutingAttempt {
                        request_id: request_id.clone(),
                        attempt_index: attempt_counter,
                        model_id: candidate.model.id.clone(),
                        model_name: candidate.model.display_name.clone(),
                        provider_name: provider.name.clone(),
                        status: outcome.clone(),
                        detail: Some(fail.message.clone()),
                    });

                    attempts.push(AttemptLogEntry {
                        attempt_index: attempt_counter,
                        model_id: candidate.model.id.clone(),
                        model_name: candidate.model.display_name.clone(),
                        provider_id: provider.id.clone(),
                        provider_name: provider.name.clone(),
                        key_id: key.id.clone(),
                        outcome,
                        http_status: fail.http_status,
                        latency_ms: fail.latency_ms,
                        ttft_ms: None,
                        error_summary: Some(fail.message),
                    });

                    if is_model_eol || is_payload_error || !should_cooldown_key {
                        break;
                    }
                }
            }
        }
    }

    let summary = attempts
        .last()
        .and_then(|a| a.error_summary.clone())
        .unwrap_or_else(|| "All candidate models failed".into());
    record_and_emit_failure(
        db,
        &request_id,
        &req,
        &settings,
        &chain_id_label,
        &month_key,
        overall_started.elapsed().as_millis() as u64,
        attempts,
        summary,
        &event_tx,
    );
}

fn supports_required_modalities(m: &ModelWithBudget, required: &[String]) -> bool {
    required
        .iter()
        .all(|req| m.model.input_modalities.iter().any(|has| has == req))
}

fn resolve_candidates(
    db: &Database,
    quota: &QuotaManager,
    settings: &RoutingSettings,
    target: Option<&str>,
    required_modalities: &[String],
    month_key: &str,
    date_key: &str,
) -> Result<(String, Vec<ModelWithBudget>)> {
    let overview = db.list_models_overview(month_key, date_key)?;
    let model_map: HashMap<String, ModelWithBudget> = overview
        .models
        .into_iter()
        .map(|m| (m.model.id.clone(), m))
        .collect();

    if let Some(pinned) = target.and_then(|t| t.strip_prefix("model:")) {
        let Some(m) = model_map.get(pinned).cloned() else {
            return Err(OmniError::NotFound(format!("Model {pinned} not found")));
        };
        let (ok, _, reason) = quota.check_budget_and_limits(&m);
        if !m.model.enabled {
            return Err(OmniError::Validation(format!(
                "{} is disabled",
                m.model.display_name
            )));
        }
        if !m.has_active_key {
            return Err(OmniError::Validation(format!(
                "No active API key for {}",
                m.model.provider_name
            )));
        }
        if !ok {
            return Err(OmniError::Validation(
                reason.unwrap_or_else(|| "Quota limit reached".into()),
            ));
        }
        return Ok((format!("pinned:{pinned}"), vec![m]));
    }

    let chain_id = target
        .and_then(|t| t.strip_prefix("chain:"))
        .unwrap_or(&settings.active_chain_id)
        .to_string();

    let snapshot = db.get_routing_config_snapshot()?;
    let chain = snapshot
        .chains
        .iter()
        .find(|c| c.id == chain_id)
        .or_else(|| snapshot.chains.first())
        .ok_or_else(|| OmniError::NotFound("No fallback chains configured".into()))?;

    let mut scored: Vec<(f64, ModelWithBudget)> = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();
    for (idx, item) in chain.items.iter().enumerate() {
        seen_ids.insert(item.model_id.clone());
        if !item.enabled {
            continue;
        }
        let Some(m) = model_map.get(&item.model_id) else {
            continue;
        };
        if !m.model.enabled || !m.has_active_key {
            continue;
        }
        if !supports_required_modalities(m, required_modalities) {
            continue;
        }
        let (within_limits, budget_pct, _) = quota.check_budget_and_limits(m);
        if !within_limits {
            continue;
        }
        let sc = score_candidate(
            settings.active_strategy,
            m,
            idx,
            budget_pct,
            settings.budget_soft_cap_pct,
        );
        scored.push((sc, m.clone()));
    }

    // Also include any other enabled+keyed models (e.g. synced models) when using the default chain
    if chain.id == "default" {
        let mut extra_pos = chain.items.len();
        for m in model_map.values() {
            if seen_ids.contains(&m.model.id) || !m.model.enabled || !m.has_active_key {
                continue;
            }
            if !supports_required_modalities(m, required_modalities) {
                continue;
            }
            let (within_limits, budget_pct, _) = quota.check_budget_and_limits(m);
            if !within_limits {
                continue;
            }
            let sc = score_candidate(
                settings.active_strategy,
                m,
                extra_pos,
                budget_pct,
                settings.budget_soft_cap_pct,
            );
            extra_pos += 1;
            scored.push((sc, m.clone()));
        }
    }

    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    Ok((chain.id.clone(), scored.into_iter().map(|(_, m)| m).collect()))
}

#[allow(clippy::too_many_arguments)]
fn record_and_emit_failure(
    db: &Database,
    request_id: &str,
    req: &SendChatRequest,
    settings: &RoutingSettings,
    chain_id: &str,
    month_key: &str,
    total_latency_ms: u64,
    attempts: Vec<AttemptLogEntry>,
    error: String,
    event_tx: &mpsc::UnboundedSender<StreamEvent>,
) {
    let log = RequestLogEntry {
        id: request_id.to_string(),
        conversation_id: req.conversation_id.clone(),
        prompt_preview: req.prompt.chars().take(120).collect(),
        strategy_used: settings.active_strategy.as_str().to_string(),
        chain_id: chain_id.to_string(),
        status: "failed".into(),
        winning_model_id: None,
        winning_model_name: None,
        winning_provider_name: None,
        total_latency_ms,
        ttft_ms: None,
        tokens_in: 0,
        tokens_out: 0,
        fallback_count: attempts.len().saturating_sub(1) as u32,
        created_at: Utc::now().timestamp(),
        attempts: attempts.clone(),
    };
    let _ = db.insert_request_log(&log, month_key, None);
    let _ = event_tx.send(StreamEvent::Error {
        request_id: request_id.to_string(),
        error,
        attempts,
    });
}
