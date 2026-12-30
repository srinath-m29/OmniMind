use std::path::Path;
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::catalog::{default_chains, default_models, default_providers};
use crate::error::{OmniError, Result};
use crate::providers::infer_input_modalities;
use crate::types::{
    AdapterKind, AddCustomModelInput, AnalysisSummary, ApiKeySummary, AttemptLogEntry,
    ChatAttachment, ChatMessage, Conversation, FallbackChain, FallbackChainItem, GlobalMonthlyQuota,
    ModelConfig, ModelShareStat, ModelWithBudget, ModelsOverview, Provider, ProviderShareStat,
    ProviderWithKeys, RequestLogEntry, RoutingConfigSnapshot, RoutingSettings, RoutingStrategy,
    SaveApiKeyInput, UpdateModelBudgetInput,
};
use crate::vault::Vault;

#[derive(Debug, Clone)]
pub struct DecryptedKey {
    pub id: String,
    pub provider_id: String,
    pub label: String,
    pub raw_key: String,
    pub account_id: Option<String>,
    pub cooldown_until: Option<i64>,
    pub consecutive_failures: u32,
}

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        let conn = Connection::open(path)?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        db.seed_defaults()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        db.seed_defaults()?;
        Ok(db)
    }

    fn lock_conn(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().expect("database mutex poisoned")
    }

    fn init_schema(&self) -> Result<()> {
        let conn = self.lock_conn();
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS providers (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                base_url TEXT NOT NULL,
                adapter_kind TEXT NOT NULL,
                requires_account_id INTEGER NOT NULL DEFAULT 0,
                docs_url TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1
            );

            CREATE TABLE IF NOT EXISTS api_keys (
                id TEXT PRIMARY KEY,
                provider_id TEXT NOT NULL REFERENCES providers(id) ON DELETE CASCADE,
                label TEXT NOT NULL,
                encrypted_key TEXT NOT NULL,
                nonce TEXT NOT NULL,
                masked_key TEXT NOT NULL,
                account_id TEXT,
                status TEXT NOT NULL DEFAULT 'active',
                cooldown_until INTEGER,
                consecutive_failures INTEGER NOT NULL DEFAULT 0,
                last_error TEXT,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS models (
                id TEXT PRIMARY KEY,
                provider_id TEXT NOT NULL REFERENCES providers(id) ON DELETE CASCADE,
                model_slug TEXT NOT NULL,
                display_name TEXT NOT NULL,
                context_window INTEGER NOT NULL,
                capability_tier INTEGER NOT NULL,
                speed_tier INTEGER NOT NULL,
                tags_json TEXT NOT NULL,
                input_modalities_json TEXT NOT NULL DEFAULT '[\"text\"]',
                enabled INTEGER NOT NULL DEFAULT 1,
                monthly_token_budget INTEGER NOT NULL,
                monthly_request_budget INTEGER NOT NULL,
                rpm_limit INTEGER NOT NULL,
                rpd_limit INTEGER NOT NULL,
                tpm_limit INTEGER NOT NULL,
                tpd_limit INTEGER NOT NULL,
                auto_skip_on_budget INTEGER NOT NULL DEFAULT 1
            );

            CREATE TABLE IF NOT EXISTS usage_monthly (
                model_id TEXT NOT NULL REFERENCES models(id) ON DELETE CASCADE,
                month_key TEXT NOT NULL,
                tokens_in INTEGER NOT NULL DEFAULT 0,
                tokens_out INTEGER NOT NULL DEFAULT 0,
                requests_ok INTEGER NOT NULL DEFAULT 0,
                requests_err INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (model_id, month_key)
            );

            CREATE TABLE IF NOT EXISTS usage_daily_windows (
                model_id TEXT NOT NULL REFERENCES models(id) ON DELETE CASCADE,
                date_key TEXT NOT NULL,
                requests_today INTEGER NOT NULL DEFAULT 0,
                tokens_today INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (model_id, date_key)
            );

            CREATE TABLE IF NOT EXISTS routing_settings (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                active_strategy TEXT NOT NULL DEFAULT 'balanced',
                active_chain_id TEXT NOT NULL DEFAULT 'default',
                max_fallback_hops INTEGER NOT NULL DEFAULT 5,
                base_cooldown_secs INTEGER NOT NULL DEFAULT 30,
                budget_soft_cap_pct INTEGER NOT NULL DEFAULT 90,
                billing_cycle_day INTEGER NOT NULL DEFAULT 1
            );

            CREATE TABLE IF NOT EXISTS fallback_chains (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS fallback_chain_items (
                chain_id TEXT NOT NULL REFERENCES fallback_chains(id) ON DELETE CASCADE,
                model_id TEXT NOT NULL REFERENCES models(id) ON DELETE CASCADE,
                position INTEGER NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                PRIMARY KEY (chain_id, model_id)
            );

            CREATE TABLE IF NOT EXISTS conversations (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS messages (
                id TEXT PRIMARY KEY,
                conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                attachments_json TEXT NOT NULL DEFAULT '[]',
                request_log_id TEXT,
                responded_model_id TEXT,
                responded_model_name TEXT,
                responded_provider_name TEXT,
                latency_ms INTEGER,
                ttft_ms INTEGER,
                tokens_in INTEGER,
                tokens_out INTEGER,
                fallback_count INTEGER
            );

            CREATE TABLE IF NOT EXISTS request_logs (
                id TEXT PRIMARY KEY,
                conversation_id TEXT NOT NULL,
                prompt_preview TEXT NOT NULL,
                strategy_used TEXT NOT NULL,
                chain_id TEXT NOT NULL,
                month_key TEXT NOT NULL,
                status TEXT NOT NULL,
                winning_model_id TEXT,
                winning_model_name TEXT,
                winning_provider_id TEXT,
                winning_provider_name TEXT,
                total_latency_ms INTEGER NOT NULL DEFAULT 0,
                ttft_ms INTEGER,
                tokens_in INTEGER NOT NULL DEFAULT 0,
                tokens_out INTEGER NOT NULL DEFAULT 0,
                fallback_count INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS request_attempts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                request_log_id TEXT NOT NULL REFERENCES request_logs(id) ON DELETE CASCADE,
                attempt_index INTEGER NOT NULL,
                model_id TEXT NOT NULL,
                model_name TEXT NOT NULL,
                provider_id TEXT NOT NULL,
                provider_name TEXT NOT NULL,
                key_id TEXT NOT NULL,
                outcome TEXT NOT NULL,
                http_status INTEGER,
                latency_ms INTEGER NOT NULL DEFAULT 0,
                ttft_ms INTEGER,
                error_summary TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_messages_conv ON messages(conversation_id, created_at);
            CREATE INDEX IF NOT EXISTS idx_req_logs_month ON request_logs(month_key, created_at DESC);
            CREATE INDEX IF NOT EXISTS idx_req_attempts_log ON request_attempts(request_log_id, attempt_index);
            ",
        )?;
        Self::ensure_column(&conn, "models", "input_modalities_json", "TEXT NOT NULL DEFAULT '[\"text\"]'")?;
        Self::ensure_column(&conn, "messages", "attachments_json", "TEXT NOT NULL DEFAULT '[]'")?;
        Ok(())
    }

    fn ensure_column(conn: &Connection, table: &str, column: &str, col_def: &str) -> Result<()> {
        let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let exists = stmt
            .query_map([], |r| r.get::<_, String>(1))?
            .collect::<std::result::Result<Vec<_>, _>>()?
            .into_iter()
            .any(|name| name == column);
        if !exists {
            conn.execute(
                &format!("ALTER TABLE {table} ADD COLUMN {column} {col_def}"),
                [],
            )?;
        }
        Ok(())
    }

    fn seed_defaults(&self) -> Result<()> {
        let mut conn = self.lock_conn();
        let tx = conn.transaction()?;

        for p in default_providers() {
            tx.execute(
                "INSERT OR IGNORE INTO providers (id, name, base_url, adapter_kind, requires_account_id, docs_url, enabled)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    p.id,
                    p.name,
                    p.base_url,
                    p.adapter_kind.as_str(),
                    p.requires_account_id as i32,
                    p.docs_url,
                    p.enabled as i32,
                ],
            )?;
        }

        for m in default_models() {
            let tags_json = serde_json::to_string(&m.tags)?;
            let mods_json = serde_json::to_string(&m.input_modalities)?;
            tx.execute(
                "INSERT OR IGNORE INTO models (
                    id, provider_id, model_slug, display_name, context_window,
                    capability_tier, speed_tier, tags_json, input_modalities_json, enabled,
                    monthly_token_budget, monthly_request_budget,
                    rpm_limit, rpd_limit, tpm_limit, tpd_limit, auto_skip_on_budget
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
                params![
                    m.id,
                    m.provider_id,
                    m.model_slug,
                    m.display_name,
                    m.context_window,
                    m.capability_tier,
                    m.speed_tier,
                    tags_json,
                    mods_json,
                    m.enabled as i32,
                    m.monthly_token_budget as i64,
                    m.monthly_request_budget as i64,
                    m.rpm_limit,
                    m.rpd_limit,
                    m.tpm_limit as i64,
                    m.tpd_limit as i64,
                    m.auto_skip_on_budget as i32,
                ],
            )?;
        }

        // Backfill inferred input modalities on pre-existing models whose modality column is still default ["text"]
        {
            let mut m_stmt = tx.prepare(
                "SELECT id, provider_id, model_slug, input_modalities_json FROM models",
            )?;
            let existing: Vec<(String, String, String, String)> = m_stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            drop(m_stmt);
            for (id, pid, slug, curr) in existing {
                let needs_refresh = curr == "[\"text\"]"
                    || curr == "[]"
                    || (slug.to_lowercase().contains("omni") && !curr.contains("image"));
                if needs_refresh {
                    let inferred = infer_input_modalities(&pid, &slug);
                    if inferred.len() > 1 {
                        let mods_json = serde_json::to_string(&inferred)?;
                        tx.execute(
                            "UPDATE models SET input_modalities_json = ?2 WHERE id = ?1",
                            params![id, mods_json],
                        )?;
                    }
                }
            }
        }

        tx.execute(
            "INSERT OR IGNORE INTO routing_settings (id, active_strategy, active_chain_id, max_fallback_hops, base_cooldown_secs, budget_soft_cap_pct, billing_cycle_day)
             VALUES (1, 'balanced', 'default', 5, 30, 90, 1)",
            [],
        )?;

        // Clean up known EOL / non-chat models from earlier seed or sync versions
        tx.execute(
            "DELETE FROM models WHERE id IN ('nvidia:llama-3.3-70b-instruct', 'nvidia:nvidia/nvclip', 'nvidia:fastino/gliner2-pii', 'nvidia:nvidia/ai-synthetic-video-detector')",
            [],
        )?;

        // Recover any key previously placed in cooldown by transient 5xx / 4xx model errors
        tx.execute(
            "UPDATE api_keys
             SET status = 'active', cooldown_until = NULL, consecutive_failures = 0, last_error = NULL
             WHERE status = 'cooldown' AND (last_error LIKE 'HTTP 5%' OR last_error LIKE 'HTTP 400%' OR last_error LIKE 'HTTP 404%' OR last_error LIKE 'HTTP 410%')",
            [],
        )?;

        for chain in default_chains() {
            tx.execute(
                "INSERT OR IGNORE INTO fallback_chains (id, name, description) VALUES (?1, ?2, ?3)",
                params![chain.id, chain.name, chain.description],
            )?;
            let mut max_pos: i32 = tx
                .query_row(
                    "SELECT COALESCE(MAX(position), -1) FROM fallback_chain_items WHERE chain_id = ?1",
                    params![chain.id],
                    |r| r.get(0),
                )
                .unwrap_or(-1);
            for model_id in chain.model_ids.iter() {
                max_pos += 1;
                tx.execute(
                    "INSERT OR IGNORE INTO fallback_chain_items (chain_id, model_id, position, enabled)
                     VALUES (?1, ?2, ?3, 1)",
                    params![chain.id, model_id, max_pos],
                )?;
            }
        }

        tx.commit()?;
        Ok(())
    }

    pub fn list_providers_with_keys(&self) -> Result<Vec<ProviderWithKeys>> {
        let conn = self.lock_conn();
        let now = Utc::now().timestamp();
        let mut p_stmt = conn.prepare(
            "SELECT id, name, base_url, adapter_kind, requires_account_id, docs_url, enabled
             FROM providers ORDER BY name ASC",
        )?;
        let providers: Vec<Provider> = p_stmt
            .query_map([], |row| {
                let kind_str: String = row.get(3)?;
                Ok(Provider {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    base_url: row.get(2)?,
                    adapter_kind: AdapterKind::from_db_str(&kind_str),
                    requires_account_id: row.get::<_, i32>(4)? != 0,
                    docs_url: row.get(5)?,
                    enabled: row.get::<_, i32>(6)? != 0,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let mut out = Vec::with_capacity(providers.len());
        for provider in providers {
            let mut k_stmt = conn.prepare(
                "SELECT id, provider_id, label, masked_key, account_id, status, cooldown_until, last_error, created_at
                 FROM api_keys WHERE provider_id = ?1 ORDER BY created_at DESC",
            )?;
            let keys = k_stmt
                .query_map(params![provider.id], |row| {
                    let cooldown_until: Option<i64> = row.get(6)?;
                    let raw_status: String = row.get(5)?;
                    let effective_status = if let Some(cd) = cooldown_until {
                        if cd > now {
                            "cooldown".to_string()
                        } else if raw_status == "cooldown" {
                            "active".to_string()
                        } else {
                            raw_status
                        }
                    } else if raw_status == "cooldown" {
                        "active".to_string()
                    } else {
                        raw_status
                    };
                    Ok(ApiKeySummary {
                        id: row.get(0)?,
                        provider_id: row.get(1)?,
                        label: row.get(2)?,
                        masked_key: row.get(3)?,
                        account_id: row.get(4)?,
                        status: effective_status,
                        cooldown_until: cooldown_until.filter(|&cd| cd > now),
                        last_error: row.get(7)?,
                        created_at: row.get(8)?,
                    })
                })?
                .collect::<std::result::Result<Vec<_>, _>>()?;

            let model_count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM models WHERE provider_id = ?1",
                params![provider.id],
                |r| r.get(0),
            )?;
            out.push(ProviderWithKeys {
                provider,
                keys,
                model_count: model_count as usize,
            });
        }
        Ok(out)
    }

    pub fn get_provider(&self, provider_id: &str) -> Result<Provider> {
        let conn = self.lock_conn();
        conn.query_row(
            "SELECT id, name, base_url, adapter_kind, requires_account_id, docs_url, enabled
             FROM providers WHERE id = ?1",
            params![provider_id],
            |row| {
                let kind_str: String = row.get(3)?;
                Ok(Provider {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    base_url: row.get(2)?,
                    adapter_kind: AdapterKind::from_db_str(&kind_str),
                    requires_account_id: row.get::<_, i32>(4)? != 0,
                    docs_url: row.get(5)?,
                    enabled: row.get::<_, i32>(6)? != 0,
                })
            },
        )
        .optional()?
        .ok_or_else(|| OmniError::NotFound(format!("Provider {provider_id} not found")))
    }

    pub fn save_api_key(&self, vault: &Vault, input: SaveApiKeyInput) -> Result<ApiKeySummary> {
        let raw_trimmed = input.raw_key.trim();
        if raw_trimmed.is_empty() {
            return Err(OmniError::Validation("API key cannot be empty".into()));
        }
        let provider = self.get_provider(&input.provider_id)?;
        if provider.requires_account_id
            && input
                .account_id
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
        {
            return Err(OmniError::Validation(format!(
                "{} requires an Account ID",
                provider.name
            )));
        }

        let (encrypted, nonce) = vault.encrypt(raw_trimmed)?;
        let masked = Vault::mask_key(raw_trimmed);
        let id = input
            .id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let label = if input.label.trim().is_empty() {
            format!("{} Key", provider.name)
        } else {
            input.label.trim().to_string()
        };
        let now = Utc::now().timestamp();
        let account_id = input.account_id.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());

        let conn = self.lock_conn();
        conn.execute(
            "INSERT INTO api_keys (id, provider_id, label, encrypted_key, nonce, masked_key, account_id, status, cooldown_until, consecutive_failures, last_error, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'active', NULL, 0, NULL, ?8)
             ON CONFLICT(id) DO UPDATE SET
                label = excluded.label,
                encrypted_key = excluded.encrypted_key,
                nonce = excluded.nonce,
                masked_key = excluded.masked_key,
                account_id = excluded.account_id,
                status = 'active',
                cooldown_until = NULL,
                consecutive_failures = 0,
                last_error = NULL",
            params![id, input.provider_id, label, encrypted, nonce, masked, account_id, now],
        )?;

        Ok(ApiKeySummary {
            id,
            provider_id: input.provider_id,
            label,
            masked_key: masked,
            account_id,
            status: "active".into(),
            cooldown_until: None,
            last_error: None,
            created_at: now,
        })
    }

    pub fn delete_api_key(&self, key_id: &str) -> Result<()> {
        let conn = self.lock_conn();
        conn.execute("DELETE FROM api_keys WHERE id = ?1", params![key_id])?;
        Ok(())
    }

    pub fn get_decrypted_key(&self, vault: &Vault, key_id: &str) -> Result<DecryptedKey> {
        let conn = self.lock_conn();
        let row = conn
            .query_row(
                "SELECT id, provider_id, label, encrypted_key, nonce, account_id, cooldown_until, consecutive_failures
                 FROM api_keys WHERE id = ?1",
                params![key_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, Option<String>>(5)?,
                        r.get::<_, Option<i64>>(6)?,
                        r.get::<_, u32>(7)?,
                    ))
                },
            )
            .optional()?
            .ok_or_else(|| OmniError::NotFound(format!("API key {key_id} not found")))?;
        let raw_key = vault.decrypt(&row.3, &row.4)?;
        Ok(DecryptedKey {
            id: row.0,
            provider_id: row.1,
            label: row.2,
            raw_key,
            account_id: row.5,
            cooldown_until: row.6,
            consecutive_failures: row.7,
        })
    }

    pub fn list_decrypted_keys_for_provider(
        &self,
        vault: &Vault,
        provider_id: &str,
    ) -> Result<Vec<DecryptedKey>> {
        let conn = self.lock_conn();
        let mut stmt = conn.prepare(
            "SELECT id, provider_id, label, encrypted_key, nonce, account_id, cooldown_until, consecutive_failures
             FROM api_keys WHERE provider_id = ?1 ORDER BY consecutive_failures ASC, created_at ASC",
        )?;
        let rows = stmt
            .query_map(params![provider_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, Option<i64>>(6)?,
                    r.get::<_, u32>(7)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let raw_key = vault.decrypt(&row.3, &row.4)?;
            out.push(DecryptedKey {
                id: row.0,
                provider_id: row.1,
                label: row.2,
                raw_key,
                account_id: row.5,
                cooldown_until: row.6,
                consecutive_failures: row.7,
            });
        }
        Ok(out)
    }

    pub fn mark_key_success(&self, key_id: &str) -> Result<()> {
        let conn = self.lock_conn();
        conn.execute(
            "UPDATE api_keys SET status = 'active', cooldown_until = NULL, consecutive_failures = 0, last_error = NULL
             WHERE id = ?1",
            params![key_id],
        )?;
        Ok(())
    }

    pub fn mark_key_cooldown(
        &self,
        key_id: &str,
        cooldown_secs: u64,
        status: &str,
        error_msg: &str,
    ) -> Result<()> {
        let conn = self.lock_conn();
        let until = Utc::now().timestamp() + cooldown_secs as i64;
        conn.execute(
            "UPDATE api_keys
             SET status = ?2,
                 cooldown_until = ?3,
                 consecutive_failures = consecutive_failures + 1,
                 last_error = ?4
             WHERE id = ?1",
            params![key_id, status, until, error_msg],
        )?;
        Ok(())
    }

    pub fn list_models_overview(&self, month_key: &str, date_key: &str) -> Result<ModelsOverview> {
        let conn = self.lock_conn();
        let now = Utc::now().timestamp();
        let mut stmt = conn.prepare(
            "SELECT m.id, m.provider_id, p.name, m.model_slug, m.display_name, m.context_window,
                    m.capability_tier, m.speed_tier, m.tags_json, m.input_modalities_json, m.enabled,
                    m.monthly_token_budget, m.monthly_request_budget,
                    m.rpm_limit, m.rpd_limit, m.tpm_limit, m.tpd_limit, m.auto_skip_on_budget,
                    COALESCE(um.tokens_in, 0) + COALESCE(um.tokens_out, 0) as tokens_month,
                    COALESCE(um.requests_ok, 0) as req_month,
                    COALESCE(ud.tokens_today, 0) as tokens_today,
                    COALESCE(ud.requests_today, 0) as req_today,
                    EXISTS(
                        SELECT 1 FROM api_keys ak
                        WHERE ak.provider_id = m.provider_id
                    ) as has_configured_key,
                    EXISTS(
                        SELECT 1 FROM api_keys ak
                        WHERE ak.provider_id = m.provider_id
                          AND (ak.cooldown_until IS NULL OR ak.cooldown_until <= ?3)
                          AND ak.status != 'invalid'
                    ) as has_key,
                    COALESCE((
                        SELECT AVG(ra.ttft_ms) FROM request_attempts ra
                        WHERE ra.model_id = m.id AND ra.outcome = 'ok' AND ra.ttft_ms IS NOT NULL
                    ), 0.0) as avg_ttft,
                    COALESCE((
                        SELECT CAST(SUM(CASE WHEN ra.outcome = 'ok' THEN 1 ELSE 0 END) AS REAL) / NULLIF(COUNT(*), 0)
                        FROM request_attempts ra
                        WHERE ra.model_id = m.id AND ra.outcome IN ('ok', 'rate_limit_429', 'server_5xx', 'timeout', 'auth_error')
                    ), 1.0) as success_rate
             FROM models m
             JOIN providers p ON p.id = m.provider_id
             LEFT JOIN usage_monthly um ON um.model_id = m.id AND um.month_key = ?1
             LEFT JOIN usage_daily_windows ud ON ud.model_id = m.id AND ud.date_key = ?2
             ORDER BY p.name ASC, m.capability_tier DESC, m.display_name ASC",
        )?;

        let models = stmt
            .query_map(params![month_key, date_key, now], |row| {
                let tags_json: String = row.get(8)?;
                let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
                let mods_json: String = row.get(9)?;
                let input_modalities: Vec<String> = serde_json::from_str(&mods_json)
                    .unwrap_or_else(|_| vec!["text".to_string()]);
                let model = ModelConfig {
                    id: row.get(0)?,
                    provider_id: row.get(1)?,
                    provider_name: row.get(2)?,
                    model_slug: row.get(3)?,
                    display_name: row.get(4)?,
                    context_window: row.get(5)?,
                    capability_tier: row.get(6)?,
                    speed_tier: row.get(7)?,
                    tags,
                    input_modalities,
                    enabled: row.get::<_, i32>(10)? != 0,
                    monthly_token_budget: row.get::<_, i64>(11)? as u64,
                    monthly_request_budget: row.get::<_, i64>(12)? as u64,
                    rpm_limit: row.get(13)?,
                    rpd_limit: row.get(14)?,
                    tpm_limit: row.get::<_, i64>(15)? as u64,
                    tpd_limit: row.get::<_, i64>(16)? as u64,
                    auto_skip_on_budget: row.get::<_, i32>(17)? != 0,
                };
                Ok(ModelWithBudget {
                    model,
                    month_key: month_key.to_string(),
                    tokens_used_month: row.get::<_, i64>(18)? as u64,
                    requests_used_month: row.get::<_, i64>(19)? as u64,
                    tokens_used_today: row.get::<_, i64>(20)? as u64,
                    requests_used_today: row.get::<_, i64>(21)? as u64,
                    has_configured_key: row.get::<_, i32>(22)? != 0,
                    has_active_key: row.get::<_, i32>(23)? != 0,
                    avg_ttft_ms: row.get(24)?,
                    success_rate: row.get(25)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let mut total_tokens_used = 0u64;
        let mut total_token_budget = 0u64;
        let mut total_requests_used = 0u64;
        let mut total_request_budget = 0u64;
        let mut active_models_count = 0usize;
        let mut active_providers = std::collections::HashSet::new();

        for item in &models {
            if !item.has_configured_key {
                continue;
            }
            total_tokens_used += item.tokens_used_month;
            total_requests_used += item.requests_used_month;
            if item.model.enabled {
                total_token_budget += item.model.monthly_token_budget;
                total_request_budget += item.model.monthly_request_budget;
                if item.has_active_key {
                    active_models_count += 1;
                    active_providers.insert(item.model.provider_id.clone());
                }
            }
        }

        Ok(ModelsOverview {
            global_quota: GlobalMonthlyQuota {
                month_key: month_key.to_string(),
                total_tokens_used,
                total_token_budget,
                total_requests_used,
                total_request_budget,
                active_models_count,
                active_providers_count: active_providers.len(),
            },
            models,
        })
    }

    pub fn disable_model(&self, model_id: &str) -> Result<()> {
        let conn = self.lock_conn();
        conn.execute(
            "UPDATE models SET enabled = 0 WHERE id = ?1",
            params![model_id],
        )?;
        Ok(())
    }

    pub fn upsert_discovered_models(
        &self,
        provider_id: &str,
        discovered: &[crate::providers::DiscoveredModel],
    ) -> Result<(usize, usize)> {
        let mut conn = self.lock_conn();
        let tx = conn.transaction()?;
        let mut max_default_pos: i32 = tx
            .query_row(
                "SELECT COALESCE(MAX(position), -1) FROM fallback_chain_items WHERE chain_id = 'default'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(-1);

        let mut added = 0usize;
        for d in discovered {
            let id = format!("{provider_id}:{}", d.slug);
            let tags_json = serde_json::to_string(&d.tags)?;
            let mods_json = serde_json::to_string(&d.input_modalities)?;
            let inserted = tx.execute(
                "INSERT OR IGNORE INTO models (
                    id, provider_id, model_slug, display_name, context_window,
                    capability_tier, speed_tier, tags_json, input_modalities_json, enabled,
                    monthly_token_budget, monthly_request_budget,
                    rpm_limit, rpd_limit, tpm_limit, tpd_limit, auto_skip_on_budget
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1, 10000000, 10000, 30, 1000, 200000, 1000000, 1)",
                params![
                    id,
                    provider_id,
                    d.slug,
                    d.display_name,
                    d.context_window,
                    d.capability_tier,
                    d.speed_tier,
                    tags_json,
                    mods_json,
                ],
            )?;
            if inserted > 0 {
                added += 1;
            } else {
                tx.execute(
                    "UPDATE models SET input_modalities_json = ?2 WHERE id = ?1",
                    params![id, mods_json],
                )?;
            }
            max_default_pos += 1;
            tx.execute(
                "INSERT OR IGNORE INTO fallback_chain_items (chain_id, model_id, position, enabled)
                 VALUES ('default', ?1, ?2, 1)",
                params![id, max_default_pos],
            )?;
        }

        let total: i64 = tx.query_row(
            "SELECT COUNT(*) FROM models WHERE provider_id = ?1",
            params![provider_id],
            |r| r.get(0),
        )?;
        tx.commit()?;
        Ok((added, total as usize))
    }

    pub fn update_model_budget(&self, input: UpdateModelBudgetInput) -> Result<()> {
        let conn = self.lock_conn();
        let affected = conn.execute(
            "UPDATE models
             SET enabled = ?2,
                 monthly_token_budget = ?3,
                 monthly_request_budget = ?4,
                 rpm_limit = ?5,
                 rpd_limit = ?6,
                 auto_skip_on_budget = ?7
             WHERE id = ?1",
            params![
                input.model_id,
                input.enabled as i32,
                input.monthly_token_budget as i64,
                input.monthly_request_budget as i64,
                input.rpm_limit,
                input.rpd_limit,
                input.auto_skip_on_budget as i32,
            ],
        )?;
        if affected == 0 {
            return Err(OmniError::NotFound(format!(
                "Model {} not found",
                input.model_id
            )));
        }
        Ok(())
    }

    pub fn add_custom_model(&self, input: AddCustomModelInput) -> Result<ModelConfig> {
        let provider = self.get_provider(&input.provider_id)?;
        let slug = input.model_slug.trim();
        if slug.is_empty() {
            return Err(OmniError::Validation("Model slug cannot be empty".into()));
        }
        let id = format!("{}:{}", provider.id, slug);
        let display_name = if input.display_name.trim().is_empty() {
            slug.to_string()
        } else {
            input.display_name.trim().to_string()
        };
        let tags_json = serde_json::to_string(&input.tags)?;
        let input_modalities = infer_input_modalities(&provider.id, slug);
        let mods_json = serde_json::to_string(&input_modalities)?;
        let conn = self.lock_conn();
        conn.execute(
            "INSERT INTO models (
                id, provider_id, model_slug, display_name, context_window,
                capability_tier, speed_tier, tags_json, input_modalities_json, enabled,
                monthly_token_budget, monthly_request_budget,
                rpm_limit, rpd_limit, tpm_limit, tpd_limit, auto_skip_on_budget
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 80, ?7, ?8, 1, ?9, ?10, 20, 1000, 100000, 1000000, 1)",
            params![
                id,
                provider.id,
                slug,
                display_name,
                input.context_window,
                input.capability_tier.clamp(1, 100),
                tags_json,
                mods_json,
                input.monthly_token_budget as i64,
                input.monthly_request_budget as i64,
            ],
        )?;
        // Also append to the default fallback chain
        let max_pos: i32 = conn
            .query_row(
                "SELECT COALESCE(MAX(position), -1) FROM fallback_chain_items WHERE chain_id = 'default'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(-1);
        conn.execute(
            "INSERT OR IGNORE INTO fallback_chain_items (chain_id, model_id, position, enabled)
             VALUES ('default', ?1, ?2, 1)",
            params![id, max_pos + 1],
        )?;

        Ok(ModelConfig {
            id,
            provider_id: provider.id,
            provider_name: provider.name,
            model_slug: slug.to_string(),
            display_name,
            context_window: input.context_window,
            capability_tier: input.capability_tier.clamp(1, 100),
            speed_tier: 80,
            tags: input.tags,
            input_modalities,
            enabled: true,
            monthly_token_budget: input.monthly_token_budget,
            monthly_request_budget: input.monthly_request_budget,
            rpm_limit: 20,
            rpd_limit: 1000,
            tpm_limit: 100_000,
            tpd_limit: 1_000_000,
            auto_skip_on_budget: true,
        })
    }

    pub fn record_usage(
        &self,
        model_id: &str,
        month_key: &str,
        date_key: &str,
        tokens_in: u64,
        tokens_out: u64,
        ok: bool,
    ) -> Result<()> {
        let mut conn = self.lock_conn();
        let tx = conn.transaction()?;
        let (req_ok, req_err) = if ok { (1i64, 0i64) } else { (0i64, 1i64) };
        tx.execute(
            "INSERT INTO usage_monthly (model_id, month_key, tokens_in, tokens_out, requests_ok, requests_err)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(model_id, month_key) DO UPDATE SET
                tokens_in = tokens_in + excluded.tokens_in,
                tokens_out = tokens_out + excluded.tokens_out,
                requests_ok = requests_ok + excluded.requests_ok,
                requests_err = requests_err + excluded.requests_err",
            params![
                model_id,
                month_key,
                tokens_in as i64,
                tokens_out as i64,
                req_ok,
                req_err
            ],
        )?;
        let total_tokens = (tokens_in + tokens_out) as i64;
        tx.execute(
            "INSERT INTO usage_daily_windows (model_id, date_key, requests_today, tokens_today)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(model_id, date_key) DO UPDATE SET
                requests_today = requests_today + excluded.requests_today,
                tokens_today = tokens_today + excluded.tokens_today",
            params![model_id, date_key, req_ok, total_tokens],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn get_routing_settings(&self) -> Result<RoutingSettings> {
        let conn = self.lock_conn();
        conn.query_row(
            "SELECT active_strategy, active_chain_id, max_fallback_hops, base_cooldown_secs, budget_soft_cap_pct, billing_cycle_day
             FROM routing_settings WHERE id = 1",
            [],
            |row| {
                let strat: String = row.get(0)?;
                Ok(RoutingSettings {
                    active_strategy: RoutingStrategy::from_db_str(&strat),
                    active_chain_id: row.get(1)?,
                    max_fallback_hops: row.get(2)?,
                    base_cooldown_secs: row.get(3)?,
                    budget_soft_cap_pct: row.get(4)?,
                    billing_cycle_day: row.get(5)?,
                })
            },
        )
        .map_err(OmniError::from)
    }

    pub fn get_routing_config_snapshot(&self) -> Result<RoutingConfigSnapshot> {
        let settings = self.get_routing_settings()?;
        let conn = self.lock_conn();
        let mut c_stmt =
            conn.prepare("SELECT id, name, description FROM fallback_chains ORDER BY id ASC")?;
        let chain_rows = c_stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let mut chains = Vec::with_capacity(chain_rows.len());
        for (id, name, description) in chain_rows {
            let mut i_stmt = conn.prepare(
                "SELECT fci.model_id, m.display_name, m.provider_id, p.name, fci.position, fci.enabled,
                        EXISTS(SELECT 1 FROM api_keys ak WHERE ak.provider_id = m.provider_id) as has_key,
                        m.enabled as model_enabled,
                        m.input_modalities_json
                 FROM fallback_chain_items fci
                 JOIN models m ON m.id = fci.model_id
                 JOIN providers p ON p.id = m.provider_id
                 WHERE fci.chain_id = ?1
                   AND EXISTS(SELECT 1 FROM api_keys ak WHERE ak.provider_id = m.provider_id)
                   AND m.enabled = 1
                 ORDER BY fci.position ASC",
            )?;
            let items = i_stmt
                .query_map(params![id], |r| {
                    let mods_json: String = r.get(8)?;
                    let input_modalities: Vec<String> = serde_json::from_str(&mods_json)
                        .unwrap_or_else(|_| vec!["text".to_string()]);
                    Ok(FallbackChainItem {
                        model_id: r.get(0)?,
                        model_name: r.get(1)?,
                        provider_id: r.get(2)?,
                        provider_name: r.get(3)?,
                        position: r.get(4)?,
                        enabled: r.get::<_, i32>(5)? != 0,
                        has_configured_key: r.get::<_, i32>(6)? != 0,
                        model_enabled: r.get::<_, i32>(7)? != 0,
                        input_modalities,
                    })
                })?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            chains.push(FallbackChain {
                id,
                name,
                description,
                items,
            });
        }
        Ok(RoutingConfigSnapshot { settings, chains })
    }

    pub fn save_routing_settings(&self, settings: &RoutingSettings) -> Result<()> {
        let conn = self.lock_conn();
        conn.execute(
            "UPDATE routing_settings
             SET active_strategy = ?1,
                 active_chain_id = ?2,
                 max_fallback_hops = ?3,
                 base_cooldown_secs = ?4,
                 budget_soft_cap_pct = ?5,
                 billing_cycle_day = ?6
             WHERE id = 1",
            params![
                settings.active_strategy.as_str(),
                settings.active_chain_id,
                settings.max_fallback_hops.max(1),
                settings.base_cooldown_secs.max(5),
                settings.budget_soft_cap_pct.clamp(50, 100),
                settings.billing_cycle_day.clamp(1, 28),
            ],
        )?;
        Ok(())
    }

    pub fn save_fallback_chain_items(
        &self,
        chain_id: &str,
        items: &[(String, bool)],
    ) -> Result<()> {
        let mut conn = self.lock_conn();
        let tx = conn.transaction()?;

        // Preserve any existing items not included in the visible filtered update (e.g. from unconfigured providers)
        let mut existing_stmt = tx.prepare(
            "SELECT model_id, enabled FROM fallback_chain_items WHERE chain_id = ?1 ORDER BY position ASC",
        )?;
        let existing_hidden: Vec<(String, bool)> = existing_stmt
            .query_map(params![chain_id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i32>(1)? != 0))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|(mid, _)| !items.iter().any(|(im, _)| im == mid))
            .collect();
        drop(existing_stmt);

        tx.execute(
            "DELETE FROM fallback_chain_items WHERE chain_id = ?1",
            params![chain_id],
        )?;
        for (pos, (model_id, enabled)) in items.iter().chain(existing_hidden.iter()).enumerate() {
            tx.execute(
                "INSERT INTO fallback_chain_items (chain_id, model_id, position, enabled)
                 VALUES (?1, ?2, ?3, ?4)",
                params![chain_id, model_id, pos as i32, *enabled as i32],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn create_conversation(&self, title: &str) -> Result<Conversation> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().timestamp();
        let title = if title.trim().is_empty() {
            "New Chat".to_string()
        } else {
            title.trim().to_string()
        };
        let conn = self.lock_conn();
        conn.execute(
            "INSERT INTO conversations (id, title, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
            params![id, title, now],
        )?;
        Ok(Conversation {
            id,
            title,
            created_at: now,
            updated_at: now,
            last_model_name: None,
            last_provider_name: None,
        })
    }

    pub fn list_conversations(&self) -> Result<Vec<Conversation>> {
        let conn = self.lock_conn();
        let mut stmt = conn.prepare(
            "SELECT c.id, c.title, c.created_at, c.updated_at,
                    (SELECT m.responded_model_name FROM messages m WHERE m.conversation_id = c.id AND m.responded_model_name IS NOT NULL ORDER BY m.created_at DESC LIMIT 1),
                    (SELECT m.responded_provider_name FROM messages m WHERE m.conversation_id = c.id AND m.responded_provider_name IS NOT NULL ORDER BY m.created_at DESC LIMIT 1)
             FROM conversations c
             ORDER BY c.updated_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Conversation {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    created_at: r.get(2)?,
                    updated_at: r.get(3)?,
                    last_model_name: r.get(4)?,
                    last_provider_name: r.get(5)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn delete_conversation(&self, conv_id: &str) -> Result<()> {
        let conn = self.lock_conn();
        conn.execute("DELETE FROM conversations WHERE id = ?1", params![conv_id])?;
        Ok(())
    }

    pub fn update_conversation_title(&self, conv_id: &str, title: &str) -> Result<()> {
        let conn = self.lock_conn();
        let now = Utc::now().timestamp();
        conn.execute(
            "UPDATE conversations SET title = ?2, updated_at = ?3 WHERE id = ?1",
            params![conv_id, title, now],
        )?;
        Ok(())
    }

    pub fn ensure_conversation(&self, conv_id: &str, prompt_preview: &str) -> Result<()> {
        let conn = self.lock_conn();
        let exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM conversations WHERE id = ?1",
            params![conv_id],
            |r| r.get(0),
        )?;
        let now = Utc::now().timestamp();
        if exists == 0 {
            let title: String = prompt_preview.chars().take(48).collect();
            let title = if title.trim().is_empty() {
                "New Chat".to_string()
            } else {
                title.trim().to_string()
            };
            conn.execute(
                "INSERT INTO conversations (id, title, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
                params![conv_id, title, now],
            )?;
        } else {
            conn.execute(
                "UPDATE conversations SET updated_at = ?2 WHERE id = ?1",
                params![conv_id, now],
            )?;
        }
        Ok(())
    }

    pub fn save_message(&self, msg: &ChatMessage) -> Result<()> {
        let conn = self.lock_conn();
        let attachments_json = serde_json::to_string(&msg.attachments)?;
        conn.execute(
            "INSERT INTO messages (
                id, conversation_id, role, content, created_at, attachments_json, request_log_id,
                responded_model_id, responded_model_name, responded_provider_name,
                latency_ms, ttft_ms, tokens_in, tokens_out, fallback_count
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                msg.id,
                msg.conversation_id,
                msg.role,
                msg.content,
                msg.created_at,
                attachments_json,
                msg.request_log_id,
                msg.responded_model_id,
                msg.responded_model_name,
                msg.responded_provider_name,
                msg.latency_ms.map(|v| v as i64),
                msg.ttft_ms.map(|v| v as i64),
                msg.tokens_in.map(|v| v as i64),
                msg.tokens_out.map(|v| v as i64),
                msg.fallback_count.map(|v| v as i64),
            ],
        )?;
        conn.execute(
            "UPDATE conversations SET updated_at = ?2 WHERE id = ?1",
            params![msg.conversation_id, msg.created_at],
        )?;
        Ok(())
    }

    pub fn get_messages(&self, conv_id: &str) -> Result<Vec<ChatMessage>> {
        let conn = self.lock_conn();
        let mut stmt = conn.prepare(
            "SELECT id, conversation_id, role, content, created_at, attachments_json, request_log_id,
                    responded_model_id, responded_model_name, responded_provider_name,
                    latency_ms, ttft_ms, tokens_in, tokens_out, fallback_count
             FROM messages WHERE conversation_id = ?1 ORDER BY created_at ASC, rowid ASC",
        )?;
        let rows = stmt
            .query_map(params![conv_id], |r| {
                let att_json: String = r.get(5)?;
                let attachments: Vec<ChatAttachment> =
                    serde_json::from_str(&att_json).unwrap_or_default();
                Ok(ChatMessage {
                    id: r.get(0)?,
                    conversation_id: r.get(1)?,
                    role: r.get(2)?,
                    content: r.get(3)?,
                    created_at: r.get(4)?,
                    attachments,
                    request_log_id: r.get(6)?,
                    responded_model_id: r.get(7)?,
                    responded_model_name: r.get(8)?,
                    responded_provider_name: r.get(9)?,
                    latency_ms: r.get::<_, Option<i64>>(10)?.map(|v| v as u64),
                    ttft_ms: r.get::<_, Option<i64>>(11)?.map(|v| v as u64),
                    tokens_in: r.get::<_, Option<i64>>(12)?.map(|v| v as u64),
                    tokens_out: r.get::<_, Option<i64>>(13)?.map(|v| v as u64),
                    fallback_count: r.get::<_, Option<i64>>(14)?.map(|v| v as u32),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_request_log(
        &self,
        log: &RequestLogEntry,
        month_key: &str,
        winning_provider_id: Option<&str>,
    ) -> Result<()> {
        let mut conn = self.lock_conn();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO request_logs (
                id, conversation_id, prompt_preview, strategy_used, chain_id, month_key,
                status, winning_model_id, winning_model_name, winning_provider_id, winning_provider_name,
                total_latency_ms, ttft_ms, tokens_in, tokens_out, fallback_count, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
            params![
                log.id,
                log.conversation_id,
                log.prompt_preview,
                log.strategy_used,
                log.chain_id,
                month_key,
                log.status,
                log.winning_model_id,
                log.winning_model_name,
                winning_provider_id,
                log.winning_provider_name,
                log.total_latency_ms as i64,
                log.ttft_ms.map(|v| v as i64),
                log.tokens_in as i64,
                log.tokens_out as i64,
                log.fallback_count as i64,
                log.created_at,
            ],
        )?;
        for a in &log.attempts {
            tx.execute(
                "INSERT INTO request_attempts (
                    request_log_id, attempt_index, model_id, model_name, provider_id, provider_name,
                    key_id, outcome, http_status, latency_ms, ttft_ms, error_summary
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    log.id,
                    a.attempt_index as i64,
                    a.model_id,
                    a.model_name,
                    a.provider_id,
                    a.provider_name,
                    a.key_id,
                    a.outcome,
                    a.http_status.map(|v| v as i64),
                    a.latency_ms as i64,
                    a.ttft_ms.map(|v| v as i64),
                    a.error_summary,
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn get_request_logs(&self, limit: usize, offset: usize) -> Result<Vec<RequestLogEntry>> {
        let conn = self.lock_conn();
        let mut stmt = conn.prepare(
            "SELECT id, conversation_id, prompt_preview, strategy_used, chain_id, status,
                    winning_model_id, winning_model_name, winning_provider_name,
                    total_latency_ms, ttft_ms, tokens_in, tokens_out, fallback_count, created_at
             FROM request_logs
             ORDER BY created_at DESC
             LIMIT ?1 OFFSET ?2",
        )?;
        let mut logs = stmt
            .query_map(params![limit as i64, offset as i64], |r| {
                Ok(RequestLogEntry {
                    id: r.get(0)?,
                    conversation_id: r.get(1)?,
                    prompt_preview: r.get(2)?,
                    strategy_used: r.get(3)?,
                    chain_id: r.get(4)?,
                    status: r.get(5)?,
                    winning_model_id: r.get(6)?,
                    winning_model_name: r.get(7)?,
                    winning_provider_name: r.get(8)?,
                    total_latency_ms: r.get::<_, i64>(9)? as u64,
                    ttft_ms: r.get::<_, Option<i64>>(10)?.map(|v| v as u64),
                    tokens_in: r.get::<_, i64>(11)? as u64,
                    tokens_out: r.get::<_, i64>(12)? as u64,
                    fallback_count: r.get::<_, i64>(13)? as u32,
                    created_at: r.get(14)?,
                    attempts: Vec::new(),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let mut a_stmt = conn.prepare(
            "SELECT attempt_index, model_id, model_name, provider_id, provider_name,
                    key_id, outcome, http_status, latency_ms, ttft_ms, error_summary
             FROM request_attempts WHERE request_log_id = ?1 ORDER BY attempt_index ASC",
        )?;
        for log in &mut logs {
            log.attempts = a_stmt
                .query_map(params![log.id], |r| {
                    Ok(AttemptLogEntry {
                        attempt_index: r.get::<_, i64>(0)? as u32,
                        model_id: r.get(1)?,
                        model_name: r.get(2)?,
                        provider_id: r.get(3)?,
                        provider_name: r.get(4)?,
                        key_id: r.get(5)?,
                        outcome: r.get(6)?,
                        http_status: r.get::<_, Option<i64>>(7)?.map(|v| v as u16),
                        latency_ms: r.get::<_, i64>(8)? as u64,
                        ttft_ms: r.get::<_, Option<i64>>(9)?.map(|v| v as u64),
                        error_summary: r.get(10)?,
                    })
                })?
                .collect::<std::result::Result<Vec<_>, _>>()?;
        }

        Ok(logs)
    }

    pub fn get_analysis_summary(&self, month_key: &str) -> Result<AnalysisSummary> {
        let conn = self.lock_conn();
        let (
            total_requests,
            successful_requests,
            failed_requests,
            fallback_triggered_count,
            total_tokens_in,
            total_tokens_out,
            avg_latency_ms,
            avg_ttft_ms,
        ) = conn.query_row(
            "SELECT COUNT(*),
                    COALESCE(SUM(CASE WHEN status = 'ok' THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN status != 'ok' THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN status = 'ok' AND fallback_count > 0 THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(tokens_in), 0),
                    COALESCE(SUM(tokens_out), 0),
                    COALESCE(AVG(CASE WHEN status = 'ok' THEN total_latency_ms END), 0.0),
                    COALESCE(AVG(CASE WHEN status = 'ok' AND ttft_ms IS NOT NULL THEN ttft_ms END), 0.0)
             FROM request_logs
             WHERE month_key = ?1",
            params![month_key],
            |r| {
                Ok((
                    r.get::<_, i64>(0)? as u64,
                    r.get::<_, i64>(1)? as u64,
                    r.get::<_, i64>(2)? as u64,
                    r.get::<_, i64>(3)? as u64,
                    r.get::<_, i64>(4)? as u64,
                    r.get::<_, i64>(5)? as u64,
                    r.get::<_, f64>(6)?,
                    r.get::<_, f64>(7)?,
                ))
            },
        )?;

        let success_rate_pct = if total_requests == 0 {
            100.0
        } else {
            (successful_requests as f64 / total_requests as f64) * 100.0
        };

        let mut m_stmt = conn.prepare(
            "SELECT winning_model_id,
                    COALESCE(winning_model_name, winning_model_id),
                    COALESCE(winning_provider_id, ''),
                    COALESCE(winning_provider_name, ''),
                    COUNT(*),
                    COALESCE(SUM(tokens_in + tokens_out), 0),
                    COALESCE(AVG(total_latency_ms), 0.0),
                    COALESCE(AVG(COALESCE(ttft_ms, total_latency_ms)), 0.0)
             FROM request_logs
             WHERE month_key = ?1 AND status = 'ok' AND winning_model_id IS NOT NULL
             GROUP BY winning_model_id
             ORDER BY COUNT(*) DESC",
        )?;
        let model_shares = m_stmt
            .query_map(params![month_key], |r| {
                let count = r.get::<_, i64>(4)? as u64;
                let share_pct = if successful_requests == 0 {
                    0.0
                } else {
                    (count as f64 / successful_requests as f64) * 100.0
                };
                Ok(ModelShareStat {
                    model_id: r.get(0)?,
                    model_name: r.get(1)?,
                    provider_id: r.get(2)?,
                    provider_name: r.get(3)?,
                    responses_count: count,
                    share_pct,
                    tokens_total: r.get::<_, i64>(5)? as u64,
                    avg_latency_ms: r.get(6)?,
                    avg_ttft_ms: r.get(7)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let mut p_stmt = conn.prepare(
            "SELECT COALESCE(winning_provider_id, ''),
                    COALESCE(winning_provider_name, ''),
                    COUNT(*),
                    COALESCE(SUM(tokens_in + tokens_out), 0),
                    COALESCE(SUM(CASE WHEN fallback_count > 0 THEN 1 ELSE 0 END), 0)
             FROM request_logs
             WHERE month_key = ?1 AND status = 'ok' AND winning_provider_id IS NOT NULL
             GROUP BY winning_provider_id
             ORDER BY COUNT(*) DESC",
        )?;
        let provider_shares = p_stmt
            .query_map(params![month_key], |r| {
                let count = r.get::<_, i64>(2)? as u64;
                let share_pct = if successful_requests == 0 {
                    0.0
                } else {
                    (count as f64 / successful_requests as f64) * 100.0
                };
                Ok(ProviderShareStat {
                    provider_id: r.get(0)?,
                    provider_name: r.get(1)?,
                    responses_count: count,
                    share_pct,
                    tokens_total: r.get::<_, i64>(3)? as u64,
                    fallback_wins: r.get::<_, i64>(4)? as u64,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(AnalysisSummary {
            month_key: month_key.to_string(),
            total_requests,
            successful_requests,
            failed_requests,
            fallback_triggered_count,
            success_rate_pct,
            total_tokens_in,
            total_tokens_out,
            avg_latency_ms,
            avg_ttft_ms,
            model_shares,
            provider_shares,
        })
    }
}
