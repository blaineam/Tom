package com.blainemiller.tom

import android.app.Application
import com.blainemiller.tom.engine.Tom
import com.blainemiller.tom.extras.createExtras
import com.blainemiller.tom.playback.AudioTrackSink
import com.blainemiller.tom.playback.PcmPlayer
import com.blainemiller.tom.playback.PlaybackGuard
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import java.io.File

/** One model per process: the activity and the media service both talk to it, so music survives the screen closing. */
class TomApp : Application() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    val model: AppModel by lazy {
        val m = AppModel(Tom.shared, PcmPlayer { AudioTrackSink() }, File(filesDir, "Tom"), cacheDir, scope)
        guard = PlaybackGuard(this, m, scope)
        m.extras = createExtras(m, File(filesDir, "Tom"), cacheDir, scope)
        m
    }
    private var guard: PlaybackGuard? = null
}
