package com.omnimind.app.ui

import android.app.Application
import android.net.Uri
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.omnimind.app.bridge.AddCustomModelInputDto
import com.omnimind.app.bridge.AnalysisSummaryDto
import com.omnimind.app.bridge.ChainItemOrderUpdateDto
import com.omnimind.app.bridge.ChatAttachmentDto
import com.omnimind.app.bridge.ChatMessageDto
import com.omnimind.app.bridge.ConversationDto
import com.omnimind.app.bridge.KeyTestResultDto
import com.omnimind.app.bridge.ModelsOverviewDto
import com.omnimind.app.bridge.OmniRepo
import com.omnimind.app.bridge.ProviderWithKeysDto
import com.omnimind.app.bridge.RequestLogEntryDto
import com.omnimind.app.bridge.RouteCandidatePreviewDto
import com.omnimind.app.bridge.RoutingConfigSnapshotDto
import com.omnimind.app.bridge.RoutingSettingsDto
import com.omnimind.app.bridge.SaveApiKeyInputDto
import com.omnimind.app.bridge.SendChatRequestDto
import com.omnimind.app.bridge.UpdateModelBudgetInputDto
import com.omnimind.app.security.KeystoreVault
import com.omnimind.app.ui.chat.AttachmentReader
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

data class LiveAttemptStatus(
    val attemptIndex: Int,
    val modelName: String,
    val providerName: String,
    val status: String,
    val detail: String? = null
)

data class OmniUiState(
    val isReady: Boolean = false,
    val splashProgress: Float = 0.15f,
    val splashStatus: String = "Unlocking Android Keystore vault...",
    val initError: String? = null,

    // Chat
    val conversations: List<ConversationDto> = emptyList(),
    val activeConversationId: String? = null,
    val messages: List<ChatMessageDto> = emptyList(),
    val selectedTarget: String = "auto",
    val isStreaming: Boolean = false,
    val activeRequestId: String? = null,
    val streamingContent: String = "",
    val liveAttempts: List<LiveAttemptStatus> = emptyList(),
    val pendingAttachments: List<ChatAttachmentDto> = emptyList(),
    val chatError: String? = null,

    // Providers
    val providers: List<ProviderWithKeysDto> = emptyList(),
    val testingKeyId: String? = null,
    val lastKeyTestResult: KeyTestResultDto? = null,

    // Models & Monthly Budget
    val modelsOverview: ModelsOverviewDto? = null,
    val isSyncingModels: Boolean = false,

    // Routing & Fallback
    val routingConfig: RoutingConfigSnapshotDto? = null,
    val routePreview: List<RouteCandidatePreviewDto> = emptyList(),

    // Analysis
    val analysisSummary: AnalysisSummaryDto? = null,
    val requestLogs: List<RequestLogEntryDto> = emptyList(),

    // Transient feedback
    val snackbarMessage: String? = null
)

class MainViewModel(application: Application) : AndroidViewModel(application) {
    private val _uiState = MutableStateFlow(OmniUiState())
    val uiState: StateFlow<OmniUiState> = _uiState.asStateFlow()

    init {
        bootstrap()
    }

    private fun bootstrap() {
        viewModelScope.launch {
            try {
                _uiState.update { it.copy(splashProgress = 0.25f, splashStatus = "Securing local AES-256-GCM key...") }
                val app = getApplication<Application>()
                val masterKey = KeystoreVault.getOrCreateMasterKeyBase64(app)
                val dbFile = File(app.filesDir, "omnimind.db")

                _uiState.update { it.copy(splashProgress = 0.55f, splashStatus = "Starting Rust routing engine...") }
                OmniRepo.init(dbFile.absolutePath, masterKey)

                _uiState.update { it.copy(splashProgress = 0.85f, splashStatus = "Loading models & monthly budgets...") }
                refreshAll()
                ensureInitialConversation()

                _uiState.update { it.copy(splashProgress = 1.0f, splashStatus = "Loading...") }
                delay(450)
                _uiState.update { it.copy(isReady = true) }

                // Sync live free models for any already-configured providers in the background
                launch {
                    runCatching { OmniRepo.syncAllConfiguredModels() }
                        .onSuccess { results ->
                            if (results.any { it.addedCount > 0 }) {
                                refreshAll()
                            }
                        }
                }
            } catch (t: Throwable) {
                _uiState.update {
                    it.copy(
                        splashProgress = 1.0f,
                        initError = "Initialization failed: ${t.message}"
                    )
                }
            }
        }
    }

