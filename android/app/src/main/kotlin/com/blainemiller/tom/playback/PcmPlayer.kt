package com.blainemiller.tom.playback

import com.blainemiller.tom.engine.RenderedSong
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import java.util.concurrent.TimeUnit
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

/** Where the player's audio goes. [AudioTrackSink] on a phone; tests pass a fake that "plays" at a chosen speed. */
interface PcmSink {
    fun play()
    fun pause()
    /** Discards what is queued. Only valid while paused. */
    fun flush()
    /** Non-blocking: queues as much as fits and returns how many shorts it took (interleaved stereo, so a multiple of 2). */
    fun write(pcm: ShortArray, offset: Int, length: Int): Int
    /** Frames the speaker has played since the sink was made (not reset by [flush] necessarily; the player copes). */
    fun playedFrames(): Long
    fun release()
    /** 0..1, for ducking under a navigation prompt. */
    fun setVolume(volume: Float) {}
}

data class PlayerState(
    /** The song being heard right now (changes at the instant a gapless hand-off crosses over). */
    val song: RenderedSong? = null,
    val isPlaying: Boolean = false,
    val isLoading: Boolean = false,
    /** Bumped on every transport event so observers (the media session) refresh even when nothing else changed. */
    val tick: Int = 0,
)

/**
 * Plays rendered songs through a [PcmSink] (AudioTrack streaming, AAudio underneath, on a phone).
 *
 * One writer thread feeds the sink without blocking it. When a song has been fully written the player asks
 * [nextProvider] for what follows and keeps writing into the same stream, so Radio's next song and the Melody
 * Machine's loop start with no gap. Position is the sink's played-frame count mapped through a short list of
 * segments (which song each stretch of the stream belongs to).
 */
class PcmPlayer(private val sinkFactory: () -> PcmSink) {
    private class Segment(val song: RenderedSong, val startTotal: Long, val offset: Int)

    private val lock = ReentrantLock()
    private val wake = lock.newCondition()
    private var sink: PcmSink? = null
    private var thread: Thread? = null
    private var closed = false

    private val segments = ArrayList<Segment>()
    private var writeSong: RenderedSong? = null
    private var writePos = 0
    private var writtenTotal = 0L
    private var headBase = 0L
    private var generation = 0
    private var playing = false
    private var current: RenderedSong? = null
    private var pausedFrame = 0
    private var finishedFired = false

    /** 0..1; lowered while another app talks over the music. */
    @Volatile var volume = 1f
        set(v) { field = v; lock.withLock { sink?.setVolume(v) } }

    private val _state = MutableStateFlow(PlayerState())
    val state: StateFlow<PlayerState> get() = _state

    /** Called (on the writer thread) when a song plays to its end with nothing queued behind it. */
    @Volatile var onFinish: (() -> Unit)? = null
    /** Called (on the writer thread) when playback crosses into the next song of a gapless hand-off. */
    @Volatile var onAdvance: ((RenderedSong) -> Unit)? = null
    /** Asked when the current song has been completely written: what plays next, or null. Must be quick and thread-safe. */
    @Volatile var nextProvider: (() -> RenderedSong?)? = null

    // ── transport ──────────────────────────────────────────────────────────────────────────────────────

    fun beginLoading() = publish { it.copy(isLoading = true) }

    /** Replace what is playing. `autoplay` false leaves it cued at the start. */
    fun load(song: RenderedSong, autoplay: Boolean = true) = lock.withLock {
        restart(song, 0)
        publish { it.copy(isLoading = false) }
        if (autoplay) playLocked()
    }

    /** Swap in a re-rendered version of the same song (the listener turned a dial) at the same spot. */
    fun replace(song: RenderedSong) = lock.withLock {
        val t = minOf(positionFramesLocked(), maxOf(0, song.frames - SR / 10))
        val was = playing
        restart(song, t)
        if (was) playLocked()
    }

    fun play() = lock.withLock { playLocked() }

    fun pause() = lock.withLock { pauseLocked() }

    fun toggle() = lock.withLock { if (playing) pauseLocked() else playLocked() }

    fun stop() = lock.withLock {
        generation++
        playing = false
        sink?.let { it.pause(); it.flush(); it.release() }
        sink = null
        segments.clear(); writeSong = null; current = null; pausedFrame = 0; writePos = 0; writtenTotal = 0
        _state.value = PlayerState(tick = _state.value.tick + 1)
    }

    fun seek(seconds: Double) = lock.withLock {
        val song = current ?: return@withLock
        val frame = (seconds * SR).toInt().coerceIn(0, maxOf(0, song.frames - 1))
        val was = playing
        restart(song, frame)
        if (was) playLocked()
    }

    /** Seconds into the current song. Cheap: the UI asks for it every frame. */
    fun positionSeconds(): Double = lock.withLock { positionFramesLocked().toDouble() / SR }
    val durationSeconds: Double get() = _state.value.song?.seconds ?: 0.0

    fun release() {
        lock.withLock {
            closed = true
            generation++
            sink?.let { it.pause(); it.flush(); it.release() }
            sink = null
            wake.signalAll()
        }
        thread?.join(500)
    }

