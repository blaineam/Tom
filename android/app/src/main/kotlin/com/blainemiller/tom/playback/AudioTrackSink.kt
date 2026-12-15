package com.blainemiller.tom.playback

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import com.blainemiller.tom.engine.RenderedSong

/** Streams 16-bit stereo through an AudioTrack (AAudio underneath), with about a second of buffer so the CPU can sleep. */
class AudioTrackSink : PcmSink {
    private val track: AudioTrack

    init {
        val format = AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_16BIT).setSampleRate(RenderedSong.SAMPLE_RATE).setChannelMask(AudioFormat.CHANNEL_OUT_STEREO).build()
        val min = AudioTrack.getMinBufferSize(RenderedSong.SAMPLE_RATE, AudioFormat.CHANNEL_OUT_STEREO, AudioFormat.ENCODING_PCM_16BIT)
        track = AudioTrack.Builder()
            .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
            .setAudioFormat(format)
            .setTransferMode(AudioTrack.MODE_STREAM)
            .setBufferSizeInBytes(maxOf(min * 2, RenderedSong.SAMPLE_RATE * 4))
            .setPerformanceMode(AudioTrack.PERFORMANCE_MODE_NONE)
            .build()
    }

    override fun play() = track.play()
    override fun pause() = track.pause()
    override fun flush() = track.flush()
    override fun write(pcm: ShortArray, offset: Int, length: Int): Int {
        val n = track.write(pcm, offset, length, AudioTrack.WRITE_NON_BLOCKING)
        return if (n < 0) 0 else n and 1.inv()
    }
    override fun playedFrames(): Long = track.playbackHeadPosition.toLong() and 0xFFFFFFFFL
    override fun release() = track.release()
    override fun setVolume(volume: Float) { track.setVolume(volume) }
}
