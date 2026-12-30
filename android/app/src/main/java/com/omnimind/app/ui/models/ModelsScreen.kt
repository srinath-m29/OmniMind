package com.omnimind.app.ui.models

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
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
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Description
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.GraphicEq
import androidx.compose.material.icons.filled.Image
import androidx.compose.material.icons.filled.Key
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Sync
import androidx.compose.material.icons.filled.Tune
import androidx.compose.material.icons.filled.Videocam
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omnimind.app.bridge.AddCustomModelInputDto
import com.omnimind.app.bridge.ModelWithBudgetDto
import com.omnimind.app.bridge.RoutingSettingsDto
import com.omnimind.app.bridge.UpdateModelBudgetInputDto
import com.omnimind.app.ui.OmniUiState
import com.omnimind.app.ui.theme.OmniColors
import kotlin.math.roundToInt
import kotlin.math.roundToLong

@Composable
fun ModelsScreen(
    state: OmniUiState,
    onUpdateBudget: (UpdateModelBudgetInputDto) -> Unit,
    onAddCustomModel: (AddCustomModelInputDto) -> Unit,
    onSyncAllModels: () -> Unit,
    onUpdateQuotaSettings: (RoutingSettingsDto) -> Unit,
    onNavigateToKeys: () -> Unit
) {
    var search by remember { mutableStateOf("") }
    var activeFilter by remember { mutableStateOf("All") }
    var editingModel by remember { mutableStateOf<ModelWithBudgetDto?>(null) }
    var showAddModel by remember { mutableStateOf(false) }
    var showQuotaSettings by remember { mutableStateOf(false) }

    val overview = state.modelsOverview
    val filters = listOf("All", "Enabled", "Images", "Files", "Coding", "Reasoning", "Fast")

    // Show available models only (belonging to providers with at least 1 configured API key)
    val availableModels = remember(overview) {
        overview?.models.orEmpty().filter { it.hasConfiguredKey }
    }

    val filteredModels = remember(availableModels, search, activeFilter) {
        availableModels.filter { item ->
            val matchesQuery = search.isBlank() ||
                item.model.displayName.contains(search, ignoreCase = true) ||
                item.model.providerName.contains(search, ignoreCase = true) ||
                item.model.modelSlug.contains(search, ignoreCase = true)
            val matchesFilter = when (activeFilter) {
                "Enabled" -> item.model.enabled
                "Images" -> item.model.inputModalities.contains("image")
                "Files" -> item.model.inputModalities.contains("file")
                "Coding" -> item.model.tags.contains("coding")
                "Reasoning" -> item.model.tags.contains("reasoning")
                "Fast" -> item.model.tags.contains("fast")
                else -> true
            }
            matchesQuery && matchesFilter
        }
    }

    val configuredProviders = remember(state.providers) {
        state.providers.filter { it.keys.isNotEmpty() }.map { it.provider.id to it.provider.name }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(OmniColors.Obsidian)
    ) {
        // Header + Action Buttons + Global Monthly Quota Banner
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(OmniColors.SurfaceDark)
                .padding(horizontal = 16.dp, vertical = 14.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Available Models", style = MaterialTheme.typography.headlineMedium)
                    Text(
                        text = "${availableModels.size} model(s) from connected providers",
                        color = OmniColors.TextSecondary,
                        fontSize = 12.sp
                    )
                }

                if (configuredProviders.isNotEmpty()) {
                    OutlinedButton(
                        onClick = onSyncAllModels,
                        enabled = !state.isSyncingModels,
                        shape = RoundedCornerShape(10.dp),
                        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 8.dp)
                    ) {
                        if (state.isSyncingModels) {
                            CircularProgressIndicator(
                                modifier = Modifier.size(14.dp),
                                color = OmniColors.Crimson,
                                strokeWidth = 2.dp
                            )
                        } else {
                            Icon(Icons.Default.Sync, contentDescription = null, modifier = Modifier.size(15.dp), tint = OmniColors.SilverWhite)
                        }
                        Spacer(modifier = Modifier.width(5.dp))
                        Text("Sync", color = OmniColors.SilverWhite, fontSize = 12.sp)
                    }
                    Spacer(modifier = Modifier.width(6.dp))
                    Button(
                        onClick = { showAddModel = true },
                        colors = ButtonDefaults.buttonColors(containerColor = OmniColors.Crimson),
                        shape = RoundedCornerShape(10.dp),
                        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 8.dp)
                    ) {
                        Icon(Icons.Default.Add, contentDescription = null, modifier = Modifier.size(15.dp))
                        Spacer(modifier = Modifier.width(4.dp))
                        Text("Add", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                    }
                }
            }

            Spacer(modifier = Modifier.height(10.dp))

            overview?.globalQuota?.let { gq ->
                val pct = if (gq.totalTokenBudget > 0) {
                    (gq.totalTokensUsed.toFloat() / gq.totalTokenBudget.toFloat()).coerceIn(0f, 1f)
                } else 0f
                val softCap = state.routingConfig?.settings?.budgetSoftCapPct ?: 90
                val cycleDay = state.routingConfig?.settings?.billingCycleDay ?: 1

                Surface(
                    shape = RoundedCornerShape(14.dp),
                    color = OmniColors.CardDark,
                    modifier = Modifier
                        .fillMaxWidth()
                        .border(1.dp, OmniColors.BorderHairline, RoundedCornerShape(14.dp))
                        .clickable { showQuotaSettings = true }
                ) {
                    Column(modifier = Modifier.padding(12.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(
                                text = "Monthly Quota (${gq.monthKey})",
                                fontWeight = FontWeight.SemiBold,
                                color = OmniColors.SilverWhite,
                                fontSize = 13.sp
                            )
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(
                                    text = "Soft-cap $softCap% · Day $cycleDay",
                                    color = OmniColors.TextSecondary,
                                    fontSize = 11.sp
                                )
                                Spacer(modifier = Modifier.width(4.dp))
                                Icon(
                                    imageVector = Icons.Default.Tune,
                                    contentDescription = "Tune Monthly Quota",
                                    tint = OmniColors.Crimson,
                                    modifier = Modifier.size(15.dp)
                                )
                            }
                        }
                        Spacer(modifier = Modifier.height(8.dp))
                        OmniProgressBar(
                            progress = pct,
                            height = 8.dp,
                            fillColor = OmniColors.Crimson
                        )
                        Spacer(modifier = Modifier.height(6.dp))
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text(
                                text = "${formatCompact(gq.totalTokensUsed)} / ${formatCompact(gq.totalTokenBudget)} tokens",
                                style = MaterialTheme.typography.labelSmall
                            )
                            Text(
                                text = "${gq.totalRequestsUsed} / ${formatCompact(gq.totalRequestBudget)} reqs",
                                style = MaterialTheme.typography.labelSmall
                            )
                        }
                    }
                }
            }

            if (availableModels.isNotEmpty()) {
                Spacer(modifier = Modifier.height(10.dp))
                OutlinedTextField(
                    value = search,
                    onValueChange = { search = it },
                    placeholder = { Text("Search available models...") },
                    leadingIcon = { Icon(Icons.Default.Search, contentDescription = null) },
                    singleLine = true,
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth()
                )
                Spacer(modifier = Modifier.height(8.dp))
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    filters.forEach { f ->
                        FilterChip(
                            selected = activeFilter == f,
                            onClick = { activeFilter = f },
                            label = { Text(f, fontSize = 12.sp) },
                            colors = FilterChipDefaults.filterChipColors(
                                selectedContainerColor = OmniColors.CrimsonMuted,
                                selectedLabelColor = OmniColors.SilverWhite
                            )
                        )
                    }
                }
            }
        }

        HorizontalDivider(color = OmniColors.BorderHairline)

        if (availableModels.isEmpty()) {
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
                    modifier = Modifier.size(44.dp)
                )
                Spacer(modifier = Modifier.height(12.dp))
                Text("No Available Models Yet", style = MaterialTheme.typography.titleLarge)
                Spacer(modifier = Modifier.height(6.dp))
                Text(
                    text = "Add a provider API key in the Keys tab to unlock and sync its free models here.",
                    color = OmniColors.TextSecondary,
                    fontSize = 13.sp
                )
                Spacer(modifier = Modifier.height(16.dp))
                Button(
                    onClick = onNavigateToKeys,
                    colors = ButtonDefaults.buttonColors(containerColor = OmniColors.Crimson),
                    shape = RoundedCornerShape(12.dp)
                ) {
                    Text("Go to Keys Tab")
                }
            }
        } else {
            LazyColumn(
                contentPadding = PaddingValues(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
                modifier = Modifier.fillMaxSize()
            ) {
                items(filteredModels, key = { it.model.id }) { item ->
                    ModelBudgetCard(
                        item = item,
                        onToggleEnabled = { enabled ->
                            onUpdateBudget(
                                UpdateModelBudgetInputDto(
                                    modelId = item.model.id,
                                    enabled = enabled,
                                    monthlyTokenBudget = item.model.monthlyTokenBudget,
                                    monthlyRequestBudget = item.model.monthlyRequestBudget,
                                    rpmLimit = item.model.rpmLimit,
                                    rpdLimit = item.model.rpdLimit,
                                    autoSkipOnBudget = item.model.autoSkipOnBudget
                                )
                            )
                        },
                        onEditClick = { editingModel = item }
                    )
                }
            }
        }
    }

    editingModel?.let { target ->
        EditModelBudgetDialog(
            item = target,
            onDismiss = { editingModel = null },
            onSave = { updated ->
                onUpdateBudget(updated)
                editingModel = null
            }
        )
    }

    if (showAddModel && configuredProviders.isNotEmpty()) {
        AddCustomModelDialog(
            providers = configuredProviders,
            onDismiss = { showAddModel = false },
            onSave = { input ->
                onAddCustomModel(input)
                showAddModel = false
            }
        )
    }

    if (showQuotaSettings && state.routingConfig != null) {
        GlobalQuotaSettingsDialog(
            current = state.routingConfig.settings,
            onDismiss = { showQuotaSettings = false },
            onSave = { updated ->
                onUpdateQuotaSettings(updated)
                showQuotaSettings = false
            }
        )
    }
}

