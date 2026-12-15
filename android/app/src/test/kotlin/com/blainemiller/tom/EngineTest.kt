package com.blainemiller.tom

import com.blainemiller.tom.engine.JniBackend
import com.blainemiller.tom.engine.SharedItem
import com.blainemiller.tom.engine.Tom
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test

/**
 * The real Rust core through the real JNI shim, on the JVM. Needs `android/scripts/build-host.sh` to have built
 * host-out/libtom_jni.dylib; without it these tests are skipped (the build prints that).
 */
class EngineTest {
    private lateinit var tom: Tom

    @Before fun load() {
        assumeTrue("host JNI library not built (run android/scripts/build-host.sh)", System.getProperty("tom.jni") != null)
        tom = Tom(JniBackend())
    }

    @Test fun versionComesThroughJni() { assertTrue(tom.version.isNotBlank()) }

    @Test fun theSameTagGivesTheSameMelodyAndADifferentTagDoesNot() {
        val (a, ra) = tom.melody("hello-tom")
        val (b, rb) = tom.melody("hello-tom")
        val (c, _) = tom.melody("another-tune")
        // (Block ids come from a counter, so the raw JSON differs run to run; the link and the sound do not.)
        assertEquals(a.link, b.link); assertEquals(ra, rb)
        assertTrue(tom.render(a).pcm.contentEquals(tom.render(b).pcm))
        assertNotEquals(a.link, c.link)
        assertEquals("hello-tom", ra.tag)
    }

    @Test fun theNormalizeCallbackReachesJavaAndFoldsUnicode() {
        // "Café" typed precomposed and decomposed, in capitals or not, is the same tag for the engine.
        val composed = tom.decode("#Café") as SharedItem.Melody
        val decomposed = tom.decode("#CAFÉ") as SharedItem.Melody
        assertEquals(composed.song.link, decomposed.song.link)
        assertEquals(composed.recipe.tag, decomposed.recipe.tag)
        // And the wrapper's own normalisation gives the same answer for a bare tag.
        assertEquals(tom.melody("Café").first.link, tom.melody("CAFÉ").first.link)
    }

    @Test fun emojiAndLongTagsSurviveTheByteArrayCrossing() {
        val (s, _) = tom.melody("sunny 🌞 day " + "x".repeat(300))
        assertTrue(s.json.isNotEmpty())
        assertNotNull(tom.render(s))
    }

    @Test fun songLinksDecodeBackToTheSameSong() {
        val s = tom.song("quiet owl", length = "short", style = "jazz")
        val back = tom.decode(s.link) as SharedItem.Song
        assertEquals(s.link, back.song.link)
        assertTrue(tom.render(s).pcm.contentEquals(tom.render(back.song).pcm))
        assertEquals("jazz", s.style)
    }

    @Test fun radioTracksAreDeterministicPerSeedAndIndex() {
        val a = tom.radioTrack("jazz", "seed-1", 3, false)
        val b = tom.radioTrack("jazz", "seed-1", 3, false)
        val c = tom.radioTrack("jazz", "seed-1", 4, false)
        assertEquals(a.link, b.link); assertNotEquals(a.link, c.link)
        assertEquals("jazz", a.style)
    }

    @Test fun radioLinksAndUnknownStylesBehave() {
        val r = tom.decode("#radio:jazz") as SharedItem.Radio
        assertEquals("jazz", r.station)
        try { tom.song("x", style = "zydeco"); throw AssertionError("expected an error") } catch (e: com.blainemiller.tom.engine.TomException) { assertTrue(e.message!!.contains("zydeco")) }
    }

    @Test fun aMelodyRendersToRealAudioAndFiles() {
        val (s, _) = tom.melody("hello-tom")
        val r = tom.render(s)
        assertTrue("seconds ${r.seconds}", r.seconds in 3.0..90.0)
        assertEquals(r.seconds * 44100, r.frames.toDouble(), 2.0)
        assertTrue(r.pcm.any { it.toInt() != 0 })
        assertTrue(r.pcm.all { it in -32767..32767 })
        assertTrue(r.notes.any { it.midi != null })
        val wav = tom.export(s, midi = false); val mid = tom.export(s, midi = true)
        assertEquals("RIFF", String(wav, 0, 4)); assertEquals("MThd", String(mid, 0, 4))
    }

    @Test fun renderingIsDeterministic() {
        val (s, _) = tom.melody("repeat-me")
        assertTrue(tom.render(s).pcm.contentEquals(tom.render(s).pcm))
    }

    @Test fun catalogHasThirteenStylesAndStations() {
        val c = tom.catalog()
        assertEquals(13, c.styles.size)
        assertTrue(c.stations.any { it.id == "mix" })
        assertTrue(c.stations.size >= 13)
    }

    @Test fun editingTheDialsChangesTheSongButNotTheSeed() {
        val (base, r) = tom.melody("dial-test")
        val faster = tom.melody(r.copy(bpm = r.bpm + 20))
        assertNotEquals(base.link, faster.link)
        assertTrue(faster.link.startsWith("#dial-test"))
    }

    @Test fun anInvalidChordProgressionIsAnInlineErrorNotACrash() {
        val (_, r) = tom.melody("chords")
        try { tom.render(tom.melody(r.copy(progression = "banana-split"))) } catch (e: com.blainemiller.tom.engine.TomException) { assertTrue(e.message!!.isNotBlank()) }
    }
}
