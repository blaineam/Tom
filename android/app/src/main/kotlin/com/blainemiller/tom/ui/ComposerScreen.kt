package com.blainemiller.tom.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.ArrowForward
import androidx.compose.material.icons.filled.AutoAwesome
import androidx.compose.material.icons.filled.Casino
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.FavoriteBorder
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.LockOpen
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Remove
import androidx.compose.material.icons.filled.Share
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.blainemiller.tom.AppModel
import com.blainemiller.tom.AppTab
import com.blainemiller.tom.engine.Blueprint
import com.blainemiller.tom.engine.BlockInfo
import com.blainemiller.tom.extras.ComposerExtras
import kotlinx.serialization.json.JsonPrimitive
import kotlin.math.max

private val KEYS = listOf("C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B")
private val MODES = listOf("major", "minor", "dorian", "mixolydian", "pentatonic", "minor-pentatonic")
private val PROGS = listOf("1-5-6-4", "1-6-4-5", "6-4-1-5", "1-4-5-1", "4-5-1-6", "6-7-1-1", "1-6-3-7", "1-4-6-5", "4-6-7-7", "1-7-6-7")
private const val UNIT = 12
private const val GAP = 4

private fun brickWidth(b: BlockInfo) = max(58, max(b.bars, 2) * UNIT)

@Composable
fun ComposerScreen(model: AppModel, modifier: Modifier = Modifier) {
    val bp = model.blueprint
    Box(modifier.fillMaxWidth().verticalScroll(rememberScrollState()), contentAlignment = Alignment.TopCenter) {
        Column(Modifier.widthIn(max = 1000.dp).padding(16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            if (bp == null) EmptyComposer(model) else {
                Header(model, bp)
                TimelineCard(model, bp)
                ComposerExtras(model)
                val sel = model.selectedBlock?.let { id -> bp.blocks.firstOrNull { it.id == id } }
                if (sel != null) Inspector(model, sel)
                else Hint("Tap a block to change what it plays.", Modifier.fillMaxWidth().padding(vertical = 8.dp))
            }
        }
    }
}

@Composable
private fun EmptyComposer(model: AppModel) {
    var style by remember { mutableStateOf("") }
    var length by remember { mutableStateOf("full") }
    var blockMenu by remember { mutableStateOf(false) }
    Panel(title = "Compose a song") {
        Hint("Build a whole song, then snap its sections around: change their length, switch instruments on and off, reshape the melody, or ask Tom to surprise you.")
        ChipPicker(listOf("" to "Any style") + model.styles.map { it.id to it.name }, style, { style = it }, color = { id -> if (id.isEmpty()) Palette.accent else hexColor(model.styles.firstOrNull { it.id == id }?.color ?: "") })
        ChipPicker(listOf("full" to "Full (2 to 3 min)", "short" to "Short (1 to 2 min)", "loop" to "Loop"), length, { length = it })
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            PrimaryButton("Build a whole song", { model.composeNew(style.ifEmpty { null }, length) }, icon = Icons.Filled.AutoAwesome)
            Box {
                SoftButton("Start from a block", { blockMenu = true })
                DropdownMenu(blockMenu, { blockMenu = false }, containerColor = Palette.panel2) {
                    model.blockTypes.filter { it.id != "hit" }.forEach { t -> DropdownMenuItem({ Text(t.name) }, { blockMenu = false; model.addBlock(t.id) }, Modifier.heightIn(min = 48.dp)) }
                }
            }
        }
        model.composerError?.let { InlineError(it) }
    }
}

