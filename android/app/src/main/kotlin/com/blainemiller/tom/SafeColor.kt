package com.blainemiller.tom

/**
 * The engine's style palette includes warm yellows, golds and ambers. Tom on Android never shows those (owner rule),
 * so any colour whose hue falls in the yellow-orange band is swapped for a cool or red one before it reaches the screen.
 */
object SafeColor {
    private const val CORAL = "#ff7f6e"
    private const val TEAL = "#4fd1c5"

    /** Hue in degrees (0..360) of a "#rrggbb" colour, or -1 for greys. */
    fun hue(hex: String): Double {
        val c = parse(hex) ?: return -1.0
        val r = (c shr 16 and 255) / 255.0; val g = (c shr 8 and 255) / 255.0; val b = (c and 255) / 255.0
        val max = maxOf(r, g, b); val min = minOf(r, g, b); val d = max - min
        if (d < 0.04) return -1.0
        val h = when (max) { r -> ((g - b) / d) % 6; g -> (b - r) / d + 2; else -> (r - g) / d + 4 } * 60
        return if (h < 0) h + 360 else h
    }

    fun safeHex(hex: String): String {
        val h = hue(hex)
        return when {
            h in 14.0..34.0 -> CORAL       // orange
            h in 34.0..75.0 -> TEAL        // amber, gold, yellow, yellow-green
            else -> hex
        }
    }

    fun parse(hex: String): Int? {
        val t = hex.trim().removePrefix("#")
        if (t.length != 6) return null
        return t.toIntOrNull(16)
    }
}
