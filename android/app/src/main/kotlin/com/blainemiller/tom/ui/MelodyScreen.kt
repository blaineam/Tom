package com.blainemiller.tom.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Casino
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.FavoriteBorder
import androidx.compose.material.icons.filled.Link
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.Piano
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.RestartAlt
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.GraphicEq
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import com.blainemiller.tom.AppModel
import com.blainemiller.tom.AppTab
import com.blainemiller.tom.LinkParser
import com.blainemiller.tom.engine.SoundCatalog
import kotlinx.coroutines.launch

private val KEYS = listOf("C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B")
private val MODES = listOf("major", "minor", "dorian", "mixolydian", "pentatonic", "minor-pentatonic")
private val MAJOR_PROGS = listOf("1-5-6-4", "1-6-4-5", "6-4-1-5", "1-4-5-1", "4-5-1-6", "1-4-6-5", "2-5-1-6", "1-3-4-5")
private val MINOR_PROGS = listOf("6-7-1-1", "1-6-3-7", "1-4-6-5", "6-4-1-5", "4-6-7-7", "1-7-6-7", "1-6-7-1")

@Composable
fun MelodyScreen(model: AppModel, wide: Boolean, modifier: Modifier = Modifier) {
    val scroll = rememberScrollState()
    Box(modifier.fillMaxWidth().verticalScroll(scroll), contentAlignment = Alignment.TopCenter) {
        if (wide) {
            Row(Modifier.widthIn(max = 1180.dp).padding(20.dp), horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                Column(Modifier.weight(0.46f), verticalArrangement = Arrangement.spacedBy(16.dp)) { Screen(model) }
                Column(Modifier.weight(0.54f), verticalArrangement = Arrangement.spacedBy(16.dp)) { Dials(model) }
            }
        } else {
            Column(Modifier.widthIn(max = 640.dp).padding(16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) { Screen(model); Dials(model) }
        }
    }
}

@Composable
private fun Screen(model: AppModel) {
    val ps by model.player.state.collectAsState()
    val playing = model.source == AppTab.Melody && ps.isPlaying
    val style = model.styles.firstOrNull { it.id == model.recipe.style }
    val r = model.recipe
    Panel {
        PianoRoll(model.melody, model.player, playing, ps.song)
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            val m = model.melody
            val meta = if (m == null) "Writing…" else "${style?.name ?: ""} · ${r.key} ${r.mode.replace('-', ' ')} · ${r.bpm} bpm · ${clock(m.seconds)}"
            Text(meta, Modifier.weight(1f), style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace), color = Palette.lcdInk, maxLines = 1)
            if (model.isRenderingMelody) CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp, color = Palette.accent)
        }
        model.melodyError?.let { InlineError(it) }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            PrimaryButton(if (playing) "Pause" else "Play", { model.playMelody() }, icon = if (playing) Icons.Filled.Pause else Icons.Filled.PlayArrow, enabled = model.melody != null)
            SoftButton("New melody", { model.newMelody() }, icon = Icons.Filled.Casino)
            Spacer(Modifier.weight(1f))
            ShareMenu(model)
        }
    }
    Panel(title = "Seed") {
        var seed by remember { mutableStateOf(r.tag) }
        var focused by remember { mutableStateOf(false) }
        LaunchedEffect(r.tag) { if (!focused) seed = r.tag }
        LcdField(seed, { seed = it }, "a few words", Modifier.onFocusChanged { focused = it.isFocused }, onGo = { model.setTag(seed) }, label = "Seed")
        Hint("The seed is the melody's name: the same words always give the same tune, on every device. Turning the dials keeps the seed, so you shape this melody. Roll the dice for a new one.")
    }
}

@Composable
private fun ShareMenu(model: AppModel) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var open by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    val m = model.melody
    Box {
        IconButton({ open = true }, Modifier.size(52.dp), enabled = m != null) {
            if (busy) CircularProgressIndicator(Modifier.size(22.dp), strokeWidth = 2.dp, color = Palette.accent)
            else Icon(Icons.Filled.Share, "Share and export", tint = if (m != null) Palette.ink else Palette.muted)
        }
        DropdownMenu(open, { open = false }, containerColor = Palette.panel2) {
            if (m != null) {
                val saved by model.library.songs.collectAsState()
                val isSaved = saved.any { it.link == m.song.link }
                DropdownMenuItem({ Text("Share link") }, { open = false; Sharing.shareLink(context, LinkParser.shareUrl(m.song.link), m.song.title) }, leadingIcon = { Icon(Icons.Filled.Link, null) })
                DropdownMenuItem({ Text("Audio file (WAV)") }, { open = false; scope.launch { busy = true; model.export(m.song, midi = false)?.let { Sharing.shareFile(context, it, "audio/wav") }; busy = false } }, leadingIcon = { Icon(Icons.Filled.GraphicEq, null) })
                DropdownMenuItem({ Text("MIDI file") }, { open = false; scope.launch { busy = true; model.export(m.song, midi = true)?.let { Sharing.shareFile(context, it, "audio/midi") }; busy = false } }, leadingIcon = { Icon(Icons.Filled.Piano, null) })
                DropdownMenuItem({ Text(if (isSaved) "Saved to Songs" else "Save to Songs") }, { open = false; model.toggleSaved(m.song) }, leadingIcon = { Icon(if (isSaved) Icons.Filled.Favorite else Icons.Filled.FavoriteBorder, null) })
            }
        }
    }
}

