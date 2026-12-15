package com.blainemiller.tom.playback

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.PowerManager
import com.blainemiller.tom.AppModel
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.launch

/**
 * Plays nicely with the phone: takes audio focus when music starts, pauses for calls and other players, ducks for
 * navigation prompts, and pauses when headphones are unplugged.
 */
class PlaybackGuard(private val context: Context, private val model: AppModel, scope: CoroutineScope) {
    private val audio = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    private var request: AudioFocusRequest? = null
    private var resumeOnGain = false
    private var noisyRegistered = false
    // The writer thread feeds the speaker, so the CPU must stay awake while music plays with the screen off.
    private val wakeLock = (context.getSystemService(Context.POWER_SERVICE) as PowerManager).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "Tom:playback").apply { setReferenceCounted(false) }

    private val noisy = object : BroadcastReceiver() {
        override fun onReceive(c: Context?, i: Intent?) { if (i?.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) model.player.pause() }
    }

    private val listener = AudioManager.OnAudioFocusChangeListener { change ->
        when (change) {
            AudioManager.AUDIOFOCUS_GAIN -> { model.player.volume = 1f; if (resumeOnGain) { resumeOnGain = false; model.player.play() } }
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> { if (model.player.state.value.isPlaying) { resumeOnGain = true; model.player.pause() } }
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK -> model.player.volume = 0.3f
            AudioManager.AUDIOFOCUS_LOSS -> { resumeOnGain = false; model.player.pause(); abandon() }
        }
    }

    init {
        scope.launch {
            model.player.state.map { it.isPlaying }.distinctUntilChanged().collect { playing -> if (playing) started() else if (!resumeOnGain) stopped() }
        }
    }

    private fun started() {
        if (request == null) {
            val r = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
                .setOnAudioFocusChangeListener(listener).build()
            request = r
            if (audio.requestAudioFocus(r) == AudioManager.AUDIOFOCUS_REQUEST_FAILED) { request = null; model.player.pause(); return }
        }
        if (!wakeLock.isHeld) wakeLock.acquire(6 * 60 * 60 * 1000L)
        if (!noisyRegistered) { context.registerReceiver(noisy, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY)); noisyRegistered = true }
    }

    private fun stopped() {
        if (wakeLock.isHeld) wakeLock.release()
        if (noisyRegistered) { context.unregisterReceiver(noisy); noisyRegistered = false }
        // Keep focus while paused for a moment so resuming is instant; give it up so other apps can play.
        abandon()
    }

    private fun abandon() { request?.let { audio.abandonAudioFocusRequest(it) }; request = null }
}
