package com.omnimind.app.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

object OmniColors {
    val Obsidian = Color(0xFF000000)
    val SurfaceDark = Color(0xFF0B0B0F)
    val CardDark = Color(0xFF14141B)
    val CardElevated = Color(0xFF1C1C26)
    val BorderHairline = Color(0xFF282836)

    val Crimson = Color(0xFFE51923)
    val CrimsonGlow = Color(0xFFFF3B44)
    val CrimsonMuted = Color(0xFF4A0D12)

    val SilverWhite = Color(0xFFF5F5F7)
    val TextSecondary = Color(0xFF9CA3AF)
    val TextMuted = Color(0xFF6B7280)

    val Emerald = Color(0xFF22C55E)
    val Amber = Color(0xFFF59E0B)
    val RoseError = Color(0xFFEF4444)
}

private val OmniDarkColorScheme = darkColorScheme(
    primary = OmniColors.Crimson,
    onPrimary = OmniColors.SilverWhite,
    primaryContainer = OmniColors.CrimsonMuted,
    onPrimaryContainer = OmniColors.SilverWhite,
    secondary = OmniColors.SilverWhite,
    onSecondary = OmniColors.Obsidian,
    background = OmniColors.Obsidian,
    onBackground = OmniColors.SilverWhite,
    surface = OmniColors.SurfaceDark,
    onSurface = OmniColors.SilverWhite,
    surfaceVariant = OmniColors.CardDark,
    onSurfaceVariant = OmniColors.TextSecondary,
    outline = OmniColors.BorderHairline,
    error = OmniColors.RoseError
)

private val OmniTypography = Typography(
    headlineMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 24.sp,
        letterSpacing = (-0.3).sp,
        color = OmniColors.SilverWhite
    ),
    titleLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 18.sp,
        color = OmniColors.SilverWhite
    ),
    titleMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 15.sp,
        color = OmniColors.SilverWhite
    ),
    bodyMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
        lineHeight = 20.sp,
        color = OmniColors.SilverWhite
    ),
    labelMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Medium,
        fontSize = 12.sp,
        color = OmniColors.TextSecondary
    ),
    labelSmall = TextStyle(
        fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.Medium,
        fontSize = 11.sp,
        color = OmniColors.TextSecondary
    )
)

@Composable
fun OmniMindTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = OmniDarkColorScheme,
        typography = OmniTypography,
        content = content
    )
}
