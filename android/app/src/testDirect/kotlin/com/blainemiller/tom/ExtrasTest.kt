package com.blainemiller.tom

import com.blainemiller.tom.engine.Blueprint
import com.blainemiller.tom.engine.JniBackend
import com.blainemiller.tom.engine.Tom
import com.blainemiller.tom.engine.TomException
import com.blainemiller.tom.extras.Extra
import com.blainemiller.tom.extras.Extras
import com.blainemiller.tom.extras.SUPPORT_NOTE
import com.blainemiller.tom.extras.createExtras
import com.blainemiller.tom.playback.PcmPlayer
import com.blainemiller.tom.plus.JniPlusEngine
import com.blainemiller.tom.plus.Licence
import com.blainemiller.tom.plus.Net
import com.blainemiller.tom.plus.PlusEngine
import com.blainemiller.tom.plus.StemMix
import com.blainemiller.tom.plus.StemMixer
import com.blainemiller.tom.plus.Stems
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.io.File
import java.security.KeyPairGenerator
import java.security.Signature
import java.util.Base64
import kotlin.math.abs

/** The five extras on the model: locked without Tom Plus, and what they do with it. */
@OptIn(ExperimentalCoroutinesApi::class)
class ExtrasTest {
    private class FakeEngine : PlusEngine {
        val asked = mutableListOf<String>()
        var fail: String? = null
        var closed = 0
        private fun answer(what: String): ByteArray { fail?.let { throw TomException(it) }; asked += what; return what.toByteArray() }
        override fun exact(songJson: String, seconds: Double) = answer("exact:$seconds")
        override fun loop(songJson: String) = answer("loop")
        override fun wav24(songJson: String) = answer("wav24")
        override fun mixer(stemJsons: List<String>): StemMixer {
            answer("mixer:${stemJsons.size}")
            return object : StemMixer {
                override fun mix(gains: FloatArray): ShortArray { asked += "mix:" + gains.joinToString(","); return ShortArray(2 * 4410) { (gains.sum() * 100).toInt().toShort() } }
                override fun close() { closed++ }
            }
        }
    }
    private object Dead : Net { override fun call(method: String, url: String, bearer: String?, body: String?): Pair<Int, String> = throw java.io.IOException("offline") }

    private val players = mutableListOf<PcmPlayer>()
    @After fun close() { players.forEach { it.release() } }
    private val engine = FakeEngine()
    private val cache = tempDir()

    private fun TestScope.model(): AppModel = AppModel(Tom(FakeBackend()), PcmPlayer { FakeSink(speed = 1.0) }.also { players += it }, tempDir(), tempDir(), this, StandardTestDispatcher(testScheduler))
    private fun TestScope.extras(m: AppModel, unlocked: Boolean): Extras {
        val kp = KeyPairGenerator.getInstance("Ed25519").generateKeyPair()
        val b64 = Base64.getUrlEncoder().withoutPadding()
        val worker = StandardTestDispatcher(testScheduler)
        val l = Licence(File(tempDir(), "plus.json"), "https://svc.test", listOf(b64.encodeToString(kp.public.encoded.takeLast(32).toByteArray())), Dead, worker)
        if (unlocked) {
            val head = "TOM1." + b64.encodeToString("""{"v":1,"id":"l","p":"tom-android","f":["plus"],"a":"acct","iat":1,"exp":0}""".toByteArray())
            l.restore(head + "." + b64.encodeToString(Signature.getInstance("Ed25519").run { initSign(kp.private); update(head.toByteArray()); sign() }))
        }
        assertEquals(unlocked, l.isUnlocked)
        return Extras(m, l, { engine }, cache, this, worker).also { m.extras = it }
    }

    @Test fun nothingIsThereUntilTheReleaseSwitchIsOn() = runTest {
        val m = model(); advanceUntilIdle()
        val on = Regex("\"onSale\"\\s*:\\s*true").containsMatchIn(File(System.getProperty("tom.repo") ?: "..", "plus/release.json").readText())
        assertEquals("the build follows plus/release.json", on, BuildConfig.PLUS_ON_SALE)
        if (!on) assertNull(createExtras(m, tempDir(), cache, this))
    }

