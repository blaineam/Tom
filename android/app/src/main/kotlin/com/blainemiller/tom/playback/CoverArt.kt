package com.blainemiller.tom.playback

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import com.blainemiller.tom.SafeColor
import java.io.ByteArrayOutputStream
import kotlin.math.sin

/**
 * Cover art for the notification, lock screen and Android Auto. Drawn on the device from the song's genre colour and title
 * alone, so the same song always gets the same cover; nothing is fetched, and no warm hue is used.
 * Mirrors CoverArt.swift.
 */
object CoverArt {
    /** FNV-1a so a title always makes the same shapes. */
    fun hash(s: String): Long {
        var h = -3750763034362895579L
        for (b in s.toByteArray(Charsets.UTF_8)) { h = (h xor (b.toLong() and 0xff)) * 1099511628211L }
        return h
    }

    class Palette(val aH: Double, val bH: Double, val aS: Double)

    /** The two cover hues for a style colour: its own (moved to a cool hue if it was warm) and a neighbour on the cool side. */
    fun palette(styleHex: String): Palette {
        val safe = SafeColor.safeHex(styleHex)
        var h = SafeColor.hue(safe).let { if (it < 0) 155.0 else it }
        if (h in 14.0..76.0) h = 155.0
        var hb = (h + 38) % 360
        if (hb in 10.0..80.0) hb = ((h - 38) % 360 + 360) % 360
        return Palette(h, hb, 0.6)
    }

    private fun hsv(h: Double, s: Double, v: Double, a: Int = 255): Int {
        val c = Color.HSVToColor(a, floatArrayOf(h.toFloat(), s.toFloat(), v.toFloat())); return c
    }

    fun bitmap(styleId: String, styleHex: String, title: String, size: Int = 512): Bitmap {
        val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val cv = Canvas(bmp); val s = size.toFloat()
        val pal = palette(styleHex)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        paint.shader = LinearGradient(0f, 0f, 0f, s, hsv(pal.bH, 0.7, 0.32), hsv(pal.bH, 0.7, 0.14), Shader.TileMode.CLAMP)
        cv.drawRect(0f, 0f, s, s, paint); paint.shader = null
        var seed = hash("$styleId|$title")
        fun rnd(): Double { seed = seed * 6364136223846793005L + 1442695040888963407L; return ((seed ushr 33) and 0xFFFFFF) / 16777216.0 }
        val motif = (java.lang.Long.remainderUnsigned(hash(styleId), 4)).toInt()
        paint.style = Paint.Style.STROKE
        when (motif) {
            0 -> for (i in 0 until 5) {
                val r = s * (0.16f + 0.13f * i) + rnd().toFloat() * s * 0.04f
                val cx = s * (0.35f + 0.3f * rnd().toFloat()); val cy = s * (0.35f + 0.3f * rnd().toFloat())
                paint.color = hsv(pal.aH, 0.6, 0.82, (255 * (0.22 + 0.12 * (5 - i) / 5)).toInt()); paint.strokeWidth = s * 0.018f
                cv.drawCircle(cx, cy, r, paint)
            }
            1 -> { paint.style = Paint.Style.FILL; val n = 11; val gap = s * 0.02f; val bw = (s * 0.8f - gap * (n - 1)) / n
                for (i in 0 until n) { val bh = s * (0.18f + 0.5f * rnd().toFloat()); paint.color = hsv(pal.aH, 0.6, 0.82, (255 * (0.35 + 0.4 * rnd())).toInt())
                    cv.drawRoundRect(RectF(s * 0.1f + i * (bw + gap), s - s * 0.14f - bh, s * 0.1f + i * (bw + gap) + bw, s - s * 0.14f), bw / 2, bw / 2, paint) } }
            2 -> for (i in 0 until 6) {
                val y0 = s * (0.2f + 0.11f * i); val amp = s * (0.03f + 0.04f * rnd().toFloat()); val ph = rnd() * 6.28
                paint.color = hsv(pal.aH, 0.6, 0.82, (255 * (0.25 + 0.5 * rnd())).toInt()); paint.strokeWidth = s * 0.016f
                val path = android.graphics.Path(); var x = 0f
                while (x <= s) { val y = y0 + amp * sin(x / s * 6.28 * 2 + ph).toFloat(); if (x == 0f) path.moveTo(x, y) else path.lineTo(x, y); x += 6f }
                cv.drawPath(path, paint)
            }
            else -> { paint.style = Paint.Style.FILL
                for (i in 0 until 26) { val r = s * (0.015f + 0.05f * rnd().toFloat()); val cx = s * (0.08f + 0.84f * rnd().toFloat()); val cy = s * (0.08f + 0.84f * rnd().toFloat())
                    paint.color = hsv(pal.aH, 0.6, 0.82, (255 * (0.2 + 0.5 * rnd())).toInt()); cv.drawCircle(cx, cy, r, paint) } }
        }
        paint.style = Paint.Style.FILL
        paint.shader = RadialGradient(s * 0.28f, s * 0.78f, s * 0.5f, hsv(pal.aH, 0.6, 0.82, 140), hsv(pal.aH, 0.6, 0.82, 0), Shader.TileMode.CLAMP)
        cv.drawRect(0f, 0f, s, s, paint)
        return bmp
    }

    /** PNG bytes for MediaMetadata.setArtworkData. */
    fun png(styleId: String, styleHex: String, title: String): ByteArray {
        val out = ByteArrayOutputStream(); bitmap(styleId, styleHex, title).compress(Bitmap.CompressFormat.PNG, 100, out); return out.toByteArray()
    }
}
