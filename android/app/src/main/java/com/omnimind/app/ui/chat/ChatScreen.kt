package com.omnimind.app.ui.chat

import android.graphics.BitmapFactory
import android.net.Uri
import android.util.Base64
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.filled.AddComment
import androidx.compose.material.icons.filled.AttachFile
import androidx.compose.material.icons.filled.AutoAwesome
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.DeleteOutline
import androidx.compose.material.icons.filled.Description
import androidx.compose.material.icons.filled.Forum
import androidx.compose.material.icons.filled.GraphicEq
import androidx.compose.material.icons.filled.Image
import androidx.compose.material.icons.filled.Key
import androidx.compose.material.icons.filled.Stop
import androidx.compose.material.icons.filled.SwapHoriz
import androidx.compose.material.icons.filled.Videocam
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omnimind.app.R
import com.omnimind.app.bridge.ChatAttachmentDto
import com.omnimind.app.bridge.ChatMessageDto
import com.omnimind.app.bridge.RequestLogEntryDto
import com.omnimind.app.ui.LiveAttemptStatus
import com.omnimind.app.ui.OmniUiState
import com.omnimind.app.ui.theme.OmniColors

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ChatScreen(
    state: OmniUiState,
    onSendMessage: (String) -> Unit,
    onStopStreaming: () -> Unit,
    onSelectTarget: (String) -> Unit,
    onAttachUris: (List<Uri>) -> Unit,
    onRemoveAttachment: (String) -> Unit,
    onDismissError: () -> Unit,
    onNewChat: () -> Unit,
    onSelectConversation: (String) -> Unit,
    onDeleteConversation: (String) -> Unit,
    onNavigateToProviders: () -> Unit,
    onNavigateToAnalysis: () -> Unit,
    onCopied: (String) -> Unit
) {
    var inputText by remember { mutableStateOf("") }
    var showTargetMenu by remember { mutableStateOf(false) }
    var showAttachMenu by remember { mutableStateOf(false) }
    var showConvSheet by remember { mutableStateOf(false) }
    var inspectedLog by remember { mutableStateOf<RequestLogEntryDto?>(null) }

    val imagePickerLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.PickMultipleVisualMedia(4)
    ) { uris ->
        if (uris.isNotEmpty()) {
            onAttachUris(uris)
        }
    }

    val filePickerLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenMultipleDocuments()
    ) { uris ->
        if (uris.isNotEmpty()) {
            onAttachUris(uris)
        }
    }

    val listState = rememberLazyListState()
    val clipboard = LocalClipboardManager.current
    val density = LocalDensity.current
    val imeBottom = WindowInsets.ime.getBottom(density)
    val hasAnyKey = state.providers.any { it.keys.isNotEmpty() }

    LaunchedEffect(state.messages.size, state.streamingContent.length, imeBottom) {
        val total = state.messages.size + if (state.isStreaming) 1 else 0
        if (total > 0) {
            listState.animateScrollToItem(total - 1)
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(OmniColors.Obsidian)
    ) {
        // Top Header Bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(OmniColors.SurfaceDark)
                .padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            IconButton(onClick = { showConvSheet = true }) {
                Icon(
                    imageVector = Icons.Default.Forum,
                    contentDescription = "Conversations",
                    tint = OmniColors.SilverWhite
                )
            }

            Box(modifier = Modifier.weight(1f)) {
                val targetLabel = formatTargetLabel(state)
                Surface(
                    shape = RoundedCornerShape(20.dp),
                    color = OmniColors.CardDark,
                    modifier = Modifier
                        .border(1.dp, OmniColors.BorderHairline, RoundedCornerShape(20.dp))
                        .clickable { showTargetMenu = true }
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Icon(
                            imageVector = Icons.Default.AutoAwesome,
                            contentDescription = null,
                            tint = OmniColors.Crimson,
                            modifier = Modifier.size(16.dp)
                        )
                        Spacer(modifier = Modifier.width(6.dp))
                        Text(
                            text = targetLabel,
                            style = MaterialTheme.typography.labelMedium,
                            color = OmniColors.SilverWhite,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                }

                DropdownMenu(
                    expanded = showTargetMenu,
                    onDismissRequest = { showTargetMenu = false },
                    modifier = Modifier.background(OmniColors.CardElevated)
                ) {
                    DropdownMenuItem(
                        text = { Text("Auto (Active Chain)", color = OmniColors.SilverWhite) },
                        onClick = {
                            onSelectTarget("auto")
                            showTargetMenu = false
                        }
                    )
                    state.routingConfig?.chains?.forEach { chain ->
                        DropdownMenuItem(
                            text = { Text("Chain: ${chain.name}", color = OmniColors.SilverWhite) },
                            onClick = {
                                onSelectTarget("chain:${chain.id}")
                                showTargetMenu = false
                            }
                        )
                    }
                    val readyModels = state.modelsOverview?.models
                        ?.filter { it.model.enabled && it.hasActiveKey }
                        .orEmpty()
                    if (readyModels.isNotEmpty()) {
                        HorizontalDivider(color = OmniColors.BorderHairline)
                        readyModels.forEach { m ->
                            val caps = formatModalityShort(m.model.inputModalities)
                            DropdownMenuItem(
                                text = {
                                    Column {
                                        Text(
                                            "${m.model.providerName} · ${m.model.displayName}",
                                            color = OmniColors.SilverWhite,
                                            fontSize = 13.sp
                                        )
                                        Text(
                                            text = "Supports: $caps",
                                            color = if (m.model.inputModalities.size > 1) OmniColors.Crimson else OmniColors.TextMuted,
                                            fontSize = 11.sp
                                        )
                                    }
                                },
                                onClick = {
                                    onSelectTarget("model:${m.model.id}")
                                    showTargetMenu = false
                                }
                            )
                        }
                    }
                }
            }

            IconButton(onClick = onNewChat) {
                Icon(
                    imageVector = Icons.Default.AddComment,
                    contentDescription = "New Chat",
                    tint = OmniColors.SilverWhite
                )
            }
        }

        HorizontalDivider(color = OmniColors.BorderHairline)

        // Chat Feed
        Box(modifier = Modifier.weight(1f)) {
            if (state.messages.isEmpty() && !state.isStreaming) {
                EmptyChatHero(
                    hasAnyKey = hasAnyKey,
                    onPromptClick = { prompt ->
                        inputText = prompt
                    },
                    onAddKeyClick = onNavigateToProviders
                )
            } else {
                LazyColumn(
                    state = listState,
                    contentPadding = PaddingValues(14.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                    modifier = Modifier.fillMaxSize()
                ) {
                    items(state.messages, key = { it.id }) { msg ->
                        MessageBubble(
                            message = msg,
                            onCopy = {
                                clipboard.setText(AnnotatedString(msg.content))
                                onCopied("Response copied")
                            },
                            onInspectAttribution = {
                                val log = state.requestLogs.firstOrNull { it.id == msg.requestLogId }
                                if (log != null) {
                                    inspectedLog = log
                                } else {
                                    onNavigateToAnalysis()
                                }
                            }
                        )
                    }

                    if (state.isStreaming) {
                        item(key = "streaming_bubble") {
                            StreamingBubble(
                                content = state.streamingContent,
                                attempts = state.liveAttempts
                            )
                        }
                    }
                }
            }
        }

        if (state.chatError != null) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Color(0xFF2B0B0E))
                    .padding(start = 14.dp, end = 6.dp, top = 6.dp, bottom = 6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = state.chatError,
                    color = OmniColors.RoseError,
                    fontSize = 12.sp,
                    modifier = Modifier.weight(1f)
                )
                IconButton(
                    onClick = onDismissError,
                    modifier = Modifier.size(28.dp)
                ) {
                    Icon(
                        imageVector = Icons.Default.Close,
                        contentDescription = "Dismiss error",
                        tint = OmniColors.RoseError,
                        modifier = Modifier.size(16.dp)
                    )
                }
            }
        }

        // Warning when a pinned model may not support attached media
        val pinnedModelId = state.selectedTarget.removePrefix("model:").takeIf {
            state.selectedTarget.startsWith("model:")
        }
        val pinnedModel = pinnedModelId?.let { mid ->
            state.modelsOverview?.models?.firstOrNull { it.model.id == mid }?.model
        }
        val missingRichModality = remember(state.pendingAttachments, pinnedModel) {
            if (pinnedModel == null) null
            else {
                state.pendingAttachments.firstOrNull { att ->
                    att.kind in listOf("image", "file", "audio", "video") &&
                        !pinnedModel.inputModalities.contains(att.kind)
                }?.kind
            }
        }
        if (missingRichModality != null && pinnedModel != null) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Color(0xFF281D06))
                    .clickable { onSelectTarget("auto") }
                    .padding(horizontal = 14.dp, vertical = 7.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "${pinnedModel.displayName} doesn't advertise $missingRichModality support. Tap to switch to Auto.",
                    color = OmniColors.Amber,
                    fontSize = 12.sp
                )
            }
        }

        // Composer
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(OmniColors.SurfaceDark)
                .border(1.dp, OmniColors.BorderHairline)
                .padding(horizontal = 10.dp, vertical = 8.dp)
        ) {
            if (state.pendingAttachments.isNotEmpty()) {
                LazyRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(bottom = 8.dp)
                ) {
                    items(state.pendingAttachments, key = { it.id }) { att ->
                        PendingAttachmentChip(
                            attachment = att,
                            onRemove = { onRemoveAttachment(att.id) }
                        )
                    }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.Bottom
            ) {
                Box {
                    IconButton(
                        onClick = { showAttachMenu = true },
                        enabled = !state.isStreaming,
                        modifier = Modifier
                            .size(46.dp)
                            .clip(CircleShape)
                            .background(OmniColors.CardDark)
                            .border(1.dp, OmniColors.BorderHairline, CircleShape)
                    ) {
                        Icon(
                            imageVector = Icons.Default.AttachFile,
                            contentDescription = "Attach image or file",
                            tint = OmniColors.SilverWhite
                        )
                    }

                    DropdownMenu(
                        expanded = showAttachMenu,
                        onDismissRequest = { showAttachMenu = false },
                        modifier = Modifier.background(OmniColors.CardElevated)
                    ) {
                        DropdownMenuItem(
                            leadingIcon = {
                                Icon(
                                    imageVector = Icons.Default.Image,
                                    contentDescription = null,
                                    tint = OmniColors.Crimson
                                )
                            },
                            text = {
                                Column {
                                    Text("Attach Images", color = OmniColors.SilverWhite, fontWeight = FontWeight.Medium)
                                    Text("Photos & screenshots (Vision models)", color = OmniColors.TextMuted, fontSize = 11.sp)
                                }
                            },
                            onClick = {
                                showAttachMenu = false
                                imagePickerLauncher.launch(
                                    PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)
                                )
                            }
                        )
                        DropdownMenuItem(
                            leadingIcon = {
                                Icon(
                                    imageVector = Icons.Default.Description,
                                    contentDescription = null,
                                    tint = OmniColors.Emerald
                                )
                            },
                            text = {
                                Column {
                                    Text("Attach Files / Docs", color = OmniColors.SilverWhite, fontWeight = FontWeight.Medium)
                                    Text("PDF, TXT, CSV, JSON, code & audio", color = OmniColors.TextMuted, fontSize = 11.sp)
                                }
                            },
                            onClick = {
                                showAttachMenu = false
                                filePickerLauncher.launch(arrayOf("*/*"))
                            }
                        )
                    }
                }

                Spacer(modifier = Modifier.width(8.dp))

                OutlinedTextField(
                    value = inputText,
                    onValueChange = { inputText = it },
                    placeholder = {
                        Text(
                            if (state.pendingAttachments.isEmpty()) "Ask OmniMind anything..." else "Add a message about your attachment...",
                            color = OmniColors.TextMuted
                        )
                    },
                    maxLines = 5,
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedContainerColor = OmniColors.CardDark,
                        unfocusedContainerColor = OmniColors.CardDark,
                        focusedBorderColor = OmniColors.Crimson,
                        unfocusedBorderColor = OmniColors.BorderHairline,
                        focusedTextColor = OmniColors.SilverWhite,
                        unfocusedTextColor = OmniColors.SilverWhite,
                        cursorColor = OmniColors.Crimson
                    ),
                    shape = RoundedCornerShape(18.dp),
                    modifier = Modifier.weight(1f)
                )

                Spacer(modifier = Modifier.width(8.dp))

                val canSend = inputText.isNotBlank() || state.pendingAttachments.isNotEmpty()
                if (state.isStreaming) {
                    IconButton(
                        onClick = onStopStreaming,
                        modifier = Modifier
                            .size(46.dp)
                            .clip(CircleShape)
                            .background(OmniColors.CrimsonMuted)
                    ) {
                        Icon(
                            imageVector = Icons.Default.Stop,
                            contentDescription = "Stop",
                            tint = OmniColors.SilverWhite
                        )
                    }
                } else {
                    IconButton(
                        onClick = {
                            if (canSend) {
                                onSendMessage(inputText)
                                inputText = ""
                            }
                        },
                        enabled = canSend,
                        modifier = Modifier
                            .size(46.dp)
                            .clip(CircleShape)
                            .background(
                                if (canSend) OmniColors.Crimson else OmniColors.CardElevated
                            )
                    ) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Filled.Send,
                            contentDescription = "Send",
                            tint = OmniColors.SilverWhite
                        )
                    }
                }
            }
        }
    }

    // Conversations Drawer Sheet
    if (showConvSheet) {
        ModalBottomSheet(
            onDismissRequest = { showConvSheet = false },
            containerColor = OmniColors.SurfaceDark
        ) {
            Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("Conversations", style = MaterialTheme.typography.titleLarge)
                    Button(
                        onClick = {
                            onNewChat()
                            showConvSheet = false
                        },
                        colors = ButtonDefaults.buttonColors(containerColor = OmniColors.Crimson)
                    ) {
                        Text("New Chat")
                    }
                }
                Spacer(modifier = Modifier.height(12.dp))
                state.conversations.forEach { conv ->
                    val isSelected = conv.id == state.activeConversationId
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(12.dp))
                            .background(if (isSelected) OmniColors.CardElevated else Color.Transparent)
                            .clickable {
                                onSelectConversation(conv.id)
                                showConvSheet = false
                            }
                            .padding(12.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = conv.title,
                                color = OmniColors.SilverWhite,
                                fontWeight = if (isSelected) FontWeight.SemiBold else FontWeight.Normal,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            if (conv.lastModelName != null) {
                                Text(
                                    text = "Last: ${conv.lastProviderName} · ${conv.lastModelName}",
                                    color = OmniColors.TextMuted,
                                    fontSize = 11.sp
                                )
                            }
                        }
                        IconButton(onClick = { onDeleteConversation(conv.id) }) {
                            Icon(
                                imageVector = Icons.Default.DeleteOutline,
                                contentDescription = "Delete",
                                tint = OmniColors.TextMuted
                            )
                        }
                    }
                }
                Spacer(modifier = Modifier.height(24.dp))
            }
        }
    }

    // Attribution Trace Sheet
    inspectedLog?.let { log ->
        ModalBottomSheet(
            onDismissRequest = { inspectedLog = null },
            containerColor = OmniColors.SurfaceDark
        ) {
            Column(modifier = Modifier.padding(18.dp)) {
                Text("Response Trace", style = MaterialTheme.typography.titleLarge)
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = "Strategy: ${log.strategyUsed} · Chain: ${log.chainId} · ${log.totalLatencyMs}ms",
                    color = OmniColors.TextSecondary,
                    fontSize = 12.sp
                )
                Spacer(modifier = Modifier.height(12.dp))
                log.attempts.forEach { att ->
                    val ok = att.outcome == "ok"
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 4.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .background(OmniColors.CardDark)
                            .border(
                                1.dp,
                                if (ok) OmniColors.Emerald.copy(alpha = 0.5f) else OmniColors.BorderHairline,
                                RoundedCornerShape(10.dp)
                            )
                            .padding(10.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = "#${att.attemptIndex}",
                            color = if (ok) OmniColors.Emerald else OmniColors.Amber,
                            fontWeight = FontWeight.Bold,
                            fontSize = 12.sp
                        )
                        Spacer(modifier = Modifier.width(10.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "${att.providerName} · ${att.modelName}",
                                color = OmniColors.SilverWhite,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Medium
                            )
                            Text(
                                text = if (ok) "200 OK · TTFT ${att.ttftMs ?: att.latencyMs}ms · Total ${att.latencyMs}ms"
                                else "${att.outcome} · ${att.errorSummary.orEmpty()}",
                                color = if (ok) OmniColors.Emerald else OmniColors.RoseError,
                                fontSize = 11.sp
                            )
                        }
                    }
                }
                Spacer(modifier = Modifier.height(12.dp))
                OutlinedButton(
                    onClick = {
                        inspectedLog = null
                        onNavigateToAnalysis()
                    },
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text("Open Full Analysis Tab", color = OmniColors.SilverWhite)
                }
                Spacer(modifier = Modifier.height(20.dp))
            }
        }
    }
}

