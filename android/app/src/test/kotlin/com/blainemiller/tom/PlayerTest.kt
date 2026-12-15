package com.blainemiller.tom

import com.blainemiller.tom.engine.RenderedSong
import com.blainemiller.tom.playback.PcmPlayer
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

class PlayerTest {
    private var sink = FakeSink()
    private val players = mutableListOf<PcmPlayer>()
    private fun newPlayer(s: FakeSink = sink): PcmPlayer { sink = s; return PcmPlayer { s }.also { players += it } }
    @After fun close() { players.forEach { it.release() } }

    private fun waitFor(ms: Long = 5000, cond: () -> Boolean): Boolean {
        val end = System.currentTimeMillis() + ms
        while (System.currentTimeMillis() < end) { if (cond()) return true; Thread.sleep(5) }
        return cond()
    }

    @Test fun loadCuesWithoutPlayingAndPlayStartsFromTheTop() {
        val p = newPlayer()
        val a = rendered(1.0)
        p.load(a, autoplay = false)
        assertFalse(p.state.value.isPlaying); assertSame(a, p.state.value.song)
        assertEquals(0.0, p.positionSeconds(), 0.0)
        p.play()
        assertTrue(p.state.value.isPlaying)
    }

    @Test fun aSongPlaysToTheEndThenFiresOnFinishAndIsCuedAgain() {
        val p = newPlayer(FakeSink(speed = 60.0))
        val done = CountDownLatch(1)
        p.onFinish = { done.countDown() }
        p.load(rendered(0.5))
        assertTrue(done.await(5, TimeUnit.SECONDS))
        assertTrue(waitFor { !p.state.value.isPlaying })
        assertEquals(0.0, p.positionSeconds(), 0.0)      // cued at the start, ready to play again
        p.play()
        assertTrue(p.state.value.isPlaying)
    }

    @Test fun theNextSongStartsInTheSameStreamWithNoGap() {
        val p = newPlayer(FakeSink(speed = 60.0))
        val a = rendered(0.5, "#a"); val b = rendered(0.5, "#b")
        val advanced = CopyOnWriteArrayList<RenderedSong>()
        val done = CountDownLatch(1)
        var given = false
        p.nextProvider = { if (!given) { given = true; b } else null }
        p.onAdvance = { advanced += it }
        p.onFinish = { done.countDown() }
        p.load(a)
        assertTrue(done.await(5, TimeUnit.SECONDS))
        assertEquals(listOf("#b"), advanced.map { it.song.link })
        assertSame(b, p.state.value.song)
        // One continuous stream: the sink was never flushed or re-created between the two songs.
        assertFalse(sink.released)
    }

    @Test fun theMelodyLoopsForever() {
        val p = newPlayer(FakeSink(speed = 80.0))
        val a = rendered(0.3, "#loop")
        var asked = 0
        p.nextProvider = { asked++; a }
        p.load(a)
        assertTrue(waitFor { asked >= 3 })
        assertTrue(p.state.value.isPlaying)
        assertSame(a, p.state.value.song)
    }

    @Test fun pauseFreezesThePositionAndPlayResumesFromThere() {
        val p = newPlayer(FakeSink(speed = 1.0))
        p.load(rendered(10.0))
        assertTrue(waitFor { p.positionSeconds() > 0.1 })
        p.pause()
        val t = p.positionSeconds()
        Thread.sleep(150)
        assertEquals(t, p.positionSeconds(), 0.0)
        assertFalse(p.state.value.isPlaying)
        p.play()
        assertTrue(waitFor { p.positionSeconds() > t + 0.05 })
    }

    @Test fun seekMovesThePositionEvenWhenThePlayerCountsFromZeroAfterAFlush() {
        for (reset in listOf(false, true)) {
            val p = newPlayer(FakeSink(speed = 1.0, resetOnFlush = reset))
            p.load(rendered(20.0))
            assertTrue(waitFor { p.positionSeconds() > 0.05 })
            p.seek(12.0)
            val t = p.positionSeconds()
            assertTrue("reset=$reset position $t", t in 12.0..12.5)
            p.pause(); p.seek(3.0)
            assertEquals(3.0, p.positionSeconds(), 0.01)
        }
    }

    @Test fun replaceKeepsThePlaceInTheSongAndTheStateOfPlaying() {
        val p = newPlayer(FakeSink(speed = 1.0))
        p.load(rendered(20.0, "#one"), autoplay = false)
        p.seek(8.0)
        val two = rendered(20.0, "#two")
        p.replace(two)
        assertSame(two, p.state.value.song)
        assertEquals(8.0, p.positionSeconds(), 0.05)
        assertFalse(p.state.value.isPlaying)
    }

    @Test fun stopReleasesTheSpeakerAndForgetsTheSong() {
        val p = newPlayer()
        p.load(rendered(5.0))
        p.stop()
        assertNull(p.state.value.song); assertFalse(p.state.value.isPlaying)
        assertTrue(sink.released)
        // and it can start again afterwards
        p.load(rendered(5.0)); assertTrue(p.state.value.isPlaying)
    }

    @Test fun volumeReachesTheSpeaker() {
        val p = newPlayer()
        p.load(rendered(5.0)); p.volume = 0.3f
        assertEquals(0.3f, sink.lastVolume, 0.0f)
    }

    @Test fun toggleAndBeginLoadingPublishState() {
        val p = newPlayer()
        p.beginLoading(); assertTrue(p.state.value.isLoading)
        p.load(rendered(5.0)); assertFalse(p.state.value.isLoading)
        p.toggle(); assertFalse(p.state.value.isPlaying)
        p.toggle(); assertTrue(p.state.value.isPlaying)
    }
}
