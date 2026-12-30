package com.omnimind.app.ui.analysis

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omnimind.app.bridge.RequestLogEntryDto
import com.omnimind.app.ui.OmniUiState
import com.omnimind.app.ui.models.formatCompact
import com.omnimind.app.ui.theme.OmniColors
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

@Composable
fun AnalysisScreen(state: OmniUiState) {
    var logFilter by remember { mutableStateOf("All") }
    var expandedLogId by remember { mutableStateOf<String?>(null) }

    val summary = state.analysisSummary
    val filteredLogs = remember(state.requestLogs, logFilter) {
        state.requestLogs.filter { log ->
            when (logFilter) {
                "Fallbacks" -> log.fallbackCount > 0
                "Errors" -> log.status != "ok"
                else -> true
            }
        }
    }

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
            Text("Analysis · Model Attribution", style = MaterialTheme.typography.headlineMedium)
            Spacer(modifier = Modifier.height(4.dp))
            Text(
                text = "See exactly which model & provider responded to each request (${summary?.monthKey ?: ""})",
                color = OmniColors.TextSecondary,
                fontSize = 12.sp
            )
        }
        HorizontalDivider(color = OmniColors.BorderHairline)

        LazyColumn(
            contentPadding = PaddingValues(14.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
            modifier = Modifier.fillMaxSize()
        ) {
            if (summary != null) {
                item {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        KpiBox("Requests", "${summary.totalRequests}", "${summary.successfulRequests} OK", Modifier.weight(1f))
                        KpiBox("Success", "${String.format("%.0f", summary.successRatePct)}%", "${summary.fallbackTriggeredCount} fallbacks", Modifier.weight(1f))
                        KpiBox("Avg Speed", "${summary.avgLatencyMs.toInt()}ms", "TTFT ${summary.avgTtftMs.toInt()}ms", Modifier.weight(1f))
                    }
                    Spacer(modifier = Modifier.height(8.dp))
                    Surface(
                        shape = RoundedCornerShape(12.dp),
                        color = OmniColors.CardDark,
                        modifier = Modifier
                            .fillMaxWidth()
                            .border(1.dp, OmniColors.BorderHairline, RoundedCornerShape(12.dp))
                    ) {
                        Row(
                            modifier = Modifier.padding(12.dp),
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text("Tokens In: ${formatCompact(summary.totalTokensIn)}", style = MaterialTheme.typography.labelSmall)
                            Text("Tokens Out: ${formatCompact(summary.totalTokensOut)}", style = MaterialTheme.typography.labelSmall)
                            Text("Total: ${formatCompact(summary.totalTokensIn + summary.totalTokensOut)}", style = MaterialTheme.typography.labelSmall, color = OmniColors.Crimson)
                        }
                    }
                }

                item {
                    Text("Which Model Responded?", style = MaterialTheme.typography.titleMedium)
                    Spacer(modifier = Modifier.height(6.dp))
                    if (summary.modelShares.isEmpty()) {
                        Surface(
                            shape = RoundedCornerShape(12.dp),
                            color = OmniColors.CardDark,
                            modifier = Modifier
                                .fillMaxWidth()
                                .border(1.dp, OmniColors.BorderHairline, RoundedCornerShape(12.dp))
                        ) {
                            Text(
                                text = "Send your first chat prompt to see model response breakdown and fallback traces.",
                                color = OmniColors.TextMuted,
                                fontSize = 13.sp,
                                modifier = Modifier.padding(14.dp)
                            )
                        }
                    } else {
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            summary.modelShares.forEach { ms ->
                                Surface(
                                    shape = RoundedCornerShape(12.dp),
                                    color = OmniColors.CardDark,
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .border(1.dp, OmniColors.BorderHairline, RoundedCornerShape(12.dp))
                                ) {
                                    Column(modifier = Modifier.padding(12.dp)) {
                                        Row(
                                            modifier = Modifier.fillMaxWidth(),
                                            horizontalArrangement = Arrangement.SpaceBetween
                                        ) {
                                            Text(
                                                text = "${ms.providerName} · ${ms.modelName}",
                                                color = OmniColors.SilverWhite,
                                                fontWeight = FontWeight.SemiBold,
                                                fontSize = 13.sp
                                            )
                                            Text(
                                                text = "${ms.responsesCount} (${String.format("%.1f", ms.sharePct)}%)",
                                                color = OmniColors.Crimson,
                                                fontWeight = FontWeight.Bold,
                                                fontSize = 12.sp
                                            )
                                        }
                                        Spacer(modifier = Modifier.height(6.dp))
                                        LinearProgressIndicator(
                                            progress = { (ms.sharePct / 100.0).toFloat().coerceIn(0f, 1f) },
                                            color = OmniColors.Crimson,
                                            trackColor = OmniColors.CardElevated,
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .height(6.dp)
                                                .clip(RoundedCornerShape(3.dp))
                                        )
                                        Spacer(modifier = Modifier.height(4.dp))
                                        Text(
                                            text = "${formatCompact(ms.tokensTotal)} tok · Avg ${ms.avgLatencyMs.toInt()}ms · TTFT ${ms.avgTtftMs.toInt()}ms",
                                            style = MaterialTheme.typography.labelSmall
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }

            item {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("Request Ledger", style = MaterialTheme.typography.titleMedium)
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        listOf("All", "Fallbacks", "Errors").forEach { f ->
                            FilterChip(
                                selected = logFilter == f,
                                onClick = { logFilter = f },
                                label = { Text(f, fontSize = 11.sp) },
                                colors = FilterChipDefaults.filterChipColors(
                                    selectedContainerColor = OmniColors.CrimsonMuted,
                                    selectedLabelColor = OmniColors.SilverWhite
                                )
                            )
                        }
                    }
                }
            }

            items(filteredLogs, key = { it.id }) { log ->
                RequestLogCard(
                    log = log,
                    expanded = expandedLogId == log.id,
                    onToggle = {
                        expandedLogId = if (expandedLogId == log.id) null else log.id
                    }
                )
            }
        }
    }
}

@Composable
private fun KpiBox(title: String, value: String, subtitle: String, modifier: Modifier = Modifier) {
    Surface(
        shape = RoundedCornerShape(12.dp),
        color = OmniColors.CardDark,
        modifier = modifier.border(1.dp, OmniColors.BorderHairline, RoundedCornerShape(12.dp))
    ) {
        Column(modifier = Modifier.padding(10.dp)) {
            Text(title, color = OmniColors.TextMuted, fontSize = 11.sp)
            Spacer(modifier = Modifier.height(2.dp))
            Text(value, color = OmniColors.SilverWhite, fontWeight = FontWeight.Bold, fontSize = 18.sp)
            Text(subtitle, color = OmniColors.TextSecondary, fontSize = 10.sp)
        }
    }
}

@Composable
private fun RequestLogCard(
    log: RequestLogEntryDto,
    expanded: Boolean,
    onToggle: () -> Unit
) {
    val isOk = log.status == "ok"
    val timeStr = remember(log.createdAt) {
        SimpleDateFormat("MMM d, HH:mm", Locale.getDefault()).format(Date(log.createdAt * 1000L))
    }

    Surface(
        shape = RoundedCornerShape(12.dp),
        color = OmniColors.CardDark,
        modifier = Modifier
            .fillMaxWidth()
            .border(
                1.dp,
                if (isOk) OmniColors.BorderHairline else OmniColors.RoseError.copy(alpha = 0.45f),
                RoundedCornerShape(12.dp)
            )
            .clickable { onToggle() }
    ) {
        Column(modifier = Modifier.padding(12.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = if (isOk) {
                        "${log.winningProviderName ?: ""} · ${log.winningModelName ?: "Unknown"}"
                    } else {
                        "Failed (${log.attempts.size} attempts)"
                    },
                    color = if (isOk) OmniColors.Emerald else OmniColors.RoseError,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 13.sp,
                    modifier = Modifier.weight(1f)
                )
                Text(timeStr, color = OmniColors.TextMuted, fontSize = 11.sp)
            }
            Spacer(modifier = Modifier.height(4.dp))
            Text(
                text = log.promptPreview,
                color = OmniColors.SilverWhite,
                fontSize = 12.sp,
                maxLines = if (expanded) 4 else 1,
                overflow = TextOverflow.Ellipsis
            )
            Spacer(modifier = Modifier.height(4.dp))
            Text(
                text = "${log.strategyUsed} · ${log.totalLatencyMs}ms · ${log.tokensIn + log.tokensOut} tok" +
                    if (log.fallbackCount > 0) " · ${log.fallbackCount} fallback(s)" else "",
                style = MaterialTheme.typography.labelSmall
            )

            if (expanded && log.attempts.isNotEmpty()) {
                Spacer(modifier = Modifier.height(8.dp))
                HorizontalDivider(color = OmniColors.BorderHairline)
                Spacer(modifier = Modifier.height(6.dp))
                log.attempts.forEach { att ->
                    val attOk = att.outcome == "ok"
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 2.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = "#${att.attemptIndex}",
                            color = if (attOk) OmniColors.Emerald else OmniColors.Amber,
                            fontWeight = FontWeight.Bold,
                            fontSize = 11.sp,
                            modifier = Modifier.width(24.dp)
                        )
                        Text(
                            text = "${att.providerName} · ${att.modelName} → ${att.outcome} (${att.latencyMs}ms)",
                            color = if (attOk) OmniColors.SilverWhite else OmniColors.TextSecondary,
                            fontSize = 11.sp
                        )
                    }
                }
            }
        }
    }
}
