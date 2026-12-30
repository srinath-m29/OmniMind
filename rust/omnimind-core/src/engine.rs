use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::{mpsc, watch};
use uuid::Uuid;

use crate::db::Database;
use crate::error::Result;
use crate::providers::{fetch_available_models, test_provider_key};
use crate::quota::QuotaManager;
use crate::router::{execute_chat, preview_route_order};
use crate::types::{
    AddCustomModelInput, AnalysisSummary, ApiKeySummary, ChatMessage, Conversation, KeyTestResult,
    ModelConfig, ModelSyncResult, ModelsOverview, ProviderWithKeys, RequestLogEntry,
    RouteCandidatePreview, RoutingConfigSnapshot, RoutingSettings, SaveApiKeyInput,
    SendChatRequest, StreamEvent, UpdateModelBudgetInput,
};
use crate::vault::Vault;

pub struct OmniMindEngine {
    db: Arc<Database>,
    vault: Vault,
    quota: Arc<QuotaManager>,
    client: reqwest::Client,
    active_cancels: Arc<Mutex<HashMap<String, watch::Sender<bool>>>>,
}

impl OmniMindEngine {
    pub fn open<P: AsRef<Path>>(db_path: P, master_key_b64: &str) -> Result<Self> {
        let db = Arc::new(Database::open(db_path)?);
        let vault = Vault::from_base64(master_key_b64)?;
        Ok(Self::from_parts(db, vault))
    }

    pub fn open_in_memory(master_key_b64: &str) -> Result<Self> {
        let db = Arc::new(Database::open_in_memory()?);
        let vault = Vault::from_base64(master_key_b64)?;
        Ok(Self::from_parts(db, vault))
    }

