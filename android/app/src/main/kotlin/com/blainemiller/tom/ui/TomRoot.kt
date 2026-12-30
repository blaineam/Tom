package com.blainemiller.tom.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Layers
import androidx.compose.material.icons.filled.LibraryMusic
import androidx.compose.material.icons.filled.MusicNote
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Radio
import androidx.compose.material.icons.filled.SkipNext
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.NavigationRailItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.blainemiller.tom.AppModel
import com.blainemiller.tom.AppTab
import com.blainemiller.tom.extras.ExtrasHost
import com.blainemiller.tom.extras.TitleExtras

private data class Destination(val tab: AppTab, val label: String, val icon: androidx.compose.ui.graphics.vector.ImageVector)

private val destinations = listOf(
    Destination(AppTab.Melody, "Melody", Icons.Filled.MusicNote),
    Destination(AppTab.Composer, "Composer", Icons.Filled.Layers),
    Destination(AppTab.Radio, "Radio", Icons.Filled.Radio),
    Destination(AppTab.Songs, "Songs", Icons.Filled.LibraryMusic),
)

@Composable
fun TomRoot(model: AppModel) {
    val width = LocalConfiguration.current.screenWidthDp
    val rail = width >= 600
    val twoColumn = width >= 840
    val haptic = LocalHapticFeedback.current
    LaunchedEffect(model.hapticTick) { if (model.hapticTick > 0) haptic.performHapticFeedback(HapticFeedbackType.Confirm) }
    // Predictive back: from Radio or Songs, back goes to the Melody Machine before leaving the app.
    BackHandler(enabled = model.tab != AppTab.Melody) { model.tab = AppTab.Melody }

    ExtrasHost(model)
    model.exporting?.let { ExportSheet(model, it) { model.exporting = null } }
    Scaffold(
        containerColor = Palette.body,
        bottomBar = {
            Column {
                MiniPlayer(model)
                if (!rail) NavigationBar(containerColor = Palette.panel) {
                    destinations.forEach { d ->
                        NavigationBarItem(
                            selected = model.tab == d.tab, onClick = { model.tab = d.tab },
                            icon = { Icon(d.icon, null) }, label = { Text(d.label) },
                            colors = NavigationBarItemDefaults.colors(selectedIconColor = Palette.onAccent, selectedTextColor = Palette.accent, indicatorColor = Palette.accent, unselectedIconColor = Palette.muted, unselectedTextColor = Palette.muted),
                        )
                    }
                }
            }
        },
    ) { padding ->
        Row(Modifier.fillMaxSize().padding(padding)) {
            if (rail) NavigationRail(containerColor = Palette.panel) {
                Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally) {
                    destinations.forEach { d ->
                        NavigationRailItem(
                            selected = model.tab == d.tab, onClick = { model.tab = d.tab },
                            icon = { Icon(d.icon, null) }, label = { Text(d.label) }, modifier = Modifier.heightIn(min = 64.dp),
                            colors = NavigationRailItemDefaults.colors(selectedIconColor = Palette.onAccent, selectedTextColor = Palette.accent, indicatorColor = Palette.accent, unselectedIconColor = Palette.muted, unselectedTextColor = Palette.muted),
                        )
                    }
                }
            }
            Column(Modifier.weight(1f).fillMaxSize()) {
                val title = when (model.tab) { AppTab.Melody -> "Melody Machine"; AppTab.Composer -> "Composer"; AppTab.Radio -> "Radio"; AppTab.Songs -> "Songs" }
                Row(Modifier.fillMaxWidth().padding(end = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(title, style = MaterialTheme.typography.headlineSmall, color = Palette.ink, fontWeight = FontWeight.Bold, modifier = Modifier.weight(1f).padding(horizontal = 20.dp, vertical = 12.dp))
                    TitleExtras(model)
                }
                when (model.tab) {
                    AppTab.Melody -> MelodyScreen(model, wide = twoColumn, modifier = Modifier.weight(1f))
                    AppTab.Composer -> ComposerScreen(model, Modifier.weight(1f))
                    AppTab.Radio -> RadioScreen(model, Modifier.weight(1f))
                    AppTab.Songs -> SongsScreen(model, Modifier.weight(1f))
                }
            }
        }
    }
}

/** Keeps what's playing in reach from every tab. */
@Composable
private fun MiniPlayer(model: AppModel) {
    val ps by model.player.state.collectAsState()
    val song = ps.song ?: return
    if (model.tab == model.source) return
    val shape = RoundedCornerShape(18.dp)
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp).background(Palette.panel2, shape).border(1.dp, Palette.edge, shape).padding(start = 16.dp, end = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f).heightIn(min = 56.dp).clickable(role = Role.Button, onClickLabel = "Open the player") { model.tab = model.source }.padding(vertical = 8.dp), verticalArrangement = Arrangement.Center) {
            Text(song.song.title, style = MaterialTheme.typography.titleSmall, color = Palette.ink, maxLines = 1, overflow = TextOverflow.Ellipsis, fontWeight = FontWeight.SemiBold)
            Text(model.subtitle, style = MaterialTheme.typography.bodySmall, color = Palette.muted, maxLines = 1)
        }
        IconButton({ model.player.toggle() }, Modifier.size(52.dp)) {
            Icon(if (ps.isPlaying) Icons.Filled.Pause else Icons.Filled.PlayArrow, if (ps.isPlaying) "Pause" else "Play", tint = Palette.ink)
        }
        if (model.canSkip) IconButton({ model.skipNext() }, Modifier.size(52.dp)) { Icon(Icons.Filled.SkipNext, "Next song", tint = Palette.ink) }
    }
}