@Composable
private fun Header(model: AppModel, bp: Blueprint) {
    val ps by model.player.state.collectAsState()
    val saved by model.library.songs.collectAsState()
    var menu by remember { mutableStateOf(false) }
    var addMenu by remember { mutableStateOf(false) }
    val playing = model.source == AppTab.Composer && ps.isPlaying
    Panel {
        Row(verticalAlignment = Alignment.CenterVertically) {
            TextField(
                bp.title, { t -> model.change { it.withTitle(t) } },
                Modifier.weight(1f).heightIn(min = 52.dp).semantics { contentDescription = "Song title" },
                textStyle = TextStyle(color = Palette.ink, fontSize = 20.sp, fontWeight = FontWeight.Bold), singleLine = true,
                colors = TextFieldDefaults.colors(
                    focusedContainerColor = Color.Transparent, unfocusedContainerColor = Color.Transparent, cursorColor = Palette.accent,
                    focusedIndicatorColor = Palette.accent, unfocusedIndicatorColor = Color.Transparent,
                ),
            )
            if (model.isComposing) CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp, color = Palette.accent)
            Box {
                IconButton({ menu = true }, Modifier.size(52.dp)) { Icon(Icons.Filled.MoreVert, "Song actions", tint = Palette.ink) }
                DropdownMenu(menu, { menu = false }, containerColor = Palette.panel2) {
                    DropdownMenuItem({ Text("Build a new song") }, { menu = false; model.composeNew(bp.style) }, leadingIcon = { Icon(Icons.Filled.AutoAwesome, null) })
                    DropdownMenuItem({ Text("Finish my song") }, { menu = false; model.finishArrangement(false) }, leadingIcon = { Icon(Icons.Filled.CheckCircle, null) })
                    DropdownMenuItem({ Text("Re-roll everything unlocked") }, { menu = false; model.finishArrangement(true) }, leadingIcon = { Icon(Icons.Filled.Casino, null) })
                    model.composed?.let { c ->
                        val isSaved = saved.any { it.link == c.song.link }
                        DropdownMenuItem({ Text("Share and export…") }, { menu = false; model.exporting = c }, leadingIcon = { Icon(Icons.Filled.Share, null) })
                        DropdownMenuItem({ Text(if (isSaved) "Saved to Songs" else "Save to Songs") }, { menu = false; model.toggleSaved(c.song) }, leadingIcon = { Icon(if (isSaved) Icons.Filled.Favorite else Icons.Filled.FavoriteBorder, null) })
                    }
                    DropdownMenuItem({ Text("Clear", color = Palette.danger) }, { menu = false; model.clearComposer() }, leadingIcon = { Icon(Icons.Filled.Delete, null, tint = Palette.danger) })
                }
            }
        }
        ChipPicker(model.styles.map { it.id to it.name }, bp.style, { id -> model.change { it.withStyle(id) } }, color = { id -> hexColor(model.styles.firstOrNull { it.id == id }?.color ?: "") })
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.Bottom) {
            Dropdown("Key", KEYS.map { it to it }, bp.key, { k -> model.change { it.withKey(k) } }, Modifier.weight(1f))
            Dropdown("Mode", MODES.map { it to it.replace('-', ' ').replaceFirstChar(Char::uppercase) }, bp.mode, { m -> model.change { it.withMode(m) } }, Modifier.weight(1f))
        }
        Stepper("${bp.bpm} bpm", "Tempo", bp.bpm, 50..200, { v -> model.change { it.withBpm(v) } })
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            PrimaryButton(if (playing) "Pause" else "Play song", { model.playComposer() }, icon = if (playing) Icons.Filled.Pause else Icons.Filled.PlayArrow, enabled = model.composed != null)
            model.composed?.let { Text(clock(it.seconds), style = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace), color = Palette.lcdInk) }
            Box(Modifier.weight(1f)) {}
            Box {
                SoftButton("Add block", { addMenu = true }, icon = Icons.Filled.Add)
                DropdownMenu(addMenu, { addMenu = false }, containerColor = Palette.panel2) {
                    model.blockTypes.forEach { t -> DropdownMenuItem({ Text(t.name) }, { addMenu = false; model.addBlock(t.id) }, Modifier.heightIn(min = 48.dp)) }
                }
            }
        }
        model.composerError?.let { InlineError(it) }
    }
}

/** A value with minus and plus buttons, each a 48dp target. */
@Composable
private fun Stepper(text: String, label: String, value: Int, range: IntRange, onChange: (Int) -> Unit) {
    Row(Modifier.fillMaxWidth().semantics(mergeDescendants = true) { contentDescription = "$label, $text" }, verticalAlignment = Alignment.CenterVertically) {
        Text(text, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge.copy(fontFamily = FontFamily.Monospace), color = Palette.ink)
        IconButton({ onChange((value - 1).coerceIn(range)) }, Modifier.size(48.dp), enabled = value > range.first) { Icon(Icons.Filled.Remove, "Less $label", tint = if (value > range.first) Palette.ink else Palette.muted) }
        IconButton({ onChange((value + 1).coerceIn(range)) }, Modifier.size(48.dp), enabled = value < range.last) { Icon(Icons.Filled.Add, "More $label", tint = if (value < range.last) Palette.ink else Palette.muted) }
    }
}

