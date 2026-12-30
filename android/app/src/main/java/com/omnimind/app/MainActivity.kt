package com.omnimind.app

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.Crossfade
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.AltRoute
import androidx.compose.material.icons.filled.Analytics
import androidx.compose.material.icons.filled.ChatBubble
import androidx.compose.material.icons.filled.Key
import androidx.compose.material.icons.filled.Memory
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.lifecycle.viewmodel.compose.viewModel
import com.omnimind.app.ui.MainViewModel
import com.omnimind.app.ui.analysis.AnalysisScreen
import com.omnimind.app.ui.chat.ChatScreen
import com.omnimind.app.ui.models.ModelsScreen
import com.omnimind.app.ui.providers.ProvidersScreen
import com.omnimind.app.ui.routing.RoutingScreen
import com.omnimind.app.ui.splash.SplashScreen
import com.omnimind.app.ui.theme.OmniColors
import com.omnimind.app.ui.theme.OmniMindTheme

private enum class OmniTab(val label: String, val icon: ImageVector) {
    Chat("Chat", Icons.Default.ChatBubble),
    Providers("Keys", Icons.Default.Key),
    Models("Models", Icons.Default.Memory),
    Routing("Routing", Icons.AutoMirrored.Filled.AltRoute),
    Analysis("Analysis", Icons.Default.Analytics)
}

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            OmniMindTheme {
                val vm: MainViewModel = viewModel()
                val state by vm.uiState.collectAsState()

                Crossfade(targetState = state.isReady, label = "splashToMain") { ready ->
                    if (!ready) {
                        SplashScreen(
                            progress = state.splashProgress,
                            statusText = state.splashStatus,
                            errorText = state.initError
                        )
                    } else {
                        OmniMindMainShell(vm = vm)
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun OmniMindMainShell(vm: MainViewModel) {
    val state by vm.uiState.collectAsState()
    var activeTab by remember { mutableStateOf(OmniTab.Chat) }
    val snackbarHostState = remember { SnackbarHostState() }
    val density = LocalDensity.current
    val isImeVisible = WindowInsets.ime.getBottom(density) > 0

    LaunchedEffect(state.snackbarMessage) {
        val msg = state.snackbarMessage
        if (msg != null) {
            snackbarHostState.showSnackbar(msg)
            vm.clearSnackbar()
        }
    }

    Scaffold(
        containerColor = OmniColors.Obsidian,
        snackbarHost = { SnackbarHost(snackbarHostState) },
        bottomBar = {
            if (!(activeTab == OmniTab.Chat && isImeVisible)) {
                NavigationBar(
                    containerColor = OmniColors.SurfaceDark,
                    contentColor = OmniColors.SilverWhite
                ) {
                    OmniTab.entries.forEach { tab ->
                        val selected = activeTab == tab
                        NavigationBarItem(
                            selected = selected,
                            onClick = { activeTab = tab },
                            icon = { Icon(tab.icon, contentDescription = tab.label) },
                            label = { Text(tab.label) },
                            colors = NavigationBarItemDefaults.colors(
                                selectedIconColor = OmniColors.Crimson,
                                selectedTextColor = OmniColors.SilverWhite,
                                indicatorColor = OmniColors.CrimsonMuted,
                                unselectedIconColor = OmniColors.TextMuted,
                                unselectedTextColor = OmniColors.TextMuted
                            )
                        )
                    }
                }
            }
        }
    ) { padding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .consumeWindowInsets(padding)
                .imePadding()
        ) {
            when (activeTab) {
                OmniTab.Chat -> ChatScreen(
                    state = state,
                    onSendMessage = { vm.sendMessage(it) },
                    onStopStreaming = { vm.stopStreaming() },
                    onSelectTarget = { vm.setTarget(it) },
                    onAttachUris = { vm.addAttachmentsFromUris(it) },
                    onRemoveAttachment = { vm.removePendingAttachment(it) },
                    onDismissError = { vm.clearChatError() },
                    onNewChat = { vm.createNewConversation() },
                    onSelectConversation = { vm.selectConversation(it) },
                    onDeleteConversation = { vm.deleteConversation(it) },
                    onNavigateToProviders = { activeTab = OmniTab.Providers },
                    onNavigateToAnalysis = { activeTab = OmniTab.Analysis },
                    onCopied = { vm.showMessage(it) }
                )
                OmniTab.Providers -> ProvidersScreen(
                    state = state,
                    onSaveApiKey = { pid, label, rawKey, acctId ->
                        vm.saveApiKey(pid, label, rawKey, acctId)
                    },
                    onDeleteApiKey = { vm.deleteApiKey(it) },
                    onTestApiKey = { vm.testApiKey(it) },
                    onSyncProviderModels = { vm.syncProviderModels(it) }
                )
                OmniTab.Models -> ModelsScreen(
                    state = state,
                    onUpdateBudget = { vm.updateModelBudget(it) },
                    onAddCustomModel = { vm.addCustomModel(it) },
                    onSyncAllModels = { vm.syncAllConfiguredModels() },
                    onUpdateQuotaSettings = { vm.updateRoutingSettings(it) },
                    onNavigateToKeys = { activeTab = OmniTab.Providers }
                )
                OmniTab.Routing -> RoutingScreen(
                    state = state,
                    onUpdateSettings = { vm.updateRoutingSettings(it) },
                    onUpdateChainOrder = { cid, items -> vm.updateFallbackChainOrder(cid, items) }
                )
                OmniTab.Analysis -> AnalysisScreen(state = state)
            }
        }
    }
}
