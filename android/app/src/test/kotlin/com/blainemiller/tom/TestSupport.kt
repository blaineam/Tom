package com.blainemiller.tom

import com.blainemiller.tom.engine.CoreBackend
import com.blainemiller.tom.engine.RenderedAudio
import com.blainemiller.tom.engine.RenderedSong
import com.blainemiller.tom.engine.TomException
import com.blainemiller.tom.engine.TomSong
import com.blainemiller.tom.playback.PcmSink
import java.io.File
import java.nio.file.Files

fun tempDir(): File = Files.createTempDirectory("tom-test").toFile().also { it.deleteOnExit() }

fun song(link: String = "#a", title: String = "A song", style: String = "pop") = TomSong("{}", link, title, style, "C", "major", 100.0)

/** A rendered song of [seconds] of silence, for the player tests. */
fun rendered(seconds: Double, link: String = "#a") =
    RenderedSong(song(link), ShortArray((seconds * RenderedSong.SAMPLE_RATE).toInt() * 2), seconds, 100.0, emptyList())

/** An engine that answers with plausible JSON, so the wrapper and model logic can be tested without the Rust core. */
class FakeBackend : CoreBackend {
    val calls = mutableListOf<String>()
    var failRender: String? = null
    var decodeResult: String = """{"kind":"none"}"""

    private fun songJson(title: String, link: String, extra: String = "") =
        """{"song":{"title":"$title","style":"pop","key":"C","mode":"major","bpm":108,"notes":[1,2],"blocks":[{"id":"b0","type":"intro","bars":4,"layers":{"pad":true},"melody":{"density":0.5},"locked":false},{"id":"b1","type":"verse","bars":8,"layers":{"bass":true},"melody":{},"locked":false},{"id":"b2","type":"hit","bars":1,"layers":{},"melody":{},"locked":false}]},"link":"$link","title":"$title"$extra}"""
    private fun recipe(tag: String) =
        """{"style":"pop","key":"C","mode":"major","bpm":108,"bars":8,"density":0.5,"syncopation":0.3,"contour":"arch","form":"AABA","octave":1,"progression":"","chords":true,"bass":true,"drums":"light","sound":"","tag":"$tag","link":"#$tag&bpm=108"}"""

    override fun version() = "0.0-fake"
    override fun decodeShare(input: String): String { calls += "decode:$input"; return decodeResult }
    override fun songFromTag(tag: String, length: String?, style: String?, key: String?, bpm: Double, gen: Int): String {
        calls += "song:$tag:$length:$style"; return songJson("Song $tag", "#song:$tag")
    }
    override fun melodyFromTag(tag: String): String { calls += "melody:$tag"; return songJson("Tune $tag", "#$tag", ""","recipe":${recipe(tag)}""") }
    override fun melodySong(recipeJson: String): String {
        calls += "recipe"
        val tag = Regex("\"tag\":\"([^\"]*)\"").find(recipeJson)?.groupValues?.get(1) ?: "x"
        return songJson("Tune $tag", "#$tag", ""","recipe":${recipe(tag)}""")
    }
    override fun radioTrack(station: String, seed: String, n: Long, quick: Boolean): String { calls += "radio:$station:$n"; return songJson("Track $n", "#song:$station-$seed-$n") }
    override fun randomTag(seed: String) = "tag-" + seed.take(4)
    override fun catalog() = """{"styles":[{"id":"pop","name":"Pop","blurb":"Bright","key":"C","mode":"major","bpm":108,"color":"#ffb000"},{"id":"jazz","name":"Jazz","blurb":"Warm","key":"F","mode":"dorian","bpm":96,"color":"#4aa3df"}],"stations":[{"id":"mix","name":"Mix"},{"id":"jazz","name":"Jazz"}]}"""
    override fun songLink(songJson: String) = songJson.let { """{"song":$it,"link":"#song=edited","title":"Edited"}""" }
    override fun validate(songJson: String) = """{"ok":true,"seconds":12.5,"starts":[0.0,6.0,12.0]}"""
    override fun makeBlock(kind: String) = """{"block":{"id":"new-$kind","type":"$kind","bars":8,"layers":{"pad":true},"melody":{},"locked":false}}"""
    override fun autoBlock(songJson: String, blockJson: String, seed: String, rich: Boolean) = """{"block":{"id":"b1","type":"verse","bars":4,"layers":{"bass":true,"lead":true},"melody":{"density":0.9},"locked":false}}"""
    override fun autoFill(songJson: String, seed: String, reroll: Boolean, length: String, rich: Boolean) = """{"song":{"title":"Filled","style":"pop","key":"C","mode":"major","bpm":100,"blocks":[{"id":"b0","type":"intro","bars":4},{"id":"hit","type":"hit","bars":1}]}}"""
    override fun blockTypes() = """[{"id":"intro","bars":8,"energy":1},{"id":"verse","bars":16,"energy":2},{"id":"hit","bars":1,"energy":3}]"""
    override fun render(songJson: String): RenderedAudio {
        failRender?.let { throw TomException(it) }
        calls += "render"
        return RenderedAudio(ShortArray(2 * 4410), 0.1, 100.0, """[{"track":"lead","voice":"x","midi":60,"drum":null,"t":0.0,"dur":0.5,"vel":0.8,"open":false},{"track":"drums","voice":"k","midi":null,"drum":"kick","t":0.25,"dur":0.1,"vel":1.0,"open":false}]""")
    }
    override fun export(songJson: String, midi: Boolean) = if (midi) "MThd".toByteArray() else "RIFF".toByteArray()
}

/** A speaker that plays [speed] times faster than real time, so a half-second song takes a few milliseconds. */
class FakeSink(private val speed: Double = 40.0, private val capacityFrames: Int = 22050, private val resetOnFlush: Boolean = false) : PcmSink {
    private var playing = false
    private var queued = 0L
    private var played = 0L
    private var last = System.nanoTime()
    var released = false
    var lastVolume = 1f

    @Synchronized private fun advance() {
        val now = System.nanoTime()
        if (playing) played += minOf(queued, ((now - last) / 1e9 * 44100 * speed).toLong()).also { queued -= it }
        last = now
    }
    @Synchronized override fun play() { advance(); playing = true }
    @Synchronized override fun pause() { advance(); playing = false }
    @Synchronized override fun flush() { advance(); queued = 0; if (resetOnFlush) played = 0 }
    @Synchronized override fun write(pcm: ShortArray, offset: Int, length: Int): Int {
        advance()
        val n = minOf(length / 2L, capacityFrames - queued).toInt().coerceAtLeast(0)
        queued += n
        return n * 2
    }
    @Synchronized override fun playedFrames(): Long { advance(); return played }
    override fun release() { released = true }
    override fun setVolume(volume: Float) { lastVolume = volume }
}