@Composable
private fun EmptyChatHero(
    hasAnyKey: Boolean,
    onPromptClick: (String) -> Unit,
    onAddKeyClick: () -> Unit
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center
    ) {
        Image(
            painter = painterResource(id = R.drawable.omnimind_logo),
            contentDescription = "OmniMind",
            modifier = Modifier.size(84.dp)
        )
        Spacer(modifier = Modifier.height(14.dp))
        Text("OmniMind", style = MaterialTheme.typography.headlineMedium)
        Text(
            text = "One Interface. Infinite Intelligence.",
            color = OmniColors.TextSecondary,
            fontSize = 13.sp
        )
        Spacer(modifier = Modifier.height(20.dp))

        if (!hasAnyKey) {
            Surface(
                shape = RoundedCornerShape(16.dp),
                color = OmniColors.CardDark,
                modifier = Modifier
                    .fillMaxWidth()
                    .border(1.dp, OmniColors.Crimson.copy(alpha = 0.6f), RoundedCornerShape(16.dp))
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Text(
                        "Connect at least one provider API key to start chatting",
                        color = OmniColors.SilverWhite,
                        fontWeight = FontWeight.Medium,
                        fontSize = 14.sp
                    )
                    Spacer(modifier = Modifier.height(10.dp))
                    Button(
                        onClick = onAddKeyClick,
                        colors = ButtonDefaults.buttonColors(containerColor = OmniColors.Crimson)
                    ) {
                        Icon(Icons.Default.Key, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("Add Provider API Key")
                    }
                }
            }
        } else {
            val suggestions = listOf(
                "Compare Rust async channels vs mutexes in 5 bullets",
                "Write a clean Kotlin Jetpack Compose countdown timer",
                "Explain how fallback routing avoids HTTP 429 rate limits"
            )
            suggestions.forEach { prompt ->
                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = OmniColors.CardDark,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 4.dp)
                        .border(1.dp, OmniColors.BorderHairline, RoundedCornerShape(12.dp))
                        .clickable { onPromptClick(prompt) }
                ) {
                    Text(
                        text = prompt,
                        color = OmniColors.TextSecondary,
                        fontSize = 13.sp,
                        modifier = Modifier.padding(12.dp)
                    )
                }
            }
        }
    }
}

