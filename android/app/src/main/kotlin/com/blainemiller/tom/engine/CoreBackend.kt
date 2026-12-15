package com.blainemiller.tom.engine

/** What a render hands back: interleaved 16-bit stereo audio, its length and tempo, and the note log as JSON. */
class RenderedAudio(val pcm: ShortArray, val seconds: Double, val bpm: Double, val eventsJson: String)

/**
 * The engine as the Kotlin wrapper needs it, at the JSON level. [JniBackend] is the Rust core; unit tests that
 * only care about the wrapper's own logic pass a fake.
 */
interface CoreBackend {
    fun version(): String
    fun decodeShare(input: String): String
    fun songFromTag(tag: String, length: String?, style: String?, key: String?, bpm: Double, gen: Int): String
    fun melodyFromTag(tag: String): String
    fun melodySong(recipeJson: String): String
    fun radioTrack(station: String, seed: String, n: Long, quick: Boolean): String
    fun randomTag(seed: String): String
    fun catalog(): String
    fun songLink(songJson: String): String
    fun validate(songJson: String): String
    fun makeBlock(kind: String): String
    fun autoBlock(songJson: String, blockJson: String, seed: String, rich: Boolean): String
    fun autoFill(songJson: String, seed: String, reroll: Boolean, length: String, rich: Boolean): String
    fun blockTypes(): String

    /** Throws [TomException] with the engine's message when the song cannot be rendered. */
    fun render(songJson: String): RenderedAudio
    /** A WAV (or, with [midi], a MIDI) file of the song. */
    fun export(songJson: String, midi: Boolean): ByteArray
}

class JniBackend : CoreBackend {
    init { NativeCore.load() }

    private fun s(b: ByteArray) = String(b, Charsets.UTF_8)
    private fun b(t: String?) = t?.toByteArray(Charsets.UTF_8)
    private fun bn(t: String) = t.toByteArray(Charsets.UTF_8)

    override fun version() = s(NativeCore.version())
    override fun decodeShare(input: String) = s(NativeCore.decodeShare(bn(input)))
    override fun songFromTag(tag: String, length: String?, style: String?, key: String?, bpm: Double, gen: Int) =
        s(NativeCore.songFromTag(bn(tag), b(length), b(style), b(key), bpm, gen))
    override fun melodyFromTag(tag: String) = s(NativeCore.melodyFromTag(bn(tag)))
    override fun melodySong(recipeJson: String) = s(NativeCore.melodySong(bn(recipeJson)))
    override fun radioTrack(station: String, seed: String, n: Long, quick: Boolean) = s(NativeCore.radioTrack(bn(station), bn(seed), n, quick))
    override fun randomTag(seed: String) = s(NativeCore.randomTag(bn(seed)))
    override fun catalog() = s(NativeCore.catalog())
    override fun songLink(songJson: String) = s(NativeCore.songLink(bn(songJson)))
    override fun validate(songJson: String) = s(NativeCore.validate(bn(songJson)))
    override fun makeBlock(kind: String) = s(NativeCore.makeBlock(bn(kind)))
    override fun autoBlock(songJson: String, blockJson: String, seed: String, rich: Boolean) = s(NativeCore.autoBlock(bn(songJson), bn(blockJson), bn(seed), rich))
    override fun autoFill(songJson: String, seed: String, reroll: Boolean, length: String, rich: Boolean) = s(NativeCore.autoFill(bn(songJson), bn(seed), reroll, bn(length), rich))
    override fun blockTypes() = s(NativeCore.blockTypes())

    private inline fun <T> withRender(songJson: String, use: (Long) -> T): T {
        val err = arrayOfNulls<ByteArray>(1)
        val h = NativeCore.renderOpen(bn(songJson), err)
        if (h == 0L) throw TomException(err[0]?.let(::s)?.takeIf { it.isNotBlank() } ?: "The engine could not render this song.")
        try { return use(h) } finally { NativeCore.renderClose(h) }
    }

    override fun render(songJson: String): RenderedAudio = withRender(songJson) { h ->
        val pcm = ShortArray(NativeCore.frames(h) * 2)
        NativeCore.copyPcm16(h, pcm)
        RenderedAudio(pcm, NativeCore.seconds(h), NativeCore.bpm(h), s(NativeCore.events(h)))
    }

    override fun export(songJson: String, midi: Boolean): ByteArray =
        withRender(songJson) { h -> if (midi) NativeCore.midi(h) else NativeCore.wav(h) }
}
