package com.omnimind.app.ui.providers

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.DeleteOutline
import androidx.compose.material.icons.filled.Key
import androidx.compose.material.icons.filled.NetworkCheck
import androidx.compose.material.icons.filled.Sync
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omnimind.app.bridge.ProviderWithKeysDto
import com.omnimind.app.ui.OmniUiState
import com.omnimind.app.ui.theme.OmniColors

@Composable
fun ProvidersScreen(
    state: OmniUiState,
    onSaveApiKey: (providerId: String, label: String, rawKey: String, accountId: String?) -> Unit,
    onDeleteApiKey: (keyId: String) -> Unit,
    onTestApiKey: (keyId: String) -> Unit,
    onSyncProviderModels: (providerId: String) -> Unit
) {
    // Only display providers that have at least one API key added
    val configuredProviders = remember(state.providers) {
        state.providers.filter { it.keys.isNotEmpty() }
    }

    var addingForProvider by remember { mutableStateOf<ProviderWithKeysDto?>(null) }
    var showPickProviderDialog by remember { mutableStateOf(false) }

    val totalKeys = configuredProviders.sumOf { it.keys.size }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(OmniColors.Obsidian)
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(OmniColors.SurfaceDark)
                .padding(horizontal = 16.dp, vertical = 14.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text("API Keys", style = MaterialTheme.typography.headlineMedium)
                Spacer(modifier = Modifier.height(2.dp))
                Text(
                    text = "${configuredProviders.size} provider(s) · $totalKeys encrypted key(s)",
                    color = OmniColors.TextSecondary,
                    fontSize = 12.sp
                )
            }
            Button(
                onClick = { showPickProviderDialog = true },
                colors = ButtonDefaults.buttonColors(containerColor = OmniColors.Crimson),
                shape = RoundedCornerShape(12.dp),
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 10.dp)
            ) {
                Icon(Icons.Default.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(modifier = Modifier.width(6.dp))
                Text("Add Key", fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
            }
        }
        HorizontalDivider(color = OmniColors.BorderHairline)

        if (configuredProviders.isEmpty()) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(24.dp),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                Icon(
                    imageVector = Icons.Default.Key,
                    contentDescription = null,
                    tint = OmniColors.Crimson,
                    modifier = Modifier.size(48.dp)
                )
                Spacer(modifier = Modifier.height(14.dp))
                Text(
                    text = "No API Keys Added Yet",
                    style = MaterialTheme.typography.titleLarge
                )
                Spacer(modifier = Modifier.height(6.dp))
                Text(
                    text = "Tap Add Key to connect Google Gemini, Groq, Cerebras, OpenRouter, NVIDIA NIM, Mistral, GitHub Models, HuggingFace, or Cloudflare.",
                    color = OmniColors.TextSecondary,
                    fontSize = 13.sp
                )
                Spacer(modifier = Modifier.height(18.dp))
                Button(
                    onClick = { showPickProviderDialog = true },
                    colors = ButtonDefaults.buttonColors(containerColor = OmniColors.Crimson),
                    shape = RoundedCornerShape(12.dp)
                ) {
                    Icon(Icons.Default.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("Add Provider API Key")
                }
            }
        } else {
            LazyColumn(
                contentPadding = PaddingValues(14.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
                modifier = Modifier.fillMaxSize()
            ) {
                items(configuredProviders, key = { it.provider.id }) { item ->
                    ProviderCard(
                        item = item,
                        testingKeyId = state.testingKeyId,
                        isSyncing = state.isSyncingModels,
                        onAddKey = { addingForProvider = item },
                        onTestKey = onTestApiKey,
                        onDeleteKey = onDeleteApiKey,
                        onSyncModels = { onSyncProviderModels(item.provider.id) }
                    )
                }
            }
        }
    }

    if (showPickProviderDialog && state.providers.isNotEmpty()) {
        PickProviderAndAddKeyDialog(
            providers = state.providers,
            onDismiss = { showPickProviderDialog = false },
            onSave = { providerId, label, rawKey, acctId ->
                onSaveApiKey(providerId, label, rawKey, acctId)
                showPickProviderDialog = false
            }
        )
    }

    addingForProvider?.let { target ->
        AddApiKeyDialog(
            provider = target,
            onDismiss = { addingForProvider = null },
            onSave = { label, rawKey, acctId ->
                onSaveApiKey(target.provider.id, label, rawKey, acctId)
                addingForProvider = null
            }
        )
    }
}

