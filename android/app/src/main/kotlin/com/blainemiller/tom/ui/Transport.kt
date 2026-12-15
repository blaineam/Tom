package com.blainemiller.tom.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.FavoriteBorder
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.SkipNext
import androidx.compose.material.icons.filled.SkipPrevious
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import com.blainemiller.tom.AppModel
import com.blainemiller.tom.LinkParser
import com.blainemiller.tom.engine.RenderedSong
import kotlinx.coroutines.delay

/** The scrub bar with elapsed and total time. Updates a few times a second while playing. */
@Composable
fun ProgressBar(model: AppModel, song: RenderedSong, playing: Boolean) {
    var position by remember(song) { mutableFloatStateOf(model.player.positionSeconds().toFloat()) }
    var dragging by remember { mutableStateOf(false) }
    LaunchedEffect(song, playing) {
        position = model.player.positionSeconds().toFloat()
        while (playing) { delay(250); if (!dragging) position = model.player.positionSeconds().toFloat() }
    }
    Column {
        TomSlider(
            position, { dragging = true; position = it }, 0f..song.seconds.toFloat().coerceAtLeast(1f), 0,
            { model.player.seek(position.toDouble()); dragging = false },
            Modifier.semantics { contentDescription = "Position"; stateDescription = "${clock(position.toDouble())} of ${clock(song.seconds)}" },
        )
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(clock(position.toDouble()), style = MaterialTheme.typography.labelSmall, color = Palette.muted)
            Text(clock(song.seconds), style = MaterialTheme.typography.labelSmall, color = Palette.muted)
        }
    }
}

/** Previous, play/pause, next (Radio only), then save and share. */
@Composable
fun TransportRow(model: AppModel, song: RenderedSong, withSkip: Boolean, canGoBack: Boolean) {
    val ps by model.player.state.collectAsState()
    val saved by model.library.songs.collectAsState()
    val isSaved = saved.any { it.link == song.song.link }
    val context = LocalContext.current
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        if (withSkip) IconButton({ model.skipPrevious() }, Modifier.size(52.dp), enabled = canGoBack) {
            Icon(Icons.Filled.SkipPrevious, "Previous song", Modifier.size(30.dp), tint = if (canGoBack) Palette.ink else Palette.muted.copy(alpha = 0.5f))
        }
        Box(
            Modifier.size(68.dp).background(Palette.accent, CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            IconButton({ model.player.toggle() }, Modifier.size(68.dp)) {
                if (ps.isLoading) CircularProgressIndicator(Modifier.size(30.dp), color = Palette.onAccent, strokeWidth = 3.dp)
                else Icon(if (ps.isPlaying) Icons.Filled.Pause else Icons.Filled.PlayArrow, if (ps.isPlaying) "Pause" else "Play", Modifier.size(36.dp), tint = Palette.onAccent)
            }
        }
        if (withSkip) IconButton({ model.skipNext() }, Modifier.size(52.dp)) { Icon(Icons.Filled.SkipNext, "Next song", Modifier.size(30.dp), tint = Palette.ink) }
        Box(Modifier.weight(1f)) {}
        IconButton({ model.toggleSaved(song.song) }, Modifier.size(52.dp)) {
            Icon(if (isSaved) Icons.Filled.Favorite else Icons.Filled.FavoriteBorder, if (isSaved) "Remove from Songs" else "Save to Songs", tint = if (isSaved) Palette.accent else Palette.ink)
        }
        IconButton({ Sharing.shareLink(context, LinkParser.shareUrl(song.song.link), song.song.title) }, Modifier.size(52.dp)) { Icon(Icons.Filled.Share, "Share this song", tint = Palette.ink) }
    }
}