@Composable
private fun Dials(model: AppModel) {
    val r = model.recipe
    Panel(title = "Style") {
        ChipPicker(model.styles.map { it.id to it.name }, r.style, { model.chooseStyle(it) }, color = { id -> hexColor(model.styles.firstOrNull { it.id == id }?.color ?: "") })
        model.styles.firstOrNull { it.id == r.style }?.blurb?.takeIf { it.isNotEmpty() }?.let { Hint(it) }
    }
    Panel(title = "Feel") {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Dropdown("Key", KEYS.map { it to it }, r.key, { k -> model.edit { it.copy(key = k) } }, Modifier.weight(1f))
            Dropdown("Mode", MODES.map { it to it.replace('-', ' ').replaceFirstChar(Char::uppercase) }, r.mode, { m -> model.edit { it.copy(mode = m) } }, Modifier.weight(1f))
        }
        DialSlider("Tempo", "${r.bpm} bpm", r.bpm.toFloat(), { v -> model.edit { it.copy(bpm = v.toInt()) } }, 60f..170f, steps = 109)
        DialSlider("Busy-ness", "${(r.density * 100).toInt()}%", r.density.toFloat(), { v -> model.edit { it.copy(density = v.toDouble()) } }, 0f..1f)
        DialSlider("Swing and syncopation", "${(r.syncopation * 100).toInt()}%", r.syncopation.toFloat(), { v -> model.edit { it.copy(syncopation = v.toDouble()) } }, 0f..1f)
        SectionLabel("Length")
        ChipPicker(listOf(4 to "4 bars", 8 to "8 bars", 16 to "16 bars"), r.bars, { b -> model.edit { it.copy(bars = b) } })
    }
    Panel(title = "Tune") {
        SectionLabel("Shape")
        ChipPicker(listOf("arch", "rise", "fall", "wave", "flat").map { it to it.replaceFirstChar(Char::uppercase) }, r.contour, { c -> model.edit { it.copy(contour = c) } })
        SectionLabel("Phrase form")
        ChipPicker(listOf("AABA", "ABAB", "AAAB", "ABAC", "ABCD").map { it to it }, r.form, { f -> model.edit { it.copy(form = f) } })
        SectionLabel("Register")
        ChipPicker(listOf(0 to "Low", 1 to "Mid", 2 to "High"), r.octave, { o -> model.edit { it.copy(octave = o) } })
        SectionLabel("Sound")
        val sounds = listOf("" to "Style's own") + (SoundCatalog.leads[r.style] ?: emptyList()).map { it to (SoundCatalog.names[it] ?: it) }
        Dropdown("Sound", sounds, r.sound, { s -> model.edit { it.copy(sound = s) } })
    }
    Panel(title = "Backing") {
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            ToggleChip("Chords", r.chords) { v -> model.edit { it.copy(chords = v) } }
            ToggleChip("Bass", r.bass) { v -> model.edit { it.copy(bass = v) } }
        }
        SectionLabel("Drums")
        ChipPicker(listOf("none", "light", "half", "full").map { it to it.replaceFirstChar(Char::uppercase) }, r.drums, { d -> model.edit { it.copy(drums = d) } })
        SectionLabel("Chords")
        val minor = r.mode.contains("minor") || r.mode == "dorian"
        val presets = if (minor) MINOR_PROGS else MAJOR_PROGS
        val chordOptions = buildList {
            add("" to "Style's own")
            presets.forEach { add(it to it) }
            if (r.progression.isNotEmpty() && r.progression !in presets) add(r.progression to "${r.progression} (yours)")
        }
        Dropdown("Chords", chordOptions, r.progression, { p -> model.edit { it.copy(progression = p) } })
        LcdField(r.progression, { p -> model.edit { it.copy(progression = p) } }, "or type your own: Imaj7-vi7-ii7-V7", imeAction = androidx.compose.ui.text.input.ImeAction.Done, label = "Your own chords")
    }
    SoftButton("Put the dials back for this seed", { model.resetDials() }, Modifier.fillMaxWidth(), icon = Icons.Filled.RestartAlt)
}