@Composable
private fun TimelineCard(model: AppModel, bp: Blueprint) {
    val ps by model.player.state.collectAsState()
    val blocks = bp.blocks
    val mine = model.source == AppTab.Composer && ps.song != null && ps.song?.song?.link == model.composed?.song?.link && model.starts.size == blocks.size
    var t by remember { mutableDoubleStateOf(0.0) }
    LaunchedEffect(mine, ps.isPlaying) {
        if (!mine) return@LaunchedEffect
        t = model.player.positionSeconds()
        while (ps.isPlaying) { androidx.compose.runtime.withFrameMillis { }; t = model.player.positionSeconds() }
    }
    val widths = blocks.map(::brickWidth)
    val index = if (mine) (model.starts.indexOfLast { it <= t }).coerceAtLeast(0) else 0
    val scroll = rememberScrollState()
    val density = LocalDensity.current
    LaunchedEffect(index, mine) { if (mine) scroll.animateScrollTo(with(density) { (widths.take(index).sumOf { it + GAP } - 40).coerceAtLeast(0).dp.roundToPx() }) }
    Panel(title = "Timeline") {
        Box(Modifier.fillMaxWidth().horizontalScroll(scroll)) {
            Row(horizontalArrangement = Arrangement.spacedBy(GAP.dp), modifier = Modifier.padding(vertical = 4.dp)) {
                blocks.forEachIndexed { i, b -> Brick(b, widths[i], model.selectedBlock == b.id) { model.selectedBlock = if (model.selectedBlock == b.id) null else b.id; model.hapticPulse() } }
            }
            if (mine && index < blocks.size) {
                val end = model.starts.getOrNull(index + 1) ?: model.composed?.seconds ?: t
                val frac = if (end > model.starts[index]) ((t - model.starts[index]) / (end - model.starts[index])).coerceIn(0.0, 1.0) else 0.0
                val x = widths.take(index).sumOf { it + GAP } + widths[index] * frac
                Box(Modifier.offset(x = x.dp, y = 0.dp).width(2.dp).height(86.dp).background(Palette.ink))
            }
        }
        Hint("${blocks.count { it.kind != "hit" }} sections · ${blocks.sumOf { it.bars }} bars")
    }
}

