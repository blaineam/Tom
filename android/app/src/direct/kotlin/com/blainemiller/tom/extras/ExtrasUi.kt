package com.blainemiller.tom.extras

import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.GraphicEq
import androidx.compose.material.icons.filled.Layers
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.Remove
import androidx.compose.material.icons.filled.Repeat
import androidx.compose.material.icons.filled.Timer
import androidx.compose.material.icons.filled.Tune
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.blainemiller.tom.AppModel
import com.blainemiller.tom.engine.RenderedSong
import com.blainemiller.tom.plus.Channel
import com.blainemiller.tom.plus.PlusState
import com.blainemiller.tom.plus.Stems
import com.blainemiller.tom.ui.ExportItem
import com.blainemiller.tom.ui.Hint
import com.blainemiller.tom.ui.InlineError
import com.blainemiller.tom.ui.LcdField
import com.blainemiller.tom.ui.Palette
import com.blainemiller.tom.ui.Panel
import com.blainemiller.tom.ui.PrimaryButton
import com.blainemiller.tom.ui.Sharing
import com.blainemiller.tom.ui.SoftButton
import com.blainemiller.tom.ui.TomSlider

/** The note under the Plus screen. */
const val SUPPORT_NOTE = "Paid features are completely optional. Tom is one of more than 24 apps that one person makes as a hobby project, not as a full-time job. Your support funds new features and the fixes each new device and software update requires. If you find Tom useful, it is appreciated, and the app keeps working either way."
const val FREE_STAYS_FREE = "Every style, sound and dial, Radio, the Composer, saving songs, sharing links, and a standard WAV and MIDI export."

private val Extra.icon: ImageVector get() = when (this) {
    Extra.ExactLength -> Icons.Filled.Timer; Extra.Loop -> Icons.Filled.Repeat; Extra.Stems -> Icons.Filled.Layers
    Extra.Mixer -> Icons.Filled.Tune; Extra.Wav24 -> Icons.Filled.GraphicEq
}

/** The button by the screen's title that opens the Plus screen. */
@Composable
fun TitleExtras(model: AppModel) {
    val x = model.extras ?: return
    TextButton({ x.showPlus(null) }) { Text("Tom Plus", color = Palette.accent, style = MaterialTheme.typography.labelLarge) }
}

// ── in the export sheet ───────────────────────────────────────────────────────────────────────────────

/** The Tom Plus exports, under the free ones. Locked ones open the Plus screen. */
@Composable
fun ExportExtras(model: AppModel, rendered: RenderedSong, onDone: () -> Unit) {
    val x = model.extras ?: return
    val state by x.licence.state.collectAsState()
    val open = state.plan != null
    val context = LocalContext.current
    fun make(e: Extra) { if (!x.export(rendered.song, e) { files -> Sharing.shareFiles(context, files, "audio/wav"); onDone() } && x.plusOpen) onDone() }
    fun title(s: String) = if (open) s else "$s (locked)"
    HorizontalDivider(Modifier.padding(vertical = 8.dp), color = Palette.edge)
    Text("Tom Plus (optional)", style = MaterialTheme.typography.titleSmall, color = Palette.muted, modifier = Modifier.semantics { heading() })
    Row(verticalAlignment = Alignment.CenterVertically) {
        Pick("${x.exactSeconds / 60} min", "minutes", { x.exactSeconds = (x.exactSeconds - 60).coerceAtLeast(5) }, { x.exactSeconds = (x.exactSeconds + 60).coerceAtMost(30 * 60) })
        Pick("${x.exactSeconds % 60} sec", "seconds", { x.exactSeconds = (x.exactSeconds - 5).coerceAtLeast(5) }, { x.exactSeconds = (x.exactSeconds + 5).coerceAtMost(30 * 60) })
    }
    ExportItem(Extra.ExactLength.icon, title("Make it ${com.blainemiller.tom.ui.clock(x.exactSeconds.toDouble())}"), Extra.ExactLength.detail, busy = x.working == Extra.ExactLength) { make(Extra.ExactLength) }
    ExportItem(Extra.Loop.icon, title("Make a seamless loop"), Extra.Loop.detail, busy = x.working == Extra.Loop) { make(Extra.Loop) }
    ExportItem(Extra.Wav24.icon, title("Make a 24-bit WAV"), Extra.Wav24.detail, busy = x.working == Extra.Wav24) { make(Extra.Wav24) }
    ExportItem(Extra.Stems.icon, title("Make stems"), Extra.Stems.detail, busy = x.working == Extra.Stems) { make(Extra.Stems) }
    x.error?.let { InlineError(it, Modifier.padding(top = 8.dp)) }
}

@Composable
private fun Pick(text: String, name: String, less: () -> Unit, more: () -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        IconButton(less, Modifier.size(48.dp)) { Icon(Icons.Filled.Remove, "Fewer $name", tint = Palette.accent) }
        Text(text, style = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace), color = Palette.lcdInk)
        IconButton(more, Modifier.size(48.dp)) { Icon(Icons.Filled.Add, "More $name", tint = Palette.accent) }
    }
}