@Composable
private fun MessageBubble(
    message: ChatMessageDto,
    onCopy: () -> Unit,
    onInspectAttribution: () -> Unit
) {
    val isUser = message.role == "user"
    Column(
        modifier = Modifier.fillMaxWidth(),
        horizontalAlignment = if (isUser) Alignment.End else Alignment.Start
    ) {
        Surface(
            shape = RoundedCornerShape(
                topStart = 16.dp,
                topEnd = 16.dp,
                bottomStart = if (isUser) 16.dp else 4.dp,
                bottomEnd = if (isUser) 4.dp else 16.dp
            ),
            color = if (isUser) Color(0xFF2B0B10) else OmniColors.CardDark,
            modifier = Modifier
                .widthIn(max = 330.dp)
                .border(
                    1.dp,
                    if (isUser) OmniColors.Crimson.copy(alpha = 0.5f) else OmniColors.BorderHairline,
                    RoundedCornerShape(
                        topStart = 16.dp,
                        topEnd = 16.dp,
                        bottomStart = if (isUser) 16.dp else 4.dp,
                        bottomEnd = if (isUser) 4.dp else 16.dp
                    )
                )
        ) {
            SelectionContainer {
                Column(modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp)) {
                    if (message.attachments.isNotEmpty()) {
                        Column(
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                            modifier = Modifier.padding(bottom = 6.dp)
                        ) {
                            message.attachments.forEach { att ->
                                Surface(
                                    shape = RoundedCornerShape(8.dp),
                                    color = OmniColors.CardElevated.copy(alpha = 0.85f)
                                ) {
                                    Row(
                                        modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(5.dp)
                                    ) {
                                        Icon(
                                            imageVector = attachmentIcon(att.kind),
                                            contentDescription = null,
                                            tint = if (att.kind == "image") OmniColors.Crimson else OmniColors.SilverWhite,
                                            modifier = Modifier.size(13.dp)
                                        )
                                        Text(
                                            text = "${att.name} · ${formatSizeKb(att.sizeBytes)}",
                                            color = OmniColors.TextSecondary,
                                            fontSize = 11.sp,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis
                                        )
                                    }
                                }
                            }
                        }
                    }
                    Text(
                        text = message.content,
                        color = OmniColors.SilverWhite,
                        fontSize = 14.sp,
                        lineHeight = 20.sp
                    )
                }
            }
        }

        if (!isUser) {
            Spacer(modifier = Modifier.height(4.dp))
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                if (message.respondedModelName != null) {
                    val fb = message.fallbackCount ?: 0
                    val fbLabel = if (fb > 0) " · Fallback #$fb" else ""
                    val lat = message.latencyMs?.let { " · ${it}ms" } ?: ""
                    Surface(
                        shape = RoundedCornerShape(10.dp),
                        color = OmniColors.SurfaceDark,
                        modifier = Modifier
                            .border(1.dp, OmniColors.BorderHairline, RoundedCornerShape(10.dp))
                            .clickable { onInspectAttribution() }
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            if (fb > 0) {
                                Icon(
                                    imageVector = Icons.Default.SwapHoriz,
                                    contentDescription = null,
                                    tint = OmniColors.Amber,
                                    modifier = Modifier.size(12.dp)
                                )
                                Spacer(modifier = Modifier.width(4.dp))
                            }
                            Text(
                                text = "${message.respondedProviderName} · ${message.respondedModelName}$lat$fbLabel",
                                style = MaterialTheme.typography.labelSmall,
                                color = if (fb > 0) OmniColors.Amber else OmniColors.Emerald
                            )
                        }
                    }
                }
                IconButton(
                    onClick = onCopy,
                    modifier = Modifier.size(24.dp)
                ) {
                    Icon(
                        imageVector = Icons.Default.ContentCopy,
                        contentDescription = "Copy",
                        tint = OmniColors.TextMuted,
                        modifier = Modifier.size(14.dp)
                    )
                }
            }
        }
    }
}