@Composable
private fun Brick(b: BlockInfo, width: Int, on: Boolean, onClick: () -> Unit) {
    val shape = RoundedCornerShape(10.dp)
    Column(
        Modifier.width(width.dp).height(78.dp).background(blockColor(b.kind), shape).border(if (on) 3.dp else 0.dp, Palette.ink, shape)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = "${b.kind} block, ${b.bars} bars${if (b.locked) ", locked" else ""}"; selected = on }
            .padding(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(b.kind.replaceFirstChar(Char::uppercase), style = MaterialTheme.typography.labelMedium, color = Palette.onAccent, fontWeight = FontWeight.Bold, maxLines = 1)
            if (b.locked) Icon(Icons.Filled.Lock, null, Modifier.size(12.dp), tint = Palette.onAccent)
        }
        Text(if (b.kind == "hit") "end" else "${b.bars} bars", style = MaterialTheme.typography.labelSmall.copy(fontFamily = FontFamily.Monospace), color = Palette.onAccent.copy(alpha = 0.75f))
        Box(Modifier.weight(1f)) {}
        Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
            for (k in listOf("pad", "arp", "bass", "lead", "counter", "bells")) Box(Modifier.weight(1f).height(4.dp).background(Color.Black.copy(alpha = if (b.layer(k)) 0.55f else 0.12f), RoundedCornerShape(2.dp)))
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Inspector(model: AppModel, block: BlockInfo) {
    fun set(f: (BlockInfo) -> BlockInfo) = model.changeBlock(block.id, f)
    val dens = block.melodyNum("density", 0.5)
    val sync = block.melodyNum("syncopation", 0.3)
    Panel(title = "${block.kind.replaceFirstChar(Char::uppercase)} block") {
        if (block.kind == "hit") {
            Hint("The ending lands a tonic chord, a crash and a rising bell sparkle, then rings out.")
        } else {
            Stepper("${block.bars} bars", "Length", block.bars, 1..32, { v -> set { it.withBars(v) } })
            SectionLabel("Layers")
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Blueprint.layerLabels.forEach { (k, label) -> ToggleChip(label, block.layer(k)) { v -> set { it.withLayer(k, v) } } }
            }
            SectionLabel("Drums")
            ChipPicker(listOf("none", "light", "half", "full", "build").map { it to it.replaceFirstChar(Char::uppercase) }, block.layerText("drums").ifEmpty { "none" }, { v -> set { it.withLayerText("drums", v) } })
            SectionLabel("Filter sweep")
            ChipPicker(listOf("none" to "None", "rise" to "Open up", "fall" to "Close down"), block.layerText("filter").ifEmpty { "none" }, { v -> set { it.withLayerText("filter", v) } })
            SectionLabel("Chords")
            val options = buildList {
                add("" to "Style's own"); PROGS.forEach { add(it to it) }
                if (block.progression.isNotEmpty() && block.progression !in PROGS) add(block.progression to "${block.progression} (yours)")
            }
            Dropdown("Chords", options, block.progression, { v -> set { it.withProgression(v) } })
            LcdField(block.progression, { v -> set { it.withProgression(v) } }, "or type your own: Imaj7-vi7-ii7-V7", imeAction = androidx.compose.ui.text.input.ImeAction.Done, label = "Your own chords")
            DialSlider("Melody busy-ness", "${(dens * 100).toInt()}%", dens.toFloat(), { v -> set { it.withMelody("density", JsonPrimitive(v.toDouble())) } }, 0f..1f)
            DialSlider("Syncopation", "${(sync * 100).toInt()}%", sync.toFloat(), { v -> set { it.withMelody("syncopation", JsonPrimitive(v.toDouble())) } }, 0f..1f)
            SectionLabel("Melody shape")
            ChipPicker(listOf("arch", "rise", "fall", "wave", "flat").map { it to it.replaceFirstChar(Char::uppercase) }, block.melodyText("contour", "arch"), { v -> set { it.withMelody("contour", JsonPrimitive(v)) } })
            SectionLabel("Phrase form")
            ChipPicker(listOf("AABA", "ABAB", "AAAB", "ABAC", "ABCD").map { it to it }, block.melodyText("form", "AABA"), { v -> set { it.withMelody("form", JsonPrimitive(v)) } })
            SectionLabel("Register")
            ChipPicker(listOf(0 to "Low", 1 to "Mid", 2 to "High"), block.melodyNum("octave", 1.0).toInt(), { v -> set { it.withMelody("octave", JsonPrimitive(v)) } })
        }
        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            SoftButton("Play this block", { model.playBlock(block.id) }, icon = Icons.Filled.PlayArrow)
            if (block.kind != "hit") SoftButton("Surprise me", { model.surprise(block.id) }, icon = Icons.Filled.AutoAwesome, enabled = !block.locked)
            SoftButton(if (block.locked) "Unlock" else "Lock", { set { it.withLocked(!block.locked) } }, icon = if (block.locked) Icons.Filled.LockOpen else Icons.Filled.Lock)
            IconButton({ model.change { it.move(block.id, -1) } }, Modifier.size(52.dp)) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Move earlier", tint = Palette.ink) }
            IconButton({ model.change { it.move(block.id, 1) } }, Modifier.size(52.dp)) { Icon(Icons.AutoMirrored.Filled.ArrowForward, "Move later", tint = Palette.ink) }
            if (block.kind != "hit") SoftButton("Copy", { model.change { it.duplicate(block.id) } }, icon = Icons.Filled.ContentCopy)
            SoftButton("Delete", { val id = block.id; model.selectedBlock = null; model.change { it.remove(id) } }, icon = Icons.Filled.Delete)
        }
    }
}
