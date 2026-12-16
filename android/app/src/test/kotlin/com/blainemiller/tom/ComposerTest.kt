package com.blainemiller.tom

import com.blainemiller.tom.engine.Blueprint
import com.blainemiller.tom.engine.JniBackend
import com.blainemiller.tom.engine.Tom
import com.blainemiller.tom.playback.PcmPlayer
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.JsonPrimitive
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test

private fun bp(): Blueprint = Tom(FakeBackend()).let { Blueprint.parse(it.song("x").json)!! }

/** The blueprint edits, with no engine. */
class BlueprintTest {
    @Test fun readsAndEditsBlockFields() {
        val b = bp()
        assertEquals(listOf("b0", "b1", "b2"), b.blocks.map { it.id })
        val e = b.update("b1") { it.withBars(16).withLayer("pad", true).withLayerText("drums", "full").withMelody("density", JsonPrimitive(0.9)).withLocked(true) }
        val v = e.blocks[1]
        assertEquals(16, v.bars); assertTrue(v.layer("pad")); assertTrue(v.layer("bass")); assertEquals("full", v.layerText("drums"))
        assertEquals(0.9, v.melodyNum("density", 0.0), 0.0); assertTrue(v.locked)
        assertEquals(8, b.blocks[1].bars)                                    // the original is untouched
    }

    @Test fun aFilterOfNoneIsRemovedAndProgressionsClear() {
        val b = bp().update("b0") { it.withLayerText("filter", "rise").withProgression("1-4-5-1") }
        assertEquals("rise", b.blocks[0].layerText("filter")); assertEquals("1-4-5-1", b.blocks[0].progression)
        val c = b.update("b0") { it.withLayerText("filter", "none").withProgression("") }
        assertEquals("", c.blocks[0].layerText("filter")); assertEquals("", c.blocks[0].progression)
        assertFalse(c.blocks[0].raw["layers"].toString().contains("filter"))
        assertFalse(c.blocks[0].raw.containsKey("progression"))
    }

    @Test fun blocksMoveButNeverPastTheEndingHit() {
        val b = bp()
        assertEquals(listOf("b1", "b0", "b2"), b.move("b0", 1).blocks.map { it.id })
        assertEquals(listOf("b0", "b1", "b2"), b.move("b1", 1).blocks.map { it.id })    // next to the hit: stays
        assertEquals(listOf("b0", "b1", "b2"), b.move("b2", -1).blocks.map { it.id })   // the hit itself never moves
        assertEquals(listOf("b0", "b1", "b2"), b.move("b0", -1).blocks.map { it.id })
    }

    @Test fun insertGoesAfterTheSelectionOrBeforeTheHit() {
        val nb = Tom(FakeBackend()).makeBlock("chorus")
        assertEquals(listOf("b0", "b1", "new-chorus", "b2"), bp().insert(nb).blocks.map { it.id })
        assertEquals(listOf("b0", "new-chorus", "b1", "b2"), bp().insert(nb, after = "b0").blocks.map { it.id })
        assertEquals(listOf("b0", "b1", "new-chorus", "b2"), bp().insert(nb, after = "b2").blocks.map { it.id })   // never after the hit
    }

    @Test fun duplicateUnlocksTheCopyAndSkipsTheHit() {
        val b = bp().update("b1") { it.withLocked(true) }.duplicate("b1", stamp = 12345)
        assertEquals(4, b.blocks.size)
        assertEquals("b1c" + java.lang.Long.toString(12345, 36), b.blocks[2].id)
        assertFalse(b.blocks[2].locked); assertTrue(b.blocks[1].locked)
        assertEquals(bp().blocks.size, bp().duplicate("b2").blocks.size)
    }

