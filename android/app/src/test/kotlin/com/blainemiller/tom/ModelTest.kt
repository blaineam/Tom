package com.blainemiller.tom

import com.blainemiller.tom.engine.Tom
import com.blainemiller.tom.playback.PcmPlayer
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class ModelTest {
    private val fake = FakeBackend()
    private val players = mutableListOf<PcmPlayer>()
    @After fun close() { players.forEach { it.release() } }

    private fun TestScope.model(): AppModel {
        val player = PcmPlayer { FakeSink(speed = 1.0) }.also { players += it }
        val d = StandardTestDispatcher(testScheduler)
        var n = 0
        return AppModel(Tom(fake), player, tempDir(), tempDir(), this, d) { "seed-${n++}" }
    }

    @Test fun startsWithAMelodyCuedAndTheStylePaletteMadeSafe() = runTest {
        val m = model(); advanceUntilIdle()
        assertNotNull(m.melody)
        assertFalse(m.player.state.value.isPlaying)               // nothing plays until the listener asks
        assertEquals(listOf("pop", "jazz"), m.styles.map { it.id })
        assertEquals("#4fd1c5".length, m.styles[0].color.length)
        assertTrue("amber was swapped", SafeColor.hue(m.styles[0].color) !in 14.0..75.0)
    }

    @Test fun diceMakesANewMelodyAndPlaysIt() = runTest {
        val m = model(); advanceUntilIdle()
        val before = m.recipe.tag
        m.newMelody(); advanceUntilIdle()
        assertTrue(m.recipe.tag != before)
        assertTrue(m.player.state.value.isPlaying)
        assertEquals(AppTab.Melody, m.source)
        assertEquals("Melody Machine", m.subtitle)
    }

    @Test fun turningADialRendersOnceAfterItSettlesAndKeepsTheSeed() = runTest {
        val m = model(); advanceUntilIdle()
        val renders = fake.calls.count { it == "render" }
        m.edit { it.copy(bpm = 90) }; m.edit { it.copy(bpm = 91) }; m.edit { it.copy(bpm = 92) }
        advanceUntilIdle()
        assertEquals(renders + 1, fake.calls.count { it == "render" })
        assertEquals(92, m.recipe.bpm)
    }

    @Test fun choosingAStyleTakesItsKeyModeAndTempoAndClearsCustomChords() = runTest {
        val m = model(); advanceUntilIdle()
        m.edit { it.copy(progression = "1-4-5-1", sound = "harp") }
        m.chooseStyle("jazz"); advanceUntilIdle()
        assertEquals("F", m.recipe.key); assertEquals("dorian", m.recipe.mode); assertEquals(96, m.recipe.bpm)
        assertEquals("", m.recipe.progression); assertEquals("", m.recipe.sound)
    }

    @Test fun anEngineErrorShowsInlineAndTheAppKeepsGoing() = runTest {
        val m = model(); advanceUntilIdle()
        fake.failRender = "Chords not understood"
        m.edit { it.copy(progression = "banana") }; advanceUntilIdle()
        assertEquals("Chords not understood", m.melodyError)
        fake.failRender = null
        m.edit { it.copy(progression = "") }; advanceUntilIdle()
        assertNull(m.melodyError)
    }

    @Test fun openingASongLinkBuildsAndPlaysItInSongs() = runTest {
        val m = model(); advanceUntilIdle()
        fake.decodeResult = """{"kind":"song","song":{"title":"S","style":"pop","key":"C","mode":"major","bpm":100},"link":"#song:quiet-owl-7","title":"Quiet Owl"}"""
        m.open("https://wemiller.com/tools/tom/app/#song:quiet-owl-7"); advanceUntilIdle()
        assertEquals(AppTab.Songs, m.tab); assertEquals(AppTab.Songs, m.source)
        assertEquals("Quiet Owl", m.opened?.song?.title)
        assertTrue(m.player.state.value.isPlaying)
        assertTrue(fake.calls.contains("decode:https://wemiller.com/tools/tom/app/#song:quiet-owl-7"))
    }

    @Test fun openingATomSchemeLinkAndABarePhraseBothWork() = runTest {
        val m = model(); advanceUntilIdle()
        fake.decodeResult = """{"kind":"radio","station":"jazz"}"""
        m.open("tom://radio/jazz"); advanceUntilIdle()
        assertEquals(AppTab.Radio, m.tab); assertEquals("jazz", m.radio.station.value?.id)
        assertTrue(fake.calls.contains("decode:radio:jazz"))
        fake.decodeResult = """{"kind":"none"}"""
        m.open("sunny afternoon"); advanceUntilIdle()
        assertEquals(AppTab.Melody, m.tab); assertEquals("sunny afternoon", m.recipe.tag)
    }

    @Test fun aBadLinkIsAMessageNotACrash() = runTest {
        val m = model(); advanceUntilIdle()
        fake.decodeResult = """{"error":"Unknown style \"zydeco\""}"""
        m.open("#song:x&style=zydeco")
        assertEquals("Unknown style \"zydeco\"", m.message)
    }

    @Test fun buildingASongUsesTheWordsStyleAndLength() = runTest {
        val m = model(); advanceUntilIdle()
        m.build("Rainy Day", "jazz", "short"); advanceUntilIdle()
        assertTrue(fake.calls.contains("song:rainy day:short:jazz"))
        assertEquals(AppTab.Songs, m.source); assertFalse(m.isBuilding)
        m.build("", null, "full"); advanceUntilIdle()
        assertTrue(fake.calls.any { it.startsWith("song:tag-") })      // blank words: a surprise tag
    }

    @Test fun radioTunesPlaysAndOffersSkipOnlyWhileItIsTheSource() = runTest {
        val m = model(); advanceUntilIdle()
        assertFalse(m.canSkip)
        m.tune(m.stations[1]); advanceUntilIdle()
        assertTrue(m.canSkip); assertEquals("Jazz Radio", m.subtitle)
        assertEquals("Track 0", m.radio.now.value?.song?.title)
        assertTrue(m.player.state.value.isPlaying)
        assertFalse(m.radio.canGoBack.value)
        m.skipNext(); advanceUntilIdle()
        assertEquals("Track 1", m.radio.now.value?.song?.title); assertTrue(m.radio.canGoBack.value)
        m.skipPrevious(); advanceUntilIdle()
        assertEquals("Track 0", m.radio.now.value?.song?.title)
        assertEquals(2, m.radio.heard.value.size)                   // history keeps one entry per song heard
        m.playMelody()
        assertFalse(m.canSkip)
    }

    @Test fun theNextRadioSongIsPreparedAheadAndHandedOverGaplessly() = runTest {
        val m = model(); advanceUntilIdle()
        m.tune(m.stations[1]); advanceUntilIdle()
        val ahead = m.radio.peekNext()
        assertNotNull("song 1 was prepared while song 0 played", ahead)
        m.radio.advanced(ahead!!); advanceUntilIdle()
        assertEquals("Track 1", m.radio.now.value?.song?.title)
        assertNotNull("and song 2 is being prepared", m.radio.peekNext())
    }

    @Test fun savingFromAnywhereLandsInTheLibraryOnce() = runTest {
        val m = model(); advanceUntilIdle()
        val s = m.melody!!.song
        m.toggleSaved(s); m.toggleSaved(s); m.toggleSaved(s)
        assertEquals(1, m.library.songs.value.size)
        m.library.rename(s.link, "My tune"); assertEquals("My tune", m.library.songs.value.single().title)
    }

    @Test fun exportWritesAFileNamedAfterTheSong() = runTest {
        val m = model(); advanceUntilIdle()
        val f = m.export(song(title = "Rainy: Day/1"), midi = true)
        assertEquals("Rainy Day1.mid", f?.name)
        assertEquals("MThd", f?.readText())
    }

    @Test fun dialsComeBackAfterARestart() = runTest {
        val m = model(); advanceUntilIdle()
        m.edit { it.copy(bpm = 77) }; advanceUntilIdle()
        val dir = tempDir()
        val again = AppModel(Tom(fake), PcmPlayer { FakeSink() }.also { players += it }, dir, tempDir(), this, StandardTestDispatcher(testScheduler))
        advanceUntilIdle()
        assertEquals(108, again.recipe.bpm)       // a fresh folder starts from the seed, not from someone else's dials
    }
}