/**
 * Clean rounded progress bar without Material 3's default stop-indicator dot or gap at 0%.
 */
@Composable
fun OmniProgressBar(
    progress: Float,
    height: androidx.compose.ui.unit.Dp = 6.dp,
    fillColor: Color = OmniColors.Crimson
) {
    val clamped = progress.coerceIn(0f, 1f)
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(height)
            .clip(RoundedCornerShape(50))
            .background(OmniColors.CardElevated)
    ) {
        if (clamped > 0f) {
            Box(
                modifier = Modifier
                    .fillMaxWidth(clamped.coerceAtLeast(0.02f))
                    .fillMaxHeight()
                    .clip(RoundedCornerShape(50))
                    .background(
                        Brush.horizontalGradient(
                            colors = listOf(fillColor.copy(alpha = 0.85f), fillColor)
                        )
                    )
            )
        }
    }
}

@Composable
private fun ModelBudgetCard(
    item: ModelWithBudgetDto,
    onToggleEnabled: (Boolean) -> Unit,
    onEditClick: () -> Unit
) {
    val m = item.model
    val tokPct = if (m.monthlyTokenBudget > 0) {
        (item.tokensUsedMonth.toFloat() / m.monthlyTokenBudget.toFloat()).coerceIn(0f, 1f)
    } else 0f
    val barColor = when {
        tokPct >= 0.95f -> OmniColors.RoseError
        tokPct >= 0.80f -> OmniColors.Amber
        else -> OmniColors.Crimson
    }

    Surface(
        shape = RoundedCornerShape(14.dp),
        color = OmniColors.CardDark,
        modifier = Modifier
            .fillMaxWidth()
            .border(1.dp, OmniColors.BorderHairline, RoundedCornerShape(14.dp))
    ) {
        Column(modifier = Modifier.padding(12.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            text = m.displayName,
                            style = MaterialTheme.typography.titleMedium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f, fill = false)
                        )
                        if (!item.hasActiveKey) {
                            Spacer(modifier = Modifier.width(6.dp))
                            Text(
                                text = "COOLDOWN",
                                fontSize = 10.sp,
                                color = OmniColors.Amber,
                                modifier = Modifier
                                    .background(OmniColors.CardElevated, RoundedCornerShape(6.dp))
                                    .padding(horizontal = 5.dp, vertical = 2.dp)
                            )
                        }
                    }
                    Text(
                        text = "${m.providerName} · ${m.modelSlug} · ${m.contextWindow / 1000}K ctx",
                        color = OmniColors.TextSecondary,
                        fontSize = 11.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Spacer(modifier = Modifier.height(6.dp))
                    ModalityBadgesRow(modalities = m.inputModalities)
                }

                IconButton(
                    onClick = onEditClick,
                    modifier = Modifier.size(44.dp)
                ) {
                    Icon(
                        imageVector = Icons.Default.Edit,
                        contentDescription = "Edit Monthly Budget",
                        tint = OmniColors.SilverWhite,
                        modifier = Modifier.size(18.dp)
                    )
                }

                Switch(
                    checked = m.enabled,
                    onCheckedChange = onToggleEnabled,
                    colors = SwitchDefaults.colors(
                        checkedThumbColor = OmniColors.SilverWhite,
                        checkedTrackColor = OmniColors.Crimson
                    )
                )
            }

            Spacer(modifier = Modifier.height(8.dp))
            OmniProgressBar(progress = tokPct, height = 6.dp, fillColor = barColor)
            Spacer(modifier = Modifier.height(6.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Text(
                    text = "Budget: ${formatCompact(item.tokensUsedMonth)} / ${formatCompact(m.monthlyTokenBudget)} tok (${(tokPct * 100).toInt()}%)",
                    style = MaterialTheme.typography.labelSmall
                )
                Text(
                    text = "${item.requestsUsedMonth}/${formatCompact(m.monthlyRequestBudget)} req · ${m.rpmLimit} RPM",
                    style = MaterialTheme.typography.labelSmall
                )
            }
        }
    }
}

