package com.jarvis.companion.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

/** Dark navy / cyan palette matching the Jarvis avatar. */
object JarvisColors {
    val NavyDeep = Color(0xFF050B18)
    val NavySurface = Color(0xFF0B1730)
    val NavySurfaceVariant = Color(0xFF152642)
    val Cyan = Color(0xFF38E1F0)
    val CyanDark = Color(0xFF125C6B)
    val Aqua = Color(0xFF8AF7FF)
    val TextPrimary = Color(0xFFE7F6FA)
    val TextMuted = Color(0xFF9FB8C9)
    val Error = Color(0xFFFF6B6B)
}

@Composable
fun JarvisTheme(content: @Composable () -> Unit) {
    val colors = darkColorScheme(
        primary = JarvisColors.Cyan,
        onPrimary = JarvisColors.NavyDeep,
        primaryContainer = JarvisColors.CyanDark,
        onPrimaryContainer = JarvisColors.TextPrimary,
        secondary = JarvisColors.Aqua,
        onSecondary = JarvisColors.NavyDeep,
        secondaryContainer = JarvisColors.NavySurfaceVariant,
        onSecondaryContainer = JarvisColors.TextPrimary,
        background = JarvisColors.NavyDeep,
        onBackground = JarvisColors.TextPrimary,
        surface = JarvisColors.NavySurface,
        onSurface = JarvisColors.TextPrimary,
        surfaceVariant = JarvisColors.NavySurfaceVariant,
        onSurfaceVariant = JarvisColors.TextMuted,
        error = JarvisColors.Error,
        onError = JarvisColors.NavyDeep,
        outline = JarvisColors.CyanDark,
    )
    MaterialTheme(
        colorScheme = colors,
        typography = Typography(),
        content = content,
    )
}
