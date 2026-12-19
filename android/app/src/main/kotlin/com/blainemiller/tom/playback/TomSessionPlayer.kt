package com.blainemiller.tom.playback

import android.os.Looper
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Player
import androidx.media3.common.SimpleBasePlayer
import androidx.media3.common.util.UnstableApi
import com.blainemiller.tom.AppModel
import com.blainemiller.tom.AppTab
import com.blainemiller.tom.engine.RenderedSong
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture

/**
 * The Media3 face of Tom's own player: what the lock screen, the notification, Bluetooth and Android Auto talk to.
 * It owns no audio; every command is handed to [AppModel], and [refresh] republishes the model's state.
 *
 * Radio gets next and previous. Media3 only offers those when the playlist has something on each side, so while a
 * station plays the playlist is [previous?] [now playing] [next], where the neighbours are placeholders that never
 * play: a seek onto one of them is the "skip" command.
 */
@UnstableApi
class TomSessionPlayer(private val model: AppModel) : SimpleBasePlayer(Looper.getMainLooper()) {

    fun refresh() { invalidateState() }

    override fun getState(): State {
        val ps = model.player.state.value
        val song = ps.song
        val skip = model.canSkip
        val back = skip && model.radio.canGoBack.value
        val commands = Player.Commands.Builder().addAll(
            Player.COMMAND_PLAY_PAUSE, Player.COMMAND_STOP, Player.COMMAND_PREPARE, Player.COMMAND_GET_CURRENT_MEDIA_ITEM, Player.COMMAND_GET_METADATA,
            Player.COMMAND_GET_TIMELINE, Player.COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM, Player.COMMAND_SET_MEDIA_ITEM, Player.COMMAND_CHANGE_MEDIA_ITEMS,
        )
        if (skip) commands.addAll(Player.COMMAND_SEEK_TO_NEXT, Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM)
        if (back) commands.addAll(Player.COMMAND_SEEK_TO_PREVIOUS, Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM)

        val builder = State.Builder()
            .setAvailableCommands(commands.build())
            .setPlayWhenReady(ps.isPlaying, Player.PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST)
        if (song == null) {
            return builder.setPlaybackState(if (ps.isLoading) Player.STATE_BUFFERING else Player.STATE_IDLE).build()
        }
        val items = ArrayList<MediaItemData>()
        if (back) items.add(placeholder("previous", "Previous song"))
        items.add(
            MediaItemData.Builder(song.song.link)
                .setMediaItem(
                    MediaItem.Builder().setMediaId("now:" + song.song.link).setMediaMetadata(
                        MediaMetadata.Builder().setTitle(song.song.title).setArtist(model.subtitle).setIsPlayable(true).setIsBrowsable(false)
                            .setArtworkData(coverFor(song), MediaMetadata.PICTURE_TYPE_FRONT_COVER)
                            .setMediaType(MediaMetadata.MEDIA_TYPE_MUSIC).build(),
                    ).build(),
                )
                .setDurationUs((song.seconds * 1_000_000).toLong())
                .setIsSeekable(true)
                .build(),
        )
        if (skip) items.add(placeholder("next", "Next song"))
        val player = model.player
        return builder
            .setPlaybackState(if (ps.isLoading) Player.STATE_BUFFERING else Player.STATE_READY)
            .setPlaylist(items)
            .setCurrentMediaItemIndex(if (back) 1 else 0)
            .setContentPositionMs { (player.positionSeconds() * 1000).toLong() }
            .build()
    }

    private var coverKey = ""
    private var coverBytes = ByteArray(0)
    /** The genre-styled cover for [song], drawn once per song. */
    private fun coverFor(song: RenderedSong): ByteArray {
        val key = song.song.style + "|" + song.song.title
        if (key != coverKey) {
            val hex = model.styles.firstOrNull { it.id == song.song.style }?.color ?: "#6fcf97"
            coverBytes = CoverArt.png(song.song.style, hex, song.song.title); coverKey = key
        }
        return coverBytes
    }

    private fun placeholder(id: String, title: String) = MediaItemData.Builder("placeholder-$id")
        .setMediaItem(MediaItem.Builder().setMediaId("placeholder:$id").setMediaMetadata(MediaMetadata.Builder().setTitle(title).setIsPlayable(false).setIsBrowsable(false).build()).build())
        .setDurationUs(C.TIME_UNSET)
        .build()

    override fun handleSetPlayWhenReady(playWhenReady: Boolean): ListenableFuture<*> {
        if (playWhenReady) { if (model.player.state.value.song == null) model.playMelody() else model.player.play() } else model.player.pause()
        return Futures.immediateVoidFuture()
    }

    override fun handlePrepare(): ListenableFuture<*> = Futures.immediateVoidFuture()

    override fun handleStop(): ListenableFuture<*> { model.player.pause(); return Futures.immediateVoidFuture() }

    override fun handleRelease(): ListenableFuture<*> = Futures.immediateVoidFuture()

    override fun handleSeek(mediaItemIndex: Int, positionMs: Long, seekCommand: Int): ListenableFuture<*> {
        when (seekCommand) {
            Player.COMMAND_SEEK_TO_NEXT, Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM -> model.skipNext()
            Player.COMMAND_SEEK_TO_PREVIOUS, Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM -> model.skipPrevious()
            else -> {
                // A seek onto a placeholder is the lock screen's own next / previous.
                val item = state.playlist.getOrNull(mediaItemIndex)?.mediaItem?.mediaId
                when (item) {
                    "placeholder:next" -> model.skipNext()
                    "placeholder:previous" -> model.skipPrevious()
                    else -> model.player.seek(positionMs / 1000.0)
                }
            }
        }
        return Futures.immediateVoidFuture()
    }

    /** Android Auto, Assistant and Bluetooth browsers hand back what the library showed: a station or a saved song. */
    override fun handleSetMediaItems(mediaItems: List<MediaItem>, startIndex: Int, startPositionMs: Long): ListenableFuture<*> {
        val id = mediaItems.firstOrNull()?.mediaId ?: return Futures.immediateVoidFuture()
        when {
            id.startsWith(STATION) -> model.stations.firstOrNull { it.id == id.removePrefix(STATION) }?.let { model.tune(it) }
            id.startsWith(SAVED) -> model.open(id.removePrefix(SAVED))
            id == MELODY -> model.playMelody()
        }
        return Futures.immediateVoidFuture()
    }

    companion object {
        const val ROOT = "root"
        const val STATIONS = "stations"
        const val SAVED_FOLDER = "saved"
        const val STATION = "station:"
        const val SAVED = "saved:"
        const val MELODY = "melody"
    }
}
