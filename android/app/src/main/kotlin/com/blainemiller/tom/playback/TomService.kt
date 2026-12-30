package com.blainemiller.tom.playback

import android.app.PendingIntent
import android.content.Intent
import androidx.compose.runtime.snapshotFlow
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.DefaultMediaNotificationProvider
import androidx.media3.session.LibraryResult
import androidx.media3.session.MediaLibraryService
import androidx.media3.session.MediaSession
import androidx.media3.session.SessionError
import com.blainemiller.tom.MainActivity
import com.blainemiller.tom.R
import com.blainemiller.tom.TomApp
import com.google.common.collect.ImmutableList
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch

/**
 * The foreground media service: keeps Tom playing with the screen off, owns the notification and lock-screen
 * controls, and answers Android Auto's browse (stations and saved songs).
 */
@UnstableApi
class TomService : MediaLibraryService() {
    private var session: MediaLibrarySession? = null
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    override fun onCreate() {
        super.onCreate()
        val model = (application as TomApp).model
        val player = TomSessionPlayer(model)
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        session = MediaLibrarySession.Builder(this, player, LibraryCallback(model)).setId("tom").setSessionActivity(open).build()
        setMediaNotificationProvider(DefaultMediaNotificationProvider(this).apply { setSmallIcon(R.drawable.ic_notification) })
        scope.launch {
            combine(model.player.state, model.radio.canGoBack, model.radio.station, snapshotFlow { model.subtitle }, snapshotFlow { model.source }) { _, _, _, _, _ -> }
                .collect { player.refresh() }
        }
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaLibrarySession? = session

    override fun onTaskRemoved(rootIntent: Intent?) {
        // Swiping Tom away from Recents stops it unless music is playing.
        val model = (application as TomApp).model
        if (!model.player.state.value.isPlaying) stopSelf()
    }

    override fun onDestroy() {
        scope.cancel()
        session?.run { player.release(); release() }
        session = null
        super.onDestroy()
    }

    private class LibraryCallback(private val model: com.blainemiller.tom.AppModel) : MediaLibrarySession.Callback {
        private fun folder(id: String, title: String) = MediaItem.Builder().setMediaId(id).setMediaMetadata(
            MediaMetadata.Builder().setTitle(title).setIsBrowsable(true).setIsPlayable(false).setMediaType(MediaMetadata.MEDIA_TYPE_FOLDER_MIXED).build(),
        ).build()

        private fun station(id: String, name: String) = MediaItem.Builder().setMediaId(TomSessionPlayer.STATION + id).setMediaMetadata(
            MediaMetadata.Builder().setTitle("$name Radio").setSubtitle("A never-ending run of new songs").setIsBrowsable(false).setIsPlayable(true)
                .setMediaType(MediaMetadata.MEDIA_TYPE_RADIO_STATION).build(),
        ).build()

        private fun saved(link: String, title: String) = MediaItem.Builder().setMediaId(TomSessionPlayer.SAVED + link).setMediaMetadata(
            MediaMetadata.Builder().setTitle(title).setIsBrowsable(false).setIsPlayable(true).setMediaType(MediaMetadata.MEDIA_TYPE_MUSIC).build(),
        ).build()

        override fun onGetLibraryRoot(session: MediaLibrarySession, browser: MediaSession.ControllerInfo, params: LibraryParams?): ListenableFuture<LibraryResult<MediaItem>> =
            Futures.immediateFuture(LibraryResult.ofItem(folder(TomSessionPlayer.ROOT, "Tom"), params))

        override fun onGetChildren(session: MediaLibrarySession, browser: MediaSession.ControllerInfo, parentId: String, page: Int, pageSize: Int, params: LibraryParams?): ListenableFuture<LibraryResult<ImmutableList<MediaItem>>> {
            val items: List<MediaItem> = when (parentId) {
                TomSessionPlayer.ROOT -> listOf(folder(TomSessionPlayer.STATIONS, "Radio stations"), folder(TomSessionPlayer.SAVED_FOLDER, "Saved songs"))
                TomSessionPlayer.STATIONS -> model.stations.map { station(it.id, it.name) }
                TomSessionPlayer.SAVED_FOLDER -> model.library.songs.value.map { saved(it.link, it.title) }
                else -> emptyList()
            }
            val from = (page * pageSize).coerceAtMost(items.size)
            return Futures.immediateFuture(LibraryResult.ofItemList(ImmutableList.copyOf(items.drop(from).take(pageSize.coerceAtLeast(1))), params))
        }

        override fun onGetItem(session: MediaLibrarySession, browser: MediaSession.ControllerInfo, mediaId: String): ListenableFuture<LibraryResult<MediaItem>> {
            val item = when {
                mediaId.startsWith(TomSessionPlayer.STATION) -> model.stations.firstOrNull { it.id == mediaId.removePrefix(TomSessionPlayer.STATION) }?.let { station(it.id, it.name) }
                mediaId.startsWith(TomSessionPlayer.SAVED) -> model.library.songs.value.firstOrNull { it.link == mediaId.removePrefix(TomSessionPlayer.SAVED) }?.let { saved(it.link, it.title) }
                else -> null
            }
            return Futures.immediateFuture(if (item != null) LibraryResult.ofItem(item, null) else LibraryResult.ofError(SessionError.ERROR_BAD_VALUE))
        }

        // Items from browsing carry only an id (no URI): accept them as they are, the player resolves the id itself.
        override fun onAddMediaItems(mediaSession: MediaSession, controller: MediaSession.ControllerInfo, mediaItems: MutableList<MediaItem>): ListenableFuture<MutableList<MediaItem>> =
            Futures.immediateFuture(mediaItems)
    }
}
