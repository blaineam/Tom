package com.blainemiller.tom.engine

import java.text.Normalizer
import java.util.Locale

/**
 * The JNI face of the Rust core (app/src/main/cpp/tom_jni.c). Strings cross as UTF-8 byte arrays. Nothing here
 * is meant to be called directly: use [Tom], which parses the JSON and throws [TomException] for engine errors.
 */
object NativeCore {
    @Volatile private var loaded = false

    /** Loads `libtom_jni.so` (on a phone) or the library named by the `tom.jni` system property (JVM unit tests). */
    @Synchronized
    fun load() {
        if (loaded) return
        val path = System.getProperty("tom.jni")
        if (path != null) System.load(path) else System.loadLibrary("tom_jni")
        loaded = true
    }

    /** NFKD + lower case, the way the JS engine's `tagOf` sees text. Called back from `decodeShare`. */
    @JvmStatic fun normalizeTag(raw: ByteArray): ByteArray = normalize(String(raw, Charsets.UTF_8)).toByteArray(Charsets.UTF_8)

    fun normalize(text: String): String = Normalizer.normalize(text, Normalizer.Form.NFKD).lowercase(Locale.ROOT)

    @JvmStatic external fun version(): ByteArray
    @JvmStatic external fun decodeShare(input: ByteArray): ByteArray
    @JvmStatic external fun songFromTag(tag: ByteArray, length: ByteArray?, style: ByteArray?, key: ByteArray?, bpm: Double, gen: Int): ByteArray
    @JvmStatic external fun melodyFromTag(tag: ByteArray): ByteArray
    @JvmStatic external fun melodySong(recipe: ByteArray): ByteArray
    @JvmStatic external fun radioTrack(station: ByteArray, seed: ByteArray, n: Long, quick: Boolean): ByteArray
    @JvmStatic external fun randomTag(seed: ByteArray): ByteArray
    @JvmStatic external fun catalog(): ByteArray
    @JvmStatic external fun songLink(song: ByteArray): ByteArray
    @JvmStatic external fun validate(song: ByteArray): ByteArray

    @JvmStatic external fun makeBlock(kind: ByteArray): ByteArray
    @JvmStatic external fun autoBlock(song: ByteArray, block: ByteArray, seed: ByteArray, rich: Boolean): ByteArray
    @JvmStatic external fun autoFill(song: ByteArray, seed: ByteArray, reroll: Boolean, length: ByteArray, rich: Boolean): ByteArray
    @JvmStatic external fun blockTypes(): ByteArray

    @JvmStatic external fun renderOpen(song: ByteArray, errorOut: Array<ByteArray?>): Long
    @JvmStatic external fun renderClose(handle: Long)
    @JvmStatic external fun frames(handle: Long): Int
    @JvmStatic external fun seconds(handle: Long): Double
    @JvmStatic external fun bpm(handle: Long): Double
    @JvmStatic external fun events(handle: Long): ByteArray
    @JvmStatic external fun copyPcm16(handle: Long, out: ShortArray)
    @JvmStatic external fun wav(handle: Long): ByteArray
    @JvmStatic external fun midi(handle: Long): ByteArray
}
