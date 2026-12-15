package com.blainemiller.tom.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.FavoriteBorder
import androidx.compose.material.icons.filled.GraphicEq
import androidx.compose.material.icons.filled.Link
import androidx.compose.material.icons.filled.Piano
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.blainemiller.tom.AppModel
import com.blainemiller.tom.LinkParser
import com.blainemiller.tom.engine.RenderedSong
import kotlinx.coroutines.launch

/**
 * One place for every way to take a song out of Tom. Everything here is free: the link, the WAV and the MIDI file.
 * (The optional extras of the Apple app's sheet are not part of the Android app yet.)
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ExportSheet(model: AppModel, rendered: RenderedSong, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val saved by model.library.songs.collectAsState()
    val isSaved = saved.any { it.link == rendered.song.link }
    var working by remember { mutableStateOf<String?>(null) }
    ModalBottomSheet(onDismiss, containerColor = Palette.panel) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp).padding(bottom = 16.dp).navigationBarsPadding(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text("Share and export", style = MaterialTheme.typography.titleLarge, color = Palette.ink)
            Text(rendered.song.title, style = MaterialTheme.typography.bodyMedium, color = Palette.muted, maxLines = 1)
            Item(Icons.Filled.Link, "Share a link", "Anyone can open it in Tom or on the web.") {
                Sharing.shareLink(context, LinkParser.shareUrl(rendered.song.link), rendered.song.title); onDismiss()
            }
            Item(Icons.Filled.GraphicEq, "Audio file (WAV)", "CD quality, ${clock(rendered.seconds)}.", busy = working == "wav") {
                scope.launch { working = "wav"; model.export(rendered.song, midi = false)?.let { Sharing.shareFile(context, it, "audio/wav"); onDismiss() }; working = null }
            }
            Item(Icons.Filled.Piano, "MIDI file", "One track per part, for GarageBand, Logic and others.", busy = working == "midi") {
                scope.launch { working = "midi"; model.export(rendered.song, midi = true)?.let { Sharing.shareFile(context, it, "audio/midi"); onDismiss() }; working = null }
            }
            Item(if (isSaved) Icons.Filled.Favorite else Icons.Filled.FavoriteBorder, if (isSaved) "Saved in Songs" else "Save to Songs", if (isSaved) "Tap to remove it." else "Keep it on this device.") {
                model.toggleSaved(rendered.song)
            }
            model.message?.let { InlineError(it, Modifier.padding(top = 8.dp)) }
        }
    }
}

@Composable
private fun Item(icon: ImageVector, title: String, detail: String, busy: Boolean = false, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().heightIn(min = 64.dp).clickable(enabled = !busy, role = Role.Button, onClick = onClick).padding(vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        if (busy) CircularProgressIndicator(Modifier.size(24.dp), strokeWidth = 2.dp, color = Palette.accent) else Icon(icon, null, Modifier.size(24.dp), tint = Palette.accent)
        Column {
            Text(title, style = MaterialTheme.typography.titleSmall, color = Palette.ink)
            Text(detail, style = MaterialTheme.typography.bodySmall, color = Palette.muted)
        }
    }
}