    @Test fun removeAndSolo() {
        assertEquals(listOf("b0", "b2"), bp().remove("b1").blocks.map { it.id })
        assertEquals(listOf("b1"), bp().solo("b1").blocks.map { it.id })
        assertEquals("T", bp().withTitle("T").title); assertEquals(90, bp().withBpm(90).bpm); assertEquals("jazz", bp().withStyle("jazz").style)
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class ComposerModelTest {
    private val fake = FakeBackend()
    private val players = mutableListOf<PcmPlayer>()
    @After fun close() { players.forEach { it.release() } }

    private fun TestScope.model(dir: java.io.File = tempDir()): AppModel {
        val player = PcmPlayer { FakeSink(speed = 1.0) }.also { players += it }
        return AppModel(Tom(fake), player, dir, tempDir(), this, StandardTestDispatcher(testScheduler))
    }

    @Test fun buildingASongOpensItInTheComposerAndPlaysIt() = runTest {
        val m = model(); advanceUntilIdle()
        assertNull(m.blueprint)
        m.composeNew("jazz", "short"); advanceUntilIdle()
        assertNotNull(m.blueprint); assertNotNull(m.composed)
        assertEquals(listOf(0.0, 6.0, 12.0), m.starts)
        assertEquals(AppTab.Composer, m.source); assertTrue(m.player.state.value.isPlaying)
        assertEquals("Composer", m.subtitle)
        assertTrue(fake.calls.any { it.endsWith(":short:jazz") })
    }

    @Test fun editsRenderOnceAfterTheyEndAndAreRemembered() = runTest {
        val dir = tempDir()
        val m = model(dir); advanceUntilIdle()
        m.composeNew(); advanceUntilIdle()
        val renders = fake.calls.count { it == "render" }
        m.change { it.withBpm(90) }; m.change { it.withBpm(91) }; m.change { it.withTitle("Mine") }
        advanceUntilIdle()
        assertEquals(renders + 1, fake.calls.count { it == "render" })
        assertEquals(91, m.blueprint!!.bpm)
        val again = model(dir); advanceUntilIdle()
        assertEquals("Mine", again.blueprint?.title)            // the song comes back after a restart
        assertNotNull(again.composed)
        assertFalse(again.player.state.value.isPlaying)
    }

    @Test fun everyEditMarksTheSongEditedSoItsLinkKeepsTheChanges() = runTest {
        val m = model(); advanceUntilIdle()
        m.composeNew(); advanceUntilIdle()
        assertNull(m.blueprint!!.root["edited"])
        m.change { it.withBpm(80) }
        assertEquals("true", m.blueprint!!.root["edited"].toString())
    }

    @Test fun surpriseKeepsTheLockAndTheBlockPosition() = runTest {
        val m = model(); advanceUntilIdle()
        m.composeNew(); advanceUntilIdle()
        m.changeBlock("b1") { it.withLocked(true) }
        m.surprise("b1"); advanceUntilIdle()
        val b = m.blueprint!!.blocks[1]
        assertEquals("b1", b.id); assertEquals(4, b.bars); assertTrue(b.locked)
    }

    @Test fun finishMyOwnSongReplacesTheBlueprint() = runTest {
        val m = model(); advanceUntilIdle()
        m.composeNew(); advanceUntilIdle()
        m.finishArrangement(reroll = false); advanceUntilIdle()
        assertEquals("Filled", m.blueprint?.title)
        assertEquals(2, m.blueprint?.blocks?.size)
    }

    @Test fun addingABlockWithNothingOpenStartsASongAndSelectsTheBlock() = runTest {
        val m = model(); advanceUntilIdle()
        m.addBlock("chorus"); advanceUntilIdle()
        assertEquals("new-chorus", m.selectedBlock)
        assertTrue(m.blueprint!!.blocks.any { it.id == "new-chorus" })
        assertEquals(listOf("intro", "verse", "hit"), m.blockTypes.map { it.id })
    }

    @Test fun playingOneBlockDoesNotGetReplacedByTheNextEdit() = runTest {
        val m = model(); advanceUntilIdle()
        m.composeNew(); advanceUntilIdle()
        m.playBlock("b1"); advanceUntilIdle()
        val soloSong = m.player.state.value.song
        m.change { it.withBpm(95) }; advanceUntilIdle()
        assertTrue("the solo block keeps playing", m.player.state.value.song === soloSong)
        m.playComposer(); advanceUntilIdle()
        assertTrue(m.player.state.value.song !== soloSong)
    }

    @Test fun clearForgetsTheSongAndStopsIt() = runTest {
        val dir = tempDir()
        val m = model(dir); advanceUntilIdle()
        m.composeNew(); advanceUntilIdle()
        m.clearComposer(); advanceUntilIdle()
        assertNull(m.blueprint); assertNull(m.composed); assertNull(m.player.state.value.song)
        assertNull(model(dir).also { advanceUntilIdle() }.blueprint)
    }

    @Test fun anEngineErrorIsShownInlineAndTheSongIsKept() = runTest {
        val m = model(); advanceUntilIdle()
        m.composeNew(); advanceUntilIdle()
        fake.failRender = "Block b1 has no layers"
        m.changeBlock("b1") { it.withLayer("bass", false) }; advanceUntilIdle()
        assertEquals("Block b1 has no layers", m.composerError)
        assertNotNull(m.blueprint)
    }

    @Test fun anyStoredSongOpensInTheComposer() = runTest {
        val m = model(); advanceUntilIdle()
        fake.decodeResult = """{"kind":"song","song":{"title":"S","style":"pop","key":"C","mode":"major","bpm":100,"blocks":[{"id":"b0","type":"verse","bars":8}]},"link":"#song:abc","title":"S"}"""
        m.open("#song:abc", edit = true); advanceUntilIdle()
        assertEquals(AppTab.Composer, m.tab); assertEquals(1, m.blueprint?.blocks?.size)
    }
}

/** The real engine: blocks, Surprise me, Finish my song and the timeline. */
class ComposerEngineTest {
    private lateinit var tom: Tom
    @org.junit.Before fun load() { assumeTrue("host JNI library not built", System.getProperty("tom.jni") != null); tom = Tom(JniBackend()) }

    private fun built() = Blueprint.parse(tom.song("composer test", length = "short", style = "pop").json)!!

    @Test fun aBuiltSongIsEditableAndTheTimelineMatchesItsBlocks() {
        val b = built()
        assertTrue(b.blocks.size >= 3); assertEquals("hit", b.blocks.last().kind)
        val tl = tom.timeline(b)
        assertEquals(b.blocks.size, tl.starts.size)
        assertTrue(tl.seconds > 10); assertEquals(0.0, tl.starts.first(), 0.0)
        assertTrue(tl.starts.zipWithNext().all { it.first < it.second })
        assertEquals(tl.seconds, tom.render(b).seconds, 0.5)
    }

    @Test fun editingABlockChangesTheLinkAndTheSound() {
        val b = built()
        val id = b.blocks.first { it.kind != "hit" }.id
        val longer = b.update(id) { it.withBars(it.bars + 4) }.markEdited()
        assertNotEquals(tom.song(b).link, tom.song(longer).link)
        assertTrue(tom.timeline(longer).seconds > tom.timeline(b).seconds)
        assertTrue(tom.song(longer).link.startsWith("#song="))        // an edited song is shared as a full blueprint
    }

    @Test fun aTitleTypedInTheComposerReachesTheSong() {
        val b = built()
        val named = b.withTitle("My Sunday Song")
        assertEquals("My Sunday Song", tom.song(named).title)      // what Songs, history and exported file names show
        assertNotEquals("My Sunday Song", tom.song(b).title)
        assertEquals(tom.song(b).link, tom.song(named).link)       // a title is only a label: the link and notes stay
        assertEquals("My Sunday Song", tom.render(named).song.title)
    }

    @Test fun surpriseMeKeepsTheBlockIdentity() {
        val b = built(); val blk = b.blocks.first { it.kind == "verse" || it.kind == "chorus" }
        val n = tom.autoBlock(b, blk, seed = "s1")
        assertEquals(blk.id, n.id); assertEquals(blk.kind, n.kind)
        assertEquals(n.raw, tom.autoBlock(b, blk, seed = "s1").raw)     // same seed, same surprise
    }

    @Test fun makeBlockKnowsEveryTypeAndRejectsUnknownOnes() {
        val types = tom.blockTypes()
        assertTrue(types.map { it.id }.containsAll(listOf("intro", "verse", "chorus", "hit")))
        for (t in types) assertEquals(t.id, BlockOf(tom.makeBlock(t.id)).kind)
        try { tom.makeBlock("zydeco"); throw AssertionError("expected an error") } catch (e: com.blainemiller.tom.engine.TomException) { assertTrue(e.message!!.contains("zydeco")) }
    }

    @Test fun finishMySongFillsAShortArrangement() {
        val b = built()
        val short = b.withBlocks(b.blocks.filter { it.kind == "intro" || it.kind == "hit" }.take(1))
        val done = tom.autoFill(short, reroll = false, length = "short", seed = "fill")
        assertTrue(done.blocks.size > short.blocks.size)
        assertNotNull(tom.render(done))
        val rerolled = tom.autoFill(b.update(b.blocks[0].id) { it.withLocked(true) }, reroll = true, seed = "again")
        assertEquals(b.blocks[0].raw["layers"], rerolled.blocks[0].raw["layers"])      // locked blocks survive a re-roll
    }

    @Test fun aSoloBlockRenders() {
        val b = built()
        val id = b.blocks.first { it.kind != "hit" }.id
        assertTrue(tom.render(b.solo(id)).seconds < tom.render(b).seconds)
    }

    private fun BlockOf(o: kotlinx.serialization.json.JsonObject) = com.blainemiller.tom.engine.BlockInfo(o)
}