// ── in the Composer ───────────────────────────────────────────────────────────────────────────────────

/** Levels, mute and solo for the four parts while the song plays. */
@Composable
fun ComposerExtras(model: AppModel) {
    val x = model.extras ?: return
    val state by x.licence.state.collectAsState()
    Panel(title = "Mixer") {
        val mix = x.mix
        if (mix == null) {
            Hint("Turn the drums, bass, harmony and melody up or down, mute them or solo them while the song plays.")
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                val open = state.plan != null
                SoftButton(if (open) "Open the mixer" else "Open the mixer (optional extra)", { x.openMixer() }, icon = if (open) Icons.Filled.Tune else Icons.Filled.Lock, enabled = model.composed != null && !x.openingMixer)
                if (x.openingMixer) CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp, color = Palette.accent)
            }
        } else {
            mix.channels.forEachIndexed { i, c -> Fader(Stems.names[i], c) { change -> x.changeMix { it.with(i, change) } } }
            SoftButton("Close the mixer", { x.closeMixer() })
        }
    }
}

@Composable
private fun Fader(name: String, c: Channel, set: ((Channel) -> Channel) -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(name, Modifier.width(76.dp), style = MaterialTheme.typography.labelLarge, color = Palette.ink)
        TomSlider(c.level, { v -> set { it.copy(level = v) } }, 0f..1.2f, 0, null, Modifier.weight(1f).semantics { contentDescription = "$name level" })
        Letter("M", "Mute $name", c.muted) { on -> set { it.copy(muted = on) } }
        Letter("S", "Solo $name", c.solo) { on -> set { it.copy(solo = on) } }
    }
}
@Composable
private fun Letter(face: String, name: String, on: Boolean, set: (Boolean) -> Unit) {
    val shape = RoundedCornerShape(10.dp)
    Box(
        Modifier.size(48.dp).toggleable(on, role = Role.Switch, onValueChange = set).semantics { contentDescription = name }.padding(4.dp)
            .background(if (on) Palette.accent else Palette.panel2, shape).border(BorderStroke(1.dp, Palette.edge), shape),
        contentAlignment = Alignment.Center,
    ) { Text(face, style = MaterialTheme.typography.labelLarge, color = if (on) Palette.onAccent else Palette.ink, fontWeight = FontWeight.Bold) }
}

// ── the Plus screen ───────────────────────────────────────────────────────────────────────────────────