    @Test fun withoutTomPlusNothingRunsAndThePlusScreenOpens() = runTest {
        val m = model(); advanceUntilIdle()
        val x = extras(m, unlocked = false)
        m.composeNew(); advanceUntilIdle()
        for (e in Extra.entries.filter { it != Extra.Mixer }) {
            assertFalse(x.export(m.composed!!.song, e) { throw AssertionError("$e ran") })
            assertTrue(x.plusOpen); assertEquals(e, x.highlight); assertNull(x.working)
            x.closePlus()
        }
        x.openMixer(); advanceUntilIdle()
        assertNull(x.mix); assertTrue(x.plusOpen); assertEquals(Extra.Mixer, x.highlight)
        assertTrue(engine.asked.isEmpty())
    }

    @Test fun eachExportWritesItsFilesWithTheSameNamesAsApple() = runTest {
        val m = model(); advanceUntilIdle()
        val x = extras(m, unlocked = true)
        val s = song(title = "Quiet Owl: 7/8")
        fun make(e: Extra): List<File> { var out: List<File> = emptyList(); assertTrue(x.export(s, e) { out = it }); assertEquals(e, x.working); assertFalse(x.export(s, Extra.Loop) { }); advanceUntilIdle(); assertNull(x.working); return out }
        x.exactSeconds = 90
        assertEquals(listOf("Quiet Owl 78 (1m30s).wav"), make(Extra.ExactLength).map { it.name }); assertEquals("exact:90.0", engine.asked.last())
        assertEquals("loop", make(Extra.Loop).single().also { assertEquals("Quiet Owl 78 loop.wav", it.name) }.readText())
        assertEquals("wav24", make(Extra.Wav24).single().also { assertEquals("Quiet Owl 78 24-bit.wav", it.name) }.readText())
        assertEquals(listOf("Drums", "Bass", "Harmony", "Melody").map { "Quiet Owl 78 $it.wav" }, make(Extra.Stems).map { it.name })
        engine.fail = "Pick a length"
        assertTrue(x.export(s, Extra.ExactLength) { throw AssertionError() }); advanceUntilIdle()
        assertEquals("Pick a length", x.error); assertNull(x.working)
    }

    @Test fun theMixerFollowsItsFadersAndClosesWhenTheSongChanges() = runTest {
        val m = model(); advanceUntilIdle()
        val x = extras(m, unlocked = true)
        m.composeNew(); advanceUntilIdle()
        val written = m.composed!!
        x.openMixer(); advanceUntilIdle()
        assertEquals("mix:1.0,1.0,1.0,1.0", engine.asked.last()); assertEquals("Composer · mixer", m.subtitle)
        val on = m.player.state.value.song!!
        assertEquals(400, on.pcm[0].toInt()); assertEquals("saving and sharing stay about the song", written.song, on.song); assertTrue(m.composerOnAir)
        x.changeMix { it.with(0) { c -> c.copy(muted = true) } }; x.changeMix { it.with(1) { c -> c.copy(level = 0.5f) } }; x.changeMix { it.with(3) { c -> c.copy(level = 0f) } }
        advanceUntilIdle()
        assertEquals("the last fader move wins", "mix:0.0,0.5,1.0,0.0", engine.asked.last()); assertEquals(150, m.player.state.value.song!!.pcm[0].toInt())
        x.closeMixer(); advanceUntilIdle()
        assertTrue(m.player.state.value.song === written); assertEquals("Composer", m.subtitle); assertEquals(1, engine.closed)
        x.openMixer(); advanceUntilIdle(); assertNotNull(x.mix)
        m.change { it.withBpm(91) }; advanceUntilIdle()
        assertNull("the stems are stale", x.mix); assertEquals(2, engine.closed); assertTrue(m.player.state.value.song === m.composed)
        x.openMixer(); m.clearComposer(); advanceUntilIdle()
        assertNull(x.mix); assertFalse(x.openingMixer)
        assertEquals("every mixer that was opened is closed", engine.asked.count { it.startsWith("mixer:") }, engine.closed)
    }

