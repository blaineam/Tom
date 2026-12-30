package com.blainemiller.tom.plus

import com.blainemiller.tom.engine.NativeCore
import com.blainemiller.tom.engine.TomException

/** The engine calls behind the extras. [JniPlusEngine] is the Rust core; tests may pass a fake. */
interface PlusEngine {
    /** A WAV of the song fitted to exactly [seconds]. */
    fun exact(songJson: String, seconds: Double): ByteArray
    /** A WAV of one pass that repeats without a seam. */
    fun loop(songJson: String): ByteArray
    fun wav24(songJson: String): ByteArray
    /** Renders the stems and keeps them, ready to mix. */
    fun mixer(stemJsons: List<String>): StemMixer
}
interface StemMixer : AutoCloseable {
    /** The stems at [gains] as interleaved 16-bit stereo, or null once closed. */
    fun mix(gains: FloatArray): ShortArray?
}

/** The JNI face (src/direct/cpp/tom_jni_plus.c). Use [JniPlusEngine]. */
object PlusCore {
    @JvmStatic external fun exactWav(song: ByteArray, seconds: Double, errorOut: Array<ByteArray?>): ByteArray?
    @JvmStatic external fun loopWav(song: ByteArray, errorOut: Array<ByteArray?>): ByteArray?
    @JvmStatic external fun wav24(song: ByteArray, errorOut: Array<ByteArray?>): ByteArray?
    @JvmStatic external fun mixerOpen(songs: Array<ByteArray>, errorOut: Array<ByteArray?>): Long
    @JvmStatic external fun mixerFrames(handle: Long): Int
    @JvmStatic external fun mixerMix(handle: Long, gains: FloatArray, out: ShortArray)
    @JvmStatic external fun mixerClose(handle: Long)
}

class JniPlusEngine : PlusEngine {
    init { NativeCore.load() }

    private fun b(s: String) = s.toByteArray(Charsets.UTF_8)
    private fun <T> checked(call: (Array<ByteArray?>) -> T?): T {
        val err = arrayOfNulls<ByteArray>(1)
        return call(err) ?: throw TomException(err[0]?.let { String(it, Charsets.UTF_8) }?.takeIf { it.isNotBlank() } ?: "The engine could not render this song.")
    }
    override fun exact(songJson: String, seconds: Double) = checked { PlusCore.exactWav(b(songJson), seconds, it) }
    override fun loop(songJson: String) = checked { PlusCore.loopWav(b(songJson), it) }
    override fun wav24(songJson: String) = checked { PlusCore.wav24(b(songJson), it) }
    override fun mixer(stemJsons: List<String>): StemMixer {
        val handle = checked { e -> PlusCore.mixerOpen(stemJsons.map(::b).toTypedArray(), e).takeIf { it != 0L } }
        return object : StemMixer {
            private var h = handle
            @Synchronized override fun mix(gains: FloatArray): ShortArray? = if (h == 0L) null else ShortArray(PlusCore.mixerFrames(h) * 2).also { PlusCore.mixerMix(h, gains, it) }
            @Synchronized override fun close() { if (h != 0L) PlusCore.mixerClose(h); h = 0 }
        }
    }
}
