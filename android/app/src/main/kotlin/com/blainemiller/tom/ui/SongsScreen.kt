package com.blainemiller.tom.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.background
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AutoAwesome
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.FavoriteBorder
import androidx.compose.material.icons.filled.Layers
import androidx.compose.material.icons.filled.Link
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.blainemiller.tom.AppModel
import com.blainemiller.tom.AppTab
import com.blainemiller.tom.LinkParser
import com.blainemiller.tom.data.SavedSong
import java.text.DateFormat
import java.util.Date

@Composable
fun SongsScreen(model: AppModel, modifier: Modifier = Modifier) {
    val ps by model.player.state.collectAsState()
    val saved by model.library.songs.collectAsState()
    var tag by remember { mutableStateOf("") }
    var style by remember { mutableStateOf("") }
    var length by remember { mutableStateOf("full") }
    var link by remember { mutableStateOf("") }
    var renaming by remember { mutableStateOf<SavedSong?>(null) }
    var newName by remember { mutableStateOf("") }
    val context = LocalContext.current

    fun build() = model.build(tag, style.ifEmpty { null }, length)
    fun openLink() { model.open(link); link = "" }

    Box(modifier.fillMaxWidth().verticalScroll(rememberScrollState()), contentAlignment = Alignment.TopCenter) {
        Column(Modifier.widthIn(max = 760.dp).padding(16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            val opened = model.opened
            if (opened != null && model.source == AppTab.Songs) {
                Panel(title = "Now playing") {
                    Text(opened.song.title, style = MaterialTheme.typography.titleLarge, color = Palette.ink, fontWeight = FontWeight.Bold, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    PianoRoll(opened, model.player, ps.isPlaying, ps.song, height = 120.dp)
                    ProgressBar(model, opened, ps.isPlaying)
                    TransportRow(model, opened, withSkip = false, canGoBack = false)
                }
            }
            Panel(title = "Make a song") {
                Hint("Give Tom a few words and it writes a whole song: intro, verses, choruses, a build and an ending.")
                LcdField(tag, { tag = it }, "any words, or leave blank to surprise me", onGo = ::build, label = "Words for the song")
                ChipPicker(listOf("" to "Any style") + model.styles.map { it.id to it.name }, style, { style = it }, color = { id -> if (id.isEmpty()) Palette.accent else hexColor(model.styles.firstOrNull { it.id == id }?.color ?: "") })
                ChipPicker(listOf("full" to "Full (about 3 min)", "short" to "Short (about 1 min)", "loop" to "Loop"), length, { length = it })
                PrimaryButton(if (model.isBuilding) "Writing…" else "Build a song", ::build, Modifier.fillMaxWidth(), icon = Icons.Filled.AutoAwesome, enabled = !model.isBuilding)
                if (model.isBuilding) Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp, color = Palette.accent); Hint("A whole song takes a moment to write.")
                }
                model.message?.let { InlineError(it) }
            }
            Panel(title = "Open a link") {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    LcdField(link, { link = it }, "paste a Tom link or a tag", Modifier.weight(1f), onGo = ::openLink, keyboardType = KeyboardType.Uri, label = "Tom link or tag")
                    SoftButton("Open", ::openLink, enabled = link.isNotBlank())
                }
                Hint("Links from the Tom website work here too: melodies, songs and stations alike.")
            }
            Text("Saved", style = MaterialTheme.typography.titleMedium, color = Palette.ink)
            if (saved.isEmpty()) {
                Column(
                    Modifier.fillMaxWidth().background(Palette.panel, RoundedCornerShape(18.dp)).padding(vertical = 28.dp, horizontal = 16.dp),
                    horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(Icons.Filled.FavoriteBorder, null, Modifier.size(32.dp), tint = Palette.accent)
                    Text("Nothing saved yet", style = MaterialTheme.typography.titleSmall, color = Palette.ink)
                    Text("Tap the heart on a melody, a Radio song or a song you built and it lands here.", style = MaterialTheme.typography.bodySmall, color = Palette.muted, textAlign = TextAlign.Center)
                }
            } else {
                Panel {
                    saved.forEachIndexed { i, s ->
                        SavedRow(model, s, onRename = { newName = s.title; renaming = s }, onShare = { Sharing.shareLink(context, LinkParser.shareUrl(s.link), s.title) })
                        if (i != saved.lastIndex) HorizontalDivider(color = Palette.edge)
                    }
                }
            }
        }
    }

    renaming?.let { r ->
        AlertDialog(
            onDismissRequest = { renaming = null }, containerColor = Palette.panel2,
            title = { Text("Rename") },
            text = { LcdField(newName, { newName = it }, "Name", onGo = { model.library.rename(r.link, newName); renaming = null }, label = "Name") },
            confirmButton = { TextButton({ model.library.rename(r.link, newName); renaming = null }, enabled = newName.isNotBlank()) { Text("Save", color = Palette.accent) } },
            dismissButton = { TextButton({ renaming = null }) { Text("Cancel", color = Palette.ink) } },
        )
    }
}

@Composable
private fun SavedRow(model: AppModel, s: SavedSong, onRename: () -> Unit, onShare: () -> Unit) {
    var menu by remember { mutableStateOf(false) }
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Row(
            Modifier.weight(1f).heightIn(min = 56.dp).clickable(role = Role.Button) { model.open(s.link) },
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            StyleDot(hexColor(model.styles.firstOrNull { it.id == s.style }?.color ?: ""))
            Column {
                Text(s.title, style = MaterialTheme.typography.bodyLarge, color = Palette.ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(DateFormat.getDateInstance(DateFormat.MEDIUM).format(Date(s.savedAt)), style = MaterialTheme.typography.bodySmall, color = Palette.muted)
            }
        }
        Box {
            IconButton({ menu = true }, Modifier.size(52.dp)) { Icon(Icons.Filled.MoreVert, "More for ${s.title}", tint = Palette.muted) }
            DropdownMenu(menu, { menu = false }, containerColor = Palette.panel2) {
                DropdownMenuItem({ Text("Share link") }, { menu = false; onShare() }, leadingIcon = { Icon(Icons.Filled.Link, null) })
                DropdownMenuItem({ Text("Edit in Composer") }, { menu = false; model.open(s.link, edit = true) }, leadingIcon = { Icon(Icons.Filled.Layers, null) })
                DropdownMenuItem({ Text("Rename") }, { menu = false; onRename() }, leadingIcon = { Icon(Icons.Filled.Edit, null) })
                DropdownMenuItem({ Text("Remove", color = Palette.danger) }, { menu = false; model.library.remove(s.link) }, leadingIcon = { Icon(Icons.Filled.Delete, null, tint = Palette.danger) })
            }
        }
    }
}