    fn from_parts(db: Arc<Database>, vault: Vault) -> Self {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(30))
            .build()
            .expect("reqwest client build");
        Self {
            db,
            vault,
            quota: Arc::new(QuotaManager::new()),
            client,
            active_cancels: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn list_providers_with_keys(&self) -> Result<Vec<ProviderWithKeys>> {
        self.db.list_providers_with_keys()
    }

    pub fn save_api_key(&self, input: SaveApiKeyInput) -> Result<ApiKeySummary> {
        self.db.save_api_key(&self.vault, input)
    }

    pub fn delete_api_key(&self, key_id: &str) -> Result<()> {
        self.db.delete_api_key(key_id)
    }

    pub async fn test_api_key(&self, key_id: &str) -> Result<KeyTestResult> {
        let key = self.db.get_decrypted_key(&self.vault, key_id)?;
        let provider = self.db.get_provider(&key.provider_id)?;
        let month_key = self.active_month_key()?;
        let date_key = QuotaManager::current_date_key();
        let overview = self.db.list_models_overview(&month_key, &date_key)?;
        let sample_slug = overview
            .models
            .into_iter()
            .find(|m| m.model.provider_id == provider.id)
            .map(|m| m.model.model_slug)
            .unwrap_or_default();

        let (ok, http_status, latency_ms, message) = test_provider_key(
            &self.client,
            &provider,
            &key.raw_key,
            key.account_id.as_deref(),
            &sample_slug,
        )
        .await;

        if ok {
            let _ = self.db.mark_key_success(key_id);
        } else if http_status == Some(401) || http_status == Some(403) {
            let _ = self.db.mark_key_cooldown(key_id, 300, "invalid", &message);
        }

        Ok(KeyTestResult {
            key_id: key_id.to_string(),
            ok,
            http_status,
            latency_ms,
            message,
        })
    }

    pub fn list_models_overview(&self) -> Result<ModelsOverview> {
        let month_key = self.active_month_key()?;
        let date_key = QuotaManager::current_date_key();
        self.db.list_models_overview(&month_key, &date_key)
    }

    pub fn update_model_budget(&self, input: UpdateModelBudgetInput) -> Result<()> {
        self.db.update_model_budget(input)
    }

    pub fn add_custom_model(&self, input: AddCustomModelInput) -> Result<ModelConfig> {
        self.db.add_custom_model(input)
    }

    pub async fn sync_provider_models(&self, provider_id: &str) -> Result<ModelSyncResult> {
        let provider = self.db.get_provider(provider_id)?;
        let keys = self
            .db
            .list_decrypted_keys_for_provider(&self.vault, provider_id)?;
        let Some(first_key) = keys.first() else {
            return Ok(ModelSyncResult {
                provider_id: provider.id,
                provider_name: provider.name,
                added_count: 0,
                total_models: 0,
                message: "No API key configured".into(),
            });
        };

        match fetch_available_models(
            &self.client,
            &provider,
            &first_key.raw_key,
            first_key.account_id.as_deref(),
        )
        .await
        {
            Ok(discovered) if !discovered.is_empty() => {
                let (added_count, total_models) =
                    self.db.upsert_discovered_models(provider_id, &discovered)?;
                Ok(ModelSyncResult {
                    provider_id: provider.id,
                    provider_name: provider.name,
                    added_count,
                    total_models,
                    message: format!("Synced {} models ({} new)", total_models, added_count),
                })
            }
            Ok(_) => Ok(ModelSyncResult {
                provider_id: provider.id,
                provider_name: provider.name,
                added_count: 0,
                total_models: 0,
                message: "No additional chat models returned; using curated defaults".into(),
            }),
            Err(err) => Ok(ModelSyncResult {
                provider_id: provider.id,
                provider_name: provider.name,
                added_count: 0,
                total_models: 0,
                message: format!("Sync skipped: {err}"),
            }),
        }
    }

    pub async fn sync_all_configured_models(&self) -> Result<Vec<ModelSyncResult>> {
        let providers = self.db.list_providers_with_keys()?;
        let mut results = Vec::new();
        for p in providers {
            if !p.keys.is_empty() {
                results.push(self.sync_provider_models(&p.provider.id).await?);
            }
        }
        Ok(results)
    }

    pub fn get_routing_config(&self) -> Result<RoutingConfigSnapshot> {
        self.db.get_routing_config_snapshot()
    }

    pub fn save_routing_settings(&self, settings: &RoutingSettings) -> Result<()> {
        self.db.save_routing_settings(settings)
    }

    pub fn save_fallback_chain_items(
        &self,
        chain_id: &str,
        items: &[(String, bool)],
    ) -> Result<()> {
        self.db.save_fallback_chain_items(chain_id, items)
    }

    pub fn preview_routing_order(
        &self,
        chain_id: Option<&str>,
    ) -> Result<Vec<RouteCandidatePreview>> {
        preview_route_order(&self.db, &self.quota, chain_id)
    }

    pub fn create_conversation(&self, title: &str) -> Result<Conversation> {
        self.db.create_conversation(title)
    }

    pub fn list_conversations(&self) -> Result<Vec<Conversation>> {
        self.db.list_conversations()
    }

    pub fn delete_conversation(&self, conv_id: &str) -> Result<()> {
        self.db.delete_conversation(conv_id)
    }

    pub fn update_conversation_title(&self, conv_id: &str, title: &str) -> Result<()> {
        self.db.update_conversation_title(conv_id, title)
    }

    pub fn get_messages(&self, conv_id: &str) -> Result<Vec<ChatMessage>> {
        self.db.get_messages(conv_id)
    }

    pub fn start_chat_stream(
        self: &Arc<Self>,
        req: SendChatRequest,
    ) -> (String, mpsc::UnboundedReceiver<StreamEvent>) {
        let request_id = Uuid::new_v4().to_string();
        let (event_tx, event_rx) = mpsc::unbounded_channel();
        let (cancel_tx, cancel_rx) = watch::channel(false);

        {
            let mut map = self
                .active_cancels
                .lock()
                .expect("active_cancels mutex poisoned");
            map.insert(request_id.clone(), cancel_tx);
        }

        let engine = Arc::clone(self);
        let req_id_for_task = request_id.clone();
        tokio::spawn(async move {
            execute_chat(
                req_id_for_task.clone(),
                &engine.db,
                &engine.vault,
                &engine.quota,
                &engine.client,
                req,
                event_tx,
                cancel_rx,
            )
            .await;

            let mut map = engine
                .active_cancels
                .lock()
                .expect("active_cancels mutex poisoned");
            map.remove(&req_id_for_task);
        });

        (request_id, event_rx)
    }

    pub fn cancel_request(&self, request_id: &str) {
        let map = self
            .active_cancels
            .lock()
            .expect("active_cancels mutex poisoned");
        if let Some(tx) = map.get(request_id) {
            let _ = tx.send(true);
        }
    }

    pub fn get_analysis_summary(&self, month_key: Option<&str>) -> Result<AnalysisSummary> {
        let resolved = match month_key {
            Some(m) if !m.trim().is_empty() => m.to_string(),
            _ => self.active_month_key()?,
        };
        self.db.get_analysis_summary(&resolved)
    }

    pub fn get_request_logs(&self, limit: usize, offset: usize) -> Result<Vec<RequestLogEntry>> {
        self.db.get_request_logs(limit, offset)
    }

    pub fn active_month_key(&self) -> Result<String> {
        let settings = self.db.get_routing_settings()?;
        Ok(QuotaManager::current_month_key(settings.billing_cycle_day))
    }

    pub fn db(&self) -> &Database {
        &self.db
    }
}
