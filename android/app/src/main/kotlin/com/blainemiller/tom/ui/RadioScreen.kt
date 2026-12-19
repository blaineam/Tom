package com.blainemiller.tom.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.FavoriteBorder
import androidx.compose.material.icons.filled.GraphicEq
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.Radio
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.blainemiller.tom.AppModel
import com.blainemiller.tom.AppTab
import android.text.format.DateUtils

@Composable
fun RadioScreen(model: AppModel, modifier: Modifier = Modifier) {
    val radio = model.radio
    val ps by model.player.state.collectAsState()
    val station by radio.station.collectAsState()
    val now by radio.now.collectAsState()
    val preparing by radio.isPreparing.collectAsState()
    val error by radio.error.collectAsState()
    val canGoBack by radio.canGoBack.collectAsState()
    val heard by radio.heard.collectAsState()
    val saved by model.library.songs.collectAsState()
    val live = model.source == AppTab.Radio && station != null
    var pickingMix by androidx.compose.runtime.remember { androidx.compose.runtime.mutableStateOf(false) }

    if (pickingMix) CustomMixDialog(model) { pickingMix = false }
    LazyVerticalGrid(
        GridCells.Adaptive(160.dp), modifier.fillMaxWidth(),
        contentPadding = androidx.compose.foundation.layout.PaddingValues(16.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item(span = { GridItemSpan(maxLineSpan) }) {
            Panel {
                val n = now
                if (live && n != null) {
                    val info = model.styles.firstOrNull { it.id == n.song.style }
                    val color = hexColor(info?.color ?: "")
                    Text("${station?.name ?: ""} Radio".uppercase(), style = MaterialTheme.typography.labelSmall, color = color, fontWeight = FontWeight.Bold)
                    Text(n.song.title, style = MaterialTheme.typography.titleLarge, color = Palette.ink, maxLines = 2, overflow = TextOverflow.Ellipsis, fontWeight = FontWeight.Bold)
                    Text("${info?.name ?: ""} · ${n.song.key} ${n.song.mode} · ${Math.round(n.song.bpm)} bpm", style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace), color = Palette.lcdInk)
                    PianoRoll(n, model.player, ps.isPlaying, ps.song, height = 120.dp)
                    ProgressBar(model, n, ps.isPlaying)
                    TransportRow(model, n, withSkip = true, canGoBack = canGoBack)
                    Hint("Every song is brand new, written as you listen. It keeps playing with the screen locked, and the lock screen shows the song with play, pause and next.")
                } else if (preparing) {
                    Row(Modifier.fillMaxWidth().heightIn(min = 120.dp), horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically) {
                        CircularProgressIndicator(Modifier.size(28.dp), color = Palette.accent, strokeWidth = 3.dp)
                        Spacer(Modifier.size(12.dp))
                        Text("Writing the first song…", color = Palette.muted)
                    }
                } else {
                    Column(Modifier.fillMaxWidth().heightIn(min = 130.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                        Icon(Icons.Filled.Radio, null, Modifier.size(38.dp), tint = Palette.accent)
                        Spacer(Modifier.size(8.dp))
                        Text("Pick a station", style = MaterialTheme.typography.titleMedium, color = Palette.ink)
                        Text("Tom writes a never-ending run of new songs in the style you choose.", style = MaterialTheme.typography.bodyMedium, color = Palette.muted, textAlign = TextAlign.Center)
                    }
                }
                error?.let { InlineError(it) }
            }
        }
        item(span = { GridItemSpan(maxLineSpan) }) { Text("Stations", style = MaterialTheme.typography.titleMedium, color = Palette.ink, modifier = Modifier.semantics { heading() }) }
        items(model.stations, key = { it.id }) { st ->
            val info = model.styles.firstOrNull { it.id == st.id }
            val color = hexColor(info?.color ?: "")
            val on = live && station?.id == st.id
            val shape = RoundedCornerShape(16.dp)
            Column(
                Modifier.fillMaxWidth().heightIn(min = 104.dp).background(Palette.panel, shape).border(BorderStroke(if (on) 2.dp else 1.dp, if (on) color else Palette.edge), shape)
                    .clickable(role = Role.Button) { model.tune(st) }
                    .semantics { contentDescription = "${st.name} station"; selected = on }
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                    StyleDot(color)
                    if (on) Icon(if (ps.isPlaying) Icons.Filled.GraphicEq else Icons.Filled.Pause, null, Modifier.size(20.dp), tint = color)
                }
                Text(st.name, style = MaterialTheme.typography.titleSmall, color = Palette.ink, fontWeight = FontWeight.SemiBold)
                Text(info?.blurb ?: "Every style, shuffled", style = MaterialTheme.typography.bodySmall, color = Palette.muted, maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
        }
        item(key = "custom-mix") {
            val on = live && com.blainemiller.tom.engine.CustomMix.isCustom(station)
            val shape = RoundedCornerShape(16.dp)
            Column(
                Modifier.fillMaxWidth().heightIn(min = 104.dp).background(Palette.panel, shape).border(BorderStroke(if (on) 2.dp else 1.dp, if (on) Palette.accent else Palette.edge), shape)
                    .clickable(role = Role.Button) { pickingMix = true }
                    .semantics { contentDescription = "Custom mix station"; selected = on }.padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(com.blainemiller.tom.engine.CustomMix.NAME, style = MaterialTheme.typography.titleSmall, color = Palette.ink, fontWeight = FontWeight.SemiBold)
                Text("Pick the genres you like and hear one radio across just those.", style = MaterialTheme.typography.bodySmall, color = Palette.muted, maxLines = 3, overflow = TextOverflow.Ellipsis)
            }
        }
        item(span = { GridItemSpan(maxLineSpan) }) { Text("Songs you've heard", style = MaterialTheme.typography.titleMedium, color = Palette.ink, modifier = Modifier.padding(top = 8.dp)) }
        if (heard.isEmpty()) {
            item(span = { GridItemSpan(maxLineSpan) }) { Hint("Every song Radio plays shows up here, so you can play it again or save it. It's all kept on this device.") }
        } else {
            item(span = { GridItemSpan(maxLineSpan) }) {
                Panel {
                    val shown = heard.take(30)
                    shown.forEachIndexed { i, h ->
                        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                            Row(
                                Modifier.weight(1f).heightIn(min = 52.dp).clickable(role = Role.Button) { model.replayFromHistory(h.link) },
                                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                StyleDot(hexColor(model.styles.firstOrNull { it.id == h.style }?.color ?: ""))
                                Column {
                                    Text(h.title, style = MaterialTheme.typography.bodyLarge, color = Palette.ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    Text("${h.station} · ${DateUtils.getRelativeTimeSpanString(h.playedAt, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS)}", style = MaterialTheme.typography.bodySmall, color = Palette.muted)
                                }
                            }
                            val isSaved = saved.any { it.link == h.link }
                            IconButton({ if (isSaved) model.library.remove(h.link) else model.library.save(h.link, h.title, h.style) }, Modifier.size(52.dp)) {
                                Icon(if (isSaved) Icons.Filled.Favorite else Icons.Filled.FavoriteBorder, if (isSaved) "Remove ${h.title} from Songs" else "Save ${h.title} to Songs", tint = if (isSaved) Palette.accent else Palette.muted)
                            }
                        }
                        if (i != shown.lastIndex) HorizontalDivider(color = Palette.edge)
                    }
                }
            }
        }
    }
}



/** Choose the genres for the Custom mix, then start one radio across them. The picks are remembered on this device. */
@androidx.compose.runtime.Composable
fun CustomMixDialog(model: AppModel, onClose: () -> Unit) {
    var picked by androidx.compose.runtime.remember { androidx.compose.runtime.mutableStateOf(model.customMix.saved(model.styles)) }
    val station = com.blainemiller.tom.engine.CustomMix.station(picked, model.styles)
    androidx.compose.material3.AlertDialog(
        onDismissRequest = onClose,
        title = { Text(com.blainemiller.tom.engine.CustomMix.NAME) },
        text = {
            Column(Modifier.verticalScroll(androidx.compose.foundation.rememberScrollState())) {
                Text("Tick the genres you want. Radio plays new songs across just those.", color = Palette.muted)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    androidx.compose.material3.TextButton(onClick = { picked = model.styles.map { it.id }.toSet() }) { Text("All") }
                    androidx.compose.material3.TextButton(onClick = { picked = emptySet() }) { Text("None") }
                }
                model.styles.forEach { st ->
                    val on = st.id in picked
                    Row(Modifier.fillMaxWidth().clickable(role = Role.Checkbox) { picked = if (on) picked - st.id else picked + st.id }.padding(vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        androidx.compose.material3.Checkbox(checked = on, onCheckedChange = null)
                        StyleDot(hexColor(st.color)); Text(st.name, color = Palette.ink)
                    }
                }
            }
        },
        confirmButton = { androidx.compose.material3.TextButton(enabled = station != null, onClick = { station?.let { model.customMix.save(picked); model.tune(it) }; onClose() }) { Text("Start radio") } },
        dismissButton = { androidx.compose.material3.TextButton(onClick = onClose) { Text("Cancel") } },
    )
}