/** The Plus screen itself, over whatever is open. Mirrors `PaywallView.swift`. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ExtrasHost(model: AppModel) {
    val x = model.extras ?: return
    if (!x.plusOpen) return
    val state by x.licence.state.collectAsState()
    val context = LocalContext.current
    LaunchedEffect(state.openUrl) {
        val url = state.openUrl ?: return@LaunchedEffect
        x.licence.opened()
        openPage(context, url)
        x.onForeground()        // start looking for the finished payment
    }
    ModalBottomSheet({ x.closePlus() }, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true), containerColor = Palette.body) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).padding(bottom = 20.dp).navigationBarsPadding(), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Text("Tom Plus", style = MaterialTheme.typography.headlineMedium, color = Palette.ink, fontWeight = FontWeight.ExtraBold, modifier = Modifier.semantics { heading() })
            Hero()
            YourPlan(state)
            Text("Optional extras that make saving Tom's music as audio files quick and easy, ready for your own projects.", style = MaterialTheme.typography.titleMedium, color = Palette.ink)
            Extra.entries.forEach { Feature(it, it == x.highlight) }
            Panel(title = "Everything you already have stays free") { Hint(FREE_STAYS_FREE) }
            Offer(x, state)
            Hint(SUPPORT_NOTE)
            TextButton({ openPage(context, "https://wemiller.com/privacy/") }) { Text("Privacy Policy", color = Palette.accent) }
            SoftButton("Close", { x.closePlus() })
        }
    }
}

@Composable
private fun YourPlan(state: PlusState) {
    val context = LocalContext.current
    Panel(title = "Your plan") {
        val p = state.plan
        if (p == null) {
            Text("Free", style = MaterialTheme.typography.titleSmall, color = Palette.ink)
            Hint("Everything in Tom except the extras below.")
        } else {
            Text("Tom Plus", style = MaterialTheme.typography.titleSmall, color = Palette.ink)
            Hint(if (p.until == null) "Yours for good." else "Your subscription. Tom renews its key by itself while the plan runs.")
            if (p.holder.isNotEmpty()) Hint(p.holder)
            SoftButton("Copy my key", { copy(context, p.key) }, icon = Icons.Filled.ContentCopy)
        }
    }
}

@Composable
private fun Feature(e: Extra, on: Boolean) {
    val shape = RoundedCornerShape(14.dp)
    Row(
        Modifier.fillMaxWidth().background(if (on) Palette.accent.copy(alpha = 0.14f) else Palette.panel, shape).border(BorderStroke(1.dp, if (on) Palette.accent else Palette.edge), shape).padding(14.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Icon(e.icon, null, Modifier.size(28.dp), tint = Palette.accent)
        Column { Text(e.title, style = MaterialTheme.typography.titleSmall, color = Palette.ink); Hint(e.detail) }
    }
}

/** The plans with the service's prices, what is happening with a purchase, and the box for a key. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Offer(x: Extras, state: PlusState) {
    var key by remember { mutableStateOf("") }
    Panel {
        if (state.plan != null) Text("Thank you for supporting Tom.", style = MaterialTheme.typography.titleSmall, color = Palette.accent)
        else {
            state.plans.forEach { p ->
                PrimaryButton(listOfNotNull(p.title, p.priceText).joinToString("   "), { x.act { buy(p.id) } }, Modifier.fillMaxWidth(), enabled = !state.busy)
                p.trialDays?.let { Hint("The first $it days are free, then the price above. Cancel before they end and you pay nothing.") }
            }
            if (state.plans.isEmpty() && state.plansLoaded) {
                Hint("The plans can't be shown right now. Everything else in Tom works as always.")
                SoftButton("Try again", { x.act { showPlans() } }, enabled = !state.busy)
            }
            if (state.plans.isNotEmpty()) Hint("You pay on Stripe's page in your browser. Monthly and yearly plans renew until you cancel them. The one-time option is paid once and never renews.")
            if (state.pending) SoftButton("I've paid", { x.act { enter("") } }, enabled = !state.busy)
        }
        HorizontalDivider(color = Palette.edge)
        Text("Have a key?", style = MaterialTheme.typography.titleSmall, color = Palette.ink)
        val go = { if (key.isNotBlank() && !state.busy) { val k = key; key = ""; x.act { enter(k) } } }
        LcdField(key, { key = it }, "Paste your Tom Plus key", onGo = go, label = "Tom Plus key")
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            SoftButton("Activate", go, enabled = key.isNotBlank() && !state.busy)
            if (state.plan != null) SoftButton("Remove the key from this device", { x.licence.removeKey() })
        }
        if (state.busy) Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) { CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp, color = Palette.accent); Hint("Asking the licensing service…") }
        state.message?.let { Text(it, style = MaterialTheme.typography.bodyMedium, color = Palette.ink) }
    }
}

/** The banner: four parts of a song as lanes of notes, with faders at the end, in the machine's own colours. */
@Composable
private fun Hero() {
    val shape = RoundedCornerShape(18.dp)
    Canvas(Modifier.fillMaxWidth().height(140.dp).background(Palette.lcd, shape).border(BorderStroke(1.dp, Palette.edge), shape).padding(18.dp)) {
        val faders = size.width * 0.18f
        val width = size.width - faders - 18.dp.toPx()
        val lane = size.height / 4
        val thick = 7.dp.toPx()
        listOf("drums", "bass", "pad", "lead").forEachIndexed { i, track ->
            // (start, length, step) in sixteenths of four bars.
            val notes = when (i) {
                0 -> List(32) { Triple(it * 2f, 0.9f, (it % 2).toFloat()) }
                1 -> List(8) { Triple(it * 8f, 6f, it % 3 * 0.5f) }
                2 -> List(4) { Triple(it * 16f, 15f, it % 2 * 0.5f) }
                else -> List(16) { Triple(it * 4f + it % 3, 2.4f, it * 5 % 4 / 3f) }
            }
            for ((s, len, step) in notes) drawRoundRect(
                Palette.track(track), Offset(width * s / 64, lane * i + (lane - thick) * (1 - step) * 0.8f),
                Size((width * len / 64 - 2.dp.toPx()).coerceAtLeast(3.dp.toPx()), thick), CornerRadius(thick / 2),
            )
            val y = lane * i + lane / 2
            val x0 = size.width - faders
            val knob = x0 + faders * listOf(0.8f, 0.55f, 0.35f, 0.9f)[i]
            drawLine(Palette.edge, Offset(x0, y), Offset(size.width, y), 3.dp.toPx(), StrokeCap.Round)
            drawLine(Palette.accent, Offset(x0, y), Offset(knob, y), 3.dp.toPx(), StrokeCap.Round)
            drawCircle(Palette.accent, 6.dp.toPx(), Offset(knob, y))
        }
        drawLine(Palette.ink, Offset(width * 0.62f, -6.dp.toPx()), Offset(width * 0.62f, size.height + 6.dp.toPx()), 2.dp.toPx(), StrokeCap.Round)
    }
}

private fun openPage(context: Context, url: String) {
    try { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)).addCategory(Intent.CATEGORY_BROWSABLE).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } catch (_: ActivityNotFoundException) { copy(context, url) }
}
private fun copy(context: Context, text: String) { (context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText("Tom", text)) }
