package com.omnimind.app.ui.splash

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.omnimind.app.R
import com.omnimind.app.ui.theme.OmniColors

@Composable
fun SplashScreen(
    progress: Float,
    statusText: String,
    errorText: String? = null
) {
    val infiniteTransition = rememberInfiniteTransition(label = "splashPulse")
    val pulseScale by infiniteTransition.animateFloat(
        initialValue = 0.97f,
        targetValue = 1.04f,
        animationSpec = infiniteRepeatable(
            animation = tween(1600, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse
        ),
        label = "logoScale"
    )
    val glowAlpha by infiniteTransition.animateFloat(
        initialValue = 0.65f,
        targetValue = 1.0f,
        animationSpec = infiniteRepeatable(
            animation = tween(1400, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse
        ),
        label = "glowAlpha"
    )

    val animatedProgress by animateFloatAsState(
        targetValue = progress.coerceIn(0.05f, 1.0f),
        animationSpec = tween(420, easing = FastOutSlowInEasing),
        label = "loadingBar"
    )

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(OmniColors.Obsidian)
    ) {
        // Brand splash wave backdrop
        Image(
            painter = painterResource(id = R.drawable.omnimind_splash_bg),
            contentDescription = null,
            contentScale = ContentScale.Crop,
            modifier = Modifier
                .fillMaxSize()
                .alpha(0.38f)
        )

        // Deep obsidian radial vignette so center remains pure black & crisp
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(
                    Brush.radialGradient(
                        colors = listOf(
                            Color(0xD9000000),
                            Color(0x99000000),
                            Color(0xE6000000)
                        )
                    )
                )
        )

        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 32.dp),
            verticalArrangement = Arrangement.Center,
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            Image(
                painter = painterResource(id = R.drawable.omnimind_logo),
                contentDescription = "OmniMind Logo",
                modifier = Modifier
                    .size(164.dp)
                    .graphicsLayer(
                        scaleX = pulseScale,
                        scaleY = pulseScale,
                        alpha = glowAlpha
                    )
            )

            Spacer(modifier = Modifier.height(20.dp))

            Text(
                text = buildAnnotatedString {
                    withStyle(
                        SpanStyle(
                            color = OmniColors.SilverWhite,
                            fontWeight = FontWeight.Bold
                        )
                    ) {
                        append("Omni")
                    }
                    withStyle(
                        SpanStyle(
                            color = OmniColors.Crimson,
                            fontWeight = FontWeight.Bold
                        )
                    ) {
                        append("Mind")
                    }
                },
                fontSize = 40.sp,
                letterSpacing = (-0.8).sp
            )

            Spacer(modifier = Modifier.height(8.dp))

            Text(
                text = "One Interface. Infinite Intelligence.",
                color = OmniColors.SilverWhite.copy(alpha = 0.88f),
                fontSize = 14.sp,
                letterSpacing = 0.8.sp
            )

            Spacer(modifier = Modifier.height(44.dp))

            // Glowing crimson-to-white progress bar matching splash artwork
            Box(
                modifier = Modifier
                    .width(240.dp)
                    .height(10.dp)
                    .clip(RoundedCornerShape(50))
                    .background(Color(0xFF1A1A22))
                    .border(1.dp, Color(0xFF3A3A48), RoundedCornerShape(50))
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth(animatedProgress)
                        .fillMaxHeight()
                        .clip(RoundedCornerShape(50))
                        .background(
                            Brush.horizontalGradient(
                                colors = listOf(
                                    Color(0xFF9E0B13),
                                    OmniColors.Crimson,
                                    Color(0xFFFF6B72),
                                    OmniColors.SilverWhite
                                )
                            )
                        )
                )
            }

            Spacer(modifier = Modifier.height(14.dp))

            if (errorText != null) {
                Text(
                    text = errorText,
                    color = OmniColors.RoseError,
                    fontSize = 13.sp
                )
            } else {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.Center
                ) {
                    Text(
                        text = statusText,
                        color = OmniColors.SilverWhite.copy(alpha = 0.85f),
                        fontSize = 14.sp,
                        letterSpacing = 0.5.sp
                    )
                }
            }
        }
    }
}