@Composable
private fun ModalityBadgesRow(modalities: List<String>) {
    val hasRich = modalities.any { it != "text" }
    Row(
        modifier = Modifier.horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(5.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (!hasRich) {
            Surface(
                shape = RoundedCornerShape(6.dp),
                color = OmniColors.CardElevated
            ) {
                Text(
                    text = "Text",
                    color = OmniColors.TextMuted,
                    fontSize = 10.sp,
                    modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp)
                )
            }
        } else {
            Surface(
                shape = RoundedCornerShape(6.dp),
                color = OmniColors.CardElevated
            ) {
                Text(
                    text = "Text",
                    color = OmniColors.TextSecondary,
                    fontSize = 10.sp,
                    modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp)
                )
            }
            if (modalities.contains("image")) {
                CapabilityPill(label = "Images", icon = Icons.Default.Image, accent = OmniColors.Crimson)
            }
            if (modalities.contains("file")) {
                CapabilityPill(label = "Files / PDF", icon = Icons.Default.Description, accent = OmniColors.Emerald)
            }
            if (modalities.contains("audio")) {
                CapabilityPill(label = "Audio", icon = Icons.Default.GraphicEq, accent = OmniColors.Amber)
            }
            if (modalities.contains("video")) {
                CapabilityPill(label = "Video", icon = Icons.Default.Videocam, accent = OmniColors.SilverWhite)
            }
        }
    }
}

