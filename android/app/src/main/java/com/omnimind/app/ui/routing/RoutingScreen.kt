package com.omnimind.app.ui.routing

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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ArrowDownward
import androidx.compose.material.icons.filled.ArrowUpward
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.RadioButtonUnchecked
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omnimind.app.bridge.ChainItemOrderUpdateDto
import com.omnimind.app.bridge.RoutingSettingsDto
import com.omnimind.app.ui.OmniUiState
import com.omnimind.app.ui.theme.OmniColors

private data class StrategyOption(
    val id: String,
    val title: String,
    val subtitle: String
)

private val STRATEGIES = listOf(
    StrategyOption("balanced", "Balanced", "50% reliability · 25% speed · 25% intelligence + budget guardrail"),
    StrategyOption("fastest", "Fastest", "Prioritizes lowest TTFT & highest token throughput"),
    StrategyOption("smartest", "Smartest", "Prioritizes highest capability & reasoning tier"),
    StrategyOption("most_reliable", "Most Reliable", "Prioritizes highest historical success rate & zero cooldowns"),
    StrategyOption("manual", "Manual Priority", "Strictly follows your Fallback Chain order top-to-bottom")
)

@Composable
fun RoutingScreen(
    state: OmniUiState,
    onUpdateSettings: (RoutingSettingsDto) -> Unit,
    onUpdateChainOrder: (chainId: String, items: List<ChainItemOrderUpdateDto>) -> Unit
) {
    val config = state.routingConfig ?: return
    val settings = config.settings
    val activeChain = config.chains.firstOrNull { it.id == settings.activeChainId } ?: config.chains.firstOrNull()

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(OmniColors.Obsidian)
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(OmniColors.SurfaceDark)
                .padding(16.dp)
        ) {
            Text("Routing Strategy & Fallback Chain", style = MaterialTheme.typography.headlineMedium)
            Spacer(modifier = Modifier.height(4.dp))
            Text(
                text = "Automatic failover on HTTP 429, 5xx, timeouts, or exhausted monthly budgets",
                color = OmniColors.TextSecondary,
                fontSize = 12.sp
            )
        }
        HorizontalDivider(color = OmniColors.BorderHairline)

        LazyColumn(
            contentPadding = PaddingValues(14.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
            modifier = Modifier.fillMaxSize()
        ) {
            item {
                Text("1. Routing Strategy", style = MaterialTheme.typography.titleMedium)
                Spacer(modifier = Modifier.height(8.dp))
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    STRATEGIES.forEach { strat ->
                        val selected = settings.activeStrategy == strat.id
                        Surface(
                            shape = RoundedCornerShape(14.dp),
                            color = if (selected) OmniColors.CardElevated else OmniColors.CardDark,
                            modifier = Modifier
                                .fillMaxWidth()
                                .border(
                                    1.dp,
                                    if (selected) OmniColors.Crimson else OmniColors.BorderHairline,
                                    RoundedCornerShape(14.dp)
                                )
                                .clickable {
                                    onUpdateSettings(settings.copy(activeStrategy = strat.id))
                                }
                        ) {
                            Row(
                                modifier = Modifier.padding(12.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Icon(
                                    imageVector = if (selected) Icons.Default.CheckCircle else Icons.Default.RadioButtonUnchecked,
                                    contentDescription = null,
                                    tint = if (selected) OmniColors.Crimson else OmniColors.TextMuted,
                                    modifier = Modifier.size(20.dp)
                                )
                                Spacer(modifier = Modifier.width(10.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(strat.title, fontWeight = FontWeight.SemiBold, color = OmniColors.SilverWhite, fontSize = 14.sp)
                                    Text(strat.subtitle, color = OmniColors.TextSecondary, fontSize = 12.sp)
                                }
                            }
                        }
                    }
                }
            }

            item {
                Text("2. Fallback Chain", style = MaterialTheme.typography.titleMedium)
                Spacer(modifier = Modifier.height(6.dp))
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    config.chains.forEach { chain ->
                        FilterChip(
                            selected = chain.id == settings.activeChainId,
                            onClick = { onUpdateSettings(settings.copy(activeChainId = chain.id)) },
                            label = { Text(chain.name, fontSize = 12.sp) },
                            colors = FilterChipDefaults.filterChipColors(
                                selectedContainerColor = OmniColors.CrimsonMuted,
                                selectedLabelColor = OmniColors.SilverWhite
                            )
                        )
                    }
                }

                if (activeChain != null) {
                    Text(
                        text = activeChain.description,
                        color = OmniColors.TextMuted,
                        fontSize = 12.sp,
                        modifier = Modifier.padding(vertical = 6.dp)
                    )
                    val availableItems = activeChain.items.filter { it.hasConfiguredKey && it.modelEnabled }
                    if (availableItems.isEmpty()) {
                        Surface(
                            shape = RoundedCornerShape(12.dp),
                            color = OmniColors.CardDark,
                            modifier = Modifier
                                .fillMaxWidth()
                                .border(1.dp, OmniColors.BorderHairline, RoundedCornerShape(12.dp))
                        ) {
                            Text(
                                text = "No available models in this chain yet. Add a provider key in Keys or enable models for this chain.",
                                color = OmniColors.TextMuted,
                                fontSize = 12.sp,
                                modifier = Modifier.padding(12.dp)
                            )
                        }
                    } else {
                        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            availableItems.forEachIndexed { idx, item ->
                                val modBadges = item.inputModalities.filter { it != "text" }
                                val providerSubtitle = if (modBadges.isEmpty()) {
                                    item.providerName
                                } else {
                                    "${item.providerName} · ${modBadges.joinToString(", ") { it.replaceFirstChar { c -> c.uppercase() } }}"
                                }
                                Surface(
                                    shape = RoundedCornerShape(12.dp),
                                    color = OmniColors.CardDark,
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .border(1.dp, OmniColors.BorderHairline, RoundedCornerShape(12.dp))
                                ) {
                                    Row(
                                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        Text(
                                            text = "#${idx + 1}",
                                            style = MaterialTheme.typography.labelSmall,
                                            color = OmniColors.Crimson,
                                            modifier = Modifier.width(26.dp)
                                        )
                                        Column(modifier = Modifier.weight(1f)) {
                                            Text(item.modelName, color = OmniColors.SilverWhite, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                                            Text(providerSubtitle, color = OmniColors.TextMuted, fontSize = 11.sp)
                                        }
                                        IconButton(
                                            enabled = idx > 0,
                                            onClick = {
                                                val mutable = availableItems.toMutableList()
                                                val swapped = mutable[idx - 1]
                                                mutable[idx - 1] = mutable[idx]
                                                mutable[idx] = swapped
                                                onUpdateChainOrder(
                                                    activeChain.id,
                                                    mutable.map { ChainItemOrderUpdateDto(it.modelId, it.enabled) }
                                                )
                                            },
                                            modifier = Modifier.size(30.dp)
                                        ) {
                                            Icon(
                                                Icons.Default.ArrowUpward,
                                                contentDescription = "Move Up",
                                                tint = if (idx > 0) OmniColors.SilverWhite else OmniColors.BorderHairline,
                                                modifier = Modifier.size(16.dp)
                                            )
                                        }
                                        IconButton(
                                            enabled = idx < availableItems.lastIndex,
                                            onClick = {
                                                val mutable = availableItems.toMutableList()
                                                val swapped = mutable[idx + 1]
                                                mutable[idx + 1] = mutable[idx]
                                                mutable[idx] = swapped
                                                onUpdateChainOrder(
                                                    activeChain.id,
                                                    mutable.map { ChainItemOrderUpdateDto(it.modelId, it.enabled) }
                                                )
                                            },
                                            modifier = Modifier.size(30.dp)
                                        ) {
                                            Icon(
                                                Icons.Default.ArrowDownward,
                                                contentDescription = "Move Down",
                                                tint = if (idx < availableItems.lastIndex) OmniColors.SilverWhite else OmniColors.BorderHairline,
                                                modifier = Modifier.size(16.dp)
                                            )
                                        }
                                        Switch(
                                            checked = item.enabled,
                                            onCheckedChange = { enabled ->
                                                val updated = availableItems.map {
                                                    if (it.modelId == item.modelId) ChainItemOrderUpdateDto(it.modelId, enabled)
                                                    else ChainItemOrderUpdateDto(it.modelId, it.enabled)
                                                }
                                                onUpdateChainOrder(activeChain.id, updated)
                                            },
                                            colors = SwitchDefaults.colors(checkedThumbColor = OmniColors.Crimson)
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }

            item {
                Text("3. Failover Policy", style = MaterialTheme.typography.titleMedium)
                Spacer(modifier = Modifier.height(6.dp))
                Surface(
                    shape = RoundedCornerShape(14.dp),
                    color = OmniColors.CardDark,
                    modifier = Modifier
                        .fillMaxWidth()
                        .border(1.dp, OmniColors.BorderHairline, RoundedCornerShape(14.dp))
                ) {
                    Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        PolicyStepperRow(
                            label = "Max Fallback Hops",
                            valueText = "${settings.maxFallbackHops} models",
                            onMinus = {
                                if (settings.maxFallbackHops > 1) {
                                    onUpdateSettings(settings.copy(maxFallbackHops = settings.maxFallbackHops - 1))
                                }
                            },
                            onPlus = {
                                if (settings.maxFallbackHops < 12) {
                                    onUpdateSettings(settings.copy(maxFallbackHops = settings.maxFallbackHops + 1))
                                }
                            }
                        )
                        PolicyStepperRow(
                            label = "Base 429 Cooldown",
                            valueText = "${settings.baseCooldownSecs}s (escalating)",
                            onMinus = {
                                if (settings.baseCooldownSecs > 10) {
                                    onUpdateSettings(settings.copy(baseCooldownSecs = settings.baseCooldownSecs - 10))
                                }
                            },
                            onPlus = {
                                if (settings.baseCooldownSecs < 300) {
                                    onUpdateSettings(settings.copy(baseCooldownSecs = settings.baseCooldownSecs + 10))
                                }
                            }
                        )
                    }
                }
            }

            item {
                Text("4. Live Route Preview (Next Request Order)", style = MaterialTheme.typography.titleMedium)
                Spacer(modifier = Modifier.height(6.dp))
                if (state.routePreview.isEmpty()) {
                    Surface(
                        shape = RoundedCornerShape(10.dp),
                        color = OmniColors.CardDark,
                        modifier = Modifier
                            .fillMaxWidth()
                            .border(1.dp, OmniColors.BorderHairline, RoundedCornerShape(10.dp))
                    ) {
                        Text(
                            text = "Add a provider API key in the Keys tab to see live fallback candidates.",
                            color = OmniColors.TextMuted,
                            fontSize = 12.sp,
                            modifier = Modifier.padding(12.dp)
                        )
                    }
                } else {
                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        state.routePreview.forEach { cand ->
                        Surface(
                            shape = RoundedCornerShape(10.dp),
                            color = OmniColors.CardDark,
                            modifier = Modifier
                                .fillMaxWidth()
                                .border(
                                    1.dp,
                                    if (cand.eligible) OmniColors.Emerald.copy(alpha = 0.35f) else OmniColors.BorderHairline,
                                    RoundedCornerShape(10.dp)
                                )
                        ) {
                            Row(
                                modifier = Modifier.padding(10.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text(
                                    text = "#${cand.rank}",
                                    color = if (cand.eligible) OmniColors.Emerald else OmniColors.TextMuted,
                                    fontWeight = FontWeight.Bold,
                                    fontSize = 12.sp,
                                    modifier = Modifier.width(28.dp)
                                )
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = "${cand.providerName} · ${cand.displayName}",
                                        color = if (cand.eligible) OmniColors.SilverWhite else OmniColors.TextMuted,
                                        fontSize = 13.sp,
                                        fontWeight = FontWeight.Medium
                                    )
                                    Text(
                                        text = cand.skipReason ?: "Score ${String.format("%.1f", cand.score)} · ${(cand.successRate * 100).toInt()}% OK · Budget ${cand.budgetPctUsed.toInt()}% used",
                                        color = if (cand.eligible) OmniColors.TextSecondary else OmniColors.RoseError,
                                        fontSize = 11.sp
                                    )
                                }
                            }
                        }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun PolicyStepperRow(
    label: String,
    valueText: String,
    onMinus: () -> Unit,
    onPlus: () -> Unit
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Column {
            Text(label, color = OmniColors.SilverWhite, fontSize = 13.sp, fontWeight = FontWeight.Medium)
            Text(valueText, color = OmniColors.TextSecondary, fontSize = 11.sp)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Surface(
                shape = RoundedCornerShape(8.dp),
                color = OmniColors.CardElevated,
                modifier = Modifier
                    .border(1.dp, OmniColors.BorderHairline, RoundedCornerShape(8.dp))
                    .clickable { onMinus() }
            ) {
                Text("-", color = OmniColors.SilverWhite, modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp))
            }
            Surface(
                shape = RoundedCornerShape(8.dp),
                color = OmniColors.CardElevated,
                modifier = Modifier
                    .border(1.dp, OmniColors.BorderHairline, RoundedCornerShape(8.dp))
                    .clickable { onPlus() }
            ) {
                Text("+", color = OmniColors.SilverWhite, modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp))
            }
        }
    }
}