    private suspend fun ensureInitialConversation() {
        val convs = OmniRepo.listConversations()
        if (convs.isEmpty()) {
            val created = OmniRepo.createConversation("New Chat")
            _uiState.update {
                it.copy(
                    conversations = listOf(created),
                    activeConversationId = created.id,
                    messages = emptyList()
                )
            }
        } else {
            val active = convs.first()
            val msgs = OmniRepo.getMessages(active.id)
            _uiState.update {
                it.copy(
                    conversations = convs,
                    activeConversationId = active.id,
                    messages = msgs
                )
            }
        }
    }

    fun refreshAll() {
        viewModelScope.launch {
            runCatching {
                val providers = OmniRepo.listProviders()
                val models = OmniRepo.listModelsOverview()
                val routing = OmniRepo.getRoutingConfig()
                val preview = OmniRepo.previewRoutingOrder(routing.settings.activeChainId)
                val analysis = OmniRepo.getAnalysisSummary()
                val logs = OmniRepo.getRequestLogs(80, 0)
                val convs = OmniRepo.listConversations()
                _uiState.update { state ->
                    val currentTarget = state.selectedTarget
                    val validTarget = if (currentTarget.startsWith("model:")) {
                        val mid = currentTarget.removePrefix("model:")
                        val stillEnabled = models.models.any { it.model.id == mid && it.model.enabled && it.hasConfiguredKey }
                        if (stillEnabled) currentTarget else "auto"
                    } else {
                        currentTarget
                    }
                    state.copy(
                        providers = providers,
                        modelsOverview = models,
                        routingConfig = routing,
                        routePreview = preview,
                        analysisSummary = analysis,
                        requestLogs = logs,
                        conversations = convs,
                        selectedTarget = validTarget
                    )
                }
            }.onFailure { err ->
                showMessage("Refresh error: ${err.message}")
            }
        }
    }

    fun selectConversation(convId: String) {
        viewModelScope.launch {
            runCatching {
                val msgs = OmniRepo.getMessages(convId)
                _uiState.update {
                    it.copy(
                        activeConversationId = convId,
                        messages = msgs,
                        chatError = null
                    )
                }
            }
        }
    }

    fun createNewConversation() {
        viewModelScope.launch {
            runCatching {
                val conv = OmniRepo.createConversation("New Chat")
                val convs = OmniRepo.listConversations()
                _uiState.update {
                    it.copy(
                        conversations = convs,
                        activeConversationId = conv.id,
                        messages = emptyList(),
                        chatError = null
                    )
                }
            }
        }
    }

    fun deleteConversation(convId: String) {
        viewModelScope.launch {
            runCatching {
                OmniRepo.deleteConversation(convId)
                ensureInitialConversation()
            }
        }
    }

    fun setTarget(target: String) {
        _uiState.update { it.copy(selectedTarget = target) }
    }

    fun addAttachmentsFromUris(uris: List<Uri>) {
        if (uris.isEmpty()) return
        viewModelScope.launch {
            val app = getApplication<Application>()
            val added = mutableListOf<ChatAttachmentDto>()
            for (uri in uris) {
                val res = withContext(Dispatchers.IO) {
                    runCatching { AttachmentReader.readFromUri(app, uri) }
                }
                res.onSuccess { added.add(it) }
                    .onFailure { err -> showMessage(err.message ?: "Could not attach file") }
            }
            if (added.isNotEmpty()) {
                _uiState.update { state ->
                    val combined = (state.pendingAttachments + added).take(5)
                    state.copy(pendingAttachments = combined, chatError = null)
                }
            }
        }
    }