@Composable
private fun ProviderCard(
    item: ProviderWithKeysDto,
    testingKeyId: String?,
    isSyncing: Boolean,
    onAddKey: () -> Unit,
    onTestKey: (String) -> Unit,
    onDeleteKey: (String) -> Unit,
    onSyncModels: () -> Unit
) {
    val activeCount = item.keys.count { it.status == "active" }
    Surface(
        shape = RoundedCornerShape(16.dp),
        color = OmniColors.CardDark,
        modifier = Modifier
            .fillMaxWidth()
            .border(
                1.dp,
                if (activeCount > 0) OmniColors.Emerald.copy(alpha = 0.35f) else OmniColors.BorderHairline,
                RoundedCornerShape(16.dp)
            )
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = item.provider.name,
                        style = MaterialTheme.typography.titleMedium
                    )
                    Text(
                        text = "${item.modelCount} synced models · ${item.provider.docsUrl}",
                        color = OmniColors.TextMuted,
                        fontSize = 11.sp
                    )
                }

                Surface(
                    shape = RoundedCornerShape(10.dp),
                    color = if (activeCount > 0) OmniColors.Emerald.copy(alpha = 0.14f) else OmniColors.CardElevated
                ) {
                    Text(
                        text = "$activeCount Active",
                        color = if (activeCount > 0) OmniColors.Emerald else OmniColors.Amber,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp)
                    )
                }
            }

            Spacer(modifier = Modifier.height(10.dp))
            item.keys.forEach { key ->
                val statusColor = when (key.status) {
                    "active" -> OmniColors.Emerald
                    "cooldown" -> OmniColors.Amber
                    else -> OmniColors.RoseError
                }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 4.dp)
                        .background(OmniColors.SurfaceDark, RoundedCornerShape(10.dp))
                        .border(1.dp, OmniColors.BorderHairline, RoundedCornerShape(10.dp))
                        .padding(horizontal = 10.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Icon(
                        imageVector = Icons.Default.Key,
                        contentDescription = null,
                        tint = statusColor,
                        modifier = Modifier.size(16.dp)
                    )
                    Spacer(modifier = Modifier.width(8.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "${key.label} (${key.maskedKey})",
                            color = OmniColors.SilverWhite,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Medium
                        )
                        Text(
                            text = buildString {
                                append(key.status.uppercase())
                                if (!key.lastError.isNullOrBlank()) {
                                    append(" · ")
                                    append(key.lastError.take(60))
                                }
                            },
                            color = statusColor,
                            fontSize = 11.sp
                        )
                    }
                    if (testingKeyId == key.id) {
                        CircularProgressIndicator(
                            modifier = Modifier.size(20.dp),
                            color = OmniColors.Crimson,
                            strokeWidth = 2.dp
                        )
                    } else {
                        IconButton(
                            onClick = { onTestKey(key.id) },
                            modifier = Modifier.size(36.dp)
                        ) {
                            Icon(
                                imageVector = Icons.Default.NetworkCheck,
                                contentDescription = "Test Key",
                                tint = OmniColors.SilverWhite,
                                modifier = Modifier.size(18.dp)
                            )
                        }
                    }
                    IconButton(
                        onClick = { onDeleteKey(key.id) },
                        modifier = Modifier.size(36.dp)
                    ) {
                        Icon(
                            imageVector = Icons.Default.DeleteOutline,
                            contentDescription = "Delete Key",
                            tint = OmniColors.TextMuted,
                            modifier = Modifier.size(18.dp)
                        )
                    }
                }
            }

            Spacer(modifier = Modifier.height(10.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                OutlinedButton(
                    onClick = onAddKey,
                    modifier = Modifier.weight(1f),
                    shape = RoundedCornerShape(10.dp)
                ) {
                    Icon(Icons.Default.Add, contentDescription = null, modifier = Modifier.size(16.dp), tint = OmniColors.Crimson)
                    Spacer(modifier = Modifier.width(4.dp))
                    Text("Add Rotation Key", color = OmniColors.SilverWhite, fontSize = 12.sp)
                }
                OutlinedButton(
                    onClick = onSyncModels,
                    enabled = !isSyncing,
                    modifier = Modifier.weight(1f),
                    shape = RoundedCornerShape(10.dp)
                ) {
                    Icon(Icons.Default.Sync, contentDescription = null, modifier = Modifier.size(16.dp), tint = OmniColors.SilverWhite)
                    Spacer(modifier = Modifier.width(4.dp))
                    Text("Sync Models", color = OmniColors.SilverWhite, fontSize = 12.sp)
                }
            }
        }
    }
}