@Composable
private fun CapabilityPill(
    label: String,
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    accent: Color
) {
    Surface(
        shape = RoundedCornerShape(6.dp),
        color = accent.copy(alpha = 0.14f),
        modifier = Modifier.border(1.dp, accent.copy(alpha = 0.35f), RoundedCornerShape(6.dp))
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(3.dp)
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = accent,
                modifier = Modifier.size(11.dp)
            )
            Text(
                text = label,
                color = OmniColors.SilverWhite,
                fontSize = 10.sp,
                fontWeight = FontWeight.Medium
            )
        }
    }
}

@Composable
private fun EditModelBudgetDialog(
    item: ModelWithBudgetDto,
    onDismiss: () -> Unit,
    onSave: (UpdateModelBudgetInputDto) -> Unit
) {
    var tokenBudget by remember { mutableStateOf(item.model.monthlyTokenBudget.toString()) }
    var tokenSliderM by remember {
        mutableFloatStateOf((item.model.monthlyTokenBudget / 1_000_000f).coerceIn(1f, 100f))
    }
    var reqBudget by remember { mutableStateOf(item.model.monthlyRequestBudget.toString()) }
    var reqSliderK by remember {
        mutableFloatStateOf((item.model.monthlyRequestBudget / 1_000f).coerceIn(1f, 100f))
    }
    var rpm by remember { mutableStateOf(item.model.rpmLimit.toString()) }
    var rpd by remember { mutableStateOf(item.model.rpdLimit.toString()) }
    var autoSkip by remember { mutableStateOf(item.model.autoSkipOnBudget) }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = OmniColors.CardElevated,
        title = { Text("Monthly Budget · ${item.model.displayName}", color = OmniColors.SilverWhite) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    text = "Monthly Token Budget: ${formatCompact(tokenBudget.toLongOrNull() ?: 0L)}",
                    color = OmniColors.SilverWhite,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Medium
                )
                Slider(
                    value = tokenSliderM,
                    onValueChange = {
                        tokenSliderM = it
                        tokenBudget = (it.roundToLong() * 1_000_000L).toString()
                    },
                    valueRange = 1f..100f,
                    colors = SliderDefaults.colors(
                        thumbColor = OmniColors.Crimson,
                        activeTrackColor = OmniColors.Crimson,
                        inactiveTrackColor = OmniColors.CardDark
                    )
                )
                OutlinedTextField(
                    value = tokenBudget,
                    onValueChange = { raw ->
                        val digits = raw.filter(Char::isDigit)
                        tokenBudget = digits
                        digits.toLongOrNull()?.let {
                            tokenSliderM = (it / 1_000_000f).coerceIn(1f, 100f)
                        }
                    },
                    label = { Text("Exact Monthly Tokens") },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    singleLine = true
                )

                Text(
                    text = "Monthly Request Budget: ${formatCompact(reqBudget.toLongOrNull() ?: 0L)}",
                    color = OmniColors.SilverWhite,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Medium
                )
                Slider(
                    value = reqSliderK,
                    onValueChange = {
                        reqSliderK = it
                        reqBudget = (it.roundToLong() * 1_000L).toString()
                    },
                    valueRange = 1f..100f,
                    colors = SliderDefaults.colors(
                        thumbColor = OmniColors.Crimson,
                        activeTrackColor = OmniColors.Crimson,
                        inactiveTrackColor = OmniColors.CardDark
                    )
                )

                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = rpm,
                        onValueChange = { rpm = it.filter(Char::isDigit) },
                        label = { Text("RPM Limit") },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        singleLine = true,
                        modifier = Modifier.weight(1f)
                    )
                    OutlinedTextField(
                        value = rpd,
                        onValueChange = { rpd = it.filter(Char::isDigit) },
                        label = { Text("RPD Limit") },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        singleLine = true,
                        modifier = Modifier.weight(1f)
                    )
                }
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.clickable { autoSkip = !autoSkip }
                ) {
                    Checkbox(checked = autoSkip, onCheckedChange = { autoSkip = it })
                    Text("Auto-skip in router when budget reaches 100%", fontSize = 12.sp, color = OmniColors.SilverWhite)
                }
            }
        },
        confirmButton = {
            Button(
                onClick = {
                    onSave(
                        UpdateModelBudgetInputDto(
                            modelId = item.model.id,
                            enabled = item.model.enabled,
                            monthlyTokenBudget = tokenBudget.toLongOrNull() ?: item.model.monthlyTokenBudget,
                            monthlyRequestBudget = reqBudget.toLongOrNull() ?: item.model.monthlyRequestBudget,
                            rpmLimit = rpm.toIntOrNull() ?: item.model.rpmLimit,
                            rpdLimit = rpd.toIntOrNull() ?: item.model.rpdLimit,
                            autoSkipOnBudget = autoSkip
                        )
                    )
                },
                colors = ButtonDefaults.buttonColors(containerColor = OmniColors.Crimson)
            ) { Text("Save") }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel", color = OmniColors.TextSecondary) }
        }
    )
}