    fun removePendingAttachment(attachmentId: String) {
        _uiState.update { state ->
            state.copy(pendingAttachments = state.pendingAttachments.filterNot { it.id == attachmentId })
        }
    }

    fun sendMessage(prompt: String, systemPrompt: String? = null) {
        val attachments = _uiState.value.pendingAttachments
        val trimmed = prompt.trim()
        if ((trimmed.isEmpty() && attachments.isEmpty()) || _uiState.value.isStreaming) return
        val effectivePrompt = trimmed.ifEmpty { "Please analyze the attached content." }

        viewModelScope.launch {
            val convId = _uiState.value.activeConversationId ?: run {
                val created = OmniRepo.createConversation(effectivePrompt.take(40))
                created.id
            }

            _uiState.update {
                it.copy(
                    activeConversationId = convId,
                    isStreaming = true,
                    streamingContent = "",
                    liveAttempts = emptyList(),
                    pendingAttachments = emptyList(),
                    chatError = null
                )
            }

            val req = SendChatRequestDto(
                conversationId = convId,
                prompt = effectivePrompt,
                systemPrompt = systemPrompt,
                target = _uiState.value.selectedTarget,
                attachments = attachments
            )

            // Refresh messages immediately so user's message appears once Rust persists it
            val flow = OmniRepo.streamChat(req)

            // Brief delay then reload messages to show persisted user bubble
            launch {
                delay(80)
                runCatching { OmniRepo.getMessages(convId) }.onSuccess { msgs ->
                    _uiState.update { it.copy(messages = msgs) }
                }
            }

            flow.collect { ev ->
                when (ev.type) {
                    "started" -> {
                        _uiState.update { it.copy(activeRequestId = ev.requestId) }
                    }

                    "routing_attempt" -> {
                        val attempt = LiveAttemptStatus(
                            attemptIndex = ev.attemptIndex ?: 1,
                            modelName = ev.modelName ?: "",
                            providerName = ev.providerName ?: "",
                            status = ev.status ?: "trying",
                            detail = ev.detail
                        )
                        _uiState.update { state ->
                            val updated = state.liveAttempts.filterNot { it.attemptIndex == attempt.attemptIndex } + attempt
                            state.copy(liveAttempts = updated.sortedBy { it.attemptIndex })
                        }
                    }

                    "token" -> {
                        val delta = ev.delta.orEmpty()
                        _uiState.update { state ->
                            state.copy(streamingContent = state.streamingContent + delta)
                        }
                    }

                    "complete" -> {
                        val msgs = runCatching { OmniRepo.getMessages(convId) }.getOrDefault(_uiState.value.messages)
                        _uiState.update {
                            it.copy(
                                isStreaming = false,
                                activeRequestId = null,
                                streamingContent = "",
                                messages = msgs
                            )
                        }
                        refreshAll()
                    }

                    "error" -> {
                        _uiState.update {
                            it.copy(
                                isStreaming = false,
                                activeRequestId = null,
                                streamingContent = "",
                                chatError = ev.error ?: "Request failed"
                            )
                        }
                        refreshAll()
                    }
                }
            }
        }
    }

    fun stopStreaming() {
        val reqId = _uiState.value.activeRequestId ?: return
        OmniRepo.cancelChat(reqId)
        _uiState.update {
            it.copy(
                isStreaming = false,
                activeRequestId = null
            )
        }
    }

    fun saveApiKey(providerId: String, label: String, rawKey: String, accountId: String?) {
        viewModelScope.launch {
            runCatching {
                OmniRepo.saveApiKey(
                    SaveApiKeyInputDto(
                        providerId = providerId,
                        label = label,
                        rawKey = rawKey,
                        accountId = accountId
                    )
                )
            }.onSuccess {
                showMessage("Key encrypted — syncing free models...")
                runCatching { OmniRepo.syncProviderModels(providerId) }
                    .onSuccess { syncRes ->
                        if (syncRes.totalModels > 0) {
                            showMessage("Key saved · ${syncRes.message}")
                        }
                    }
                refreshAll()
            }.onFailure { err ->
                showMessage(err.message ?: "Failed to save key")
            }
        }
    }

