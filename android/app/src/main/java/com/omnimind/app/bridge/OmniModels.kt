package com.omnimind.app.bridge

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class FfiEnvelope<T>(
    val ok: Boolean,
    val data: T? = null,
    val error: String? = null
)

@Serializable
data class ProviderDto(
    val id: String,
    val name: String,
    @SerialName("base_url") val baseUrl: String,
    @SerialName("adapter_kind") val adapterKind: String,
    @SerialName("requires_account_id") val requiresAccountId: Boolean,
    @SerialName("docs_url") val docsUrl: String,
    val enabled: Boolean
)

@Serializable
data class ApiKeySummaryDto(
    val id: String,
    @SerialName("provider_id") val providerId: String,
    val label: String,
    @SerialName("masked_key") val maskedKey: String,
    @SerialName("account_id") val accountId: String? = null,
    val status: String,
    @SerialName("cooldown_until") val cooldownUntil: Long? = null,
    @SerialName("last_error") val lastError: String? = null,
    @SerialName("created_at") val createdAt: Long
)

@Serializable
data class ProviderWithKeysDto(
    val provider: ProviderDto,
    val keys: List<ApiKeySummaryDto>,
    @SerialName("model_count") val modelCount: Int
)

@Serializable
data class SaveApiKeyInputDto(
    val id: String? = null,
    @SerialName("provider_id") val providerId: String,
    val label: String,
    @SerialName("raw_key") val rawKey: String,
    @SerialName("account_id") val accountId: String? = null
)

@Serializable
data class KeyTestResultDto(
    @SerialName("key_id") val keyId: String,
    val ok: Boolean,
    @SerialName("http_status") val httpStatus: Int? = null,
    @SerialName("latency_ms") val latencyMs: Long,
    val message: String
)

@Serializable
data class ModelConfigDto(
    val id: String,
    @SerialName("provider_id") val providerId: String,
    @SerialName("provider_name") val providerName: String,
    @SerialName("model_slug") val modelSlug: String,
    @SerialName("display_name") val displayName: String,
    @SerialName("context_window") val contextWindow: Int,
    @SerialName("capability_tier") val capabilityTier: Int,
    @SerialName("speed_tier") val speedTier: Int,
    val tags: List<String>,
    @SerialName("input_modalities") val inputModalities: List<String> = listOf("text"),
    val enabled: Boolean,
    @SerialName("monthly_token_budget") val monthlyTokenBudget: Long,
    @SerialName("monthly_request_budget") val monthlyRequestBudget: Long,
    @SerialName("rpm_limit") val rpmLimit: Int,
    @SerialName("rpd_limit") val rpdLimit: Int,
    @SerialName("tpm_limit") val tpmLimit: Long,
    @SerialName("tpd_limit") val tpdLimit: Long,
    @SerialName("auto_skip_on_budget") val autoSkipOnBudget: Boolean
)

@Serializable
data class ModelWithBudgetDto(
    val model: ModelConfigDto,
    @SerialName("month_key") val monthKey: String,
    @SerialName("tokens_used_month") val tokensUsedMonth: Long,
    @SerialName("requests_used_month") val requestsUsedMonth: Long,
    @SerialName("tokens_used_today") val tokensUsedToday: Long,
    @SerialName("requests_used_today") val requestsUsedToday: Long,
    @SerialName("has_configured_key") val hasConfiguredKey: Boolean,
    @SerialName("has_active_key") val hasActiveKey: Boolean,
    @SerialName("avg_ttft_ms") val avgTtftMs: Double,
    @SerialName("success_rate") val successRate: Double
)

@Serializable
data class ModelSyncResultDto(
    @SerialName("provider_id") val providerId: String,
    @SerialName("provider_name") val providerName: String,
    @SerialName("added_count") val addedCount: Int,
    @SerialName("total_models") val totalModels: Int,
    val message: String
)

@Serializable
data class GlobalMonthlyQuotaDto(
    @SerialName("month_key") val monthKey: String,
    @SerialName("total_tokens_used") val totalTokensUsed: Long,
    @SerialName("total_token_budget") val totalTokenBudget: Long,
    @SerialName("total_requests_used") val totalRequestsUsed: Long,
    @SerialName("total_request_budget") val totalRequestBudget: Long,
    @SerialName("active_models_count") val activeModelsCount: Int,
    @SerialName("active_providers_count") val activeProvidersCount: Int
)

@Serializable
data class ModelsOverviewDto(
    @SerialName("global_quota") val globalQuota: GlobalMonthlyQuotaDto,
    val models: List<ModelWithBudgetDto>
)