@Composable
private fun GlobalQuotaSettingsDialog(
    current: RoutingSettingsDto,
    onDismiss: () -> Unit,
    onSave: (RoutingSettingsDto) -> Unit
) {
    var softCap by remember { mutableFloatStateOf(current.budgetSoftCapPct.toFloat().coerceIn(50f, 100f)) }
    var cycleDay by remember { mutableFloatStateOf(current.billingCycleDay.toFloat().coerceIn(1f, 28f)) }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = OmniColors.CardElevated,
        title = { Text("Monthly Quota Settings", color = OmniColors.SilverWhite) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(
                    text = "Soft-Cap Deprioritization Threshold: ${softCap.roundToInt()}%",
                    color = OmniColors.SilverWhite,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Medium
                )
                Slider(
                    value = softCap,
                    onValueChange = { softCap = it },
                    valueRange = 50f..100f,
                    colors = SliderDefaults.colors(
                        thumbColor = OmniColors.Crimson,
                        activeTrackColor = OmniColors.Crimson,
                        inactiveTrackColor = OmniColors.CardDark
                    )
                )
                Text(
                    text = "Monthly Reset Day: Day ${cycleDay.roundToInt()} of each month",
                    color = OmniColors.SilverWhite,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Medium
                )
                Slider(
                    value = cycleDay,
                    onValueChange = { cycleDay = it },
                    valueRange = 1f..28f,
                    colors = SliderDefaults.colors(
                        thumbColor = OmniColors.Crimson,
                        activeTrackColor = OmniColors.Crimson,
                        inactiveTrackColor = OmniColors.CardDark
                    )
                )
            }
        },
        confirmButton = {
            Button(
                onClick = {
                    onSave(
                        current.copy(
                            budgetSoftCapPct = softCap.roundToInt(),
                            billingCycleDay = cycleDay.roundToInt()
                        )
                    )
                },
                colors = ButtonDefaults.buttonColors(containerColor = OmniColors.Crimson)
            ) { Text("Apply") }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel", color = OmniColors.TextSecondary) }
        }
    )
}