    fun syncProviderModels(providerId: String) {
        viewModelScope.launch {
            _uiState.update { it.copy(isSyncingModels = true) }
            runCatching { OmniRepo.syncProviderModels(providerId) }
                .onSuccess { res ->
                    showMessage("${res.providerName}: ${res.message}")
                    refreshAll()
                }
                .onFailure { err ->
                    showMessage("Sync failed: ${err.message}")
                }
            _uiState.update { it.copy(isSyncingModels = false) }
        }
    }

    fun syncAllConfiguredModels() {
        viewModelScope.launch {
            _uiState.update { it.copy(isSyncingModels = true) }
            runCatching { OmniRepo.syncAllConfiguredModels() }
                .onSuccess { list ->
                    val totalAdded = list.sumOf { it.addedCount }
                    val totalModels = list.sumOf { it.totalModels }
                    showMessage("Synced $totalModels free models ($totalAdded new)")
                    refreshAll()
                }
                .onFailure { err ->
                    showMessage("Sync failed: ${err.message}")
                }
            _uiState.update { it.copy(isSyncingModels = false) }
        }
    }

    fun deleteApiKey(keyId: String) {
        viewModelScope.launch {
            runCatching { OmniRepo.deleteApiKey(keyId) }
                .onSuccess {
                    showMessage("API key removed")
                    refreshAll()
                }
        }
    }

    fun testApiKey(keyId: String) {
        viewModelScope.launch {
            _uiState.update { it.copy(testingKeyId = keyId, lastKeyTestResult = null) }
            runCatching { OmniRepo.testApiKey(keyId) }
                .onSuccess { res ->
                    _uiState.update { it.copy(testingKeyId = null, lastKeyTestResult = res) }
                    showMessage(if (res.ok) "Key OK (${res.latencyMs}ms)" else "Key failed: ${res.message}")
                    refreshAll()
                }
                .onFailure { err ->
                    _uiState.update { it.copy(testingKeyId = null) }
                    showMessage("Test error: ${err.message}")
                }
        }
    }

    fun updateModelBudget(input: UpdateModelBudgetInputDto) {
        viewModelScope.launch {
            runCatching { OmniRepo.updateModelBudget(input) }
                .onSuccess {
                    showMessage("Model budget updated")
                    refreshAll()
                }
                .onFailure { showMessage("Update failed: ${it.message}") }
        }
    }

    fun addCustomModel(input: AddCustomModelInputDto) {
        viewModelScope.launch {
            runCatching { OmniRepo.addCustomModel(input) }
                .onSuccess {
                    showMessage("Added ${it.displayName}")
                    refreshAll()
                }
                .onFailure { showMessage("Failed to add model: ${it.message}") }
        }
    }

    fun updateRoutingSettings(settings: RoutingSettingsDto) {
        viewModelScope.launch {
            runCatching { OmniRepo.saveRoutingSettings(settings) }
                .onSuccess { refreshAll() }
                .onFailure { showMessage("Failed to save routing: ${it.message}") }
        }
    }

    fun updateFallbackChainOrder(chainId: String, items: List<ChainItemOrderUpdateDto>) {
        viewModelScope.launch {
            runCatching { OmniRepo.saveFallbackChainItems(chainId, items) }
                .onSuccess { refreshAll() }
                .onFailure { showMessage("Failed to reorder chain: ${it.message}") }
        }
    }

    fun showMessage(msg: String) {
        _uiState.update { it.copy(snackbarMessage = msg) }
    }

    fun clearSnackbar() {
        _uiState.update { it.copy(snackbarMessage = null) }
    }

    fun clearChatError() {
        _uiState.update { it.copy(chatError = null) }
    }
}