@Composable
private fun StreamingBubble(
    content: String,
    attempts: List<LiveAttemptStatus>
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        if (attempts.isNotEmpty()) {
            val latest = attempts.last()
            val statusColor = when (latest.status) {
                "trying" -> OmniColors.SilverWhite
                else -> OmniColors.Amber
            }
            Text(
                text = "Attempt #${latest.attemptIndex}: ${latest.providerName} · ${latest.modelName} (${latest.status})",
                style = MaterialTheme.typography.labelSmall,
                color = statusColor,
                modifier = Modifier.padding(bottom = 4.dp)
            )
        }
        Surface(
            shape = RoundedCornerShape(16.dp),
            color = OmniColors.CardDark,
            modifier = Modifier
                .widthIn(max = 330.dp)
                .border(1.dp, OmniColors.Crimson.copy(alpha = 0.45f), RoundedCornerShape(16.dp))
        ) {
            Text(
                text = if (content.isEmpty()) "Routing request..." else content,
                color = OmniColors.SilverWhite,
                fontSize = 14.sp,
                lineHeight = 20.sp,
                modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp)
            )
        }
    }
}

private fun formatTargetLabel(state: OmniUiState): String {
    val t = state.selectedTarget
    val strat = state.routingConfig?.settings?.activeStrategy?.replaceFirstChar { it.uppercase() } ?: "Balanced"
    return when {
        t == "auto" -> "Auto · $strat"
        t.startsWith("chain:") -> {
            val cid = t.removePrefix("chain:")
            val name = state.routingConfig?.chains?.firstOrNull { it.id == cid }?.name ?: cid
            "Chain: $name · $strat"
        }
        t.startsWith("model:") -> {
            val mid = t.removePrefix("model:")
            state.modelsOverview?.models?.firstOrNull { it.model.id == mid }?.model?.displayName ?: mid
        }
        else -> "Auto · $strat"
    }
}

