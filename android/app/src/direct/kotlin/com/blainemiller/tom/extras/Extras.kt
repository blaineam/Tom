package com.blainemiller.tom.extras

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.blainemiller.tom.AppModel
import com.blainemiller.tom.BuildConfig
import com.blainemiller.tom.engine.Blueprint
import com.blainemiller.tom.engine.TomException
import com.blainemiller.tom.engine.TomSong
import com.blainemiller.tom.plus.JniPlusEngine
import com.blainemiller.tom.plus.Licence
import com.blainemiller.tom.plus.PlusEngine
import com.blainemiller.tom.plus.StemMix
import com.blainemiller.tom.plus.StemMixer
import com.blainemiller.tom.plus.Stems
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

/** The five Tom Plus extras, the same ones as on Apple (`Plus.swift`). Everything else in Tom is free. */
enum class Extra(val title: String, val detail: String) {
    ExactLength("Fit to an exact length", "Make a song land on exactly 30 seconds, 60 seconds or another length in 5-second steps, for a video or a podcast."),
    Loop("Seamless loops", "Export a loop that repeats with no click or gap, for games and apps."),
    Stems("Stems", "Drums, bass, harmony and melody as separate, aligned audio files for your editor."),
    Mixer("Live mixer", "Turn the drums, bass, harmony and melody up, down, mute or solo them while the song plays."),
    Wav24("Studio-quality WAV", "24-bit audio files with room to mix."),
}

/**
 * Tom Plus in the direct edition. Null (so nothing about it is on any screen, nothing is unlocked and the licensing
 * service is never called) until the release switch in plus/release.json is on.
 */
fun createExtras(model: AppModel, dataDir: File, cacheDir: File, scope: CoroutineScope): Extras? {
    if (!BuildConfig.PLUS_ON_SALE) return null
    val licence = Licence(File(dataDir, "plus.json"), BuildConfig.LICENSING_URL, BuildConfig.LICENSING_KEYS.toList())
    return Extras(model, licence, { JniPlusEngine() }, cacheDir, scope)
}

class Extras(
    private val model: AppModel, val licence: Licence, engine: () -> PlusEngine, private val cacheDir: File,
    private val scope: CoroutineScope, private val worker: CoroutineDispatcher = Dispatchers.Default,
) {
    private val engine by lazy(engine)

    /** The Plus screen, and the extra that opened it. */
    var plusOpen by mutableStateOf(false)
        private set
    var highlight by mutableStateOf<Extra?>(null)
        private set
    /** The export being prepared, and what went wrong with the last one. */
    var working by mutableStateOf<Extra?>(null)
        private set
    var error by mutableStateOf<String?>(null)
        private set
    /** The length picked for "Fit to an exact length", in seconds. */
    var exactSeconds by mutableStateOf(60)

    var mix by mutableStateOf<StemMix?>(null)
        private set
    var openingMixer by mutableStateOf(false)
        private set
    private var mixer: StemMixer? = null
    private var opening: Job? = null
    private var mixing: Job? = null
    private var mixAgain = false

    init { model.onComposed = ::dropMixer }

    fun onForeground() = licence.start(scope)

    fun showPlus(about: Extra?) { highlight = about; plusOpen = true; scope.launch { licence.showPlans() } }
    fun closePlus() { plusOpen = false }
    fun act(work: suspend Licence.() -> Unit) { scope.launch { licence.work() } }

    /** May [extra] run? If not, its Plus screen opens. */
    private fun allow(extra: Extra): Boolean { if (licence.isUnlocked) return true; showPlus(extra); return false }

    // ── exports ───────────────────────────────────────────────────────────────────────────────────────

    /** Prepares an export and hands the finished files to [ready]; without Tom Plus it opens the Plus screen and returns false. */
    fun export(song: TomSong, extra: Extra, ready: (List<File>) -> Unit): Boolean {
        if (extra == Extra.Mixer || working != null || !allow(extra)) return false
        working = extra; error = null
        val secs = exactSeconds
        scope.launch {
            try {
                ready(withContext(worker) { write(song, extra, secs) })
            } catch (e: CancellationException) { throw e } catch (e: Exception) { error = e.message ?: "Couldn't prepare the file." } catch (_: OutOfMemoryError) { error = "This song is too long to prepare on this device." } finally { working = null }
        }
        return true
    }
    private fun write(song: TomSong, extra: Extra, secs: Int): List<File> {
        val dir = File(cacheDir, "exports").also { it.mkdirs() }
        dir.listFiles()?.forEach { it.delete() }
        val name = song.title.replace(Regex("[^A-Za-z0-9 _-]"), "").trim().ifEmpty { "Tom" }
        fun file(what: String, bytes: ByteArray) = File(dir, "$name $what.wav").also { it.writeBytes(bytes) }
        return when (extra) {
            Extra.ExactLength -> listOf(file("(${secs / 60}m${(secs % 60).toString().padStart(2, '0')}s)", engine.exact(song.json, secs.toDouble())))
            Extra.Loop -> listOf(file("loop", engine.loop(song.json)))
            Extra.Wav24 -> listOf(file("24-bit", engine.wav24(song.json)))
            Extra.Stems -> Stems.of(Blueprint.parse(song.json) ?: throw TomException("This song has no parts to separate."))
                .mapIndexed { i, b -> file(Stems.names[i], model.tom.export(model.tom.song(b), midi = false)) }
            Extra.Mixer -> emptyList()
        }
    }

    // ── the live mixer ────────────────────────────────────────────────────────────────────────────────

    /** Renders the stems once, then plays the mix. */
    fun openMixer() {
        if (!allow(Extra.Mixer) || openingMixer || mix != null || model.composed == null) return
        val b = model.blueprint ?: return
        openingMixer = true
        opening = scope.launch {
            var made: StemMixer? = null
            try {
                withContext(worker) { made = engine.mixer(Stems.of(b).map { model.tom.song(it).json }) }
                mixer = made; made = null
                mix = StemMix(Stems.names.size)
                applyMix()
            } catch (e: CancellationException) { throw e } catch (e: Exception) { model.showComposerError(e.message ?: "Couldn't open the mixer.") } finally { made?.close(); openingMixer = false }
        }
    }
    /** Moves a fader or presses mute or solo; the mix follows while the song plays, and the last change wins. */
    fun changeMix(change: (StemMix) -> StemMix) { mix = change(mix ?: return); applyMix() }

    private fun applyMix() {
        val m = mixer ?: return
        if (mixing != null) { mixAgain = true; return }
        val gains = (mix ?: return).gains()
        mixing = scope.launch {
            val pcm = try { withContext(worker) { m.mix(gains) } } catch (_: OutOfMemoryError) { null }
            if (m !== mixer) return@launch       // another mixer since: this one's faders no longer matter
            mixing = null
            if (pcm != null) model.playComposed(pcm, "Composer · mixer")
            if (mixAgain) { mixAgain = false; applyMix() }
        }
    }
    /** Back to the song as written, from the same spot. */
    fun closeMixer() {
        val onAir = mix != null && model.composerOnAir
        dropMixer()
        if (onAir) model.playComposed(null, "Composer")
    }
    /** The song changed or the mixer closed: the stems are stale. */
    private fun dropMixer() {
        opening?.cancel(); opening = null; openingMixer = false
        val old = mixer
        mixer = null; mix = null; mixAgain = false; mixing = null
        if (old != null) scope.launch(worker) { old.close() }
    }
}
