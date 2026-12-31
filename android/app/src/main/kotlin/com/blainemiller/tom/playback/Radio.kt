package com.blainemiller.tom.playback

import com.blainemiller.tom.data.HistoryItem
import com.blainemiller.tom.data.RadioHistory
import com.blainemiller.tom.engine.RenderedSong
import com.blainemiller.tom.engine.SharedItem
import com.blainemiller.tom.engine.StationInfo
import com.blainemiller.tom.engine.Tom
import com.blainemiller.tom.engine.TomSong
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap

/**
 * Endless radio: every song is written as you listen. The next song is prepared while the current one plays and
 * handed to the player to start with no gap ([peekNext] and [advanced]). Mirrors Radio.swift.
 */
class Radio(
    private val tom: Tom,
    private val player: PcmPlayer,
    private val history: RadioHistory,
    private val scope: CoroutineScope,
    private val worker: CoroutineDispatcher = Dispatchers.Default,
    private val newSeed: () -> String = { UUID.randomUUID().toString() },
) {
    private val _station = MutableStateFlow<StationInfo?>(null)
    private val _now = MutableStateFlow<RenderedSong?>(null)
    private val _error = MutableStateFlow<String?>(null)
    private val _preparing = MutableStateFlow(false)
    private val _canGoBack = MutableStateFlow(false)

    val station: StateFlow<StationInfo?> get() = _station
    val now: StateFlow<RenderedSong?> get() = _now
    val error: StateFlow<String?> get() = _error
    val isPreparing: StateFlow<Boolean> get() = _preparing
    val canGoBack: StateFlow<Boolean> get() = _canGoBack
    val heard: StateFlow<List<HistoryItem>> get() = history.items

    @Volatile private var seed = newSeed()
    @Volatile private var index = 0
    private val upcoming = ConcurrentHashMap<Int, RenderedSong>()
    /** Songs already played this session, by index, so Back replays the very same song. */
    private val played = ConcurrentHashMap<Int, RenderedSong>()
    private var work: Job? = null
    /** Set by the app: shown under the title in the notification and the mini player. */
    @Volatile var onTrack: ((RenderedSong, StationInfo?) -> Unit)? = null

    /** Switch station and start playing. A fresh seed gives different songs each time you tune in. */
    fun tune(s: StationInfo) {
        _station.value = s
        seed = newSeed()
        index = 0
        upcoming.clear()
        played.clear()
        play(0, quickStart = quickStart(0))
    }

    fun next() { if (_station.value == null) return; play(index + 1, quickStart = quickStart(index + 1)) }

    fun previous() { if (_station.value == null || index <= 0) return; play(index - 1, quickStart = quickStart(index - 1)) }

    companion object {
        /** Only a station's first song is the quick, short one; every other index (going back included) is a full song. */
        fun quickStart(index: Int): Boolean = index == 0
    }

    /** The song already prepared to follow the current one, for a gapless hand-off. Thread-safe and quick. */
    fun peekNext(): RenderedSong? = upcoming[index + 1]

    /** The player crossed into [song] by itself (it was [peekNext]). Called on the app's main scope. */
    fun advanced(song: RenderedSong) {
        val st = _station.value ?: return
        if (upcoming[index + 1] !== song) return
        index += 1
        upcoming.remove(index)
        // Keep a little behind us: the song before this one is rarely wanted, but "previous" regenerates it anyway.
        _now.value = song
        played[index] = song
        _canGoBack.value = index > 0
        history.remember(song.song, st.name)
        onTrack?.invoke(song, st)
        prepare(index + 1, st, seed)
    }

    /** Play a song from history again, outside the station's flow. */
    fun replay(link: String) {
        work?.cancel()
        player.beginLoading()
        _error.value = null
        _preparing.value = false      // the station's own song, if one was being written, was just cancelled
        work = scope.launch {
            try {
                val r = withContext(worker) {
                    val song: TomSong = when (val item = tom.decode(link)) {
                        is SharedItem.Song -> item.song
                        is SharedItem.Melody -> item.song
                        else -> null
                    } ?: return@withContext null
                    tom.render(song)
                } ?: return@launch
                _now.value = r
                onTrack?.invoke(r, _station.value)
                player.load(r)
            } catch (e: CancellationException) { throw e } catch (e: Exception) { fail(e) }
        }
    }

    private fun play(n: Int, quickStart: Boolean) {
        work?.cancel()
        _error.value = null
        val st = _station.value ?: return
        val sd = seed
        player.beginLoading()
        _preparing.value = true
        index = n
        _canGoBack.value = n > 0
        work = scope.launch {
            try {
                val ready = played[n] ?: upcoming.remove(n)
                val r = ready ?: withContext(worker) { render(st.id, sd, n, quickStart) }
                _now.value = r
                played[n] = r
                played.keys.filter { it < n - 10 }.forEach { played.remove(it) }
                _preparing.value = false
                onTrack?.invoke(r, st)
                player.load(r)
                history.remember(r.song, st.name)
                prepare(n + 1, st, sd)
            } catch (e: CancellationException) { throw e } catch (e: Exception) { fail(e) }
        }
    }

    private fun prepare(n: Int, st: StationInfo, sd: String) {
        if (upcoming.containsKey(n)) return
        scope.launch {
            val r = try { withContext(worker) { render(st.id, sd, n, false) } } catch (e: CancellationException) { throw e } catch (_: Exception) { null }
            if (r != null && _station.value?.id == st.id && seed == sd && n > index - 1) upcoming[n] = r
        }
    }

    private fun fail(e: Exception) { _preparing.value = false; _error.value = e.message ?: "Radio could not write a song." }

    private fun render(station: String, seed: String, n: Int, quick: Boolean): RenderedSong = tom.render(tom.radioTrack(station, seed, n, quick))
}