@Composable
private fun AddCustomModelDialog(
    providers: List<Pair<String, String>>,
    onDismiss: () -> Unit,
    onSave: (AddCustomModelInputDto) -> Unit
) {
    var selectedProvider by remember { mutableStateOf(providers.first().first) }
    var slug by remember { mutableStateOf("") }
    var displayName by remember { mutableStateOf("") }
    var monthlyTokens by remember { mutableStateOf("10000000") }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = OmniColors.CardElevated,
        title = { Text("Add Custom Model", color = OmniColors.SilverWhite) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Connected Provider: $selectedProvider", color = OmniColors.TextSecondary, fontSize = 12.sp)
                Row(modifier = Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    providers.forEach { (id, name) ->
                        FilterChip(
                            selected = selectedProvider == id,
                            onClick = { selectedProvider = id },
                            label = { Text(name, fontSize = 11.sp) }
                        )
                    }
                }
                OutlinedTextField(
                    value = slug,
                    onValueChange = { slug = it },
                    label = { Text("Provider Model ID / Slug") },
                    singleLine = true
                )
                OutlinedTextField(
                    value = displayName,
                    onValueChange = { displayName = it },
                    label = { Text("Display Name") },
                    singleLine = true
                )
                OutlinedTextField(
                    value = monthlyTokens,
                    onValueChange = { monthlyTokens = it.filter(Char::isDigit) },
                    label = { Text("Monthly Token Budget") },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    singleLine = true
                )
            }
        },
        confirmButton = {
            Button(
                onClick = {
                    onSave(
                        AddCustomModelInputDto(
                            providerId = selectedProvider,
                            modelSlug = slug,
                            displayName = displayName.ifBlank { slug },
                            contextWindow = 128000,
                            capabilityTier = 85,
                            tags = listOf("general"),
                            monthlyTokenBudget = monthlyTokens.toLongOrNull() ?: 10_000_000L,
                            monthlyRequestBudget = 10_000L
                        )
                    )
                },
                enabled = slug.isNotBlank(),
                colors = ButtonDefaults.buttonColors(containerColor = OmniColors.Crimson)
            ) { Text("Add Model") }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel", color = OmniColors.TextSecondary) }
        }
    )
}

fun formatCompact(value: Long): String = when {
    value >= 1_000_000_000 -> String.format("%.1fB", value / 1_000_000_000.0)
    value >= 1_000_000 -> String.format("%.1fM", value / 1_000_000.0)
    value >= 1_000 -> String.format("%.1fK", value / 1_000.0)
    else -> value.toString()
}