@Serializable
data class UpdateModelBudgetInputDto(
    @SerialName("model_id") val modelId: String,
    val enabled: Boolean,
    @SerialName("monthly_token_budget") val monthlyTokenBudget: Long,
    @SerialName("monthly_request_budget") val monthlyRequestBudget: Long,
    @SerialName("rpm_limit") val rpmLimit: Int,
    @SerialName("rpd_limit") val rpdLimit: Int,
    @SerialName("auto_skip_on_budget") val autoSkipOnBudget: Boolean
)

@Serializable
data class AddCustomModelInputDto(
    @SerialName("provider_id") val providerId: String,
    @SerialName("model_slug") val modelSlug: String,
    @SerialName("display_name") val displayName: String,
    @SerialName("context_window") val contextWindow: Int,
    @SerialName("capability_tier") val capabilityTier: Int,
    val tags: List<String>,
    @SerialName("monthly_token_budget") val monthlyTokenBudget: Long,
    @SerialName("monthly_request_budget") val monthlyRequestBudget: Long
)

@Serializable
data class RoutingSettingsDto(
    @SerialName("active_strategy") val activeStrategy: String,
    @SerialName("active_chain_id") val activeChainId: String,
    @SerialName("max_fallback_hops") val maxFallbackHops: Int,
    @SerialName("base_cooldown_secs") val baseCooldownSecs: Int,
    @SerialName("budget_soft_cap_pct") val budgetSoftCapPct: Int,
    @SerialName("billing_cycle_day") val billingCycleDay: Int
)

@Serializable
data class FallbackChainItemDto(
    @SerialName("model_id") val modelId: String,
    @SerialName("model_name") val modelName: String,
    @SerialName("provider_id") val providerId: String,
    @SerialName("provider_name") val providerName: String,
    val position: Int,
    val enabled: Boolean,
    @SerialName("has_configured_key") val hasConfiguredKey: Boolean = false,
    @SerialName("model_enabled") val modelEnabled: Boolean = true,
    @SerialName("input_modalities") val inputModalities: List<String> = listOf("text")
)

@Serializable
data class FallbackChainDto(
    val id: String,
    val name: String,
    val description: String,
    val items: List<FallbackChainItemDto>
)

@Serializable
data class RoutingConfigSnapshotDto(
    val settings: RoutingSettingsDto,
    val chains: List<FallbackChainDto>
)

@Serializable
data class ChainItemOrderUpdateDto(
    @SerialName("model_id") val modelId: String,
    val enabled: Boolean
)

@Serializable
data class RouteCandidatePreviewDto(
    val rank: Int,
    @SerialName("model_id") val modelId: String,
    @SerialName("display_name") val displayName: String,
    @SerialName("provider_id") val providerId: String,
    @SerialName("provider_name") val providerName: String,
    val score: Double,
    val eligible: Boolean,
    @SerialName("skip_reason") val skipReason: String? = null,
    @SerialName("budget_pct_used") val budgetPctUsed: Double,
    @SerialName("success_rate") val successRate: Double,
    @SerialName("avg_ttft_ms") val avgTtftMs: Double
)

@Serializable
data class ConversationDto(
    val id: String,
    val title: String,
    @SerialName("created_at") val createdAt: Long,
    @SerialName("updated_at") val updatedAt: Long,
    @SerialName("last_model_name") val lastModelName: String? = null,
    @SerialName("last_provider_name") val lastProviderName: String? = null
)

@Serializable
data class ChatAttachmentDto(
    val id: String,
    val name: String,
    @SerialName("mime_type") val mimeType: String,
    val kind: String,
    @SerialName("size_bytes") val sizeBytes: Long,
    @SerialName("base64_data") val base64Data: String? = null,
    @SerialName("text_content") val textContent: String? = null
)

@Serializable
data class ChatMessageDto(
    val id: String,
    @SerialName("conversation_id") val conversationId: String,
    val role: String,
    val content: String,
    @SerialName("created_at") val createdAt: Long,
    val attachments: List<ChatAttachmentDto> = emptyList(),
    @SerialName("request_log_id") val requestLogId: String? = null,
    @SerialName("responded_model_id") val respondedModelId: String? = null,
    @SerialName("responded_model_name") val respondedModelName: String? = null,
    @SerialName("responded_provider_name") val respondedProviderName: String? = null,
    @SerialName("latency_ms") val latencyMs: Long? = null,
    @SerialName("ttft_ms") val ttftMs: Long? = null,
    @SerialName("tokens_in") val tokensIn: Long? = null,
    @SerialName("tokens_out") val tokensOut: Long? = null,
    @SerialName("fallback_count") val fallbackCount: Int? = null
)