@Composable
private fun PickProviderAndAddKeyDialog(
    providers: List<ProviderWithKeysDto>,
    onDismiss: () -> Unit,
    onSave: (providerId: String, label: String, rawKey: String, accountId: String?) -> Unit
) {
    var selected by remember { mutableStateOf(providers.first()) }
    var label by remember(selected.provider.id) { mutableStateOf("${selected.provider.name} Key") }
    var rawKey by remember { mutableStateOf("") }
    var accountId by remember { mutableStateOf("") }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = OmniColors.CardElevated,
        title = {
            Text("Connect Provider API Key", color = OmniColors.SilverWhite)
        },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text("Select Provider", color = OmniColors.TextSecondary, fontSize = 12.sp)
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    providers.forEach { item ->
                        FilterChip(
                            selected = selected.provider.id == item.provider.id,
                            onClick = { selected = item },
                            label = { Text(item.provider.name, fontSize = 11.sp) },
                            colors = FilterChipDefaults.filterChipColors(
                                selectedContainerColor = OmniColors.CrimsonMuted,
                                selectedLabelColor = OmniColors.SilverWhite
                            )
                        )
                    }
                }
                OutlinedTextField(
                    value = label,
                    onValueChange = { label = it },
                    label = { Text("Key Label") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                OutlinedTextField(
                    value = rawKey,
                    onValueChange = { rawKey = it },
                    label = { Text("${selected.provider.name} API Key") },
                    visualTransformation = PasswordVisualTransformation(),
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                if (selected.provider.requiresAccountId) {
                    OutlinedTextField(
                        value = accountId,
                        onValueChange = { accountId = it },
                        label = { Text("Cloudflare Account ID") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth()
                    )
                }
                Text(
                    text = "Encrypted locally with AES-256-GCM. Saving automatically syncs all free models for ${selected.provider.name}.",
                    color = OmniColors.TextMuted,
                    fontSize = 11.sp
                )
            }
        },
        confirmButton = {
            Button(
                onClick = {
                    onSave(
                        selected.provider.id,
                        label,
                        rawKey,
                        accountId.takeIf { it.isNotBlank() }
                    )
                },
                enabled = rawKey.isNotBlank() && (!selected.provider.requiresAccountId || accountId.isNotBlank()),
                colors = ButtonDefaults.buttonColors(containerColor = OmniColors.Crimson)
            ) {
                Text("Save & Sync")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text("Cancel", color = OmniColors.TextSecondary)
            }
        }
    )
}

@Composable
private fun AddApiKeyDialog(
    provider: ProviderWithKeysDto,
    onDismiss: () -> Unit,
    onSave: (label: String, rawKey: String, accountId: String?) -> Unit
) {
    var label by remember { mutableStateOf("${provider.provider.name} Key") }
    var rawKey by remember { mutableStateOf("") }
    var accountId by remember { mutableStateOf("") }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = OmniColors.CardElevated,
        title = {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Default.CheckCircle, contentDescription = null, tint = OmniColors.Crimson, modifier = Modifier.size(20.dp))
                Spacer(modifier = Modifier.width(8.dp))
                Text("Add ${provider.provider.name} Key", color = OmniColors.SilverWhite)
            }
        },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(
                    value = label,
                    onValueChange = { label = it },
                    label = { Text("Key Label") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                OutlinedTextField(
                    value = rawKey,
                    onValueChange = { rawKey = it },
                    label = { Text("API Key / Token") },
                    visualTransformation = PasswordVisualTransformation(),
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                if (provider.provider.requiresAccountId) {
                    OutlinedTextField(
                        value = accountId,
                        onValueChange = { accountId = it },
                        label = { Text("Cloudflare Account ID") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth()
                    )
                }
                Text(
                    text = "Encrypted locally with AES-256-GCM via Android Keystore.",
                    color = OmniColors.TextMuted,
                    fontSize = 11.sp
                )
            }
        },
        confirmButton = {
            Button(
                onClick = { onSave(label, rawKey, accountId.takeIf { it.isNotBlank() }) },
                enabled = rawKey.isNotBlank() && (!provider.provider.requiresAccountId || accountId.isNotBlank()),
                colors = ButtonDefaults.buttonColors(containerColor = OmniColors.Crimson)
            ) {
                Text("Save Encrypted")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text("Cancel", color = OmniColors.TextSecondary)
            }
        }
    )
}
