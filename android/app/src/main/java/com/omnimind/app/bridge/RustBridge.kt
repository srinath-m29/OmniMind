package com.omnimind.app.bridge

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.withContext
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

interface StreamCallback {
    fun onEvent(eventJson: String)
}

object RustBridge {
    init {
        System.loadLibrary("omnimind_ffi")
    }

    val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }

    external fun initEngine(dbPath: String, masterKeyBase64: String): String
    external fun listProvidersWithKeys(): String
    external fun saveApiKey(inputJson: String): String
    external fun deleteApiKey(keyId: String): String
    external fun testApiKey(keyId: String): String
    external fun listModelsOverview(): String
    external fun updateModelBudget(inputJson: String): String
    external fun addCustomModel(inputJson: String): String
    external fun syncProviderModels(providerId: String): String
    external fun syncAllConfiguredModels(): String
    external fun getRoutingConfig(): String
    external fun saveRoutingSettings(settingsJson: String): String
    external fun saveFallbackChainItems(chainId: String, itemsJson: String): String
    external fun previewRoutingOrder(chainId: String): String
    external fun createConversation(title: String): String
    external fun listConversations(): String
    external fun deleteConversation(convId: String): String
    external fun getMessages(convId: String): String
    external fun startChatStream(requestJson: String, callback: StreamCallback): String
    external fun cancelRequest(requestId: String)
    external fun getAnalysisSummary(monthKey: String): String
    external fun getRequestLogs(limit: Int, offset: Int): String
}

object OmniRepo {
    private val json = RustBridge.json

    private inline fun <reified T> unwrap(raw: String): T {
        val env = json.decodeFromString<FfiEnvelope<T>>(raw)
        if (!env.ok || env.data == null) {
            throw IllegalStateException(env.error ?: "Unknown Rust backend error")
        }
        return env.data
    }

    suspend fun init(dbPath: String, masterKeyB64: String): Boolean = withContext(Dispatchers.IO) {
        unwrap(RustBridge.initEngine(dbPath, masterKeyB64))
    }

    suspend fun listProviders(): List<ProviderWithKeysDto> = withContext(Dispatchers.IO) {
        unwrap(RustBridge.listProvidersWithKeys())
    }

    suspend fun saveApiKey(input: SaveApiKeyInputDto): ApiKeySummaryDto = withContext(Dispatchers.IO) {
        unwrap(RustBridge.saveApiKey(json.encodeToString(input)))
    }

    suspend fun deleteApiKey(keyId: String): Boolean = withContext(Dispatchers.IO) {
        unwrap(RustBridge.deleteApiKey(keyId))
    }

    suspend fun testApiKey(keyId: String): KeyTestResultDto = withContext(Dispatchers.IO) {
        unwrap(RustBridge.testApiKey(keyId))
    }

    suspend fun listModelsOverview(): ModelsOverviewDto = withContext(Dispatchers.IO) {
        unwrap(RustBridge.listModelsOverview())
    }

    suspend fun updateModelBudget(input: UpdateModelBudgetInputDto): Boolean = withContext(Dispatchers.IO) {
        unwrap(RustBridge.updateModelBudget(json.encodeToString(input)))
    }

    suspend fun addCustomModel(input: AddCustomModelInputDto): ModelConfigDto = withContext(Dispatchers.IO) {
        unwrap(RustBridge.addCustomModel(json.encodeToString(input)))
    }

    suspend fun syncProviderModels(providerId: String): ModelSyncResultDto =
        withContext(Dispatchers.IO) {
            unwrap(RustBridge.syncProviderModels(providerId))
        }

    suspend fun syncAllConfiguredModels(): List<ModelSyncResultDto> =
        withContext(Dispatchers.IO) {
            unwrap(RustBridge.syncAllConfiguredModels())
        }

    suspend fun getRoutingConfig(): RoutingConfigSnapshotDto = withContext(Dispatchers.IO) {
        unwrap(RustBridge.getRoutingConfig())
    }

    suspend fun saveRoutingSettings(settings: RoutingSettingsDto): Boolean = withContext(Dispatchers.IO) {
        unwrap(RustBridge.saveRoutingSettings(json.encodeToString(settings)))
    }

    suspend fun saveFallbackChainItems(
        chainId: String,
        items: List<ChainItemOrderUpdateDto>
    ): Boolean = withContext(Dispatchers.IO) {
        unwrap(RustBridge.saveFallbackChainItems(chainId, json.encodeToString(items)))
    }

    suspend fun previewRoutingOrder(chainId: String = ""): List<RouteCandidatePreviewDto> =
        withContext(Dispatchers.IO) {
            unwrap(RustBridge.previewRoutingOrder(chainId))
        }

    suspend fun createConversation(title: String = "New Chat"): ConversationDto =
        withContext(Dispatchers.IO) {
            unwrap(RustBridge.createConversation(title))
        }

    suspend fun listConversations(): List<ConversationDto> = withContext(Dispatchers.IO) {
        unwrap(RustBridge.listConversations())
    }

    suspend fun deleteConversation(convId: String): Boolean = withContext(Dispatchers.IO) {
        unwrap(RustBridge.deleteConversation(convId))
    }

    suspend fun getMessages(convId: String): List<ChatMessageDto> = withContext(Dispatchers.IO) {
        unwrap(RustBridge.getMessages(convId))
    }

    fun streamChat(request: SendChatRequestDto): Flow<StreamEventRaw> = callbackFlow {
        var reqId = ""
        val cb = object : StreamCallback {
            override fun onEvent(eventJson: String) {
                val parsed = runCatching {
                    json.decodeFromString<StreamEventRaw>(eventJson)
                }.getOrNull() ?: return
                trySend(parsed)
                if (parsed.type == "complete" || parsed.type == "error") {
                    close()
                }
            }
        }
        val startRaw = RustBridge.startChatStream(json.encodeToString(request), cb)
        reqId = unwrap(startRaw)
        trySend(StreamEventRaw(type = "started", requestId = reqId))
        awaitClose {
            if (reqId.isNotEmpty()) {
                RustBridge.cancelRequest(reqId)
            }
        }
    }

    fun cancelChat(requestId: String) {
        RustBridge.cancelRequest(requestId)
    }

    suspend fun getAnalysisSummary(monthKey: String = ""): AnalysisSummaryDto =
        withContext(Dispatchers.IO) {
            unwrap(RustBridge.getAnalysisSummary(monthKey))
        }

    suspend fun getRequestLogs(limit: Int = 50, offset: Int = 0): List<RequestLogEntryDto> =
        withContext(Dispatchers.IO) {
            unwrap(RustBridge.getRequestLogs(limit, offset))
        }
}