@Serializable
data class SendChatRequestDto(
    @SerialName("conversation_id") val conversationId: String,
    val prompt: String,
    @SerialName("system_prompt") val systemPrompt: String? = null,
    val target: String? = null,
    val temperature: Float? = null,
    @SerialName("max_tokens") val maxTokens: Int? = null,
    val attachments: List<ChatAttachmentDto> = emptyList()
)

@Serializable
data class AttemptLogEntryDto(
    @SerialName("attempt_index") val attemptIndex: Int,
    @SerialName("model_id") val modelId: String,
    @SerialName("model_name") val modelName: String,
    @SerialName("provider_id") val providerId: String,
    @SerialName("provider_name") val providerName: String,
    @SerialName("key_id") val keyId: String,
    val outcome: String,
    @SerialName("http_status") val httpStatus: Int? = null,
    @SerialName("latency_ms") val latencyMs: Long,
    @SerialName("ttft_ms") val ttftMs: Long? = null,
    @SerialName("error_summary") val errorSummary: String? = null
)

@Serializable
data class RequestLogEntryDto(
    val id: String,
    @SerialName("conversation_id") val conversationId: String,
    @SerialName("prompt_preview") val promptPreview: String,
    @SerialName("strategy_used") val strategyUsed: String,
    @SerialName("chain_id") val chainId: String,
    val status: String,
    @SerialName("winning_model_id") val winningModelId: String? = null,
    @SerialName("winning_model_name") val winningModelName: String? = null,
    @SerialName("winning_provider_name") val winningProviderName: String? = null,
    @SerialName("total_latency_ms") val totalLatencyMs: Long,
    @SerialName("ttft_ms") val ttftMs: Long? = null,
    @SerialName("tokens_in") val tokensIn: Long,
    @SerialName("tokens_out") val tokensOut: Long,
    @SerialName("fallback_count") val fallbackCount: Int,
    @SerialName("created_at") val createdAt: Long,
    val attempts: List<AttemptLogEntryDto> = emptyList()
)

@Serializable
data class ModelShareStatDto(
    @SerialName("model_id") val modelId: String,
    @SerialName("model_name") val modelName: String,
    @SerialName("provider_id") val providerId: String,
    @SerialName("provider_name") val providerName: String,
    @SerialName("responses_count") val responsesCount: Long,
    @SerialName("share_pct") val sharePct: Double,
    @SerialName("tokens_total") val tokensTotal: Long,
    @SerialName("avg_latency_ms") val avgLatencyMs: Double,
    @SerialName("avg_ttft_ms") val avgTtftMs: Double
)

@Serializable
data class ProviderShareStatDto(
    @SerialName("provider_id") val providerId: String,
    @SerialName("provider_name") val providerName: String,
    @SerialName("responses_count") val responsesCount: Long,
    @SerialName("share_pct") val sharePct: Double,
    @SerialName("tokens_total") val tokensTotal: Long,
    @SerialName("fallback_wins") val fallbackWins: Long
)

@Serializable
data class AnalysisSummaryDto(
    @SerialName("month_key") val monthKey: String,
    @SerialName("total_requests") val totalRequests: Long,
    @SerialName("successful_requests") val successfulRequests: Long,
    @SerialName("failed_requests") val failedRequests: Long,
    @SerialName("fallback_triggered_count") val fallbackTriggeredCount: Long,
    @SerialName("success_rate_pct") val successRatePct: Double,
    @SerialName("total_tokens_in") val totalTokensIn: Long,
    @SerialName("total_tokens_out") val totalTokensOut: Long,
    @SerialName("avg_latency_ms") val avgLatencyMs: Double,
    @SerialName("avg_ttft_ms") val avgTtftMs: Double,
    @SerialName("model_shares") val modelShares: List<ModelShareStatDto>,
    @SerialName("provider_shares") val providerShares: List<ProviderShareStatDto>
)

@Serializable
data class StreamEventRaw(
    val type: String,
    @SerialName("request_id") val requestId: String,
    @SerialName("attempt_index") val attemptIndex: Int? = null,
    @SerialName("model_id") val modelId: String? = null,
    @SerialName("model_name") val modelName: String? = null,
    @SerialName("provider_name") val providerName: String? = null,
    val status: String? = null,
    val detail: String? = null,
    val delta: String? = null,
    val message: ChatMessageDto? = null,
    val error: String? = null,
    val attempts: List<AttemptLogEntryDto> = emptyList()
)