    // ── internals (call with the lock held) ───────────────────────────────────────────────────────────

    private inline fun publish(change: (PlayerState) -> PlayerState) {
        val s = change(_state.value)
        _state.value = s.copy(tick = s.tick + 1)
    }

    private fun ensureSink(): PcmSink = sink ?: sinkFactory().also { sink = it; headBase = it.playedFrames(); it.setVolume(volume) }

    private fun ensureThread() {
        if (thread != null) return
        thread = Thread({ writerLoop() }, "tom-pcm-writer").also { it.isDaemon = true; it.priority = Thread.MAX_PRIORITY - 2; it.start() }
    }

    /** Cue [song] at [frame], dropping whatever was queued. The sink is paused afterwards; [playLocked] starts it. */
    private fun restart(song: RenderedSong, frame: Int) {
        generation++
        val s = ensureSink()
        s.pause()
        s.flush()
        headBase = s.playedFrames()
        writtenTotal = 0
        segments.clear()
        segments.add(Segment(song, 0, frame))
        writeSong = song
        writePos = frame
        current = song
        pausedFrame = frame
        finishedFired = false
        playing = false
        publish { it.copy(song = song, isPlaying = false) }
    }

    private fun playLocked() {
        val song = current ?: return
        if (playing) return
        if (pausedFrame >= song.frames - 1) restart(song, 0)
        ensureThread()
        sink?.play()
        playing = true
        finishedFired = false
        publish { it.copy(isPlaying = true, isLoading = false) }
        wake.signalAll()
    }

    private fun pauseLocked() {
        if (!playing) return
        pausedFrame = positionFramesLocked()
        sink?.pause()
        playing = false
        publish { it.copy(isPlaying = false) }
    }

    private fun positionFramesLocked(): Int {
        val s = sink ?: return pausedFrame
        val song = current ?: return 0
        if (!playing) return pausedFrame.coerceAtMost(song.frames)
        val head = (s.playedFrames() - headBase).coerceAtLeast(0)
        val seg = segmentAt(head) ?: return pausedFrame
        return (seg.offset + (head - seg.startTotal)).toInt().coerceIn(0, seg.song.frames)
    }

    private fun segmentAt(head: Long): Segment? {
        var found: Segment? = null
        for (seg in segments) if (seg.startTotal <= head) found = seg else break
        return found
    }

    // ── the writer thread ─────────────────────────────────────────────────────────────────────────────

    /** What one pass of the writer loop found out while holding the lock. */
    private class Pass(val advanced: RenderedSong?, val finished: Boolean, val song: RenderedSong?, val pos: Int, val gen: Int, val idle: Boolean)

    private fun pass(): Pass? = lock.withLock {
        while (!closed && !playing) wake.await()
        if (closed) return@withLock null
        val out = sink ?: return@withLock Pass(null, false, null, 0, generation, true)
        var advanced: RenderedSong? = null
        var finished = false
        // Crossed into the next song? Drop segments that are entirely behind the speaker.
        val head = (out.playedFrames() - headBase).coerceAtLeast(0)
        val seg = segmentAt(head)
        if (seg != null) {
            while (segments.size > 1 && segments[0] !== seg) segments.removeAt(0)
            if (seg.song !== current) { current = seg.song; advanced = seg.song; publish { it.copy(song = seg.song) } }
        }
        if (writeSong == null) {
            // Everything is written: the song is finished once the speaker has played its last frame.
            val last = segments.lastOrNull()
            if (last != null && head >= last.startTotal + (last.song.frames - last.offset) && !finishedFired) {
                val ended = last.song
                restart(ended, 0)       // cued at the start, paused
                finishedFired = true
                finished = true
            }
        }
        Pass(advanced, finished, writeSong, writePos, generation, writeSong == null)
    }

    private fun writerLoop() {
        while (true) {
            val p = pass() ?: return
            p.advanced?.let { onAdvance?.invoke(it) }
            if (p.finished) { onFinish?.invoke(); continue }
            val song = p.song
            if (song == null || p.idle) { sleep(15); continue }

            if (p.pos >= song.frames) {
                val next = nextProvider?.invoke()
                lock.withLock {
                    if (p.gen != generation) return@withLock
                    if (next != null) {
                        segments.add(Segment(next, writtenTotal, 0))
                        writeSong = next; writePos = 0
                    } else writeSong = null
                }
                continue
            }
            val n = minOf(CHUNK, song.frames - p.pos)
            val wrote = lock.withLock {
                if (p.gen != generation || !playing) -1 else sink?.write(song.pcm, p.pos * 2, n * 2) ?: -1
            }
            if (wrote < 0) continue
            if (wrote == 0) { sleep(8); continue }
            lock.withLock { if (p.gen == generation) { writePos += wrote / 2; writtenTotal += wrote / 2 } }
        }
    }

    private fun sleep(ms: Long) = try { TimeUnit.MILLISECONDS.sleep(ms) } catch (_: InterruptedException) { }

    companion object {
        const val SR = RenderedSong.SAMPLE_RATE
        private const val CHUNK = 4096
    }
}