    @Test fun soloWinsOverMuteAndLevelsAreBounded() {
        val m = StemMix(4).with(1) { it.copy(muted = true) }.with(2) { it.copy(level = 9f) }.with(3) { it.copy(level = -1f) }
        assertArrayEquals(floatArrayOf(1f, 0f, 1.5f, 0f), m.gains(), 0f)
        assertArrayEquals(floatArrayOf(0f, 1f, 0f, 0f), m.with(1) { it.copy(solo = true) }.gains(), 0f)
    }

    @Test fun theNoteIsTheOwners() {
        assertTrue(SUPPORT_NOTE.startsWith("Paid features are completely optional. Tom is one of more than 24 apps that one person makes as a hobby project") && SUPPORT_NOTE.endsWith("the app keeps working either way."))
        assertEquals(5, Extra.entries.size)
    }
}

/** The extras through the real JNI shim and the Rust core. */
class ExtrasEngineTest {
    private lateinit var tom: Tom
    private lateinit var plus: PlusEngine
    @org.junit.Before fun load() { assumeTrue("host JNI library not built", System.getProperty("tom.jni") != null); tom = Tom(JniBackend()); plus = JniPlusEngine() }

    private fun ByteArray.le(at: Int, n: Int) = (0 until n).sumOf { (this[at + it].toInt() and 0xff) shl (8 * it) }
    /** Frames in a stereo WAV. */
    private fun frames(w: ByteArray): Int { val bits = w.le(34, 2); return w.le(40, 4) / (bits / 8 * 2) }

    @Test fun theExportsComeFromTheEngine() {
        val s = tom.song("golden-hour", length = "short", style = "pop")
        val r = tom.render(s)
        val secs = Math.round(r.seconds * 1.1).toInt()
        val exact = plus.exact(s.json, secs.toDouble())
        assertEquals("the exact sample", secs * 44100, frames(exact)); assertEquals(16, exact.le(34, 2))
        val loop = plus.loop(s.json)
        assertTrue("the ending is not in the loop", frames(loop) in 1 until r.frames)
        val w = plus.wav24(s.json)
        assertEquals(24, w.le(34, 2)); assertEquals(r.frames, frames(w))
        for (f in 40_000 until 41_000) {     // the same audio, finer
            val v = (w.le(44 + f * 6, 3) shl 8) shr 8
            assertTrue(abs(v / 256.0 - r.pcm[2 * f]) < 3)
        }
        try { plus.exact(s.json, 1.0); throw AssertionError("expected a refusal") } catch (e: TomException) { assertTrue(e.message!!, e.message!!.contains("between 5 seconds")) }
    }

    @Test fun theStemsLineUpAndTheMixerSumsThem() {
        val b = Blueprint.parse(tom.song("golden-hour", length = "short", style = "pop").json)!!
        val stems = Stems.of(b).map { tom.render(it) }
        assertEquals(1, stems.map { it.frames }.toSet().size)
        val gains = floatArrayOf(0f, 0.5f, 1f, 1.2f)
        plus.mixer(Stems.of(b).map { tom.song(it).json }).use { m ->
            val got = m.mix(gains)!!
            assertEquals(stems[0].pcm.size, got.size)
            for (i in 80_000 until 90_000) {
                val want = stems.indices.sumOf { (stems[it].pcm[i] * gains[it]).toDouble() }.coerceIn(-32767.0, 32767.0)
                assertTrue("sample $i", abs(want - got[i]) <= 1.0)
            }
            assertTrue(m.mix(FloatArray(4))!!.all { it == 0.toShort() })
            m.close(); assertNull("a closed mixer is silent, not a crash", m.mix(gains))
        }
        try { plus.mixer(emptyList()); throw AssertionError("expected a refusal") } catch (_: TomException) { }
    }
}
