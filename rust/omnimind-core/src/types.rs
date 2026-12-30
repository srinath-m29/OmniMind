use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdapterKind {
    OpenAiCompat,
    Gemini,
}

impl AdapterKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::OpenAiCompat => "open_ai_compat",
            Self::Gemini => "gemini",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "gemini" => Self::Gemini,
            _ => Self::OpenAiCompat,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoutingStrategy {
    Balanced,
    Fastest,
    Smartest,
    MostReliable,
    Manual,
}

impl RoutingStrategy {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Balanced => "balanced",
            Self::Fastest => "fastest",
            Self::Smartest => "smartest",
            Self::MostReliable => "most_reliable",
            Self::Manual => "manual",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "fastest" => Self::Fastest,
            "smartest" => Self::Smartest,
            "most_reliable" => Self::MostReliable,
            "manual" => Self::Manual,
            _ => Self::Balanced,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub adapter_kind: AdapterKind,
    pub requires_account_id: bool,
    pub docs_url: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiKeySummary {
    pub id: String,
    pub provider_id: String,
    pub label: String,
    pub masked_key: String,
    pub account_id: Option<String>,
    pub status: String,
    pub cooldown_until: Option<i64>,
    pub last_error: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderWithKeys {
    pub provider: Provider,
    pub keys: Vec<ApiKeySummary>,
    pub model_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveApiKeyInput {
    pub id: Option<String>,
    pub provider_id: String,
    pub label: String,
    pub raw_key: String,
    pub account_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyTestResult {
    pub key_id: String,
    pub ok: bool,
    pub http_status: Option<u16>,
    pub latency_ms: u64,
    pub message: String,
}

fn default_text_modalities() -> Vec<String> {
    vec!["text".to_string()]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    pub id: String,
    pub provider_id: String,
    pub provider_name: String,
    pub model_slug: String,
    pub display_name: String,
    pub context_window: u32,
    pub capability_tier: u8,
    pub speed_tier: u8,
    pub tags: Vec<String>,
    #[serde(default = "default_text_modalities")]
    pub input_modalities: Vec<String>,
    pub enabled: bool,
    pub monthly_token_budget: u64,
    pub monthly_request_budget: u64,
    pub rpm_limit: u32,
    pub rpd_limit: u32,
    pub tpm_limit: u64,
    pub tpd_limit: u64,
    pub auto_skip_on_budget: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelWithBudget {
    pub model: ModelConfig,
    pub month_key: String,
    pub tokens_used_month: u64,
    pub requests_used_month: u64,
    pub tokens_used_today: u64,
    pub requests_used_today: u64,
    pub has_configured_key: bool,
    pub has_active_key: bool,
    pub avg_ttft_ms: f64,
    pub success_rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelSyncResult {
    pub provider_id: String,
    pub provider_name: String,
    pub added_count: usize,
    pub total_models: usize,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateModelBudgetInput {
    pub model_id: String,
    pub enabled: bool,
    pub monthly_token_budget: u64,
    pub monthly_request_budget: u64,
    pub rpm_limit: u32,
    pub rpd_limit: u32,
    pub auto_skip_on_budget: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddCustomModelInput {
    pub provider_id: String,
    pub model_slug: String,
    pub display_name: String,
    pub context_window: u32,
    pub capability_tier: u8,
    pub tags: Vec<String>,
    pub monthly_token_budget: u64,
    pub monthly_request_budget: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalMonthlyQuota {
    pub month_key: String,
    pub total_tokens_used: u64,
    pub total_token_budget: u64,
    pub total_requests_used: u64,
    pub total_request_budget: u64,
    pub active_models_count: usize,
    pub active_providers_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelsOverview {
    pub global_quota: GlobalMonthlyQuota,
    pub models: Vec<ModelWithBudget>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingSettings {
    pub active_strategy: RoutingStrategy,
    pub active_chain_id: String,
    pub max_fallback_hops: u32,
    pub base_cooldown_secs: u32,
    pub budget_soft_cap_pct: u8,
    pub billing_cycle_day: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FallbackChainItem {
    pub model_id: String,
    pub model_name: String,
    pub provider_id: String,
    pub provider_name: String,
    pub position: u32,
    pub enabled: bool,
    #[serde(default)]
    pub has_configured_key: bool,
    #[serde(default)]
    pub model_enabled: bool,
    #[serde(default = "default_text_modalities")]
    pub input_modalities: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FallbackChain {
    pub id: String,
    pub name: String,
    pub description: String,
    pub items: Vec<FallbackChainItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingConfigSnapshot {
    pub settings: RoutingSettings,
    pub chains: Vec<FallbackChain>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteCandidatePreview {
    pub rank: usize,
    pub model_id: String,
    pub display_name: String,
    pub provider_id: String,
    pub provider_name: String,
    pub score: f64,
    pub eligible: bool,
    pub skip_reason: Option<String>,
    pub budget_pct_used: f64,
    pub success_rate: f64,
    pub avg_ttft_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub last_model_name: Option<String>,
    pub last_provider_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatAttachment {
    pub id: String,
    pub name: String,
    pub mime_type: String,
    /// "image" | "text_file" | "file" | "audio" | "video"
    pub kind: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub base64_data: Option<String>,
    #[serde(default)]
    pub text_content: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub conversation_id: String,
    pub role: String,
    pub content: String,
    pub created_at: i64,
    #[serde(default)]
    pub attachments: Vec<ChatAttachment>,
    pub request_log_id: Option<String>,
    pub responded_model_id: Option<String>,
    pub responded_model_name: Option<String>,
    pub responded_provider_name: Option<String>,
    pub latency_ms: Option<u64>,
    pub ttft_ms: Option<u64>,
    pub tokens_in: Option<u64>,
    pub tokens_out: Option<u64>,
    pub fallback_count: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SendChatRequest {
    pub conversation_id: String,
    pub prompt: String,
    pub system_prompt: Option<String>,
    /// None or "auto" uses active fallback chain; "chain:<id>" uses a specific chain;
    /// "model:<id>" pins a single model.
    pub target: Option<String>,
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
    #[serde(default)]
    pub attachments: Vec<ChatAttachment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StreamEvent {
    RoutingAttempt {
        request_id: String,
        attempt_index: u32,
        model_id: String,
        model_name: String,
        provider_name: String,
        status: String,
        detail: Option<String>,
    },
    Token {
        request_id: String,
        delta: String,
    },
    Complete {
        request_id: String,
        message: ChatMessage,
        attempts: Vec<AttemptLogEntry>,
    },
    Error {
        request_id: String,
        error: String,
        attempts: Vec<AttemptLogEntry>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttemptLogEntry {
    pub attempt_index: u32,
    pub model_id: String,
    pub model_name: String,
    pub provider_id: String,
    pub provider_name: String,
    pub key_id: String,
    pub outcome: String,
    pub http_status: Option<u16>,
    pub latency_ms: u64,
    pub ttft_ms: Option<u64>,
    pub error_summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestLogEntry {
    pub id: String,
    pub conversation_id: String,
    pub prompt_preview: String,
    pub strategy_used: String,
    pub chain_id: String,
    pub status: String,
    pub winning_model_id: Option<String>,
    pub winning_model_name: Option<String>,
    pub winning_provider_name: Option<String>,
    pub total_latency_ms: u64,
    pub ttft_ms: Option<u64>,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub fallback_count: u32,
    pub created_at: i64,
    pub attempts: Vec<AttemptLogEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelShareStat {
    pub model_id: String,
    pub model_name: String,
    pub provider_id: String,
    pub provider_name: String,
    pub responses_count: u64,
    pub share_pct: f64,
    pub tokens_total: u64,
    pub avg_latency_ms: f64,
    pub avg_ttft_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderShareStat {
    pub provider_id: String,
    pub provider_name: String,
    pub responses_count: u64,
    pub share_pct: f64,
    pub tokens_total: u64,
    pub fallback_wins: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisSummary {
    pub month_key: String,
    pub total_requests: u64,
    pub successful_requests: u64,
    pub failed_requests: u64,
    pub fallback_triggered_count: u64,
    pub success_rate_pct: f64,
    pub total_tokens_in: u64,
    pub total_tokens_out: u64,
    pub avg_latency_ms: f64,
    pub avg_ttft_ms: f64,
    pub model_shares: Vec<ModelShareStat>,
    pub provider_shares: Vec<ProviderShareStat>,
}
