package com.blainemiller.tom.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.blainemiller.tom.engine.RenderedSong
import com.blainemiller.tom.playback.PcmPlayer
import kotlin.math.max
import kotlin.math.min

/** The "screen": every note of the song on a dark LCD, with the playhead moving through it. Touch or drag to jump. */
@Composable
fun PianoRoll(song: RenderedSong?, player: PcmPlayer, playing: Boolean, current: RenderedSong?, modifier: Modifier = Modifier, height: Dp = 170.dp) {
    var now by remember { mutableDoubleStateOf(-1.0) }
    val isCurrent = song != null && current?.song?.link == song.song.link
    LaunchedEffect(song, isCurrent, playing) {
        if (!isCurrent) { now = -1.0; return@LaunchedEffect }
        now = player.positionSeconds()
        while (playing) {
            androidx.compose.runtime.withFrameMillis { }
            val t = player.positionSeconds()
            if (kotlin.math.abs(t - now) > 1.0 / 30) now = t
        }
    }
    val shape = RoundedCornerShape(14.dp)
    val state = if (song == null) "Loading" else "${clock(max(now, 0.0))} of ${clock(song.seconds)}"
    Box(
        modifier.fillMaxWidth().height(height).clip(shape).background(Palette.lcd, shape).border(1.dp, Palette.edge, shape)
            .semantics {
                contentDescription = "Piano roll"
                stateDescription = state
                if (song != null && isCurrent) customActions = listOf(
                    CustomAccessibilityAction("Forward 5 seconds") { player.seek(min(song.seconds, player.positionSeconds() + 5)); true },
                    CustomAccessibilityAction("Back 5 seconds") { player.seek(max(0.0, player.positionSeconds() - 5)); true },
                )
            }
            .pointerInput(song, isCurrent) {
                if (song == null || !isCurrent) return@pointerInput
                awaitEachGesture {
                    val down = awaitFirstDown()
                    val w = size.width.toFloat()
                    fun scrub(x: Float) { val t = song.seconds * (x / w).coerceIn(0f, 1f); now = t; player.seek(t) }
                    scrub(down.position.x)
                    do {
                        val e = awaitPointerEvent()
                        e.changes.forEach { if (it.pressed) { scrub(it.position.x); it.consume() } }
                    } while (e.changes.any { it.pressed })
                }
            },
        contentAlignment = Alignment.Center,
    ) {
        if (song == null) CircularProgressIndicator(color = Palette.lcdInk, modifier = Modifier.height(28.dp))
        else Canvas(Modifier.fillMaxWidth().height(height)) { draw(song, now) }
    }
}

private fun androidx.compose.ui.graphics.drawscope.DrawScope.draw(song: RenderedSong, now: Double) {
    val w = size.width; val h = size.height
    val secs = max(song.seconds, 0.001)
    val melodic = song.notes.filter { it.midi != null }
    val lo = (melodic.minOfOrNull { it.midi!! } ?: 48.0) - 1
    val hi = (melodic.maxOfOrNull { it.midi!! } ?: 72.0) + 1
    val drumBand = 14.dp.toPx()
    val roll = h - drumBand - 8.dp.toPx()
    val beat = 60.0 / max(song.bpm, 1.0)
    var t = 0.0
    while (t < secs) {
        drawRect(Color.White.copy(alpha = 0.05f), Offset((w * t / secs).toFloat(), 0f), Size(1.dp.toPx(), h))
        t += beat * 4
    }
    for (n in melodic) {
        val x = (w * n.time / secs).toFloat()
        val nw = max(2.dp.toPx(), (w * n.duration / secs).toFloat())
        val y = 4.dp.toPx() + (roll * (1 - (n.midi!! - lo) / max(hi - lo, 1.0))).toFloat()
        val past = n.time + n.duration < now
        val live = n.time <= now && now < n.time + n.duration
        val alpha = if (live) 1f else if (past) 0.35f else if (n.track == "pad") 0.35f else 0.85f
        val thick = if (n.track == "pad") 3.dp.toPx() else 5.dp.toPx()
        drawRoundRect(Palette.track(n.track).copy(alpha = alpha), Offset(x, y), Size(nw, thick), CornerRadius(2.dp.toPx()))
    }
    for (n in song.notes) {
        if (n.drum == null) continue
        val x = (w * n.time / secs).toFloat()
        drawRect(Palette.lcdInk.copy(alpha = if (n.time < now) 0.25f else 0.6f), Offset(x, h - drumBand), Size(1.5.dp.toPx(), drumBand - 4.dp.toPx()))
    }
    if (now >= 0) drawRect(Palette.ink.copy(alpha = 0.9f), Offset((w * now / secs).toFloat() - 1.dp.toPx(), 0f), Size(2.dp.toPx(), h))
}
