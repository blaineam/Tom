package com.blainemiller.tom.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

/** Tom's colours, the same as the Apple app's Theme.swift: dark panels, one accent (the gecko's green) and no warm hues. */
object Palette {
    val body = Color(0xFF14161B)
    val panel = Color(0xFF1D2028)
    val panel2 = Color(0xFF252935)
    val edge = Color(0xFF2F3442)
    val ink = Color(0xFFEEF0F5)
    val muted = Color(0xFF9AA1B3)
    val lcd = Color(0xFF0C1410)
    val lcdInk = Color(0xFF9FF2B8)
    val accent = Color(0xFF6FCF97)
    val onAccent = Color(0xFF0D1F14)
    val danger = Color(0xFFFF6B6B)

    /** Colour of a layer in the piano roll. The bass is salmon, not orange, to stay clear of the banned warm hues. */
    fun track(name: String): Color = when (name) {
        "lead" -> Color(0xFF9EF2B8)
        "counter" -> Color(0xFF73C7FF)
        "bells" -> Color(0xFFD9B3FF)
        "arp" -> Color(0xFFFF9EB3)
        "pad" -> Color(0xFF668CE6)
        "bass" -> Color(0xFFF2808C)
        else -> Color.White.copy(alpha = 0.4f)
    }
}

fun hexColor(hex: String): Color {
    val t = hex.trim().removePrefix("#")
    val v = t.toLongOrNull(16)
    return if (t.length == 6 && v != null) Color(0xFF000000 or v) else Palette.accent
}

@Composable
fun TomTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = darkColorScheme(
            primary = Palette.accent, onPrimary = Palette.onAccent,
            secondary = Palette.accent, onSecondary = Palette.onAccent,
            background = Palette.body, onBackground = Palette.ink,
            surface = Palette.panel, onSurface = Palette.ink, surfaceVariant = Palette.panel2, onSurfaceVariant = Palette.muted,
            surfaceContainer = Palette.panel, surfaceContainerHigh = Palette.panel2, surfaceContainerHighest = Palette.panel2,
            outline = Palette.edge, outlineVariant = Palette.edge, error = Palette.danger,
        ),
        content = content,
    )
}

fun clock(seconds: Double): String {
    val s = seconds.coerceAtLeast(0.0).toInt()
    return "${s / 60}:${(s % 60).toString().padStart(2, '0')}"
}

/** Colour of a block on the Composer's timeline: cool blues and greens, a soft red for builds, lilac for breaks. */
fun blockColor(kind: String): Color = when (kind) {
    "intro" -> Color(0xFF739ED1)
    "verse" -> Color(0xFF5CB8B3)
    "build" -> Color(0xFFF28080)
    "chorus" -> Palette.accent
    "break" -> Color(0xFFB38CF2)
    "outro" -> Color(0xFF8C99BF)
    else -> Color.White.copy(alpha = 0.85f)
}