@Composable
private fun PendingAttachmentChip(
    attachment: ChatAttachmentDto,
    onRemove: () -> Unit
) {
    val bitmap = remember(attachment.id, attachment.base64Data) {
        if (attachment.kind == "image" && !attachment.base64Data.isNullOrBlank()) {
            runCatching {
                val bytes = Base64.decode(attachment.base64Data, Base64.DEFAULT)
                BitmapFactory.decodeByteArray(bytes, 0, bytes.size)?.asImageBitmap()
            }.getOrNull()
        } else null
    }

    Surface(
        shape = RoundedCornerShape(12.dp),
        color = OmniColors.CardElevated,
        modifier = Modifier.border(1.dp, OmniColors.BorderHairline, RoundedCornerShape(12.dp))
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 8.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            if (bitmap != null) {
                Image(
                    bitmap = bitmap,
                    contentDescription = attachment.name,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier
                        .size(36.dp)
                        .clip(RoundedCornerShape(8.dp))
                )
            } else {
                Icon(
                    imageVector = attachmentIcon(attachment.kind),
                    contentDescription = null,
                    tint = if (attachment.kind == "file") OmniColors.Emerald else OmniColors.SilverWhite,
                    modifier = Modifier.size(20.dp)
                )
            }
            Column(modifier = Modifier.widthIn(max = 130.dp)) {
                Text(
                    text = attachment.name,
                    color = OmniColors.SilverWhite,
                    fontSize = 11.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                Text(
                    text = formatSizeKb(attachment.sizeBytes),
                    color = OmniColors.TextMuted,
                    fontSize = 10.sp
                )
            }
            IconButton(
                onClick = onRemove,
                modifier = Modifier.size(22.dp)
            ) {
                Icon(
                    imageVector = Icons.Default.Close,
                    contentDescription = "Remove attachment",
                    tint = OmniColors.TextSecondary,
                    modifier = Modifier.size(14.dp)
                )
            }
        }
    }
}

private fun attachmentIcon(kind: String) = when (kind) {
    "image" -> Icons.Default.Image
    "audio" -> Icons.Default.GraphicEq
    "video" -> Icons.Default.Videocam
    else -> Icons.Default.Description
}

private fun formatModalityShort(modalities: List<String>): String {
    val parts = mutableListOf("Text")
    if (modalities.contains("image")) parts.add("Images")
    if (modalities.contains("file")) parts.add("Files/PDF")
    if (modalities.contains("audio")) parts.add("Audio")
    if (modalities.contains("video")) parts.add("Video")
    return parts.joinToString(" · ")
}

private fun formatSizeKb(bytes: Long): String = when {
    bytes >= 1_048_576L -> String.format("%.1f MB", bytes / 1_048_576.0)
    bytes >= 1024L -> "${(bytes / 1024L).coerceAtLeast(1)} KB"
    else -> "$bytes B"
}
